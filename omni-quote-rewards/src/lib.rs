//! Isolated SPL quote rewards candidate. No deployment or production economics are implied.
use anchor_lang::prelude::*;
pub mod core_assets;
pub mod deposit;
pub mod errors;
pub mod governance;
pub mod init_contexts;
pub mod initialize;
pub mod math;
pub mod registry;
pub mod registry_contexts;
pub mod source;
pub mod stake_contexts;
pub mod staking;
pub mod state;
pub mod transfer;
use init_contexts::*;
use registry_contexts::*;
use stake_contexts::*;
use state::*;

declare_id!("BxwJvLGgNojWHpiSxSp2fYJdtivD1axEQWFS1tCSLruv");

#[program]
pub mod omni_quote_rewards {
    use super::*;
    /// Bootstraps immutable classic-token custody through the actual source Launch PDA signer.
    pub fn initialize(ctx:Context<Initialize>,args:InitializeArgs)->Result<()> {
        crate::initialize::initialize(ctx,args)
    }
    /// Credits only backed monotonic source receipt totals, excluding donations and LP fees.
    pub fn record_deposit(ctx:Context<RecordDeposit>,founder_total:u64,staking_total:u64,
        source_sequence:u64)->Result<()> {deposit::record(ctx,founder_total,staking_total,source_sequence)}
    /// Adds actual OMNI principal after synchronizing all previously earned source fees.
    pub fn stake(ctx:Context<Stake>,amount:u64)->Result<()> {staking::stake(ctx,amount)}
    /// Returns owner principal after its immutable cooldown, preserving permanent reward debt.
    pub fn withdraw(ctx:Context<Withdraw>,amount:u64)->Result<()> {staking::withdraw(ctx,amount)}
    /// Pays actual earned SPL quote to the signing staker's canonical account.
    pub fn claim_staking(ctx:Context<ClaimStaking>)->Result<()> {staking::claim(ctx)}
    /// Proposes one final graduation-holdings root under original reserve governance.
    pub fn propose_founding_root(ctx:Context<ProposeRoot>,terms:RootTerms)->Result<()> {
        governance::propose(ctx,terms)
    }
    /// Adds one immutable-roster signer approval to exact final root terms.
    pub fn approve_founding_root(ctx:Context<ApproveRoot>)->Result<()> {governance::approve(ctx)}
    /// Commits the exact threshold-approved root after its original governance delay.
    pub fn activate_founding_root(ctx:Context<ActivateRoot>)->Result<()> {governance::activate(ctx)}
    /// Creates one immutable original-logo Core collection with no mutable metadata route.
    pub fn create_collection(ctx:Context<CreateCollection>)->Result<()> {core_assets::create_collection(ctx)}
    /// Mints a proved original holder's transferable reward-bearing Founder NFT once.
    pub fn mint_founder(ctx:Context<MintFounder>,args:MintFounderArgs)->Result<()> {registry::mint(ctx,args)}
    /// Seals only the exact approved total issuance, preventing subsequent administrative grants.
    pub fn seal_founding(ctx:Context<SealFounders>)->Result<()> {registry::seal(ctx)}
    /// Pays fixed lifetime rights to the current exact Core owner, retaining NFT-bound debt.
    pub fn claim_founder(ctx:Context<ClaimFounder>)->Result<()> {registry::claim(ctx)}
}

#[event]
pub struct QuoteRewardsInitialized {
    pub config:Pubkey,pub launch:Pubkey,pub governance:Pubkey,pub mint:Pubkey,pub quote_mint:Pubkey,pub cooldown:u64,
}
#[event]
pub struct QuoteDepositRecorded {
    pub config:Pubkey,pub source_sequence:u64,pub founder_delta:u64,pub staking_delta:u64,pub zero_stake_unallocated:u64,
}
#[event]
pub struct PrincipalChanged {
    pub config:Pubkey,pub owner:Pubkey,pub principal:u64,pub total_principal:u64,pub unlock_at:i64,
}
#[event]
pub struct StakingQuoteClaimed {pub config:Pubkey,pub owner:Pubkey,pub amount:u64}
#[event]
pub struct FounderRootProposed {
    pub config:Pubkey,pub proposal:Pubkey,pub root:[u8;32],pub cutoff_slot:u64,pub execute_after:i64,pub expires_at:i64,
}
#[event]
pub struct FounderRootActivated {pub config:Pubkey,pub root:[u8;32],pub weight:u64,pub count:u32,pub cutoff_slot:u64}
#[event]
pub struct FounderMinted {pub config:Pubkey,pub original_wallet:Pubkey,pub asset:Pubkey,pub weight:u64}
#[event]
pub struct FoundersSealed {pub config:Pubkey,pub weight:u64,pub count:u32}
#[event]
pub struct FounderQuoteClaimed {pub config:Pubkey,pub asset:Pubkey,pub owner:Pubkey,pub amount:u64}

#[cfg(test)]
mod tests;
