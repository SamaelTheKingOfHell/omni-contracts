//! Funding-only guard rules: exact limits, the window, the stop, and a seeded randomized property test.
use crate::guard::*;
use anchor_lang::prelude::Pubkey;

const T0: i64 = 1_800_000_000;
const OMNI: u64 = 1_000_000;

#[test]
fn per_buy_cap_is_exact_and_applies_inside_and_after_the_window() {
    assert!(admit_buy(0, 0, 0, MAX_BUY_TOKENS, T0).is_ok());
    assert_eq!(admit_buy(0, 0, 0, MAX_BUY_TOKENS + 1, T0), Err(GuardRefusal::BuyTooLarge));
    let after = T0 + OPENING_WINDOW_SECONDS + 1;
    assert_eq!(admit_buy(T0, 0, 0, MAX_BUY_TOKENS + 1, after), Err(GuardRefusal::BuyTooLarge));
}

#[test]
fn the_first_buy_starts_the_window_and_the_wallet_cap_holds_inside_it_only() {
    let first = admit_buy(0, 0, 0, OMNI, T0).unwrap();
    assert_eq!(first, BuyAdmission { window_start: T0, bought_in_window: OMNI });
    // A later buy never moves the window start.
    assert_eq!(admit_buy(T0, 0, 0, OMNI, T0 + 5).unwrap().window_start, T0);
    // Up to the cap exactly, then refused.
    let at_cap = WALLET_WINDOW_CAP_TOKENS - MAX_BUY_TOKENS;
    assert_eq!(admit_buy(T0, 0, at_cap, MAX_BUY_TOKENS, T0 + 60).unwrap().bought_in_window, WALLET_WINDOW_CAP_TOKENS);
    assert_eq!(admit_buy(T0, 0, WALLET_WINDOW_CAP_TOKENS, 1, T0 + 60), Err(GuardRefusal::WalletWindowCap));
    // The last second of the window still counts; the next second doesn't.
    let last = T0 + OPENING_WINDOW_SECONDS - 1;
    assert_eq!(admit_buy(T0, 0, WALLET_WINDOW_CAP_TOKENS, 1, last), Err(GuardRefusal::WalletWindowCap));
    assert!(admit_buy(T0, 0, WALLET_WINDOW_CAP_TOKENS, MAX_BUY_TOKENS, T0 + OPENING_WINDOW_SECONDS).is_ok());
}

#[test]
fn sells_wait_ten_minutes_after_a_buy_only_during_the_window() {
    assert_eq!(admit_sell(T0, T0 + 100, T0 + 100 + SELL_DELAY_SECONDS - 1), Err(GuardRefusal::SellTooSoon));
    assert!(admit_sell(T0, T0 + 100, T0 + 100 + SELL_DELAY_SECONDS).is_ok());
    // A wallet that never bought (tokens received by transfer) isn't delayed.
    assert!(admit_sell(T0, 0, T0 + 1).is_ok());
    // Before any buy there is no window; after it, no delay.
    assert!(admit_sell(0, 0, T0).is_ok());
    let after = T0 + OPENING_WINDOW_SECONDS;
    assert!(admit_sell(T0, after - 1, after).is_ok());
}

#[test]
fn the_stop_halts_buys_for_72_hours_once_and_never_blocks_sells() {
    let until = start_stop(false, T0).unwrap();
    assert_eq!(until, T0 + BUY_STOP_SECONDS);
    assert_eq!(start_stop(true, T0), Err(GuardRefusal::StopUsed));
    assert_eq!(admit_buy(T0, until, 0, OMNI, until - 1), Err(GuardRefusal::BuyStopped));
    assert!(admit_buy(T0, until, 0, OMNI, until).is_ok());
    assert!(admit_sell(T0, 0, until - 1).is_ok());
}

#[test]
fn two_distinct_roster_governors_are_required() {
    let (a, b, c) = (Pubkey::new_unique(), Pubkey::new_unique(), Pubkey::new_unique());
    let roster = [a, b];
    assert!(two_governors(&roster, &a, &b));
    assert!(!two_governors(&roster, &a, &a));
    assert!(!two_governors(&roster, &a, &c));
    assert!(!two_governors(&roster, &c, &b));
}

#[test]
fn payouts_open_only_after_graduation() {
    use crate::state::{CURVE_ACTIVE, CURVE_COMPLETE, GRADUATED};
    assert!(!payouts_open(CURVE_ACTIVE));
    assert!(!payouts_open(CURVE_COMPLETE));
    assert!(payouts_open(GRADUATED));
}

/// Seeded random sequences: no admitted buy exceeds the per-buy cap, and no wallet's admitted window total
/// exceeds the window cap, whatever the order, timing or sizes.
#[test]
fn randomized_buy_sequences_never_break_the_caps() {
    let mut seed: u64 = 0x5eed_0f_0e1e;
    let mut next = || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed };
    for _ in 0..2_000 {
        let (mut window_start, mut now) = (0i64, T0);
        let mut wallets = [0u64; 4];
        let mut bought_total = [0u64; 4];
        for _ in 0..60 {
            now += (next() % 7_200) as i64; // up to two hours between actions
            let w = (next() % 4) as usize;
            let tokens = match next() % 4 { 0 => 1, 1 => next() % MAX_BUY_TOKENS, 2 => MAX_BUY_TOKENS, _ => MAX_BUY_TOKENS + next() % OMNI + 1 };
            match admit_buy(window_start, 0, wallets[w], tokens, now) {
                Ok(a) => {
                    assert!(tokens <= MAX_BUY_TOKENS);
                    window_start = a.window_start;
                    if now < window_start + OPENING_WINDOW_SECONDS {
                        bought_total[w] += tokens;
                        assert_eq!(a.bought_in_window, bought_total[w]);
                        assert!(a.bought_in_window <= WALLET_WINDOW_CAP_TOKENS);
                    }
                    wallets[w] = a.bought_in_window;
                }
                Err(GuardRefusal::BuyTooLarge) => assert!(tokens > MAX_BUY_TOKENS),
                Err(GuardRefusal::WalletWindowCap) => assert!(wallets[w] + tokens > WALLET_WINDOW_CAP_TOKENS),
                Err(other) => panic!("unexpected refusal {other:?}"),
            }
        }
    }
}
