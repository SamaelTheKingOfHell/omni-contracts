use crate::{errors::QuoteError, state::*};
use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};
use omni_treasury_reserve::config::ReserveConfig;

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    /// The actual source Launch PDA signs only through its own program's CPI.
    pub launch: Signer<'info>,
    pub mint: Account<'info, Mint>,
    pub quote_mint: Account<'info, Mint>,
    pub governance: Account<'info, ReserveConfig>,
    #[account(init,payer=payer,space=8+QuoteConfig::INIT_SPACE,
        seeds=[b"quote-rewards",launch.key().as_ref()],bump)]
    pub config: Account<'info, QuoteConfig>,
    #[account(init,payer=payer,seeds=[b"founder-quote",config.key().as_ref()],bump,
        token::mint=quote_mint,token::authority=config)]
    pub founder_vault: Account<'info, TokenAccount>,
    #[account(init,payer=payer,seeds=[b"staking-quote",config.key().as_ref()],bump,
        token::mint=quote_mint,token::authority=config)]
    pub staking_vault: Account<'info, TokenAccount>,
    #[account(init,payer=payer,seeds=[b"principal",config.key().as_ref()],bump,
        token::mint=mint,token::authority=config)]
    pub principal_vault: Account<'info, TokenAccount>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct RecordDeposit<'info> {
    #[account(address=config.launch,owner=config.source_program)]
    pub launch: Signer<'info>,
    #[account(mut,seeds=[b"quote-rewards",config.launch.as_ref()],bump=config.bump)]
    pub config: Account<'info, QuoteConfig>,
    #[account(address=config.founder_vault,token::mint=config.quote_mint,token::authority=config)]
    pub founder_vault: Account<'info, TokenAccount>,
    #[account(address=config.staking_vault,token::mint=config.quote_mint,token::authority=config)]
    pub staking_vault: Account<'info, TokenAccount>,
}

/// Revalidates the original immutable reserve PDA rather than accepting an arbitrary typed account.
pub fn validate_governance(reserve: &Account<ReserveConfig>, namespace: Pubkey, mint: Pubkey) -> Result<()> {
    require!(reserve.namespace == namespace && reserve.mint == mint, QuoteError::InvalidConfiguration);
    let expected = Pubkey::find_program_address(&[b"reserve",namespace.as_ref(),mint.as_ref()],
        &omni_treasury_reserve::ID).0;
    require_keys_eq!(reserve.key(), expected, QuoteError::InvalidConfiguration);
    require!((2..=8).contains(&reserve.signer_count) && reserve.threshold >= 2
        && reserve.threshold <= reserve.signer_count && reserve.minimum_delay_seconds > 0
        && reserve.maximum_lifetime_seconds > reserve.minimum_delay_seconds,
        QuoteError::InvalidConfiguration);
    Ok(())
}
