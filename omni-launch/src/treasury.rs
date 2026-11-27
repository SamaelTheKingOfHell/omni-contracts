use crate::{errors::LaunchError, state::*, transfers};
use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};
use omni_treasury_reserve::config::ReserveConfig;

#[derive(Accounts)]
pub struct ReleaseTeam<'info> {
    #[account(mut, has_one = mint, seeds = [b"launch", mint.key().as_ref()], bump = launch.bump)]
    pub launch: Box<Account<'info, Launch>>,
    pub mint: Box<Account<'info, Mint>>,
    #[account(mut, seeds = [b"team", launch.key().as_ref()], bump,
        token::mint = mint, token::authority = launch)]
    pub team_vault: Box<Account<'info, TokenAccount>>,
    #[account(seeds = [b"reserve", launch.treasury_owner.as_ref(), mint.key().as_ref()],
        bump = reserve.bump, seeds::program = omni_treasury_reserve::ID,
        constraint = reserve.namespace == launch.treasury_owner @ LaunchError::Recipient,
        constraint = reserve.mint == mint.key() @ LaunchError::Mint,
        constraint = reserve.threshold >= 2 && reserve.minimum_delay_seconds > 0 @ LaunchError::Recipient)]
    pub reserve: Box<Account<'info, ReserveConfig>>,
    #[account(mut, address = reserve.vault, token::mint = mint, token::authority = reserve)]
    pub recipient: Box<Account<'info, TokenAccount>>,
    pub token_program: Program<'info, Token>,
}

/// Treasury recipients cannot be supplied ad hoc or changed by an initializer.
/// The destination program already requires independent exact campaign approvals.
pub fn release(ctx: Context<ReleaseTeam>) -> Result<()> {
    let launch = &ctx.accounts.launch;
    require!(
        launch.phase == GRADUATED && !launch.team_released,
        LaunchError::Phase
    );
    // After a forced graduation the vault holds only the team's earned share (the rest was burned).
    let amount = ctx.accounts.team_vault.amount.min(launch.original_supply / 10);
    require!(amount > 0, LaunchError::Insolvent);
    transfers::from_launch(
        &ctx.accounts.token_program,
        &ctx.accounts.team_vault,
        &ctx.accounts.recipient,
        &ctx.accounts.mint,
        launch.to_account_info(),
        launch.mint,
        launch.bump,
        amount,
    )?;
    ctx.accounts.launch.team_released = true;
    Ok(())
}
