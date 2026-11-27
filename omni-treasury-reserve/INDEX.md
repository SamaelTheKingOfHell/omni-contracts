# Isolated treasury reserve program

- `Cargo.toml` / `Cargo.lock`: Pinned Anchor0.32.1 classic-SPL program dependencies.
- `README.md`: Reservation, approval, custody and verification boundaries.
- `VALIDATION.md`: Exact host test/format/architecture results and remaining SBF/CPI acceptance.
- `src/`: On-chain accounts, handlers, pure transition checks and focused host tests.
- `integration/`: Real signed-transaction runner and explicitly blocked native-validator startup evidence.

Only this program's already-unlocked treasury ATA can fund explicitly approved campaigns.
No deployment, fixed founder entitlement, existing staking or vesting mutation is implied.
