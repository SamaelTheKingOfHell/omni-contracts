#![no_std]
#![forbid(unsafe_code)]
//! Arithmetic only: callers must independently verify receipt origin, token/NFT
//! ownership, signer approvals, account identities, custody and immutable policy.

pub mod fees;
pub mod founders;
pub mod staking;

/// A failed calculation never authorizes a partial accounting mutation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArithmeticError {
    Overflow,
    InvalidStakingBasisPoints,
    InvalidConfigurationVersion,
    InvalidSnapshot,
    ZeroTotalWeight,
    WeightExceedsTotal,
    ClaimedExceedsEntitlement,
    TimeWentBackwards,
}

/// Computes an exact floor using a checked u128 intermediate and u64 result.
pub fn mul_div_floor(a: u64, b: u64, denominator: u64) -> Result<u64, ArithmeticError> {
    if denominator == 0 {
        return Err(ArithmeticError::ZeroTotalWeight);
    }
    let result = u128::from(a)
        .checked_mul(u128::from(b))
        .ok_or(ArithmeticError::Overflow)?
        / u128::from(denominator);
    u64::try_from(result).map_err(|_| ArithmeticError::Overflow)
}
