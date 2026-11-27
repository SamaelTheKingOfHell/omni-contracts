use crate::{
    epoch::RewardEpoch,
    position::{PositionEpoch, StakePosition},
    state::{following, StakingConfig},
};
use anchor_lang::prelude::*;

/// Rent-funded account preparation does not credit rewards or change principal.
#[derive(Accounts)]
#[instruction(index: u64)]
pub struct PrepareEpoch<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(seeds = [b"staking", config.genesis.as_ref()], bump = config.bump)]
    pub config: Account<'info, StakingConfig>,
    #[account(init_if_needed, payer = payer, space = 8 + RewardEpoch::INIT_SPACE,
        seeds = [b"epoch", config.key().as_ref(), &index.to_le_bytes()], bump)]
    pub epoch: Account<'info, RewardEpoch>,
    pub system_program: Program<'info, System>,
}

/// The global cursor can advance at most one historical epoch in a transaction.
#[derive(Accounts)]
pub struct CheckpointGlobal<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(mut, seeds = [b"staking", config.genesis.as_ref()], bump = config.bump)]
    pub config: Account<'info, StakingConfig>,
    #[account(init_if_needed, payer = payer, space = 8 + RewardEpoch::INIT_SPACE,
        seeds = [b"epoch", config.key().as_ref(), &config.global_epoch.to_le_bytes()], bump)]
    pub epoch: Account<'info, RewardEpoch>,
    pub system_program: Program<'info, System>,
}

/// Anybody can preserve a position's history; this grants no withdrawal or claim authority.
#[derive(Accounts)]
pub struct CheckpointPosition<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(seeds = [b"staking", config.genesis.as_ref()], bump = config.bump)]
    pub config: Account<'info, StakingConfig>,
    #[account(mut, has_one = config,
        seeds = [b"position", config.key().as_ref(), position.owner.as_ref()], bump = position.bump)]
    pub position: Account<'info, StakePosition>,
    #[account(init_if_needed, payer = payer, space = 8 + PositionEpoch::INIT_SPACE,
        seeds = [b"weight", position.key().as_ref(), &position.checkpoint_epoch.to_le_bytes()], bump)]
    pub position_epoch: Account<'info, PositionEpoch>,
    pub system_program: Program<'info, System>,
}

/// Closed epochs finalize in order; zero-weight budgets only roll into the following epoch.
#[derive(Accounts)]
pub struct FinalizeEpoch<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(mut, seeds = [b"staking", config.genesis.as_ref()], bump = config.bump)]
    pub config: Account<'info, StakingConfig>,
    #[account(mut, has_one = config,
        seeds = [b"epoch", config.key().as_ref(), &config.next_finalize_epoch.to_le_bytes()], bump = epoch.bump)]
    pub epoch: Account<'info, RewardEpoch>,
    #[account(init_if_needed, payer = payer, space = 8 + RewardEpoch::INIT_SPACE,
        seeds = [b"epoch", config.key().as_ref(), &following(config.next_finalize_epoch).to_le_bytes()], bump)]
    pub next_epoch: Account<'info, RewardEpoch>,
    pub system_program: Program<'info, System>,
}
