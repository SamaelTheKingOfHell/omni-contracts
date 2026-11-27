use crate::{fee_from_gross, CurveError, FeeLedger, FeeSplit};

/// Accounted balances of the custom post-graduation pool; donations are excluded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoolState {
    /// Real tokens permanently committed to pool swaps.
    pub base_reserves: u64,
    /// Real quote, including LP fees already compounded.
    pub quote_reserves: u64,
}

/// Exact-input quote with an atomic new pool state and fee ledger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoolQuote {
    /// Tokens received by a seller or spent by a buyer, according to direction.
    pub token_amount: u64,
    /// Gross quote input for a buy or gross quote proceeds for a sell.
    pub gross_quote: u64,
    /// Actual buyer debit or seller net receipt, according to direction.
    pub wallet_quote: u64,
    /// Fee allocation; LP fees remain inside pool reserves.
    pub fees: FeeSplit,
    /// State to persist only with successful exact token transfers.
    pub next_state: PoolState,
    /// Cumulative fees to persist in the same atomic settlement.
    pub next_fee_ledger: FeeLedger,
}

/// Quote the voluntary base-token match for an equal-price liquidity addition.
/// Rounding up favors existing liquidity; it never spends protected reserves.
pub fn liquidity_token_match(state: &PoolState, quote: u64) -> Result<u64, CurveError> {
    if quote == 0 || state.base_reserves == 0 || state.quote_reserves == 0 {
        return Err(CurveError::InvalidState);
    }
    let numerator = u128::from(quote) * u128::from(state.base_reserves);
    let denominator = u128::from(state.quote_reserves);
    u64::try_from(numerator / denominator + u128::from(numerator % denominator != 0))
        .map_err(|_| CurveError::Overflow)
}

fn divide_product(a: u64, b: u64, d: u128) -> Result<u64, CurveError> {
    if d == 0 {
        return Err(CurveError::DivisionByZero);
    }
    u64::try_from(u128::from(a) * u128::from(b) / d).map_err(|_| CurveError::Overflow)
}

fn validate(state: &PoolState, next: &PoolState) -> Result<(), CurveError> {
    if state.base_reserves == 0
        || state.quote_reserves == 0
        || next.base_reserves == 0
        || next.quote_reserves == 0
    {
        return Err(CurveError::InvalidState);
    }
    let old_k = u128::from(state.base_reserves) * u128::from(state.quote_reserves);
    let new_k = u128::from(next.base_reserves) * u128::from(next.quote_reserves);
    if new_k < old_k {
        return Err(CurveError::InvalidState);
    }
    Ok(())
}

/// Buy with an exact gross quote input. The 0.25% LP share compounds immediately;
/// only OMNI receipts leave the pool, before its permanent Founder allocation.
pub fn quote_pool_buy(
    state: &PoolState,
    ledger: &FeeLedger,
    gross: u64,
) -> Result<PoolQuote, CurveError> {
    let fee = fee_from_gross(gross)?;
    let capital = gross
        .checked_sub(fee)
        .filter(|n| *n > 0)
        .ok_or(CurveError::DustTrade)?;
    let tokens = divide_product(
        state.base_reserves,
        capital,
        u128::from(state.quote_reserves) + u128::from(capital),
    )?;
    if tokens == 0 {
        return Err(CurveError::DustTrade);
    }
    let (fees, next_fee_ledger) = ledger.accrue(fee)?;
    let next_state = PoolState {
        base_reserves: state
            .base_reserves
            .checked_sub(tokens)
            .ok_or(CurveError::InvalidState)?,
        quote_reserves: state
            .quote_reserves
            .checked_add(capital)
            .and_then(|n| n.checked_add(fees.lp))
            .ok_or(CurveError::Overflow)?,
    };
    validate(state, &next_state)?;
    Ok(PoolQuote {
        token_amount: tokens,
        gross_quote: gross,
        wallet_quote: gross,
        fees,
        next_state,
        next_fee_ledger,
    })
}

/// Sell exact tokens; the fee is assessed on gross quote output, with its LP
/// portion retained inside the pool and no unbacked or virtual quote payment.
pub fn quote_pool_sell(
    state: &PoolState,
    ledger: &FeeLedger,
    tokens: u64,
) -> Result<PoolQuote, CurveError> {
    if tokens == 0 {
        return Err(CurveError::DustTrade);
    }
    let gross = divide_product(
        state.quote_reserves,
        tokens,
        u128::from(state.base_reserves) + u128::from(tokens),
    )?;
    let fee = fee_from_gross(gross)?;
    let wallet_quote = gross
        .checked_sub(fee)
        .filter(|n| *n > 0)
        .ok_or(CurveError::DustTrade)?;
    let (fees, next_fee_ledger) = ledger.accrue(fee)?;
    let next_state = PoolState {
        base_reserves: state
            .base_reserves
            .checked_add(tokens)
            .ok_or(CurveError::Overflow)?,
        quote_reserves: state
            .quote_reserves
            .checked_sub(gross)
            .and_then(|n| n.checked_add(fees.lp))
            .ok_or(CurveError::InvalidState)?,
    };
    validate(state, &next_state)?;
    Ok(PoolQuote {
        token_amount: tokens,
        gross_quote: gross,
        wallet_quote,
        fees,
        next_state,
        next_fee_ledger,
    })
}
