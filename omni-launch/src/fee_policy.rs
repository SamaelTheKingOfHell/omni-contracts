use crate::{
    community_governance::approval_mask, errors::LaunchError, fee_policy_contexts::*,
};
use anchor_lang::prelude::*;
use omni_curve_core::{cumulative_nonfounder, NONFOUNDER_WEIGHT_DENOMINATOR};

/// Exact prospective policy terms; no absolute balance or payout can be supplied.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy)]
pub struct FeePolicyTerms {
    pub nonce: u64,
    pub expected_version: u64,
    pub treasury_weight: u16,
}

/// Permanent proposal evidence, with no close, edit or approval-reset instruction.
#[account]
#[derive(InitSpace)]
pub struct FeePolicyProposal {
    pub launch: Pubkey,
    pub nonce: u64,
    pub expected_version: u64,
    pub treasury_weight: u16,
    pub not_before: i64,
    pub expires_at: i64,
    pub approvals: u8,
    pub executed: bool,
    pub bump: u8,
}

/// Queue a prospective remainder split under the original immutable OMNI roster.
pub fn propose(ctx: Context<ProposeFeePolicy>, terms: FeePolicyTerms) -> Result<()> {
    let launch = &mut ctx.accounts.launch;
    require!(launch.account_version == 2 && launch.fee_routing_ready, LaunchError::FeeRouting);
    require!(
        terms.expected_version == launch.fee_policy_version
            && terms.nonce == launch.fee_policy_nonce
            && terms.treasury_weight <= NONFOUNDER_WEIGHT_DENOMINATOR,
        LaunchError::FeePolicy
    );
    let approvals = approval_mask(&ctx.accounts.reserve, &[ctx.accounts.governor.key()])?;
    require!(approvals != 0, LaunchError::FeePolicy);
    let delay = i64::try_from(ctx.accounts.reserve.minimum_delay_seconds)
        .map_err(|_| error!(LaunchError::Arithmetic))?;
    let lifetime = i64::try_from(ctx.accounts.reserve.maximum_lifetime_seconds)
        .map_err(|_| error!(LaunchError::Arithmetic))?;
    require!(delay > 0 && lifetime > delay, LaunchError::FeePolicy);
    let now = Clock::get()?.unix_timestamp;
    let not_before = now.checked_add(delay).ok_or(LaunchError::Arithmetic)?;
    let expires_at = now.checked_add(lifetime).ok_or(LaunchError::Arithmetic)?;
    let next_nonce = launch.fee_policy_nonce.checked_add(1).ok_or(LaunchError::Arithmetic)?;
    ctx.accounts.proposal.set_inner(FeePolicyProposal {
        launch: launch.key(),
        nonce: terms.nonce,
        expected_version: terms.expected_version,
        treasury_weight: terms.treasury_weight,
        not_before,
        expires_at,
        approvals,
        executed: false,
        bump: ctx.bumps.proposal,
    });
    launch.fee_policy_nonce = next_nonce;
    emit!(FeePolicyProposed {
        proposal: ctx.accounts.proposal.key(),
        launch: launch.key(),
        nonce: terms.nonce,
        expected_version: terms.expected_version,
        treasury_weight: terms.treasury_weight,
        not_before,
        expires_at,
    });
    Ok(())
}

/// Repeating a governor's signature never adds another approval or extends time.
pub fn approve(ctx: Context<ApproveFeePolicy>) -> Result<()> {
    let launch = &ctx.accounts.launch;
    let proposal = &mut ctx.accounts.proposal;
    require!(launch.account_version == 2 && launch.fee_routing_ready, LaunchError::FeeRouting);
    require!(
        !proposal.executed
            && proposal.expected_version == launch.fee_policy_version
            && Clock::get()?.unix_timestamp < proposal.expires_at,
        LaunchError::FeePolicy
    );
    let bit = approval_mask(&ctx.accounts.reserve, &[ctx.accounts.governor.key()])?;
    require!(bit != 0, LaunchError::FeePolicy);
    proposal.approvals |= bit;
    emit!(FeePolicyApproved { proposal: proposal.key(), approvals: proposal.approvals });
    Ok(())
}

/// Activate a mature approved policy without repricing any previously earned fee.
pub fn activate(ctx: Context<ActivateFeePolicy>) -> Result<()> {
    let launch = &mut ctx.accounts.launch;
    let proposal = &mut ctx.accounts.proposal;
    require!(launch.account_version == 2 && launch.fee_routing_ready, LaunchError::FeeRouting);
    let now = Clock::get()?.unix_timestamp;
    // Revalidate the immutable roster shape even though execution has no signer.
    let valid_mask = approval_mask(
        &ctx.accounts.reserve,
        &ctx.accounts.reserve.signers,
    )?;
    require!(
        !proposal.executed
            && proposal.expected_version == launch.fee_policy_version
            && proposal.treasury_weight <= NONFOUNDER_WEIGHT_DENOMINATOR
            && now >= proposal.not_before
            && now < proposal.expires_at
            && proposal.approvals & !valid_mask == 0
            && proposal.approvals.count_ones() >= u32::from(ctx.accounts.reserve.threshold),
        LaunchError::FeePolicy
    );
    let next_version = launch.fee_policy_version.checked_add(1).ok_or(LaunchError::Arithmetic)?;
    let origin = cumulative_nonfounder(launch.total_fees_quote)
        .map_err(|_| error!(LaunchError::Arithmetic))?;
    launch.fee_policy_nonfounder_start = origin;
    launch.treasury_weight = proposal.treasury_weight;
    launch.fee_policy_version = next_version;
    proposal.executed = true;
    emit!(FeePolicyActivated {
        proposal: proposal.key(),
        version: next_version,
        treasury_weight: launch.treasury_weight,
        nonfounder_start: origin,
    });
    Ok(())
}

/// Immutable proposal terms and its original timelock window.
#[event]
pub struct FeePolicyProposed {
    pub proposal: Pubkey,
    pub launch: Pubkey,
    pub nonce: u64,
    pub expected_version: u64,
    pub treasury_weight: u16,
    pub not_before: i64,
    pub expires_at: i64,
}
/// Actual unique governor approval bitmap after a successful signature.
#[event]
pub struct FeePolicyApproved {
    pub proposal: Pubkey,
    pub approvals: u8,
}
/// Activated prospective policy origin; historical bucket values remain intact.
#[event]
pub struct FeePolicyActivated {
    pub proposal: Pubkey,
    pub version: u64,
    pub treasury_weight: u16,
    pub nonfounder_start: u64,
}
