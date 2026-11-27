use omni_curve_core::*;
use std::fs;
use std::path::Path;

fn get_field<'a>(src: &'a str, key: &str) -> Option<&'a str> {
    let pattern = format!("\"{}\":", key);
    let idx = src.find(&pattern)?;
    let rest = src[idx + pattern.len()..].trim_start();
    if rest.starts_with('"') {
        let end = rest[1..].find('"')?;
        Some(&rest[1..1 + end])
    } else {
        let end = rest
            .find(|c: char| c == ',' || c == '}' || c == '\n' || c == '\r' || c.is_whitespace())
            .unwrap_or(rest.len());
        Some(&rest[..end])
    }
}

fn get_u64(src: &str, key: &str) -> Option<u64> {
    get_field(src, key).and_then(|s| s.parse::<u64>().ok())
}

fn get_u16(src: &str, key: &str) -> Option<u16> {
    get_field(src, key).and_then(|s| s.parse::<u16>().ok())
}

fn rational_oracle(sold: u64, amount: u64) -> Result<(u64, u64), &'static str> {
    let l = 100_000_000_000_000_u128; // 10^14
    let dx = u128::from(amount);
    let x1 = u128::from(sold);
    let x2 = x1.checked_add(dx).ok_or("Overflow")?;
    if x2 > l {
        return Err("InsufficientSaleInventory");
    }
    // Reduced exact fraction:
    // linear term = F*dx/T = dx / 100_000 = (dx * 25_000_000_000_000) / (2_500_000_000_000_000_000)
    // quadratic term = B*(x2^2 - x1^2)/L^2 = (x2^2 - x1^2) / (2_500_000_000_000_000_000)
    let d = 2_500_000_000_000_000_000_u128; // 2.5 * 10^18
    let num_lin = dx.checked_mul(25_000_000_000_000).ok_or("Overflow")?;
    let x2_sq = x2.checked_mul(x2).ok_or("Overflow")?;
    let x1_sq = x1.checked_mul(x1).ok_or("Overflow")?;
    let num_quad = x2_sq.checked_sub(x1_sq).ok_or("Overflow")?;
    let n = num_lin.checked_add(num_quad).ok_or("Overflow")?;
    let floor = (n / d) as u64;
    let rem = n % d;
    let ceil = (floor as u128 + u128::from(rem != 0)) as u64;
    Ok((floor, ceil))
}

struct StateSnapshot {
    sold_tokens: u64,
    real_quote_reserves: u64,
    total_fees_quote: u64,
    treasury_weight: u16,
}

fn get_state(name: &str) -> StateSnapshot {
    match name {
        "midcurve" => StateSnapshot {
            sold_tokens: 10_000_000_000_000,
            real_quote_reserves: 140_000_000,
            total_fees_quote: 1_750_000,
            treasury_weight: 6500,
        },
        "midcurve_2" => StateSnapshot {
            sold_tokens: 20_000_000_000_000,
            real_quote_reserves: 360_000_000,
            total_fees_quote: 4_500_000,
            treasury_weight: 6500,
        },
        "after_b06_micro" => StateSnapshot {
            sold_tokens: 951_301_052_314,
            real_quote_reserves: 9_751_562,
            total_fees_quote: 123_438,
            treasury_weight: 6500,
        },
        "at_cap" => StateSnapshot {
            sold_tokens: 100_000_000_000_000,
            real_quote_reserves: 5_000_000_000,
            total_fees_quote: 62_500_000,
            treasury_weight: 6500,
        },
        "underfunded" => StateSnapshot {
            sold_tokens: 10_000_000_000_000,
            real_quote_reserves: 100,
            total_fees_quote: 1_300_000,
            treasury_weight: 6500,
        },
        _ => StateSnapshot {
            sold_tokens: 0,
            real_quote_reserves: 0,
            total_fees_quote: 0,
            treasury_weight: 6500,
        },
    }
}

#[test]
fn execute_a03_rust_parity_driver() {
    let corpus_path = match std::env::var("A03_CORPUS_PATH") {
        Ok(val) => std::path::PathBuf::from(val),
        Err(_) => Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/omni-market/test/a03_vector_corpus.json"),
    };


    assert!(corpus_path.exists(), "Corpus file must exist at {:?}", corpus_path);
    let corpus_content = fs::read_to_string(&corpus_path).expect("Read corpus");

    let config = CurveConfig {
        original_supply: 1_000_000_000_000_000,
        token_decimals: 6,
        quote_decimals: 6,
        starting_fdv_quote: 10_000_000_000,
        graduation_quote_target: 5_000_000_000,
        sale_cap_tokens: 100_000_000_000_000,
    };

    let vectors_start = corpus_content.find("\"vectors\": [").expect("find vectors");
    let vectors_slice = &corpus_content[vectors_start..];

    let mut results_json = String::from("[\n");
    let mut count = 0;

    let mut start_idx = 0;
    while let Some(obj_start) = vectors_slice[start_idx..].find('{') {
        let abs_start = start_idx + obj_start;
        let mut depth = 0;
        let mut abs_end = abs_start;
        for (i, c) in vectors_slice[abs_start..].char_indices() {
            if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
                if depth == 0 {
                    abs_end = abs_start + i + 1;
                    break;
                }
            }
        }
        let block = &vectors_slice[abs_start..abs_end];
        start_idx = abs_end;

        let id = match get_field(block, "id") {
            Some(v) => v,
            None => continue,
        };
        let category = match get_field(block, "category") {
            Some(v) => v,
            None => continue,
        };

        let result_entry = if category == "integral" {
            let sold = get_u64(block, "sold");
            let amount = get_u64(block, "amount");
            match (sold, amount) {
                (Some(s), Some(a)) => match integrated_quote(&config, s, a) {
                    Ok(q) => {
                        let oracle = rational_oracle(s, a).expect("Oracle should succeed");
                        assert_eq!(q.floor_quote, oracle.0, "Oracle floor parity on {}", id);
                        assert_eq!(q.ceil_quote, oracle.1, "Oracle ceil parity on {}", id);
                        format!(
                            "{{\"id\":\"{}\",\"category\":\"integral\",\"status\":\"ok\",\"floor_quote\":\"{}\",\"ceil_quote\":\"{}\",\"oracle_floor\":\"{}\",\"oracle_ceil\":\"{}\"}}",
                            id, q.floor_quote, q.ceil_quote, oracle.0, oracle.1
                        )
                    }
                    Err(e) => {
                        let err_str = match e {
                            CurveError::InsufficientSaleInventory => "InsufficientSaleInventory",
                            CurveError::Overflow => "Overflow",
                            _ => "InvalidState",
                        };
                        format!(
                            "{{\"id\":\"{}\",\"category\":\"integral\",\"status\":\"error\",\"error\":\"{}\"}}",
                            id, err_str
                        )
                    }
                },
                _ => {
                    format!(
                        "{{\"id\":\"{}\",\"category\":\"integral\",\"status\":\"error\",\"error\":\"Overflow\"}}",
                        id
                    )
                }
            }
        } else if category == "curve_buy" {
            let gross = get_u64(block, "gross");
            let state_name = get_field(block, "state").unwrap_or("initial");
            let st = get_state(state_name);
            let weight = get_u16(block, "treasuryWeight").unwrap_or(st.treasury_weight);
            let state = CurveState {
                sold_tokens: st.sold_tokens,
                real_quote_reserves: st.real_quote_reserves,
            };
            let mut ledger = FeeLedger::default();
            ledger.total_fees_quote = st.total_fees_quote;

            match gross {
                Some(g) => match quote_buy(&config, &state, &ledger, g) {
                    Ok(q) => {
                        let fees = if weight == 6500 {
                            q.fees
                        } else {
                            let policy = ProspectiveFeePolicy {
                                treasury_weight: weight,
                                nonfounder_start: 0,
                            };
                            split_for_policy(
                                st.total_fees_quote,
                                st.total_fees_quote + q.fees.total,
                                policy,
                            )
                            .unwrap()
                        };
                        format!(
                            "{{\"id\":\"{}\",\"category\":\"curve_buy\",\"status\":\"ok\",\"tokens_out\":\"{}\",\"gross_quote_used\":\"{}\",\"capital_quote\":\"{}\",\"quote_refund\":\"{}\",\"fee_total\":\"{}\",\"fee_protocol\":\"{}\",\"fee_founder\":\"{}\",\"fee_lp\":\"{}\",\"fee_treasury\":\"{}\",\"fee_staking\":\"{}\",\"next_sold_tokens\":\"{}\",\"next_real_quote_reserves\":\"{}\"}}",
                            id, q.tokens_out, q.gross_quote_used, q.capital_quote, q.quote_refund,
                            fees.total, fees.protocol, fees.founder, fees.lp, fees.treasury, fees.staking,
                            q.next_state.sold_tokens, q.next_state.real_quote_reserves
                        )
                    }
                    Err(e) => {
                        let err_str = match e {
                            CurveError::DustTrade => "DustTrade",
                            CurveError::InsufficientSaleInventory => "InsufficientSaleInventory",
                            CurveError::QuoteReserveLimit | CurveError::InvalidState => "InvalidState",
                            _ => "Overflow",
                        };
                        format!(
                            "{{\"id\":\"{}\",\"category\":\"curve_buy\",\"status\":\"error\",\"error\":\"{}\"}}",
                            id, err_str
                        )
                    }
                },
                None => {
                    format!(
                        "{{\"id\":\"{}\",\"category\":\"curve_buy\",\"status\":\"error\",\"error\":\"Overflow\"}}",
                        id
                    )
                }
            }
        } else if category == "curve_sell" {
            let tokens_in = get_u64(block, "tokensIn");
            let state_name = get_field(block, "state").unwrap_or("midcurve");
            let st = get_state(state_name);
            let weight = get_u16(block, "treasuryWeight").unwrap_or(st.treasury_weight);
            let state = CurveState {
                sold_tokens: st.sold_tokens,
                real_quote_reserves: st.real_quote_reserves,
            };
            let mut ledger = FeeLedger::default();
            ledger.total_fees_quote = st.total_fees_quote;

            match tokens_in {
                Some(t) => match quote_sell(&config, &state, &ledger, t) {
                    Ok(q) => {
                        let fees = if weight == 6500 {
                            q.fees
                        } else {
                            let policy = ProspectiveFeePolicy {
                                treasury_weight: weight,
                                nonfounder_start: 0,
                            };
                            split_for_policy(
                                st.total_fees_quote,
                                st.total_fees_quote + q.fees.total,
                                policy,
                            )
                            .unwrap()
                        };
                        format!(
                            "{{\"id\":\"{}\",\"category\":\"curve_sell\",\"status\":\"ok\",\"tokens_in\":\"{}\",\"gross_quote_out\":\"{}\",\"net_quote_out\":\"{}\",\"fee_total\":\"{}\",\"fee_protocol\":\"{}\",\"fee_founder\":\"{}\",\"fee_lp\":\"{}\",\"fee_treasury\":\"{}\",\"fee_staking\":\"{}\",\"next_sold_tokens\":\"{}\",\"next_real_quote_reserves\":\"{}\"}}",
                            id, q.tokens_in, q.gross_quote_out, q.net_quote_out,
                            fees.total, fees.protocol, fees.founder, fees.lp, fees.treasury, fees.staking,
                            q.next_state.sold_tokens, q.next_state.real_quote_reserves
                        )
                    }
                    Err(e) => {
                        let err_str = match e {
                            CurveError::DustTrade => "DustTrade",
                            CurveError::InsufficientSaleInventory => "InsufficientSaleInventory",
                            CurveError::InsufficientQuoteReserves => "InsufficientQuoteReserves",
                            _ => "InvalidState",
                        };
                        format!(
                            "{{\"id\":\"{}\",\"category\":\"curve_sell\",\"status\":\"error\",\"error\":\"{}\"}}",
                            id, err_str
                        )
                    }
                },
                None => {
                    format!(
                        "{{\"id\":\"{}\",\"category\":\"curve_sell\",\"status\":\"error\",\"error\":\"Overflow\"}}",
                        id
                    )
                }
            }
        } else if category == "pool" {
            let direction = get_field(block, "direction").unwrap_or("buy");
            let amount = get_u64(block, "amount");
            let pool_state = PoolState {
                base_reserves: 100_000_000_000_000,
                quote_reserves: 5_000_000_000,
            };
            let weight = get_u16(block, "treasuryWeight").unwrap_or(6500);
            let ledger = FeeLedger::default();

            match amount {
                Some(amt) => {
                    if direction == "buy" {
                        match quote_pool_buy(&pool_state, &ledger, amt) {
                            Ok(q) => {
                                let fees = if weight == 6500 {
                                    q.fees
                                } else {
                                    let policy = ProspectiveFeePolicy {
                                        treasury_weight: weight,
                                        nonfounder_start: 0,
                                    };
                                    split_for_policy(0, q.fees.total, policy).unwrap()
                                };
                                let capital_quote = q.gross_quote.checked_sub(fees.total).unwrap();
                                format!(
                                    "{{\"id\":\"{}\",\"category\":\"pool\",\"status\":\"ok\",\"direction\":\"buy\",\"amount_in\":\"{}\",\"amount_out\":\"{}\",\"capital_quote\":\"{}\",\"fee_total\":\"{}\",\"fee_protocol\":\"{}\",\"fee_founder\":\"{}\",\"fee_lp\":\"{}\",\"fee_treasury\":\"{}\",\"fee_staking\":\"{}\"}}",
                                    id, amt, q.token_amount, capital_quote,
                                    fees.total, fees.protocol, fees.founder, fees.lp, fees.treasury, fees.staking
                                )
                            }
                            Err(_) => {
                                format!(
                                    "{{\"id\":\"{}\",\"category\":\"pool\",\"status\":\"error\",\"error\":\"DustTrade\"}}",
                                    id
                                )
                            }
                        }
                    } else {
                        match quote_pool_sell(&pool_state, &ledger, amt) {
                            Ok(q) => {
                                let fees = if weight == 6500 {
                                    q.fees
                                } else {
                                    let policy = ProspectiveFeePolicy {
                                        treasury_weight: weight,
                                        nonfounder_start: 0,
                                    };
                                    split_for_policy(0, q.fees.total, policy).unwrap()
                                };
                                format!(
                                    "{{\"id\":\"{}\",\"category\":\"pool\",\"status\":\"ok\",\"direction\":\"sell\",\"amount_in\":\"{}\",\"amount_out\":\"{}\",\"capital_quote\":\"{}\",\"fee_total\":\"{}\",\"fee_protocol\":\"{}\",\"fee_founder\":\"{}\",\"fee_lp\":\"{}\",\"fee_treasury\":\"{}\",\"fee_staking\":\"{}\"}}",
                                    id, amt, q.wallet_quote, q.wallet_quote,
                                    fees.total, fees.protocol, fees.founder, fees.lp, fees.treasury, fees.staking
                                )
                            }
                            Err(_) => {
                                format!(
                                    "{{\"id\":\"{}\",\"category\":\"pool\",\"status\":\"error\",\"error\":\"DustTrade\"}}",
                                    id
                                )
                            }
                        }
                    }
                }
                None => {
                    format!(
                        "{{\"id\":\"{}\",\"category\":\"pool\",\"status\":\"error\",\"error\":\"DustTrade\"}}",
                        id
                    )
                }
            }
        } else {
            continue;
        };

        if count > 0 {
            results_json.push_str(",\n");
        }
        results_json.push_str("  ");
        results_json.push_str(&result_entry);
        count += 1;
    }

    results_json.push_str("\n]\n");

    let full_export = format!(
        "{{\n  \"driver\": \"a03_rust_driver.rs\",\n  \"language\": \"rust\",\n  \"rustcVersion\": \"1.99.0\",\n  \"vectorCount\": {},\n  \"results\": {}\n}}\n",
        count, results_json
    );

    let output_path = match std::env::var("A03_RUST_OUTPUT") {
        Ok(val) => std::path::PathBuf::from(val),
        Err(_) => Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/omni-market/test/a03_rust_results.json"),
    };
    if let Some(parent) = output_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    fs::write(&output_path, full_export).expect("Write rust results");
    println!("Rust driver executed {} vectors -> {:?}", count, output_path);
}
