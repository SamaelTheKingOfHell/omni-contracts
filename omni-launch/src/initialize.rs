use crate::{contexts::Initialize, errors::LaunchError, events::LaunchInitialized, state::*};
use anchor_lang::prelude::*;
use anchor_spl::token::{self, spl_token::instruction::AuthorityType, MintTo, SetAuthority};

/// Fixed supply, immutable canonical metadata and authority removal are atomic.
pub fn initialize(ctx: Context<Initialize>, args: InitializeArgs) -> Result<()> {
    crate::metadata::validate_uri(&args.metadata_uri)?;
    let allocation = crate::gpu_state::allocation(args.original_supply)?;
    require!(
        args.original_supply > 0
            && args.original_supply % 40 == 0
            && args.treasury_owner != Pubkey::default(),
        LaunchError::Configuration
    );
    let mint_key = ctx.accounts.mint.key();
    let bump = [ctx.bumps.launch];
    let seeds: &[&[u8]] = &[b"launch", mint_key.as_ref(), &bump];
    let signer = &[seeds];
    crate::metadata::create_and_verify(ctx.accounts, &args.metadata_uri, signer)?;
    let launch = &mut ctx.accounts.launch;
    launch.initializer = ctx.accounts.initializer.key();
    launch.mint = ctx.accounts.mint.key();
    launch.quote_mint = ctx.accounts.quote_mint.key();
    launch.treasury_owner = args.treasury_owner;
    launch.original_supply = args.original_supply;
    launch.sale_cap_tokens = args.sale_cap_tokens;
    launch.bump = ctx.bumps.launch;
    launch.account_version = 2;
    launch.fee_policy_version = 1;
    launch.treasury_weight = omni_curve_core::INITIAL_TREASURY_WEIGHT;
    launch
        .curve_config()
        .validate()
        .map_err(|_| error!(LaunchError::Configuration))?;
    ctx.accounts.gpu_reserve.set_inner(crate::gpu_state::GpuReserve::create(
        launch.key(), mint_key, args.treasury_owner, args.original_supply, ctx.bumps.gpu_reserve,
    )?);
    let community = allocation.community;
    let team = allocation.team;
    let sale_and_liquidity = allocation.sale_and_liquidity;
    for (vault, amount) in [
        (ctx.accounts.community_vault.to_account_info(), community),
        (ctx.accounts.gpu_vault.to_account_info(), allocation.gpu),
        (ctx.accounts.team_vault.to_account_info(), team),
        (
            ctx.accounts.base_vault.to_account_info(),
            sale_and_liquidity,
        ),
    ] {
        token::mint_to(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                MintTo {
                    mint: ctx.accounts.mint.to_account_info(),
                    to: vault,
                    authority: launch.to_account_info(),
                },
                signer,
            ),
            amount,
        )?;
    }
    token::set_authority(
        CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            SetAuthority {
                current_authority: launch.to_account_info(),
                account_or_mint: ctx.accounts.mint.to_account_info(),
            },
            signer,
        ),
        AuthorityType::MintTokens,
        None,
    )?;
    ctx.accounts.mint.reload()?;
    ctx.accounts.gpu_vault.reload()?;
    ctx.accounts.community_vault.reload()?;
    require!(
        ctx.accounts.mint.supply == args.original_supply
            && ctx.accounts.mint.mint_authority.is_none()
            && ctx.accounts.mint.freeze_authority.is_none(),
        LaunchError::Mint
    );
    require!(ctx.accounts.gpu_vault.amount == allocation.gpu
        && ctx.accounts.community_vault.amount == community
        && ctx.accounts.gpu_vault.owner == ctx.accounts.gpu_reserve.key()
        && ctx.accounts.gpu_vault.delegate.is_none() && ctx.accounts.gpu_vault.close_authority.is_none()
        && !ctx.accounts.gpu_vault.is_frozen(), LaunchError::GpuCustody);
    emit!(crate::gpu_activation::GpuReserveInitialized { reserve: ctx.accounts.gpu_reserve.key(),
        launch: launch.key(), vault: ctx.accounts.gpu_vault.key(), amount: allocation.gpu,
        notice_seconds: crate::gpu_state::GPU_NOTICE_SECONDS, execution_window_seconds: crate::gpu_state::GPU_EXECUTION_WINDOW_SECONDS });
    emit!(LaunchInitialized {
        launch: launch.key(),
        mint: mint_key,
        quote_mint: launch.quote_mint,
        original_supply: args.original_supply,
        community_tokens: community,
        team_tokens: team,
        sale_and_liquidity_tokens: sale_and_liquidity,
        sale_cap_tokens: args.sale_cap_tokens,
        starting_fdv_quote: STARTING_FDV_QUOTE,
        graduation_net_quote: GRADUATION_NET_QUOTE,
    });
    Ok(())
}
