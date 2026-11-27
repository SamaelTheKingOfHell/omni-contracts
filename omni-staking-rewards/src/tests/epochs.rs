use super::*;

#[test]
fn bootstrap_epoch_policy_is_immutable_and_fixture_only() {
    assert!(StakingConfig::create(key(1), key(2), key(3), 0, ORIGIN, 1, 2).is_err());
    let short = StakingConfig::create(key(1), key(2), key(3), 4, ORIGIN, 1, 2);
    assert_eq!(short.is_ok(), cfg!(feature = "dev-fixtures"));
    assert!(StakingConfig::create(key(1), key(2), key(3), WEEK + 1, ORIGIN, 1, 2).is_err());
    assert!(StakingConfig::create(Pubkey::default(), key(2), key(3), WEEK, ORIGIN, 1, 2).is_err());
}

#[test]
fn epoch_clock_and_checked_bounds_reject_rewinds_and_overflow() {
    let c = config();
    assert_eq!(c.current_epoch(ORIGIN).unwrap(), 0);
    assert_eq!(c.current_epoch(end()).unwrap(), 1);
    assert!(c.current_epoch(ORIGIN - 1).is_err());
    assert!(c.bounds(u64::MAX).is_err());
}

#[test]
fn genesis_type_and_base_mint_must_match_official_sdk_layout() {
    let mut data = vec![0u8; 136];
    data[0] = 18;
    data[40..72].copy_from_slice(key(2).as_ref());
    validate_genesis(&data, key(2)).unwrap();
    assert!(validate_genesis(&data, key(3)).is_err());
    assert!(validate_genesis(&data[..71], key(2)).is_err());
    data[0] = 26;
    assert!(validate_genesis(&data, key(2)).is_err());
}

#[test]
fn collector_is_fixed_foreign_program_pda_not_an_admin_wallet() {
    let c = config();
    assert_eq!(c.collector, collector_address(&c.genesis));
    assert_ne!(c.collector, key(1));
    assert!(!c.collector.is_on_curve());
    assert_ne!(c.collector, collector_address(&key(99)));
}

#[test]
fn preparation_never_resets_existing_budget_or_weight() {
    let c = config();
    let mut e = epoch(&c, 0);
    e.budget = 50;
    e.total_weight = 200;
    e.prepare(key(9), &c, 0, 99).unwrap();
    assert_eq!(e.budget, 50);
    assert_eq!(e.total_weight, 200);
    assert!(e.prepare(key(9), &c, 1, 99).is_err());
    assert!(e.prepare(key(8), &c, 0, 99).is_err());
}

#[test]
fn long_inactivity_advances_at_most_one_epoch_per_instruction() {
    let mut c = config();
    let mut p = position(&c, 30, ORIGIN);
    p.amount = 100;
    c.total_staked = 100;
    let now = ORIGIN + 3 * WEEK as i64 + 20;
    assert!(p.current(&c, now).is_err());
    for i in 0..3 {
        let mut e = epoch(&c, i);
        let mut r = receipt(&p);
        e.checkpoint(&mut c, now).unwrap();
        r.checkpoint(&mut p, &c, now).unwrap();
        assert_eq!(c.global_epoch, i + 1);
        assert_eq!(p.checkpoint_epoch, i + 1);
        assert_eq!(e.total_weight, 100u128 * u128::from(WEEK));
        assert!(r.finished);
    }
    p.current(&c, now).unwrap();
}

#[test]
fn global_and_position_must_both_be_current_before_principal_changes() {
    let mut c = config();
    let mut p = position(&c, 30, ORIGIN);
    let mut e = epoch(&c, 0);
    assert!(p.current(&c, end()).is_err());
    e.checkpoint(&mut c, end()).unwrap();
    assert!(p.current(&c, end()).is_err());
    let mut r = receipt(&p);
    r.checkpoint(&mut p, &c, end()).unwrap();
    p.current(&c, end()).unwrap();
}

#[test]
fn finalized_epoch_rejects_more_rewards_or_second_finalization() {
    let mut c = config();
    let mut e = epoch(&c, 0);
    c.total_staked = 10;
    e.record(&mut c, 110, 10, ORIGIN).unwrap();
    e.checkpoint(&mut c, end()).unwrap();
    let mut next = epoch(&c, 1);
    e.finalize(&mut c, &mut next, end()).unwrap();
    assert!(e.record(&mut c, 120, 10, end()).is_err());
    assert!(e.finalize(&mut c, &mut next, end()).is_err());
    assert_eq!(e.budget, 100);
    assert_eq!(c.next_finalize_epoch, 1);
}

#[test]
fn finalization_requires_runtime_end_global_catchup_and_order() {
    let mut c = config();
    let mut e = epoch(&c, 0);
    let mut next = epoch(&c, 1);
    assert!(e.finalize(&mut c, &mut next, end() - 1).is_err());
    assert!(e.finalize(&mut c, &mut next, end()).is_err());
    e.checkpoint(&mut c, end()).unwrap();
    c.next_finalize_epoch = 1;
    assert!(e.finalize(&mut c, &mut next, end()).is_err());
}

#[test]
fn completed_position_receipt_cannot_be_reopened_or_recounted() {
    let c = config();
    let mut p = position(&c, 30, ORIGIN);
    p.amount = 42;
    let mut r = receipt(&p);
    r.checkpoint(&mut p, &c, end()).unwrap();
    let weight = r.weight;
    assert!(r.checkpoint(&mut p, &c, end() + 10).is_err());
    assert_eq!(r.weight, weight);
    r.prepare(key(9), key(20), key(30), 0, 55).unwrap();
    assert!(r.finished);
}

#[test]
fn full_supply_week_uses_u128_and_retains_exact_weight() {
    let mut c = config();
    let mut e = epoch(&c, 0);
    c.total_staked = 1_000_000_000_000_000;
    e.checkpoint(&mut c, end()).unwrap();
    assert_eq!(e.total_weight, 1_000_000_000_000_000u128 * u128::from(WEEK));
    assert!(e.total_weight > u128::from(u64::MAX));
}

#[test]
fn serialized_account_sizes_and_argument_free_revenue_abi_are_fixed() {
    use anchor_lang::InstructionData;
    let c = config();
    let p = position(&c, 30, ORIGIN);
    assert_eq!(
        accounts::serialized(&c).len(),
        8 + StakingConfig::INIT_SPACE
    );
    assert_eq!(
        accounts::serialized(&epoch(&c, 0)).len(),
        8 + RewardEpoch::INIT_SPACE
    );
    assert_eq!(
        accounts::serialized(&p).len(),
        8 + StakePosition::INIT_SPACE
    );
    assert_eq!(
        accounts::serialized(&receipt(&p)).len(),
        8 + PositionEpoch::INIT_SPACE
    );
    assert_eq!(8 + StakingConfig::INIT_SPACE, 210);
    assert_eq!(8 + RewardEpoch::INIT_SPACE, 98);
    assert_eq!(8 + StakePosition::INIT_SPACE, 97);
    assert_eq!(8 + PositionEpoch::INIT_SPACE, 139);
    assert_eq!(crate::instruction::RecordRewards {}.data().len(), 8);
}
