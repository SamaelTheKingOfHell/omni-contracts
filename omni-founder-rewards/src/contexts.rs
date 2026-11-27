use crate::{errors::FounderError, state::*};
use anchor_lang::prelude::*;

#[derive(Accounts)]
#[instruction(args: InitializeArgs)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub initializer: Signer<'info>,
    pub program: Program<'info, crate::program::OmniFounderRewards>,
    #[account(constraint = program.programdata_address()? == Some(program_data.key()) @ FounderError::InvalidInitializer,
        constraint = program_data.upgrade_authority_address == Some(initializer.key()) @ FounderError::InvalidInitializer)]
    pub program_data: Account<'info, ProgramData>,
    /// CHECK: Authorized handler allocates an empty system PDA and separately funds its full rent.
    #[account(mut,seeds=[b"collector",args.genesis.as_ref()],bump,owner=anchor_lang::system_program::ID)]
    pub collector: UncheckedAccount<'info>,
    #[account(init,payer=initializer,space=8+FounderVault::INIT_SPACE,
        seeds=[b"founder-vault",collector.key().as_ref()],bump)]
    pub founder_vault: Account<'info, FounderVault>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct Governed<'info> {
    pub authority: Signer<'info>,
    #[account(mut,seeds=[b"collector",collector.genesis.as_ref()],bump=collector.bump)]
    pub collector: Account<'info, Collector>,
}

#[derive(Accounts)]
pub struct CreateCollection<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,
    #[account(mut,seeds=[b"collector",collector.genesis.as_ref()],bump=collector.bump)]
    pub collector: Account<'info, Collector>,
    /// CHECK: Canonical new collection PDA is initialized only by the official Core CPI.
    #[account(mut,seeds=[b"collection",collector.key().as_ref()],bump=collector.collection_bump,
        address=collector.collection)]
    pub collection: UncheckedAccount<'info>,
    /// CHECK: Official executable Core program only.
    #[account(address=mpl_core::ID,executable)]
    pub core_program: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct MintFounder<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    #[account(mut,seeds=[b"collector",collector.genesis.as_ref()],bump=collector.bump)]
    pub collector: Account<'info, Collector>,
    /// CHECK: Proof binds this original wallet; Core assigns initial NFT ownership to it.
    pub original_wallet: UncheckedAccount<'info>,
    /// CHECK: Exact authorized Core collection is required, not wallet-provided metadata.
    #[account(mut,address=collector.collection,owner=mpl_core::ID)]
    pub collection: UncheckedAccount<'info>,
    #[account(init,payer=payer,space=8+FounderRecord::INIT_SPACE,
        seeds=[b"founder",collector.key().as_ref(),original_wallet.key().as_ref()],bump)]
    pub founder_record: Account<'info, FounderRecord>,
    /// CHECK: Deterministic new Core asset PDA, initialized by the official Core CPI only.
    #[account(mut,seeds=[b"asset",collector.key().as_ref(),original_wallet.key().as_ref()],bump)]
    pub asset: UncheckedAccount<'info>,
    /// CHECK: Official executable Core program only.
    #[account(address=mpl_core::ID,executable)]
    pub core_program: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

/// Shared by settlement, policy changes and claims: no withdrawal can skip fee reconciliation.
#[derive(Accounts)]
pub struct RevenueSettlement<'info> {
    #[account(mut,seeds=[b"collector",collector.genesis.as_ref()],bump=collector.bump)]
    pub collector: Account<'info, Collector>,
    #[account(mut,seeds=[b"founder-vault",collector.key().as_ref()],bump=collector.founder_vault_bump,
        has_one=collector)]
    pub founder_vault: Account<'info, FounderVault>,
    /// CHECK: Immutable approved treasury destination; no instruction can replace it.
    #[account(mut,address=collector.treasury_receiver)]
    pub treasury_receiver: UncheckedAccount<'info>,
    /// CHECK: Exact staking vault pinned at init, validated again by record_rewards CPI.
    #[account(mut,address=collector.staking_receiver)]
    pub staking_reward_vault: UncheckedAccount<'info>,
    /// CHECK: Fixed staking config PDA; its program validates account ownership/state in CPI.
    #[account(mut,seeds=[b"staking",collector.genesis.as_ref()],bump,seeds::program=STAKING_PROGRAM)]
    pub staking_config: UncheckedAccount<'info>,
    /// CHECK: Staking program validates exact current-epoch PDA and catch-up before accounting.
    #[account(mut)]
    pub staking_epoch: UncheckedAccount<'info>,
    /// CHECK: Fixed official sibling program identity, no caller-selected CPI program.
    #[account(address=STAKING_PROGRAM,executable)]
    pub staking_program: UncheckedAccount<'info>,
}

#[derive(Accounts)]
pub struct ChangePolicy<'info> {
    pub authority: Signer<'info>,
    pub settlement: RevenueSettlement<'info>,
}

#[derive(Accounts)]
pub struct ClaimFounder<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    pub settlement: RevenueSettlement<'info>,
    #[account(mut,seeds=[b"founder",settlement.collector.key().as_ref(),founder_record.original_wallet.as_ref()],
        bump=founder_record.bump,constraint=founder_record.collector == settlement.collector.key() @ FounderError::InvalidAsset)]
    pub founder_record: Account<'info, FounderRecord>,
    /// CHECK: Exact entitlement asset, actual Core owner and collection parsed in handler.
    #[account(address=founder_record.asset,owner=mpl_core::ID)]
    pub asset: UncheckedAccount<'info>,
    /// CHECK: Exact authorized collection; Core program ownership independently enforced.
    #[account(address=settlement.collector.collection,owner=mpl_core::ID)]
    pub collection: UncheckedAccount<'info>,
}
