use super::accounts::*;
use super::*;

#[test]
fn actual_anchor_account_validators_accept_only_canonical_fixture_shapes() {
    let f = Fixture::new();
    validate_record(f.record_accounts()).unwrap();
    validate_claim(f.claim_accounts()).unwrap();
}

#[test]
fn recording_rejects_unsigned_or_substituted_collectors() {
    let f = Fixture::new();
    let mut a = f.record_accounts();
    a[0].is_signer = false;
    assert!(validate_record(a).is_err());
    let mut a = f.record_accounts();
    a[0] = info(key(99), System::id(), vec![], true, false);
    assert!(validate_record(a).is_err());
    let mut f = Fixture::new();
    f.config.collector = key(99);
    assert!(validate_record(f.record_accounts()).is_err());
}

#[test]
fn recording_rejects_foreign_config_epoch_or_reward_vault_owners() {
    let f = Fixture::new();
    for i in 1..=3 {
        let mut a = f.record_accounts();
        let address = *a[i].key;
        let bytes = a[i].try_borrow_data().unwrap().to_vec();
        a[i] = info(address, key(99), bytes, false, true);
        assert!(validate_record(a).is_err(), "foreign owner index {i}");
    }
}

#[test]
fn recording_rejects_forged_epoch_and_cross_config_reward_vault() {
    let mut f = Fixture::new();
    f.epoch.index = 1;
    assert!(validate_record(f.record_accounts()).is_err());
    let f = Fixture::new();
    let mut a = f.record_accounts();
    a[3] = info(
        f.vault_key,
        crate::ID,
        serialized(&RewardVault {
            config: key(99),
            bump: f.config.reward_bump,
        }),
        false,
        true,
    );
    assert!(validate_record(a).is_err());
    let mut a = f.record_accounts();
    a[3] = info(
        key(99),
        crate::ID,
        serialized(&RewardVault {
            config: f.config_key,
            bump: f.config.reward_bump,
        }),
        false,
        true,
    );
    assert!(validate_record(a).is_err());
}

#[test]
fn recording_requires_writable_config_epoch_and_vault() {
    let f = Fixture::new();
    for i in 1..=3 {
        let mut a = f.record_accounts();
        a[i].is_writable = false;
        assert!(validate_record(a).is_err(), "readonly index {i}");
    }
}

#[test]
fn claims_require_actual_position_owner_signature_and_exact_position_identity() {
    let f = Fixture::new();
    let mut a = f.claim_accounts();
    a[0].is_signer = false;
    assert!(validate_claim(a).is_err());
    let mut a = f.claim_accounts();
    a[0] = info(key(99), System::id(), vec![], true, true);
    assert!(validate_claim(a).is_err());
    let mut f = Fixture::new();
    f.position.owner = key(99);
    assert!(validate_claim(f.claim_accounts()).is_err());
}

#[test]
fn claims_cannot_substitute_another_position_receipt_or_epoch() {
    let mut f = Fixture::new();
    f.receipt.owner = key(99);
    assert!(validate_claim(f.claim_accounts()).is_err());
    let mut f = Fixture::new();
    f.receipt.position = key(99);
    assert!(validate_claim(f.claim_accounts()).is_err());
    let mut f = Fixture::new();
    f.receipt.index = 1;
    assert!(validate_claim(f.claim_accounts()).is_err());
    let mut f = Fixture::new();
    f.epoch.config = key(99);
    assert!(validate_claim(f.claim_accounts()).is_err());
}

#[test]
fn claims_require_writable_receipt_and_actual_program_owned_sol_vault() {
    let f = Fixture::new();
    for i in [0, 1, 3, 4, 5] {
        let mut a = f.claim_accounts();
        a[i].is_writable = false;
        assert!(validate_claim(a).is_err(), "readonly index {i}");
    }
    let mut a = f.claim_accounts();
    let bytes = a[5].try_borrow_data().unwrap().to_vec();
    a[5] = info(f.vault_key, key(99), bytes, false, true);
    assert!(validate_claim(a).is_err());
}
