use crate::math::u64_checked;
use crate::{CurveError, FeeSplit};

/// Treasury and staking divide the non-Founder protocol remainder at this scale.
pub const NONFOUNDER_WEIGHT_DENOMINATOR: u16 = 9_000;
/// Initial treasury weight: 65% of protocol receipts, or 65/90 of its remainder.
pub const INITIAL_TREASURY_WEIGHT: u16 = 6_500;

/// Prospective treasury/staking policy. Previously earned bucket amounts remain
/// with their original recipients; callers must persist them across policy epochs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProspectiveFeePolicy {
    /// Treasury numerator in the non-Founder remainder; staking receives the rest.
    pub treasury_weight: u16,
    /// Global cumulative non-Founder receipts when this policy became effective.
    /// Set this to `cumulative_nonfounder(current_total)` on each policy change.
    pub nonfounder_start: u64,
}

impl Default for ProspectiveFeePolicy {
    fn default() -> Self {
        Self {
            treasury_weight: INITIAL_TREASURY_WEIGHT,
            nonfounder_start: 0,
        }
    }
}

fn cumulative_protocol(total: u64) -> Result<u64, CurveError> {
    u64_checked(u128::from(total) * 100 / 125)
}

/// Global cumulative protocol receipts after the permanent 10% Founder share.
/// The input is lifetime assessed fees, never the current unforwarded balance.
pub fn cumulative_nonfounder(total: u64) -> Result<u64, CurveError> {
    let protocol = cumulative_protocol(total)?;
    Ok(protocol - protocol / 10)
}

/// Splits a lifetime-fee increment under one prospective policy epoch. The
/// interval must not cross a policy change. Founder and liquidity rounding stay
/// global, while treasury rounding starts at the immutable epoch origin.
/// This function cannot authorize policy changes, payouts or custody mutation.
pub fn split_for_policy(
    previous_total: u64,
    next_total: u64,
    policy: ProspectiveFeePolicy,
) -> Result<FeeSplit, CurveError> {
    if policy.treasury_weight > NONFOUNDER_WEIGHT_DENOMINATOR {
        return Err(CurveError::InvalidConfiguration);
    }
    if next_total < previous_total {
        return Err(CurveError::InvalidState);
    }
    let previous_protocol = cumulative_protocol(previous_total)?;
    let next_protocol = cumulative_protocol(next_total)?;
    let previous_founder = previous_protocol / 10;
    let next_founder = next_protocol / 10;
    let previous_nonfounder = previous_protocol - previous_founder;
    let next_nonfounder = next_protocol - next_founder;
    let previous_epoch = previous_nonfounder
        .checked_sub(policy.nonfounder_start)
        .ok_or(CurveError::InvalidState)?;
    let next_epoch = next_nonfounder
        .checked_sub(policy.nonfounder_start)
        .ok_or(CurveError::InvalidState)?;
    let treasury_at = |receipts: u64| {
        u64_checked(
            u128::from(receipts) * u128::from(policy.treasury_weight)
                / u128::from(NONFOUNDER_WEIGHT_DENOMINATOR),
        )
    };
    let treasury = treasury_at(next_epoch)?
        .checked_sub(treasury_at(previous_epoch)?)
        .ok_or(CurveError::InvalidState)?;
    let total = next_total - previous_total;
    let protocol = next_protocol - previous_protocol;
    let founder = next_founder - previous_founder;
    let staking = (next_nonfounder - previous_nonfounder)
        .checked_sub(treasury)
        .ok_or(CurveError::InvalidState)?;
    Ok(FeeSplit {
        total,
        protocol,
        lp: total - protocol,
        treasury,
        staking,
        founder,
    })
}
