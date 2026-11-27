//! Controlled transition/proof cases only; these do not execute SPL CPIs or validate deployment.
use crate::{community_governance::approval_mask, community_proof::*, community_state::*};
use anchor_lang::prelude::*;
use omni_treasury_reserve::config::ReserveConfig;

fn config() -> CommunityConfig {
    CommunityConfig {
        launch: Pubkey::new_unique(),
        reserve: Pubkey::new_unique(),
        quest_budget: 275,
        competition_budget: 100,
        quest_committed: 0,
        competition_committed: 0,
        quest_paid: 0,
        competition_paid: 0,
        next_nonce: 0,
        bump: 1,
    }
}

fn terms(category: u8, amount: u64, before: u64) -> DistributionTerms {
    DistributionTerms {
        nonce: 0,
        category,
        root: [1; 32],
        amount,
        points: if category == QUEST { 10 } else { 0 },
        leaf_count: 1,
        reserve_before: before,
        policy_digest: [2; 32],
        calculation_digest: [3; 32],
    }
}

fn distribution() -> CommunityDistribution {
    CommunityDistribution {
        config: Pubkey::new_unique(),
        terms: terms(QUEST, 100, 275),
        not_before: 10,
        expires_at: 20,
        paid: 0,
        claimed_count: 0,
        approvals: 0b11,
        activated: false,
        bump: 1,
    }
}

#[test]
fn exact_original_partition_requires_both_categories() {
    let valid = CommunityArgs {
        quest_budget: 275,
        competition_budget: 100,
    };
    assert!(CommunityConfig::validate_partition(1000, &valid).is_ok());
    assert!(CommunityConfig::validate_partition(1001, &valid).is_err());
    assert!(CommunityConfig::validate_partition(0, &valid).is_err());
    assert!(CommunityConfig::validate_partition(
        1000,
        &CommunityArgs {
            quest_budget: 0,
            competition_budget: 700
        }
    )
    .is_err());
    assert!(CommunityConfig::validate_partition(
        1000,
        &CommunityArgs {
            quest_budget: u64::MAX,
            competition_budget: 1
        }
    )
    .is_err());
}

#[test]
fn categories_never_borrow_each_others_inventory() {
    let mut c = config();
    c.commit(&terms(QUEST, 275, 275)).unwrap();
    assert_eq!(c.available(QUEST).unwrap(), 0);
    assert_eq!(c.available(COMPETITION).unwrap(), 100);
    assert!(c.commit(&terms(QUEST, 1, 0)).is_err());
    c.commit(&terms(COMPETITION, 100, 100)).unwrap();
    assert_eq!(c.liability().unwrap(), 375);
}

#[test]
fn committed_but_unclaimed_awards_cannot_back_another_quote() {
    let mut c = config();
    let old = terms(QUEST, 100, 275);
    c.commit(&old).unwrap();
    assert!(c.commit(&old).is_err());
    assert_eq!(c.quest_committed, 100);
    c.record_payment(QUEST, 100).unwrap();
    assert_eq!(c.available(QUEST).unwrap(), 175);
    assert_eq!(c.liability().unwrap(), 275);
}

#[test]
fn payment_cannot_spend_uncommitted_or_other_category_funds() {
    let mut c = config();
    c.commit(&terms(QUEST, 100, 275)).unwrap();
    assert!(c.record_payment(COMPETITION, 1).is_err());
    assert!(c.record_payment(QUEST, 101).is_err());
    assert_eq!(c.quest_paid, 0);
    c.record_payment(QUEST, 100).unwrap();
    assert!(c.record_payment(QUEST, 1).is_err());
}

#[test]
fn activated_awards_have_no_claim_expiry() {
    let mut d = distribution();
    assert!(d.validate_activation(2, 9).is_err());
    assert!(d.validate_activation(2, 10).is_ok());
    assert!(d.validate_activation(2, 20).is_ok());
    assert!(d.validate_activation(2, 21).is_err());
    d.activated = true;
    assert!(d.validate_activation(2, 15).is_err());
    d.record_payment(100).unwrap();
    assert!(d.record_payment(1).is_err());
}

#[test]
fn duplicate_governor_accounts_never_reach_threshold() {
    let a = Pubkey::new_unique();
    let b = Pubkey::new_unique();
    let r = ReserveConfig::create(
        a,
        Pubkey::new_unique(),
        Pubkey::new_unique(),
        &[a, b],
        2,
        10,
        100,
        1,
    )
    .unwrap();
    assert_eq!(approval_mask(&r, &[a, a, Pubkey::new_unique()]).unwrap(), 1);
    assert_eq!(approval_mask(&r, &[a, b, a]).unwrap(), 3);
    let mut d = distribution();
    d.approvals = 1;
    assert!(d.validate_activation(2, 15).is_err());
    assert!(d.validate_activation(1, 15).is_err());
}

#[test]
fn quest_points_and_competition_amounts_are_distinct_domains() {
    let c = config();
    let mut t = terms(COMPETITION, 10, 100);
    t.points = 1;
    assert!(c.validate_terms(&t).is_err());
    t = terms(QUEST, 10, 275);
    t.points = 0;
    assert!(c.validate_terms(&t).is_err());
    t.points = 1001;
    assert!(c.validate_terms(&t).is_err());
    t.points = 1000;
    assert!(c.validate_terms(&t).is_ok());
}

fn one_leaf() -> (Pubkey, Pubkey, Pubkey, DistributionTerms, ClaimArgs) {
    let program = crate::ID;
    let launch = Pubkey::new_unique();
    let owner = Pubkey::new_unique();
    let args = ClaimArgs {
        receipt_id: [4; 32],
        amount: 100,
        points: 10,
        index: 0,
        proof: vec![],
    };
    let mut t = terms(QUEST, 100, 275);
    t.root = award_leaf(&program, &launch, &t, &owner, &args).hash;
    (program, launch, owner, t, args)
}

#[test]
fn proof_binds_owner_launch_program_nonce_and_category() {
    let (program, launch, owner, t, args) = one_leaf();
    assert!(verify(&program, &launch, &t, &owner, &args).is_ok());
    assert!(verify(&program, &launch, &t, &Pubkey::new_unique(), &args).is_err());
    assert!(verify(&program, &Pubkey::new_unique(), &t, &owner, &args).is_err());
    assert!(verify(&Pubkey::new_unique(), &launch, &t, &owner, &args).is_err());
    let mut other = t.clone();
    other.nonce += 1;
    assert!(verify(&program, &launch, &other, &owner, &args).is_err());
    other = t.clone();
    other.category = COMPETITION;
    assert!(verify(&program, &launch, &other, &owner, &args).is_err());
}

#[test]
fn matching_hash_cannot_substitute_false_token_or_point_totals() {
    let (program, launch, owner, mut t, args) = one_leaf();
    t.amount += 1;
    assert!(verify(&program, &launch, &t, &owner, &args).is_err());
    t.amount -= 1;
    t.points += 1;
    assert!(verify(&program, &launch, &t, &owner, &args).is_err());
}

#[test]
fn sum_tree_proof_is_ordered_and_depth_bounded() {
    let (program, launch, owner, mut t, mut a) = one_leaf();
    let mut b = a.clone();
    b.receipt_id = [5; 32];
    b.index = 1;
    b.amount = 25;
    let left = award_leaf(&program, &launch, &t, &owner, &a);
    let right = award_leaf(&program, &launch, &t, &owner, &b);
    let root = parent(&left, &right).unwrap();
    t.leaf_count = 2;
    t.root = root.hash;
    t.amount = root.amount;
    t.points = root.points;
    a.proof = vec![right];
    b.proof = vec![left];
    assert!(verify(&program, &launch, &t, &owner, &a).is_ok());
    assert!(verify(&program, &launch, &t, &owner, &b).is_ok());
    a.proof.push(b.proof[0].clone());
    assert!(verify(&program, &launch, &t, &owner, &a).is_err());
    t.leaf_count = MAX_AWARDS + 1;
    assert!(verify(&program, &launch, &t, &owner, &b).is_err());
}

#[test]
fn checked_merkle_sums_reject_overflow() {
    let a = SumNode {
        hash: [1; 32],
        amount: u64::MAX,
        points: 0,
    };
    let b = SumNode {
        hash: [2; 32],
        amount: 1,
        points: 0,
    };
    assert!(parent(&a, &b).is_err());
}
