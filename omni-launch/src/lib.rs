//! Undeployed custom launch candidate with protected vaults and custom pool graduation.
//! Version 3 (funding-only): launch guards and no community or GPU payouts (docs/OMNI_FUNDING_ONLY_HARDENING.md).
use anchor_lang::prelude::*;
pub mod community_claims;
pub mod community_contexts;
pub mod community_governance;
pub mod community_proof;
pub mod community_state;
pub mod contexts;
pub mod errors;
pub mod events;
pub mod fee_contexts;
pub mod fee_policy;
pub mod fee_policy_contexts;
pub mod fee_routing;
pub mod forced_graduation;
pub mod graduation;
pub mod guard;
pub mod guard_admin;
pub mod gpu_activation;
pub mod gpu_contexts;
pub mod gpu_state;
pub mod gpu_target;
pub mod initialize;
pub mod metadata;
pub mod pool_contexts;
pub mod pool_swaps;
pub mod state;
pub mod swaps;
pub mod transfers;
pub mod treasury;
use community_contexts::*;
use community_proof::ClaimArgs;
use community_state::{CommunityArgs, DistributionTerms};
use contexts::*;
use fee_contexts::*;
use fee_policy::FeePolicyTerms;
use fee_policy_contexts::*;
use forced_graduation::*;
use pool_contexts::*;
use gpu_contexts::*;
use gpu_state::GpuActivationTerms;
use guard_admin::*;
use state::*;
use treasury::*;

// Development identity only; not a deployed program or a production signer.
// Contract version 3 (funding-only guards; Devnet rehearsal identity). Version 2 is 6xdhUaK9nNhHL6ZF3xqvkhn63MVvxy9R8oPimhsQHkbF; version 1 is HB2sRDxKXw3va8QsummKRbaAQzXeccbqi953f7hNL1S1.
// Dress-rehearsal identity (28 November 2026): deployed immutable from the verified build. The upgradeable v3
// rehearsal program GqwNGan48cjVyt2kCquygdianxb5bLVoi5AHcXmn8cvt runs the same code from public omni-contracts 202fcf5.
declare_id!("7GdGenKTgzXycWdbpEyxC3K2gN4Rb42H8Dy6MMi33yqv");

#[program]
pub mod omni_launch {
    use super::*;

    /// Mint a fixed original supply and seal launch terms with protected vaults.
    pub fn initialize(ctx: Context<Initialize>, args: InitializeArgs) -> Result<()> {
        initialize::initialize(ctx, args)
    }

    /// Seal quote payout destinations before any trading can begin.
    pub fn initialize_fee_routing(ctx: Context<InitializeFeeRouting>, args: omni_quote_rewards::state::InitializeArgs) -> Result<()> {
        fee_routing::initialize(ctx, args)
    }

    /// Forward every earned protocol bucket without touching liquidity or original supply.
    pub fn forward_protocol_fees(ctx: Context<ForwardProtocolFees>) -> Result<()> {
        fee_routing::forward(ctx)
    }

    /// Queue a prospective treasury/staking split using the fixed governor roster.
    pub fn propose_fee_policy(ctx: Context<ProposeFeePolicy>, terms: FeePolicyTerms) -> Result<()> {
        fee_policy::propose(ctx, terms)
    }

    /// Add one actual governor approval; repeated signatures carry no extra weight.
    pub fn approve_fee_policy(ctx: Context<ApproveFeePolicy>) -> Result<()> {
        fee_policy::approve(ctx)
    }

    /// Activate mature approved terms while preserving every previously earned liability.
    pub fn activate_fee_policy(ctx: Context<ActivateFeePolicy>) -> Result<()> {
        fee_policy::activate(ctx)
    }

    /// Spend at most the offered quote; a terminal partial fill leaves change in the wallet.
    pub fn buy(
        ctx: Context<Swap>,
        maximum_quote_in: u64,
        minimum_tokens_out: u64,
        valid_until_slot: u64,
    ) -> Result<()> {
        swaps::buy(ctx, maximum_quote_in, minimum_tokens_out, valid_until_slot)
    }

    /// Return held OMNI to the curve without ever drawing protected token inventory.
    pub fn sell(
        ctx: Context<Swap>,
        tokens_in: u64,
        minimum_quote_out: u64,
        valid_until_slot: u64,
    ) -> Result<()> {
        swaps::sell(ctx, tokens_in, minimum_quote_out, valid_until_slot)
    }

    /// Permissionlessly seed the permanent custom pool after the curve cap and backing checks.
    pub fn graduate(ctx: Context<Graduate>) -> Result<()> {
        graduation::graduate(ctx)
    }

    /// Compound only earned curve LP fees; Founder, staking and treasury fees stay protected.
    pub fn compound_curve_lp_fees(
        ctx: Context<CompoundLp>,
        maximum_base_in: u64,
        deadline: u64,
    ) -> Result<()> {
        graduation::compound_lp(ctx, maximum_base_in, deadline)
    }

    /// Buy from real custom-pool reserves with an inclusive gross quote input.
    pub fn pool_buy(
        ctx: Context<PoolSwap>,
        gross: u64,
        minimum_tokens: u64,
        deadline: u64,
    ) -> Result<()> {
        pool_swaps::buy(ctx, gross, minimum_tokens, deadline)
    }

    /// Sell exact tokens into the custom pool subject to a signed net-output minimum.
    pub fn pool_sell(
        ctx: Context<PoolSwap>,
        tokens: u64,
        minimum_quote: u64,
        deadline: u64,
    ) -> Result<()> {
        pool_swaps::sell(ctx, tokens, minimum_quote, deadline)
    }

    /// Move only the exact original team allocation to its canonical governed treasury once.
    pub fn release_team(ctx: Context<ReleaseTeam>) -> Result<()> {
        treasury::release(ctx)
    }

    /// Pin separate community budgets with threshold consent; no tokens leave custody.
    pub fn initialize_community(
        ctx: Context<InitializeCommunity>,
        args: CommunityArgs,
    ) -> Result<()> {
        community_governance::initialize(ctx, args)
    }

    /// Propose exact post-graduation awards; pending proposals do not reserve funds.
    pub fn propose_community(
        ctx: Context<ProposeCommunity>,
        terms: DistributionTerms,
    ) -> Result<()> {
        community_governance::propose(ctx, terms)
    }

    /// Register one configured governor's actual signature on immutable publication terms.
    pub fn approve_community(ctx: Context<ApproveCommunity>) -> Result<()> {
        community_governance::approve(ctx)
    }

    /// Permanently reserve approved mature awards, rejecting stale reserve calculations.
    pub fn activate_community(ctx: Context<ActivateCommunity>) -> Result<()> {
        community_governance::activate(ctx)
    }

    /// Request one's exact published award, once across all community categories and roots.
    pub fn claim_community(ctx: Context<ClaimCommunity>, args: ClaimArgs) -> Result<()> {
        community_claims::claim(ctx, args)
    }

    /// Create the launch's funding-only guard (permissionless, once); trading requires it.
    pub fn initialize_guard(ctx: Context<InitializeGuard>) -> Result<()> {
        guard_admin::initialize(ctx)
    }

    /// Two distinct reserve governors halt new buys for at most 72 hours, once per launch; sells stay open.
    pub fn stop_buys(ctx: Context<GuardStop>) -> Result<()> {
        guard_admin::stop(ctx)
    }

    /// The same two-governor signature lifts the stop early.
    pub fn resume_buys(ctx: Context<GuardStop>) -> Result<()> {
        guard_admin::resume(ctx)
    }

    /// Two distinct reserve governors stop new curve buys for good; sells stay open (a wind-down).
    pub fn wind_down_buys(ctx: Context<GuardStop>) -> Result<()> {
        guard_admin::wind_down(ctx)
    }

    /// Two distinct reserve governors announce a forced graduation (90 days in, or half sold); buys stop, sells stay open.
    pub fn announce_forced_graduation(ctx: Context<AnnounceForcedGraduation>) -> Result<()> {
        forced_graduation::announce(ctx)
    }

    /// Anyone carries out an announced forced graduation after its notice, at the current curve price.
    pub fn forced_graduate(ctx: Context<ForcedGraduate>) -> Result<()> {
        forced_graduation::execute(ctx)
    }

    /// Queue a fixed future immutable settlement program for the isolated GPU allocation.
    pub fn propose_gpu_activation(ctx: Context<ProposeGpuActivation>, terms: GpuActivationTerms) -> Result<()> {
        gpu_activation::propose(ctx, terms)
    }

    /// Add one original governor's approval without changing target terms or custody.
    pub fn approve_gpu_activation(ctx: Context<ApproveGpuActivation>) -> Result<()> {
        gpu_activation::approve(ctx)
    }

    /// Migrate the original allocation once after the public notice and threshold approvals.
    pub fn execute_gpu_activation(ctx: Context<ExecuteGpuActivation>) -> Result<()> {
        gpu_activation::execute(ctx)
    }
}

#[cfg(test)]
mod community_tests;
#[cfg(test)]
mod fee_tests;
#[cfg(test)]
mod metadata_tests;
#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod guard_tests;
#[cfg(test)]
mod forced_tests;
