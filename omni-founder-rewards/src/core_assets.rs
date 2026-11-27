use crate::{contexts::*, errors::FounderError, governance, state::*};
use anchor_lang::prelude::*;
use mpl_core::{
    accounts::{BaseAssetV1, BaseCollectionV1},
    instructions::{CreateCollectionV2CpiBuilder, CreateV2CpiBuilder},
    types::{
        AddBlocker, ImmutableMetadata, Key as CoreKey, Plugin, PluginAuthority,
        PluginAuthorityPair, UpdateAuthority,
    },
};

fn immutable_plugins() -> Vec<PluginAuthorityPair> {
    vec![
        PluginAuthorityPair {
            plugin: Plugin::ImmutableMetadata(ImmutableMetadata {}),
            authority: Some(PluginAuthority::None),
        },
        PluginAuthorityPair {
            plugin: Plugin::AddBlocker(AddBlocker {}),
            authority: Some(PluginAuthority::None),
        },
    ]
}

/// Creates one official collection with irreversible metadata/add-plugin protections through Core CPI.
pub fn create_collection(ctx: Context<CreateCollection>) -> Result<()> {
    governance::authorize(
        &ctx.accounts.collector,
        &ctx.accounts.authority.to_account_info(),
        ctx.remaining_accounts,
    )?;
    let c = &ctx.accounts.collector;
    require!(
        !c.collection_created && !c.sealed,
        FounderError::FoundingClosed
    );
    let key = c.key();
    let genesis = c.genesis;
    let bump = [c.bump];
    let collection_bump = [c.collection_bump];
    let authority_seeds: &[&[u8]] = &[b"collector", genesis.as_ref(), &bump];
    let collection_seeds: &[&[u8]] = &[b"collection", key.as_ref(), &collection_bump];
    let core = ctx.accounts.core_program.to_account_info();
    let collection = ctx.accounts.collection.to_account_info();
    let authority = c.to_account_info();
    let payer = ctx.accounts.authority.to_account_info();
    let system = ctx.accounts.system_program.to_account_info();
    CreateCollectionV2CpiBuilder::new(&core)
        .collection(&collection)
        .update_authority(Some(&authority))
        .payer(&payer)
        .system_program(&system)
        .name(COLLECTION_NAME.to_owned())
        .uri(c.collection_uri.clone())
        .plugins(immutable_plugins())
        .invoke_signed(&[authority_seeds, collection_seeds])?;
    ctx.accounts.collector.collection_created = true;
    Ok(())
}

/// Creates an owner-transferable asset; no freeze, transfer or burn delegate is introduced.
pub fn mint_asset(accounts: &MintFounder, metadata_uri: String, asset_bump: u8) -> Result<()> {
    let c = &accounts.collector;
    let key = c.key();
    let genesis = c.genesis;
    let wallet = accounts.original_wallet.key();
    let authority_bump = [c.bump];
    let asset_bump = [asset_bump];
    let authority_seeds: &[&[u8]] = &[b"collector", genesis.as_ref(), &authority_bump];
    let asset_seeds: &[&[u8]] = &[b"asset", key.as_ref(), wallet.as_ref(), &asset_bump];
    let core = accounts.core_program.to_account_info();
    let asset = accounts.asset.to_account_info();
    let collection = accounts.collection.to_account_info();
    let authority = c.to_account_info();
    let payer = accounts.payer.to_account_info();
    let owner = accounts.original_wallet.to_account_info();
    let system = accounts.system_program.to_account_info();
    validate_collection(&collection, c.collection, key)?;
    CreateV2CpiBuilder::new(&core)
        .asset(&asset)
        .collection(Some(&collection))
        .authority(Some(&authority))
        .payer(&payer)
        .owner(Some(&owner))
        // Core inherits the update authority from the collection; supplying both is invalid.
        .system_program(&system)
        .name("OMNI Founder".to_owned())
        .uri(metadata_uri)
        .plugins(immutable_plugins())
        .invoke_signed(&[authority_seeds, asset_seeds])?;
    Ok(())
}

/// Requires the canonical collection's actual Core-program-owned state and fixed update authority.
pub fn validate_collection(
    collection: &AccountInfo,
    expected: Pubkey,
    authority: Pubkey,
) -> Result<()> {
    require_keys_eq!(*collection.key, expected, FounderError::InvalidAsset);
    require_keys_eq!(*collection.owner, mpl_core::ID, FounderError::InvalidAsset);
    let decoded = BaseCollectionV1::from_bytes(&collection.try_borrow_data()?)
        .map_err(|_| error!(FounderError::InvalidAsset))?;
    require!(
        decoded.key == CoreKey::CollectionV1 && decoded.update_authority == authority,
        FounderError::InvalidAsset
    );
    Ok(())
}

/// Verifies current ownership, exact entitlement asset, and authorized collection on every claim.
pub fn validate_asset_owner(
    asset: &AccountInfo,
    expected: Pubkey,
    collection: Pubkey,
    claimant: Pubkey,
) -> Result<()> {
    require_keys_eq!(*asset.key, expected, FounderError::InvalidAsset);
    require_keys_eq!(*asset.owner, mpl_core::ID, FounderError::InvalidAsset);
    let decoded = BaseAssetV1::from_bytes(&asset.try_borrow_data()?)
        .map_err(|_| error!(FounderError::InvalidAsset))?;
    require!(
        decoded.key == CoreKey::AssetV1
            && decoded.owner == claimant
            && decoded.update_authority == UpdateAuthority::Collection(collection),
        FounderError::InvalidAsset
    );
    Ok(())
}

/// Metadata must still match the immutable URI commitment from the approved snapshot.
pub fn validate_asset_uri(asset: &AccountInfo, expected_hash: [u8; 32]) -> Result<()> {
    let decoded = BaseAssetV1::from_bytes(&asset.try_borrow_data()?)
        .map_err(|_| error!(FounderError::InvalidAsset))?;
    require!(
        solana_program::hash::hashv(&[decoded.uri.as_bytes()]).to_bytes() == expected_hash,
        FounderError::InvalidAsset
    );
    Ok(())
}
