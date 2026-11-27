use crate::{errors::GpuError, state::*};
use anchor_lang::prelude::*;
use anchor_spl::{associated_token::get_associated_token_address, token::{Mint, Token, TokenAccount}};
use omni_launch::state::Launch;
use omni_treasury_reserve::config::ReserveConfig;

/// Permissionless and parameter-free: every identity is derived from the launch (design review finding 2).
#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(has_one = mint, seeds = [b"launch", mint.key().as_ref()], bump = launch.bump, seeds::program = omni_launch::ID)]
    pub launch: Box<Account<'info, Launch>>,
    pub mint: Box<Account<'info, Mint>>,
    #[account(seeds = [b"reserve", launch.treasury_owner.as_ref(), mint.key().as_ref()], bump = governance.bump,
        seeds::program = omni_treasury_reserve::ID,
        constraint = governance.namespace == launch.treasury_owner && governance.mint == mint.key() @ GpuError::Identity,
        constraint = governance.threshold >= 2 @ GpuError::Identity)]
    pub governance: Box<Account<'info, ReserveConfig>>,
    /// CHECK: the settlement authority PDA the launch's GPU activation pays to; it signs only claims.
    #[account(seeds = [b"omni-gpu-settlement", launch.key().as_ref()], bump)]
    pub authority: UncheckedAccount<'info>,
    /// CHECK: must be the authority's associated token account for the mint (it may not exist yet).
    #[account(address = get_associated_token_address(&authority.key(), &mint.key()) @ GpuError::Identity)]
    pub vault: UncheckedAccount<'info>,
    #[account(init, payer = payer, space = 8 + GpuConfig::INIT_SPACE, seeds = [b"omni-gpu-config", launch.key().as_ref()], bump)]
    pub config: Box<Account<'info, GpuConfig>>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(nonce: u64)]
pub struct ProposeRate<'info> {
    #[account(mut)]
    pub governor: Signer<'info>,
    #[account(mut, has_one = governance)]
    pub config: Box<Account<'info, GpuConfig>>,
    pub governance: Box<Account<'info, ReserveConfig>>,
    #[account(init, payer = governor, space = 8 + RateProposal::INIT_SPACE,
        seeds = [b"omni-gpu-rate", config.key().as_ref(), &nonce.to_le_bytes()], bump)]
    pub proposal: Box<Account<'info, RateProposal>>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ApproveRate<'info> {
    pub governor: Signer<'info>,
    #[account(mut, has_one = governance)]
    pub config: Box<Account<'info, GpuConfig>>,
    pub governance: Box<Account<'info, ReserveConfig>>,
    #[account(mut, has_one = config, seeds = [b"omni-gpu-rate", config.key().as_ref(), &proposal.nonce.to_le_bytes()], bump = proposal.bump)]
    pub proposal: Box<Account<'info, RateProposal>>,
}

#[derive(Accounts)]
pub struct ActivateRate<'info> {
    #[account(mut, has_one = governance)]
    pub config: Box<Account<'info, GpuConfig>>,
    pub governance: Box<Account<'info, ReserveConfig>>,
    #[account(mut, has_one = config, seeds = [b"omni-gpu-rate", config.key().as_ref(), &proposal.nonce.to_le_bytes()], bump = proposal.bump)]
    pub proposal: Box<Account<'info, RateProposal>>,
}

#[derive(Accounts)]
#[instruction(terms: BatchTerms)]
pub struct ProposeBatch<'info> {
    #[account(mut)]
    pub governor: Signer<'info>,
    #[account(mut, has_one = governance)]
    pub config: Box<Account<'info, GpuConfig>>,
    pub governance: Box<Account<'info, ReserveConfig>>,
    #[account(init, payer = governor, space = 8 + Batch::INIT_SPACE,
        seeds = [b"omni-gpu-batch", config.key().as_ref(), &terms.nonce.to_le_bytes()], bump)]
    pub batch: Box<Account<'info, Batch>>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ApproveBatch<'info> {
    pub governor: Signer<'info>,
    #[account(has_one = governance)]
    pub config: Box<Account<'info, GpuConfig>>,
    pub governance: Box<Account<'info, ReserveConfig>>,
    #[account(mut, has_one = config, seeds = [b"omni-gpu-batch", config.key().as_ref(), &batch.terms.nonce.to_le_bytes()], bump = batch.bump)]
    pub batch: Box<Account<'info, Batch>>,
}

#[derive(Accounts)]
pub struct ActivateBatch<'info> {
    #[account(mut, has_one = governance, has_one = vault)]
    pub config: Box<Account<'info, GpuConfig>>,
    pub governance: Box<Account<'info, ReserveConfig>>,
    #[account(mut, has_one = config, seeds = [b"omni-gpu-batch", config.key().as_ref(), &batch.terms.nonce.to_le_bytes()], bump = batch.bump)]
    pub batch: Box<Account<'info, Batch>>,
    pub vault: Box<Account<'info, TokenAccount>>,
}

#[derive(Accounts)]
#[instruction(index: u32)]
pub struct Claim<'info> {
    /// The leaf's owner signs and pays its receipt's rent; the OMNI goes only to its own token account.
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(mut, has_one = vault, has_one = mint)]
    pub config: Box<Account<'info, GpuConfig>>,
    #[account(mut, has_one = config, seeds = [b"omni-gpu-batch", config.key().as_ref(), &batch.terms.nonce.to_le_bytes()], bump = batch.bump)]
    pub batch: Box<Account<'info, Batch>>,
    #[account(init, payer = owner, space = 8 + Receipt::INIT_SPACE,
        seeds = [b"omni-gpu-receipt", batch.key().as_ref(), &index.to_le_bytes()], bump)]
    pub receipt: Box<Account<'info, Receipt>>,
    /// CHECK: the settlement authority PDA, verified by seeds; signs the transfer out of the vault.
    #[account(seeds = [b"omni-gpu-settlement", config.launch.as_ref()], bump = config.authority_bump)]
    pub authority: UncheckedAccount<'info>,
    #[account(mut)]
    pub vault: Box<Account<'info, TokenAccount>>,
    #[account(mut, constraint = recipient.owner == owner.key() && recipient.mint == mint.key() @ GpuError::Identity)]
    pub recipient: Box<Account<'info, TokenAccount>>,
    pub mint: Box<Account<'info, Mint>>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct CloseBatch<'info> {
    #[account(mut)]
    pub config: Box<Account<'info, GpuConfig>>,
    #[account(mut, has_one = config, seeds = [b"omni-gpu-batch", config.key().as_ref(), &batch.terms.nonce.to_le_bytes()], bump = batch.bump)]
    pub batch: Box<Account<'info, Batch>>,
}
