use crate::{
    epoch::RewardEpoch,
    errors::StakingError,
    program::OmniStakingRewards,
    state::{RewardVault, StakingConfig},
};
use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token::{Mint, Token, TokenAccount},
};

/// Only the deployed program's actual upgrade authority may establish a genesis namespace.
#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub upgrade_authority: Signer<'info>,
    pub program: Program<'info, OmniStakingRewards>,
    #[account(constraint = program.programdata_address()? == Some(program_data.key()) @ StakingError::Unauthorized,
        constraint = program_data.upgrade_authority_address == Some(upgrade_authority.key()) @ StakingError::Unauthorized)]
    pub program_data: Account<'info, ProgramData>,
    /// CHECK: The official Genesis owner and immutable mint relation are validated on bootstrap.
    #[account(owner = crate::state::GENESIS_PROGRAM)]
    pub genesis: UncheckedAccount<'info>,
    pub mint: Account<'info, Mint>,
    #[account(init, payer = upgrade_authority, space = 8 + StakingConfig::INIT_SPACE,
        seeds = [b"staking", genesis.key().as_ref()], bump)]
    pub config: Account<'info, StakingConfig>,
    #[account(init_if_needed, payer = upgrade_authority,
        associated_token::mint = mint, associated_token::authority = config)]
    pub principal_vault: Account<'info, TokenAccount>,
    #[account(init, payer = upgrade_authority, space = 8 + RewardVault::INIT_SPACE,
        seeds = [b"staking-rewards", genesis.key().as_ref()], bump)]
    pub reward_vault: Account<'info, RewardVault>,
    #[account(init, payer = upgrade_authority, space = 8 + RewardEpoch::INIT_SPACE,
        seeds = [b"epoch", config.key().as_ref(), &0u64.to_le_bytes()], bump)]
    pub first_epoch: Account<'info, RewardEpoch>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}
