use super::accounts::*;
use super::*;

#[test]
fn generated_anchor_validators_accept_canonical_accounts() {
    let fixture = Fixture::new();
    validate_approve(fixture.approve_accounts()).unwrap();
    validate_execute(fixture.execute_accounts()).unwrap();
}

#[test]
fn generated_validator_rejects_an_unsigned_approval() {
    let fixture = Fixture::new();
    let mut accounts = fixture.approve_accounts();
    accounts[0].is_signer = false;
    assert!(validate_approve(accounts).is_err());
}

#[test]
fn generated_validator_rejects_foreign_config_owner_and_cross_reserve_proposal() {
    let fixture = Fixture::new();
    let mut accounts = fixture.approve_accounts();
    accounts[1] = fixture.reserve_with_owner(key(99));
    assert!(validate_approve(accounts).is_err());
    let mut fixture = Fixture::new();
    fixture.proposal.reserve = key(99);
    assert!(validate_approve(fixture.approve_accounts()).is_err());
}

#[test]
fn generated_validator_rejects_substituted_custody_vault_mint_or_authority() {
    let fixture = Fixture::new();
    for (address, mint, owner) in [
        (key(99), fixture.config.mint, fixture.reserve_key),
        (fixture.config.vault, key(99), fixture.reserve_key),
        (fixture.config.vault, fixture.config.mint, key(99)),
    ] {
        let mut accounts = fixture.execute_accounts();
        accounts[3] = fixture.replace_token(address, mint, owner);
        assert!(
            validate_execute(accounts).is_err(),
            "substitution address={address} mint={mint} owner={owner}"
        );
    }
}

#[test]
fn generated_validator_rejects_destination_account_mint_or_owner_substitution() {
    let fixture = Fixture::new();
    for (address, mint, owner) in [
        (
            key(99),
            fixture.config.mint,
            fixture.proposal.recipient_owner,
        ),
        (
            fixture.proposal.recipient,
            key(99),
            fixture.proposal.recipient_owner,
        ),
        (fixture.proposal.recipient, fixture.config.mint, key(99)),
    ] {
        let mut accounts = fixture.execute_accounts();
        accounts[5] = fixture.replace_token(address, mint, owner);
        assert!(
            validate_execute(accounts).is_err(),
            "substitution address={address} mint={mint} owner={owner}"
        );
    }
}

#[test]
fn generated_validator_rejects_wrong_proposal_pda_and_nonwritable_vault() {
    let mut fixture = Fixture::new();
    fixture.proposal.nonce = 1;
    assert!(validate_execute(fixture.execute_accounts()).is_err());
    let fixture = Fixture::new();
    let mut accounts = fixture.execute_accounts();
    accounts[3].is_writable = false;
    assert!(validate_execute(accounts).is_err());
}
