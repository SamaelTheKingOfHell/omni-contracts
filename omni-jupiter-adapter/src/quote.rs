use crate::state::State;
use jupiter_amm_interface::{AmmError, Quote, Swap};
use omni_curve_core::{quote_buy, quote_sell, quote_pool_buy, quote_pool_sell};
use rust_decimal::Decimal;
use sha2::{Digest, Sha256};

/// Use exactly the same checked Rust kernel as the on-chain program.
pub fn quote(state: &State, buy: bool, amount: u64) -> Result<Quote, AmmError> {
    if !state.routing || ![0, 2].contains(&state.phase) { return Err("Market not active".into()); }
    let result = match (state.phase, buy) {
        (0, true) => quote_buy(&state.config(), &state.curve(), &state.ledger(), amount)
            .map(|q| (q.gross_quote_used, q.tokens_out, q.fees.total)),
        (0, false) => quote_sell(&state.config(), &state.curve(), &state.ledger(), amount)
            .map(|q| (q.tokens_in, q.net_quote_out, q.fees.total)),
        (2, true) => quote_pool_buy(&state.pool(), &state.ledger(), amount)
            .map(|q| (q.wallet_quote, q.token_amount, q.fees.total)),
        (2, false) => quote_pool_sell(&state.pool(), &state.ledger(), amount)
            .map(|q| (q.token_amount, q.wallet_quote, q.fees.total)),
        _ => unreachable!(),
    }.map_err(|e| AmmError::from(format!("OMNI quote rejected: {e:?}")))?;
    // Native curve buys accept a MAXIMUM quote input. Do not pretend to support
    // ExactIn when rounding or the terminal cap leaves any input unconsumed.
    if result.0 != amount { return Err("Normalize maximum-input curve buy before ExactIn routing".into()); }
    Ok(Quote { in_amount: result.0, out_amount: result.1, fee_amount: result.2,
        fee_mint: state.quote_mint, fee_pct: Decimal::new(125, 4) })
}

/// Encode our native instruction for parity testing or an approved router encoder.
/// Production callers must use a fresh finite slot deadline and nonzero output floor.
pub fn encode_native(swap: &Swap, amount: u64, minimum_output: u64, deadline: u64) -> Result<Vec<u8>, AmmError> {
    let tag = match swap { Swap::Placeholder { data: Some(data) } if data.len() == 2 => data,
        _ => return Err("Invalid OMNI swap decision".into()) };
    let name = match tag.as_slice() { [0, 0] => "buy", [0, 1] => "sell", [2, 0] => "pool_buy", [2, 1] => "pool_sell",
        _ => return Err("Invalid OMNI operation".into()) };
    let mut data = Sha256::digest(format!("global:{name}").as_bytes())[..8].to_vec();
    data.extend(amount.to_le_bytes()); data.extend(minimum_output.to_le_bytes()); data.extend(deadline.to_le_bytes());
    Ok(data)
}
