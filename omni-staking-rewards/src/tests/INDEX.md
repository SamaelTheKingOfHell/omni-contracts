# Staking contract checks

- `epochs.rs`: Runtime-derived epoch bounds, catch-up, live receipts and immutable finalization.
- `rewards.rs`: Principal changes, late/early stakes, once-only payouts, overflow and zero-staker carry.
- `accounts.rs`: Serialized canonical PDA fixtures for actual generated Anchor account validators.
- `constraints.rs`: Signature, caller, ownership, mint/position identity and writable-boundary rejections.

These host checks do not substitute for validator token CPIs or public Devnet acceptance.
