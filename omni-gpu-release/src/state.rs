use anchor_lang::prelude::*;

/// One per launch. The rate is the only governed parameter; all bounds are constants.
#[account]
#[derive(InitSpace)]
pub struct GpuConfig {
    pub launch: Pubkey,
    pub mint: Pubkey,
    /// The launch's OMNI treasury reserve: its signers and threshold govern every change.
    pub governance: Pubkey,
    /// The settlement authority PDA's associated token account, where the launch moves the GPU allocation.
    pub vault: Pubkey,
    pub rate_d: u64,
    pub rate_version: u64,
    pub next_rate_nonce: u64,
    /// The one live rate proposal, if any (review finding 1).
    pub live_rate_proposal: Option<u64>,
    /// When the live proposal stops blocking new ones (its expiry; extended once approved).
    pub live_rate_expires_at: i64,
    pub next_batch_nonce: u64,
    /// OMNI committed to activated batches and not yet paid or released.
    pub committed_unpaid: u64,
    pub paid_total: u64,
    pub epoch_start: i64,
    pub epoch_base: u64,
    pub epoch_committed: u64,
    pub bump: u8,
    pub authority_bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct RateProposal {
    pub config: Pubkey,
    pub nonce: u64,
    pub new_d: u64,
    pub expected_rate_version: u64,
    /// Zero until approvals reach the threshold; then the end of the notice.
    pub effective_after: i64,
    pub expires_at: i64,
    pub approvals: u8,
    pub consumed: bool,
    pub bump: u8,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, InitSpace, Debug, PartialEq, Eq)]
pub struct BatchTerms {
    pub nonce: u64,
    pub root: [u8; 32],
    pub total_units: u64,
    pub leaf_count: u32,
    pub policy_digest: [u8; 32],
    pub calculation_digest: [u8; 32],
    /// Governors approve against this rate; activation refuses if it changed (review finding 3).
    pub expected_rate_version: u64,
    /// Governors bound the OMNI a batch can commit (review finding 3).
    pub max_total: u64,
}

#[account]
#[derive(InitSpace)]
pub struct Batch {
    pub config: Pubkey,
    pub terms: BatchTerms,
    pub not_before: i64,
    pub expires_at: i64,
    pub approvals: u8,
    pub activated: bool,
    pub committed_total: u64,
    pub claim_deadline: i64,
    pub paid: u64,
    pub claimed_count: u32,
    /// Committed OMNI not paid is released when every leaf is claimed or the claim window ends.
    pub closed: bool,
    pub bump: u8,
}

/// Created at claim; each leaf is paid once.
#[account]
#[derive(InitSpace)]
pub struct Receipt {
    pub batch: Pubkey,
    pub index: u32,
    pub owner: Pubkey,
    pub units: u64,
    pub amount: u64,
    pub bump: u8,
}
