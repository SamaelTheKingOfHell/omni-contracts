use crate::{errors::QuoteError, init_contexts::RecordDeposit, math, source};
use anchor_lang::prelude::*;

/// The source program signs cumulative earned totals after atomically forwarding exact custody.
pub fn record(ctx: Context<RecordDeposit>, founder_total: u64, staking_total: u64,
    source_sequence: u64) -> Result<()> {
    let source = source::read_source(&ctx.accounts.launch.to_account_info(), &ctx.accounts.config)?;
    let c = &mut ctx.accounts.config;
    require!(source.routing_ready && source.quote_rewards == c.key()
        && source.staking_forwarded == staking_total
        && founder_total >= c.founder_received && staking_total >= c.staking_received
        && source_sequence >= c.source_sequence && source_sequence == source.sequence
        && founder_total == source.founder_earned && staking_total == source.staking_earned,
        QuoteError::InvalidSource);
    let founder_liability = founder_total.checked_sub(c.founder_paid).ok_or(QuoteError::Insolvent)?;
    let staking_liability = staking_total.checked_sub(c.staking_paid).ok_or(QuoteError::Insolvent)?;
    require!(ctx.accounts.founder_vault.amount >= founder_liability
        && ctx.accounts.staking_vault.amount >= staking_liability, QuoteError::Insolvent);
    let founder_delta = founder_total - c.founder_received;
    let staking_delta = staking_total - c.staking_received;
    if c.total_principal == 0 {
        c.staking_unallocated = math::add(c.staking_unallocated,staking_delta)?;
        require!(c.index_remainder == 0, QuoteError::Arithmetic);
    } else {
        let (delta,remainder) = math::index_delta(staking_delta,c.total_principal,c.index_remainder)?;
        c.reward_index = c.reward_index.checked_add(delta).ok_or(QuoteError::Arithmetic)?;
        c.index_remainder = remainder;
    }
    c.founder_received = founder_total;
    c.staking_received = staking_total;
    c.source_sequence = source_sequence;
    emit!(crate::QuoteDepositRecorded {
        config:c.key(), source_sequence, founder_delta, staking_delta,
        zero_stake_unallocated:c.staking_unallocated,
    });
    Ok(())
}
