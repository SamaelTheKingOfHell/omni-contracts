use crate::{errors::LaunchError, state::Launch};
use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};
use omni_quote_rewards::{program::OmniQuoteRewards, state::QuoteConfig};
use omni_treasury_reserve::config::ReserveConfig;

#[derive(Accounts)]
pub struct InitializeFeeRouting<'info> {
    #[account(mut, address = launch.initializer)]
    pub initializer: Signer<'info>,
    #[account(mut, has_one = mint, has_one = quote_mint,
        seeds = [b"launch", mint.key().as_ref()], bump = launch.bump)]
    pub launch: Box<Account<'info, Launch>>,
    pub mint: Box<Account<'info, Mint>>,
    pub quote_mint: Box<Account<'info, Mint>>,
    #[account(seeds = [b"reserve", launch.treasury_owner.as_ref(), mint.key().as_ref()],
        bump = reserve.bump, seeds::program = omni_treasury_reserve::ID,
        constraint = reserve.namespace == launch.treasury_owner && reserve.mint == mint.key() @ LaunchError::FeeRouting)]
    pub reserve: Box<Account<'info, ReserveConfig>>,
    #[account(seeds = [b"reserve", launch.treasury_owner.as_ref(), quote_mint.key().as_ref()],
        bump = quote_reserve.bump, seeds::program = omni_treasury_reserve::ID,
        constraint = quote_reserve.namespace == launch.treasury_owner && quote_reserve.mint == quote_mint.key() @ LaunchError::FeeRouting)]
    pub quote_reserve: Box<Account<'info, ReserveConfig>>,
    /// CHECK: Canonical PDA, initialized and owned by the exact quote program via CPI.
    #[account(mut, seeds = [b"quote-rewards", launch.key().as_ref()], bump, seeds::program = quote_program.key())]
    pub quote_rewards: UncheckedAccount<'info>,
    /// CHECK: Canonical SPL vault initialized by the exact quote program via CPI.
    #[account(mut, seeds = [b"founder-quote", quote_rewards.key().as_ref()], bump, seeds::program = quote_program.key())]
    pub founder_vault: UncheckedAccount<'info>,
    /// CHECK: Canonical SPL vault initialized by the exact quote program via CPI.
    #[account(mut, seeds = [b"staking-quote", quote_rewards.key().as_ref()], bump, seeds::program = quote_program.key())]
    pub staking_vault: UncheckedAccount<'info>,
    /// CHECK: Canonical SPL principal initialized by the exact quote program via CPI.
    #[account(mut, seeds = [b"principal", quote_rewards.key().as_ref()], bump, seeds::program = quote_program.key())]
    pub principal_vault: UncheckedAccount<'info>,
    pub quote_program: Program<'info, OmniQuoteRewards>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ForwardProtocolFees<'info> {
    #[account(mut, has_one = mint, has_one = quote_mint, has_one = quote_rewards,
        seeds = [b"launch", mint.key().as_ref()], bump = launch.bump,
        constraint = launch.account_version == 2 && launch.fee_routing_ready @ LaunchError::FeeRouting)]
    pub launch: Box<Account<'info, Launch>>,
    pub mint: Box<Account<'info, Mint>>,
    pub quote_mint: Box<Account<'info, Mint>>,
    #[account(mut, seeds = [b"fees", launch.key().as_ref()], bump,
        token::mint = quote_mint, token::authority = launch)]
    pub fees: Box<Account<'info, TokenAccount>>,
    #[account(seeds = [b"reserve", launch.treasury_owner.as_ref(), mint.key().as_ref()],
        bump = reserve.bump, seeds::program = omni_treasury_reserve::ID,
        constraint = reserve.namespace == launch.treasury_owner && reserve.mint == mint.key() @ LaunchError::FeeRouting)]
    pub reserve: Box<Account<'info, ReserveConfig>>,
    #[account(seeds = [b"reserve", launch.treasury_owner.as_ref(), quote_mint.key().as_ref()],
        bump = quote_reserve.bump, seeds::program = omni_treasury_reserve::ID,
        constraint = quote_reserve.namespace == launch.treasury_owner && quote_reserve.mint == quote_mint.key() @ LaunchError::FeeRouting)]
    pub quote_reserve: Box<Account<'info, ReserveConfig>>,
    #[account(mut, address = quote_reserve.vault,
        associated_token::mint = quote_mint, associated_token::authority = quote_reserve)]
    pub treasury_vault: Box<Account<'info, TokenAccount>>,
    #[account(mut, seeds = [b"quote-rewards", launch.key().as_ref()], bump,
        seeds::program = quote_program.key())]
    pub quote_rewards: Box<Account<'info, QuoteConfig>>,
    #[account(mut, seeds = [b"founder-quote", quote_rewards.key().as_ref()], bump,
        seeds::program = quote_program.key(), token::mint = quote_mint, token::authority = quote_rewards)]
    pub founder_vault: Box<Account<'info, TokenAccount>>,
    #[account(mut, seeds = [b"staking-quote", quote_rewards.key().as_ref()], bump,
        seeds::program = quote_program.key(), token::mint = quote_mint, token::authority = quote_rewards)]
    pub staking_vault: Box<Account<'info, TokenAccount>>,
    pub quote_program: Program<'info, OmniQuoteRewards>,
    pub token_program: Program<'info, Token>,
}
