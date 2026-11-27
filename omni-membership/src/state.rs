use anchor_lang::prelude::*;

#[account]
#[derive(InitSpace)]
pub struct Config {
    pub admin: Pubkey,
    pub mint: Pubkey,
    pub amounts: [u64; 3],
    pub cooldown_seconds: u64,
    pub version: u64,
}

#[account]
#[derive(InitSpace)]
pub struct Position {
    pub config: Pubkey,
    pub owner: Pubkey,
    pub mint: Pubkey,
    pub account_hash: [u8; 32],
    pub tier: u8,
    pub amount: u64,
    pub config_version: u64,
    pub cooldown_seconds: u64,
    pub unlock_requested_at: i64,
    pub withdraw_available_at: i64,
}

pub fn validate_terms(amounts: [u64; 3], cooldown_seconds: u64) -> Result<()> {
    require!(amounts[0] > 0 && amounts[0] < amounts[1] && amounts[1] < amounts[2], MembershipError::InvalidTerms);
    require!((1..=30 * 24 * 60 * 60).contains(&cooldown_seconds), MembershipError::InvalidTerms);
    Ok(())
}

#[error_code]
pub enum MembershipError {
    #[msg("Invalid test membership terms")]
    InvalidTerms,
    #[msg("Membership quote changed; request a new quote")]
    StaleQuote,
    #[msg("Invalid app account binding hash")]
    InvalidAccountHash,
    #[msg("Standard immutable six-decimal mint required")]
    InvalidMint,
    #[msg("Unlock must be requested and its cooldown completed")]
    CooldownPending,
    #[msg("Arithmetic overflow")]
    ArithmeticOverflow,
}
