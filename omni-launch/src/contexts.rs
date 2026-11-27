use crate::{errors::LaunchError, state::*};
use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub initializer: Signer<'info>,
    #[account(init, payer = initializer, mint::decimals = DECIMALS, mint::authority = launch)]
    pub mint: Box<Account<'info, Mint>>,
    #[account(constraint = quote_mint.decimals == DECIMALS @ LaunchError::Mint,
        constraint = quote_mint.key() != mint.key() @ LaunchError::Mint)]
    pub quote_mint: Box<Account<'info, Mint>>,
    #[account(init, payer = initializer, space = 8 + Launch::INIT_SPACE,
        seeds = [b"launch", mint.key().as_ref()], bump)]
    pub launch: Box<Account<'info, Launch>>,
    #[account(init, payer = initializer, seeds = [b"base", launch.key().as_ref()], bump,
        token::mint = mint, token::authority = launch)]
    pub base_vault: Box<Account<'info, TokenAccount>>,
    #[account(init, payer = initializer, seeds = [b"community", launch.key().as_ref()], bump,
        token::mint = mint, token::authority = launch)]
    pub community_vault: Box<Account<'info, TokenAccount>>,
    #[account(init, payer = initializer, seeds = [b"team", launch.key().as_ref()], bump,
        token::mint = mint, token::authority = launch)]
    pub team_vault: Box<Account<'info, TokenAccount>>,
    #[account(init, payer = initializer, seeds = [b"quote", launch.key().as_ref()], bump,
        token::mint = quote_mint, token::authority = launch)]
    pub quote_vault: Box<Account<'info, TokenAccount>>,
    #[account(init, payer = initializer, seeds = [b"fees", launch.key().as_ref()], bump,
        token::mint = quote_mint, token::authority = launch)]
    pub fee_vault: Box<Account<'info, TokenAccount>>,
    #[account(init, payer = initializer, seeds = [b"pool-base", launch.key().as_ref()], bump,
        token::mint = mint, token::authority = launch)]
    pub pool_base_vault: Box<Account<'info, TokenAccount>>,
    #[account(init, payer = initializer, seeds = [b"pool-quote", launch.key().as_ref()], bump,
        token::mint = quote_mint, token::authority = launch)]
    pub pool_quote_vault: Box<Account<'info, TokenAccount>>,
    /// CHECK: Canonical official-program PDA, created and decoded atomically before mint revocation.
    #[account(mut, seeds = [b"metadata", mpl_token_metadata::ID.as_ref(), mint.key().as_ref()],
        bump, seeds::program = mpl_token_metadata::ID)]
    pub metadata: UncheckedAccount<'info>,
    /// CHECK: Only the executable official Token Metadata program may create metadata.
    #[account(address = mpl_token_metadata::ID, executable)]
    pub metadata_program: UncheckedAccount<'info>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
    #[account(init, payer = initializer, space = 8 + crate::gpu_state::GpuReserve::INIT_SPACE,
        seeds = [b"gpu-reserve", launch.key().as_ref()], bump)]
    pub gpu_reserve: Box<Account<'info, crate::gpu_state::GpuReserve>>,
    #[account(init, payer = initializer, seeds = [b"gpu-vault", launch.key().as_ref()], bump,
        token::mint = mint, token::authority = gpu_reserve)]
    pub gpu_vault: Box<Account<'info, TokenAccount>>,
}

#[derive(Accounts)]
pub struct Swap<'info> {
    #[account(mut)]
    pub trader: Signer<'info>,
    #[account(mut, has_one = mint, has_one = quote_mint,
        seeds = [b"launch", mint.key().as_ref()], bump = launch.bump,
        constraint = launch.account_version == 2 && launch.fee_routing_ready @ LaunchError::FeeRouting)]
    pub launch: Box<Account<'info, Launch>>,
    #[account(address = launch.mint,
        constraint = mint.mint_authority.is_none() @ LaunchError::Mint,
        constraint = mint.freeze_authority.is_none() @ LaunchError::Mint)]
    pub mint: Box<Account<'info, Mint>>,
    #[account(address = launch.quote_mint)]
    pub quote_mint: Box<Account<'info, Mint>>,
    #[account(mut, seeds = [b"base", launch.key().as_ref()], bump,
        token::mint = mint, token::authority = launch)]
    pub base_vault: Box<Account<'info, TokenAccount>>,
    #[account(mut, seeds = [b"quote", launch.key().as_ref()], bump,
        token::mint = quote_mint, token::authority = launch)]
    pub quote_vault: Box<Account<'info, TokenAccount>>,
    #[account(mut, seeds = [b"fees", launch.key().as_ref()], bump,
        token::mint = quote_mint, token::authority = launch)]
    pub fee_vault: Box<Account<'info, TokenAccount>>,
    #[account(mut, token::mint = mint, token::authority = trader)]
    pub trader_base: Box<Account<'info, TokenAccount>>,
    #[account(mut, token::mint = quote_mint, token::authority = trader)]
    pub trader_quote: Box<Account<'info, TokenAccount>>,
    pub token_program: Program<'info, Token>,
    /// Funding-only guards: the launch's opening window and buy stop.
    #[account(mut, seeds = [b"guard", launch.key().as_ref()], bump = guard.bump,
        constraint = guard.launch == launch.key() @ LaunchError::Configuration)]
    pub guard: Box<Account<'info, crate::guard::LaunchGuard>>,
    /// This wallet's opening-window record, created on its first trade (the trader pays its rent).
    #[account(init_if_needed, payer = trader, space = 8 + crate::guard::WalletWindow::INIT_SPACE,
        seeds = [b"wallet", launch.key().as_ref(), trader.key().as_ref()], bump)]
    pub wallet_window: Box<Account<'info, crate::guard::WalletWindow>>,
    pub system_program: Program<'info, System>,
    /// CHECK: the instructions sysvar, address-checked; used to allow one buy per transaction.
    #[account(address = anchor_lang::solana_program::sysvar::instructions::ID)]
    pub instructions: UncheckedAccount<'info>,
}
