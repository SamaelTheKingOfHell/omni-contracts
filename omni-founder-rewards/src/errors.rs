use anchor_lang::prelude::*;

/// All failures abort the entire instruction, including any prior CPI or accounting mutation.
#[error_code]
pub enum FounderError {
    #[msg("Unauthorized fixed-signers approval")]
    Unauthorized,
    #[msg("Invalid unique governance or threshold")]
    InvalidGovernance,
    #[msg("Invalid campaign, funding deadline, receiver or metadata")]
    InvalidConfiguration,
    #[msg("Funding window has not ended")]
    FundingNotEnded,
    #[msg("Founding snapshot already set or registry sealed")]
    FoundingClosed,
    #[msg("Founding snapshot or collection is unavailable")]
    FoundingNotReady,
    #[msg("Invalid domain-separated founding proof")]
    InvalidProof,
    #[msg("Invalid fixed contribution or exact registry totals")]
    InvalidWeight,
    #[msg("Core asset owner, identity or authorized collection mismatch")]
    InvalidAsset,
    #[msg("Arithmetic accounting failed")]
    Arithmetic,
    #[msg("Vault is insolvent or rent would be spent")]
    Insolvent,
    #[msg("Only the verified deployment authority may initialize")]
    InvalidInitializer,
}
