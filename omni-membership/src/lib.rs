use anchor_lang::prelude::*;
use anchor_spl::token::{self, CloseAccount, TransferChecked};
mod contexts;
mod state;
use contexts::*;
use state::*;

declare_id!("BLV78WhbjVicanVmNdhHuR5F17xFqJ8op3P5MfFQX4f1");

#[program]
pub mod omni_membership {
    use super::*;

    pub fn initialize(ctx: Context<Initialize>, amounts: [u64; 3], cooldown_seconds: u64) -> Result<()> {
        validate_terms(amounts, cooldown_seconds)?;
        let mint = &ctx.accounts.mint;
        require!(mint.decimals == 6 && mint.mint_authority.is_none() && mint.freeze_authority.is_none(), MembershipError::InvalidMint);
        ctx.accounts.config.set_inner(Config {
            admin: ctx.accounts.admin.key(), mint: mint.key(), amounts,
            cooldown_seconds, version: 1,
        });
        Ok(())
    }

    pub fn update_terms(ctx: Context<UpdateTerms>, amounts: [u64; 3], cooldown_seconds: u64) -> Result<()> {
        validate_terms(amounts, cooldown_seconds)?;
        let config = &mut ctx.accounts.config;
        config.version = config.version.checked_add(1).ok_or(MembershipError::ArithmeticOverflow)?;
        config.amounts = amounts;
        config.cooldown_seconds = cooldown_seconds;
        Ok(())
    }

    pub fn lock(ctx: Context<Lock>, tier: u8, expected_version: u64, expected_amount: u64, account_hash: [u8; 32]) -> Result<()> {
        let config = &ctx.accounts.config;
        let amount = *config.amounts.get(usize::from(tier)).ok_or(MembershipError::InvalidTerms)?;
        require!(expected_version == config.version && expected_amount == amount, MembershipError::StaleQuote);
        require!(account_hash != [0; 32], MembershipError::InvalidAccountHash);
        ctx.accounts.position.set_inner(Position {
            config: config.key(), owner: ctx.accounts.owner.key(), mint: config.mint,
            account_hash, tier, amount, config_version: config.version,
            cooldown_seconds: config.cooldown_seconds, unlock_requested_at: 0, withdraw_available_at: 0,
        });
        token::transfer_checked(CpiContext::new(ctx.accounts.token_program.to_account_info(), TransferChecked {
            from: ctx.accounts.source.to_account_info(), mint: ctx.accounts.mint.to_account_info(),
            to: ctx.accounts.vault.to_account_info(), authority: ctx.accounts.owner.to_account_info(),
        }), amount, ctx.accounts.mint.decimals)
    }

    pub fn request_unlock(ctx: Context<RequestUnlock>) -> Result<()> {
        let position = &mut ctx.accounts.position;
        // Retries preserve the first deadline; they cannot extend the user's cooldown.
        if position.unlock_requested_at != 0 { return Ok(()); }
        let now = Clock::get()?.unix_timestamp;
        require!(now > 0, MembershipError::InvalidTerms);
        let delay = i64::try_from(position.cooldown_seconds).map_err(|_| MembershipError::ArithmeticOverflow)?;
        position.withdraw_available_at = now.checked_add(delay).ok_or(MembershipError::ArithmeticOverflow)?;
        position.unlock_requested_at = now;
        Ok(())
    }

    pub fn withdraw(ctx: Context<Withdraw>) -> Result<()> {
        let position = &ctx.accounts.position;
        require!(position.unlock_requested_at > 0 && Clock::get()?.unix_timestamp >= position.withdraw_available_at, MembershipError::CooldownPending);
        let bump = [ctx.bumps.position];
        let seeds: &[&[u8]] = &[b"position", position.config.as_ref(), position.owner.as_ref(), &bump];
        let signer = &[seeds];
        token::transfer_checked(CpiContext::new_with_signer(ctx.accounts.token_program.to_account_info(), TransferChecked {
            from: ctx.accounts.vault.to_account_info(), mint: ctx.accounts.mint.to_account_info(),
            to: ctx.accounts.destination.to_account_info(), authority: position.to_account_info(),
        }, signer), ctx.accounts.vault.amount, ctx.accounts.mint.decimals)?;
        token::close_account(CpiContext::new_with_signer(ctx.accounts.token_program.to_account_info(), CloseAccount {
            account: ctx.accounts.vault.to_account_info(), destination: ctx.accounts.owner.to_account_info(),
            authority: position.to_account_info(),
        }, signer))
    }
}
