use crate::{errors::LaunchError, events::LaunchGraduated, pool_contexts::*, state::*, transfers};
use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};
use omni_curve_core::{liquidity_token_match, required_migration_tokens, SupplyAllocation};

/// Seed real custom pool assets at terminal curve price; no admin attestation,
/// external venue, unbacked FDV trigger or withdrawal right participates.
pub fn graduate(mut ctx: Context<Graduate>) -> Result<()> {
    let launch = &ctx.accounts.launch;
    require!(
        launch.phase == CURVE_COMPLETE && launch.sold_tokens == launch.sale_cap_tokens,
        LaunchError::Phase
    );
    let allocation = checked_terms(launch)?;
    let quote = launch.real_quote_reserves;
    require!(
        quote >= GRADUATION_NET_QUOTE,
        LaunchError::GraduationBacking
    );
    let tokens = required_migration_tokens(&launch.curve_config(), quote)
        .map_err(|_| error!(LaunchError::Configuration))?;
    let a = &mut ctx.accounts;
    seed(Seeding { launch: &mut a.launch, mint: &a.mint, quote_mint: &a.quote_mint, base_vault: &mut a.base_vault,
        quote_vault: &a.quote_vault, community_vault: &a.community_vault, team_vault: &a.team_vault,
        pool_base_vault: &mut a.pool_base_vault, pool_quote_vault: &mut a.pool_quote_vault,
        token_program: &a.token_program, gpu_reserve: &a.gpu_reserve, gpu_vault: &a.gpu_vault,
        community_config: &a.community_config }, &allocation, tokens, quote)?;
    Ok(())
}

/// The launch's recorded curve state is valid for its immutable terms; returns the supply allocation.
pub(crate) fn checked_terms(launch: &Launch) -> Result<SupplyAllocation> {
    let config = launch.curve_config();
    launch.curve_state().validate(&config).map_err(|_| error!(LaunchError::Quote))?;
    config.validate().map_err(|_| error!(LaunchError::Configuration))
}

/// The accounts a graduation (normal or forced) moves or checks.
pub(crate) struct Seeding<'a, 'info> {
    pub launch: &'a mut Box<Account<'info, Launch>>,
    pub mint: &'a Box<Account<'info, Mint>>,
    pub quote_mint: &'a Box<Account<'info, Mint>>,
    pub base_vault: &'a mut Box<Account<'info, TokenAccount>>,
    pub quote_vault: &'a Box<Account<'info, TokenAccount>>,
    pub community_vault: &'a Box<Account<'info, TokenAccount>>,
    pub team_vault: &'a Box<Account<'info, TokenAccount>>,
    pub pool_base_vault: &'a mut Box<Account<'info, TokenAccount>>,
    pub pool_quote_vault: &'a mut Box<Account<'info, TokenAccount>>,
    pub token_program: &'a Program<'info, Token>,
    pub gpu_reserve: &'a Box<Account<'info, crate::gpu_state::GpuReserve>>,
    pub gpu_vault: &'a Box<Account<'info, TokenAccount>>,
    pub community_config: &'a Box<Account<'info, crate::community_state::CommunityConfig>>,
}

/// Check every reserve's backing, move `tokens` and `quote` into the pool, burn everything else left in the
/// base vault, and mark the launch graduated. Returns the burned surplus.
pub(crate) fn seed(s: Seeding, allocation: &SupplyAllocation, tokens: u64, quote: u64) -> Result<u64> {
    let launch = &***s.launch;
    // Version 2: awards paid during the curve left the community vault legitimately; backing counts them.
    let community = &s.community_config;
    let community_allocation = crate::gpu_state::allocation(launch.original_supply)?.community;
    let community_paid = community.quest_paid.checked_add(community.competition_paid).ok_or(LaunchError::Insolvent)?;
    let community_backing = s.community_vault.amount.checked_add(community_paid).ok_or(LaunchError::Insolvent)?;
    require!(
        community.quest_budget.checked_add(community.competition_budget) == Some(community_allocation)
            && s.community_vault.amount >= community.liability()?,
        LaunchError::Insolvent
    );
    s.gpu_reserve.validate_backing(launch.original_supply, community_backing, s.gpu_vault.amount)?;
    require!(
        tokens > 0
            && tokens <= allocation.migration_tokens
            && community_backing >= community_allocation
            && s.team_vault.amount >= allocation.team_tokens
            && s.base_vault.amount >= allocation.migration_tokens
            && s.quote_vault.amount >= quote,
        LaunchError::Insolvent
    );
    require!(!s.pool_base_vault.is_frozen() && !s.pool_quote_vault.is_frozen(), LaunchError::Mint);
    let (mint_key, bump, authority) = (launch.mint, launch.bump, s.launch.to_account_info());
    transfers::from_launch(s.token_program, s.base_vault, s.pool_base_vault, s.mint, authority.clone(), mint_key, bump, tokens)?;
    transfers::from_launch(s.token_program, s.quote_vault, s.pool_quote_vault, s.quote_mint, authority.clone(), mint_key, bump, quote)?;
    s.pool_base_vault.reload()?;
    s.pool_quote_vault.reload()?;
    require!(s.pool_base_vault.amount >= tokens && s.pool_quote_vault.amount >= quote, LaunchError::Insolvent);
    // Version 2: everything left in the base vault (the unpaired surplus, plus any OMNI sold back to the
    // curve and not resold) is burned, so no one controls it and circulating supply is honest.
    s.base_vault.reload()?;
    let burned_surplus = s.base_vault.amount;
    if burned_surplus > 0 {
        transfers::burn_from_launch(s.token_program, s.base_vault, s.mint, authority, mint_key, bump, burned_surplus)?;
        s.base_vault.reload()?;
        require!(s.base_vault.amount == 0, LaunchError::Insolvent);
    }
    let (pool_base, pool_quote, launch_key) = (s.pool_base_vault.key(), s.pool_quote_vault.key(), s.launch.key());
    let launch = &mut ***s.launch;
    launch.pool_base_reserves = tokens;
    launch.pool_quote_reserves = quote;
    launch.initial_pool_base = tokens;
    launch.initial_pool_quote = quote;
    launch.real_quote_reserves = 0;
    launch.graduation_slot = Clock::get()?.slot;
    launch.phase = GRADUATED;
    emit!(LaunchGraduated {
        launch: launch_key,
        mint: launch.mint,
        quote_mint: launch.quote_mint,
        pool_base_vault: pool_base,
        pool_quote_vault: pool_quote,
        initial_base: tokens,
        initial_quote: quote,
        slot: launch.graduation_slot,
        last_curve_swap_sequence: launch.swap_sequence,
        burned_surplus
    });
    Ok(burned_surplus)
}

/// Match curve LP fees with voluntarily donated OMNI at current pool price;
/// avoid an arbitrary quote-only injection that could reward front-running.
/// Donors receive no redeemable LP rights over permanent protocol liquidity.
pub fn compound_lp(ctx: Context<CompoundLp>, maximum_base_in: u64, deadline: u64) -> Result<()> {
    let launch = &ctx.accounts.launch;
    require!(Clock::get()?.slot <= deadline, LaunchError::Expired);
    require!(launch.phase == GRADUATED, LaunchError::Phase);
    require!(
        ctx.accounts.fee_vault.amount >= launch.escrow_obligation()?
            && ctx.accounts.pool_base_vault.amount >= launch.pool_base_reserves
            && ctx.accounts.pool_quote_vault.amount >= launch.pool_quote_reserves,
        LaunchError::Insolvent
    );
    let pending = launch
        .lp_fees
        .checked_sub(launch.lp_compounded_quote)
        .ok_or_else(|| error!(LaunchError::Insolvent))?;
    require!(pending > 0, LaunchError::Quote);
    let base = liquidity_token_match(&launch.pool_state(), pending)
        .map_err(|_| error!(LaunchError::Quote))?;
    require!(base <= maximum_base_in, LaunchError::Slippage);
    transfers::from_trader(
        &ctx.accounts.token_program,
        &ctx.accounts.donor_base,
        &ctx.accounts.pool_base_vault,
        &ctx.accounts.mint,
        &ctx.accounts.donor,
        base,
    )?;
    transfers::from_launch(
        &ctx.accounts.token_program,
        &ctx.accounts.fee_vault,
        &ctx.accounts.pool_quote_vault,
        &ctx.accounts.quote_mint,
        launch.to_account_info(),
        launch.mint,
        launch.bump,
        pending,
    )?;
    let launch = &mut ctx.accounts.launch;
    launch.pool_base_reserves = launch
        .pool_base_reserves
        .checked_add(base)
        .ok_or_else(|| error!(LaunchError::Arithmetic))?;
    launch.pool_quote_reserves = launch
        .pool_quote_reserves
        .checked_add(pending)
        .ok_or_else(|| error!(LaunchError::Arithmetic))?;
    launch.lp_compounded_quote = launch.lp_fees;
    ctx.accounts.fee_vault.reload()?;
    ctx.accounts.pool_base_vault.reload()?;
    ctx.accounts.pool_quote_vault.reload()?;
    require!(
        ctx.accounts.fee_vault.amount >= launch.escrow_obligation()?
            && ctx.accounts.pool_base_vault.amount >= launch.pool_base_reserves
            && ctx.accounts.pool_quote_vault.amount >= launch.pool_quote_reserves,
        LaunchError::Insolvent
    );
    Ok(())
}
