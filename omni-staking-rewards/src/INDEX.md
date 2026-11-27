# Staking source

- `lib.rs`: Instructions and secure bootstrap; default seven-day epoch policy.
- `state.rs`: Fixed genesis/mint/caller configuration and rent-excluded reward vault.
- `epoch.rs`: Bounded global token-seconds and ordered immutable epoch finalization.
- `position.rs`: Owner principal history and bounded per-epoch weight receipts.
- `operations.rs`: Actual principal CPIs, reward recording and claim settlement.
- `init_contexts.rs`: Canonical ProgramData upgrade-authority bootstrap constraints.
- `stake_contexts.rs`: Owner signature/ATA/mint and current epoch constraints.
- `epoch_contexts.rs`: Permissionless bounded checkpoint/finalization contexts.
- `reward_contexts.rs`: Fixed collector CPI and owner-only claim contexts.
- `errors.rs`: Closed validation errors.
- `events.rs`: Auditable token/reward/checkpoint events.
- `tests.rs` / `tests/`: Time weights, earned debt, replay, custody and policy regressions.
