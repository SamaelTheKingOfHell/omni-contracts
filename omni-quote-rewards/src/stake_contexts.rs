use crate::{errors::QuoteError,state::*};
use anchor_lang::prelude::*;
use anchor_spl::token::{Mint,Token,TokenAccount};

#[derive(Accounts)]
pub struct Stake<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(mut,seeds=[b"quote-rewards",config.launch.as_ref()],bump=config.bump)]
    pub config: Account<'info,QuoteConfig>,
    /// CHECK: Exact owner, PDA, v2 layout and synchronization are checked in the handler.
    #[account(address=config.launch,owner=config.source_program)]
    pub launch: UncheckedAccount<'info>,
    #[account(init_if_needed,payer=owner,space=8+StakePosition::INIT_SPACE,
        seeds=[b"position",config.key().as_ref(),owner.key().as_ref()],bump)]
    pub position: Account<'info,StakePosition>,
    #[account(address=config.mint)]
    pub mint: Account<'info,Mint>,
    #[account(mut,address=config.principal_vault,token::mint=mint,token::authority=config)]
    pub principal_vault: Account<'info,TokenAccount>,
    #[account(mut,associated_token::mint=mint,associated_token::authority=owner)]
    pub owner_tokens: Account<'info,TokenAccount>,
    pub token_program: Program<'info,Token>,
    pub system_program: Program<'info,System>,
}

#[derive(Accounts)]
pub struct Withdraw<'info> {
    pub owner: Signer<'info>,
    #[account(mut,seeds=[b"quote-rewards",config.launch.as_ref()],bump=config.bump)]
    pub config: Account<'info,QuoteConfig>,
    /// CHECK: Actual source and forward checkpoint are required before changing weight.
    #[account(address=config.launch,owner=config.source_program)]
    pub launch: UncheckedAccount<'info>,
    #[account(mut,has_one=config,has_one=owner,
        seeds=[b"position",config.key().as_ref(),owner.key().as_ref()],bump=position.bump)]
    pub position: Account<'info,StakePosition>,
    #[account(address=config.mint)]
    pub mint: Account<'info,Mint>,
    #[account(mut,address=config.principal_vault,token::mint=mint,token::authority=config)]
    pub principal_vault: Account<'info,TokenAccount>,
    #[account(mut,associated_token::mint=mint,associated_token::authority=owner)]
    pub owner_tokens: Account<'info,TokenAccount>,
    pub token_program: Program<'info,Token>,
}

#[derive(Accounts)]
pub struct ClaimStaking<'info> {
    pub owner: Signer<'info>,
    #[account(mut,seeds=[b"quote-rewards",config.launch.as_ref()],bump=config.bump)]
    pub config: Account<'info,QuoteConfig>,
    #[account(mut,has_one=config,has_one=owner,
        seeds=[b"position",config.key().as_ref(),owner.key().as_ref()],bump=position.bump)]
    pub position: Account<'info,StakePosition>,
    #[account(address=config.quote_mint)]
    pub quote_mint: Account<'info,Mint>,
    #[account(mut,address=config.staking_vault,token::mint=quote_mint,token::authority=config)]
    pub staking_vault: Account<'info,TokenAccount>,
    #[account(mut,associated_token::mint=quote_mint,associated_token::authority=owner,
        constraint=owner_quote.key()!=staking_vault.key() @ QuoteError::InvalidConfiguration)]
    pub owner_quote: Account<'info,TokenAccount>,
    pub token_program: Program<'info,Token>,
}
