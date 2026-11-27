use super::*;

#[test]
fn equal_stakes_have_equal_rewards_without_founder_status_inputs() {
    let mut c = config();
    let mut e = epoch(&c, 0);
    let mut a = position(&c, 30, ORIGIN);
    let mut b = position(&c, 31, ORIGIN);
    let mut ra = receipt(&a);
    let mut rb = receipt(&b);
    principal_change(&mut c, &mut a, 100, true, 0).unwrap();
    principal_change(&mut c, &mut b, 100, true, 100).unwrap();
    e.record(&mut c, 1010, 10, ORIGIN).unwrap();
    e.checkpoint(&mut c, end()).unwrap();
    ra.checkpoint(&mut a, &c, end()).unwrap();
    rb.checkpoint(&mut b, &c, end()).unwrap();
    let mut next = epoch(&c, 1);
    e.finalize(&mut c, &mut next, end()).unwrap();
    assert_eq!(
        claim_transition(&mut c, &mut e, &mut ra, 1010, 10).unwrap(),
        500
    );
    assert_eq!(
        claim_transition(&mut c, &mut e, &mut rb, 510, 10).unwrap(),
        500
    );
    assert_eq!(c.accounted_rewards, 0);
    assert_eq!(e.claimed_total, 1000);
}

#[test]
fn late_entry_receives_only_the_actual_half_epoch_overlap() {
    let mut c = config();
    let mut e = epoch(&c, 0);
    let mut a = position(&c, 30, ORIGIN);
    let mut ra = receipt(&a);
    principal_change(&mut c, &mut a, 100, true, 0).unwrap();
    e.record(&mut c, 910, 10, ORIGIN).unwrap();
    let halfway = ORIGIN + (WEEK / 2) as i64;
    e.checkpoint(&mut c, halfway).unwrap();
    let mut b = position(&c, 31, halfway);
    let mut rb = receipt(&b);
    principal_change(&mut c, &mut b, 100, true, 100).unwrap();
    e.checkpoint(&mut c, end()).unwrap();
    ra.checkpoint(&mut a, &c, end()).unwrap();
    rb.checkpoint(&mut b, &c, end()).unwrap();
    let mut next = epoch(&c, 1);
    e.finalize(&mut c, &mut next, end()).unwrap();
    assert_eq!(ra.weight, 2 * rb.weight);
    assert_eq!(e.entitlement(ra.weight).unwrap(), 600);
    assert_eq!(e.entitlement(rb.weight).unwrap(), 300);
}

#[test]
fn early_exit_stops_future_weight_but_keeps_earned_rewards() {
    let mut c = config();
    let mut e = epoch(&c, 0);
    let mut a = position(&c, 30, ORIGIN);
    let mut r = receipt(&a);
    principal_change(&mut c, &mut a, 100, true, 0).unwrap();
    e.record(&mut c, 710, 10, ORIGIN).unwrap();
    let halfway = ORIGIN + (WEEK / 2) as i64;
    e.checkpoint(&mut c, halfway).unwrap();
    r.checkpoint(&mut a, &c, halfway).unwrap();
    principal_change(&mut c, &mut a, 100, false, 100).unwrap();
    assert_eq!(a.amount, 0);
    let earned = r.weight;
    close(&mut c, &mut e, &mut a, &mut r);
    assert_eq!(r.weight, earned);
    assert_eq!(
        claim_transition(&mut c, &mut e, &mut r, 710, 10).unwrap(),
        700
    );
}

#[test]
fn zero_staker_epoch_rolls_all_budget_forward_without_double_accounting() {
    let mut c = config();
    let mut e = epoch(&c, 0);
    e.record(&mut c, 510, 10, ORIGIN).unwrap();
    e.checkpoint(&mut c, end()).unwrap();
    let mut next = epoch(&c, 1);
    e.finalize(&mut c, &mut next, end()).unwrap();
    assert_eq!(e.budget, 0);
    assert_eq!(next.budget, 500);
    assert_eq!(c.accounted_rewards, 500);
    assert_eq!(next.record(&mut c, 510, 10, end()).unwrap(), 0);
    assert_eq!(c.total_rewards_recorded, 500);
    next.checkpoint(&mut c, end() + WEEK as i64).unwrap();
    let mut third = epoch(&c, 2);
    next.finalize(&mut c, &mut third, end() + WEEK as i64)
        .unwrap();
    assert_eq!(third.budget, 500);
}

#[test]
fn reward_receipts_are_balance_based_and_replaying_records_mints_nothing() {
    let mut c = config();
    let mut e = epoch(&c, 0);
    assert_eq!(e.record(&mut c, 110, 10, ORIGIN).unwrap(), 100);
    assert_eq!(e.record(&mut c, 110, 10, ORIGIN + 1).unwrap(), 0);
    assert_eq!(e.record(&mut c, 117, 10, ORIGIN + 2).unwrap(), 7);
    assert_eq!(e.budget, 107);
    assert_eq!(c.total_rewards_recorded, 107);
    assert_eq!(c.total_rewards_claimed, 0);
}

#[test]
fn vault_rent_and_prior_obligations_cannot_be_recorded_as_new_revenue() {
    let mut c = config();
    c.accounted_rewards = 100;
    assert!(c.unaccounted(109, 10).is_err());
    assert_eq!(c.unaccounted(110, 10).unwrap(), 0);
    assert_eq!(c.unaccounted(125, 10).unwrap(), 15);
}

#[test]
fn stale_global_cursor_blocks_recording_and_prevents_backdated_fee_budgets() {
    let mut c = config();
    let mut old = epoch(&c, 0);
    assert!(old.record(&mut c, 110, 10, end()).is_err());
    assert_eq!(old.budget, 0);
    old.checkpoint(&mut c, end()).unwrap();
    let mut current = epoch(&c, 1);
    current.record(&mut c, 110, 10, end()).unwrap();
    assert_eq!(current.budget, 100);
    assert_eq!(old.budget, 0);
}

#[test]
fn reward_overflow_is_rejected_before_counter_or_epoch_mutation() {
    let mut c = config();
    let mut e = epoch(&c, 0);
    e.budget = u64::MAX;
    assert!(e.record(&mut c, 11, 10, ORIGIN + 1).is_err());
    assert_eq!(e.budget, u64::MAX);
    assert_eq!(c.accounted_rewards, 0);
    assert_eq!(c.global_checkpoint_at, ORIGIN);
}

#[test]
fn insufficient_principal_zero_amount_or_overflow_leave_state_unchanged() {
    let mut c = config();
    let mut p = position(&c, 30, ORIGIN);
    assert!(principal_change(&mut c, &mut p, 1, false, 0).is_err());
    assert!(principal_change(&mut c, &mut p, 0, true, 0).is_err());
    principal_change(&mut c, &mut p, u64::MAX, true, 0).unwrap();
    assert!(principal_change(&mut c, &mut p, 1, true, u64::MAX).is_err());
    assert!(principal_change(&mut c, &mut p, 1, false, u64::MAX - 1).is_err());
    assert_eq!(p.amount, u64::MAX);
    assert_eq!(c.total_staked, u64::MAX);
}

#[test]
fn duplicate_claim_rejected_and_failed_insolvency_does_not_consume_receipt() {
    let mut c = config();
    let mut e = epoch(&c, 0);
    let mut p = position(&c, 30, ORIGIN);
    let mut r = receipt(&p);
    principal_change(&mut c, &mut p, 100, true, 0).unwrap();
    e.record(&mut c, 110, 10, ORIGIN).unwrap();
    close(&mut c, &mut e, &mut p, &mut r);
    assert!(claim_transition(&mut c, &mut e, &mut r, 109, 10).is_err());
    assert!(!r.claimed);
    assert_eq!(
        claim_transition(&mut c, &mut e, &mut r, 110, 10).unwrap(),
        100
    );
    assert!(claim_transition(&mut c, &mut e, &mut r, 10, 10).is_err());
    assert_eq!(e.claimed_total, 100);
}

#[test]
fn unfinished_wrong_epoch_or_overweight_claims_fail_without_mutating_debt() {
    let mut c = config();
    let mut e = epoch(&c, 0);
    let p = position(&c, 30, ORIGIN);
    let mut r = receipt(&p);
    e.finalized = true;
    e.total_weight = 10;
    e.budget = 100;
    c.accounted_rewards = 100;
    assert!(claim_transition(&mut c, &mut e, &mut r, 110, 10).is_err());
    r.finished = true;
    r.index = 1;
    assert!(claim_transition(&mut c, &mut e, &mut r, 110, 10).is_err());
    r.index = 0;
    r.weight = 11;
    assert!(claim_transition(&mut c, &mut e, &mut r, 110, 10).is_err());
    assert!(!r.claimed);
    assert_eq!(c.accounted_rewards, 100);
}

#[test]
fn rounding_dust_remains_in_escrow_and_all_claims_fit_the_fixed_budget() {
    let mut c = config();
    let mut e = epoch(&c, 0);
    e.finalized = true;
    e.total_weight = 3;
    e.budget = 10;
    c.accounted_rewards = 10;
    for owner in 30..33 {
        let p = position(&c, owner, ORIGIN);
        let mut r = receipt(&p);
        r.finished = true;
        r.weight = 1;
        let balance = 10 + c.accounted_rewards;
        assert_eq!(
            claim_transition(&mut c, &mut e, &mut r, balance, 10).unwrap(),
            3
        );
    }
    assert_eq!(e.claimed_total, 9);
    assert_eq!(c.accounted_rewards, 1);
}
