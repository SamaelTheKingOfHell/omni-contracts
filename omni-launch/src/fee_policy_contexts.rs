use crate::{errors::LaunchError, fee_policy::*, state::Launch};
use anchor_lang::prelude::*;
use omni_treasury_reserve::config::ReserveConfig;

/// A real reserve governor funds a once-only proposal under the canonical launch.
#[derive(Accounts)]
#[instruction(terms: FeePolicyTerms)]
pub struct ProposeFeePolicy<'info> {
    #[account(mut)]
    pub governor: Signer<'info>,
    #[account(mut, seeds = [b"launch", launch.mint.as_ref()], bump = launch.bump)]
    pub launch: Box<Account<'info, Launch>>,
    #[account(seeds = [b"reserve", launch.treasury_owner.as_ref(), launch.mint.as_ref()],
        bump = reserve.bump, seeds::program = omni_treasury_reserve::ID,
        constraint = reserve.namespace == launch.treasury_owner @ LaunchError::FeePolicy,
        constraint = reserve.mint == launch.mint @ LaunchError::FeePolicy)]
    pub reserve: Box<Account<'info, ReserveConfig>>,
    #[account(init, payer = governor, space = 8 + FeePolicyProposal::INIT_SPACE,
        seeds = [b"fee-policy", launch.key().as_ref(), &terms.nonce.to_le_bytes()], bump)]
    pub proposal: Box<Account<'info, FeePolicyProposal>>,
    pub system_program: Program<'info, System>,
}

/// Governor signatures accumulate only in the original OMNI reserve's bitmap.
#[derive(Accounts)]
pub struct ApproveFeePolicy<'info> {
    pub governor: Signer<'info>,
    #[account(seeds = [b"launch", launch.mint.as_ref()], bump = launch.bump)]
    pub launch: Box<Account<'info, Launch>>,
    #[account(seeds = [b"reserve", launch.treasury_owner.as_ref(), launch.mint.as_ref()],
        bump = reserve.bump, seeds::program = omni_treasury_reserve::ID,
        constraint = reserve.namespace == launch.treasury_owner @ LaunchError::FeePolicy,
        constraint = reserve.mint == launch.mint @ LaunchError::FeePolicy)]
    pub reserve: Box<Account<'info, ReserveConfig>>,
    #[account(mut, has_one = launch,
        seeds = [b"fee-policy", launch.key().as_ref(), &proposal.nonce.to_le_bytes()],
        bump = proposal.bump)]
    pub proposal: Box<Account<'info, FeePolicyProposal>>,
}

/// Execution is permissionless; the exact threshold-approved terms remain fixed.
#[derive(Accounts)]
pub struct ActivateFeePolicy<'info> {
    #[account(mut, seeds = [b"launch", launch.mint.as_ref()], bump = launch.bump)]
    pub launch: Box<Account<'info, Launch>>,
    #[account(seeds = [b"reserve", launch.treasury_owner.as_ref(), launch.mint.as_ref()],
        bump = reserve.bump, seeds::program = omni_treasury_reserve::ID,
        constraint = reserve.namespace == launch.treasury_owner @ LaunchError::FeePolicy,
        constraint = reserve.mint == launch.mint @ LaunchError::FeePolicy)]
    pub reserve: Box<Account<'info, ReserveConfig>>,
    #[account(mut, has_one = launch,
        seeds = [b"fee-policy", launch.key().as_ref(), &proposal.nonce.to_le_bytes()],
        bump = proposal.bump)]
    pub proposal: Box<Account<'info, FeePolicyProposal>>,
}
