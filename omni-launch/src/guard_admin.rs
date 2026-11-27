//! Funding-only guard setup and the emergency buy stop (docs/OMNI_FUNDING_ONLY_HARDENING.md).
use crate::{errors::LaunchError, guard::{self, LaunchGuard}, state::Launch};
use anchor_lang::prelude::*;
use omni_treasury_reserve::config::ReserveConfig;

/// Permissionless and once per launch; trading needs it, so setup runs it before fee routing opens buys.
#[derive(Accounts)]
pub struct InitializeGuard<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(seeds = [b"launch", launch.mint.as_ref()], bump = launch.bump)]
    pub launch: Box<Account<'info, Launch>>,
    #[account(init, payer = payer, space = 8 + LaunchGuard::INIT_SPACE, seeds = [b"guard", launch.key().as_ref()], bump)]
    pub guard: Box<Account<'info, LaunchGuard>>,
    pub system_program: Program<'info, System>,
}

pub fn initialize(ctx: Context<InitializeGuard>) -> Result<()> {
    let guard = &mut ctx.accounts.guard;
    guard.launch = ctx.accounts.launch.key();
    guard.window_start = 0;
    guard.buy_stop_until = 0;
    guard.buy_stop_used = false;
    guard.bump = ctx.bumps.guard;
    Ok(())
}

/// Two distinct governors of the launch's own treasury reserve sign the same transaction.
#[derive(Accounts)]
pub struct GuardStop<'info> {
    pub governor_a: Signer<'info>,
    pub governor_b: Signer<'info>,
    #[account(seeds = [b"launch", launch.mint.as_ref()], bump = launch.bump)]
    pub launch: Box<Account<'info, Launch>>,
    #[account(seeds = [b"reserve", launch.treasury_owner.as_ref(), launch.mint.as_ref()],
        bump = reserve.bump, seeds::program = omni_treasury_reserve::ID,
        constraint = reserve.namespace == launch.treasury_owner @ LaunchError::BuyStop,
        constraint = reserve.mint == launch.mint @ LaunchError::BuyStop)]
    pub reserve: Box<Account<'info, ReserveConfig>>,
    #[account(mut, seeds = [b"guard", launch.key().as_ref()], bump = guard.bump,
        constraint = guard.launch == launch.key() @ LaunchError::Configuration)]
    pub guard: Box<Account<'info, LaunchGuard>>,
}

fn governors(ctx: &Context<GuardStop>) -> Result<()> {
    governors_of(&ctx.accounts.reserve, &ctx.accounts.governor_a.key(), &ctx.accounts.governor_b.key())
}

/// Two distinct signers, both on the reserve's governor roster.
pub(crate) fn governors_of(reserve: &ReserveConfig, a: &Pubkey, b: &Pubkey) -> Result<()> {
    let roster = &reserve.signers[..usize::from(reserve.signer_count).min(reserve.signers.len())];
    require!(guard::two_governors(roster, a, b), LaunchError::BuyStop);
    Ok(())
}

/// Halt new curve and pool buys for at most `BUY_STOP_SECONDS`, once per launch. Sells are never stopped.
pub fn stop(ctx: Context<GuardStop>) -> Result<()> {
    governors(&ctx)?;
    let now = Clock::get()?.unix_timestamp;
    let until = guard::start_stop(ctx.accounts.guard.buy_stop_used, now).map_err(crate::swaps::refusal)?;
    let guard = &mut ctx.accounts.guard;
    guard.buy_stop_until = until;
    guard.buy_stop_used = true;
    emit!(BuysStopped { launch: guard.launch, until });
    Ok(())
}

/// Lift the stop early, with the same two-governor signature. The stop can't be started again afterwards.
pub fn resume(ctx: Context<GuardStop>) -> Result<()> {
    governors(&ctx)?;
    let guard = &mut ctx.accounts.guard;
    require!(guard.buy_stop_used && guard.buy_stop_until != guard::PERMANENT_STOP
        && guard.buy_stop_until > Clock::get()?.unix_timestamp, LaunchError::BuyStop);
    guard.buy_stop_until = 0;
    emit!(BuysResumed { launch: guard.launch });
    Ok(())
}

/// Stop new curve buys for good (a wind-down): sells stay open, so every holder can sell back at the curve price.
/// It can't be lifted; a later forced graduation, once allowed, still can open the pool.
pub fn wind_down(ctx: Context<GuardStop>) -> Result<()> {
    governors(&ctx)?;
    require!(ctx.accounts.launch.phase == crate::state::CURVE_ACTIVE, LaunchError::Phase);
    let guard = &mut ctx.accounts.guard;
    require!(guard.buy_stop_until != guard::PERMANENT_STOP, LaunchError::BuyStop);
    guard.buy_stop_until = guard::PERMANENT_STOP;
    guard.buy_stop_used = true;
    emit!(BuysWoundDown { launch: guard.launch });
    Ok(())
}

#[event]
pub struct BuysWoundDown { pub launch: Pubkey }
#[event]
pub struct BuysStopped { pub launch: Pubkey, pub until: i64 }
#[event]
pub struct BuysResumed { pub launch: Pubkey }
