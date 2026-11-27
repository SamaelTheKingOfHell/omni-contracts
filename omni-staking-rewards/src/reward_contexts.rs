use crate::{
    epoch::RewardEpoch,
    position::{PositionEpoch, StakePosition},
    state::{RewardVault, StakingConfig},
};
use anchor_lang::prelude::*;

/// This exact four-account order is the fixed fee-router CPI contract; no amount is trusted.
#[derive(Accounts)]
pub struct RecordRewards<'info> {
    #[account(address = config.collector)]
    pub collector_signer: Signer<'info>,
    #[account(mut, seeds = [b"staking", config.genesis.as_ref()], bump = config.bump,
        constraint = config.collector == crate::state::collector_address(&config.genesis))]
    pub config: Account<'info, StakingConfig>,
    #[account(mut, has_one = config, constraint = current_epoch.index == config.global_epoch,
        seeds = [b"epoch", config.key().as_ref(), &config.global_epoch.to_le_bytes()], bump = current_epoch.bump)]
    pub current_epoch: Account<'info, RewardEpoch>,
    #[account(mut, has_one = config,
        seeds = [b"staking-rewards", config.genesis.as_ref()], bump = config.reward_bump)]
    pub reward_vault: Account<'info, RewardVault>,
}

/// Claims are bound to a finished persistent receipt, its original owner and actual SOL escrow.
#[derive(Accounts)]
pub struct ClaimRewards<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(mut, seeds = [b"staking", config.genesis.as_ref()], bump = config.bump)]
    pub config: Account<'info, StakingConfig>,
    #[account(has_one = config, has_one = owner,
        seeds = [b"position", config.key().as_ref(), owner.key().as_ref()], bump = position.bump)]
    pub position: Account<'info, StakePosition>,
    #[account(mut, has_one = config,
        constraint = epoch.index == position_epoch.index,
        seeds = [b"epoch", config.key().as_ref(), &position_epoch.index.to_le_bytes()], bump = epoch.bump)]
    pub epoch: Account<'info, RewardEpoch>,
    #[account(mut, has_one = config, has_one = position, has_one = owner,
        seeds = [b"weight", position.key().as_ref(), &position_epoch.index.to_le_bytes()], bump = position_epoch.bump)]
    pub position_epoch: Account<'info, PositionEpoch>,
    #[account(mut, has_one = config,
        seeds = [b"staking-rewards", config.genesis.as_ref()], bump = config.reward_bump)]
    pub reward_vault: Account<'info, RewardVault>,
}
