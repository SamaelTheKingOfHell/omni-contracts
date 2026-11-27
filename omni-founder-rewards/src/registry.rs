use crate::{contexts::*, core_assets, errors::FounderError, governance, state::*};
use anchor_lang::prelude::*;
use solana_program::hash::hashv;

/// Domain-separated fixed-width leaf binds campaign, original funding, URI digest and exact asset identity.
pub fn founder_leaf(
    collector: &Pubkey,
    genesis: &Pubkey,
    campaign: &[u8; 32],
    wallet: &Pubkey,
    contribution: u64,
    metadata_uri: &str,
    asset: &Pubkey,
) -> [u8; 32] {
    let uri_hash = hashv(&[metadata_uri.as_bytes()]).to_bytes();
    hashv(&[
        b"OMNI_FOUNDER_V1",
        collector.as_ref(),
        genesis.as_ref(),
        campaign,
        wallet.as_ref(),
        &contribution.to_le_bytes(),
        &uri_hash,
        asset.as_ref(),
    ])
    .to_bytes()
}

/// Sorted pair hashing is deterministic and uses a separate node domain from entitlement leaves.
pub fn proof_parent(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let (a, b) = if left <= right {
        (left, right)
    } else {
        (right, left)
    };
    hashv(&[b"OMNI_FOUNDER_NODE_V1", a, b]).to_bytes()
}

/// Verifies a bounded proof without trusting metadata JSON or database ownership declarations.
pub fn verify_proof(leaf: [u8; 32], proof: &[[u8; 32]], root: [u8; 32]) -> bool {
    if proof.len() > 32 {
        return false;
    }
    proof
        .iter()
        .fold(leaf, |node, sibling| proof_parent(&node, sibling))
        == root
}

/// Checks the one-time deadline and feasible positive-weight snapshot independently of authorization.
pub fn validate_root(c: &Collector, args: &FoundingRootArgs, now: i64) -> Result<()> {
    require!(!c.root_set && !c.sealed, FounderError::FoundingClosed);
    require!(now >= c.funding_end, FounderError::FundingNotEnded);
    require!(
        args.root != [0; 32]
            && args.expected_count > 0
            && args.expected_weight >= u64::from(args.expected_count),
        FounderError::InvalidWeight
    );
    Ok(())
}

/// Bounds each positive contribution without allowing issuance past the fixed count or denominator.
pub fn validate_mint(c: &Collector, contribution: u64, now: i64) -> Result<(u32, u64)> {
    require!(!c.sealed, FounderError::FoundingClosed);
    require!(
        c.root_set && c.collection_created,
        FounderError::FoundingNotReady
    );
    require!(now >= c.funding_end, FounderError::FundingNotEnded);
    require!(contribution > 0, FounderError::InvalidWeight);
    let count = c
        .minted_count
        .checked_add(1)
        .ok_or(FounderError::Arithmetic)?;
    let weight = c
        .minted_weight
        .checked_add(contribution)
        .ok_or(FounderError::Arithmetic)?;
    require!(
        count <= c.expected_count && weight <= c.expected_weight,
        FounderError::InvalidWeight
    );
    Ok((count, weight))
}

/// Sealing is possible only once, after every committed entitlement was created exactly.
pub fn validate_seal(c: &Collector) -> Result<()> {
    require!(!c.sealed, FounderError::FoundingClosed);
    require!(
        c.root_set && c.collection_created,
        FounderError::FoundingNotReady
    );
    require!(
        c.minted_count == c.expected_count && c.minted_weight == c.expected_weight,
        FounderError::InvalidWeight
    );
    Ok(())
}

/// One approved final snapshot can be set only after the fixed campaign closes, never replaced.
pub fn approve_root(ctx: Context<Governed>, args: FoundingRootArgs) -> Result<()> {
    governance::authorize(
        &ctx.accounts.collector,
        &ctx.accounts.authority.to_account_info(),
        ctx.remaining_accounts,
    )?;
    let c = &mut ctx.accounts.collector;
    validate_root(c, &args, Clock::get()?.unix_timestamp)?;
    c.merkle_root = args.root;
    c.expected_weight = args.expected_weight;
    c.expected_count = args.expected_count;
    c.root_set = true;
    emit!(crate::FoundingRootApproved {
        collector: c.key(),
        root: c.merkle_root,
        expected_weight: c.expected_weight,
        expected_count: c.expected_count
    });
    Ok(())
}

/// Mints a proved founding identity once; initial owner remains the original contributing wallet.
pub fn mint(ctx: Context<MintFounder>, args: FounderMintArgs) -> Result<()> {
    let c = &ctx.accounts.collector;
    let (count, weight) = validate_mint(c, args.contribution, Clock::get()?.unix_timestamp)?;
    require!(
        ctx.accounts.original_wallet.key() != Pubkey::default(),
        FounderError::InvalidWeight
    );
    governance::validate_uri(&args.metadata_uri, c.fixture_metadata)?;
    let key = c.key();
    let wallet = ctx.accounts.original_wallet.key();
    let asset = ctx.accounts.asset.key();
    let leaf = founder_leaf(
        &key,
        &c.genesis,
        &c.campaign,
        &wallet,
        args.contribution,
        &args.metadata_uri,
        &asset,
    );
    require!(
        verify_proof(leaf, &args.proof, c.merkle_root),
        FounderError::InvalidProof
    );
    core_assets::mint_asset(ctx.accounts, args.metadata_uri.clone(), ctx.bumps.asset)?;
    let c = &mut ctx.accounts.collector;
    c.minted_count = count;
    c.minted_weight = weight;
    let record = &mut ctx.accounts.founder_record;
    record.collector = key;
    record.original_wallet = wallet;
    record.asset = asset;
    record.weight = args.contribution;
    record.claimed = 0;
    record.metadata_uri_hash = hashv(&[args.metadata_uri.as_bytes()]).to_bytes();
    record.bump = ctx.bumps.founder_record;
    emit!(crate::FounderMinted {
        collector: key,
        original_wallet: wallet,
        asset,
        weight: args.contribution
    });
    Ok(())
}

/// Closure requires exactly all committed weight/count; no later entitlement mint path remains.
pub fn seal(ctx: Context<Governed>) -> Result<()> {
    governance::authorize(
        &ctx.accounts.collector,
        &ctx.accounts.authority.to_account_info(),
        ctx.remaining_accounts,
    )?;
    let c = &mut ctx.accounts.collector;
    validate_seal(c)?;
    c.sealed = true;
    emit!(crate::FoundingSealed {
        collector: c.key(),
        count: c.minted_count,
        total_weight: c.minted_weight
    });
    Ok(())
}
