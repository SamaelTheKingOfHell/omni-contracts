//! A graduation forced before the sale cap pairs the reserve at the current marginal price.
use omni_curve_core::{integrated_quote, migration_tokens_at, required_migration_tokens, CurveConfig};

const OMNI: u64 = 1_000_000;
fn config() -> CurveConfig {
    CurveConfig { original_supply: 1_000_000_000 * OMNI, token_decimals: 6, quote_decimals: 6,
        starting_fdv_quote: 10_000_000_000, graduation_quote_target: 5_000_000_000, sale_cap_tokens: 100_000_000 * OMNI }
}

#[test]
fn at_the_sale_cap_it_matches_the_normal_graduation() {
    let c = config();
    for quote in [1, 777, 5_000_000_000, 5_000_000_123] {
        assert_eq!(migration_tokens_at(&c, c.sale_cap_tokens, quote), required_migration_tokens(&c, quote));
    }
}

#[test]
fn the_pool_price_equals_the_curve_price_and_never_pairs_more_than_was_sold() {
    let c = config();
    for sold in [OMNI, 10_000_000 * OMNI, 50_000_000 * OMNI, 73_456_789 * OMNI + 17, c.sale_cap_tokens - OMNI] {
        let reserve = integrated_quote(&c, 0, sold).unwrap().floor_quote;
        let tokens = migration_tokens_at(&c, sold, reserve).unwrap();
        // The reserve was raised below the marginal price, so it pairs no more tokens than were sold.
        assert!(tokens <= sold, "sold {sold} tokens {tokens}");
        // The pool's opening price is the curve's marginal price at `sold`: the cost of a small step centred on it.
        let step = (100_000 * OMNI).min(sold).min(c.sale_cap_tokens - sold) & !1;
        let curve = integrated_quote(&c, sold - step / 2, step).unwrap().ceil_quote;
        let pool = (u128::from(reserve) * u128::from(step) / u128::from(tokens)) as u64;
        assert!(pool.abs_diff(curve) * 10_000 <= curve.max(10_000), "sold {sold}: pool {pool} curve {curve}");
    }
}

#[test]
fn a_higher_point_on_the_curve_means_a_higher_price() {
    let c = config();
    let quote = 1_000_000_000;
    let low = migration_tokens_at(&c, 10_000_000 * OMNI, quote).unwrap();
    let high = migration_tokens_at(&c, 90_000_000 * OMNI, quote).unwrap();
    assert!(high < low);
    assert!(migration_tokens_at(&c, c.sale_cap_tokens + 1, quote).is_err());
}
