# Actual local-validator integration

- `run.mjs`: Bounded validator lifecycle, binary provenance and retained transaction/case evidence.
- `runtime.mjs`: Pinned SDK imports, real signed transaction helpers and runtime account readers.
- `fixtures.mjs`: Explicitly controlled local Genesis/SPL/wallet fixtures; no public wallet access.
- `client.mjs`: Actual Anchor account order, epoch crank and stake/claim client operations.
- `founder-cases.mjs`: Real bootstrap/Core mint-transfer/immutable-registry checks.
- `revenue-cases.mjs`: Actual receipt splitting, atomic rollback and prospective governance checks.
- `staking-cases.mjs`: Real classic SPL custody, runtime token-seconds, payout and replay checks.
- `README.md`: Commands, fixture limitations and evidence interpretation.
