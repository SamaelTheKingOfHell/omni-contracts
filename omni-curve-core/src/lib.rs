#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs)]
//! Arithmetic-only curve kernel. The caller must enforce custody, account identity,
//! original mint supply, immutable configuration and atomic settlement. No function
//! proves pool creation, LP custody, reserve custody or graduation.

mod fees;
mod kernel;
mod math;
mod pool;
mod policy;
mod supply;
mod trade;

pub use fees::{fee_from_gross, FeeLedger, FeeSplit, TOTAL_FEE_BPS};
pub use kernel::{
    integrated_quote, migration_quote_limit, migration_tokens_at, required_migration_tokens,
    IntegralQuote,
};
pub use pool::{liquidity_token_match, quote_pool_buy, quote_pool_sell, PoolQuote, PoolState};
pub use policy::{
    cumulative_nonfounder, split_for_policy, ProspectiveFeePolicy, INITIAL_TREASURY_WEIGHT,
    NONFOUNDER_WEIGHT_DENOMINATOR,
};
pub use supply::{CurveConfig, SupplyAllocation};
pub use trade::{quote_buy, quote_sell, BuyQuote, CurveState, SellQuote, MAX_BUY_SEARCH_STEPS};

/// Failures never authorize partial reserve, token or fee-ledger mutations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurveError {
    /// An integer result or intermediate exceeds its supported representation.
    Overflow,
    /// The denominator is zero.
    DivisionByZero,
    /// A supply, price, target, precision or inventory input violates the contract.
    InvalidConfiguration,
    /// State is inconsistent with the immutable configuration or backing floor.
    InvalidState,
    /// The original supply cannot be allocated in exact 70/10/20 percentages.
    InexactSupplyAllocation,
    /// The terminal-price LP tokens would exceed the explicitly reserved budget.
    InsufficientMigrationInventory,
    /// The input produces no positive economically settleable output.
    DustTrade,
    /// The buy would exceed the sale cap or sell exceeds outstanding sold tokens.
    InsufficientSaleInventory,
    /// The sell cannot be funded from actual curve capital.
    InsufficientQuoteReserves,
    /// No positive buy fits the finite quote-capital budget.
    QuoteReserveLimit,
}
