use omni_revenue_core::{founders::*, mul_div_floor, ArithmeticError};

#[test]
fn fixed_weights_are_proportional_and_equal_weights_are_equal() {
    assert_eq!(founder_entitlement(10_000, 1, 100), Ok(100));
    assert_eq!(founder_entitlement(10_000, 5, 100), Ok(500));
    assert_eq!(founder_entitlement(10_000, 10, 100), Ok(1_000));
    assert_eq!(
        founder_entitlement(10_000, 5, 100),
        founder_entitlement(10_000, 5, 100)
    );
}

#[test]
fn nft_bound_debt_survives_transfers_and_replay_is_zero() {
    let first_claim = founder_claimable(100, 1, 4, 0).unwrap();
    assert_eq!(first_claim, 25);
    // A new owner uses the same NFT debt, not a fresh original-wallet entitlement.
    assert_eq!(founder_claimable(100, 1, 4, first_claim), Ok(0));
    assert_eq!(founder_claimable(200, 1, 4, first_claim), Ok(25));
    assert_eq!(founder_claimable(200, 1, 4, 50), Ok(0));
}

#[test]
fn cumulative_rounding_recovers_tiny_rewards_without_overpaying_pool() {
    for total in 0..=1_000 {
        let left = founder_entitlement(total, 1, 3).unwrap();
        let right = founder_entitlement(total, 2, 3).unwrap();
        assert!(left + right <= total);
        assert!(total - left - right <= 1);
    }
    assert_eq!(founder_claimable(2, 1, 3, 0), Ok(0));
    assert_eq!(founder_claimable(3, 1, 3, 0), Ok(1));
}

#[test]
fn invalid_denominators_weights_and_claim_debt_fail_closed() {
    assert_eq!(
        founder_entitlement(1, 0, 0),
        Err(ArithmeticError::ZeroTotalWeight)
    );
    assert_eq!(
        founder_entitlement(1, 2, 1),
        Err(ArithmeticError::WeightExceedsTotal)
    );
    assert_eq!(founder_entitlement(u64::MAX, 0, 1), Ok(0));
    assert_eq!(
        founder_claimable(10, 1, 2, 6),
        Err(ArithmeticError::ClaimedExceedsEntitlement)
    );
    assert_eq!(
        founder_claimable(0, 0, 1, 1),
        Err(ArithmeticError::ClaimedExceedsEntitlement)
    );
}

#[test]
fn maximum_lamport_weight_products_use_exact_u128_intermediates() {
    assert_eq!(
        founder_entitlement(u64::MAX, u64::MAX, u64::MAX),
        Ok(u64::MAX)
    );
    assert_eq!(
        founder_entitlement(u64::MAX, u64::MAX - 1, u64::MAX),
        Ok(u64::MAX - 1)
    );
    assert_eq!(
        mul_div_floor(u64::MAX, u64::MAX, 1),
        Err(ArithmeticError::Overflow)
    );
    assert_eq!(
        mul_div_floor(0, 1, 0),
        Err(ArithmeticError::ZeroTotalWeight)
    );
}
