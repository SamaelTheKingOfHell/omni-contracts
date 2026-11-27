//! Canonical fungible identity is committed before the last mint authority is revoked.
use crate::{contexts::Initialize, errors::LaunchError};
use anchor_lang::prelude::*;
use mpl_token_metadata::{
    accounts::Metadata,
    instructions::{CreateMetadataAccountV3Cpi, CreateMetadataAccountV3CpiAccounts,
        CreateMetadataAccountV3InstructionArgs},
    types::{DataV2, Key, TokenStandard},
};

pub const TOKEN_NAME: &str = "Omnilore Protocol";
pub const TOKEN_SYMBOL: &str = "OMNI";
pub const MAX_METADATA_URI: usize = 200;

/// A content address prevents later gateway retargeting; upload bytes need separate approval.
pub fn validate_uri(uri: &str) -> Result<()> {
    require!(uri.len() <= MAX_METADATA_URI
        && omni_founder_rewards::metadata_uri::immutable_uri(uri), LaunchError::Metadata);
    Ok(())
}

/// Reject every mutable or nonfungible identity, including a substituted update authority.
pub fn validate_state(metadata: &Metadata, mint: Pubkey, launch: Pubkey, uri: &str) -> Result<()> {
    require!(metadata.key == Key::MetadataV1 && metadata.mint == mint
        && metadata.update_authority == launch && !metadata.is_mutable
        && metadata.name.trim_end_matches('\0') == TOKEN_NAME
        && metadata.symbol.trim_end_matches('\0') == TOKEN_SYMBOL
        && metadata.uri.trim_end_matches('\0') == uri
        && metadata.token_standard == Some(TokenStandard::Fungible)
        && metadata.seller_fee_basis_points == 0 && metadata.creators.is_none()
        && metadata.collection.is_none() && metadata.uses.is_none()
        && metadata.collection_details.is_none() && metadata.programmable_config.is_none(),
        LaunchError::Metadata);
    Ok(())
}

/// CPI uses the still-authorized launch PDA, then authenticates the created immutable state.
pub fn create_and_verify<'info>(accounts: &Initialize<'info>, uri: &str,
    signer: &[&[&[u8]]]) -> Result<()> {
    let program = accounts.metadata_program.to_account_info();
    let metadata = accounts.metadata.to_account_info();
    let mint = accounts.mint.to_account_info();
    let launch = accounts.launch.to_account_info();
    let payer = accounts.initializer.to_account_info();
    let system = accounts.system_program.to_account_info();
    CreateMetadataAccountV3Cpi::new(&program, CreateMetadataAccountV3CpiAccounts {
        metadata: &metadata, mint: &mint, mint_authority: &launch, payer: &payer,
        update_authority: (&launch, true), system_program: &system, rent: None,
    }, CreateMetadataAccountV3InstructionArgs {
        data: DataV2 { name: TOKEN_NAME.to_owned(), symbol: TOKEN_SYMBOL.to_owned(),
            uri: uri.to_owned(), seller_fee_basis_points: 0, creators: None,
            collection: None, uses: None },
        is_mutable: false, collection_details: None,
    }).invoke_signed(signer)?;
    require_keys_eq!(*metadata.owner, mpl_token_metadata::ID, LaunchError::Metadata);
    let state = Metadata::safe_deserialize(&metadata.try_borrow_data()?)
        .map_err(|_| error!(LaunchError::Metadata))?;
    validate_state(&state, *mint.key, *launch.key, uri)
}
