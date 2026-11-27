use crate::{integrated_quote, migration_quote_limit, CurveError};

/// Immutable launch inputs. Every amount is an integer in its mint's base units.
/// Decimals describe those units; quote amounts must already be converted by the
/// caller. No USD conversion, final Mainnet economics or oracle is implied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CurveConfig {
    /// Original fixed mint supply, before any trades.
    pub original_supply: u64,
    /// Original token mint precision; at most 18 decimals are supported.
    pub token_decimals: u8,
    /// Quote mint precision; at most 18 decimals are supported.
    pub quote_decimals: u8,
    /// Starting fully diluted valuation, denominated in quote base units.
    pub starting_fdv_quote: u64,
    /// Floor of the analytically integrated capital at the sale cap.
    pub graduation_quote_target: u64,
    /// Explicit public-sale tokens within the combined 20% sale/LP allocation.
    pub sale_cap_tokens: u64,
}

/// Exact allocation from the original supply. The curve owns only sale/LP tokens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SupplyAllocation {
    /// Permanently excluded 70% community inventory.
    pub community_tokens: u64,
    /// Permanently excluded 10% team/operating inventory.
    pub team_tokens: u64,
    /// Combined 20% public-sale and reserved migration inventory.
    pub sale_and_lp_tokens: u64,
    /// Maximum tokens cumulatively outstanding through the curve.
    pub sale_cap_tokens: u64,
    /// Tokens reserved exclusively for a future verified migration.
    pub migration_tokens: u64,
}

impl CurveConfig {
    /// Validates exact allocations, positive monotonic slope and sufficient
    /// reserved LP inventory at terminal price. This proves no external custody.
    pub fn validate(&self) -> Result<SupplyAllocation, CurveError> {
        let allocation = self.allocations()?;
        let base_at_cap = u128::from(self.starting_fdv_quote)
            .checked_mul(u128::from(self.sale_cap_tokens))
            .ok_or(CurveError::Overflow)?
            / u128::from(self.original_supply);
        if base_at_cap >= u128::from(self.graduation_quote_target) {
            return Err(CurveError::InvalidConfiguration);
        }
        let terminal_capital = integrated_quote(self, 0, self.sale_cap_tokens)?.ceil_quote;
        if terminal_capital > migration_quote_limit(self)? {
            return Err(CurveError::InsufficientMigrationInventory);
        }
        Ok(allocation)
    }

    /// Computes exact 70/10/20 allocation without consulting curve state.
    pub fn allocations(&self) -> Result<SupplyAllocation, CurveError> {
        if self.original_supply == 0
            || self.token_decimals > 18
            || self.quote_decimals > 18
            || self.starting_fdv_quote == 0
            || self.graduation_quote_target == 0
        {
            return Err(CurveError::InvalidConfiguration);
        }
        if self.original_supply % 10 != 0 {
            return Err(CurveError::InexactSupplyAllocation);
        }
        let tenth = self.original_supply / 10;
        let sale_and_lp = tenth.checked_mul(2).ok_or(CurveError::Overflow)?;
        if self.sale_cap_tokens == 0 || self.sale_cap_tokens >= sale_and_lp {
            return Err(CurveError::InvalidConfiguration);
        }
        Ok(SupplyAllocation {
            community_tokens: tenth.checked_mul(7).ok_or(CurveError::Overflow)?,
            team_tokens: tenth,
            sale_and_lp_tokens: sale_and_lp,
            sale_cap_tokens: self.sale_cap_tokens,
            migration_tokens: sale_and_lp - self.sale_cap_tokens,
        })
    }
}
