use omni_curve_core::*;

fn product(s: PoolState) -> u128 {
    u128::from(s.base_reserves) * u128::from(s.quote_reserves)
}

#[test]
fn actual_fee_flows_reconcile_and_the_product_never_decreases() {
    let start = PoolState {
        base_reserves: 70_000_000_000_000,
        quote_reserves: 5_000_000_000,
    };
    let mut state = start;
    let mut ledger = FeeLedger::default();
    for gross in [1_000_000, 100_000_000, 1_000_000_000] {
        let buy = quote_pool_buy(&state, &ledger, gross).unwrap();
        assert_eq!(buy.fees.total, buy.fees.protocol + buy.fees.lp);
        assert_eq!(
            buy.next_state.quote_reserves - state.quote_reserves,
            gross - buy.fees.protocol
        );
        assert_eq!(
            state.base_reserves - buy.next_state.base_reserves,
            buy.token_amount
        );
        assert!(product(buy.next_state) >= product(state));
        let sell =
            quote_pool_sell(&buy.next_state, &buy.next_fee_ledger, buy.token_amount).unwrap();
        assert_eq!(
            buy.next_state.quote_reserves - sell.next_state.quote_reserves,
            sell.wallet_quote + sell.fees.protocol
        );
        assert!(sell.wallet_quote < gross);
        assert!(product(sell.next_state) >= product(buy.next_state));
        state = sell.next_state;
        ledger = sell.next_fee_ledger;
    }
    assert_eq!(state.base_reserves, start.base_reserves);
    assert!(state.quote_reserves > start.quote_reserves);
}

#[test]
fn finite_reserves_and_dust_never_create_an_unbacked_sell_or_drain_a_side() {
    let state = PoolState {
        base_reserves: 10_000,
        quote_reserves: 10_000,
    };
    let ledger = FeeLedger::default();
    assert!(quote_pool_buy(&state, &ledger, 1).is_err());
    assert!(quote_pool_sell(&state, &ledger, 0).is_err());
    assert!(quote_pool_buy(
        &PoolState {
            base_reserves: 0,
            quote_reserves: 10
        },
        &ledger,
        100
    )
    .is_err());
    let sell = quote_pool_sell(&state, &ledger, u64::MAX - state.base_reserves).unwrap();
    assert!(sell.wallet_quote < state.quote_reserves);
    assert!(sell.next_state.quote_reserves > 0);
    assert!(quote_pool_sell(&state, &ledger, u64::MAX).is_err());
}
