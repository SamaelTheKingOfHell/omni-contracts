use anchor_lang::prelude::*;
mod epoch;
mod epoch_contexts;
mod errors;
mod events;
mod init_contexts;
mod operations;
mod position;
mod reward_contexts;
mod stake_contexts;
mod state;
use epoch_contexts::*;
use errors::StakingError;
use events::*;
use init_contexts::*;
use reward_contexts::*;
use stake_contexts::*;
use state::*;

declare_id!("tDFfxXzjfGoFadDP664DzNEfuwzKbTQJSDkMc3a7MFY");

#[program]
pub mod omni_staking_rewards {
    use super::*;

    /// Verify real deployment authority once, then establish immutable classic-token custody.
    pub fn initialize(ctx: Context<Initialize>, epoch_seconds: u64) -> Result<()> {
        require!(
            ctx.accounts.mint.decimals == 6
                && ctx.accounts.mint.mint_authority.is_none()
                && ctx.accounts.mint.freeze_authority.is_none(),
            StakingError::InvalidMint
        );
        validate_genesis(
            &ctx.accounts.genesis.try_borrow_data()?,
            ctx.accounts.mint.key(),
        )?;
        let now = Clock::get()?.unix_timestamp;
        let config_key = ctx.accounts.config.key();
        ctx.accounts.config.set_inner(StakingConfig::create(
            ctx.accounts.genesis.key(),
            ctx.accounts.mint.key(),
            ctx.accounts.principal_vault.key(),
            epoch_seconds,
            now,
            ctx.bumps.config,
            ctx.bumps.reward_vault,
        )?);
        ctx.accounts.reward_vault.set_inner(RewardVault {
            config: config_key,
            bump: ctx.bumps.reward_vault,
        });
        ctx.accounts.first_epoch.prepare(
            config_key,
            &ctx.accounts.config,
            0,
            ctx.bumps.first_epoch,
        )?;
        emit!(StakingInitialized {
            config: config_key,
            genesis: ctx.accounts.config.genesis,
            mint: ctx.accounts.config.mint,
            collector: ctx.accounts.config.collector,
            principal_vault: ctx.accounts.config.principal_vault,
            reward_vault: ctx.accounts.reward_vault.key(),
            origin: now,
            epoch_seconds
        });
        Ok(())
    }

    /// The owner deposits existing OMNI; original founder status confers no staking advantage.
    pub fn stake(ctx: Context<ChangeStake>, amount: u64) -> Result<()> {
        operations::change_stake(ctx, amount, true)
    }

    /// Stop future weight immediately after preserving all accrued position history.
    pub fn unstake(ctx: Context<ChangeStake>, amount: u64) -> Result<()> {
        operations::change_stake(ctx, amount, false)
    }

    /// Prepay current or historical epoch rent so the fixed four-account revenue CPI needs no payer.
    pub fn prepare_epoch(ctx: Context<PrepareEpoch>, index: u64) -> Result<()> {
        require!(
            index
                <= ctx
                    .accounts
                    .config
                    .current_epoch(Clock::get()?.unix_timestamp)?,
            StakingError::EpochState
        );
        ctx.accounts.epoch.prepare(
            ctx.accounts.config.key(),
            &ctx.accounts.config,
            index,
            ctx.bumps.epoch,
        )
    }

    /// Advance only one global epoch; callers repeat bounded transactions after long inactivity.
    pub fn checkpoint_global(ctx: Context<CheckpointGlobal>) -> Result<()> {
        let index = ctx.accounts.config.global_epoch;
        ctx.accounts.epoch.prepare(
            ctx.accounts.config.key(),
            &ctx.accounts.config,
            index,
            ctx.bumps.epoch,
        )?;
        ctx.accounts
            .epoch
            .checkpoint(&mut ctx.accounts.config, Clock::get()?.unix_timestamp)
    }

    /// Anybody can preserve one epoch of a position's history; only its owner can spend it.
    pub fn checkpoint_position(ctx: Context<CheckpointPosition>) -> Result<()> {
        let index = ctx.accounts.position.checkpoint_epoch;
        ctx.accounts.position_epoch.prepare(
            ctx.accounts.config.key(),
            ctx.accounts.position.key(),
            ctx.accounts.position.owner,
            index,
            ctx.bumps.position_epoch,
        )?;
        ctx.accounts.position_epoch.checkpoint(
            &mut ctx.accounts.position,
            &ctx.accounts.config,
            Clock::get()?.unix_timestamp,
        )
    }

    /// Fix one closed budget/denominator forever, carrying forward zero-staker budgets in order.
    pub fn finalize_epoch(ctx: Context<FinalizeEpoch>) -> Result<()> {
        let next = ctx
            .accounts
            .epoch
            .index
            .checked_add(1)
            .ok_or(StakingError::Arithmetic)?;
        ctx.accounts.next_epoch.prepare(
            ctx.accounts.config.key(),
            &ctx.accounts.config,
            next,
            ctx.bumps.next_epoch,
        )?;
        let rolled_forward = if ctx.accounts.epoch.total_weight == 0 {
            ctx.accounts.epoch.budget
        } else {
            0
        };
        ctx.accounts.epoch.finalize(
            &mut ctx.accounts.config,
            &mut ctx.accounts.next_epoch,
            Clock::get()?.unix_timestamp,
        )?;
        emit!(EpochFinalized {
            config: ctx.accounts.config.key(),
            index: ctx.accounts.epoch.index,
            budget: ctx.accounts.epoch.budget,
            total_weight: ctx.accounts.epoch.total_weight,
            rolled_forward
        });
        Ok(())
    }

    /// Only the fixed collector PDA can record a real unaccounted SOL balance into the runtime epoch.
    pub fn record_rewards(ctx: Context<RecordRewards>) -> Result<()> {
        let vault = ctx.accounts.reward_vault.to_account_info();
        let amount = ctx.accounts.current_epoch.record(
            &mut ctx.accounts.config,
            vault.lamports(),
            Rent::get()?.minimum_balance(vault.data_len()),
            Clock::get()?.unix_timestamp,
        )?;
        emit!(RewardsRecorded {
            config: ctx.accounts.config.key(),
            epoch: ctx.accounts.current_epoch.index,
            amount,
            total_recorded: ctx.accounts.config.total_rewards_recorded,
            obligations: ctx.accounts.config.accounted_rewards
        });
        Ok(())
    }

    /// Claim a finalized historical reward once, even after withdrawing all principal.
    pub fn claim_rewards(ctx: Context<ClaimRewards>) -> Result<()> {
        operations::claim_rewards(ctx)
    }
}

#[cfg(test)]
mod tests;
