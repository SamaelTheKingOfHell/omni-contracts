use crate::errors::StakingError;
use anchor_lang::prelude::*;
pub const WEEK: u64 = 604800;
pub const FEE_PROGRAM: Pubkey = pubkey!("HfhZahh76pAcwYYxCHRmnknhrkK4QQyxNbnHpQiT7XW7");
pub const GENESIS_PROGRAM: Pubkey = pubkey!("GNS1S5J5AspKXgpjz6SvKL66kPaKWAhaGRhCqPRxii2B");

#[account]
#[derive(InitSpace, Debug)]
pub struct StakingConfig {
    pub genesis: Pubkey,
    pub mint: Pubkey,
    pub collector: Pubkey,
    pub principal_vault: Pubkey,
    pub origin: i64,
    pub epoch_seconds: u64,
    pub global_epoch: u64,
    pub global_checkpoint_at: i64,
    pub total_staked: u64,
    pub next_finalize_epoch: u64,
    pub accounted_rewards: u64,
    pub total_rewards_recorded: u64,
    pub total_rewards_claimed: u64,
    pub bump: u8,
    pub reward_bump: u8,
}

impl StakingConfig {
    /// Bootstrap time comes from Clock; fixed mint/caller/epoch settings cannot be edited.
    pub fn create(
        genesis: Pubkey,
        mint: Pubkey,
        principal_vault: Pubkey,
        epoch_seconds: u64,
        now: i64,
        bump: u8,
        reward_bump: u8,
    ) -> Result<Self> {
        let short_fixture = cfg!(feature = "dev-fixtures") && (1..WEEK).contains(&epoch_seconds);
        require!(
            epoch_seconds == WEEK || short_fixture,
            StakingError::EpochDuration
        );
        require!(
            now >= 0 && genesis != Pubkey::default(),
            StakingError::Identity
        );
        Ok(Self {
            genesis,
            mint,
            collector: collector_address(&genesis),
            principal_vault,
            origin: now,
            epoch_seconds,
            global_epoch: 0,
            global_checkpoint_at: now,
            total_staked: 0,
            next_finalize_epoch: 0,
            accounted_rewards: 0,
            total_rewards_recorded: 0,
            total_rewards_claimed: 0,
            bump,
            reward_bump,
        })
    }
    /// Runtime current epoch; caller-supplied epoch/time values never determine reward routing.
    pub fn current_epoch(&self, now: i64) -> Result<u64> {
        let elapsed = now
            .checked_sub(self.origin)
            .ok_or(StakingError::Arithmetic)?;
        require!(
            elapsed >= 0 && self.epoch_seconds > 0,
            StakingError::Arithmetic
        );
        Ok((elapsed as u64) / self.epoch_seconds)
    }
    /// Checked immutable wall-clock boundaries for one epoch.
    pub fn bounds(&self, index: u64) -> Result<(i64, i64)> {
        let offset = index
            .checked_mul(self.epoch_seconds)
            .ok_or(StakingError::Arithmetic)?;
        let offset = i64::try_from(offset).map_err(|_| error!(StakingError::Arithmetic))?;
        let start = self
            .origin
            .checked_add(offset)
            .ok_or(StakingError::Arithmetic)?;
        let end = start
            .checked_add(self.epoch_seconds as i64)
            .ok_or(StakingError::Arithmetic)?;
        Ok((start, end))
    }
    /// Rent and every existing unclaimed obligation remain senior to new reward allocation.
    pub fn unaccounted(&self, vault_lamports: u64, rent: u64) -> Result<u64> {
        vault_lamports
            .checked_sub(rent)
            .and_then(|n| n.checked_sub(self.accounted_rewards))
            .ok_or_else(|| error!(StakingError::Insolvent))
    }
}

#[account]
#[derive(InitSpace)]
pub struct RewardVault {
    pub config: Pubkey,
    pub bump: u8,
}

/// Fixed foreign-program PDA; only that program can produce its invoke_signed signature.
pub fn collector_address(genesis: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[b"collector", genesis.as_ref()], &FEE_PROGRAM).0
}
/// Safe constraint seed expression; handlers reject actual epoch arithmetic overflow.
pub fn following(index: u64) -> u64 {
    index.saturating_add(1)
}

/// Pins the actual official Genesis V2 base mint, using the SDK 0.43.4 account layout.
pub fn validate_genesis(data: &[u8], mint: Pubkey) -> Result<()> {
    require!(data.len() >= 136 && data[0] == 18, StakingError::Identity);
    require!(data[40..72] == mint.to_bytes(), StakingError::InvalidMint);
    Ok(())
}
