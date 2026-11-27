//! Payout batches: governors approve units (never an open amount); activation commits the quest-rule total from
//! what remains, bounded by the batch's own cap, the per-batch unit cap and the epoch cap; each leaf is claimed once
//! by its owner; dust and unclaimed OMNI return to availability (design review findings 3, 4 and 5).
use crate::{constants::*, contexts::*, errors::GpuError, math, merkle::{self, UnitNode}, rate::governor_bit, state::*};
use anchor_lang::prelude::*;
use anchor_spl::token::{self, TransferChecked};

fn release_committed(config: &mut GpuConfig, batch: &mut Batch) -> Result<()> {
    let remaining = batch.committed_total.checked_sub(batch.paid).ok_or(GpuError::Arithmetic)?;
    config.committed_unpaid = config.committed_unpaid.checked_sub(remaining).ok_or(GpuError::Arithmetic)?;
    batch.closed = true;
    Ok(())
}

pub fn propose(ctx: Context<ProposeBatch>, terms: BatchTerms) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let config = &mut ctx.accounts.config;
    let governance = &ctx.accounts.governance;
    require!(terms.nonce == config.next_batch_nonce, GpuError::BatchTerms);
    require!((1..=MAX_LEAVES).contains(&terms.leaf_count) && terms.total_units >= u64::from(terms.leaf_count)
        && terms.total_units <= config.rate_d / BATCH_UNITS_DIVISOR && terms.max_total > 0
        && terms.root != [0; 32] && terms.policy_digest != [0; 32] && terms.calculation_digest != [0; 32], GpuError::BatchTerms);
    require!(terms.expected_rate_version == config.rate_version, GpuError::BatchRateChanged);
    let bit = governor_bit(governance, &ctx.accounts.governor.key())?;
    let delay = i64::try_from(governance.minimum_delay_seconds).map_err(|_| error!(GpuError::Arithmetic))?;
    let lifetime = i64::try_from(governance.maximum_lifetime_seconds).map_err(|_| error!(GpuError::Arithmetic))?;
    let nonce = terms.nonce;
    ctx.accounts.batch.set_inner(Batch { config: config.key(), terms, not_before: now.checked_add(delay).ok_or(GpuError::Arithmetic)?,
        expires_at: now.checked_add(lifetime).ok_or(GpuError::Arithmetic)?, approvals: bit, activated: false, committed_total: 0,
        claim_deadline: 0, paid: 0, claimed_count: 0, closed: false, bump: ctx.bumps.batch });
    config.next_batch_nonce = nonce.checked_add(1).ok_or(GpuError::Arithmetic)?;
    Ok(())
}

pub fn approve(ctx: Context<ApproveBatch>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let bit = governor_bit(&ctx.accounts.governance, &ctx.accounts.governor.key())?;
    let batch = &mut ctx.accounts.batch;
    require!(!batch.activated && now <= batch.expires_at, GpuError::BatchWindow);
    batch.approvals |= bit;
    Ok(())
}

/// Permissionless once approved and due: the total is computed here, at the rate the governors approved against.
pub fn activate(ctx: Context<ActivateBatch>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let threshold = u32::from(ctx.accounts.governance.threshold);
    let vault_amount = ctx.accounts.vault.amount;
    let config = &mut ctx.accounts.config;
    let batch = &mut ctx.accounts.batch;
    require!(!batch.activated && batch.approvals.count_ones() >= threshold && now >= batch.not_before && now <= batch.expires_at,
        GpuError::BatchWindow);
    require!(batch.terms.expected_rate_version == config.rate_version, GpuError::BatchRateChanged);
    require!(batch.terms.total_units <= config.rate_d / BATCH_UNITS_DIVISOR, GpuError::BatchTerms);
    let available = vault_amount.checked_sub(config.committed_unpaid).ok_or(GpuError::Arithmetic)?;
    if config.epoch_start == 0 || now >= config.epoch_start.checked_add(EPOCH_SECONDS).ok_or(GpuError::Arithmetic)? {
        config.epoch_start = now;
        config.epoch_base = available;
        config.epoch_committed = 0;
    }
    let committed = math::release_amount(available, config.rate_d, batch.terms.total_units)?.min(batch.terms.max_total);
    require!(committed > 0, GpuError::BatchTerms);
    let epoch_total = config.epoch_committed.checked_add(committed).ok_or(GpuError::Arithmetic)?;
    require!(u128::from(epoch_total) * 100 <= u128::from(config.epoch_base) * EPOCH_CAP_PERCENT, GpuError::EpochCap);
    config.epoch_committed = epoch_total;
    config.committed_unpaid = config.committed_unpaid.checked_add(committed).ok_or(GpuError::Arithmetic)?;
    batch.activated = true;
    batch.committed_total = committed;
    batch.claim_deadline = now.checked_add(CLAIM_WINDOW_SECONDS).ok_or(GpuError::Arithmetic)?;
    Ok(())
}

pub fn claim(ctx: Context<Claim>, index: u32, units: u64, proof: Vec<UnitNode>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let owner = ctx.accounts.owner.key();
    let config = &mut ctx.accounts.config;
    let batch = &mut ctx.accounts.batch;
    require!(batch.activated && !batch.closed && now <= batch.claim_deadline, GpuError::ClaimWindow);
    merkle::verify(&crate::ID, &config.launch, &batch.terms, index, &owner, units, &proof)?;
    let amount = math::share(batch.committed_total, units, batch.terms.total_units)?;
    ctx.accounts.receipt.set_inner(Receipt { batch: batch.key(), index, owner, units, amount, bump: ctx.bumps.receipt });
    if amount > 0 {
        let launch = config.launch;
        let seeds: &[&[u8]] = &[b"omni-gpu-settlement", launch.as_ref(), &[config.authority_bump]];
        token::transfer_checked(CpiContext::new_with_signer(ctx.accounts.token_program.to_account_info(), TransferChecked {
            from: ctx.accounts.vault.to_account_info(), mint: ctx.accounts.mint.to_account_info(),
            to: ctx.accounts.recipient.to_account_info(), authority: ctx.accounts.authority.to_account_info() }, &[seeds]),
            amount, ctx.accounts.mint.decimals)?;
    }
    batch.paid = batch.paid.checked_add(amount).ok_or(GpuError::Arithmetic)?;
    batch.claimed_count = batch.claimed_count.checked_add(1).ok_or(GpuError::Arithmetic)?;
    config.committed_unpaid = config.committed_unpaid.checked_sub(amount).ok_or(GpuError::Arithmetic)?;
    config.paid_total = config.paid_total.checked_add(amount).ok_or(GpuError::Arithmetic)?;
    // Every leaf claimed: the rounding dust returns to availability.
    if batch.claimed_count == batch.terms.leaf_count { release_committed(config, batch)?; }
    Ok(())
}

/// Permissionless after the claim window: whatever was not claimed returns to availability.
pub fn close(ctx: Context<CloseBatch>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let batch = &mut ctx.accounts.batch;
    require!(batch.activated && !batch.closed && now > batch.claim_deadline, GpuError::CloseWindow);
    release_committed(&mut ctx.accounts.config, batch)
}
