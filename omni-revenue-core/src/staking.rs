//! Exact time-weighted arithmetic; real stake/principal/ownership verification is external.
use crate::ArithmeticError;

/// Computes raw token-seconds without narrowing a full-supply epoch into u64.
pub fn weighted_elapsed(balance: u64, start: u64, end: u64) -> Result<u128, ArithmeticError> {
    let elapsed = end
        .checked_sub(start)
        .ok_or(ArithmeticError::TimeWentBackwards)?;
    u128::from(balance)
        .checked_mul(u128::from(elapsed))
        .ok_or(ArithmeticError::Overflow)
}

/// Clips one constant-balance staking interval to an epoch; late entry earns only its overlap.
pub fn weighted_epoch_balance(
    balance: u64,
    staked_from: u64,
    staked_until: u64,
    epoch_start: u64,
    epoch_end: u64,
) -> Result<u128, ArithmeticError> {
    if staked_until < staked_from || epoch_end < epoch_start {
        return Err(ArithmeticError::TimeWentBackwards);
    }
    let start = core::cmp::max(staked_from, epoch_start);
    let end = core::cmp::min(staked_until, epoch_end);
    if end <= start {
        return Ok(0);
    }
    weighted_elapsed(balance, start, end)
}

/// Returns one position's floor share with a u64 budget and full-width u128 weights.
/// A zero-staker epoch yields zero claims; its budget remains escrowed via epoch_rollover.
pub fn epoch_reward(
    budget: u64,
    position_weight: u128,
    total_weight: u128,
) -> Result<u64, ArithmeticError> {
    if position_weight > total_weight {
        return Err(ArithmeticError::WeightExceedsTotal);
    }
    if total_weight == 0 || position_weight == 0 {
        return Ok(0);
    }
    if position_weight == total_weight {
        return Ok(budget);
    }
    let mut quotient = 0_u64;
    let mut remainder = 0_u128;
    // Process budget bits as a mixed quotient/remainder fraction, avoiding a u192 product.
    for bit in (0..64).rev() {
        quotient = quotient.checked_mul(2).ok_or(ArithmeticError::Overflow)?;
        let (next_remainder, carry) = add_mod(remainder, remainder, total_weight);
        remainder = next_remainder;
        quotient = quotient
            .checked_add(u64::from(carry))
            .ok_or(ArithmeticError::Overflow)?;
        if (budget >> bit) & 1 != 0 {
            let (next_remainder, carry) = add_mod(remainder, position_weight, total_weight);
            remainder = next_remainder;
            quotient = quotient
                .checked_add(u64::from(carry))
                .ok_or(ArithmeticError::Overflow)?;
        }
    }
    Ok(quotient)
}

/// Preserves all budget when nobody qualifies; ordinary pro-rata dust also stays in custody.
pub fn epoch_rollover(budget: u64, total_weight: u128) -> u64 {
    if total_weight == 0 {
        budget
    } else {
        0
    }
}

// Preconditions are maintained by epoch_reward: a,b < modulus and modulus > 0.
fn add_mod(a: u128, b: u128, modulus: u128) -> (u128, bool) {
    let distance = modulus - b;
    if a >= distance {
        (a - distance, true)
    } else {
        (a + b, false)
    }
}
