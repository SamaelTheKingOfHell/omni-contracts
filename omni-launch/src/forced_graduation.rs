//! Forced graduation: the way out if the curve stalls (owner decision 27 November 2026,
//! docs/OMNI_FUNDING_ONLY_HARDENING.md). Two reserve governors announce it, at the earliest 90 days after the
//! first buy or once half the sale sold. Buys stop at once and sells stay open, so anyone who disagrees can sell
//! back at the curve price during the notice. Afterwards anyone carries it out: the reserve actually raised opens
//! the pool at the current curve price and every unsold token is burned. The team, community and GPU allocations each
//! keep only the share that matches how much of the sale sold, and the rest is burned: the whole supply shrinks with
//! the sale, so a thin pool never faces a full-size community or GPU allocation (review of PR 22, finding 1).
use crate::{errors::LaunchError, graduation, guard::{self, LaunchGuard}, state::*, transfers};
use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};
use omni_treasury_reserve::config::ReserveConfig;

/// One per launch, created by the announcement.
#[account]
#[derive(InitSpace)]
pub struct ForcedGraduationNotice {
    pub launch: Pubkey,
    pub announced_at: i64,
    /// The forced graduation can be carried out from this time on.
    pub effective_at: i64,
    pub executed: bool,
    pub bump: u8,
}

#[derive(Accounts)]
pub struct AnnounceForcedGraduation<'info> {
    #[account(mut)]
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
    #[account(init, payer = governor_a, space = 8 + ForcedGraduationNotice::INIT_SPACE,
        seeds = [b"forced", launch.key().as_ref()], bump)]
    pub notice: Box<Account<'info, ForcedGraduationNotice>>,
    pub system_program: Program<'info, System>,
}

pub fn announce(ctx: Context<AnnounceForcedGraduation>) -> Result<()> {
    let a = &ctx.accounts;
    crate::guard_admin::governors_of(&a.reserve, &a.governor_a.key(), &a.governor_b.key())?;
    require!(a.launch.phase == CURVE_ACTIVE, LaunchError::Phase);
    let now = Clock::get()?.unix_timestamp;
    let effective_at = guard::admit_force_announcement(a.guard.window_start, a.launch.sold_tokens,
        a.launch.sale_cap_tokens, a.reserve.minimum_delay_seconds, now).map_err(crate::swaps::refusal)?;
    let guard = &mut ctx.accounts.guard;
    guard.buy_stop_until = guard::PERMANENT_STOP;
    guard.buy_stop_used = true;
    let notice = &mut ctx.accounts.notice;
    notice.launch = ctx.accounts.launch.key();
    notice.announced_at = now;
    notice.effective_at = effective_at;
    notice.executed = false;
    notice.bump = ctx.bumps.notice;
    emit!(ForcedGraduationAnnounced { launch: notice.launch, effective_at,
        sold_tokens: ctx.accounts.launch.sold_tokens, quote_reserves: ctx.accounts.launch.real_quote_reserves });
    Ok(())
}

/// The graduation accounts (as in `Graduate`, with the team vault writable) plus the notice and the guard.
#[derive(Accounts)]
pub struct ForcedGraduate<'info> {
    #[account(mut, has_one = mint, has_one = quote_mint,
        seeds = [b"launch", mint.key().as_ref()], bump = launch.bump,
        constraint = launch.account_version == 2 && launch.fee_routing_ready @ LaunchError::FeeRouting)]
    pub launch: Box<Account<'info, Launch>>,
    #[account(mut, address = launch.mint, constraint = mint.mint_authority.is_none() @ LaunchError::Mint,
        constraint = mint.freeze_authority.is_none() @ LaunchError::Mint)]
    pub mint: Box<Account<'info, Mint>>,
    #[account(address = launch.quote_mint)]
    pub quote_mint: Box<Account<'info, Mint>>,
    #[account(mut, seeds = [b"base", launch.key().as_ref()], bump, token::mint = mint, token::authority = launch)]
    pub base_vault: Box<Account<'info, TokenAccount>>,
    #[account(mut, seeds = [b"quote", launch.key().as_ref()], bump, token::mint = quote_mint, token::authority = launch)]
    pub quote_vault: Box<Account<'info, TokenAccount>>,
    #[account(mut, seeds = [b"community", launch.key().as_ref()], bump, token::mint = mint, token::authority = launch)]
    pub community_vault: Box<Account<'info, TokenAccount>>,
    #[account(mut, seeds = [b"team", launch.key().as_ref()], bump, token::mint = mint, token::authority = launch)]
    pub team_vault: Box<Account<'info, TokenAccount>>,
    #[account(mut, seeds = [b"pool-base", launch.key().as_ref()], bump, token::mint = mint, token::authority = launch)]
    pub pool_base_vault: Box<Account<'info, TokenAccount>>,
    #[account(mut, seeds = [b"pool-quote", launch.key().as_ref()], bump,
        token::mint = quote_mint, token::authority = launch)]
    pub pool_quote_vault: Box<Account<'info, TokenAccount>>,
    pub token_program: Program<'info, Token>,
    #[account(mut, has_one = launch, has_one = mint,
        seeds = [b"gpu-reserve", launch.key().as_ref()], bump = gpu_reserve.bump)]
    pub gpu_reserve: Box<Account<'info, crate::gpu_state::GpuReserve>>,
    #[account(mut, seeds = [b"gpu-vault", launch.key().as_ref()], bump,
        token::mint = mint, token::authority = gpu_reserve,
        constraint = gpu_vault.delegate.is_none() && gpu_vault.close_authority.is_none() && !gpu_vault.is_frozen() @ LaunchError::GpuCustody)]
    pub gpu_vault: Box<Account<'info, TokenAccount>>,
    #[account(mut, has_one = launch, seeds = [b"community-policy", launch.key().as_ref()], bump = community_config.bump)]
    pub community_config: Box<Account<'info, crate::community_state::CommunityConfig>>,
    #[account(mut, has_one = launch, seeds = [b"forced", launch.key().as_ref()], bump = notice.bump)]
    pub notice: Box<Account<'info, ForcedGraduationNotice>>,
    #[account(mut, seeds = [b"guard", launch.key().as_ref()], bump = guard.bump,
        constraint = guard.launch == launch.key() @ LaunchError::Configuration)]
    pub guard: Box<Account<'info, LaunchGuard>>,
}

pub fn execute(mut ctx: Context<ForcedGraduate>) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    require!(!ctx.accounts.notice.executed && now >= ctx.accounts.notice.effective_at, LaunchError::ForceGraduation);
    let launch = &ctx.accounts.launch;
    require!(launch.phase == CURVE_ACTIVE, LaunchError::Phase);
    let allocation = graduation::checked_terms(launch)?;
    let (sold, quote, cap) = (launch.sold_tokens, launch.real_quote_reserves, launch.sale_cap_tokens);
    require!(sold > 0 && quote > 0, LaunchError::ForceGraduation);
    let tokens = omni_curve_core::migration_tokens_at(&launch.curve_config(), sold, quote)
        .map_err(|_| error!(LaunchError::Configuration))?;
    let share = |amount: u64| guard::earned_share(amount, sold, cap);
    let team_burned = allocation.team_tokens - share(allocation.team_tokens);
    let a = &mut ctx.accounts;
    let burned_surplus = graduation::seed(graduation::Seeding { launch: &mut a.launch, mint: &a.mint,
        quote_mint: &a.quote_mint, base_vault: &mut a.base_vault, quote_vault: &a.quote_vault,
        community_vault: &a.community_vault, team_vault: &a.team_vault, pool_base_vault: &mut a.pool_base_vault,
        pool_quote_vault: &mut a.pool_quote_vault, token_program: &a.token_program, gpu_reserve: &a.gpu_reserve,
        gpu_vault: &a.gpu_vault, community_config: &a.community_config }, &allocation, tokens, quote)?;
    if team_burned > 0 {
        let (mint_key, bump) = (a.launch.mint, a.launch.bump);
        transfers::burn_from_launch(&a.token_program, &a.team_vault, &a.mint, a.launch.to_account_info(),
            mint_key, bump, team_burned)?;
        a.team_vault.reload()?;
        require!(a.team_vault.amount >= allocation.team_tokens - team_burned, LaunchError::Insolvent);
    }
    // Community budgets shrink the same way (never below what is already committed; nothing is before graduation).
    let config = &mut a.community_config;
    let quest = share(config.quest_budget).max(config.quest_committed);
    let competition = share(config.competition_budget).max(config.competition_committed);
    let community_burned = (config.quest_budget - quest) + (config.competition_budget - competition);
    config.quest_budget = quest;
    config.competition_budget = competition;
    if community_burned > 0 {
        let (mint_key, bump) = (a.launch.mint, a.launch.bump);
        transfers::burn_from_launch(&a.token_program, &a.community_vault, &a.mint, a.launch.to_account_info(),
            mint_key, bump, community_burned)?;
        a.community_vault.reload()?;
    }
    require!(a.community_vault.amount >= a.community_config.liability()?, LaunchError::Insolvent);
    // The GPU allocation too; the GPU release program pays out of whatever its vault receives.
    let gpu_kept = share(a.gpu_reserve.original_allocation);
    let gpu_burned = a.gpu_reserve.original_allocation - gpu_kept;
    if gpu_burned > 0 {
        let (launch_key, bump) = (a.launch.key(), a.gpu_reserve.bump);
        transfers::burn_from_gpu_reserve(&a.token_program, &a.gpu_vault, &a.mint, a.gpu_reserve.to_account_info(),
            launch_key, bump, gpu_burned)?;
        a.gpu_vault.reload()?;
    }
    require!(a.gpu_vault.amount >= gpu_kept, LaunchError::Insolvent);
    a.gpu_reserve.original_allocation = gpu_kept;
    // The pool trades from now on; the per-buy cap and one buy per transaction still apply there.
    a.guard.buy_stop_until = 0;
    a.notice.executed = true;
    emit!(ForcedGraduated { launch: a.launch.key(), sold_tokens: sold, initial_base: tokens, initial_quote: quote,
        burned_surplus, team_burned, community_burned, gpu_burned });
    Ok(())
}

#[event]
pub struct ForcedGraduationAnnounced { pub launch: Pubkey, pub effective_at: i64, pub sold_tokens: u64, pub quote_reserves: u64 }
#[event]
pub struct ForcedGraduated {
    pub launch: Pubkey,
    pub sold_tokens: u64,
    pub initial_base: u64,
    pub initial_quote: u64,
    pub burned_surplus: u64,
    pub team_burned: u64,
    pub community_burned: u64,
    pub gpu_burned: u64,
}
