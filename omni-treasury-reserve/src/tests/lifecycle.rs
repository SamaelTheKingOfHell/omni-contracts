use super::*;

#[test]
fn duplicate_votes_cannot_reach_quorum_or_double_reserve() {
    let mut config = config();
    let mut proposal = proposal(&mut config, 60);
    assert!(proposal.approve(&mut config, key(1), 100, 101).unwrap());
    assert!(!proposal.approve(&mut config, key(1), 100, 102).unwrap());
    assert_eq!(
        (proposal.approvals, config.reserved, proposal.status),
        (1, 0, CampaignStatus::Pending)
    );
    assert!(proposal.approve(&mut config, key(2), 100, 102).unwrap());
    assert!(!proposal.approve(&mut config, key(2), 100, 103).unwrap());
    assert_eq!(
        (proposal.approvals, config.reserved, proposal.status),
        (3, 60, CampaignStatus::Approved)
    );
    assert!(proposal.approve(&mut config, key(3), 100, 103).is_err());
}

#[test]
fn threshold_reserves_only_free_actual_balance_and_failed_vote_is_atomic() {
    let mut config = config();
    let mut first = proposal(&mut config, 60);
    let mut second = proposal(&mut config, 50);
    approve(&mut config, &mut first, 100);
    second.approve(&mut config, key(1), 100, 101).unwrap();
    assert!(second.approve(&mut config, key(2), 100, 102).is_err());
    assert_eq!(
        (config.reserved, second.approvals, second.status),
        (60, 1, CampaignStatus::Pending)
    );
    second.approve(&mut config, key(2), 110, 102).unwrap();
    assert_eq!(config.reserved, 110);
}

#[test]
fn no_approval_no_early_execution_and_delay_starts_at_quorum() {
    let mut config = config();
    let mut proposal = proposal(&mut config, 60);
    assert!(proposal.execution_budget(&config, 100, 120).is_err());
    proposal.approve(&mut config, key(1), 100, 200).unwrap();
    proposal.approve(&mut config, key(2), 100, 201).unwrap();
    assert_eq!((proposal.approved_at, proposal.execute_after), (201, 211));
    assert!(proposal.execution_budget(&config, 100, 210).is_err());
    assert_eq!(proposal.execution_budget(&config, 100, 211).unwrap(), 0);
    assert!(proposal.execution_budget(&config, 100, 400).is_err());
}

#[test]
fn too_late_quorum_does_not_lock_an_unexecutable_reservation() {
    let mut config = config();
    let mut proposal = proposal(&mut config, 60);
    proposal.approve(&mut config, key(1), 100, 380).unwrap();
    assert!(proposal.approve(&mut config, key(2), 100, 390).is_err());
    assert_eq!(
        (config.reserved, proposal.approvals, proposal.status),
        (0, 1, CampaignStatus::Pending)
    );
    assert!(proposal.approve(&mut config, key(2), 100, 400).is_err());
}

#[test]
fn execution_preserves_other_reserved_obligations_and_cannot_replay() {
    let mut config = config();
    let mut first = proposal(&mut config, 60);
    let mut second = proposal(&mut config, 40);
    approve(&mut config, &mut first, 100);
    approve(&mut config, &mut second, 100);
    assert!(first.execution_budget(&config, 99, 120).is_err());
    let remainder = first.execution_budget(&config, 100, 120).unwrap();
    // Handler applies these only after its successful transfer_checked CPI.
    config.reserved = remainder;
    first.status = CampaignStatus::Executed;
    assert_eq!(config.reserved, 40);
    assert!(first.execution_budget(&config, 40, 120).is_err());
    assert!(first.expire(&mut config, 401).is_err());
    assert_eq!(second.execution_budget(&config, 40, 120).unwrap(), 0);
}

#[test]
fn pending_drafts_do_not_lock_tokens_and_expiry_releases_approved_amount_once() {
    let mut config = config();
    let mut approved = proposal(&mut config, 60);
    let mut draft = proposal(&mut config, 900);
    approve(&mut config, &mut approved, 100);
    assert_eq!(config.available(100).unwrap(), 40);
    assert!(approved.expire(&mut config, 399).is_err());
    draft.expire(&mut config, 400).unwrap();
    assert_eq!(config.reserved, 60);
    approved.expire(&mut config, 400).unwrap();
    assert_eq!(config.reserved, 0);
    assert!(approved.expire(&mut config, 401).is_err());
    assert!(approved.execution_budget(&config, 100, 401).is_err());
    assert!(approved.approve(&mut config, key(1), 100, 401).is_err());
}

#[test]
fn insolvency_or_reserved_underflow_never_rewrites_obligations() {
    let mut config = config();
    let mut proposal = proposal(&mut config, 60);
    approve(&mut config, &mut proposal, 100);
    assert!(config.available(59).is_err());
    assert!(proposal.execution_budget(&config, 59, 120).is_err());
    assert_eq!(
        (config.reserved, proposal.status),
        (60, CampaignStatus::Approved)
    );
    // Corrupt-state defense is explicit even though no instruction can create it.
    config.reserved = 59;
    assert!(proposal.execution_budget(&config, 100, 120).is_err());
    assert!(proposal.expire(&mut config, 400).is_err());
    assert_eq!(
        (config.reserved, proposal.status),
        (59, CampaignStatus::Approved)
    );
}

#[test]
fn maximum_token_balance_is_safe_and_cannot_be_overcommitted() {
    let mut config = config();
    let mut full = proposal(&mut config, u64::MAX);
    approve(&mut config, &mut full, u64::MAX);
    assert_eq!(config.reserved, u64::MAX);
    assert_eq!(config.available(u64::MAX).unwrap(), 0);
    let mut extra = proposal(&mut config, 1);
    extra.approve(&mut config, key(1), u64::MAX, 101).unwrap();
    assert!(extra.approve(&mut config, key(2), u64::MAX, 102).is_err());
    assert_eq!((extra.approvals, config.reserved), (1, u64::MAX));
    assert_eq!(full.execution_budget(&config, u64::MAX, 120).unwrap(), 0);
    full.expire(&mut config, 400).unwrap();
    assert_eq!(config.available(u64::MAX).unwrap(), u64::MAX);
}

#[test]
fn a_later_campaign_reuses_only_unspent_tokens_and_needs_fresh_explicit_approvals() {
    let mut config = config();
    let mut first = proposal(&mut config, 60);
    approve(&mut config, &mut first, 100);
    config.reserved = first.execution_budget(&config, 100, 120).unwrap();
    first.status = CampaignStatus::Executed;
    let later_terms = CampaignTerms {
        not_before: 131,
        ..terms(1, 40)
    };
    let mut later = CampaignProposal::create(
        &mut config,
        key(20),
        key(1),
        key(21),
        key(22),
        later_terms,
        121,
        201,
    )
    .unwrap();
    assert_eq!((later.nonce, later.approvals, config.reserved), (1, 0, 0));
    assert!(later.execution_budget(&config, 40, 120).is_err());
    later.approve(&mut config, key(1), 40, 122).unwrap();
    assert!(later.execution_budget(&config, 40, 140).is_err());
    later.approve(&mut config, key(2), 40, 123).unwrap();
    assert!(later.execution_budget(&config, 40, 132).is_err());
    assert_eq!(later.execution_budget(&config, 40, 133).unwrap(), 0);
    assert!(first.execution_budget(&config, 40, 140).is_err());
}
