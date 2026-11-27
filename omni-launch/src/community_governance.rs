use crate::{community_contexts::*, community_state::*, errors::LaunchError, state::{CURVE_ACTIVE, GRADUATED}};
use anchor_lang::prelude::*;
use omni_treasury_reserve::config::ReserveConfig;

/// Use the existing immutable reserve roster; duplicate accounts cannot increase approval weight.
pub fn approval_mask(reserve: &ReserveConfig, signed: &[Pubkey]) -> Result<u8> {
    let count = usize::from(reserve.signer_count);
    require!(
        (2..=reserve.signers.len()).contains(&count)
            && reserve.threshold >= 2
            && usize::from(reserve.threshold) <= count,
        LaunchError::CommunityApproval
    );
    let mut mask = 0u8;
    for key in signed {
        if let Some(index) = reserve.signers[..count]
            .iter()
            .position(|member| member == key)
        {
            mask |= 1u8 << index;
        }
    }
    Ok(mask)
}

/// Pin a once-only supply partition with both launch authority and actual threshold consent.
pub fn initialize(ctx: Context<InitializeCommunity>, args: CommunityArgs) -> Result<()> {
    CommunityConfig::validate_partition(ctx.accounts.launch.original_supply, &args)?;
    let mut signed: Vec<Pubkey> = ctx
        .remaining_accounts
        .iter()
        .filter(|account| account.is_signer)
        .map(|account| *account.key)
        .collect();
    signed.push(ctx.accounts.initializer.key());
    let mask = approval_mask(&ctx.accounts.reserve, &signed)?;
    require!(
        mask.count_ones() >= u32::from(ctx.accounts.reserve.threshold),
        LaunchError::CommunityApproval
    );
    ctx.accounts.config.set_inner(CommunityConfig {
        launch: ctx.accounts.launch.key(),
        reserve: ctx.accounts.reserve.key(),
        quest_budget: args.quest_budget,
        competition_budget: args.competition_budget,
        quest_committed: 0,
        competition_committed: 0,
        quest_paid: 0,
        competition_paid: 0,
        next_nonce: 0,
        bump: ctx.bumps.config,
    });
    emit!(CommunityConfigured {
        config: ctx.accounts.config.key(),
        quest_budget: args.quest_budget,
        competition_budget: args.competition_budget
    });
    Ok(())
}

/// Queue exact terms without consuming budget or moving any reserve tokens.
pub fn propose(ctx: Context<ProposeCommunity>, terms: DistributionTerms) -> Result<()> {
    // Version 3: community and GPU tokens move only through these governed methods, and only after graduation.
    require!(crate::guard::payouts_open(ctx.accounts.launch.phase), crate::errors::LaunchError::FundingOnly);
    require!(ctx.accounts.launch.phase == CURVE_ACTIVE || ctx.accounts.launch.phase == GRADUATED, LaunchError::Phase);
    let config = &mut ctx.accounts.config;
    require!(
        terms.nonce == config.next_nonce,
        LaunchError::CommunityTerms
    );
    config.validate_terms(&terms)?;
    let approvals = approval_mask(&ctx.accounts.reserve, &[ctx.accounts.governor.key()])?;
    require!(approvals != 0, LaunchError::CommunityApproval);
    let now = Clock::get()?.unix_timestamp;
    let delay = i64::try_from(ctx.accounts.reserve.minimum_delay_seconds)
        .map_err(|_| error!(LaunchError::Arithmetic))?;
    let lifetime = i64::try_from(ctx.accounts.reserve.maximum_lifetime_seconds)
        .map_err(|_| error!(LaunchError::Arithmetic))?;
    require!(delay > 0 && lifetime > delay, LaunchError::CommunityWindow);
    ctx.accounts.distribution.set_inner(CommunityDistribution {
        config: config.key(),
        terms,
        not_before: now.checked_add(delay).ok_or(LaunchError::Arithmetic)?,
        expires_at: now.checked_add(lifetime).ok_or(LaunchError::Arithmetic)?,
        paid: 0,
        claimed_count: 0,
        approvals,
        activated: false,
        bump: ctx.bumps.distribution,
    });
    config.next_nonce = config
        .next_nonce
        .checked_add(1)
        .ok_or(LaunchError::Arithmetic)?;
    let d = &ctx.accounts.distribution;
    emit!(CommunityProposed {
        distribution: d.key(),
        config: config.key(),
        terms: d.terms.clone(),
        not_before: d.not_before,
        expires_at: d.expires_at
    });
    Ok(())
}

/// A repeated signature sets the same bit; supplied approval counts are never trusted.
pub fn approve(ctx: Context<ApproveCommunity>) -> Result<()> {
    // Version 3: no launch account here; a distribution can only exist after a post-graduation proposal.
    let d = &mut ctx.accounts.distribution;
    require!(
        !d.activated && Clock::get()?.unix_timestamp <= d.expires_at,
        LaunchError::CommunityWindow
    );
    let bit = approval_mask(&ctx.accounts.reserve, &[ctx.accounts.governor.key()])?;
    require!(bit != 0, LaunchError::CommunityApproval);
    d.approvals |= bit;
    emit!(CommunityApproved {
        distribution: d.key(),
        approvals: d.approvals
    });
    Ok(())
}

/// Anyone can execute approved, mature terms; award debts then become permanent.
pub fn activate(ctx: Context<ActivateCommunity>) -> Result<()> {
    // Version 3: community and GPU tokens move only through these governed methods, and only after graduation.
    require!(crate::guard::payouts_open(ctx.accounts.launch.phase), crate::errors::LaunchError::FundingOnly);
    require!(ctx.accounts.launch.phase == CURVE_ACTIVE || ctx.accounts.launch.phase == GRADUATED, LaunchError::Phase);
    let d = &mut ctx.accounts.distribution;
    d.validate_activation(ctx.accounts.reserve.threshold, Clock::get()?.unix_timestamp)?;
    require!(
        ctx.accounts.community_vault.amount >= ctx.accounts.config.liability()?,
        LaunchError::Insolvent
    );
    ctx.accounts.config.commit(&d.terms)?;
    d.activated = true;
    emit!(CommunityActivated {
        distribution: d.key(),
        category: d.terms.category,
        amount: d.terms.amount,
        points: d.terms.points,
        root: d.terms.root
    });
    Ok(())
}

#[event]
pub struct CommunityConfigured {
    pub config: Pubkey,
    pub quest_budget: u64,
    pub competition_budget: u64,
}
#[event]
pub struct CommunityProposed {
    pub distribution: Pubkey,
    pub config: Pubkey,
    pub terms: DistributionTerms,
    pub not_before: i64,
    pub expires_at: i64,
}
#[event]
pub struct CommunityApproved {
    pub distribution: Pubkey,
    pub approvals: u8,
}
#[event]
pub struct CommunityActivated {
    pub distribution: Pubkey,
    pub category: u8,
    pub amount: u64,
    pub points: u64,
    pub root: [u8; 32],
}
