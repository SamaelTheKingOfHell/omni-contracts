use anchor_lang::prelude::*;

#[error_code]
pub enum ReserveError {
    #[msg("An immutable classic six-decimal mint is required")]
    InvalidMint,
    #[msg("Unique nonzero signers and a threshold of at least two are required")]
    InvalidGovernance,
    #[msg("The signer is not authorized for this treasury reserve")]
    Unauthorized,
    #[msg("Campaign terms, destination or time window are invalid")]
    InvalidTerms,
    #[msg("The campaign nonce is stale")]
    StaleNonce,
    #[msg("Checked arithmetic failed")]
    ArithmeticOverflow,
    #[msg("This campaign is not pending approval")]
    NotPending,
    #[msg("This campaign is not approved")]
    NotApproved,
    #[msg("There is insufficient unreserved treasury balance")]
    InsufficientReserve,
    #[msg("The treasury cannot cover all approved obligations")]
    Insolvent,
    #[msg("The campaign approval is too early or expired")]
    InvalidExecutionTime,
    #[msg("The campaign has not expired or is already terminal")]
    NotExpirable,
}
