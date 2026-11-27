use crate::metadata::{validate_state, validate_uri, TOKEN_NAME, TOKEN_SYMBOL};
use anchor_lang::prelude::Pubkey;
use mpl_token_metadata::{accounts::Metadata, types::{Key, TokenStandard}};

const URI: &str = "ipfs://bafybeigdyrzt5sfp7udm7hu76uh7y26nf3g2urnw7k6c53m2ta7pgnwe7e/token.json";

fn metadata(mint: Pubkey, launch: Pubkey) -> Metadata {
    Metadata { key: Key::MetadataV1, update_authority: launch, mint,
        name: TOKEN_NAME.to_owned(), symbol: TOKEN_SYMBOL.to_owned(), uri: URI.to_owned(),
        seller_fee_basis_points: 0, creators: None, primary_sale_happened: false,
        is_mutable: false, edition_nonce: Some(254), token_standard: Some(TokenStandard::Fungible),
        collection: None, uses: None, collection_details: None, programmable_config: None }
}

#[test]
fn immutable_fungible_identity_cannot_change_authority_or_standard() {
    let mint = Pubkey::new_unique(); let launch = Pubkey::new_unique();
    let mut state = metadata(mint, launch);
    assert!(validate_state(&state, mint, launch, URI).is_ok());
    state.is_mutable = true;
    assert!(validate_state(&state, mint, launch, URI).is_err());
    state.is_mutable = false; state.update_authority = Pubkey::new_unique();
    assert!(validate_state(&state, mint, launch, URI).is_err());
    state.update_authority = launch; state.token_standard = Some(TokenStandard::FungibleAsset);
    assert!(validate_state(&state, mint, launch, URI).is_err());
}

#[test]
fn fungible_identity_accepts_protocol_name_and_rejects_previous_name() {
    let mint = Pubkey::new_unique(); let launch = Pubkey::new_unique();
    let mut state = metadata(mint, launch);
    state.name = "Omnilore Protocol".to_owned();
    assert!(validate_state(&state, mint, launch, URI).is_ok());
    state.name = "Omnilore".to_owned();
    assert!(validate_state(&state, mint, launch, URI).is_err());
}

#[test]
fn metadata_uses_only_bounded_immutable_content_addresses() {
    assert!(validate_uri(URI).is_ok());
    for value in ["https://omnilore.ink/token.json", "ipns://name", "ar://short", ""] {
        assert!(validate_uri(value).is_err());
    }
    assert!(validate_uri(&format!("{}?v=2", URI)).is_err());
}
