# OMNI revenue arithmetic core

Dependency-free `no_std` calculations for creator-fee split, fixed founder weight
entitlements and time-weighted staking rewards. This crate does not verify
on-chain receipt provenance, NFT ownership, collection membership, token custody,
multisig approvals or program upgrade authority. It cannot deploy or transfer funds.
The caller must enforce those security boundaries independently.

## Accounting contracts

`RevenueAccumulator` reserves cumulative `floor(totalGross/10)` for founders.
Each receipt returns only the difference from prior allocation. The remaining
lamports use per-policy cumulative non-founder totals: staking is
`floor(versionNonFounder * stakingBps/9000)` and treasury is the remainder.
Default staking2500 basis points produces65/25/10 at integral precision.
Authorized policy changes reset only version rounding counters, preserve global
founder rounding and historical allocations, and require increasing versions.
No authority or signature validation is implied by `change_config`.

`founder_claimable` uses fixed finalized NFT weight/total weight and subtracts
claimed debt keyed by NFT identity. A transfer must not reset that debt. Tiny
fractional rewards carry through cumulative entitlement, not per-receipt flooring.

Staking token-seconds use `u128` to represent a full six-decimal1B-token weekly
epoch. `epoch_reward` uses binary quotient/remainder arithmetic so a u64 lamport
budget multiplied by u128 weight never needs an overflowing u192 intermediate.
Zero eligible weight returns zero claims; `epoch_rollover` retains the budget.
Per-position rounding dust also stays in the caller's escrow, never the treasury.
Time clipping covers one constant-balance interval; callers accumulate all actual
stake/unstake/change intervals and preserve earned debts separately from principal.

## Local validation

```powershell
cargo test --manifest-path contracts/omni-revenue-core/Cargo.toml --target-dir .runtime/core-target
cargo check --manifest-path contracts/omni-revenue-core/Cargo.toml --target-dir .runtime/core-target --lib
```

These are arithmetic tests, not Genesis/Core integration, devnet execution,
independent security audit, custody proof or immutable deployment acceptance.
