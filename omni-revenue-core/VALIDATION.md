# Arithmetic-core validation

Validation UTC: 2026-10-20T20:08:52.001615+00:00.
Toolchain: rustc1.85.0, Windows MSVC host. No external Rust dependencies.

- `cargo test --offline`:20 integration tests passed,0 failed (fee8,founder5,staking7).
- `cargo check --offline --lib`:passed; no_std library compiles.
- `cargo clippy --offline --all-targets -- -D warnings`:passed.
- `cargo fmt --check`:passed.

Actual target directory was `.runtime/core-target-isolated` with isolated
`CARGO_HOME=.runtime/core-cargo` to avoid another process's global package-cache
lock. Only the explicitly owned waiting core Cargo process was stopped; no
shared lock file or another worker's process was modified. No deployment, ADB,
wallet action, Git operation or provider/SDK change was performed for this core.

Coverage includes one million1-lamport receipts, every stakingBps0..9000,
receipt partition conservation, policy changes preserving earned founder/stake
allocation, invalid snapshots, atomic overflow failures, fixed founder weights,
NFT-bound replay debt, small rounding dust, full1B-token six-decimal weekly
u128 weights, late entry/early exit overlap, no-staker rollover, maxu64/maxu128
pro-rata edges, exhaustive small-product reference and full-width scaled-ratio
reference. The first run exposed a mistaken test expectation just above half of
an odd denominator; corrected mathematical floor expectation and added expanded
full-width reference coverage. The implementation's calculated floor was correct.

These measurements validate arithmetic only. Actual NFT ownership/collection
proofs, creator-fee receipts, staking custody, authority enforcement, Solana CPI,
Genesis/Raydium compatibility and immutable deployment need separate program
integration/adversarial tests. Arithmetic counters accept only values the caller
has already validated from its authorized on-chain state.
