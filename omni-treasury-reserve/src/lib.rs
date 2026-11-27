use anchor_lang::prelude::*;
use anchor_spl::token::{self, TransferChecked};
pub mod config;
mod contexts;
mod errors;
mod events;
mod proposal;
use config::*;
use contexts::*;
use errors::*;
use events::*;
use proposal::*;

declare_id!("8mGvcwcSEbz1MvZBn41XbW75c3A45RJnGSATbVPtUK8d");

#[program]
pub mod omni_treasury_reserve {
    use super::*;

    /// Establish custody once; no instruction can update the approved signer policy.
    pub fn initialize(
        ctx: Context<Initialize>,
        signers: Vec<Pubkey>,
        threshold: u8,
        minimum_delay_seconds: u64,
        maximum_lifetime_seconds: u64,
    ) -> Result<()> {
        require!(
            ctx.accounts.mint.decimals == 6
                && ctx.accounts.mint.mint_authority.is_none()
                && ctx.accounts.mint.freeze_authority.is_none(),
            ReserveError::InvalidMint
        );
        ctx.accounts.reserve.set_inner(ReserveConfig::create(
            ctx.accounts.initializer.key(),
            ctx.accounts.mint.key(),
            ctx.accounts.vault.key(),
            &signers,
            threshold,
            minimum_delay_seconds,
            maximum_lifetime_seconds,
            ctx.bumps.reserve,
        )?);
        emit!(ReserveInitialized {
            reserve: ctx.accounts.reserve.key(),
            mint: ctx.accounts.mint.key(),
            vault: ctx.accounts.vault.key(),
            signers,
            threshold,
            minimum_delay_seconds,
            maximum_lifetime_seconds
        });
        Ok(())
    }

    /// Bind a new campaign to explicit immutable terms; proposing alone authorizes no transfer.
    pub fn propose(ctx: Context<Propose>, terms: CampaignTerms) -> Result<()> {
        let reserve_key = ctx.accounts.reserve.key();
        let proposal = CampaignProposal::create(
            &mut ctx.accounts.reserve,
            reserve_key,
            ctx.accounts.proposer.key(),
            ctx.accounts.recipient.key(),
            ctx.accounts.recipient_owner.key(),
            terms,
            Clock::get()?.unix_timestamp,
            ctx.bumps.proposal,
        )?;
        emit!(CampaignProposed {
            reserve: reserve_key,
            proposal: ctx.accounts.proposal.key(),
            campaign_id: proposal.campaign_id,
            terms_hash: proposal.terms_hash,
            nonce: proposal.nonce,
            amount: proposal.amount,
            recipient: proposal.recipient,
            recipient_owner: proposal.recipient_owner,
            not_before: proposal.not_before,
            expires_at: proposal.expires_at
        });
        ctx.accounts.proposal.set_inner(proposal);
        Ok(())
    }

    /// Each configured signer explicitly approves this exact proposal at most once.
    pub fn approve(ctx: Context<Approve>) -> Result<()> {
        let changed = ctx.accounts.proposal.approve(
            &mut ctx.accounts.reserve,
            ctx.accounts.approver.key(),
            ctx.accounts.vault.amount,
            Clock::get()?.unix_timestamp,
        )?;
        if changed {
            emit!(CampaignApproved {
                proposal: ctx.accounts.proposal.key(),
                approver: ctx.accounts.approver.key(),
                approvals: ctx.accounts.proposal.approvals,
                threshold_reached: ctx.accounts.proposal.status == CampaignStatus::Approved,
                reserved_total: ctx.accounts.reserve.reserved
            });
        }
        Ok(())
    }

    /// Anyone may execute an already approved, unexpired exact transfer; never mint new OMNI.
    pub fn execute(ctx: Context<Execute>) -> Result<()> {
        let remaining = ctx.accounts.proposal.execution_budget(
            &ctx.accounts.reserve,
            ctx.accounts.vault.amount,
            Clock::get()?.unix_timestamp,
        )?;
        let reserve = &ctx.accounts.reserve;
        let bump = [reserve.bump];
        let seeds: &[&[u8]] = &[
            b"reserve",
            reserve.namespace.as_ref(),
            reserve.mint.as_ref(),
            &bump,
        ];
        token::transfer_checked(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                TransferChecked {
                    from: ctx.accounts.vault.to_account_info(),
                    mint: ctx.accounts.mint.to_account_info(),
                    to: ctx.accounts.recipient.to_account_info(),
                    authority: reserve.to_account_info(),
                },
                &[seeds],
            ),
            ctx.accounts.proposal.amount,
            ctx.accounts.mint.decimals,
        )?;
        ctx.accounts.reserve.reserved = remaining;
        ctx.accounts.proposal.status = CampaignStatus::Executed;
        emit!(CampaignExecuted {
            proposal: ctx.accounts.proposal.key(),
            amount: ctx.accounts.proposal.amount,
            recipient: ctx.accounts.recipient.key(),
            remaining_reserved: remaining
        });
        Ok(())
    }

    /// Expired approvals release their reservation; completed transfers can never be replayed.
    pub fn expire(ctx: Context<Expire>) -> Result<()> {
        ctx.accounts
            .proposal
            .expire(&mut ctx.accounts.reserve, Clock::get()?.unix_timestamp)?;
        emit!(CampaignExpired {
            proposal: ctx.accounts.proposal.key(),
            remaining_reserved: ctx.accounts.reserve.reserved
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests;
