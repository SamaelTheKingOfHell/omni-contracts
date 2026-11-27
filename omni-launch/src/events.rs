use anchor_lang::prelude::*;

#[event]
pub struct LaunchInitialized {
    pub launch: Pubkey,
    pub mint: Pubkey,
    pub quote_mint: Pubkey,
    pub original_supply: u64,
    pub community_tokens: u64,
    pub team_tokens: u64,
    pub sale_and_liquidity_tokens: u64,
    pub sale_cap_tokens: u64,
    pub starting_fdv_quote: u64,
    pub graduation_net_quote: u64,
}

#[event]
pub struct CurveSwap {
    pub launch: Pubkey,
    pub trader: Pubkey,
    pub mint: Pubkey,
    pub quote_mint: Pubkey,
    pub is_buy: bool,
    pub token_amount: u64,
    pub gross_quote: u64,
    pub net_quote: u64,
    pub total_fee: u64,
    pub protocol_fee: u64,
    pub founder_fee: u64,
    pub staking_fee: u64,
    pub treasury_fee: u64,
    pub lp_fee: u64,
    pub sold_tokens: u64,
    pub capital_quote: u64,
    pub slot: u64,
}

#[event]
pub struct LaunchGraduated {
    pub launch: Pubkey,
    pub mint: Pubkey,
    pub quote_mint: Pubkey,
    pub pool_base_vault: Pubkey,
    pub pool_quote_vault: Pubkey,
    pub initial_base: u64,
    pub initial_quote: u64,
    pub slot: u64,
    pub last_curve_swap_sequence: u64,
    /// Version 2: OMNI burned from the base vault at graduation.
    pub burned_surplus: u64,
}

#[event]
pub struct PoolSwapEvent {
    pub launch: Pubkey,
    pub trader: Pubkey,
    pub is_buy: bool,
    pub token_amount: u64,
    pub gross_quote: u64,
    pub wallet_quote: u64,
    pub protocol_fee: u64,
    pub lp_fee: u64,
    pub founder_fee: u64,
    pub base_reserves: u64,
    pub quote_reserves: u64,
    pub sequence: u64,
    pub slot: u64,
}
