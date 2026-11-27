use anchor_lang::prelude::*;

#[error_code]
pub enum GpuError {
    #[msg("Arithmetic overflow or invalid fixed-point input")]
    Arithmetic,
    #[msg("The launch, reserve, mint or vault is not this release's")]
    Identity,
    #[msg("Signer is not a governor of this launch's reserve")]
    NotGovernor,
    #[msg("Rate outside the fixed bounds or more than one step from the current rate")]
    RateBounds,
    #[msg("Another rate proposal is still live, or the rate changed since this one was made")]
    RateConflict,
    #[msg("Rate proposal not approved, not yet due, or expired")]
    RateWindow,
    #[msg("Batch terms invalid or over the per-batch cap")]
    BatchTerms,
    #[msg("Batch not approved, not yet due, expired or already activated")]
    BatchWindow,
    #[msg("The rate changed since governors approved this batch")]
    BatchRateChanged,
    #[msg("This epoch's release cap would be exceeded")]
    EpochCap,
    #[msg("Claim proof does not match the batch")]
    Proof,
    #[msg("Batch is not claimable now")]
    ClaimWindow,
    #[msg("Batch can't be closed yet")]
    CloseWindow,
}
