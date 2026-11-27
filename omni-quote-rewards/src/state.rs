use anchor_lang::prelude::*;

pub const MAX_URI: usize = 200;
pub const INDEX_SCALE: u128 = 1u128 << 64;

/// No economic default is selected by the program; initialization pins explicit approved terms.
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct InitializeArgs {
    pub staking_cooldown_seconds: u64,
    pub metadata_uri: String,
}

/// Immutable custody identity and monotonic SPL quote accounting; no administrator exit exists.
#[account]
#[derive(InitSpace)]
pub struct QuoteConfig {
    pub launch: Pubkey,
    pub source_program: Pubkey,
    pub mint: Pubkey,
    pub quote_mint: Pubkey,
    pub governance: Pubkey,
    pub founder_vault: Pubkey,
    pub staking_vault: Pubkey,
    pub principal_vault: Pubkey,
    pub collection: Pubkey,
    pub bump: u8,
    pub collection_bump: u8,
    pub staking_cooldown_seconds: u64,
    pub founder_received: u64,
    pub founder_paid: u64,
    pub staking_received: u64,
    pub staking_paid: u64,
    pub staking_unallocated: u64,
    pub source_sequence: u64,
    pub total_principal: u64,
    pub reward_index: u128,
    pub index_remainder: u128,
    pub forfeited_index_remainders: u128,
    pub next_root_nonce: u64,
    pub root_set: bool,
    pub collection_created: bool,
    pub sealed: bool,
    pub root: [u8; 32],
    pub snapshot_digest: [u8; 32],
    pub exclusions_digest: [u8; 32],
    pub cutoff_slot: u64,
    pub expected_weight: u64,
    pub expected_count: u32,
    pub minted_weight: u64,
    pub minted_count: u32,
    #[max_len(200)]
    pub metadata_uri: String,
}

/// Position debt is permanent across full withdrawals and never resets on a later deposit.
#[account]
#[derive(InitSpace)]
pub struct StakePosition {
    pub config: Pubkey,
    pub owner: Pubkey,
    pub principal: u64,
    pub reward_index: u128,
    pub accrued: u64,
    pub fractional_reward: u64,
    pub unlock_at: i64,
    pub bump: u8,
}

/// Threshold-approved evidence is a commitment to independently reconciled graduation holdings.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, InitSpace)]
pub struct RootTerms {
    pub nonce: u64,
    pub root: [u8; 32],
    pub snapshot_digest: [u8; 32],
    pub exclusions_digest: [u8; 32],
    pub cutoff_slot: u64,
    pub expected_weight: u64,
    pub expected_count: u32,
    pub expires_at: i64,
}

/// Every approval binds exact immutable terms, the original reserve and its timelock.
#[account]
#[derive(InitSpace)]
pub struct RootProposal {
    pub config: Pubkey,
    pub terms: RootTerms,
    pub execute_after: i64,
    pub approvals: u8,
    pub consumed: bool,
    pub bump: u8,
}

/// The original wallet identifies issuance; current Core ownership determines every payment.
#[account]
#[derive(InitSpace)]
pub struct FounderRecord {
    pub config: Pubkey,
    pub original_wallet: Pubkey,
    pub asset: Pubkey,
    pub weight: u64,
    pub claimed: u64,
    pub metadata_uri_hash: [u8; 32],
    pub bump: u8,
}

/// Fixed holdings and exact Core identity are authenticated by the immutable root.
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct MintFounderArgs {
    pub weight: u64,
    pub proof: Vec<[u8; 32]>,
}
