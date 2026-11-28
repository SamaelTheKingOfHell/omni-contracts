//! OMNI GPU release: the immutable settlement program the launch's GPU activation moves the 325M GPU allocation to
//! (docs/OMNI_GPU_RELEASE_PROGRAM.md). Payouts follow the quest rule, paid(U) = R × (1 − (1 − 1/D)^U), enforced here;
//! governors change only D, within fixed bounds, one step at a time, after a public notice. No withdrawal, sweep or
//! upgrade exists.
#![allow(unexpected_cfgs)]
use anchor_lang::prelude::*;

pub mod constants;
pub mod contexts;
pub mod errors;
pub mod math;
pub mod merkle;
pub mod payout;
pub mod rate;
pub mod state;

use contexts::*;
use merkle::UnitNode;
use state::{BatchTerms, GpuConfig};

// Dress-rehearsal identity (28 November 2026), built against launch 7GdGenKT…; the v3 rehearsal build is
// BwkK8ZTuepAXeBdudBu5vt7hxF7vzsAuvbmwcai8XfCG.
declare_id!("FPGpK3w45sDHFQDDYcTunSLKtvUHrHREgPx4SS8u5E6N");

#[program]
pub mod omni_gpu_release {
    use super::*;

    /// Once per launch, by anyone: every identity comes from the launch, and every bound is code.
    pub fn initialize(ctx: Context<Initialize>) -> Result<()> {
        ctx.accounts.config.set_inner(GpuConfig {
            launch: ctx.accounts.launch.key(), mint: ctx.accounts.mint.key(), governance: ctx.accounts.governance.key(),
            vault: ctx.accounts.vault.key(), rate_d: constants::D_START, rate_version: 0, next_rate_nonce: 0,
            live_rate_proposal: None, live_rate_expires_at: 0, next_batch_nonce: 0, committed_unpaid: 0, paid_total: 0,
            epoch_start: 0, epoch_base: 0, epoch_committed: 0, bump: ctx.bumps.config, authority_bump: ctx.bumps.authority,
        });
        Ok(())
    }

    pub fn propose_rate(ctx: Context<ProposeRate>, nonce: u64, new_d: u64, expected_rate_version: u64) -> Result<()> {
        rate::propose(ctx, nonce, new_d, expected_rate_version)
    }
    pub fn approve_rate(ctx: Context<ApproveRate>) -> Result<()> { rate::approve(ctx) }
    pub fn activate_rate(ctx: Context<ActivateRate>) -> Result<()> { rate::activate(ctx) }

    pub fn propose_batch(ctx: Context<ProposeBatch>, terms: BatchTerms) -> Result<()> { payout::propose(ctx, terms) }
    pub fn approve_batch(ctx: Context<ApproveBatch>) -> Result<()> { payout::approve(ctx) }
    pub fn activate_batch(ctx: Context<ActivateBatch>) -> Result<()> { payout::activate(ctx) }
    pub fn claim(ctx: Context<Claim>, index: u32, units: u64, proof: Vec<UnitNode>) -> Result<()> { payout::claim(ctx, index, units, proof) }
    pub fn close_batch(ctx: Context<CloseBatch>) -> Result<()> { payout::close(ctx) }
}
