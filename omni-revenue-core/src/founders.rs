//! Cumulative fixed-weight rewards attach claimed debt to NFT identity, not wallet.
use crate::{mul_div_floor, ArithmeticError};

/// Returns cumulative entitlement under the finalized, caller-verified fixed denominator.
pub fn founder_entitlement(
    total_founder_allocated: u64,
    nft_weight: u64,
    total_finalized_weight: u64,
) -> Result<u64, ArithmeticError> {
    if total_finalized_weight == 0 {
        return Err(ArithmeticError::ZeroTotalWeight);
    }
    if nft_weight > total_finalized_weight {
        return Err(ArithmeticError::WeightExceedsTotal);
    }
    mul_div_floor(total_founder_allocated, nft_weight, total_finalized_weight)
}

/// Subtracts NFT-bound claimed debt; transfer never resets it or grants a duplicate claim.
pub fn founder_claimable(
    total_founder_allocated: u64,
    nft_weight: u64,
    total_finalized_weight: u64,
    already_claimed_by_nft: u64,
) -> Result<u64, ArithmeticError> {
    founder_entitlement(total_founder_allocated, nft_weight, total_finalized_weight)?
        .checked_sub(already_claimed_by_nft)
        .ok_or(ArithmeticError::ClaimedExceedsEntitlement)
}
