use crate::{contexts::Swap, errors::LaunchError, events::CurveSwap, guard, transfers};
use anchor_lang::prelude::*;
use omni_curve_core::{quote_buy, quote_sell, FeeSplit};

/// Consume the shared quote atomically; terminal change never leaves the trader account.
pub fn buy(
    mut ctx: Context<Swap>,
    maximum_quote_in: u64,
    minimum_tokens_out: u64,
    valid_until_slot: u64,
) -> Result<()> {
    let slot = Clock::get()?.slot;
    admission(&ctx, valid_until_slot, slot)?;
    let launch = &ctx.accounts.launch;
    let mut quote = quote_buy(
        &launch.curve_config(),
        &launch.curve_state(),
        &launch.fee_ledger(),
        maximum_quote_in,
    )
    .map_err(|_| error!(LaunchError::Quote))?;
    quote.fees = launch.fees_for_total(quote.next_fee_ledger.total_fees_quote)?;
    require!(minimum_tokens_out > 0, LaunchError::MinimumRequired);
    require!(
        quote.tokens_out >= minimum_tokens_out,
        LaunchError::Slippage
    );
    guard::one_buy_per_transaction(&ctx.accounts.instructions.to_account_info())?;
    let now = Clock::get()?.unix_timestamp;
    let window = wallet_record(&mut ctx)?;
    let admitted = guard::admit_buy(ctx.accounts.guard.window_start, ctx.accounts.guard.buy_stop_until,
        window, quote.tokens_out, now).map_err(refusal)?;
    ctx.accounts.guard.window_start = admitted.window_start;
    ctx.accounts.wallet_window.bought_in_window = admitted.bought_in_window;
    ctx.accounts.wallet_window.last_buy_at = now;
    let launch = &ctx.accounts.launch;
    transfers::from_trader(
        &ctx.accounts.token_program,
        &ctx.accounts.trader_quote,
        &ctx.accounts.quote_vault,
        &ctx.accounts.quote_mint,
        &ctx.accounts.trader,
        quote.capital_quote,
    )?;
    transfers::from_trader(
        &ctx.accounts.token_program,
        &ctx.accounts.trader_quote,
        &ctx.accounts.fee_vault,
        &ctx.accounts.quote_mint,
        &ctx.accounts.trader,
        quote.fees.total,
    )?;
    transfers::from_launch(
        &ctx.accounts.token_program,
        &ctx.accounts.base_vault,
        &ctx.accounts.trader_base,
        &ctx.accounts.mint,
        launch.to_account_info(),
        launch.mint,
        launch.bump,
        quote.tokens_out,
    )?;
    ctx.accounts
        .launch
        .apply(quote.next_state, quote.next_fee_ledger, quote.fees)?;
    recheck(&mut ctx)?;
    record(
        &ctx,
        true,
        quote.tokens_out,
        quote.gross_quote_used,
        quote.capital_quote,
        quote.fees,
        slot,
    );
    Ok(())
}

/// Exact token-input sells pay only real curve capital and separately escrow every fee.
pub fn sell(
    mut ctx: Context<Swap>,
    tokens_in: u64,
    minimum_quote_out: u64,
    valid_until_slot: u64,
) -> Result<()> {
    let slot = Clock::get()?.slot;
    admission(&ctx, valid_until_slot, slot)?;
    let launch = &ctx.accounts.launch;
    let mut quote = quote_sell(
        &launch.curve_config(),
        &launch.curve_state(),
        &launch.fee_ledger(),
        tokens_in,
    )
    .map_err(|_| error!(LaunchError::Quote))?;
    quote.fees = launch.fees_for_total(quote.next_fee_ledger.total_fees_quote)?;
    require!(minimum_quote_out > 0, LaunchError::MinimumRequired);
    require!(
        quote.net_quote_out >= minimum_quote_out,
        LaunchError::Slippage
    );
    let now = Clock::get()?.unix_timestamp;
    wallet_record(&mut ctx)?;
    guard::admit_sell(ctx.accounts.guard.window_start, ctx.accounts.wallet_window.last_buy_at, now).map_err(refusal)?;
    let launch = &ctx.accounts.launch;
    transfers::from_trader(
        &ctx.accounts.token_program,
        &ctx.accounts.trader_base,
        &ctx.accounts.base_vault,
        &ctx.accounts.mint,
        &ctx.accounts.trader,
        tokens_in,
    )?;
    transfers::from_launch(
        &ctx.accounts.token_program,
        &ctx.accounts.quote_vault,
        &ctx.accounts.trader_quote,
        &ctx.accounts.quote_mint,
        launch.to_account_info(),
        launch.mint,
        launch.bump,
        quote.net_quote_out,
    )?;
    transfers::from_launch(
        &ctx.accounts.token_program,
        &ctx.accounts.quote_vault,
        &ctx.accounts.fee_vault,
        &ctx.accounts.quote_mint,
        launch.to_account_info(),
        launch.mint,
        launch.bump,
        quote.fees.total,
    )?;
    ctx.accounts
        .launch
        .apply(quote.next_state, quote.next_fee_ledger, quote.fees)?;
    recheck(&mut ctx)?;
    record(
        &ctx,
        false,
        tokens_in,
        quote.gross_quote_out,
        quote.net_quote_out,
        quote.fees,
        slot,
    );
    Ok(())
}

/// Bind a new wallet record to this launch and trader (init_if_needed leaves it zeroed); return its window total.
fn wallet_record(ctx: &mut Context<Swap>) -> Result<u64> {
    let launch = ctx.accounts.launch.key();
    let trader = ctx.accounts.trader.key();
    let record = &mut ctx.accounts.wallet_window;
    if record.launch == Pubkey::default() {
        record.launch = launch;
        record.trader = trader;
        record.bump = ctx.bumps.wallet_window;
    }
    require!(record.launch == launch && record.trader == trader, LaunchError::Recipient);
    Ok(record.bought_in_window)
}

pub(crate) fn refusal(reason: guard::GuardRefusal) -> Error {
    match reason {
        guard::GuardRefusal::BuyStopped => error!(LaunchError::BuyStopped),
        guard::GuardRefusal::BuyTooLarge => error!(LaunchError::BuyTooLarge),
        guard::GuardRefusal::WalletWindowCap => error!(LaunchError::WalletWindowCap),
        guard::GuardRefusal::SellTooSoon => error!(LaunchError::SellTooSoon),
        guard::GuardRefusal::StopUsed => error!(LaunchError::BuyStop),
        guard::GuardRefusal::ForceTooEarly => error!(LaunchError::ForceGraduation),
        guard::GuardRefusal::Arithmetic => error!(LaunchError::Arithmetic),
    }
}

fn admission(ctx: &Context<Swap>, valid_until_slot: u64, slot: u64) -> Result<()> {
    require!(slot <= valid_until_slot, LaunchError::Expired);
    require!(
        ctx.accounts.launch.phase == crate::state::CURVE_ACTIVE,
        LaunchError::Phase
    );
    require!(
        ctx.accounts.trader_quote.key() != ctx.accounts.quote_vault.key()
            && ctx.accounts.trader_quote.key() != ctx.accounts.fee_vault.key()
            && ctx.accounts.trader_base.key() != ctx.accounts.base_vault.key(),
        LaunchError::Recipient
    );
    backed(ctx)
}

fn backed(ctx: &Context<Swap>) -> Result<()> {
    let launch = &ctx.accounts.launch;
    let allocation = launch
        .curve_config()
        .validate()
        .map_err(|_| error!(LaunchError::Configuration))?;
    let expected_base = allocation
        .sale_and_lp_tokens
        .checked_sub(launch.sold_tokens)
        .ok_or_else(|| error!(LaunchError::Insolvent))?;
    require!(
        ctx.accounts.base_vault.amount >= expected_base
            && ctx.accounts.quote_vault.amount >= launch.real_quote_reserves
            && ctx.accounts.fee_vault.amount >= launch.escrow_obligation()?,
        LaunchError::Insolvent
    );
    Ok(())
}

fn recheck(ctx: &mut Context<Swap>) -> Result<()> {
    ctx.accounts.base_vault.reload()?;
    ctx.accounts.quote_vault.reload()?;
    ctx.accounts.fee_vault.reload()?;
    backed(ctx)
}

fn record(
    ctx: &Context<Swap>,
    is_buy: bool,
    token_amount: u64,
    gross_quote: u64,
    net_quote: u64,
    fees: FeeSplit,
    slot: u64,
) {
    let launch = &ctx.accounts.launch;
    emit!(CurveSwap {
        launch: launch.key(),
        trader: ctx.accounts.trader.key(),
        mint: launch.mint,
        quote_mint: launch.quote_mint,
        is_buy,
        token_amount,
        gross_quote,
        net_quote,
        total_fee: fees.total,
        protocol_fee: fees.protocol,
        founder_fee: fees.founder,
        staking_fee: fees.staking,
        treasury_fee: fees.treasury,
        lp_fee: fees.lp,
        sold_tokens: launch.sold_tokens,
        capital_quote: launch.real_quote_reserves,
        slot,
    });
}
