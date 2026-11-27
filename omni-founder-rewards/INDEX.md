# Founder rewards candidate

- `Cargo.toml` / `Cargo.lock`: Pinned Anchor0.32.1/Core0.11.2 standalone program.
- `src/`: Protected native-fee collector, fixed founding registry and transfer-aware claims.
- `tests/`: Host policy, proof, ownership and account-layout checks; not chain acceptance.
- `integration/`: Nine runnable real-validator Core, fee-router and staking transaction cases; Linux execution required.
- `README.md`: API, account order, offsets and explicit activation limits.
- `VALIDATION.md`: Measured host/SBF results and integration gaps.
