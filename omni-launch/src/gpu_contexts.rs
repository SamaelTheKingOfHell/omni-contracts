use crate::{
    errors::LaunchError,
    gpu_state::*,
    state::{Launch, GRADUATED},
};
use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};
use omni_treasury_reserve::config::ReserveConfig;

#[derive(Accounts)]
#[instruction(terms: GpuActivationTerms)]
pub struct ProposeGpuActivation<'info> {
    #[account(mut)]
    pub governor: Signer<'info>,
    #[account(seeds = [b"launch", launch.mint.as_ref()], bump = launch.bump,
        constraint = launch.account_version == 2 && launch.phase == GRADUATED @ LaunchError::Phase)]
    pub launch: Box<Account<'info, Launch>>,
    #[account(mut, has_one = launch, has_one = governance_reserve,
        seeds = [b"gpu-reserve", launch.key().as_ref()], bump = gpu_reserve.bump,
        constraint = gpu_reserve.mint == launch.mint @ LaunchError::Mint)]
    pub gpu_reserve: Box<Account<'info, GpuReserve>>,
    #[account(seeds = [b"reserve", launch.treasury_owner.as_ref(), launch.mint.as_ref()],
        bump = governance_reserve.bump, seeds::program = omni_treasury_reserve::ID,
        constraint = governance_reserve.namespace == launch.treasury_owner @ LaunchError::Recipient,
        constraint = governance_reserve.mint == launch.mint @ LaunchError::Mint)]
    pub governance_reserve: Box<Account<'info, ReserveConfig>>,
    #[account(init, payer = governor, space = 8 + GpuActivation::INIT_SPACE,
        seeds = [b"gpu-activation", gpu_reserve.key().as_ref(), &terms.nonce.to_le_bytes()], bump)]
    pub activation: Box<Account<'info, GpuActivation>>,
    /// CHECK: Exact executable, immutable Loader-v3 identity and code bytes are checked in the handler.
    #[account(address = terms.target_program, executable)]
    pub target_program: UncheckedAccount<'info>,
    /// CHECK: Canonical Loader-v3 ProgramData linkage, authority and payload are checked in the handler.
    #[account(address = terms.program_data)]
    pub program_data: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ApproveGpuActivation<'info> {
    pub governor: Signer<'info>,
    #[account(seeds = [b"launch", launch.mint.as_ref()], bump = launch.bump,
        constraint = launch.account_version == 2 && launch.phase == GRADUATED @ LaunchError::Phase)]
    pub launch: Box<Account<'info, Launch>>,
    #[account(has_one = launch, has_one = governance_reserve,
        seeds = [b"gpu-reserve", launch.key().as_ref()], bump = gpu_reserve.bump,
        constraint = gpu_reserve.mint == launch.mint @ LaunchError::Mint)]
    pub gpu_reserve: Box<Account<'info, GpuReserve>>,
    #[account(seeds = [b"reserve", launch.treasury_owner.as_ref(), launch.mint.as_ref()],
        bump = governance_reserve.bump, seeds::program = omni_treasury_reserve::ID,
        constraint = governance_reserve.namespace == launch.treasury_owner @ LaunchError::Recipient,
        constraint = governance_reserve.mint == launch.mint @ LaunchError::Mint)]
    pub governance_reserve: Box<Account<'info, ReserveConfig>>,
    #[account(mut, constraint = activation.reserve == gpu_reserve.key() @ LaunchError::GpuCustody,
        seeds = [b"gpu-activation", gpu_reserve.key().as_ref(), &activation.terms.nonce.to_le_bytes()], bump = activation.bump)]
    pub activation: Box<Account<'info, GpuActivation>>,
}

#[derive(Accounts)]
pub struct ExecuteGpuActivation<'info> {
    #[account(has_one = mint, seeds = [b"launch", mint.key().as_ref()], bump = launch.bump,
        constraint = launch.account_version == 2 && launch.phase == GRADUATED @ LaunchError::Phase)]
    pub launch: Box<Account<'info, Launch>>,
    #[account(constraint = mint.mint_authority.is_none() && mint.freeze_authority.is_none() @ LaunchError::Mint)]
    pub mint: Box<Account<'info, Mint>>,
    #[account(mut, has_one = launch, has_one = mint, has_one = governance_reserve,
        seeds = [b"gpu-reserve", launch.key().as_ref()], bump = gpu_reserve.bump)]
    pub gpu_reserve: Box<Account<'info, GpuReserve>>,
    #[account(seeds = [b"reserve", launch.treasury_owner.as_ref(), mint.key().as_ref()],
        bump = governance_reserve.bump, seeds::program = omni_treasury_reserve::ID,
        constraint = governance_reserve.namespace == launch.treasury_owner @ LaunchError::Recipient,
        constraint = governance_reserve.mint == mint.key() @ LaunchError::Mint)]
    pub governance_reserve: Box<Account<'info, ReserveConfig>>,
    #[account(mut, constraint = activation.reserve == gpu_reserve.key() @ LaunchError::GpuCustody,
        seeds = [b"gpu-activation", gpu_reserve.key().as_ref(), &activation.terms.nonce.to_le_bytes()], bump = activation.bump)]
    pub activation: Box<Account<'info, GpuActivation>>,
    #[account(mut, seeds = [b"gpu-vault", launch.key().as_ref()], bump,
        token::mint = mint, token::authority = gpu_reserve,
        constraint = gpu_vault.delegate.is_none() && gpu_vault.close_authority.is_none() && !gpu_vault.is_frozen() @ LaunchError::GpuCustody)]
    pub gpu_vault: Box<Account<'info, TokenAccount>>,
    /// CHECK: Rechecked against the approved immutable Loader-v3 program and its exact code hash.
    #[account(address = activation.terms.target_program, executable)]
    pub target_program: UncheckedAccount<'info>,
    /// CHECK: Rechecked canonical ProgramData linkage, immutable authority and exact approved payload.
    #[account(address = activation.terms.program_data)]
    pub program_data: UncheckedAccount<'info>,
    /// CHECK: Only the fixed settlement PDA under the exact approved target program is accepted.
    #[account(address = crate::gpu_target::settlement_addresses(&activation.terms.target_program, &launch.key(), &mint.key()).0)]
    pub settlement_authority: UncheckedAccount<'info>,
    #[account(mut, token::mint = mint, token::authority = settlement_authority,
        address = crate::gpu_target::settlement_addresses(&activation.terms.target_program, &launch.key(), &mint.key()).1,
        constraint = destination.delegate.is_none() && destination.close_authority.is_none() && !destination.is_frozen() @ LaunchError::GpuCustody)]
    pub destination: Box<Account<'info, TokenAccount>>,
    pub token_program: Program<'info, Token>,
}
