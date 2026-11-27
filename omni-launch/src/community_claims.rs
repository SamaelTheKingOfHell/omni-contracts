use crate::{
    community_contexts::ClaimCommunity,
    community_proof::{self, ClaimArgs},
    community_state::CommunityReceipt,
    errors::LaunchError,
    state::{CURVE_ACTIVE, GRADUATED},
    transfers,
};
use anchor_lang::prelude::*;

/// Settlement and permanent replay receipt creation are atomic with the actual SPL transfer.
pub fn claim(ctx: Context<ClaimCommunity>, args: ClaimArgs) -> Result<()> {
    // Version 3: community and GPU tokens move only through these governed methods, and only after graduation.
    require!(crate::guard::payouts_open(ctx.accounts.launch.phase), crate::errors::LaunchError::FundingOnly);
    // Version 2: awards may be claimed during the curve (quest OMNI joins the funding round) and after
    // graduation, never while the sold-out curve awaits graduation.
    require!(ctx.accounts.launch.phase == CURVE_ACTIVE || ctx.accounts.launch.phase == GRADUATED, LaunchError::Phase);
    require!(
        ctx.accounts.distribution.activated,
        LaunchError::CommunityWindow
    );
    let launch = &ctx.accounts.launch;
    let owner = ctx.accounts.owner.key();
    community_proof::verify(
        &crate::ID,
        &launch.key(),
        &ctx.accounts.distribution.terms,
        &owner,
        &args,
    )?;
    require!(
        ctx.accounts.community_vault.amount >= ctx.accounts.config.liability()?,
        LaunchError::Insolvent
    );
    let category = ctx.accounts.distribution.terms.category;
    ctx.accounts.distribution.record_payment(args.amount)?;
    ctx.accounts.config.record_payment(category, args.amount)?;
    transfers::from_launch(
        &ctx.accounts.token_program,
        &ctx.accounts.community_vault,
        &ctx.accounts.recipient,
        &ctx.accounts.mint,
        launch.to_account_info(),
        launch.mint,
        launch.bump,
        args.amount,
    )?;
    ctx.accounts.community_vault.reload()?;
    require!(
        ctx.accounts.community_vault.amount >= ctx.accounts.config.liability()?,
        LaunchError::Insolvent
    );
    let slot = Clock::get()?.slot;
    ctx.accounts.receipt.set_inner(CommunityReceipt {
        config: ctx.accounts.config.key(),
        distribution: ctx.accounts.distribution.key(),
        owner,
        receipt_id: args.receipt_id,
        amount: args.amount,
        points: args.points,
        claimed_slot: slot,
        bump: ctx.bumps.receipt,
    });
    emit!(CommunityClaimed {
        config: ctx.accounts.config.key(),
        distribution: ctx.accounts.distribution.key(),
        owner,
        receipt_id: args.receipt_id,
        category,
        amount: args.amount,
        points: args.points,
        claimed_slot: slot,
    });
    Ok(())
}

#[event]
pub struct CommunityClaimed {
    pub config: Pubkey,
    pub distribution: Pubkey,
    pub owner: Pubkey,
    pub receipt_id: [u8; 32],
    pub category: u8,
    pub amount: u64,
    pub points: u64,
    pub claimed_slot: u64,
}
