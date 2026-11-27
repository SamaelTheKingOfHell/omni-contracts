//! Candidate native-fee router and fixed contribution-weighted Founder NFT registry.
use anchor_lang::prelude::*;

pub mod bootstrap;
pub mod contexts;
pub mod core_assets;
pub mod errors;
pub mod governance;
pub mod metadata_uri;
pub mod registry;
pub mod revenue;
pub mod state;
use contexts::*;
use state::*;

declare_id!("HfhZahh76pAcwYYxCHRmnknhrkK4QQyxNbnHpQiT7XW7");

#[program]
pub mod omni_founder_rewards {
    use super::*;

    /// Pins campaign identity, custody destinations and fixed multisigner governance.
    pub fn initialize(ctx: Context<Initialize>, args: InitializeArgs) -> Result<()> {
        governance::initialize(ctx, args)
    }

    /// Creates the sole authorized Core collection with immutable metadata protections.
    pub fn create_collection(ctx: Context<CreateCollection>) -> Result<()> {
        core_assets::create_collection(ctx)
    }

    /// Approves the independently reconciled final net-contribution snapshot once.
    pub fn approve_founding_root(ctx: Context<Governed>, args: FoundingRootArgs) -> Result<()> {
        registry::approve_root(ctx, args)
    }

    /// Mints one proved original-wallet entitlement, never an arbitrary administrative grant.
    pub fn mint_founder(ctx: Context<MintFounder>, args: FounderMintArgs) -> Result<()> {
        registry::mint(ctx, args)
    }

    /// Closes reward-bearing issuance permanently at the exact approved count and weight.
    pub fn seal_founding(ctx: Context<Governed>) -> Result<()> {
        registry::seal(ctx)
    }

    /// Reconciles actual native receipts and atomically records the fixed staking allocation.
    pub fn settle_revenue(ctx: Context<RevenueSettlement>) -> Result<()> {
        revenue::settle(ctx.accounts)
    }

    /// Settles pending income under the old version before changing only future nonfounder shares.
    pub fn change_revenue_policy(
        ctx: Context<ChangePolicy>,
        version: u64,
        staking_bps: u16,
    ) -> Result<()> {
        revenue::change_policy(ctx, version, staking_bps)
    }

    /// Pays the exact NFT's current Core owner without an OMNI balance or staking prerequisite.
    pub fn claim_founder_rewards(ctx: Context<ClaimFounder>) -> Result<()> {
        revenue::claim(ctx)
    }
}

/// Immutable campaign and custody identity selected by authorized initialization.
#[event]
pub struct CollectorInitialized {
    pub collector: Pubkey,
    pub genesis: Pubkey,
    pub campaign: [u8; 32],
    pub funding_end: i64,
    pub treasury: Pubkey,
    pub staking: Pubkey,
    pub prefunded_gross: u64,
}

/// One-time approved snapshot commitment; approval does not prove Genesis eligibility itself.
#[event]
pub struct FoundingRootApproved {
    pub collector: Pubkey,
    pub root: [u8; 32],
    pub expected_weight: u64,
    pub expected_count: u32,
}

/// Permanent entitlement identity and positive original final contribution.
#[event]
pub struct FounderMinted {
    pub collector: Pubkey,
    pub original_wallet: Pubkey,
    pub asset: Pubkey,
    pub weight: u64,
}

/// Terminal reward-bearing issuance state.
#[event]
pub struct FoundingSealed {
    pub collector: Pubkey,
    pub count: u32,
    pub total_weight: u64,
}

/// Actual receipt deltas; lifetime totals remain in the collector account.
#[event]
pub struct RevenueSettled {
    pub collector: Pubkey,
    pub version: u64,
    pub gross: u64,
    pub founders: u64,
    pub staking: u64,
    pub treasury: u64,
}

/// Prospective policy version with an immutable founder percentage.
#[event]
pub struct RevenuePolicyChanged {
    pub collector: Pubkey,
    pub version: u64,
    pub staking_bps: u16,
}

/// NFT-bound debt follows transfers; recipient is verified against live Core ownership.
#[event]
pub struct FounderRewardsClaimed {
    pub collector: Pubkey,
    pub asset: Pubkey,
    pub owner: Pubkey,
    pub amount: u64,
}
