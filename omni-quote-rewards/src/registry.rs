use crate::{core_assets,errors::QuoteError,math,registry_contexts::*,state::*,transfer};
use anchor_lang::prelude::*;
use solana_program::hash::hashv;

/// The fixed-width leaf binds chain campaign, graduation evidence, original holdings and exact NFT.
pub fn founder_leaf(config:Pubkey,c:&QuoteConfig,wallet:Pubkey,weight:u64,asset:Pubkey)->[u8;32] {
    hashv(&[b"OMNI_QUOTE_FOUNDER_V1",config.as_ref(),c.launch.as_ref(),c.source_program.as_ref(),
        &c.cutoff_slot.to_le_bytes(),&c.snapshot_digest,&c.exclusions_digest,wallet.as_ref(),
        &weight.to_le_bytes(),asset.as_ref(),&hashv(&[c.metadata_uri.as_bytes()]).to_bytes()]).to_bytes()
}

/// Bounds every proved positive holding against the immutable final denominator and NFT count.
pub fn next_mint(c:&QuoteConfig,weight:u64)->Result<(u32,u64)> {
    require!(c.root_set && c.collection_created && !c.sealed,QuoteError::FoundingClosed);
    require!(weight>0,QuoteError::InvalidSnapshot);
    let count=c.minted_count.checked_add(1).ok_or(QuoteError::Arithmetic)?;
    let total=math::add(c.minted_weight,weight)?;
    require!(count<=c.expected_count && total<=c.expected_weight,QuoteError::InvalidSnapshot);
    Ok((count,total))
}

/// Creates each original holder's permanent debt record and logo NFT once from the approved proof.
pub fn mint(ctx:Context<MintFounder>,args:MintFounderArgs)->Result<()> {
    let c=&ctx.accounts.config;
    let (count,weight)=next_mint(c,args.weight)?;
    let wallet=ctx.accounts.original_wallet.key();let asset=ctx.accounts.asset.key();let key=c.key();
    require!(wallet!=Pubkey::default(),QuoteError::InvalidSnapshot);
    let leaf=founder_leaf(key,c,wallet,args.weight,asset);
    require!(omni_founder_rewards::registry::verify_proof(leaf,&args.proof,c.root),QuoteError::InvalidProof);
    core_assets::mint_asset(ctx.accounts,ctx.bumps.asset)?;
    let record=&mut ctx.accounts.founder_record;
    record.config=key;record.original_wallet=wallet;record.asset=asset;record.weight=args.weight;
    record.claimed=0;record.metadata_uri_hash=hashv(&[c.metadata_uri.as_bytes()]).to_bytes();
    record.bump=ctx.bumps.founder_record;
    let c=&mut ctx.accounts.config;c.minted_count=count;c.minted_weight=weight;
    emit!(crate::FounderMinted{config:key,original_wallet:wallet,asset,weight:args.weight});
    Ok(())
}

/// Permanently ends issuance only after the exact independently approved count and weight exist.
pub fn seal(ctx:Context<SealFounders>)->Result<()> {
    let c=&mut ctx.accounts.config;
    require!(c.root_set && c.collection_created && !c.sealed
        && c.minted_count==c.expected_count && c.minted_weight==c.expected_weight,
        QuoteError::FoundingClosed);
    c.sealed=true;
    emit!(crate::FoundersSealed{config:c.key(),weight:c.expected_weight,count:c.expected_count});
    Ok(())
}

/// Pays fixed-weight lifetime entitlement to the exact NFT's current owner; transfers retain debt.
pub fn claim(ctx:Context<ClaimFounder>)->Result<()> {
    let c=&mut ctx.accounts.config;
    require!(c.sealed,QuoteError::FoundingClosed);
    let record=&mut ctx.accounts.founder_record;
    let asset=ctx.accounts.asset.to_account_info();
    omni_founder_rewards::core_assets::validate_collection(&ctx.accounts.collection.to_account_info(),c.collection,c.key())?;
    omni_founder_rewards::core_assets::validate_asset_owner(&asset,record.asset,c.collection,ctx.accounts.owner.key())?;
    omni_founder_rewards::core_assets::validate_asset_uri(&asset,record.metadata_uri_hash)?;
    let amount=omni_revenue_core::founders::founder_claimable(c.founder_received,record.weight,
        c.expected_weight,record.claimed).map_err(|_|error!(QuoteError::Arithmetic))?;
    require!(amount>0,QuoteError::NothingToClaim);
    let liability=c.founder_received.checked_sub(c.founder_paid).ok_or(QuoteError::Insolvent)?;
    require!(ctx.accounts.founder_vault.amount>=liability && amount<=liability,QuoteError::Insolvent);
    record.claimed=math::add(record.claimed,amount)?;c.founder_paid=math::add(c.founder_paid,amount)?;
    transfer::from_config(c,&ctx.accounts.founder_vault,&ctx.accounts.quote_mint,
        &ctx.accounts.owner_quote,&ctx.accounts.token_program,amount)?;
    emit!(crate::FounderQuoteClaimed{config:c.key(),asset:record.asset,owner:ctx.accounts.owner.key(),amount});
    Ok(())
}
