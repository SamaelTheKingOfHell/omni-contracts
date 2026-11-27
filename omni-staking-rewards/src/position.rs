use crate::{epoch::weight, errors::StakingError, state::StakingConfig};
use anchor_lang::prelude::*;

#[account]
#[derive(InitSpace, Debug)]
pub struct StakePosition {
    pub config: Pubkey,
    pub owner: Pubkey,
    pub amount: u64,
    pub checkpoint_epoch: u64,
    pub checkpoint_at: i64,
    pub bump: u8,
}
#[account]
#[derive(InitSpace, Debug)]
pub struct PositionEpoch {
    pub config: Pubkey,
    pub position: Pubkey,
    pub owner: Pubkey,
    pub index: u64,
    pub weight: u128,
    pub finished: bool,
    pub claimed: bool,
    pub claimed_amount: u64,
    pub bump: u8,
}

impl StakePosition {
    /// A new position begins at the actual current time; historical zero balances earn nothing.
    pub fn prepare(
        &mut self,
        config_key: Pubkey,
        owner: Pubkey,
        config: &StakingConfig,
        now: i64,
        bump: u8,
    ) -> Result<()> {
        if self.config == Pubkey::default() {
            *self = Self {
                config: config_key,
                owner,
                amount: 0,
                checkpoint_epoch: config.current_epoch(now)?,
                checkpoint_at: now,
                bump,
            };
        }
        require!(
            self.config == config_key && self.owner == owner,
            StakingError::Identity
        );
        Ok(())
    }
    /// This and the global cursor must be current before any principal change.
    pub fn current(&self, config: &StakingConfig, now: i64) -> Result<()> {
        let current = config.current_epoch(now)?;
        require!(
            self.checkpoint_epoch == current && config.global_epoch == current,
            StakingError::CatchUp
        );
        Ok(())
    }
}
impl PositionEpoch {
    /// Epoch receipts are indexed by persistent position identity; principal exit never closes them.
    pub fn prepare(
        &mut self,
        config: Pubkey,
        position: Pubkey,
        owner: Pubkey,
        index: u64,
        bump: u8,
    ) -> Result<()> {
        if self.config == Pubkey::default() {
            *self = Self {
                config,
                position,
                owner,
                index,
                weight: 0,
                finished: false,
                claimed: false,
                claimed_amount: 0,
                bump,
            };
        }
        require!(
            self.config == config
                && self.position == position
                && self.owner == owner
                && self.index == index,
            StakingError::Identity
        );
        Ok(())
    }
    /// One bounded interval preserves late-entry and early-exit weights using the current balance.
    pub fn checkpoint(
        &mut self,
        position: &mut StakePosition,
        config: &StakingConfig,
        now: i64,
    ) -> Result<()> {
        require!(
            !self.finished && !self.claimed && self.index == position.checkpoint_epoch,
            StakingError::EpochState
        );
        let (_, end) = config.bounds(self.index)?;
        let cut = now.min(end);
        let total = self
            .weight
            .checked_add(weight(position.amount, position.checkpoint_at, cut)?)
            .ok_or(StakingError::Arithmetic)?;
        let next = if cut == end {
            position
                .checkpoint_epoch
                .checked_add(1)
                .ok_or(StakingError::Arithmetic)?
        } else {
            position.checkpoint_epoch
        };
        self.weight = total;
        self.finished = cut == end;
        position.checkpoint_epoch = next;
        position.checkpoint_at = cut;
        Ok(())
    }
}
