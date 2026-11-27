//! Authored state regressions; these do not execute token or reward CPIs.
use crate::state::*;
use anchor_lang::prelude::*;

fn launch() -> Launch {
    let bytes = vec![0u8; 8 + Launch::INIT_SPACE];
    let mut value = Launch::try_deserialize_unchecked(&mut bytes.as_slice()).unwrap();
    value.account_version = 2;
    value.fee_policy_version = 1;
    value.treasury_weight = 6500;
    value.original_supply = 1000;
    value.sale_cap_tokens = 100;
    value
}

fn accrue(value: &mut Launch, fee: u64) {
    let (split, ledger) = value.fee_ledger().accrue(fee).unwrap();
    value.apply(value.curve_state(), ledger, split).unwrap();
}

#[test]
fn append_only_v2_layout_matches_source_and_observer_offsets() {
    let mut value = launch();
    value.founder_forwarded = 7;
    value.staking_forwarded = 8;
    value.treasury_forwarded = 9;
    value.fee_routing_ready = true;
    value.quote_rewards = Pubkey::new_unique();
    let mut bytes = Vec::new(); value.try_serialize(&mut bytes).unwrap();
    assert_eq!(bytes.len(), 351);
    assert_eq!(bytes[267], 2);
    assert_eq!(&bytes[294..302], &7u64.to_le_bytes());
    assert_eq!(&bytes[302..310], &8u64.to_le_bytes());
    assert_eq!(&bytes[310..318], &9u64.to_le_bytes());
    assert_eq!(bytes[318], 1);
    assert_eq!(&bytes[319..351], value.quote_rewards.as_ref());
}

#[test]
fn forwarding_preserves_lifetime_fees_and_leaves_lp_escrow_senior() {
    let mut value = launch(); accrue(&mut value, 1250);
    assert_eq!((value.founder_fees, value.staking_fees, value.treasury_fees, value.lp_fees), (100, 250, 650, 250));
    value.founder_forwarded = 100; value.staking_forwarded = 250; value.treasury_forwarded = 650;
    assert_eq!(value.escrow_obligation().unwrap(), 250);
    assert_eq!(value.total_fees_quote, 1250);
    value.lp_compounded_quote = 50;
    assert_eq!(value.escrow_obligation().unwrap(), 200);
    accrue(&mut value, 1250);
    assert_eq!(value.total_fees_quote, 2500);
    assert_eq!(value.escrow_obligation().unwrap(), 1450);
    assert_eq!(value.founder_forwarded, 100);
}

#[test]
fn policy_changes_never_reprice_earned_or_forwarded_obligations() {
    let mut value = launch(); accrue(&mut value, 1250);
    value.founder_forwarded = 100; value.staking_forwarded = 250; value.treasury_forwarded = 650;
    value.fee_policy_version = 2;
    value.fee_policy_nonfounder_start = omni_curve_core::cumulative_nonfounder(value.total_fees_quote).unwrap();
    value.treasury_weight = 0;
    accrue(&mut value, 1250);
    assert_eq!((value.founder_fees, value.staking_fees, value.treasury_fees), (200, 1150, 650));
    assert_eq!((value.founder_forwarded, value.staking_forwarded, value.treasury_forwarded), (100, 250, 650));
    assert_eq!(value.escrow_obligation().unwrap(), 1500);
}

#[test]
fn forwarded_overclaims_corrupt_entitlements_and_lp_overuse_fail_closed() {
    for field in 0..5 {
        let mut value = launch(); accrue(&mut value, 1250);
        match field {
            0 => value.founder_forwarded = 101,
            1 => value.staking_forwarded = 251,
            2 => value.treasury_forwarded = 651,
            3 => value.lp_compounded_quote = 251,
            _ => {value.founder_fees = 99; value.staking_fees = 251;},
        }
        assert!(value.escrow_obligation().is_err());
    }
}
