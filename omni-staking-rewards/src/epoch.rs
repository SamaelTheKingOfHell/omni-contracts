use crate::{errors::StakingError, state::StakingConfig};
use anchor_lang::prelude::*;
use omni_revenue_core::staking::{epoch_reward, weighted_elapsed};

#[account]
#[derive(InitSpace, Debug)]
pub struct RewardEpoch {
    pub config: Pubkey,
    pub index: u64,
    pub start: i64,
    pub end: i64,
    pub total_weight: u128,
    pub budget: u64,
    pub claimed_total: u64,
    pub finalized: bool,
    pub bump: u8,
}

impl RewardEpoch {
    /// init_if_needed may allocate storage, but can never reset an existing epoch's budget/debt.
    pub fn prepare(
        &mut self,
        config_key: Pubkey,
        config: &StakingConfig,
        index: u64,
        bump: u8,
    ) -> Result<()> {
        let (start, end) = config.bounds(index)?;
        if self.config == Pubkey::default() {
            *self = Self {
                config: config_key,
                index,
                start,
                end,
                total_weight: 0,
                budget: 0,
                claimed_total: 0,
                finalized: false,
                bump,
            };
        }
        require!(
            self.config == config_key
                && self.index == index
                && self.start == start
                && self.end == end,
            StakingError::Identity
        );
        Ok(())
    }
    /// One instruction accounts at most one epoch; a missed year cannot create an unbounded loop.
    pub fn checkpoint(&mut self, config: &mut StakingConfig, now: i64) -> Result<()> {
        require!(
            !self.finalized && self.index == config.global_epoch,
            StakingError::EpochState
        );
        let cut = now.min(self.end);
        let added = weight(config.total_staked, config.global_checkpoint_at, cut)?;
        let total = self
            .total_weight
            .checked_add(added)
            .ok_or(StakingError::Arithmetic)?;
        let next = if cut == self.end {
            config
                .global_epoch
                .checked_add(1)
                .ok_or(StakingError::Arithmetic)?
        } else {
            config.global_epoch
        };
        self.total_weight = total;
        config.global_checkpoint_at = cut;
        config.global_epoch = next;
        Ok(())
    }
    /// Record only a real new SOL balance after global state is caught up to the current epoch.
    pub fn record(
        &mut self,
        config: &mut StakingConfig,
        vault_lamports: u64,
        rent: u64,
        now: i64,
    ) -> Result<u64> {
        require!(
            config.global_epoch == config.current_epoch(now)?
                && self.index == config.global_epoch
                && !self.finalized,
            StakingError::CatchUp
        );
        let delta = config.unaccounted(vault_lamports, rent)?;
        let budget = self
            .budget
            .checked_add(delta)
            .ok_or(StakingError::Arithmetic)?;
        let accounted = config
            .accounted_rewards
            .checked_add(delta)
            .ok_or(StakingError::Arithmetic)?;
        let recorded = config
            .total_rewards_recorded
            .checked_add(delta)
            .ok_or(StakingError::Arithmetic)?;
        self.checkpoint(config, now)?;
        self.budget = budget;
        config.accounted_rewards = accounted;
        config.total_rewards_recorded = recorded;
        Ok(delta)
    }
    /// Old epochs finalize in order; empty epochs roll forward without changing any earned claim.
    pub fn finalize(
        &mut self,
        config: &mut StakingConfig,
        next: &mut RewardEpoch,
        now: i64,
    ) -> Result<()> {
        require!(
            !self.finalized
                && self.index == config.next_finalize_epoch
                && config.global_epoch > self.index
                && now >= self.end,
            StakingError::EpochState
        );
        let next_index = self.index.checked_add(1).ok_or(StakingError::Arithmetic)?;
        require!(
            next.index == next_index && !next.finalized && next.config == self.config,
            StakingError::EpochState
        );
        if self.total_weight == 0 {
            let budget = next
                .budget
                .checked_add(self.budget)
                .ok_or(StakingError::Arithmetic)?;
            next.budget = budget;
            self.budget = 0;
        }
        self.finalized = true;
        config.next_finalize_epoch = next_index;
        Ok(())
    }
    /// A finalized per-position share never depends on a later fee-allocation policy or NFT balance.
    pub fn entitlement(&self, position_weight: u128) -> Result<u64> {
        require!(self.finalized, StakingError::ClaimState);
        epoch_reward(self.budget, position_weight, self.total_weight)
            .map_err(|_| error!(StakingError::Arithmetic))
    }
}

/// Checked u128 raw-token-seconds; all callers use actual runtime checkpoint boundaries.
pub fn weight(balance: u64, start: i64, end: i64) -> Result<u128> {
    require!(start >= 0 && end >= start, StakingError::Arithmetic);
    weighted_elapsed(balance, start as u64, end as u64)
        .map_err(|_| error!(StakingError::Arithmetic))
}
