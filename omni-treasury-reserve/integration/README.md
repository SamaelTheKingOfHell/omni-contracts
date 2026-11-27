# Treasury reserve runtime verification

From the repository root, run `node contracts/omni-treasury-reserve/integration/run.mjs`.
The default paths select the native Windows Agave validator and prebuilt treasury
SBF under `.runtime/tools/` and `.runtime/treasury-sbf/`. For Linux, pass
`--validator /absolute/path/solana-test-validator --sbf /absolute/path/omni_treasury_reserve.so`.
No RPC override is accepted: the runner owns its validator on loopback. It never contacts public
Solana networks, uses only generated worthless fixture assets and binds loopback.

The current measured outcome is recorded in `VALIDATION.md`. A produced SBF file,
host account checks and simulation alone do not establish executed token custody.

`--short-ledger` moves only the unique validator ledger into the user's temp
directory for a bounded path-length diagnosis. The ordinary output journal and
fixture payer remain under ignored `.runtime/treasury-integration/`. Do not
interpret startup failure as a contract test failure or completion.

## Isolated Linux CI

`.github/workflows/omni-contracts.yml` runs only on
`codex/omni-creator-revenue-20261020` (manual dispatch on that same ref only;
the owner assigns execution/monitoring to the QA agent).
It checks out no submodules, persists no checkout credentials and grants only
`contents: read`. The 30-minute job installs the isolated SDK lock with
`npm ci --prefix scripts/omni-revenue --legacy-peer-deps --ignore-scripts`;
it does not install the application package or use deployment credentials.

Official GitHub release asset digests, retrieved 2026-10-21:

- Agave 4.3.2 Linux x86_64: 84,744,766 bytes,
  `5c9599d7fa397375df69d58e8d4f550ee45463dd6d1ecad9e5a1f053ce8e0933`.
- Platform tools 1.57 Linux x86_64: 531,380,716 bytes,
  `b0f7af104adf726fff2a6a09ea2eb2f2d2965c92295f4d7388c08d140e0c2b00`.

Both downloaded archives must match before extraction/execution. Host tests use
Rust 1.89.0 with locked Cargo dependencies and two build jobs. SBF builds use
explicit platform Rust/LLVM, `--arch v0 --tools-version v1.57 --skip-tools-install
--no-rustup-override -j 2 -- --locked`. Production-default staking and the separate
`dev-fixtures` short-epoch staking binary have different output paths/hashes.
The combined founder/staking runner is a required step; a missing runner fails.

Core is the only public-network fixture read: the read-only helper pins Devnet's
genesis, official Core program and loader, checks pre/post ProgramData bytes,
and hashes the dumped SBF. No owner program is publicly deployed by CI.

The evidence exporter runs even after a failed step. It copies only allowlisted
public JSON receipts/manifests and sanitized build/validator logs; keys, faucet
files, validator ledgers and unrelated runtime files are excluded. Three local
security regressions pass. The first Linux run passed cases001–007 and reached
008, where a test expected ConstraintAddress while the protected vault correctly
failed ConstraintTokenOwner2015. The assertion is corrected. CLI completion now
flushes its report and exits after owned-validator cleanup to avoid reconnect
timers keeping the CI job alive. Fresh execution of those runner fixes is pending
the assigned QA agent; contract custody code was not changed by this repair.
