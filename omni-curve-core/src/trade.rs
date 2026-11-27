use crate::fees::gross_for_capital;
use crate::{
    fee_from_gross, integrated_quote, migration_quote_limit, CurveConfig, CurveError, FeeLedger,
    FeeSplit,
};

/// A u64 token range requires at most 64 binary-search iterations.
pub const MAX_BUY_SEARCH_STEPS: usize = 64;

/// Accounted curve capital and outstanding public-sale tokens. Fee escrow,
/// unrelated token holdings and unsolicited quote transfers are excluded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CurveState {
    /// Net outstanding tokens: buys increase this and sells decrease it.
    pub sold_tokens: u64,
    /// Actual accounted quote capital; fees can never increase this field.
    pub real_quote_reserves: u64,
}

/// Buy settlement calculated from a maximum gross quote input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuyQuote {
    /// Tokens to transfer from the segregated public-sale inventory.
    pub tokens_out: u64,
    /// Capital entering curve reserves, separate from the assessed fee.
    pub capital_quote: u64,
    /// Actual gross debit, equal to capital_quote + fees.total.
    pub gross_quote_used: u64,
    /// Maximum gross input not spent, including cap-limited remainder.
    pub quote_refund: u64,
    /// Fee-escrow allocation; this never funds curve principal.
    pub fees: FeeSplit,
    /// State to persist only after atomic token and quote settlement.
    pub next_state: CurveState,
    /// Fee ledger to persist atomically with next_state and all escrow credits.
    pub next_fee_ledger: FeeLedger,
}

/// Exact-token-input sell settlement against finite real quote reserves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SellQuote {
    /// Exact token amount returned to segregated public-sale inventory.
    pub tokens_in: u64,
    /// Gross capital leaving curve reserves, before its gross-volume fee.
    pub gross_quote_out: u64,
    /// Quote transferred to the seller, equal to gross_quote_out - fees.total.
    pub net_quote_out: u64,
    /// Fee retained in separately accounted fee escrow.
    pub fees: FeeSplit,
    /// State to persist only after atomic token and quote settlement.
    pub next_state: CurveState,
    /// Fee ledger to persist atomically with next_state and all escrow credits.
    pub next_fee_ledger: FeeLedger,
}

impl CurveState {
    /// Checks supply bounds, analytic backing and that one final purchase of all
    /// remaining sale tokens fits the reserved migration inventory. This invariant
    /// prevents accepted rounding surplus from making the endpoint unreachable.
    pub fn validate(&self, config: &CurveConfig) -> Result<(), CurveError> {
        config.validate()?;
        if self.sold_tokens > config.sale_cap_tokens {
            return Err(CurveError::InvalidState);
        }
        let backing = integrated_quote(config, 0, self.sold_tokens)?.floor_quote;
        if self.real_quote_reserves < backing {
            return Err(CurveError::InvalidState);
        }
        let remaining = integrated_quote(
            config,
            self.sold_tokens,
            config.sale_cap_tokens - self.sold_tokens,
        )?
        .ceil_quote;
        let endpoint_reserves = u128::from(self.real_quote_reserves)
            .checked_add(u128::from(remaining))
            .ok_or(CurveError::Overflow)?;
        if endpoint_reserves > u128::from(migration_quote_limit(config)?) {
            return Err(CurveError::QuoteReserveLimit);
        }
        Ok(())
    }
}

/// Quotes the largest token output affordable by a maximum gross quote input.
/// The gross fee is ceil(gross*125/10000); input not consumed is refunded. Buys
/// never spend fee balances or reserved community, team or migration tokens.
pub fn quote_buy(
    config: &CurveConfig,
    state: &CurveState,
    ledger: &FeeLedger,
    gross_quote_in: u64,
) -> Result<BuyQuote, CurveError> {
    state.validate(config)?;
    if state.sold_tokens == config.sale_cap_tokens {
        return Err(CurveError::InsufficientSaleInventory);
    }
    let budget = gross_quote_in
        .checked_sub(fee_from_gross(gross_quote_in)?)
        .filter(|budget| *budget != 0)
        .ok_or(CurveError::DustTrade)?;
    let reserve_budget = migration_quote_limit(config)?
        .checked_sub(state.real_quote_reserves)
        .ok_or(CurveError::QuoteReserveLimit)?;
    let mut low = 0_u64;
    let mut high = config.sale_cap_tokens - state.sold_tokens;
    for _ in 0..MAX_BUY_SEARCH_STEPS {
        if low == high {
            break;
        }
        let distance = high - low;
        let midpoint = low + distance / 2 + distance % 2;
        let cost = integrated_quote(config, state.sold_tokens, midpoint)?.ceil_quote;
        if cost <= budget && cost <= reserve_budget {
            low = midpoint;
        } else {
            high = midpoint - 1;
        }
    }
    if low == 0 {
        return Err(CurveError::DustTrade);
    }
    let capital_quote = integrated_quote(config, state.sold_tokens, low)?.ceil_quote;
    let gross_quote_used = gross_for_capital(capital_quote)?;
    let quote_refund = gross_quote_in
        .checked_sub(gross_quote_used)
        .ok_or(CurveError::InvalidState)?;
    let next_state = CurveState {
        sold_tokens: state
            .sold_tokens
            .checked_add(low)
            .ok_or(CurveError::Overflow)?,
        real_quote_reserves: state
            .real_quote_reserves
            .checked_add(capital_quote)
            .ok_or(CurveError::Overflow)?,
    };
    // Ceil rounding is not additive. Reject an otherwise affordable candidate
    // if its surplus would consume the last room needed to finish the sale.
    next_state.validate(config)?;
    let (fees, next_fee_ledger) = ledger.accrue(fee_from_gross(gross_quote_used)?)?;
    Ok(BuyQuote {
        tokens_out: low,
        capital_quote,
        gross_quote_used,
        quote_refund,
        fees,
        next_state,
        next_fee_ledger,
    })
}

/// Quotes an exact token-input sell. Analytic proceeds round down, assessed fees
/// round up, and both zero-output dust and underfunded reserves fail atomically.
/// Extremely tight LP budgets may reject an extra rounding unit; no successful
/// trade can destroy the one-final-purchase reachability invariant.
pub fn quote_sell(
    config: &CurveConfig,
    state: &CurveState,
    ledger: &FeeLedger,
    tokens_in: u64,
) -> Result<SellQuote, CurveError> {
    state.validate(config)?;
    if tokens_in == 0 {
        return Err(CurveError::DustTrade);
    }
    let remaining_sold = state
        .sold_tokens
        .checked_sub(tokens_in)
        .ok_or(CurveError::InsufficientSaleInventory)?;
    let gross_quote_out = integrated_quote(config, remaining_sold, tokens_in)?.floor_quote;
    let fee_quote = fee_from_gross(gross_quote_out)?;
    let net_quote_out = gross_quote_out
        .checked_sub(fee_quote)
        .filter(|value| *value != 0)
        .ok_or(CurveError::DustTrade)?;
    let next_state = CurveState {
        sold_tokens: remaining_sold,
        real_quote_reserves: state
            .real_quote_reserves
            .checked_sub(gross_quote_out)
            .ok_or(CurveError::InsufficientQuoteReserves)?,
    };
    next_state.validate(config)?;
    let (fees, next_fee_ledger) = ledger.accrue(fee_quote)?;
    Ok(SellQuote {
        tokens_in,
        gross_quote_out,
        net_quote_out,
        fees,
        next_state,
        next_fee_ledger,
    })
}
