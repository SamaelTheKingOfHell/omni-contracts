use omni_revenue_core::{fees::*, ArithmeticError};

fn check_conservation(state: FeeSnapshot) {
    assert_eq!(state.founder_allocated, state.gross_received / 10);
    assert_eq!(
        u128::from(state.founder_allocated)
            + u128::from(state.staking_allocated)
            + u128::from(state.treasury_allocated),
        u128::from(state.gross_received)
    );
    assert!(RevenueAccumulator::from_snapshot(state).is_ok());
}

#[test]
fn default_full_precision_split_and_no_fee_tax() {
    let mut ledger = RevenueAccumulator::new(1, DEFAULT_STAKING_BASIS_POINTS).unwrap();
    let delta = ledger.record_receipt(10_000).unwrap();
    assert_eq!(
        (delta.founders, delta.staking, delta.treasury),
        (1_000, 2_500, 6_500)
    );
    assert_eq!(delta.gross, 10_000);
    check_conservation(ledger.snapshot());
}

#[test]
fn one_million_one_lamport_receipts_never_overdraw_and_reconcile() {
    let mut ledger = RevenueAccumulator::new(1, DEFAULT_STAKING_BASIS_POINTS).unwrap();
    for total in 1..=1_000_000_u64 {
        let delta = ledger.record_receipt(1).unwrap();
        assert_eq!(delta.founders + delta.staking + delta.treasury, 1);
        assert_eq!(ledger.snapshot().founder_allocated, total / 10);
    }
    let state = ledger.snapshot();
    assert_eq!(
        (
            state.founder_allocated,
            state.staking_allocated,
            state.treasury_allocated
        ),
        (100_000, 250_000, 650_000)
    );
    check_conservation(state);
}

#[test]
fn receipt_partitions_and_every_policy_bps_conserve() {
    for bps in 0..=9_000 {
        let mut partitioned = RevenueAccumulator::new(1, bps).unwrap();
        let mut single = partitioned;
        for amount in [0, 1, 9, 17, 13, 271, 9_689] {
            let split = partitioned.record_receipt(amount).unwrap();
            assert_eq!(split.founders + split.staking + split.treasury, amount);
            check_conservation(partitioned.snapshot());
        }
        single.record_receipt(10_000).unwrap();
        assert_eq!(partitioned.snapshot(), single.snapshot());
        assert_eq!(single.snapshot().staking_allocated, u64::from(bps));
    }
}

#[test]
fn configuration_changes_only_future_non_founder_receipts() {
    let mut ledger = RevenueAccumulator::new(1, 2_500).unwrap();
    ledger.record_receipt(100).unwrap();
    let historical = ledger.snapshot();
    ledger.change_config(2, 0).unwrap();
    let split = ledger.record_receipt(100).unwrap();
    assert_eq!((split.founders, split.staking, split.treasury), (10, 0, 90));
    assert_eq!(
        ledger.snapshot().staking_allocated,
        historical.staking_allocated
    );
    ledger.change_config(3, 9_000).unwrap();
    let split = ledger.record_receipt(100).unwrap();
    assert_eq!((split.founders, split.staking, split.treasury), (10, 90, 0));
    assert_eq!(
        ledger.snapshot().treasury_allocated,
        historical.treasury_allocated + 90
    );
    check_conservation(ledger.snapshot());
}

#[test]
fn founder_dust_carries_across_policy_versions() {
    let mut ledger = RevenueAccumulator::new(1, 9_000).unwrap();
    assert_eq!(ledger.record_receipt(9).unwrap().founders, 0);
    ledger.change_config(2, 0).unwrap();
    assert_eq!(ledger.record_receipt(1).unwrap().founders, 1);
    let state = ledger.snapshot();
    assert_eq!(
        (
            state.gross_received,
            state.founder_allocated,
            state.staking_allocated,
            state.treasury_allocated
        ),
        (10, 1, 9, 0)
    );
    check_conservation(state);
}

#[test]
fn policy_and_overflow_failures_are_atomic() {
    assert_eq!(
        RevenueAccumulator::new(0, 9_001),
        Err(ArithmeticError::InvalidStakingBasisPoints)
    );
    let mut ledger = RevenueAccumulator::new(5, 2_500).unwrap();
    ledger.record_receipt(100).unwrap();
    let state = ledger.snapshot();
    for version in [0, 4, 5] {
        assert_eq!(
            ledger.change_config(version, 0),
            Err(ArithmeticError::InvalidConfigurationVersion)
        );
        assert_eq!(ledger.snapshot(), state);
    }
    assert_eq!(
        ledger.change_config(6, 9_001),
        Err(ArithmeticError::InvalidStakingBasisPoints)
    );
    assert_eq!(ledger.snapshot(), state);
    let mut ledger = RevenueAccumulator::new(u64::MAX, 2_500).unwrap();
    ledger.record_receipt(u64::MAX).unwrap();
    let max_state = ledger.snapshot();
    assert_eq!(ledger.record_receipt(1), Err(ArithmeticError::Overflow));
    assert_eq!(ledger.snapshot(), max_state);
    assert_eq!(
        ledger.change_config(0, 0),
        Err(ArithmeticError::InvalidConfigurationVersion)
    );
    check_conservation(max_state);
}

#[test]
fn invalid_persisted_snapshots_are_rejected() {
    let mut ledger = RevenueAccumulator::new(1, 2_500).unwrap();
    ledger.record_receipt(100).unwrap();
    let valid = ledger.snapshot();
    let mut variants = [valid; 6];
    variants[0].founder_allocated = 9;
    variants[1].staking_allocated += 1;
    variants[2].version_non_founder_received = 91;
    variants[3].version_staking_allocated += 1;
    variants[4].staking_basis_points = 9_001;
    variants[5].version_non_founder_received = u64::MAX;
    for state in variants {
        assert!(RevenueAccumulator::from_snapshot(state).is_err());
    }
    assert_eq!(RevenueAccumulator::from_snapshot(valid).unwrap(), ledger);
}

#[test]
fn restored_snapshot_preserves_tiny_receipt_rounding() {
    let mut live = RevenueAccumulator::new(1, 2_500).unwrap();
    live.record_receipt(37).unwrap();
    let mut restored = RevenueAccumulator::from_snapshot(live.snapshot()).unwrap();
    for amount in [1, 1, 1, 40, u64::MAX - 80] {
        assert_eq!(live.record_receipt(amount), restored.record_receipt(amount));
        assert_eq!(live.snapshot(), restored.snapshot());
    }
}
