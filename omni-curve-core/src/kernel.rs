use crate::math::{mul_ratio, sum_rounded, u64_checked};
use crate::{CurveConfig, CurveError};

/// Exact interval integral rounded in both directions, in quote base units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntegralQuote {
    /// Conservative gross sell proceeds.
    pub floor_quote: u64,
    /// Conservative buy capital requirement.
    pub ceil_quote: u64,
}

fn quadratic_budget(config: &CurveConfig) -> Result<u64, CurveError> {
    config.allocations()?;
    let base = u128::from(config.starting_fdv_quote)
        .checked_mul(u128::from(config.sale_cap_tokens))
        .ok_or(CurveError::Overflow)?
        / u128::from(config.original_supply);
    let base = u64_checked(base)?;
    config
        .graduation_quote_target
        .checked_sub(base)
        .filter(|budget| *budget != 0)
        .ok_or(CurveError::InvalidConfiguration)
}

/// Integrates p(x)=F/T + 2*B*x/L² exactly over [sold,sold+amount],
/// where B=Q-floor(F*L/T). All tokens, quote and limits use base units.
/// The unrounded price is strictly positive and strictly increasing.
pub fn integrated_quote(
    config: &CurveConfig,
    sold: u64,
    amount: u64,
) -> Result<IntegralQuote, CurveError> {
    let budget = quadratic_budget(config)?;
    let end = sold.checked_add(amount).ok_or(CurveError::Overflow)?;
    if end > config.sale_cap_tokens {
        return Err(CurveError::InsufficientSaleInventory);
    }
    let linear_numerator = u128::from(config.starting_fdv_quote)
        .checked_mul(u128::from(amount))
        .ok_or(CurveError::Overflow)?;
    let total = u128::from(config.original_supply);
    let linear = (linear_numerator / total, linear_numerator % total);
    let cap = u128::from(config.sale_cap_tokens);
    let square_cap = cap.checked_mul(cap).ok_or(CurveError::Overflow)?;
    let end = u128::from(end);
    let start = u128::from(sold);
    let square_interval = end
        .checked_mul(end)
        .and_then(|end_square| {
            start
                .checked_mul(start)
                .and_then(|s| end_square.checked_sub(s))
        })
        .ok_or(CurveError::Overflow)?;
    let quadratic = mul_ratio(budget, square_interval, square_cap)?;
    let (floor_quote, ceil_quote) = sum_rounded(linear, total, quadratic, square_cap)?;
    Ok(IntegralQuote {
        floor_quote,
        ceil_quote,
    })
}

// Terminal quote/token-base-unit price as an exact positive rational.
fn terminal_price(config: &CurveConfig) -> Result<(u128, u128), CurveError> {
    let budget = quadratic_budget(config)?;
    let cap = u128::from(config.sale_cap_tokens);
    let total = u128::from(config.original_supply);
    let square_cap = cap.checked_mul(cap).ok_or(CurveError::Overflow)?;
    // p(L)=F/T + 2B/L; cancel one L before multiplication.
    let linear = u128::from(config.starting_fdv_quote)
        .checked_mul(cap)
        .ok_or(CurveError::Overflow)?;
    let quadratic = u128::from(budget)
        .checked_mul(total)
        .and_then(|value| value.checked_mul(2))
        .ok_or(CurveError::Overflow)?;
    let numerator = linear.checked_add(quadratic).ok_or(CurveError::Overflow)?;
    let denominator = total.checked_mul(cap).ok_or(CurveError::Overflow)?;
    // Keep the same representational boundary as the integral explicitly checked.
    if square_cap == 0 || numerator == 0 {
        return Err(CurveError::InvalidConfiguration);
    }
    Ok((numerator, denominator))
}

/// Ceil tokens required to pair all supplied quote capital at terminal curve
/// price. This returns an arithmetic requirement, never migration authorization.
pub fn required_migration_tokens(
    config: &CurveConfig,
    quote_capital: u64,
) -> Result<u64, CurveError> {
    let (price_numerator, price_denominator) = terminal_price(config)?;
    let (floor, remainder) = mul_ratio(quote_capital, price_denominator, price_numerator)?;
    u64_checked(
        floor
            .checked_add(u128::from(remainder != 0))
            .ok_or(CurveError::Overflow)?,
    )
}

/// Maximum actual quote capital that reserved migration tokens can pair at the
/// terminal price. Curve capital cannot exceed this finite, configured bound.
pub fn migration_quote_limit(config: &CurveConfig) -> Result<u64, CurveError> {
    let allocation = config.allocations()?;
    let (numerator, denominator) = terminal_price(config)?;
    let (limit, _) = mul_ratio(allocation.migration_tokens, numerator, denominator)?;
    u64_checked(limit)
}

/// Ceil tokens that pair `quote_capital` at the marginal curve price after `sold`
/// tokens, for a graduation forced before the sale cap. Written over T*L,
/// p(x) = (F*L + floor(2*B*T*x/L)) / (T*L); at the cap the price is exactly the
/// terminal price, so this equals `required_migration_tokens` there.
pub fn migration_tokens_at(
    config: &CurveConfig,
    sold: u64,
    quote_capital: u64,
) -> Result<u64, CurveError> {
    if sold > config.sale_cap_tokens {
        return Err(CurveError::InsufficientSaleInventory);
    }
    let budget = quadratic_budget(config)?;
    let cap = u128::from(config.sale_cap_tokens);
    let total = u128::from(config.original_supply);
    let slope = u128::from(budget)
        .checked_mul(total)
        .and_then(|value| value.checked_mul(2))
        .ok_or(CurveError::Overflow)?;
    let (quadratic, _) = mul_ratio(sold, slope, cap)?;
    let numerator = u128::from(config.starting_fdv_quote)
        .checked_mul(cap)
        .and_then(|linear| linear.checked_add(quadratic))
        .ok_or(CurveError::Overflow)?;
    let denominator = total.checked_mul(cap).ok_or(CurveError::Overflow)?;
    let (floor, remainder) = mul_ratio(quote_capital, denominator, numerator)?;
    u64_checked(
        floor
            .checked_add(u128::from(remainder != 0))
            .ok_or(CurveError::Overflow)?,
    )
}
