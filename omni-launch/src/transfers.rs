use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token, TokenAccount, TransferChecked};

/// User-owned transfers require the actual trader signature and a canonical token program.
pub fn from_trader<'info>(
    program: &Program<'info, Token>,
    from: &Account<'info, TokenAccount>,
    to: &Account<'info, TokenAccount>,
    mint: &Account<'info, Mint>,
    trader: &Signer<'info>,
    amount: u64,
) -> Result<()> {
    token::transfer_checked(
        CpiContext::new(
            program.to_account_info(),
            TransferChecked {
                from: from.to_account_info(),
                mint: mint.to_account_info(),
                to: to.to_account_info(),
                authority: trader.to_account_info(),
            },
        ),
        amount,
        mint.decimals,
    )
}

/// Only this program's exact launch PDA can move tokens from a launch trading vault.
/// Burn OMNI from the GPU vault, signed by the GPU reserve PDA (version 3: the unearned share at a forced graduation).
pub fn burn_from_gpu_reserve<'info>(
    program: &Program<'info, Token>,
    from: &Account<'info, TokenAccount>,
    mint: &Account<'info, Mint>,
    authority: AccountInfo<'info>,
    launch: Pubkey,
    bump: u8,
    amount: u64,
) -> Result<()> {
    let bump_bytes = [bump];
    let seeds: &[&[u8]] = &[b"gpu-reserve", launch.as_ref(), &bump_bytes];
    token::burn(
        CpiContext::new_with_signer(
            program.to_account_info(),
            token::Burn { from: from.to_account_info(), mint: mint.to_account_info(), authority },
            &[seeds],
        ),
        amount,
    )
}

/// Burn OMNI held by a launch vault, signed by the launch PDA (version 2: graduation surplus).
pub fn burn_from_launch<'info>(
    program: &Program<'info, Token>,
    from: &Account<'info, TokenAccount>,
    mint: &Account<'info, Mint>,
    authority: AccountInfo<'info>,
    launch_mint: Pubkey,
    bump: u8,
    amount: u64,
) -> Result<()> {
    let bump_bytes = [bump];
    let seeds: &[&[u8]] = &[b"launch", launch_mint.as_ref(), &bump_bytes];
    token::burn(
        CpiContext::new_with_signer(
            program.to_account_info(),
            token::Burn { from: from.to_account_info(), mint: mint.to_account_info(), authority },
            &[seeds],
        ),
        amount,
    )
}

pub fn from_launch<'info>(
    program: &Program<'info, Token>,
    from: &Account<'info, TokenAccount>,
    to: &Account<'info, TokenAccount>,
    mint: &Account<'info, Mint>,
    authority: AccountInfo<'info>,
    launch_mint: Pubkey,
    bump: u8,
    amount: u64,
) -> Result<()> {
    let bump_bytes = [bump];
    let seeds: &[&[u8]] = &[b"launch", launch_mint.as_ref(), &bump_bytes];
    token::transfer_checked(
        CpiContext::new_with_signer(
            program.to_account_info(),
            TransferChecked {
                from: from.to_account_info(),
                mint: mint.to_account_info(),
                to: to.to_account_info(),
                authority,
            },
            &[seeds],
        ),
        amount,
        mint.decimals,
    )
}
