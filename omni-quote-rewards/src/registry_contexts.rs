use crate::{errors::QuoteError,state::*};
use anchor_lang::prelude::*;
use anchor_spl::token::{Mint,Token,TokenAccount};
use omni_treasury_reserve::config::ReserveConfig;

#[derive(Accounts)]
#[instruction(terms:RootTerms)]
pub struct ProposeRoot<'info> {
    #[account(mut)]
    pub proposer:Signer<'info>,
    #[account(mut,seeds=[b"quote-rewards",config.launch.as_ref()],bump=config.bump)]
    pub config:Account<'info,QuoteConfig>,
    #[account(address=config.governance)]
    pub governance:Account<'info,ReserveConfig>,
    /// CHECK: Actual fixed source and exact graduation state are checked in handler.
    #[account(address=config.launch,owner=config.source_program)]
    pub launch:UncheckedAccount<'info>,
    #[account(init,payer=proposer,space=8+RootProposal::INIT_SPACE,
        seeds=[b"founder-root",config.key().as_ref(),&terms.nonce.to_le_bytes()],bump)]
    pub proposal:Account<'info,RootProposal>,
    pub system_program:Program<'info,System>,
}

#[derive(Accounts)]
pub struct ApproveRoot<'info> {
    pub approver:Signer<'info>,
    #[account(seeds=[b"quote-rewards",config.launch.as_ref()],bump=config.bump)]
    pub config:Account<'info,QuoteConfig>,
    #[account(address=config.governance)]
    pub governance:Account<'info,ReserveConfig>,
    #[account(mut,has_one=config,
        seeds=[b"founder-root",config.key().as_ref(),&proposal.terms.nonce.to_le_bytes()],bump=proposal.bump)]
    pub proposal:Account<'info,RootProposal>,
}

#[derive(Accounts)]
pub struct ActivateRoot<'info> {
    #[account(mut,seeds=[b"quote-rewards",config.launch.as_ref()],bump=config.bump)]
    pub config:Account<'info,QuoteConfig>,
    #[account(address=config.governance)]
    pub governance:Account<'info,ReserveConfig>,
    /// CHECK: Actual fixed source and exact graduation cutoff are checked again at activation.
    #[account(address=config.launch,owner=config.source_program)]
    pub launch:UncheckedAccount<'info>,
    #[account(mut,has_one=config,
        seeds=[b"founder-root",config.key().as_ref(),&proposal.terms.nonce.to_le_bytes()],bump=proposal.bump)]
    pub proposal:Account<'info,RootProposal>,
}

#[derive(Accounts)]
pub struct CreateCollection<'info> {
    #[account(mut)]
    pub payer:Signer<'info>,
    #[account(mut,seeds=[b"quote-rewards",config.launch.as_ref()],bump=config.bump)]
    pub config:Account<'info,QuoteConfig>,
    /// CHECK: Canonical collection PDA is initialized by official Core CPI only.
    #[account(mut,seeds=[b"collection",config.key().as_ref()],bump=config.collection_bump,address=config.collection)]
    pub collection:UncheckedAccount<'info>,
    /// CHECK: Official Core executable only.
    #[account(address=mpl_core::ID,executable)]
    pub core_program:UncheckedAccount<'info>,
    pub system_program:Program<'info,System>,
}

#[derive(Accounts)]
pub struct MintFounder<'info> {
    #[account(mut)]
    pub payer:Signer<'info>,
    #[account(mut,seeds=[b"quote-rewards",config.launch.as_ref()],bump=config.bump)]
    pub config:Account<'info,QuoteConfig>,
    /// CHECK: Holdings proof fixes original ownership; no administrative recipient override exists.
    pub original_wallet:UncheckedAccount<'info>,
    /// CHECK: The canonical immutable official Core collection is parsed by the handler.
    #[account(mut,address=config.collection,owner=mpl_core::ID)]
    pub collection:UncheckedAccount<'info>,
    #[account(init,payer=payer,space=8+FounderRecord::INIT_SPACE,
        seeds=[b"founder",config.key().as_ref(),original_wallet.key().as_ref()],bump)]
    pub founder_record:Account<'info,FounderRecord>,
    /// CHECK: New canonical Core asset PDA is initialized through official Core CPI only.
    #[account(mut,seeds=[b"asset",config.key().as_ref(),original_wallet.key().as_ref()],bump)]
    pub asset:UncheckedAccount<'info>,
    /// CHECK: Official Core executable only.
    #[account(address=mpl_core::ID,executable)]
    pub core_program:UncheckedAccount<'info>,
    pub system_program:Program<'info,System>,
}

#[derive(Accounts)]
pub struct SealFounders<'info> {
    #[account(mut,seeds=[b"quote-rewards",config.launch.as_ref()],bump=config.bump)]
    pub config:Account<'info,QuoteConfig>,
}

#[derive(Accounts)]
pub struct ClaimFounder<'info> {
    pub owner:Signer<'info>,
    #[account(mut,seeds=[b"quote-rewards",config.launch.as_ref()],bump=config.bump)]
    pub config:Account<'info,QuoteConfig>,
    #[account(mut,has_one=config,
        seeds=[b"founder",config.key().as_ref(),founder_record.original_wallet.as_ref()],bump=founder_record.bump)]
    pub founder_record:Account<'info,FounderRecord>,
    /// CHECK: Exact asset/current owner/immutable metadata and collection are parsed in handler.
    #[account(address=founder_record.asset,owner=mpl_core::ID)]
    pub asset:UncheckedAccount<'info>,
    /// CHECK: Canonical official Core collection is parsed in handler.
    #[account(address=config.collection,owner=mpl_core::ID)]
    pub collection:UncheckedAccount<'info>,
    #[account(address=config.quote_mint)]
    pub quote_mint:Account<'info,Mint>,
    #[account(mut,address=config.founder_vault,token::mint=quote_mint,token::authority=config)]
    pub founder_vault:Account<'info,TokenAccount>,
    #[account(mut,associated_token::mint=quote_mint,associated_token::authority=owner,
        constraint=owner_quote.key()!=founder_vault.key() @ QuoteError::InvalidConfiguration)]
    pub owner_quote:Account<'info,TokenAccount>,
    pub token_program:Program<'info,Token>,
}
