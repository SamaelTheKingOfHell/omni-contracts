use omni_revenue_core::{staking::*, ArithmeticError};

#[test]
fn full_supply_seven_day_weight_does_not_narrow_to_u64() {
    let weight = weighted_elapsed(1_000_000_000_000_000, 0, 604_800).unwrap();
    assert_eq!(weight, 604_800_000_000_000_000_000);
    assert!(weight > u128::from(u64::MAX));
    assert_eq!(epoch_reward(1_500, weight, weight), Ok(1_500));
}

#[test]
fn late_stake_and_early_unstake_only_earn_actual_overlap() {
    let full = weighted_epoch_balance(100, 0, 604_800, 0, 604_800).unwrap();
    let late = weighted_epoch_balance(100, 604_799, 700_000, 0, 604_800).unwrap();
    let early = weighted_epoch_balance(100, 0, 1, 0, 604_800).unwrap();
    assert_eq!(late, 100);
    assert_eq!(late, early);
    assert_eq!(epoch_reward(604_801, late, full + late), Ok(1));
    assert_eq!(epoch_reward(604_801, full, full + late), Ok(604_800));
    assert_eq!(
        weighted_epoch_balance(100, 700_000, 800_000, 0, 604_800),
        Ok(0)
    );
    assert_eq!(weighted_epoch_balance(100, 0, 100, 200, 300), Ok(0));
}

#[test]
fn zero_and_invalid_times_and_weights_are_explicit() {
    assert_eq!(
        weighted_elapsed(100, 10, 9),
        Err(ArithmeticError::TimeWentBackwards)
    );
    assert_eq!(
        weighted_epoch_balance(100, 10, 9, 0, 20),
        Err(ArithmeticError::TimeWentBackwards)
    );
    assert_eq!(
        weighted_epoch_balance(100, 0, 20, 20, 0),
        Err(ArithmeticError::TimeWentBackwards)
    );
    assert_eq!(weighted_elapsed(0, 0, u64::MAX), Ok(0));
    assert_eq!(weighted_elapsed(u64::MAX, 5, 5), Ok(0));
    assert_eq!(epoch_reward(100, 0, 0), Ok(0));
    assert_eq!(epoch_rollover(100, 0), 100);
    assert_eq!(epoch_rollover(100, 1), 0);
    assert_eq!(
        epoch_reward(100, 1, 0),
        Err(ArithmeticError::WeightExceedsTotal)
    );
    assert_eq!(
        epoch_reward(100, 2, 1),
        Err(ArithmeticError::WeightExceedsTotal)
    );
}

#[test]
fn huge_weight_prorating_is_exact_without_a_u192_product() {
    assert_eq!(epoch_reward(u64::MAX, u128::MAX, u128::MAX), Ok(u64::MAX));
    assert_eq!(
        epoch_reward(u64::MAX, u128::MAX - 1, u128::MAX),
        Ok(u64::MAX - 1)
    );
    assert_eq!(
        epoch_reward(u64::MAX, u128::MAX / 2, u128::MAX),
        Ok(u64::MAX / 2)
    );
    assert_eq!(
        epoch_reward(u64::MAX, u128::MAX / 2 + 1, u128::MAX),
        Ok(u64::MAX / 2)
    );
    assert_eq!(epoch_reward(0, u128::MAX - 1, u128::MAX), Ok(0));
    assert_eq!(epoch_reward(u64::MAX, 1, u128::MAX), Ok(0));
    assert_eq!(
        weighted_elapsed(u64::MAX, 0, u64::MAX),
        Ok(u128::from(u64::MAX).pow(2))
    );
}

#[test]
fn exhaustive_small_prorating_matches_independent_safe_product_reference() {
    for denominator in 1..=64_u128 {
        for weight in 0..=denominator {
            for budget in 0..=64_u64 {
                let expected = (u128::from(budget) * weight / denominator) as u64;
                assert_eq!(epoch_reward(budget, weight, denominator), Ok(expected));
            }
        }
    }
}

#[test]
fn multi_position_epoch_cannot_pay_more_than_budget_and_retains_dust() {
    for budget in 0..=1_000_u64 {
        let weights = [1_u128, 2, 3, 4, 5, 6, 7];
        let total: u128 = weights.iter().sum();
        let paid: u64 = weights
            .iter()
            .map(|weight| epoch_reward(budget, *weight, total).unwrap())
            .sum();
        assert!(paid <= budget);
        assert!(budget - paid < weights.len() as u64);
    }
}

#[test]
fn scaled_full_width_weights_match_small_ratio_reference() {
    for denominator in 1..=64_u128 {
        let scale = u128::MAX / denominator;
        for numerator in 0..=denominator {
            for budget in [0, 1, 7, u64::MAX / 3, u64::MAX] {
                let expected = (u128::from(budget) * numerator / denominator) as u64;
                assert_eq!(
                    epoch_reward(budget, numerator * scale, denominator * scale),
                    Ok(expected)
                );
            }
        }
    }
    assert_eq!(
        epoch_reward(u64::MAX, u128::MAX / 2 + (1_u128 << 64), u128::MAX),
        Ok(u64::MAX / 2 + 1)
    );
}
