use omni_curve_core::*;

fn config() -> CurveConfig {
    CurveConfig {
        original_supply: 1_000_000_000_000_000,
        token_decimals: 6,
        quote_decimals: 6,
        starting_fdv_quote: 10_000_000_000,
        graduation_quote_target: 5_000_000_000,
        sale_cap_tokens: 120_000_000_000_000,
    }
}

#[test]
fn original_inventory_is_exact_and_endpoint_never_consumes_the_protected_eighty() {
    let c = config();
    let allocation = c.validate().unwrap();
    assert_eq!(allocation.community_tokens, c.original_supply * 7 / 10);
    assert_eq!(allocation.team_tokens, c.original_supply / 10);
    assert_eq!(allocation.sale_and_lp_tokens, c.original_supply / 5);
    let q = quote_buy(&c, &CurveState::default(), &FeeLedger::default(), u64::MAX).unwrap();
    assert_eq!(q.tokens_out, c.sale_cap_tokens);
    assert!(q.quote_refund > 0);
    assert_eq!(q.next_state.real_quote_reserves, c.graduation_quote_target);
    assert!(required_migration_tokens(&c, q.capital_quote).unwrap() <= allocation.migration_tokens);
    assert!(quote_buy(&c, &q.next_state, &q.next_fee_ledger, 1_000_000).is_err());
}

#[test]
fn exact_integral_matches_an_independent_single_fraction_oracle() {
    let c = CurveConfig {
        original_supply: 10_000,
        token_decimals: 0,
        quote_decimals: 0,
        starting_fdv_quote: 10_000,
        graduation_quote_target: 5_000,
        sale_cap_tokens: 1_200,
    };
    for sold in (0..=1_000_u64).step_by(37) {
        for amount in [0, 1, 7, 89, 199] {
            let n = u128::from(amount);
            let x = u128::from(sold);
            let denominator = 10_000_u128 * 1_200 * 1_200;
            let numerator =
                10_000 * n * 1_200 * 1_200 + 3_800 * ((x + n) * (x + n) - x * x) * 10_000;
            let q = integrated_quote(&c, sold, amount).unwrap();
            assert_eq!(u128::from(q.floor_quote), numerator / denominator);
            assert_eq!(
                u128::from(q.ceil_quote),
                numerator / denominator + u128::from(numerator % denominator != 0)
            );
        }
    }
}

#[test]
fn cumulative_micro_fees_are_conserved_monotone_and_do_not_starve_founders() {
    let mut ledger = FeeLedger::default();
    let mut buckets = [0_u64; 5];
    for _ in 0..12_500 {
        let (f, next) = ledger.accrue(1).unwrap();
        assert_eq!(f.total, f.protocol + f.lp);
        assert_eq!(f.protocol, f.founder + f.treasury + f.staking);
        for (bucket, delta) in buckets
            .iter_mut()
            .zip([f.protocol, f.lp, f.founder, f.treasury, f.staking])
        {
            *bucket += delta;
        }
        ledger = next;
    }
    let (bulk, _) = FeeLedger::default().accrue(12_500).unwrap();
    assert_eq!(buckets, [10_000, 2_500, 1_000, 6_500, 2_500]);
    assert_eq!(bulk.founder, buckets[2]);
}

#[test]
fn affordable_quotes_charge_the_gross_rate_and_round_trips_cannot_create_quote() {
    let c = config();
    for offered in [2_000, 1_000_000, 100_000_000, 1_000_000_000] {
        let buy = quote_buy(&c, &CurveState::default(), &FeeLedger::default(), offered).unwrap();
        assert_eq!(buy.gross_quote_used + buy.quote_refund, offered);
        assert_eq!(buy.capital_quote + buy.fees.total, buy.gross_quote_used);
        assert_eq!(
            buy.fees.total,
            fee_from_gross(buy.gross_quote_used).unwrap()
        );
        let sell = quote_sell(&c, &buy.next_state, &buy.next_fee_ledger, buy.tokens_out).unwrap();
        assert!(sell.net_quote_out < buy.gross_quote_used);
        assert_eq!(sell.next_state.sold_tokens, 0);
        assert!(sell.next_state.real_quote_reserves <= 1);
        assert_eq!(sell.gross_quote_out, sell.net_quote_out + sell.fees.total);
    }
}

#[test]
fn malformed_configuration_state_dust_and_overflow_fail_closed() {
    let mut c = config();
    c.original_supply += 1;
    assert_eq!(c.validate(), Err(CurveError::InexactSupplyAllocation));
    c = config();
    c.sale_cap_tokens = c.original_supply / 5;
    assert!(c.validate().is_err());
    c = config();
    c.token_decimals = 19;
    assert!(c.validate().is_err());
    let c = config();
    assert!(quote_buy(&c, &CurveState::default(), &FeeLedger::default(), 1).is_err());
    assert!(quote_sell(&c, &CurveState::default(), &FeeLedger::default(), 1).is_err());
    let forged = CurveState {
        sold_tokens: 100_000_000_000,
        real_quote_reserves: 0,
    };
    assert_eq!(forged.validate(&c), Err(CurveError::InvalidState));
    assert_eq!(
        FeeLedger {
            total_fees_quote: u64::MAX
        }
        .accrue(1),
        Err(CurveError::Overflow)
    );
}
