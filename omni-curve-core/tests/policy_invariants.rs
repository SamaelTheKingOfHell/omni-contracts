//! Controlled arithmetic fixtures only; these do not establish chain acceptance.
use omni_curve_core::*;

fn parts(split: FeeSplit) -> [u64; 6] {
    [
        split.total,
        split.protocol,
        split.lp,
        split.treasury,
        split.staking,
        split.founder,
    ]
}

fn add(left: &mut [u64; 6], right: FeeSplit) {
    for (bucket, increment) in left.iter_mut().zip(parts(right)) {
        *bucket = bucket.checked_add(increment).unwrap();
    }
}

fn conserved(split: FeeSplit) {
    assert_eq!(split.total, split.protocol + split.lp);
    assert_eq!(split.protocol, split.treasury + split.staking + split.founder);
}

#[test]
fn default_epoch_reproduces_legacy_fee_ledger_at_dust_and_large_boundaries() {
    let policy = ProspectiveFeePolicy::default();
    assert_eq!(policy.treasury_weight, 6_500);
    assert_eq!(policy.nonfounder_start, 0);
    for previous in [0, 1, 9, 12, 124, 125, 126, 10_000, u64::MAX - 125] {
        for increment in [0, 1, 2, 9, 10, 125] {
            let (legacy, _) = FeeLedger {
                total_fees_quote: previous,
            }
            .accrue(increment)
            .unwrap();
            let actual = split_for_policy(previous, previous + increment, policy).unwrap();
            assert_eq!(actual, legacy);
            conserved(actual);
        }
    }
}

#[test]
fn fragmentation_within_each_policy_epoch_preserves_all_recipient_dust() {
    let start = 37;
    for weight in [0, 1, 2_500, 4_500, 6_500, 8_999, 9_000] {
        let policy = ProspectiveFeePolicy {
            treasury_weight: weight,
            nonfounder_start: cumulative_nonfounder(start).unwrap(),
        };
        let mut accumulated = [0; 6];
        for previous in start..12_500 {
            let split = split_for_policy(previous, previous + 1, policy).unwrap();
            conserved(split);
            add(&mut accumulated, split);
        }
        let bulk = split_for_policy(start, 12_500, policy).unwrap();
        assert_eq!(accumulated, parts(bulk));
    }
}

#[test]
fn prospective_changes_preserve_old_entitlements_and_never_reset_global_totals() {
    let first = split_for_policy(0, 12_500, ProspectiveFeePolicy::default()).unwrap();
    assert_eq!(parts(first), [12_500, 10_000, 2_500, 6_500, 2_500, 1_000]);
    let second_policy = ProspectiveFeePolicy {
        treasury_weight: 4_500,
        nonfounder_start: cumulative_nonfounder(12_500).unwrap(),
    };
    let second = split_for_policy(12_500, 25_000, second_policy).unwrap();
    assert_eq!(parts(second), [12_500, 10_000, 2_500, 4_500, 4_500, 1_000]);
    let third_policy = ProspectiveFeePolicy {
        treasury_weight: 9_000,
        nonfounder_start: cumulative_nonfounder(25_000).unwrap(),
    };
    let third = split_for_policy(25_000, 37_500, third_policy).unwrap();
    let mut earned = parts(first);
    add(&mut earned, second);
    add(&mut earned, third);
    assert_eq!(earned, [37_500, 30_000, 7_500, 20_000, 7_000, 3_000]);
    assert!(earned[3] >= first.treasury);
    assert!(earned[4] >= first.staking);
    // Applying the latest weight retroactively would erase earned staking.
    assert_ne!(earned[3], cumulative_nonfounder(37_500).unwrap());
}

#[test]
fn zero_and_full_weights_only_change_the_nonfounder_remainder() {
    for weight in [0, NONFOUNDER_WEIGHT_DENOMINATOR] {
        let split = split_for_policy(
            12_500,
            25_000,
            ProspectiveFeePolicy {
                treasury_weight: weight,
                nonfounder_start: cumulative_nonfounder(12_500).unwrap(),
            },
        )
        .unwrap();
        assert_eq!((split.protocol, split.founder, split.lp), (10_000, 1_000, 2_500));
        assert_eq!(split.treasury, if weight == 0 { 0 } else { 9_000 });
        assert_eq!(split.staking, if weight == 0 { 9_000 } else { 0 });
        conserved(split);
    }
}

#[test]
fn founder_rounding_is_global_even_when_a_new_epoch_has_no_remainder_growth() {
    assert_eq!(cumulative_nonfounder(12).unwrap(), 9);
    assert_eq!(cumulative_nonfounder(13).unwrap(), 9);
    for weight in [0, 6_500, 9_000] {
        let split = split_for_policy(
            12,
            13,
            ProspectiveFeePolicy { treasury_weight: weight, nonfounder_start: 9 },
        )
        .unwrap();
        assert_eq!(parts(split), [1, 1, 0, 0, 0, 1]);
    }
}

#[test]
fn malformed_weight_backwards_total_or_future_epoch_fails_closed() {
    assert_eq!(
        split_for_policy(0, 100, ProspectiveFeePolicy {
            treasury_weight: 9_001, nonfounder_start: 0,
        }),
        Err(CurveError::InvalidConfiguration),
    );
    assert_eq!(
        split_for_policy(100, 99, ProspectiveFeePolicy::default()),
        Err(CurveError::InvalidState),
    );
    assert_eq!(
        split_for_policy(100, 200, ProspectiveFeePolicy {
            treasury_weight: 6_500,
            nonfounder_start: cumulative_nonfounder(100).unwrap() + 1,
        }),
        Err(CurveError::InvalidState),
    );
}

#[test]
fn maximum_u64_lifetime_and_zero_increment_do_not_overflow_or_reprice() {
    let protocol = (u128::from(u64::MAX) * 100 / 125) as u64;
    assert_eq!(cumulative_nonfounder(u64::MAX).unwrap(), protocol - protocol / 10);
    for weight in [0, 1, 6_500, 9_000] {
        let policy = ProspectiveFeePolicy { treasury_weight: weight, nonfounder_start: 0 };
        let split = split_for_policy(0, u64::MAX, policy).unwrap();
        conserved(split);
        assert_eq!(split.founder, protocol / 10);
        assert_eq!(split.lp, u64::MAX - protocol);
        assert_eq!(split_for_policy(u64::MAX, u64::MAX, policy).unwrap(), FeeSplit::default());
    }
}
