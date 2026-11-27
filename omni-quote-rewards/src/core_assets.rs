use crate::{errors::QuoteError,registry_contexts::*};
use anchor_lang::prelude::*;
use mpl_core::{instructions::{CreateCollectionV2CpiBuilder,CreateV2CpiBuilder},
    types::{AddBlocker,ImmutableMetadata,Plugin,PluginAuthority,PluginAuthorityPair}};

fn immutable_plugins()->Vec<PluginAuthorityPair> {
    vec![PluginAuthorityPair{plugin:Plugin::ImmutableMetadata(ImmutableMetadata{}),authority:Some(PluginAuthority::None)},
        PluginAuthorityPair{plugin:Plugin::AddBlocker(AddBlocker{}),authority:Some(PluginAuthority::None)}]
}

/// Creates the sole immutable original-logo collection after governance commits final holdings.
pub fn create_collection(ctx:Context<CreateCollection>) -> Result<()> {
    let c=&ctx.accounts.config;
    require!(c.root_set && !c.collection_created && !c.sealed,QuoteError::FoundingClosed);
    let key=c.key();let bump=[c.bump];let collection_bump=[c.collection_bump];
    let seeds:&[&[u8]]=&[b"quote-rewards",c.launch.as_ref(),&bump];
    let collection_seeds:&[&[u8]]=&[b"collection",key.as_ref(),&collection_bump];
    let core=ctx.accounts.core_program.to_account_info();let collection=ctx.accounts.collection.to_account_info();
    let authority=c.to_account_info();let payer=ctx.accounts.payer.to_account_info();
    let system=ctx.accounts.system_program.to_account_info();
    CreateCollectionV2CpiBuilder::new(&core).collection(&collection).update_authority(Some(&authority))
        .payer(&payer).system_program(&system).name("OMNI — Founder's Collection".to_owned())
        .uri(c.metadata_uri.clone()).plugins(immutable_plugins()).invoke_signed(&[seeds,collection_seeds])?;
    ctx.accounts.config.collection_created=true;
    Ok(())
}

/// Mints a proved owner-transferable NFT, with immutable original-logo metadata and no delegate.
pub fn mint_asset(accounts:&MintFounder,asset_bump:u8) -> Result<()> {
    let c=&accounts.config;let key=c.key();let wallet=accounts.original_wallet.key();
    omni_founder_rewards::core_assets::validate_collection(&accounts.collection.to_account_info(),c.collection,key)?;
    let bump=[c.bump];let asset_bump=[asset_bump];
    let seeds:&[&[u8]]=&[b"quote-rewards",c.launch.as_ref(),&bump];
    let asset_seeds:&[&[u8]]=&[b"asset",key.as_ref(),wallet.as_ref(),&asset_bump];
    let core=accounts.core_program.to_account_info();let asset=accounts.asset.to_account_info();
    let collection=accounts.collection.to_account_info();let authority=c.to_account_info();
    let payer=accounts.payer.to_account_info();let owner=accounts.original_wallet.to_account_info();
    let system=accounts.system_program.to_account_info();
    CreateV2CpiBuilder::new(&core).asset(&asset).collection(Some(&collection)).authority(Some(&authority))
        .payer(&payer).owner(Some(&owner)).system_program(&system).name("OMNI Founder".to_owned())
        .uri(c.metadata_uri.clone()).plugins(immutable_plugins()).invoke_signed(&[seeds,asset_seeds])?;
    Ok(())
}
