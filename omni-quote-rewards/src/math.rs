use crate::{errors::QuoteError, state::{StakePosition, INDEX_SCALE}};
use anchor_lang::prelude::*;

/// Checked u64 addition shared by monotonic source receipts and payments.
pub fn add(a: u64, b: u64) -> Result<u64> {
    a.checked_add(b).ok_or_else(|| error!(QuoteError::Arithmetic))
}

/// Q64 distribution keeps the division remainder only while the exact stake cohort is unchanged.
pub fn index_delta(amount: u64, principal: u64, remainder: u128) -> Result<(u128,u128)> {
    require!(principal > 0 && remainder < u128::from(principal), QuoteError::Arithmetic);
    let numerator = u128::from(amount).checked_mul(INDEX_SCALE)
        .and_then(|v| v.checked_add(remainder)).ok_or(QuoteError::Arithmetic)?;
    Ok((numerator / u128::from(principal), numerator % u128::from(principal)))
}

/// Splitting quotient/remainder avoids multiplying a u64 principal by an entire u128 index.
pub fn accrued_delta(principal: u64, index_delta: u128, remainder: u64) -> Result<(u64,u64)> {
    let whole = index_delta / INDEX_SCALE;
    let fractional = index_delta % INDEX_SCALE;
    let low = fractional.checked_mul(u128::from(principal))
        .and_then(|v| v.checked_add(u128::from(remainder))).ok_or(QuoteError::Arithmetic)?;
    let value = whole.checked_mul(u128::from(principal))
        .and_then(|v| v.checked_add(low / INDEX_SCALE)).ok_or(QuoteError::Arithmetic)?;
    Ok((u64::try_from(value).map_err(|_| error!(QuoteError::Arithmetic))?,
        (low % INDEX_SCALE) as u64))
}

/// Persists earned reward before changing a principal balance or paying a claim.
pub fn checkpoint(position: &mut StakePosition, index: u128) -> Result<()> {
    let delta = index.checked_sub(position.reward_index).ok_or(QuoteError::Arithmetic)?;
    let (earned,remainder) = accrued_delta(position.principal,delta,position.fractional_reward)?;
    position.accrued = add(position.accrued,earned)?;
    position.fractional_reward = remainder;
    position.reward_index = index;
    Ok(())
}
