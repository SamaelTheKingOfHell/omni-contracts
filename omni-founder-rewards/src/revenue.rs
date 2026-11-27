use crate::{contexts::*, core_assets, errors::FounderError, governance, state::STAKING_PROGRAM};
use anchor_lang::prelude::*;
use omni_revenue_core::{fees::RevenueAccumulator, founders::founder_claimable};
use solana_program::{
    hash::hashv,
    instruction::{AccountMeta, Instruction},
    program::invoke_signed,
};

/// Computes the exact unaccounted native balance; allocation always leaves the collector at rent.
pub fn pending_receipts(balance: u64, rent: u64) -> Result<u64> {
    balance
        .checked_sub(rent)
        .ok_or_else(|| error!(FounderError::Insolvent))
}

fn transfer_owned(from: &AccountInfo, to: &AccountInfo, amount: u64) -> Result<()> {
    require_keys_neq!(*from.key, *to.key, FounderError::InvalidConfiguration);
    require_keys_eq!(*from.owner, crate::ID, FounderError::InvalidConfiguration);
    let source = from
        .lamports()
        .checked_sub(amount)
        .ok_or(FounderError::Insolvent)?;
    let destination = to
        .lamports()
        .checked_add(amount)
        .ok_or(FounderError::Arithmetic)?;
    **from.try_borrow_mut_lamports()? = source;
    **to.try_borrow_mut_lamports()? = destination;
    Ok(())
}

/// Transfers actual receipts once; a failed staking CPI rolls every transfer and counter back.
pub fn settle(accounts: &mut RevenueSettlement) -> Result<()> {
    let collector = accounts.collector.to_account_info();
    let rent = Rent::get()?.minimum_balance(collector.data_len());
    let gross = pending_receipts(collector.lamports(), rent)?;
    if gross == 0 {
        return Ok(());
    }
    let mut math = RevenueAccumulator::from_snapshot(accounts.collector.revenue.snapshot())
        .map_err(|_| error!(FounderError::Arithmetic))?;
    let delta = math
        .record_receipt(gross)
        .map_err(|_| error!(FounderError::Arithmetic))?;
    transfer_owned(
        &collector,
        &accounts.founder_vault.to_account_info(),
        delta.founders,
    )?;
    transfer_owned(
        &collector,
        &accounts.treasury_receiver.to_account_info(),
        delta.treasury,
    )?;
    if delta.staking > 0 {
        transfer_owned(
            &collector,
            &accounts.staking_reward_vault.to_account_info(),
            delta.staking,
        )?;
        record_staking(accounts)?;
    }
    require!(collector.lamports() == rent, FounderError::Insolvent);
    accounts.collector.revenue.apply(math.snapshot());
    assert_founder_solvency(accounts)?;
    emit!(crate::RevenueSettled {
        collector: accounts.collector.key(),
        version: delta.configuration_version,
        gross: delta.gross,
        founders: delta.founders,
        staking: delta.staking,
        treasury: delta.treasury
    });
    Ok(())
}

fn record_staking(accounts: &RevenueSettlement) -> Result<()> {
    let discriminator = hashv(&[b"global:record_rewards"]).to_bytes();
    let instruction = Instruction {
        program_id: STAKING_PROGRAM,
        accounts: vec![
            AccountMeta::new_readonly(accounts.collector.key(), true),
            AccountMeta::new(accounts.staking_config.key(), false),
            AccountMeta::new(accounts.staking_epoch.key(), false),
            AccountMeta::new(accounts.staking_reward_vault.key(), false),
        ],
        data: discriminator[..8].to_vec(),
    };
    let genesis = accounts.collector.genesis;
    let bump = [accounts.collector.bump];
    invoke_signed(
        &instruction,
        &[
            accounts.collector.to_account_info(),
            accounts.staking_config.to_account_info(),
            accounts.staking_epoch.to_account_info(),
            accounts.staking_reward_vault.to_account_info(),
            accounts.staking_program.to_account_info(),
        ],
        &[&[b"collector", genesis.as_ref(), &bump]],
    )?;
    Ok(())
}

fn assert_founder_solvency(accounts: &RevenueSettlement) -> Result<()> {
    let info = accounts.founder_vault.to_account_info();
    let available = pending_receipts(
        info.lamports(),
        Rent::get()?.minimum_balance(info.data_len()),
    )?;
    let owed = accounts
        .collector
        .revenue
        .founders
        .checked_sub(accounts.collector.founder_claimed_total)
        .ok_or(FounderError::Insolvent)?;
    require!(available >= owed, FounderError::Insolvent);
    Ok(())
}

/// No policy change can reprice an already received lamport or alter founder entitlements.
pub fn change_policy(ctx: Context<ChangePolicy>, version: u64, staking_bps: u16) -> Result<()> {
    governance::authorize(
        &ctx.accounts.settlement.collector,
        &ctx.accounts.authority.to_account_info(),
        ctx.remaining_accounts,
    )?;
    settle(&mut ctx.accounts.settlement)?;
    let c = &mut ctx.accounts.settlement.collector;
    let mut math = RevenueAccumulator::from_snapshot(c.revenue.snapshot())
        .map_err(|_| error!(FounderError::Arithmetic))?;
    math.change_config(version, staking_bps)
        .map_err(|_| error!(FounderError::InvalidConfiguration))?;
    c.revenue.apply(math.snapshot());
    emit!(crate::RevenuePolicyChanged {
        collector: c.key(),
        version,
        staking_bps
    });
    Ok(())
}

/// Current Core ownership is authoritative; claimed debt belongs to the exact asset permanently.
pub fn claim(ctx: Context<ClaimFounder>) -> Result<()> {
    let c = &ctx.accounts.settlement.collector;
    require!(c.sealed, FounderError::FoundingNotReady);
    core_assets::validate_collection(
        &ctx.accounts.collection.to_account_info(),
        c.collection,
        c.key(),
    )?;
    core_assets::validate_asset_owner(
        &ctx.accounts.asset.to_account_info(),
        ctx.accounts.founder_record.asset,
        c.collection,
        ctx.accounts.owner.key(),
    )?;
    core_assets::validate_asset_uri(
        &ctx.accounts.asset.to_account_info(),
        ctx.accounts.founder_record.metadata_uri_hash,
    )?;
    settle(&mut ctx.accounts.settlement)?;
    assert_founder_solvency(&ctx.accounts.settlement)?;
    let c = &mut ctx.accounts.settlement.collector;
    let record = &mut ctx.accounts.founder_record;
    let amount = founder_claimable(
        c.revenue.founders,
        record.weight,
        c.expected_weight,
        record.claimed,
    )
    .map_err(|_| error!(FounderError::Arithmetic))?;
    record.claimed = record
        .claimed
        .checked_add(amount)
        .ok_or(FounderError::Arithmetic)?;
    c.founder_claimed_total = c
        .founder_claimed_total
        .checked_add(amount)
        .ok_or(FounderError::Arithmetic)?;
    let collector_key = c.key();
    let asset_key = record.asset;
    transfer_owned(
        &ctx.accounts.settlement.founder_vault.to_account_info(),
        &ctx.accounts.owner.to_account_info(),
        amount,
    )?;
    assert_founder_solvency(&ctx.accounts.settlement)?;
    emit!(crate::FounderRewardsClaimed {
        collector: collector_key,
        asset: asset_key,
        owner: ctx.accounts.owner.key(),
        amount
    });
    Ok(())
}
