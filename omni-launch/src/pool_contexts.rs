use crate::{errors::LaunchError, state::*};
use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};

#[derive(Accounts)]
pub struct Graduate<'info> {
    #[account(mut, has_one = mint, has_one = quote_mint,
        seeds = [b"launch", mint.key().as_ref()], bump = launch.bump,
        constraint = launch.account_version == 2 && launch.fee_routing_ready @ LaunchError::FeeRouting)]
    pub launch: Box<Account<'info, Launch>>,
    // Version 2: writable so graduation can burn the base-vault surplus.
    #[account(mut, address = launch.mint, constraint = mint.mint_authority.is_none() @ LaunchError::Mint,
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
    #[account(seeds = [b"community", launch.key().as_ref()], bump,
        token::mint = mint, token::authority = launch)]
    pub community_vault: Box<Account<'info, TokenAccount>>,
    #[account(seeds = [b"team", launch.key().as_ref()], bump,
        token::mint = mint, token::authority = launch)]
    pub team_vault: Box<Account<'info, TokenAccount>>,
    #[account(mut, seeds = [b"pool-base", launch.key().as_ref()], bump,
        token::mint = mint, token::authority = launch)]
    pub pool_base_vault: Box<Account<'info, TokenAccount>>,
    #[account(mut, seeds = [b"pool-quote", launch.key().as_ref()], bump,
        token::mint = quote_mint, token::authority = launch)]
    pub pool_quote_vault: Box<Account<'info, TokenAccount>>,
    pub token_program: Program<'info, Token>,
    #[account(has_one = launch, has_one = mint,
        seeds = [b"gpu-reserve", launch.key().as_ref()], bump = gpu_reserve.bump)]
    pub gpu_reserve: Box<Account<'info, crate::gpu_state::GpuReserve>>,
    #[account(seeds = [b"gpu-vault", launch.key().as_ref()], bump,
        token::mint = mint, token::authority = gpu_reserve,
        constraint = gpu_vault.delegate.is_none() && gpu_vault.close_authority.is_none() && !gpu_vault.is_frozen() @ LaunchError::GpuCustody)]
    pub gpu_vault: Box<Account<'info, TokenAccount>>,
    /// Version 2: community awards may be paid before graduation, so solvency counts what was paid.
    #[account(has_one = launch, seeds = [b"community-policy", launch.key().as_ref()], bump = community_config.bump)]
    pub community_config: Box<Account<'info, crate::community_state::CommunityConfig>>,
}

#[derive(Accounts)]
pub struct PoolSwap<'info> {
    pub trader: Signer<'info>,
    #[account(mut, has_one = mint, has_one = quote_mint,
        seeds = [b"launch", mint.key().as_ref()], bump = launch.bump,
        constraint = launch.account_version == 2 && launch.fee_routing_ready @ LaunchError::FeeRouting)]
    pub launch: Box<Account<'info, Launch>>,
    #[account(address = launch.mint, constraint = mint.mint_authority.is_none() @ LaunchError::Mint,
        constraint = mint.freeze_authority.is_none() @ LaunchError::Mint)]
    pub mint: Box<Account<'info, Mint>>,
    #[account(address = launch.quote_mint)]
    pub quote_mint: Box<Account<'info, Mint>>,
    #[account(mut, seeds = [b"pool-base", launch.key().as_ref()], bump,
        token::mint = mint, token::authority = launch)]
    pub base_vault: Box<Account<'info, TokenAccount>>,
    #[account(mut, seeds = [b"pool-quote", launch.key().as_ref()], bump,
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
    /// Funding-only guards: the emergency buy stop.
    #[account(seeds = [b"guard", launch.key().as_ref()], bump = guard.bump,
        constraint = guard.launch == launch.key() @ LaunchError::Configuration)]
    pub guard: Box<Account<'info, crate::guard::LaunchGuard>>,
    /// CHECK: the instructions sysvar, address-checked; used to allow one buy per transaction.
    #[account(address = anchor_lang::solana_program::sysvar::instructions::ID)]
    pub instructions: UncheckedAccount<'info>,
}

#[derive(Accounts)]
pub struct CompoundLp<'info> {
    pub donor: Signer<'info>,
    #[account(mut, has_one = mint, has_one = quote_mint, seeds = [b"launch", launch.mint.as_ref()], bump = launch.bump,
        constraint = launch.account_version == 2 && launch.fee_routing_ready @ LaunchError::FeeRouting)]
    pub launch: Box<Account<'info, Launch>>,
    pub mint: Box<Account<'info, Mint>>,
    pub quote_mint: Box<Account<'info, Mint>>,
    #[account(mut, seeds = [b"fees", launch.key().as_ref()], bump,
        token::mint = quote_mint, token::authority = launch)]
    pub fee_vault: Box<Account<'info, TokenAccount>>,
    #[account(mut, seeds = [b"pool-base", launch.key().as_ref()], bump,
        token::mint = mint, token::authority = launch)]
    pub pool_base_vault: Box<Account<'info, TokenAccount>>,
    #[account(mut, seeds = [b"pool-quote", launch.key().as_ref()], bump,
        token::mint = quote_mint, token::authority = launch)]
    pub pool_quote_vault: Box<Account<'info, TokenAccount>>,
    #[account(mut, token::mint = mint, token::authority = donor)]
    pub donor_base: Box<Account<'info, TokenAccount>>,
    pub token_program: Program<'info, Token>,
}
