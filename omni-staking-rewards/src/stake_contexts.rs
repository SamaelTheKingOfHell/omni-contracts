use crate::{
    epoch::RewardEpoch,
    position::{PositionEpoch, StakePosition},
    state::StakingConfig,
};
use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token::{Mint, Token, TokenAccount},
};

/// Owner-only principal changes use the canonical mint and both canonical ATAs.
#[derive(Accounts)]
pub struct ChangeStake<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(mut, seeds = [b"staking", config.genesis.as_ref()], bump = config.bump)]
    pub config: Account<'info, StakingConfig>,
    #[account(address = config.mint)]
    pub mint: Account<'info, Mint>,
    #[account(init_if_needed, payer = owner,
        associated_token::mint = mint, associated_token::authority = owner,
        constraint = owner_tokens.mint == mint.key(), constraint = owner_tokens.owner == owner.key())]
    pub owner_tokens: Account<'info, TokenAccount>,
    #[account(mut, address = config.principal_vault,
        associated_token::mint = mint, associated_token::authority = config,
        constraint = principal_vault.mint == mint.key(), constraint = principal_vault.owner == config.key())]
    pub principal_vault: Account<'info, TokenAccount>,
    #[account(init_if_needed, payer = owner, space = 8 + StakePosition::INIT_SPACE,
        seeds = [b"position", config.key().as_ref(), owner.key().as_ref()], bump)]
    pub position: Account<'info, StakePosition>,
    #[account(mut, has_one = config,
        seeds = [b"epoch", config.key().as_ref(), &config.global_epoch.to_le_bytes()], bump = epoch.bump)]
    pub epoch: Account<'info, RewardEpoch>,
    #[account(init_if_needed, payer = owner, space = 8 + PositionEpoch::INIT_SPACE,
        seeds = [b"weight", position.key().as_ref(), &config.global_epoch.to_le_bytes()], bump)]
    pub position_epoch: Account<'info, PositionEpoch>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}
