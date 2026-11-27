use crate::{errors::QuoteError,math,source,stake_contexts::*,state::QuoteConfig,transfer};
use anchor_lang::prelude::*;
use anchor_spl::token::{self,TransferChecked};

fn discard_cohort_remainder(config:&mut QuoteConfig) -> Result<()> {
    // Sub-atomic division dust must not be reassigned to a later stake cohort.
    config.forfeited_index_remainders=config.forfeited_index_remainders
        .checked_add(config.index_remainder).ok_or(QuoteError::Arithmetic)?;
    config.index_remainder=0;
    Ok(())
}

/// Deposits actual classic OMNI and checkpoints earlier rewards before adding owner weight.
pub fn stake(ctx:Context<Stake>,amount:u64) -> Result<()> {
    require!(amount>0,QuoteError::InvalidAmount);
    // Keep principal out of graduation holdings until the final root is immutable.
    require!(ctx.accounts.config.root_set, QuoteError::SnapshotRequired);
    source::synchronized(&ctx.accounts.launch.to_account_info(),&ctx.accounts.config)?;
    let c=&mut ctx.accounts.config;
    require!(ctx.accounts.principal_vault.amount>=c.total_principal,QuoteError::Insolvent);
    let p=&mut ctx.accounts.position;
    if p.config==Pubkey::default() {
        p.config=c.key();p.owner=ctx.accounts.owner.key();p.reward_index=c.reward_index;
        p.bump=ctx.bumps.position;
    }
    require!(p.config==c.key() && p.owner==ctx.accounts.owner.key(),QuoteError::Unauthorized);
    math::checkpoint(p,c.reward_index)?;
    p.principal=math::add(p.principal,amount)?;
    c.total_principal=math::add(c.total_principal,amount)?;
    discard_cohort_remainder(c)?;
    let cooldown=i64::try_from(c.staking_cooldown_seconds).map_err(|_|error!(QuoteError::Arithmetic))?;
    p.unlock_at=Clock::get()?.unix_timestamp.checked_add(cooldown).ok_or(QuoteError::Arithmetic)?;
    token::transfer_checked(CpiContext::new(ctx.accounts.token_program.to_account_info(),TransferChecked {
        from:ctx.accounts.owner_tokens.to_account_info(),mint:ctx.accounts.mint.to_account_info(),
        to:ctx.accounts.principal_vault.to_account_info(),authority:ctx.accounts.owner.to_account_info(),
    }),amount,ctx.accounts.mint.decimals)?;
    emit!(crate::PrincipalChanged{config:c.key(),owner:p.owner,principal:p.principal,
        total_principal:c.total_principal,unlock_at:p.unlock_at});
    Ok(())
}

/// Returns only the signing owner's principal after the explicit immutable cooldown.
pub fn withdraw(ctx:Context<Withdraw>,amount:u64) -> Result<()> {
    require!(amount>0,QuoteError::InvalidAmount);
    source::synchronized(&ctx.accounts.launch.to_account_info(),&ctx.accounts.config)?;
    let c=&mut ctx.accounts.config;
    let p=&mut ctx.accounts.position;
    require!(Clock::get()?.unix_timestamp>=p.unlock_at,QuoteError::Cooldown);
    require!(ctx.accounts.principal_vault.amount>=c.total_principal,QuoteError::Insolvent);
    math::checkpoint(p,c.reward_index)?;
    p.principal=p.principal.checked_sub(amount).ok_or(QuoteError::InvalidAmount)?;
    c.total_principal=c.total_principal.checked_sub(amount).ok_or(QuoteError::Insolvent)?;
    discard_cohort_remainder(c)?;
    transfer::from_config(c,&ctx.accounts.principal_vault,&ctx.accounts.mint,
        &ctx.accounts.owner_tokens,&ctx.accounts.token_program,amount)?;
    emit!(crate::PrincipalChanged{config:c.key(),owner:p.owner,principal:p.principal,
        total_principal:c.total_principal,unlock_at:p.unlock_at});
    Ok(())
}

/// Pays earned SPL quote only; cooldown and membership do not gate already-earned rewards.
pub fn claim(ctx:Context<ClaimStaking>) -> Result<()> {
    let c=&mut ctx.accounts.config;
    let p=&mut ctx.accounts.position;
    math::checkpoint(p,c.reward_index)?;
    let amount=p.accrued;
    require!(amount>0,QuoteError::NothingToClaim);
    let liability=c.staking_received.checked_sub(c.staking_paid).ok_or(QuoteError::Insolvent)?;
    require!(ctx.accounts.staking_vault.amount>=liability,QuoteError::Insolvent);
    let spendable=liability.checked_sub(c.staking_unallocated).ok_or(QuoteError::Insolvent)?;
    require!(amount<=spendable,QuoteError::Insolvent);
    p.accrued=0;c.staking_paid=math::add(c.staking_paid,amount)?;
    transfer::from_config(c,&ctx.accounts.staking_vault,&ctx.accounts.quote_mint,
        &ctx.accounts.owner_quote,&ctx.accounts.token_program,amount)?;
    emit!(crate::StakingQuoteClaimed{config:c.key(),owner:p.owner,amount});
    Ok(())
}
