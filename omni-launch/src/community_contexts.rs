use crate::{community_state::*, errors::LaunchError, state::Launch};
use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};
use omni_treasury_reserve::config::ReserveConfig;

#[derive(Accounts)]
pub struct InitializeCommunity<'info> {
    #[account(mut, address = launch.initializer)]
    pub initializer: Signer<'info>,
    #[account(has_one = mint, seeds = [b"launch", mint.key().as_ref()], bump = launch.bump)]
    pub launch: Box<Account<'info, Launch>>,
    pub mint: Box<Account<'info, Mint>>,
    #[account(seeds = [b"reserve", launch.treasury_owner.as_ref(), mint.key().as_ref()],
        bump = reserve.bump, seeds::program = omni_treasury_reserve::ID,
        constraint = reserve.namespace == launch.treasury_owner @ LaunchError::Recipient,
        constraint = reserve.mint == mint.key() @ LaunchError::Mint,
        constraint = reserve.threshold >= 2 && reserve.minimum_delay_seconds > 0 @ LaunchError::CommunityApproval)]
    pub reserve: Box<Account<'info, ReserveConfig>>,
    #[account(init, payer = initializer, space = 8 + CommunityConfig::INIT_SPACE,
        seeds = [b"community-policy", launch.key().as_ref()], bump)]
    pub config: Box<Account<'info, CommunityConfig>>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(terms: DistributionTerms)]
pub struct ProposeCommunity<'info> {
    #[account(mut)]
    pub governor: Signer<'info>,
    #[account(seeds = [b"launch", launch.mint.as_ref()], bump = launch.bump)]
    pub launch: Box<Account<'info, Launch>>,
    #[account(mut, has_one = launch, has_one = reserve,
        seeds = [b"community-policy", launch.key().as_ref()], bump = config.bump)]
    pub config: Box<Account<'info, CommunityConfig>>,
    #[account(address = config.reserve)]
    pub reserve: Box<Account<'info, ReserveConfig>>,
    #[account(init, payer = governor, space = 8 + CommunityDistribution::INIT_SPACE,
        seeds = [b"community-distribution", config.key().as_ref(), &terms.nonce.to_le_bytes()], bump)]
    pub distribution: Box<Account<'info, CommunityDistribution>>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ApproveCommunity<'info> {
    pub governor: Signer<'info>,
    #[account(has_one = reserve)]
    pub config: Box<Account<'info, CommunityConfig>>,
    #[account(address = config.reserve)]
    pub reserve: Box<Account<'info, ReserveConfig>>,
    #[account(mut, has_one = config,
        seeds = [b"community-distribution", config.key().as_ref(), &distribution.terms.nonce.to_le_bytes()],
        bump = distribution.bump)]
    pub distribution: Box<Account<'info, CommunityDistribution>>,
}

#[derive(Accounts)]
pub struct ActivateCommunity<'info> {
    #[account(has_one = mint, seeds = [b"launch", mint.key().as_ref()], bump = launch.bump)]
    pub launch: Box<Account<'info, Launch>>,
    pub mint: Box<Account<'info, Mint>>,
    #[account(mut, has_one = launch, has_one = reserve,
        seeds = [b"community-policy", launch.key().as_ref()], bump = config.bump)]
    pub config: Box<Account<'info, CommunityConfig>>,
    #[account(address = config.reserve)]
    pub reserve: Box<Account<'info, ReserveConfig>>,
    #[account(mut, has_one = config,
        seeds = [b"community-distribution", config.key().as_ref(), &distribution.terms.nonce.to_le_bytes()],
        bump = distribution.bump)]
    pub distribution: Box<Account<'info, CommunityDistribution>>,
    #[account(seeds = [b"community", launch.key().as_ref()], bump,
        token::mint = mint, token::authority = launch)]
    pub community_vault: Box<Account<'info, TokenAccount>>,
}

#[derive(Accounts)]
#[instruction(args: crate::community_proof::ClaimArgs)]
pub struct ClaimCommunity<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(has_one = mint, seeds = [b"launch", mint.key().as_ref()], bump = launch.bump)]
    pub launch: Box<Account<'info, Launch>>,
    #[account(constraint = mint.mint_authority.is_none() && mint.freeze_authority.is_none() @ LaunchError::Mint)]
    pub mint: Box<Account<'info, Mint>>,
    #[account(mut, has_one = launch,
        seeds = [b"community-policy", launch.key().as_ref()], bump = config.bump)]
    pub config: Box<Account<'info, CommunityConfig>>,
    #[account(mut, has_one = config,
        seeds = [b"community-distribution", config.key().as_ref(), &distribution.terms.nonce.to_le_bytes()],
        bump = distribution.bump)]
    pub distribution: Box<Account<'info, CommunityDistribution>>,
    #[account(init, payer = owner, space = 8 + CommunityReceipt::INIT_SPACE,
        seeds = [b"community-claim", launch.key().as_ref(), &args.receipt_id], bump)]
    pub receipt: Box<Account<'info, CommunityReceipt>>,
    #[account(mut, seeds = [b"community", launch.key().as_ref()], bump,
        token::mint = mint, token::authority = launch)]
    pub community_vault: Box<Account<'info, TokenAccount>>,
    #[account(mut, token::mint = mint, token::authority = owner,
        constraint = recipient.key() != community_vault.key() @ LaunchError::Recipient)]
    pub recipient: Box<Account<'info, TokenAccount>>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}
