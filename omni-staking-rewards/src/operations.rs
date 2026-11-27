use crate::{
    epoch::RewardEpoch,
    errors::StakingError,
    events::*,
    position::{PositionEpoch, StakePosition},
    reward_contexts::ClaimRewards,
    stake_contexts::ChangeStake,
    state::StakingConfig,
};
use anchor_lang::prelude::*;
use anchor_spl::token::{self, TransferChecked};

/// Check all balances before mutation; only principal changes after both weight cursors are current.
pub fn principal_change(
    config: &mut StakingConfig,
    position: &mut StakePosition,
    amount: u64,
    deposit: bool,
    vault_amount: u64,
) -> Result<()> {
    require!(
        amount > 0 && vault_amount >= config.total_staked,
        StakingError::Principal
    );
    let (position_amount, total) = if deposit {
        (
            position.amount.checked_add(amount),
            config.total_staked.checked_add(amount),
        )
    } else {
        (
            position.amount.checked_sub(amount),
            config.total_staked.checked_sub(amount),
        )
    };
    let position_amount = position_amount.ok_or(StakingError::Principal)?;
    let total = total.ok_or(StakingError::Principal)?;
    position.amount = position_amount;
    config.total_staked = total;
    Ok(())
}

/// Signed classic SPL transfer plus weight checkpointing is one atomic Solana transaction.
pub fn change_stake(ctx: Context<ChangeStake>, amount: u64, deposit: bool) -> Result<()> {
    let now = Clock::get()?.unix_timestamp;
    let config_key = ctx.accounts.config.key();
    let position_key = ctx.accounts.position.key();
    ctx.accounts.position.prepare(
        config_key,
        ctx.accounts.owner.key(),
        &ctx.accounts.config,
        now,
        ctx.bumps.position,
    )?;
    ctx.accounts.position.current(&ctx.accounts.config, now)?;
    ctx.accounts.position_epoch.prepare(
        config_key,
        position_key,
        ctx.accounts.owner.key(),
        ctx.accounts.config.global_epoch,
        ctx.bumps.position_epoch,
    )?;
    ctx.accounts
        .epoch
        .checkpoint(&mut ctx.accounts.config, now)?;
    ctx.accounts.position_epoch.checkpoint(
        &mut ctx.accounts.position,
        &ctx.accounts.config,
        now,
    )?;
    principal_change(
        &mut ctx.accounts.config,
        &mut ctx.accounts.position,
        amount,
        deposit,
        ctx.accounts.principal_vault.amount,
    )?;
    if deposit {
        token::transfer_checked(
            CpiContext::new(
                ctx.accounts.token_program.to_account_info(),
                TransferChecked {
                    from: ctx.accounts.owner_tokens.to_account_info(),
                    mint: ctx.accounts.mint.to_account_info(),
                    to: ctx.accounts.principal_vault.to_account_info(),
                    authority: ctx.accounts.owner.to_account_info(),
                },
            ),
            amount,
            ctx.accounts.mint.decimals,
        )?;
    } else {
        let genesis = ctx.accounts.config.genesis;
        let bump = [ctx.accounts.config.bump];
        let seeds: &[&[u8]] = &[b"staking", genesis.as_ref(), &bump];
        token::transfer_checked(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                TransferChecked {
                    from: ctx.accounts.principal_vault.to_account_info(),
                    mint: ctx.accounts.mint.to_account_info(),
                    to: ctx.accounts.owner_tokens.to_account_info(),
                    authority: ctx.accounts.config.to_account_info(),
                },
                &[seeds],
            ),
            amount,
            ctx.accounts.mint.decimals,
        )?;
    }
    emit!(PrincipalChanged {
        config: config_key,
        owner: ctx.accounts.owner.key(),
        amount,
        deposit,
        position_amount: ctx.accounts.position.amount,
        total_staked: ctx.accounts.config.total_staked,
        epoch: ctx.accounts.config.global_epoch,
        timestamp: now
    });
    Ok(())
}

/// Settles only a closed receipt; unstaking or later fee policy changes cannot erase this debt.
pub fn claim_transition(
    config: &mut StakingConfig,
    epoch: &mut RewardEpoch,
    receipt: &mut PositionEpoch,
    vault_balance: u64,
    rent: u64,
) -> Result<u64> {
    require!(
        receipt.finished
            && !receipt.claimed
            && receipt.index == epoch.index
            && receipt.config == epoch.config,
        StakingError::ClaimState
    );
    let amount = epoch.entitlement(receipt.weight)?;
    config.unaccounted(vault_balance, rent)?;
    let claimed_total = epoch
        .claimed_total
        .checked_add(amount)
        .ok_or(StakingError::Arithmetic)?;
    require!(claimed_total <= epoch.budget, StakingError::Insolvent);
    let accounted = config
        .accounted_rewards
        .checked_sub(amount)
        .ok_or(StakingError::Insolvent)?;
    let claimed = config
        .total_rewards_claimed
        .checked_add(amount)
        .ok_or(StakingError::Arithmetic)?;
    epoch.claimed_total = claimed_total;
    config.accounted_rewards = accounted;
    config.total_rewards_claimed = claimed;
    receipt.claimed = true;
    receipt.claimed_amount = amount;
    Ok(amount)
}

/// Sends actual native SOL only to the original position owner, retaining every other obligation.
pub fn claim_rewards(ctx: Context<ClaimRewards>) -> Result<()> {
    require!(
        ctx.accounts.owner.key() != ctx.accounts.reward_vault.key(),
        StakingError::Identity
    );
    let vault = ctx.accounts.reward_vault.to_account_info();
    let owner = ctx.accounts.owner.to_account_info();
    let rent = Rent::get()?.minimum_balance(vault.data_len());
    let amount = claim_transition(
        &mut ctx.accounts.config,
        &mut ctx.accounts.epoch,
        &mut ctx.accounts.position_epoch,
        vault.lamports(),
        rent,
    )?;
    let destination_balance = owner
        .lamports()
        .checked_add(amount)
        .ok_or(StakingError::Arithmetic)?;
    let source_balance = vault
        .lamports()
        .checked_sub(amount)
        .ok_or(StakingError::Insolvent)?;
    **vault.try_borrow_mut_lamports()? = source_balance;
    **owner.try_borrow_mut_lamports()? = destination_balance;
    emit!(RewardsClaimed {
        config: ctx.accounts.config.key(),
        owner: ctx.accounts.owner.key(),
        epoch: ctx.accounts.epoch.index,
        amount,
        position_weight: ctx.accounts.position_epoch.weight
    });
    Ok(())
}
