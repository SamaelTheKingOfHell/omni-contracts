//! The rate controller: one live proposal at a time, pinned to the rate version, bounded and one step at most,
//! public for the full notice once approved (design review finding 1).
use crate::{constants::*, contexts::*, errors::GpuError, state::GpuConfig};
use anchor_lang::prelude::*;
use omni_treasury_reserve::config::ReserveConfig;

/// Bounds and the single step, always against the current rate.
pub fn check_rate(current: u64, new_d: u64) -> Result<()> {
    require!((D_MIN..=D_MAX).contains(&new_d) && new_d != current, GpuError::RateBounds);
    let low = current / MAX_STEP;
    let high = current.checked_mul(MAX_STEP).ok_or(GpuError::Arithmetic)?;
    require!(new_d >= low && new_d <= high, GpuError::RateBounds);
    Ok(())
}

pub fn governor_bit(governance: &ReserveConfig, key: &Pubkey) -> Result<u8> {
    governance.signer_bit(key).map_err(|_| error!(GpuError::NotGovernor))
}

fn no_live_proposal(config: &GpuConfig, now: i64) -> Result<()> {
    require!(config.live_rate_proposal.is_none() || now >= config.live_rate_expires_at, GpuError::RateConflict);
    Ok(())
}

pub fn propose(ctx: Context<ProposeRate>, nonce: u64, new_d: u64, expected_rate_version: u64) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let config = &mut ctx.accounts.config;
    require!(nonce == config.next_rate_nonce, GpuError::RateConflict);
    no_live_proposal(config, now)?;
    require!(expected_rate_version == config.rate_version, GpuError::RateConflict);
    check_rate(config.rate_d, new_d)?;
    let bit = governor_bit(&ctx.accounts.governance, &ctx.accounts.governor.key())?;
    let lifetime = i64::try_from(ctx.accounts.governance.maximum_lifetime_seconds).map_err(|_| error!(GpuError::Arithmetic))?;
    let expires_at = now.checked_add(lifetime).ok_or(GpuError::Arithmetic)?;
    ctx.accounts.proposal.set_inner(crate::state::RateProposal { config: config.key(), nonce, new_d, expected_rate_version,
        effective_after: 0, expires_at, approvals: bit, consumed: false, bump: ctx.bumps.proposal });
    config.live_rate_proposal = Some(nonce);
    config.live_rate_expires_at = expires_at;
    config.next_rate_nonce = nonce.checked_add(1).ok_or(GpuError::Arithmetic)?;
    Ok(())
}

/// Reaching the threshold starts the notice; the proposal then stays activatable for a fixed window.
pub fn approve(ctx: Context<ApproveRate>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let threshold = u32::from(ctx.accounts.governance.threshold);
    let bit = governor_bit(&ctx.accounts.governance, &ctx.accounts.governor.key())?;
    let proposal = &mut ctx.accounts.proposal;
    require!(!proposal.consumed && now < proposal.expires_at, GpuError::RateWindow);
    proposal.approvals |= bit;
    if proposal.effective_after == 0 && proposal.approvals.count_ones() >= threshold {
        proposal.effective_after = now.checked_add(RATE_NOTICE_SECONDS).ok_or(GpuError::Arithmetic)?;
        proposal.expires_at = proposal.effective_after.checked_add(RATE_ACTIVATION_WINDOW_SECONDS).ok_or(GpuError::Arithmetic)?;
        ctx.accounts.config.live_rate_expires_at = proposal.expires_at;
    }
    Ok(())
}

/// Permissionless once due; the rate version and the step are checked again against the current rate.
pub fn activate(ctx: Context<ActivateRate>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let threshold = u32::from(ctx.accounts.governance.threshold);
    let proposal = &mut ctx.accounts.proposal;
    let config = &mut ctx.accounts.config;
    require!(!proposal.consumed && proposal.effective_after != 0 && proposal.approvals.count_ones() >= threshold
        && now >= proposal.effective_after && now < proposal.expires_at, GpuError::RateWindow);
    require!(proposal.expected_rate_version == config.rate_version, GpuError::RateConflict);
    check_rate(config.rate_d, proposal.new_d)?;
    config.rate_d = proposal.new_d;
    config.rate_version = config.rate_version.checked_add(1).ok_or(GpuError::Arithmetic)?;
    proposal.consumed = true;
    config.live_rate_proposal = None;
    config.live_rate_expires_at = 0;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::check_rate;
    use crate::constants::*;

    #[test]
    fn one_step_inside_the_bounds() {
        check_rate(D_START, D_START * 2).unwrap();
        check_rate(D_START, D_START / 2).unwrap();
        assert!(check_rate(D_START, D_START * 2 + 1).is_err(), "more than double");
        assert!(check_rate(D_START, D_START / 2 - 1).is_err(), "less than half");
        assert!(check_rate(D_START, D_START).is_err(), "no-op change");
        assert!(check_rate(D_MAX, D_MAX * 2).is_err(), "above the maximum");
        assert!(check_rate(D_MIN, D_MIN / 2).is_err(), "below the minimum");
        check_rate(D_MIN * 2, D_MIN).unwrap();
    }
}
