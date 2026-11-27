use anchor_lang::prelude::*;

#[error_code]
pub enum QuoteError {
    #[msg("The final graduation holdings snapshot must be committed before new staking opens")]
    SnapshotRequired,
    #[msg("Invalid source launch identity or layout")]
    InvalidSource,
    #[msg("Unauthorized source or governance signer")]
    Unauthorized,
    #[msg("Invalid immutable configuration")]
    InvalidConfiguration,
    #[msg("Arithmetic bounds exceeded")]
    Arithmetic,
    #[msg("Reward custody is below its accounted obligation")]
    Insolvent,
    #[msg("Forward source fees before changing stake weight")]
    SourceNotSynchronized,
    #[msg("Invalid principal or reward amount")]
    InvalidAmount,
    #[msg("Principal cooldown is still active")]
    Cooldown,
    #[msg("Founder issuance is not ready or is already closed")]
    FoundingClosed,
    #[msg("Invalid graduation snapshot or holdings weight")]
    InvalidSnapshot,
    #[msg("Invalid or expired governance proposal")]
    InvalidProposal,
    #[msg("Invalid immutable holdings proof")]
    InvalidProof,
    #[msg("No new reward is available")]
    NothingToClaim,
}
