# Treasury reserve source

- `lib.rs`: Exact instruction dispatch and sole checked-token-transfer CPI.
- `config.rs`: Public account type for canonical cross-program treasury validation, immutable signer policy, mint/vault identity and aggregate reservations.
- `proposal.rs`: Bound campaign terms, threshold approvals, execution and expiry.
- `contexts.rs`: Anchor PDA, signer, classic-token ownership and destination constraints.
- `errors.rs`: Closed validation failures.
- `events.rs`: Auditable lifecycle events.
- `tests.rs` / `tests/`: Governance, reservation/expiry/replay and generated-Anchor-account validation host regressions.
