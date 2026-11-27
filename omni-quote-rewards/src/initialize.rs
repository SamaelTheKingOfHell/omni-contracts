use crate::{errors::QuoteError, init_contexts::*, source, state::*};
use anchor_lang::prelude::*;

/// Only the source Launch signer can create a one-time fixed route and immutable custody policy.
pub fn initialize(ctx: Context<Initialize>, args: InitializeArgs) -> Result<()> {
    let info = ctx.accounts.launch.to_account_info();
    let source = source::decode_source(*info.key, *info.owner, &info.try_borrow_data()?)?;
    require!(source.mint == ctx.accounts.mint.key() && source.quote_mint == ctx.accounts.quote_mint.key()
        && source.mint != source.quote_mint && source.sequence == 0
        && source.founder_earned == 0 && source.staking_earned == 0
        && !source.routing_ready && source.quote_rewards == Pubkey::default(),
        QuoteError::InvalidConfiguration);
    validate_governance(&ctx.accounts.governance, source.treasury_owner, source.mint)?;
    require!(args.staking_cooldown_seconds > 0 && args.staking_cooldown_seconds <= i64::MAX as u64
        && args.metadata_uri.len() <= MAX_URI
        && omni_founder_rewards::metadata_uri::immutable_uri(&args.metadata_uri),
        QuoteError::InvalidConfiguration);
    require!(ctx.accounts.mint.decimals == 6 && ctx.accounts.quote_mint.decimals == 6,
        QuoteError::InvalidConfiguration);
    let c = &mut ctx.accounts.config;
    c.launch = *info.key;
    c.source_program = *info.owner;
    c.mint = source.mint;
    c.quote_mint = source.quote_mint;
    c.governance = ctx.accounts.governance.key();
    c.founder_vault = ctx.accounts.founder_vault.key();
    c.staking_vault = ctx.accounts.staking_vault.key();
    c.principal_vault = ctx.accounts.principal_vault.key();
    (c.collection, c.collection_bump) =
        Pubkey::find_program_address(&[b"collection", c.key().as_ref()], &crate::ID);
    c.bump = ctx.bumps.config;
    c.staking_cooldown_seconds = args.staking_cooldown_seconds;
    c.metadata_uri = args.metadata_uri;
    // Anchor init zeroes every accounting/root field. There is no mutable terms instruction.
    emit!(crate::QuoteRewardsInitialized {
        config: c.key(), launch: c.launch, governance: c.governance,
        mint: c.mint, quote_mint: c.quote_mint, cooldown: c.staking_cooldown_seconds,
    });
    Ok(())
}
