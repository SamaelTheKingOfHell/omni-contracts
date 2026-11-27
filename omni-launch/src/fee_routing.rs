use crate::{community_governance::approval_mask, errors::LaunchError, fee_contexts::*, transfers};
use anchor_lang::prelude::*;
use omni_quote_rewards::{cpi, state::InitializeArgs};
use omni_treasury_reserve::config::ReserveConfig;

/// Both currencies are governed by exactly the same immutable authorization policy.
fn same_policy(base: &ReserveConfig, quote: &ReserveConfig) -> Result<()> {
    require!(base.signer_count == quote.signer_count && base.signers == quote.signers
        && base.threshold == quote.threshold && base.minimum_delay_seconds == quote.minimum_delay_seconds
        && base.maximum_lifetime_seconds == quote.maximum_lifetime_seconds
        && base.minimum_delay_seconds > 0
        && base.maximum_lifetime_seconds > base.minimum_delay_seconds, LaunchError::FeeRouting);
    Ok(())
}

/// Pin custody before the first trade; no initializer-selected payout wallet exists.
pub fn initialize(ctx: Context<InitializeFeeRouting>, args: InitializeArgs) -> Result<()> {
    let launch = &ctx.accounts.launch;
    require!(launch.account_version == 2 && !launch.fee_routing_ready
        && launch.total_fees_quote == 0 && launch.swap_sequence == 0, LaunchError::FeeRouting);
    same_policy(&ctx.accounts.reserve, &ctx.accounts.quote_reserve)?;
    let mut signed: Vec<Pubkey> = ctx.remaining_accounts.iter().filter(|a| a.is_signer)
        .map(|a| *a.key).collect();
    signed.push(ctx.accounts.initializer.key());
    require!(approval_mask(&ctx.accounts.reserve, &signed)?.count_ones()
        >= u32::from(ctx.accounts.reserve.threshold), LaunchError::CommunityApproval);
    let mint = launch.mint;
    let bump = [launch.bump];
    let seeds: &[&[u8]] = &[b"launch", mint.as_ref(), &bump];
    cpi::initialize(CpiContext::new_with_signer(ctx.accounts.quote_program.to_account_info(),
        cpi::accounts::Initialize {
            payer: ctx.accounts.initializer.to_account_info(), launch: launch.to_account_info(),
            mint: ctx.accounts.mint.to_account_info(), quote_mint: ctx.accounts.quote_mint.to_account_info(),
            governance: ctx.accounts.reserve.to_account_info(), config: ctx.accounts.quote_rewards.to_account_info(),
            founder_vault: ctx.accounts.founder_vault.to_account_info(), staking_vault: ctx.accounts.staking_vault.to_account_info(),
            principal_vault: ctx.accounts.principal_vault.to_account_info(), token_program: ctx.accounts.token_program.to_account_info(),
            system_program: ctx.accounts.system_program.to_account_info(),
        }, &[seeds]), args)?;
    ctx.accounts.launch.quote_rewards = ctx.accounts.quote_rewards.key();
    ctx.accounts.launch.fee_routing_ready = true;
    Ok(())
}

/// Full outstanding buckets move atomically; lifetime earned totals never decrease.
pub fn forward(ctx: Context<ForwardProtocolFees>) -> Result<()> {
    same_policy(&ctx.accounts.reserve, &ctx.accounts.quote_reserve)?;
    let launch = &ctx.accounts.launch;
    require!(ctx.accounts.fees.amount >= launch.escrow_obligation()?, LaunchError::Insolvent);
    let founder = launch.founder_fees.checked_sub(launch.founder_forwarded).ok_or(LaunchError::Insolvent)?;
    let staking = launch.staking_fees.checked_sub(launch.staking_forwarded).ok_or(LaunchError::Insolvent)?;
    let treasury = launch.treasury_fees.checked_sub(launch.treasury_forwarded).ok_or(LaunchError::Insolvent)?;
    for (recipient, amount) in [(&ctx.accounts.founder_vault, founder),
        (&ctx.accounts.staking_vault, staking), (&ctx.accounts.treasury_vault, treasury)] {
        transfers::from_launch(&ctx.accounts.token_program, &ctx.accounts.fees, recipient,
            &ctx.accounts.quote_mint, launch.to_account_info(), launch.mint, launch.bump, amount)?;
    }
    let launch = &mut ctx.accounts.launch;
    launch.founder_forwarded = launch.founder_fees;
    launch.staking_forwarded = launch.staking_fees;
    launch.treasury_forwarded = launch.treasury_fees;
    // The callee validates the actual source account, including the new counters.
    launch.exit(ctx.program_id)?;
    let mint = launch.mint;
    let bump = [launch.bump];
    let seeds: &[&[u8]] = &[b"launch", mint.as_ref(), &bump];
    cpi::record_deposit(CpiContext::new_with_signer(ctx.accounts.quote_program.to_account_info(),
        cpi::accounts::RecordDeposit { launch: launch.to_account_info(),
            config: ctx.accounts.quote_rewards.to_account_info(),
            founder_vault: ctx.accounts.founder_vault.to_account_info(),
            staking_vault: ctx.accounts.staking_vault.to_account_info() }, &[seeds]),
        launch.founder_fees, launch.staking_fees, launch.swap_sequence)?;
    // Refresh CPI-owned state so Anchor cannot write the pre-CPI cache over its receipt.
    ctx.accounts.quote_rewards.reload()?;
    ctx.accounts.fees.reload()?;
    require!(ctx.accounts.fees.amount >= ctx.accounts.launch.escrow_obligation()?, LaunchError::Insolvent);
    Ok(())
}
