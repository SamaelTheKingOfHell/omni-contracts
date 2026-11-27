use crate::math::{ceil_div, u64_checked};
use crate::CurveError;

/// Total trade fee, assessed on gross quote input/output, in basis points.
pub const TOTAL_FEE_BPS: u64 = 125;
const BASIS_POINTS: u64 = 10_000;

/// Cumulative fee escrow liability. Persist atomically with trade state. A fresh
/// ledger per trade would systematically starve recipients of rounding dust.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FeeLedger {
    /// All previously assessed trade fees; excludes curve capital and donations.
    pub total_fees_quote: u64,
}

/// Exact delta of cumulative fee entitlements, in quote base units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FeeSplit {
    /// Full fee increment; equal to protocol + LP increments.
    pub total: u64,
    /// Protocol increment, allocated at cumulative 100/125 of assessed fees.
    pub protocol: u64,
    /// LP increment, the full remaining 25/125 of cumulative assessed fees.
    pub lp: u64,
    /// Treasury increment; the legacy ledger uses floor 65/90 of nonfounder fees.
    pub treasury: u64,
    /// Staking increment, protocol residual after treasury and founder shares.
    pub staking: u64,
    /// Immutable founder increment, cumulative floor 10% of protocol receipts.
    pub founder: u64,
}

/// Ceil 1.25% of gross quote volume. Zero volume assesses zero fees.
pub fn fee_from_gross(gross_quote: u64) -> Result<u64, CurveError> {
    let numerator = u128::from(gross_quote)
        .checked_mul(u128::from(TOTAL_FEE_BPS))
        .ok_or(CurveError::Overflow)?;
    u64_checked(ceil_div(numerator, u128::from(BASIS_POINTS))?)
}

fn cumulative(total: u64) -> Result<FeeSplit, CurveError> {
    let protocol = u64_checked(u128::from(total) * 100 / 125)?;
    let founder = protocol / 10;
    let nonfounder = protocol - founder;
    let treasury = u64_checked(u128::from(nonfounder) * 65 / 90)?;
    Ok(FeeSplit {
        total,
        protocol,
        lp: total - protocol,
        treasury,
        staking: protocol - treasury - founder,
        founder,
    })
}

impl FeeLedger {
    /// Calculates a conserved cumulative split and the next ledger. The founder
    /// share has no setter, policy version or administrative override.
    pub fn accrue(&self, fee_quote: u64) -> Result<(FeeSplit, Self), CurveError> {
        let next_total = self
            .total_fees_quote
            .checked_add(fee_quote)
            .ok_or(CurveError::Overflow)?;
        let previous = cumulative(self.total_fees_quote)?;
        let next = cumulative(next_total)?;
        // Split hierarchical remainders, not independent floors: each cumulative
        // entitlement is monotone and every new fee unit has exactly one owner.
        let delta = FeeSplit {
            total: fee_quote,
            protocol: next
                .protocol
                .checked_sub(previous.protocol)
                .ok_or(CurveError::InvalidState)?,
            lp: next
                .lp
                .checked_sub(previous.lp)
                .ok_or(CurveError::InvalidState)?,
            treasury: next
                .treasury
                .checked_sub(previous.treasury)
                .ok_or(CurveError::InvalidState)?,
            staking: next
                .staking
                .checked_sub(previous.staking)
                .ok_or(CurveError::InvalidState)?,
            founder: next
                .founder
                .checked_sub(previous.founder)
                .ok_or(CurveError::InvalidState)?,
        };
        Ok((
            delta,
            Self {
                total_fees_quote: next_total,
            },
        ))
    }
}

pub(crate) fn gross_for_capital(capital: u64) -> Result<u64, CurveError> {
    let numerator = u128::from(capital)
        .checked_mul(u128::from(BASIS_POINTS))
        .ok_or(CurveError::Overflow)?;
    let gross = u64_checked(ceil_div(
        numerator,
        u128::from(BASIS_POINTS - TOTAL_FEE_BPS),
    )?)?;
    if gross.checked_sub(fee_from_gross(gross)?) != Some(capital) {
        return Err(CurveError::InvalidState);
    }
    Ok(gross)
}
