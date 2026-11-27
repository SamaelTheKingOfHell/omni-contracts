# Treasury reserve executed-runtime attempt — 2026-10-21

Status: **BLOCKED before validator RPC startup. Zero program transactions ran.**

The supplied SBF was independently hashed and matched the prior build:
`4e0847deadef2a339087faaca4b12f275fd4fba6017c7385d64b53e08474b979`
(297,096 bytes, program `A1cB1hrn7bVkisuFq3ZmrTvz8oa7UvXr9oj7UWMtEcaU`).
Native `solana-test-validator.exe --version` reports Agave 4.3.2.

Two fresh isolated starts used loopback RPC 18999, unique ledger directories,
one PubSub worker, Rayon environment limits of two, a 100,000-shred blockstore
limit, generated fixture payer and the preloaded SBF. Both exited with code 1:

> Error checking to unpack genesis archive: IO error: Access is denied. (os error 5)

The first attempt used the repository's ignored runtime ledger; the second used
a shorter user-temp path without spaces. The identical failure on both paths
does not establish its underlying Windows cause. No administrator escalation,
host/virtualization change, permission change or public-network fallback was made.
Both owned validator processes exited; no unrelated processes were stopped.

Retained ignored evidence:

- `.runtime/treasury-integration/20261021T081437887Z/result.json` and validator logs.
- `.runtime/treasury-integration/20261021T081514521Z/result.json` and validator logs.

The first error was emitted to stderr and the second to stdout. Both manifests
retain exact arguments, executable PID, timestamps, SBF digest and empty case lists.
Generated keys and ledger faucet keys remain outside versioned source.

## Prepared execution suite

`run.mjs`, `client.mjs` and `suite.mjs` pass Node syntax checks. The runner stops
its own validator in `finally`, collects actual confirmed transaction errors/logs,
and does not count preflight simulations as executed rejection evidence.
The twelve planned scenarios have **not executed**:

1. Invalid threshold/duplicate governors and mutable mint reject with atomic init rollback.
2. Fixed-supply classic mint, actual reserve custody and token deposit.
3. Draft consumes no approval/reservation and cannot execute.
4. Unsigned and foreign approval reject.
5. Repeated signed approval is idempotent, with unchanged bitmap/reservation.
6. Distinct quorum reserves exact amount and enforces post-quorum delay.
7. Competing proposal cannot overcommit; failed final approval rolls back its bit.
8. Substitute recipient, owner, mint and protected token source reject.
9. Exact checked SPL transfer executes once; replay cannot pay twice.
10. Expired approval cannot execute and releases its reservation only once.
11. A later fundraising allocation requires a new explicit quorum.
12. Supply/authority and independent protected token balances remain unchanged.

The protected fixture ATA represents an unrelated custody account, not an
executed existing membership or vesting contract. Their separate program-level
obligations need independent integration evidence; this runner does not claim it.

## Next action

The bounded follow-up reproduced a Windows directory-open portability issue:
ordinary Rust `File::open(directory)` returns the same os5 error, while an open
with Windows backup-semantics flags succeeds without privileges. Official Agave
4.3.2 extraction uses that ordinary directory open; its required archive self-check
runs before bootstrap key persistence. No supported pre-extracted bypass was
found. Official current LiteSVM Node targets omit Windows. The central research
`knowledge/research/omnilore-creator-revenue/WINDOWS_VALIDATOR_DIAGNOSTIC_20261021.md`
retains versioned primary sources, the probe result and the limits of this
diagnosis. No extra validator start or public deployment was performed.

An isolated Linux CI fallback is now authored, with explicit validator/SBF paths,
verified official Linux archive digests, all contract host/SBF builds and required
treasury plus founder/staking runtime suites. Its evidence export security tests
pass locally; actual CI/runtime execution remains pending parent review and branch
push. See `README.md`; no runtime outcome is upgraded by adding the workflow.

Resolve the native validator's archive-startup error or run this same suite on a
supported isolated validator host. Re-run with
`node contracts/omni-treasury-reserve/integration/run.mjs` (or `--short-ledger`).
Retain `result.json`, all transaction receipts and actual state/balance readbacks.
Keep the previously measured 24 host tests and SBF compilation separate from this
blocked runtime partition. No public deployment or upgrade-authority revocation
was performed or justified by these attempts.
