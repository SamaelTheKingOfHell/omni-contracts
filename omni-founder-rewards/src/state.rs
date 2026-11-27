use anchor_lang::prelude::*;
use omni_revenue_core::fees::FeeSnapshot;

pub const MAX_GOVERNORS: usize = 5;
pub const MAX_URI: usize = 200;
pub const COLLECTION_NAME: &str = "OMNI — Founder's Collection";
pub const STAKING_PROGRAM: Pubkey = pubkey!("tDFfxXzjfGoFadDP664DzNEfuwzKbTQJSDkMc3a7MFY");

/// The verified approval input pins all custody and initial-campaign identity before funding.
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct InitializeArgs {
    pub genesis: Pubkey,
    pub campaign: [u8; 32],
    pub funding_end: i64,
    pub treasury_receiver: Pubkey,
    pub staking_receiver: Pubkey,
    pub governors: Vec<Pubkey>,
    pub threshold: u8,
    pub collection_uri: String,
    pub fixture_metadata: bool,
}

/// A one-time independently verified final net-contribution snapshot, never a mutable database grant.
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct FoundingRootArgs {
    pub root: [u8; 32],
    pub expected_weight: u64,
    pub expected_count: u32,
}

/// Immutable per-NFT metadata and original contribution input authenticated by the sealed root.
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct FounderMintArgs {
    pub contribution: u64,
    pub metadata_uri: String,
    pub proof: Vec<[u8; 32]>,
}

/// Persisted math mirrors the dependency-free checked core, without granting it any custody authority.
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, InitSpace, Default)]
pub struct RevenueCounters {
    pub gross: u64,
    pub founders: u64,
    pub staking: u64,
    pub treasury: u64,
    pub version: u64,
    pub staking_bps: u16,
    pub version_non_founder: u64,
    pub version_staking: u64,
}
impl RevenueCounters {
    /// Converts authenticated account counters to validated arithmetic input.
    pub fn snapshot(&self) -> FeeSnapshot {
        FeeSnapshot {
            gross_received: self.gross,
            founder_allocated: self.founders,
            staking_allocated: self.staking,
            treasury_allocated: self.treasury,
            configuration_version: self.version,
            staking_basis_points: self.staking_bps,
            version_non_founder_received: self.version_non_founder,
            version_staking_allocated: self.version_staking,
        }
    }
    /// Records only the already-validated arithmetic result.
    pub fn apply(&mut self, s: FeeSnapshot) {
        *self = Self {
            gross: s.gross_received,
            founders: s.founder_allocated,
            staking: s.staking_allocated,
            treasury: s.treasury_allocated,
            version: s.configuration_version,
            staking_bps: s.staking_basis_points,
            version_non_founder: s.version_non_founder_received,
            version_staking: s.version_staking_allocated,
        };
    }
}

/// Program-owned collector: no admin close, sweep, root replacement or recipient-changing instruction exists.
#[account]
#[derive(InitSpace)]
pub struct Collector {
    pub genesis: Pubkey,
    pub campaign: [u8; 32],
    pub funding_end: i64,
    pub collection: Pubkey,
    pub treasury_receiver: Pubkey,
    pub staking_receiver: Pubkey,
    pub governors: [Pubkey; MAX_GOVERNORS],
    pub governor_count: u8,
    pub threshold: u8,
    pub bump: u8,
    pub founder_vault_bump: u8,
    pub collection_bump: u8,
    pub sealed: bool,
    pub root_set: bool,
    pub collection_created: bool,
    pub fixture_metadata: bool,
    pub merkle_root: [u8; 32],
    pub expected_weight: u64,
    pub expected_count: u32,
    pub minted_weight: u64,
    pub minted_count: u32,
    pub founder_claimed_total: u64,
    pub revenue: RevenueCounters,
    #[max_len(200)]
    pub collection_uri: String,
}

/// Native founder escrow has no recovery or administrator withdrawal path.
#[account]
#[derive(InitSpace)]
pub struct FounderVault {
    pub collector: Pubkey,
}

/// Permanent record keyed by original wallet, paying whoever currently owns its exact Core asset.
#[account]
#[derive(InitSpace)]
pub struct FounderRecord {
    pub collector: Pubkey,
    pub original_wallet: Pubkey,
    pub asset: Pubkey,
    pub weight: u64,
    pub claimed: u64,
    pub metadata_uri_hash: [u8; 32],
    pub bump: u8,
}
