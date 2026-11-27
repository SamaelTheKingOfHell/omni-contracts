use crate::{contexts::Initialize, errors::FounderError, state::*};
use anchor_lang::prelude::*;
use omni_revenue_core::fees::DEFAULT_STAKING_BASIS_POINTS;

/// Counts each configured governor once, rejecting duplicate or insufficient signatures.
pub fn verify_approvals(governors: &[Pubkey], threshold: u8, signed: &[Pubkey]) -> Result<()> {
    require!(
        (2..=MAX_GOVERNORS).contains(&governors.len()),
        FounderError::InvalidGovernance
    );
    require!(
        threshold >= 2 && usize::from(threshold) <= governors.len(),
        FounderError::InvalidGovernance
    );
    for (i, key) in governors.iter().enumerate() {
        require!(
            *key != Pubkey::default() && !governors[..i].contains(key),
            FounderError::InvalidGovernance
        );
    }
    let approvals = governors.iter().filter(|key| signed.contains(key)).count();
    require!(
        approvals >= usize::from(threshold),
        FounderError::Unauthorized
    );
    Ok(())
}

/// Authenticates threshold approval from actual transaction signer bits, never supplied booleans.
pub fn authorize(
    collector: &Collector,
    authority: &AccountInfo,
    remaining: &[AccountInfo],
) -> Result<()> {
    let mut signed: Vec<Pubkey> = remaining
        .iter()
        .filter(|account| account.is_signer)
        .map(|account| *account.key)
        .collect();
    if authority.is_signer {
        signed.push(*authority.key);
    }
    let count = usize::from(collector.governor_count);
    require!(count <= MAX_GOVERNORS, FounderError::InvalidGovernance);
    verify_approvals(&collector.governors[..count], collector.threshold, &signed)
}

/// Allows explicit local fixtures but never silently accepts an empty or mutable placeholder URI.
pub fn validate_uri(uri: &str, fixture: bool) -> Result<()> {
    require!(
        !uri.is_empty() && uri.len() <= MAX_URI,
        FounderError::InvalidConfiguration
    );
    require!(
        crate::metadata_uri::immutable_uri(uri)
            || (fixture && (uri.starts_with("fixture://") || uri.starts_with("https://"))),
        FounderError::InvalidConfiguration
    );
    Ok(())
}

/// Deploy authority plus proposed threshold signers pin a one-campaign collector before finalization.
pub fn initialize(ctx: Context<Initialize>, args: InitializeArgs) -> Result<()> {
    let mut signed: Vec<Pubkey> = ctx
        .remaining_accounts
        .iter()
        .filter(|a| a.is_signer)
        .map(|a| *a.key)
        .collect();
    signed.push(ctx.accounts.initializer.key());
    verify_approvals(&args.governors, args.threshold, &signed)?;
    validate_uri(&args.collection_uri, args.fixture_metadata)?;
    require!(
        args.genesis != Pubkey::default() && args.campaign != [0; 32] && args.funding_end > 0,
        FounderError::InvalidConfiguration
    );
    let key = ctx.accounts.collector.key();
    let (collection, collection_bump) =
        Pubkey::find_program_address(&[b"collection", key.as_ref()], &crate::ID);
    let expected_staking = Pubkey::find_program_address(
        &[b"staking-rewards", args.genesis.as_ref()],
        &STAKING_PROGRAM,
    )
    .0;
    require!(
        args.staking_receiver == expected_staking && args.treasury_receiver != Pubkey::default(),
        FounderError::InvalidConfiguration
    );
    require!(
        args.treasury_receiver != key
            && args.treasury_receiver != ctx.accounts.founder_vault.key()
            && args.treasury_receiver != args.staking_receiver
            && args.treasury_receiver != collection,
        FounderError::InvalidConfiguration
    );
    let mut governors = [Pubkey::default(); MAX_GOVERNORS];
    governors[..args.governors.len()].copy_from_slice(&args.governors);
    let collector = Collector {
        genesis: args.genesis,
        campaign: args.campaign,
        funding_end: args.funding_end,
        collection,
        treasury_receiver: args.treasury_receiver,
        staking_receiver: args.staking_receiver,
        governors,
        governor_count: args.governors.len() as u8,
        threshold: args.threshold,
        bump: ctx.bumps.collector,
        founder_vault_bump: ctx.bumps.founder_vault,
        collection_bump,
        fixture_metadata: args.fixture_metadata,
        collection_uri: args.collection_uri,
        sealed: false,
        root_set: false,
        collection_created: false,
        merkle_root: [0; 32],
        expected_weight: 0,
        expected_count: 0,
        minted_weight: 0,
        minted_count: 0,
        founder_claimed_total: 0,
        revenue: RevenueCounters {
            version: 1,
            staking_bps: DEFAULT_STAKING_BASIS_POINTS,
            ..RevenueCounters::default()
        },
    };
    let prefunded_gross = crate::bootstrap::initialize_collector(ctx.accounts, &collector)?;
    ctx.accounts.founder_vault.collector = key;
    emit!(crate::CollectorInitialized {
        collector: key,
        genesis: collector.genesis,
        campaign: collector.campaign,
        funding_end: collector.funding_end,
        treasury: collector.treasury_receiver,
        staking: collector.staking_receiver,
        prefunded_gross,
    });
    Ok(())
}
