use super::*;

#[test]
fn requires_at_least_two_distinct_nonzero_signers_and_real_threshold() {
    for (signers, threshold) in [
        (vec![key(1)], 1),
        (vec![key(1), key(2)], 1),
        (vec![key(1), key(1)], 2),
        (vec![key(1), Pubkey::default()], 2),
        (vec![key(1), key(2)], 3),
        ((1..=9).map(key).collect(), 2),
    ] {
        assert!(
            ReserveConfig::create(key(1), key(9), key(10), &signers, threshold, 10, 1000, 200)
                .is_err()
        );
    }
    assert!(
        ReserveConfig::create(key(1), key(9), key(10), &[key(2), key(3)], 2, 10, 1000, 200)
            .is_err()
    );
}

#[test]
fn eight_distinct_signers_have_nonoverlapping_bits() {
    let signers: Vec<_> = (1..=8).map(key).collect();
    let config =
        ReserveConfig::create(key(1), key(9), key(10), &signers, 8, 10, 1000, 200).unwrap();
    assert_eq!(
        signers
            .iter()
            .map(|signer| config.signer_bit(signer).unwrap())
            .fold(0, |mask, bit| mask | bit),
        255
    );
    assert!(config.signer_bit(&key(99)).is_err());
}

#[test]
fn requires_a_finite_positive_postapproval_delay_and_lifetime() {
    for (delay, lifetime) in [(0, 100), (10, 10), (20, 10), (10, u64::MAX)] {
        assert!(ReserveConfig::create(
            key(1),
            key(9),
            key(10),
            &[key(1), key(2)],
            2,
            delay,
            lifetime,
            200
        )
        .is_err());
    }
}

#[test]
fn drafts_bind_every_term_without_reserving_or_implicitly_approving() {
    let mut config = config();
    let proposal = proposal(&mut config, 50);
    assert_eq!(
        (config.next_nonce, config.reserved, proposal.approvals),
        (1, 0, 0)
    );
    assert_eq!(proposal.reserve, key(20));
    assert_eq!(proposal.mint, key(9));
    assert_eq!(
        (proposal.recipient, proposal.recipient_owner),
        (key(21), key(22))
    );
    assert_eq!(
        (proposal.campaign_id, proposal.terms_hash),
        ([11; 32], [12; 32])
    );
    assert_eq!(
        (
            proposal.amount,
            proposal.nonce,
            proposal.not_before,
            proposal.expires_at
        ),
        (50, 0, 110, 400)
    );
    assert_eq!(proposal.status, CampaignStatus::Pending);
}

#[test]
fn an_unconfigured_proposer_or_approver_cannot_mutate_state() {
    let mut config = config();
    assert!(CampaignProposal::create(
        &mut config,
        key(20),
        key(99),
        key(21),
        key(22),
        terms(0, 50),
        100,
        201
    )
    .is_err());
    assert_eq!(config.next_nonce, 0);
    let mut proposal = proposal(&mut config, 50);
    assert!(proposal.approve(&mut config, key(99), 100, 101).is_err());
    assert_eq!((proposal.approvals, config.reserved), (0, 0));
}

#[test]
fn draft_rejects_stale_nonce_empty_hashes_self_destination_and_invalid_times() {
    let invalid = [
        CampaignTerms {
            nonce: 1,
            ..terms(0, 1)
        },
        CampaignTerms {
            campaign_id: [0; 32],
            ..terms(0, 1)
        },
        CampaignTerms {
            terms_hash: [0; 32],
            ..terms(0, 1)
        },
        terms(0, 0),
        CampaignTerms {
            not_before: 109,
            ..terms(0, 1)
        },
        CampaignTerms {
            expires_at: 110,
            ..terms(0, 1)
        },
        CampaignTerms {
            expires_at: 1101,
            ..terms(0, 1)
        },
    ];
    for terms in invalid {
        let mut config = config();
        assert!(CampaignProposal::create(
            &mut config,
            key(20),
            key(1),
            key(21),
            key(22),
            terms,
            100,
            201
        )
        .is_err());
        assert_eq!((config.next_nonce, config.reserved), (0, 0));
    }
    for (recipient, owner) in [
        (key(10), key(22)),
        (key(21), key(20)),
        (Pubkey::default(), key(22)),
        (key(21), Pubkey::default()),
    ] {
        assert!(CampaignProposal::create(
            &mut config(),
            key(20),
            key(1),
            recipient,
            owner,
            terms(0, 1),
            100,
            201
        )
        .is_err());
    }
}

#[test]
fn nonce_or_time_overflow_fails_without_consuming_nonce() {
    let mut config = config();
    config.next_nonce = u64::MAX;
    assert!(CampaignProposal::create(
        &mut config,
        key(20),
        key(1),
        key(21),
        key(22),
        terms(u64::MAX, 1),
        100,
        201
    )
    .is_err());
    assert_eq!(config.next_nonce, u64::MAX);
    let mut config = super::config();
    assert!(CampaignProposal::create(
        &mut config,
        key(20),
        key(1),
        key(21),
        key(22),
        terms(0, 1),
        i64::MAX,
        201
    )
    .is_err());
    assert_eq!(config.next_nonce, 0);
}

#[test]
fn anchor_accounts_fit_the_exact_allocated_space() {
    let mut config = config();
    let proposal = proposal(&mut config, 50);
    let mut config_bytes = Vec::new();
    config.try_serialize(&mut config_bytes).unwrap();
    assert_eq!(config_bytes.len(), 8 + ReserveConfig::INIT_SPACE);
    assert_eq!(config_bytes.len(), 395);
    let mut proposal_bytes = Vec::new();
    proposal.try_serialize(&mut proposal_bytes).unwrap();
    assert_eq!(proposal_bytes.len(), 8 + CampaignProposal::INIT_SPACE);
    assert_eq!(proposal_bytes.len(), 259);
}
