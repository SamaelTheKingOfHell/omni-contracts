use crate::{
    errors::LaunchError, events::PoolSwapEvent, pool_contexts::PoolSwap, state::*, transfers,
};
use anchor_lang::prelude::*;
use omni_curve_core::{quote_pool_buy, quote_pool_sell, PoolQuote};

/// Buy from the custom pool; the full 0.25% liquidity share remains in its reserves.
pub fn buy(
    mut ctx: Context<PoolSwap>,
    gross: u64,
    minimum_tokens: u64,
    deadline: u64,
) -> Result<()> {
    let slot = admit(&ctx, deadline)?;
    let launch = &ctx.accounts.launch;
    let quote = quote_pool_buy(&launch.pool_state(), &launch.fee_ledger(), gross)
        .map_err(|_| error!(LaunchError::Quote))?;
    require!(minimum_tokens > 0, LaunchError::MinimumRequired);
    require!(quote.token_amount >= minimum_tokens, LaunchError::Slippage);
    // Funding-only guards: the emergency stop and the per-buy cap also apply in the pool (the wallet window is curve-only).
    crate::guard::one_buy_per_transaction(&ctx.accounts.instructions.to_account_info())?;
    let now = Clock::get()?.unix_timestamp;
    crate::guard::admit_buy(0, ctx.accounts.guard.buy_stop_until, 0, quote.token_amount, now).map_err(crate::swaps::refusal)?;
    let liquidity_in = gross
        .checked_sub(quote.fees.protocol)
        .ok_or_else(|| error!(LaunchError::Arithmetic))?;
    transfers::from_trader(
        &ctx.accounts.token_program,
        &ctx.accounts.trader_quote,
        &ctx.accounts.quote_vault,
        &ctx.accounts.quote_mint,
        &ctx.accounts.trader,
        liquidity_in,
    )?;
    transfers::from_trader(
        &ctx.accounts.token_program,
        &ctx.accounts.trader_quote,
        &ctx.accounts.fee_vault,
        &ctx.accounts.quote_mint,
        &ctx.accounts.trader,
        quote.fees.protocol,
    )?;
    transfers::from_launch(
        &ctx.accounts.token_program,
        &ctx.accounts.base_vault,
        &ctx.accounts.trader_base,
        &ctx.accounts.mint,
        launch.to_account_info(),
        launch.mint,
        launch.bump,
        quote.token_amount,
    )?;
    settle(&mut ctx, quote, true, slot)
}

/// Sell exact OMNI and escrow only protocol receipts; LP fees never leave liquidity.
pub fn sell(
    mut ctx: Context<PoolSwap>,
    tokens: u64,
    minimum_quote: u64,
    deadline: u64,
) -> Result<()> {
    let slot = admit(&ctx, deadline)?;
    let launch = &ctx.accounts.launch;
    let quote = quote_pool_sell(&launch.pool_state(), &launch.fee_ledger(), tokens)
        .map_err(|_| error!(LaunchError::Quote))?;
    require!(minimum_quote > 0, LaunchError::MinimumRequired);
    require!(quote.wallet_quote >= minimum_quote, LaunchError::Slippage);
    transfers::from_trader(
        &ctx.accounts.token_program,
        &ctx.accounts.trader_base,
        &ctx.accounts.base_vault,
        &ctx.accounts.mint,
        &ctx.accounts.trader,
        tokens,
    )?;
    for (recipient, amount) in [
        (&ctx.accounts.trader_quote, quote.wallet_quote),
        (&ctx.accounts.fee_vault, quote.fees.protocol),
    ] {
        transfers::from_launch(
            &ctx.accounts.token_program,
            &ctx.accounts.quote_vault,
            recipient,
            &ctx.accounts.quote_mint,
            launch.to_account_info(),
            launch.mint,
            launch.bump,
            amount,
        )?;
    }
    settle(&mut ctx, quote, false, slot)
}

fn admit(ctx: &Context<PoolSwap>, deadline: u64) -> Result<u64> {
    let slot = Clock::get()?.slot;
    require!(slot <= deadline, LaunchError::Expired);
    require!(ctx.accounts.launch.phase == GRADUATED, LaunchError::Phase);
    backed(ctx)?;
    Ok(slot)
}

fn backed(ctx: &Context<PoolSwap>) -> Result<()> {
    let launch = &ctx.accounts.launch;
    require!(
        ctx.accounts.base_vault.amount >= launch.pool_base_reserves
            && ctx.accounts.quote_vault.amount >= launch.pool_quote_reserves
            && ctx.accounts.fee_vault.amount >= launch.escrow_obligation()?,
        LaunchError::Insolvent
    );
    Ok(())
}

fn settle(ctx: &mut Context<PoolSwap>, mut quote: PoolQuote, is_buy: bool, slot: u64) -> Result<()> {
    quote.fees = ctx.accounts.launch.fees_for_total(quote.next_fee_ledger.total_fees_quote)?;
    ctx.accounts.launch.apply_pool(quote)?;
    ctx.accounts.base_vault.reload()?;
    ctx.accounts.quote_vault.reload()?;
    ctx.accounts.fee_vault.reload()?;
    backed(ctx)?;
    let launch = &ctx.accounts.launch;
    emit!(PoolSwapEvent {
        launch: launch.key(),
        trader: ctx.accounts.trader.key(),
        is_buy,
        token_amount: quote.token_amount,
        gross_quote: quote.gross_quote,
        wallet_quote: quote.wallet_quote,
        protocol_fee: quote.fees.protocol,
        lp_fee: quote.fees.lp,
        founder_fee: quote.fees.founder,
        base_reserves: launch.pool_base_reserves,
        quote_reserves: launch.pool_quote_reserves,
        sequence: launch.swap_sequence,
        slot
    });
    Ok(())
}
