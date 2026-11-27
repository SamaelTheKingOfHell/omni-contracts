use crate::{
    community_governance::approval_mask, errors::LaunchError, gpu_contexts::*, gpu_state::*,
    gpu_target,
};
use anchor_lang::prelude::*;
use anchor_spl::token::{self, TransferChecked};

/// Only an immutable published target can be proposed; this does not verify future GPU jobs.
pub fn propose(ctx: Context<ProposeGpuActivation>, terms: GpuActivationTerms) -> Result<()> {
    // Version 3: community and GPU tokens move only through these governed methods, and only after graduation.
    require!(crate::guard::payouts_open(ctx.accounts.launch.phase), crate::errors::LaunchError::FundingOnly);
    let reserve = &mut ctx.accounts.gpu_reserve;
    reserve.validate_locked()?;
    require!(terms.nonce == reserve.next_nonce, LaunchError::GpuWindow);
    gpu_target::validate_target(
        &ctx.accounts.target_program,
        &ctx.accounts.program_data,
        &terms,
    )?;
    let approvals = approval_mask(
        &ctx.accounts.governance_reserve,
        &[ctx.accounts.governor.key()],
    )?;
    require!(approvals != 0, LaunchError::GpuApproval);
    let (not_before, expires_at) = reserve.window(Clock::get()?.unix_timestamp)?;
    ctx.accounts.activation.set_inner(GpuActivation {
        reserve: reserve.key(),
        terms,
        not_before,
        expires_at,
        approvals,
        executed: false,
        bump: ctx.bumps.activation,
    });
    reserve.next_nonce = reserve
        .next_nonce
        .checked_add(1)
        .ok_or(LaunchError::Arithmetic)?;
    let proposal = &ctx.accounts.activation;
    emit!(GpuActivationProposed {
        activation: proposal.key(),
        reserve: reserve.key(),
        terms: proposal.terms.clone(),
        not_before,
        expires_at
    });
    Ok(())
}

/// Actual original governors approve exact terms; repeated signatures carry one immutable bit.
pub fn approve(ctx: Context<ApproveGpuActivation>) -> Result<()> {
    // Version 3: community and GPU tokens move only through these governed methods, and only after graduation.
    require!(crate::guard::payouts_open(ctx.accounts.launch.phase), crate::errors::LaunchError::FundingOnly);
    ctx.accounts.gpu_reserve.validate_locked()?;
    let proposal = &mut ctx.accounts.activation;
    require!(
        !proposal.executed && Clock::get()?.unix_timestamp <= proposal.expires_at,
        LaunchError::GpuWindow
    );
    let bit = approval_mask(
        &ctx.accounts.governance_reserve,
        &[ctx.accounts.governor.key()],
    )?;
    require!(bit != 0, LaunchError::GpuApproval);
    proposal.approvals |= bit;
    emit!(GpuActivationApproved {
        activation: proposal.key(),
        approvals: proposal.approvals
    });
    Ok(())
}

/// Once-only fixed-amount migration to a fixed program-owned ATA; never invoke arbitrary target code.
pub fn execute(ctx: Context<ExecuteGpuActivation>) -> Result<()> {
    // Version 3: community and GPU tokens move only through these governed methods, and only after graduation.
    require!(crate::guard::payouts_open(ctx.accounts.launch.phase), crate::errors::LaunchError::FundingOnly);
    let reserve = &ctx.accounts.gpu_reserve;
    reserve.validate_locked()?;
    require!(
        // Version 3: a forced graduation shrinks the GPU allocation to its earned share.
        reserve.original_allocation <= allocation(ctx.accounts.launch.original_supply)?.gpu,
        LaunchError::GpuCustody
    );
    approval_mask(&ctx.accounts.governance_reserve, &[])?;
    ctx.accounts.activation.validate_execution(
        ctx.accounts.governance_reserve.threshold,
        ctx.accounts.governance_reserve.signer_count,
        Clock::get()?.unix_timestamp,
    )?;
    gpu_target::validate_target(
        &ctx.accounts.target_program,
        &ctx.accounts.program_data,
        &ctx.accounts.activation.terms,
    )?;
    let amount = reserve.original_allocation;
    require!(
        ctx.accounts.gpu_vault.amount >= amount,
        LaunchError::Insolvent
    );
    let before = ctx.accounts.gpu_vault.amount;
    let destination_before = ctx.accounts.destination.amount;
    let launch_key = ctx.accounts.launch.key();
    let bump = [reserve.bump];
    let seeds: &[&[u8]] = &[b"gpu-reserve", launch_key.as_ref(), &bump];
    token::transfer_checked(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            TransferChecked {
                from: ctx.accounts.gpu_vault.to_account_info(),
                mint: ctx.accounts.mint.to_account_info(),
                to: ctx.accounts.destination.to_account_info(),
                authority: reserve.to_account_info(),
            },
            &[seeds],
        ),
        amount,
        ctx.accounts.mint.decimals,
    )?;
    ctx.accounts.gpu_vault.reload()?;
    ctx.accounts.destination.reload()?;
    require!(
        ctx.accounts.gpu_vault.amount
            == before.checked_sub(amount).ok_or(LaunchError::Arithmetic)?
            && ctx.accounts.destination.amount
                == destination_before
                    .checked_add(amount)
                    .ok_or(LaunchError::Arithmetic)?,
        LaunchError::GpuCustody
    );
    ctx.accounts.gpu_reserve.migrated_amount = amount;
    ctx.accounts.activation.executed = true;
    emit!(GpuReserveMigrated {
        reserve: ctx.accounts.gpu_reserve.key(),
        activation: ctx.accounts.activation.key(),
        target_program: ctx.accounts.activation.terms.target_program,
        destination: ctx.accounts.destination.key(),
        amount
    });
    Ok(())
}

#[event]
pub struct GpuReserveInitialized {
    pub reserve: Pubkey,
    pub launch: Pubkey,
    pub vault: Pubkey,
    pub amount: u64,
    pub notice_seconds: u64,
    pub execution_window_seconds: u64,
}
#[event]
pub struct GpuActivationProposed {
    pub activation: Pubkey,
    pub reserve: Pubkey,
    pub terms: GpuActivationTerms,
    pub not_before: i64,
    pub expires_at: i64,
}
#[event]
pub struct GpuActivationApproved {
    pub activation: Pubkey,
    pub approvals: u8,
}
#[event]
pub struct GpuReserveMigrated {
    pub reserve: Pubkey,
    pub activation: Pubkey,
    pub target_program: Pubkey,
    pub destination: Pubkey,
    pub amount: u64,
}
