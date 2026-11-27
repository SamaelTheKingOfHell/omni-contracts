//! Founder rounding is global; adjustable staking rounding is per policy version.
use crate::{mul_div_floor, ArithmeticError};

/// The immutable founder portion is one tenth of gross realized receipts.
pub const FOUNDER_DENOMINATOR: u64 = 10;
/// Adjustable staking basis points are specified against gross revenue.
pub const CONFIGURABLE_BASIS_POINTS: u16 = 9_000;
/// Initial gross-revenue staking allocation:25%, leaving65% treasury and10% founder.
pub const DEFAULT_STAKING_BASIS_POINTS: u16 = 2_500;

/// Persisted arithmetic counters; the caller must bind them to verified on-chain accounts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeeSnapshot {
    pub gross_received: u64,
    pub founder_allocated: u64,
    pub staking_allocated: u64,
    pub treasury_allocated: u64,
    pub configuration_version: u64,
    pub staking_basis_points: u16,
    pub version_non_founder_received: u64,
    pub version_staking_allocated: u64,
}

/// The allocation delta caused by one confirmed receipt, not an ownership proof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeeAllocation {
    pub gross: u64,
    pub founders: u64,
    pub staking: u64,
    pub treasury: u64,
    pub configuration_version: u64,
}

/// Validated cumulative counters; all fallible calculations precede mutation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RevenueAccumulator {
    state: FeeSnapshot,
}

impl RevenueAccumulator {
    /// Creates empty accounting for an already-authorized policy version.
    pub fn new(version: u64, staking_basis_points: u16) -> Result<Self, ArithmeticError> {
        Self::from_snapshot(FeeSnapshot {
            gross_received: 0,
            founder_allocated: 0,
            staking_allocated: 0,
            treasury_allocated: 0,
            configuration_version: version,
            staking_basis_points,
            version_non_founder_received: 0,
            version_staking_allocated: 0,
        })
    }

    /// Restores persisted counters only when cumulative accounting invariants hold.
    pub fn from_snapshot(state: FeeSnapshot) -> Result<Self, ArithmeticError> {
        validate_basis_points(state.staking_basis_points)?;
        let founder_target = state.gross_received / FOUNDER_DENOMINATOR;
        let allocated = u128::from(state.founder_allocated)
            + u128::from(state.staking_allocated)
            + u128::from(state.treasury_allocated);
        let version_staking = mul_div_floor(
            state.version_non_founder_received,
            u64::from(state.staking_basis_points),
            u64::from(CONFIGURABLE_BASIS_POINTS),
        )?;
        let version_treasury = state
            .version_non_founder_received
            .checked_sub(state.version_staking_allocated);
        if state.founder_allocated != founder_target
            || allocated != u128::from(state.gross_received)
            || state.version_non_founder_received > state.gross_received - founder_target
            || state.version_staking_allocated != version_staking
            || state.version_staking_allocated > state.staking_allocated
            || version_treasury.is_none()
            || version_treasury.unwrap_or(u64::MAX) > state.treasury_allocated
        {
            return Err(ArithmeticError::InvalidSnapshot);
        }
        Ok(Self { state })
    }

    /// Returns counters for persistence; editing a copy cannot mutate this accumulator.
    pub fn snapshot(&self) -> FeeSnapshot {
        self.state
    }

    /// Allocates an actual verified gross receipt; failed calls preserve every counter.
    pub fn record_receipt(&mut self, gross: u64) -> Result<FeeAllocation, ArithmeticError> {
        let current = self.state;
        let gross_received = current
            .gross_received
            .checked_add(gross)
            .ok_or(ArithmeticError::Overflow)?;
        let founder_allocated = gross_received / FOUNDER_DENOMINATOR;
        let founders = founder_allocated
            .checked_sub(current.founder_allocated)
            .ok_or(ArithmeticError::InvalidSnapshot)?;
        let non_founders = gross
            .checked_sub(founders)
            .ok_or(ArithmeticError::InvalidSnapshot)?;
        let version_non_founder_received = current
            .version_non_founder_received
            .checked_add(non_founders)
            .ok_or(ArithmeticError::Overflow)?;
        let version_staking_allocated = mul_div_floor(
            version_non_founder_received,
            u64::from(current.staking_basis_points),
            u64::from(CONFIGURABLE_BASIS_POINTS),
        )?;
        let staking = version_staking_allocated
            .checked_sub(current.version_staking_allocated)
            .ok_or(ArithmeticError::InvalidSnapshot)?;
        let treasury = non_founders
            .checked_sub(staking)
            .ok_or(ArithmeticError::InvalidSnapshot)?;
        let staking_allocated = current
            .staking_allocated
            .checked_add(staking)
            .ok_or(ArithmeticError::Overflow)?;
        let treasury_allocated = current
            .treasury_allocated
            .checked_add(treasury)
            .ok_or(ArithmeticError::Overflow)?;
        self.state = FeeSnapshot {
            gross_received,
            founder_allocated,
            staking_allocated,
            treasury_allocated,
            version_non_founder_received,
            version_staking_allocated,
            ..current
        };
        Ok(FeeAllocation {
            gross,
            founders,
            staking,
            treasury,
            configuration_version: current.configuration_version,
        })
    }

    /// Applies an already-approved prospective policy; historical allocations remain sealed.
    pub fn change_config(
        &mut self,
        version: u64,
        staking_basis_points: u16,
    ) -> Result<(), ArithmeticError> {
        validate_basis_points(staking_basis_points)?;
        if version <= self.state.configuration_version {
            return Err(ArithmeticError::InvalidConfigurationVersion);
        }
        self.state.configuration_version = version;
        self.state.staking_basis_points = staking_basis_points;
        self.state.version_non_founder_received = 0;
        self.state.version_staking_allocated = 0;
        Ok(())
    }
}

fn validate_basis_points(basis_points: u16) -> Result<(), ArithmeticError> {
    if basis_points > CONFIGURABLE_BASIS_POINTS {
        return Err(ArithmeticError::InvalidStakingBasisPoints);
    }
    Ok(())
}
