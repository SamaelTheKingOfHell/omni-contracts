use crate::{
    config::ReserveConfig,
    errors::ReserveError,
    proposal::{CampaignProposal, CampaignTerms},
};
use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token::{Mint, Token, TokenAccount},
};

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub initializer: Signer<'info>,
    pub mint: Account<'info, Mint>,
    #[account(init, payer = initializer, space = 8 + ReserveConfig::INIT_SPACE,
        seeds = [b"reserve", initializer.key().as_ref(), mint.key().as_ref()], bump)]
    pub reserve: Account<'info, ReserveConfig>,
    #[account(init_if_needed, payer = initializer, associated_token::mint = mint, associated_token::authority = reserve)]
    pub vault: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(terms: CampaignTerms)]
pub struct Propose<'info> {
    #[account(mut)]
    pub proposer: Signer<'info>,
    #[account(mut, seeds = [b"reserve", reserve.namespace.as_ref(), reserve.mint.as_ref()], bump = reserve.bump)]
    pub reserve: Account<'info, ReserveConfig>,
    #[account(address = reserve.mint)]
    pub mint: Account<'info, Mint>,
    /// CHECK: Exact recipient owner is bound into the proposal and checked against the token account.
    pub recipient_owner: UncheckedAccount<'info>,
    #[account(token::mint = mint, token::authority = recipient_owner)]
    pub recipient: Account<'info, TokenAccount>,
    #[account(init, payer = proposer, space = 8 + CampaignProposal::INIT_SPACE,
        seeds = [b"campaign", reserve.key().as_ref(), &terms.nonce.to_le_bytes()], bump)]
    pub proposal: Account<'info, CampaignProposal>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct Approve<'info> {
    pub approver: Signer<'info>,
    #[account(mut, seeds = [b"reserve", reserve.namespace.as_ref(), reserve.mint.as_ref()], bump = reserve.bump)]
    pub reserve: Account<'info, ReserveConfig>,
    #[account(mut, has_one = reserve, has_one = mint,
        seeds = [b"campaign", reserve.key().as_ref(), &proposal.nonce.to_le_bytes()], bump = proposal.bump)]
    pub proposal: Account<'info, CampaignProposal>,
    #[account(address = reserve.mint)]
    pub mint: Account<'info, Mint>,
    #[account(address = reserve.vault, associated_token::mint = mint, associated_token::authority = reserve,
        constraint = vault.mint == mint.key() @ ReserveError::InvalidMint,
        constraint = vault.owner == reserve.key() @ ReserveError::Unauthorized)]
    pub vault: Account<'info, TokenAccount>,
}

#[derive(Accounts)]
pub struct Execute<'info> {
    #[account(mut, seeds = [b"reserve", reserve.namespace.as_ref(), reserve.mint.as_ref()], bump = reserve.bump)]
    pub reserve: Account<'info, ReserveConfig>,
    #[account(mut, has_one = reserve, has_one = mint,
        seeds = [b"campaign", reserve.key().as_ref(), &proposal.nonce.to_le_bytes()], bump = proposal.bump)]
    pub proposal: Account<'info, CampaignProposal>,
    #[account(address = reserve.mint)]
    pub mint: Account<'info, Mint>,
    #[account(mut, address = reserve.vault, associated_token::mint = mint, associated_token::authority = reserve,
        constraint = vault.mint == mint.key() @ ReserveError::InvalidMint,
        constraint = vault.owner == reserve.key() @ ReserveError::Unauthorized)]
    pub vault: Account<'info, TokenAccount>,
    /// CHECK: Exact preapproved owner; arbitrary owners or token accounts cannot be substituted.
    #[account(address = proposal.recipient_owner)]
    pub recipient_owner: UncheckedAccount<'info>,
    #[account(mut, address = proposal.recipient, token::mint = mint, token::authority = recipient_owner)]
    pub recipient: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct Expire<'info> {
    #[account(mut, seeds = [b"reserve", reserve.namespace.as_ref(), reserve.mint.as_ref()], bump = reserve.bump)]
    pub reserve: Account<'info, ReserveConfig>,
    #[account(mut, has_one = reserve,
        seeds = [b"campaign", reserve.key().as_ref(), &proposal.nonce.to_le_bytes()], bump = proposal.bump)]
    pub proposal: Account<'info, CampaignProposal>,
}
