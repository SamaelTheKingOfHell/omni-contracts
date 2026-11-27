# Custom launch candidate

- `Cargo.toml` / `Cargo.lock`: Pinned Anchor/shared integer pricing and official Token Metadata 5.1.1 CPI dependencies.
- `.gitattributes`: Preserves Linux shell line endings.
- `build-sbf.sh`: Compile-only Linux/WSL Solana build into ignored local output; no validator or deployment.
- `src/`: Fixed-supply custody, separate deferred GPU reserve, curve/custom-pool settlement, checked graduation, governed team transfer and threshold-approved owner community claims.
- `README.md`: Implemented behavior, custody/fee rules and remaining acceptance/deployment limits.

No arbitrary reserve or liquidity withdrawal exists. Source/builds alone do not
establish safety. This unfinished candidate must not receive public funds or be deployed.
- `integration/`: Tester-owned fresh local-validator execution harness for custom launch and community custody; authored but unexecuted.
- `src/guard.rs`: Version 3 funding-only guards: fixed limits (per buy, wallet opening window, sell delay, buy stop), the payout lock constant, the guard and wallet-record accounts, and pure admission rules.
- `src/guard_admin.rs`: Permissionless guard setup and the two-governor emergency buy stop and early lift.
- `src/guard_tests.rs`: Guard rules at their exact boundaries and a seeded randomized property test of the caps.
- `integration-v3/`: Launch v3 local-validator flow and attack tests (38 cases with solvency invariants); see its INDEX.md.
