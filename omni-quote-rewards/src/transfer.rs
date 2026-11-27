use crate::state::QuoteConfig;
use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token, TokenAccount, TransferChecked};

/// Transfers only through the immutable config PDA; callers supply already-constrained exact vaults.
pub fn from_config<'info>(config:&Account<'info,QuoteConfig>,vault:&Account<'info,TokenAccount>,
    mint:&Account<'info,Mint>,destination:&Account<'info,TokenAccount>,
    token_program:&Program<'info,Token>,amount:u64) -> Result<()> {
    let bump=[config.bump];
    let seeds:&[&[u8]]=&[b"quote-rewards",config.launch.as_ref(),&bump];
    token::transfer_checked(CpiContext::new_with_signer(token_program.to_account_info(),
        TransferChecked { from:vault.to_account_info(), mint:mint.to_account_info(),
            to:destination.to_account_info(),authority:config.to_account_info() },&[seeds]),
        amount,mint.decimals)
}
