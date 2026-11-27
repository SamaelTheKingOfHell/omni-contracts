# Controlled arithmetic checks

- `invariants.rs`: Independent rational integral oracle, supply/precision boundaries,
  cumulative fee conservation, protected inventory and round-trip solvency checks.
- `pool_invariants.rs`: Real reserve/product conservation, LP compounding, fee debits,
  round-trip loss, dust and reserve exhaustion boundaries for the custom pool.
- `policy_invariants.rs`: Prospective treasury/staking epoch conservation,
  legacy parity, permanent Founder/liquidity rounding and integer-boundary checks.
- `a03_rust_driver.rs`: Production Rust driver test executing `omni-curve-core` against
  the 1,571-vector A03 corpus and emitting raw execution results for parity diffing (configurable via `A03_CORPUS_PATH` and `A03_RUST_OUTPUT`).
- `forced_migration.rs`: A graduation forced before the sale cap pairs the reserve at the current marginal price (within 0.01%), never pairs more than was sold, and equals the normal graduation at the cap.
