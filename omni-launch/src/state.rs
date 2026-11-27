use crate::errors::LaunchError;
use anchor_lang::prelude::*;
use omni_curve_core::{split_for_policy, CurveConfig, CurveState, FeeLedger, FeeSplit, PoolQuote, PoolState, ProspectiveFeePolicy};

pub const DECIMALS: u8 = 6;
pub const STARTING_FDV_QUOTE: u64 = 10_000_000_000;
pub const GRADUATION_NET_QUOTE: u64 = 5_000_000_000;
pub const CURVE_ACTIVE: u8 = 0;
pub const CURVE_COMPLETE: u8 = 1;
pub const GRADUATED: u8 = 2;

/// Initialization cannot authorize new minting or an administrative reserve exit.
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct InitializeArgs {
    pub original_supply: u64,
    pub sale_cap_tokens: u64,
    pub treasury_owner: Pubkey,
    pub metadata_uri: String,
}

/// Immutable terms and authoritative accounting; unsolicited donations do not change pricing.
#[account]
#[derive(InitSpace)]
pub struct Launch {
    pub initializer: Pubkey,
    pub mint: Pubkey,
    pub quote_mint: Pubkey,
    pub treasury_owner: Pubkey,
    pub original_supply: u64,
    pub sale_cap_tokens: u64,
    pub sold_tokens: u64,
    pub real_quote_reserves: u64,
    pub total_fees_quote: u64,
    pub founder_fees: u64,
    pub staking_fees: u64,
    pub treasury_fees: u64,
    pub lp_fees: u64,
    pub lp_compounded_quote: u64,
    pub pool_base_reserves: u64,
    pub pool_quote_reserves: u64,
    pub initial_pool_base: u64,
    pub initial_pool_quote: u64,
    pub graduation_slot: u64,
    pub swap_sequence: u64,
    pub phase: u8,
    pub team_released: bool,
    pub bump: u8,
    pub account_version: u8,
    pub fee_policy_version: u64,
    pub fee_policy_nonce: u64,
    pub treasury_weight: u16,
    pub fee_policy_nonfounder_start: u64,
    pub founder_forwarded: u64,
    pub staking_forwarded: u64,
    pub treasury_forwarded: u64,
    pub fee_routing_ready: bool,
    pub quote_rewards: Pubkey,
}

impl Launch {
    /// Materialize the common integer kernel's immutable configuration.
    pub fn curve_config(&self) -> CurveConfig {
        CurveConfig {
            original_supply: self.original_supply,
            token_decimals: DECIMALS,
            quote_decimals: DECIMALS,
            starting_fdv_quote: STARTING_FDV_QUOTE,
            graduation_quote_target: GRADUATION_NET_QUOTE,
            sale_cap_tokens: self.sale_cap_tokens,
        }
    }

    /// Return only earned capital; fee vaults and donated balances are excluded.
    pub fn curve_state(&self) -> CurveState {
        CurveState {
            sold_tokens: self.sold_tokens,
            real_quote_reserves: self.real_quote_reserves,
        }
    }

    /// Carry cumulative fee rounding across every swap, rather than losing NFT dust rights.
    pub fn fee_ledger(&self) -> FeeLedger {
        FeeLedger {
            total_fees_quote: self.total_fees_quote,
        }
    }

    /// Atomically persist a checked quote and its segregated fee liabilities.
    pub fn apply(&mut self, next: CurveState, ledger: FeeLedger, fees: FeeSplit) -> Result<()> {
        self.sold_tokens = next.sold_tokens;
        self.real_quote_reserves = next.real_quote_reserves;
        if next.sold_tokens == self.sale_cap_tokens {
            self.phase = CURVE_COMPLETE;
        }
        self.accrue(ledger, fees)
    }

    /// Return accounted custom pool balances, excluding unrelated transfers.
    pub fn pool_state(&self) -> PoolState {
        PoolState {
            base_reserves: self.pool_base_reserves,
            quote_reserves: self.pool_quote_reserves,
        }
    }

    /// Pool LP fees already remain in liquidity and never become spendable fee escrow.
    pub fn apply_pool(&mut self, quote: PoolQuote) -> Result<()> {
        self.pool_base_reserves = quote.next_state.base_reserves;
        self.pool_quote_reserves = quote.next_state.quote_reserves;
        self.lp_compounded_quote = add(self.lp_compounded_quote, quote.fees.lp)?;
        self.accrue(quote.next_fee_ledger, quote.fees)
    }

    /// Return all protected fee liabilities still owed by the separate fee token vault.
    pub fn escrow_obligation(&self) -> Result<u64> {
        let protocol = (u128::from(self.total_fees_quote) * 100 / 125) as u64;
        require!(self.founder_fees == protocol / 10
            && self.lp_fees == self.total_fees_quote - protocol
            && add(add(self.founder_fees, self.staking_fees)?, self.treasury_fees)? == protocol,
            LaunchError::Insolvent);
        require!(self.founder_forwarded <= self.founder_fees
            && self.staking_forwarded <= self.staking_fees
            && self.treasury_forwarded <= self.treasury_fees
            && self.lp_compounded_quote <= self.lp_fees, LaunchError::Insolvent);
        self.total_fees_quote
            .checked_sub(self.lp_compounded_quote)
            .and_then(|v| v.checked_sub(self.founder_forwarded))
            .and_then(|v| v.checked_sub(self.staking_forwarded))
            .and_then(|v| v.checked_sub(self.treasury_forwarded))
            .ok_or_else(|| error!(LaunchError::Insolvent))
    }

    /// Derive the current epoch's split without changing lifetime or payout counters.
    pub fn fees_for_total(&self, next_total: u64) -> Result<FeeSplit> {
        split_for_policy(self.total_fees_quote, next_total,
            ProspectiveFeePolicy { treasury_weight: self.treasury_weight,
                nonfounder_start: self.fee_policy_nonfounder_start })
            .map_err(|_| error!(LaunchError::FeePolicy))
    }

    fn accrue(&mut self, ledger: FeeLedger, fees: FeeSplit) -> Result<()> {
        let adjusted = self.fees_for_total(ledger.total_fees_quote)?;
        require!(adjusted.total == fees.total && adjusted.protocol == fees.protocol
            && adjusted.founder == fees.founder && adjusted.lp == fees.lp, LaunchError::FeePolicy);
        self.total_fees_quote = ledger.total_fees_quote;
        self.founder_fees = add(self.founder_fees, adjusted.founder)?;
        self.staking_fees = add(self.staking_fees, adjusted.staking)?;
        self.treasury_fees = add(self.treasury_fees, adjusted.treasury)?;
        self.lp_fees = add(self.lp_fees, adjusted.lp)?;
        self.swap_sequence = add(self.swap_sequence, 1)?;
        Ok(())
    }
}

fn add(a: u64, b: u64) -> Result<u64> {
    a.checked_add(b)
        .ok_or_else(|| error!(LaunchError::Arithmetic))
}
