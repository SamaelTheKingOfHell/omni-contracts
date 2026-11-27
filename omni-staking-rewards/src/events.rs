use anchor_lang::prelude::*;

/// Establishes immutable mint/caller/custody/epoch identities for public audit.
#[event]
pub struct StakingInitialized {
    pub config: Pubkey,
    pub genesis: Pubkey,
    pub mint: Pubkey,
    pub collector: Pubkey,
    pub principal_vault: Pubkey,
    pub reward_vault: Pubkey,
    pub origin: i64,
    pub epoch_seconds: u64,
}
/// Observed principal movements after old and current epoch weights are preserved.
#[event]
pub struct PrincipalChanged {
    pub config: Pubkey,
    pub owner: Pubkey,
    pub amount: u64,
    pub deposit: bool,
    pub position_amount: u64,
    pub total_staked: u64,
    pub epoch: u64,
    pub timestamp: i64,
}
/// Real new SOL amount recorded exactly once into the runtime current epoch.
#[event]
pub struct RewardsRecorded {
    pub config: Pubkey,
    pub epoch: u64,
    pub amount: u64,
    pub total_recorded: u64,
    pub obligations: u64,
}
/// An ordered finalized budget and its immutable full-width token-seconds denominator.
#[event]
pub struct EpochFinalized {
    pub config: Pubkey,
    pub index: u64,
    pub budget: u64,
    pub total_weight: u128,
    pub rolled_forward: u64,
}
/// Persistent once-only claim debt, including valid zero-share receipts.
#[event]
pub struct RewardsClaimed {
    pub config: Pubkey,
    pub owner: Pubkey,
    pub epoch: u64,
    pub amount: u64,
    pub position_weight: u128,
}
