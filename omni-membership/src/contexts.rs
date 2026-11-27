use anchor_lang::prelude::*;
use anchor_spl::{associated_token::AssociatedToken, token::{Mint, Token, TokenAccount}};
use crate::state::*;

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,
    #[account(init, payer = admin, space = 8 + Config::INIT_SPACE,
        seeds = [b"config", admin.key().as_ref(), mint.key().as_ref()], bump)]
    pub config: Account<'info, Config>,
    pub mint: Account<'info, Mint>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct UpdateTerms<'info> {
    pub admin: Signer<'info>,
    #[account(mut, has_one = admin,
        seeds = [b"config", admin.key().as_ref(), config.mint.as_ref()], bump)]
    pub config: Account<'info, Config>,
}

#[derive(Accounts)]
pub struct Lock<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(has_one = mint,
        seeds = [b"config", config.admin.as_ref(), mint.key().as_ref()], bump)]
    pub config: Account<'info, Config>,
    pub mint: Account<'info, Mint>,
    #[account(init, payer = owner, space = 8 + Position::INIT_SPACE,
        seeds = [b"position", config.key().as_ref(), owner.key().as_ref()], bump)]
    pub position: Account<'info, Position>,
    // Anyone may pre-create this canonical ATA; validate it rather than blocking the owner's lock.
    #[account(init_if_needed, payer = owner, associated_token::mint = mint,
        associated_token::authority = position)]
    pub vault: Account<'info, TokenAccount>,
    #[account(mut, token::mint = mint, token::authority = owner)]
    pub source: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct RequestUnlock<'info> {
    pub owner: Signer<'info>,
    #[account(mut, has_one = owner,
        seeds = [b"position", position.config.as_ref(), owner.key().as_ref()], bump)]
    pub position: Account<'info, Position>,
}

// Withdrawal intentionally needs no config/admin/app service account.
#[derive(Accounts)]
pub struct Withdraw<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(mut, close = owner, has_one = owner, has_one = mint,
        seeds = [b"position", position.config.as_ref(), owner.key().as_ref()], bump)]
    pub position: Account<'info, Position>,
    pub mint: Account<'info, Mint>,
    #[account(mut, associated_token::mint = mint, associated_token::authority = position)]
    pub vault: Account<'info, TokenAccount>,
    #[account(mut, token::mint = mint, token::authority = owner)]
    pub destination: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
}
