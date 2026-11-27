use anchor_lang::prelude::*;
#[error_code]
pub enum StakingError {
    #[msg("Checked staking arithmetic or time failed")]
    Arithmetic,
    #[msg("Wrong or uninitialized account identity")]
    Identity,
    #[msg("Immutable classic six-decimal mint required")]
    InvalidMint,
    #[msg("Unauthorized bootstrap, collector or owner")]
    Unauthorized,
    #[msg("Production requires seven-day epochs; short epochs are fixture-only")]
    EpochDuration,
    #[msg("Checkpoint one historical epoch at a time before changing principal or recording fees")]
    CatchUp,
    #[msg("Epoch is not closed, ordered or mutable as required")]
    EpochState,
    #[msg("Principal amount is zero, exceeds ownership or is insolvent")]
    Principal,
    #[msg("Reward vault cannot cover all recorded obligations and rent")]
    Insolvent,
    #[msg("This epoch claim is not final or was already settled")]
    ClaimState,
}
