//! Every economic bound is code, so the code hash the launch's GPU activation approves also approves these
//! (design review finding 2). Only timing differs in the Devnet rehearsal build, which has its own code hash.

#[cfg(not(any(feature = "devnet-rehearsal", feature = "production")))]
compile_error!("choose a build: --features devnet-rehearsal or --features production");
#[cfg(all(feature = "devnet-rehearsal", feature = "production"))]
compile_error!("devnet-rehearsal and production are exclusive");

/// The rate D starts here: about 3.25 OMNI per work unit at the start of the 325M reserve.
pub const D_START: u64 = 100_000_000;
/// The rate can never leave these bounds (about 13 to 0.81 OMNI per unit at the start).
pub const D_MIN: u64 = 25_000_000;
pub const D_MAX: u64 = 400_000_000;
/// One change at most doubles or halves the rate.
pub const MAX_STEP: u64 = 2;
/// A batch may hold at most D / 100 units, so it commits at most about 1% of what is available.
pub const BATCH_UNITS_DIVISOR: u64 = 100;
/// Within one epoch, commitments total at most 5% of what was available at the epoch's start.
pub const EPOCH_CAP_PERCENT: u128 = 5;
pub const MAX_LEAVES: u32 = 1024;

#[cfg(feature = "production")]
pub const RATE_NOTICE_SECONDS: i64 = 7 * 24 * 3600;
#[cfg(feature = "production")]
pub const EPOCH_SECONDS: i64 = 30 * 24 * 3600;
#[cfg(feature = "production")]
pub const CLAIM_WINDOW_SECONDS: i64 = 365 * 24 * 3600;

#[cfg(feature = "devnet-rehearsal")]
pub const RATE_NOTICE_SECONDS: i64 = 60;
#[cfg(feature = "devnet-rehearsal")]
pub const EPOCH_SECONDS: i64 = 3600;
#[cfg(feature = "devnet-rehearsal")]
pub const CLAIM_WINDOW_SECONDS: i64 = 7 * 24 * 3600;

/// Time an approved rate proposal stays activatable after its notice ends.
pub const RATE_ACTIVATION_WINDOW_SECONDS: i64 = 7 * 24 * 3600;
