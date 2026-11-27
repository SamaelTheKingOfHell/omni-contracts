use super::*;
use crate::state::State;
use omni_curve_core::{quote_buy, quote_pool_buy, quote_pool_sell};

fn state(phase: u8) -> State {
    let mut amounts = [0; 16];
    amounts[0] = 1_000_000_000_000_000; amounts[1] = 100_000_000_000_000;
    amounts[10] = 100_000_000_000_000; amounts[11] = 5_000_000_000;
    State { mint: Pubkey::new_from_array([1; 32]), quote_mint: Pubkey::new_from_array([2; 32]),
        amounts, phase, routing: true, founder_forwarded: 0, staking_forwarded: 0, treasury_forwarded: 0 }
}

#[test]
fn native_tags_match_anchor_and_bound_all_three_arguments() {
    for (phase, direction, instruction) in [(0, 0, "buy"), (0, 1, "sell"), (2, 0, "pool_buy"), (2, 1, "pool_sell")] {
        let swap = Swap::Placeholder { data: Some(vec![phase, direction]) };
        let bytes = encode_native(&swap, 123, 45, 999).unwrap();
        use sha2::{Digest, Sha256};
        assert_eq!(&bytes[..8], &Sha256::digest(format!("global:{instruction}"))[..8]);
        assert_eq!(bytes.len(), 32);
        assert_eq!(&bytes[8..16], &123_u64.to_le_bytes());
        assert_eq!(&bytes[16..24], &45_u64.to_le_bytes());
        assert_eq!(&bytes[24..32], &999_u64.to_le_bytes());
    }
    assert!(encode_native(&Swap::Placeholder { data: Some(vec![1, 0]) }, 1, 1, 1).is_err());
}

#[test]
fn pool_quotes_share_actual_program_kernel() {
    let s = state(2);
    for amount in [100, 100_001, 5_000_000, 100_000_000] {
        let buy = quote_pool_buy(&s.pool(), &s.ledger(), amount).unwrap();
        let actual = quote::quote(&s, true, amount).unwrap();
        assert_eq!((actual.in_amount, actual.out_amount, actual.fee_amount), (buy.wallet_quote, buy.token_amount, buy.fees.total));
        let sell = quote_pool_sell(&s.pool(), &s.ledger(), amount * 1_000_000).unwrap();
        let actual = quote::quote(&s, false, amount * 1_000_000).unwrap();
        assert_eq!((actual.in_amount, actual.out_amount, actual.fee_amount), (sell.token_amount, sell.wallet_quote, sell.fees.total));
    }
}

#[test]
fn terminal_partial_fill_is_explicitly_not_exact_in() {
    let s = state(0);
    let native = quote_buy(&s.config(), &s.curve(), &s.ledger(), 10_000_000_000).unwrap();
    assert!(native.quote_refund > 0);
    assert!(quote::quote(&s, true, 10_000_000_000).is_err());
    let exact = quote::quote(&s, true, native.gross_quote_used).unwrap();
    assert_eq!(exact.in_amount, native.gross_quote_used);
    assert_eq!(exact.out_amount, native.tokens_out);
}

#[test]
fn unavailable_phases_and_failed_layout_deny_quotes() {
    let mut s = state(1);
    assert!(quote::quote(&s, true, 100).is_err());
    s.phase = 2; s.routing = false;
    assert!(quote::quote(&s, true, 100).is_err());
    assert!(State::decode(&vec![0; 351], &Pubkey::default(), &Pubkey::default()).is_err());
}
