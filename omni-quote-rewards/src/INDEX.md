# Quote reward source

- `lib.rs`: Candidate identity and bounded instruction dispatch.
- `state.rs`: Immutable custody terms, cumulative rewards, permanent position/NFT debt and root proposals.
- `errors.rs`: Closed validation failures.
- `source.rs`: Exact Launch v2 owner/PDA/layout and fee synchronization checks.
- `init_contexts.rs` / `initialize.rs`: Actual Launch-PDA CPI bootstrap and fixed classic-token vaults.
- `deposit.rs`: Backed cumulative receipts authenticated by the actual source Launch signer.
- `math.rs`: Checked quotient/remainder reward indexing, avoiding wide multiplication overflow.
- `stake_contexts.rs` / `staking.rs`: Owner principal, immutable cooldown, fixed-destination SPL quote claims.
- `registry_contexts.rs` / `governance.rs`: Canonical reserve threshold/timelock approval of one immutable graduation snapshot.
- `registry.rs` / `core_assets.rs`: Bounded holdings proofs, protected original-logo Core assets and current-owner claims.
- `transfer.rs`: Sole checked token transfer helper signed by the immutable config PDA.
- `tests.rs`: Authored Q64 fragmentation, late-cohort/debt, overflow, source identity and observer-layout regressions; unexecuted.
