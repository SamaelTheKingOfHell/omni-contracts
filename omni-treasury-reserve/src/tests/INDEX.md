# Host regressions

- `governance.rs`: Signer uniqueness/quorum, immutable terms, authorization, window and overflow cases.
- `lifecycle.rs`: Exact reservations, vote replay, overcommit/insolvency, threshold delay, execution and expiry.

These host tests call the same transition functions as handlers. Transition tests alone do not prove
Anchor account constraints or actual SPL CPI behavior; local-validator acceptance is separate.

- `accounts.rs`: Test-only serialized classic SPL/PDA account fixtures and actual generated Anchor validators.
- `constraints.rs`: Unsigned/foreign owner, wrong PDA, custody/mint/receiver substitution and writable-account validation.
