use crate::{errors::QuoteError,math,registry_contexts::*,source,state::*};
use anchor_lang::prelude::*;

fn validate_terms(source:&source::SourceState,terms:&RootTerms) -> Result<()> {
    require!(source.phase==2 && source.graduation_slot>0 && terms.cutoff_slot==source.graduation_slot
        && terms.root!=[0;32] && terms.snapshot_digest!=[0;32] && terms.exclusions_digest!=[0;32]
        && terms.expected_count>0 && terms.expected_weight>=u64::from(terms.expected_count)
        && terms.expected_weight<=source.original_supply,
        QuoteError::InvalidSnapshot);
    Ok(())
}

/// Pins exact final holdings evidence and starts the original reserve's immutable approval delay.
pub fn propose(ctx:Context<ProposeRoot>,terms:RootTerms) -> Result<()> {
    let c=&mut ctx.accounts.config;
    require!(!c.root_set && !c.sealed && terms.nonce==c.next_root_nonce,QuoteError::FoundingClosed);
    validate_terms(&source::read_source(&ctx.accounts.launch.to_account_info(),c)?,&terms)?;
    let now=Clock::get()?.unix_timestamp;
    let reserve=&ctx.accounts.governance;
    let delay=i64::try_from(reserve.minimum_delay_seconds).map_err(|_|error!(QuoteError::Arithmetic))?;
    let life=i64::try_from(reserve.maximum_lifetime_seconds).map_err(|_|error!(QuoteError::Arithmetic))?;
    let execute_after=now.checked_add(delay).ok_or(QuoteError::Arithmetic)?;
    let maximum=now.checked_add(life).ok_or(QuoteError::Arithmetic)?;
    require!(terms.expires_at>execute_after && terms.expires_at<=maximum,QuoteError::InvalidProposal);
    let bit=reserve.signer_bit(&ctx.accounts.proposer.key())?;
    let proposal=&mut ctx.accounts.proposal;
    proposal.config=c.key();proposal.terms=terms;proposal.execute_after=execute_after;
    proposal.approvals=bit;proposal.consumed=false;proposal.bump=ctx.bumps.proposal;
    c.next_root_nonce=math::add(c.next_root_nonce,1)?;
    emit!(crate::FounderRootProposed {config:c.key(),proposal:proposal.key(),root:proposal.terms.root,
        cutoff_slot:proposal.terms.cutoff_slot,execute_after,expires_at:proposal.terms.expires_at});
    Ok(())
}

/// Adds one actual immutable-roster signature; repeated approval cannot increase threshold weight.
pub fn approve(ctx:Context<ApproveRoot>) -> Result<()> {
    let proposal=&mut ctx.accounts.proposal;
    require!(!ctx.accounts.config.root_set && !proposal.consumed
        && Clock::get()?.unix_timestamp<proposal.terms.expires_at,QuoteError::InvalidProposal);
    proposal.approvals|=ctx.accounts.governance.signer_bit(&ctx.accounts.approver.key())?;
    Ok(())
}

/// Makes the exact independently approved graduation root permanently immutable after its timelock.
pub fn activate(ctx:Context<ActivateRoot>) -> Result<()> {
    let c=&mut ctx.accounts.config;
    let proposal=&mut ctx.accounts.proposal;
    let now=Clock::get()?.unix_timestamp;
    require!(!c.root_set && !c.sealed && !proposal.consumed && now>=proposal.execute_after
        && now<proposal.terms.expires_at
        && proposal.approvals.count_ones()>=u32::from(ctx.accounts.governance.threshold),
        QuoteError::InvalidProposal);
    validate_terms(&source::read_source(&ctx.accounts.launch.to_account_info(),c)?,&proposal.terms)?;
    let t=&proposal.terms;
    c.root=t.root;c.snapshot_digest=t.snapshot_digest;c.exclusions_digest=t.exclusions_digest;
    c.cutoff_slot=t.cutoff_slot;c.expected_weight=t.expected_weight;c.expected_count=t.expected_count;
    c.root_set=true;proposal.consumed=true;
    emit!(crate::FounderRootActivated {config:c.key(),root:c.root,weight:c.expected_weight,
        count:c.expected_count,cutoff_slot:c.cutoff_slot});
    Ok(())
}
