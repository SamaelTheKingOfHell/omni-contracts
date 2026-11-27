//! Deterministic host fixtures exercise policy; they do not establish Genesis eligibility.
use anchor_lang::prelude::{AccountInfo, Pubkey};
use omni_founder_rewards::{
    governance::{authorize, validate_uri, verify_approvals},
    registry::*,
    state::*,
};

fn collector() -> Collector {
    Collector {
        genesis: Pubkey::new_unique(),
        campaign: [4; 32],
        funding_end: 100,
        collection: Pubkey::new_unique(),
        treasury_receiver: Pubkey::new_unique(),
        staking_receiver: Pubkey::new_unique(),
        governors: [Pubkey::default(); MAX_GOVERNORS],
        governor_count: 2,
        threshold: 2,
        bump: 1,
        founder_vault_bump: 2,
        collection_bump: 3,
        sealed: false,
        root_set: false,
        collection_created: false,
        fixture_metadata: true,
        merkle_root: [0; 32],
        expected_weight: 0,
        expected_count: 0,
        minted_weight: 0,
        minted_count: 0,
        founder_claimed_total: 0,
        revenue: RevenueCounters::default(),
        collection_uri: "fixture://collection".into(),
    }
}

#[test]
fn actual_unique_threshold_cannot_be_inflated_by_duplicate_signatures() {
    let a = Pubkey::new_unique();
    let b = Pubkey::new_unique();
    let c = Pubkey::new_unique();
    assert!(verify_approvals(&[a, b, c], 2, &[a, b]).is_ok());
    assert!(verify_approvals(&[a, b, c], 2, &[a, a, a]).is_err());
    assert!(verify_approvals(&[a, b, c], 3, &[a, b]).is_err());
    assert!(verify_approvals(&[a, a], 2, &[a]).is_err());
    assert!(verify_approvals(&[a, Pubkey::default()], 2, &[a, Pubkey::default()]).is_err());
    assert!(verify_approvals(&[a], 1, &[a]).is_err());
    assert!(verify_approvals(&[a, b], 1, &[a, b]).is_err());
    assert!(verify_approvals(&[a, b], 3, &[a, b]).is_err());
    assert!(verify_approvals(
        &[
            a,
            b,
            c,
            Pubkey::new_unique(),
            Pubkey::new_unique(),
            Pubkey::new_unique()
        ],
        2,
        &[a, b]
    )
    .is_err());
}

#[test]
fn unsigned_remaining_accounts_cannot_impersonate_configured_governors() {
    fn signer(key: Pubkey, is_signer: bool) -> AccountInfo<'static> {
        AccountInfo::new(
            Box::leak(Box::new(key)),
            is_signer,
            false,
            Box::leak(Box::new(0)),
            Box::leak(Vec::new().into_boxed_slice()),
            Box::leak(Box::new(Pubkey::default())),
            false,
            0,
        )
    }
    let a = Pubkey::new_unique();
    let b = Pubkey::new_unique();
    let mut c = collector();
    c.governors[0] = a;
    c.governors[1] = b;
    let authority = signer(a, true);
    assert!(authorize(&c, &authority, &[signer(b, false)]).is_err());
    assert!(authorize(&c, &authority, &[signer(a, true)]).is_err());
    assert!(authorize(&c, &authority, &[signer(Pubkey::new_unique(), true)]).is_err());
    assert!(authorize(&c, &authority, &[signer(b, true)]).is_ok());
}

#[test]
fn placeholder_uris_require_explicit_fixture_configuration() {
    for uri in [
        "ipfs://QmYwAPJzv5CZsnAzt8auVZRnGi2C1d2S9QKq6LPnTLwzjB/metadata.json",
        "ipfs://bafybeigdyrzt5sfp7udm7hu76uh7y26nf3g2urnw7k6c53m2ta7pgnwe7e",
        "ar://AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA/metadata.json",
    ] {
        assert!(validate_uri(uri, false).is_ok());
    }
    assert!(validate_uri("fixture://metadata", false).is_err());
    assert!(validate_uri("fixture://metadata", true).is_ok());
    assert!(validate_uri("https://local.example/metadata", true).is_ok());
    for uri in [
        "https://mutable.example/metadata",
        "ipns://mutable-name",
        "ipfs://bafyexample",
        "ipfs://Qm00000000000000000000000000000000000000000000",
        "ar://not-an-immutable-transaction",
        "ar://AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAB",
        "ipfs://bafybeigdyrzt5sfp7udm7hu76uh7y26nf3g2urnw7k6c53m2ta7pgnwe7e/../metadata.json",
        "ipfs://bafybeigdyrzt5sfp7udm7hu76uh7y26nf3g2urnw7k6c53m2ta7pgnwe7e/%2e%2e/file",
        "ar://AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA?version=latest",
        "ar://AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA#metadata",
    ] {
        assert!(
            validate_uri(uri, false).is_err(),
            "unexpected production URI: {uri}"
        );
    }
    for uri in [
        "",
        "file:///private",
        "http://example",
        "javascript:alert(1)",
    ] {
        assert!(validate_uri(uri, true).is_err());
    }
    assert!(validate_uri(&format!("https://{}", "x".repeat(201)), false).is_err());
}

#[test]
fn leaf_binds_every_campaign_contribution_and_asset_input() {
    let c = Pubkey::new_unique();
    let g = Pubkey::new_unique();
    let wallet = Pubkey::new_unique();
    let asset = Pubkey::new_unique();
    let original = founder_leaf(&c, &g, &[1; 32], &wallet, 123, "ipfs://a", &asset);
    let changed = [
        founder_leaf(
            &Pubkey::new_unique(),
            &g,
            &[1; 32],
            &wallet,
            123,
            "ipfs://a",
            &asset,
        ),
        founder_leaf(
            &c,
            &Pubkey::new_unique(),
            &[1; 32],
            &wallet,
            123,
            "ipfs://a",
            &asset,
        ),
        founder_leaf(&c, &g, &[2; 32], &wallet, 123, "ipfs://a", &asset),
        founder_leaf(
            &c,
            &g,
            &[1; 32],
            &Pubkey::new_unique(),
            123,
            "ipfs://a",
            &asset,
        ),
        founder_leaf(&c, &g, &[1; 32], &wallet, 124, "ipfs://a", &asset),
        founder_leaf(&c, &g, &[1; 32], &wallet, 123, "ipfs://b", &asset),
        founder_leaf(
            &c,
            &g,
            &[1; 32],
            &wallet,
            123,
            "ipfs://a",
            &Pubkey::new_unique(),
        ),
    ];
    for leaf in changed {
        assert_ne!(leaf, original);
        assert!(!verify_proof(leaf, &[], original));
    }
    assert!(verify_proof(original, &[], original));
}

#[test]
fn sorted_merkle_proofs_are_domain_separated_bounded_and_tamper_evident() {
    let a = [1; 32];
    let b = [2; 32];
    let c = [3; 32];
    let d = [4; 32];
    let ab = proof_parent(&a, &b);
    let cd = proof_parent(&c, &d);
    let root = proof_parent(&ab, &cd);
    assert_eq!(ab, proof_parent(&b, &a));
    assert!(verify_proof(a, &[b, cd], root));
    assert!(verify_proof(d, &[c, ab], root));
    assert!(!verify_proof(a, &[c, cd], root));
    assert!(!verify_proof(a, &vec![[0; 32]; 33], a));
    let ordinary = solana_program::hash::hashv(&[&a, &b]).to_bytes();
    assert_ne!(ab, ordinary);
}

#[test]
fn snapshot_can_be_approved_only_once_after_end_with_feasible_positive_totals() {
    let mut c = collector();
    let mut args = FoundingRootArgs {
        root: [1; 32],
        expected_weight: 7,
        expected_count: 2,
    };
    assert!(validate_root(&c, &args, 99).is_err());
    assert!(validate_root(&c, &args, 100).is_ok());
    args.expected_weight = 1;
    assert!(validate_root(&c, &args, 100).is_err());
    args.expected_weight = 7;
    args.expected_count = 0;
    assert!(validate_root(&c, &args, 100).is_err());
    args.expected_count = 2;
    args.root = [0; 32];
    assert!(validate_root(&c, &args, 100).is_err());
    args.root = [1; 32];
    c.root_set = true;
    assert!(validate_root(&c, &args, 100).is_err());
    c.root_set = false;
    c.sealed = true;
    assert!(validate_root(&c, &args, 100).is_err());
}

#[test]
fn exact_registry_seal_never_permits_postseal_weight_or_count_dilution() {
    let mut c = collector();
    c.root_set = true;
    c.collection_created = true;
    c.expected_weight = 7;
    c.expected_count = 2;
    assert!(validate_mint(&c, 1, 99).is_err());
    assert!(validate_mint(&c, 0, 100).is_err());
    assert!(validate_mint(&c, 8, 100).is_err());
    assert!(validate_seal(&c).is_err());
    let (count, weight) = validate_mint(&c, 3, 100).unwrap();
    c.minted_count = count;
    c.minted_weight = weight;
    assert!(validate_seal(&c).is_err());
    let (count, weight) = validate_mint(&c, 4, 100).unwrap();
    c.minted_count = count;
    c.minted_weight = weight;
    assert!(validate_seal(&c).is_ok());
    assert!(validate_mint(&c, 1, 100).is_err());
    c.sealed = true;
    assert!(validate_seal(&c).is_err());
    assert!(validate_mint(&c, 1, 100).is_err());
}

#[test]
fn registry_overflows_and_uninitialized_states_fail_closed() {
    let mut c = collector();
    assert!(validate_mint(&c, 1, 100).is_err());
    assert!(validate_seal(&c).is_err());
    c.root_set = true;
    c.collection_created = true;
    c.expected_count = u32::MAX;
    c.minted_count = u32::MAX;
    c.expected_weight = u64::MAX;
    c.minted_weight = u64::MAX;
    assert!(validate_mint(&c, 1, 100).is_err());
    c.minted_count = 0;
    assert!(validate_mint(&c, 1, 100).is_err());
}
