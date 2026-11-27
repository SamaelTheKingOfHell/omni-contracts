# Tester-owned custom community execution

Gemini retained43/43passing host tests and subsequently executed the Linux
validator successfully: four chain cases passed, COMM-05 failed on a test nonce
expectation, and six later cases were not reached. Sixteen journaled receipts
contain eight successes and eight expected on-chain rejections. This separate
repair preserves the complete custody comparison, permits only the successful
proposal's one nonce increment and fixes CLI shutdown after report/log flushing.
The repair has syntax/static checks only; the primary has started no validator
or tests. See `docs/QA_OMNI_CHAIN_REPAIR_HANDOFF_20261021.md`.

Use the unified handoff under `docs/` for the exact frozen source and output
requirements. From this repository root in **WSL Ubuntu Bash**, explicitly run:

```bash
bash contracts/omni-launch/integration/run-wsl.sh
```

The shell entry point uses existing Linux Node22.21.1 and the native Linux
validator under `$HOME/.local/share/omnilore-tools/`. The observed validator is
Agave4.3.0, not the failed Windows4.3.2 build. There is no Windows fallback,
installer, endpoint/key override or public RPC. Linux dependencies imported
successfully in preparation; the optional bigint binding used its JavaScript
fallback. That observation is not chain execution or startup acceptance.

The Node runner verifies `docs/OMNI_COMMUNITY_CHAIN_REPAIR_BUILD_20261021.json`, including
both exact SBFs and current source hashes. Older manifests stay unchanged.
The ledger lives in a fresh directory under
`$HOME/.local/state/omnilore-qa/community-integration/<UTC>/`, outside the
Windows-mounted checkout. A redirected runtime path or non-ext4 filesystem
fails closed. The source and binaries may be read from `/mnt/d`; the ledger
must be on the native Linux home filesystem. Do not copy or reuse old ledgers.

Only loopback RPC18979/pubsub18980, faucet18981, gossip18982 and dynamic
19200–19230 are used. Existing primary-port occupancy aborts preflight; no
existing process is stopped. The runner owns one direct Linux child, records
its PID and exit, and terminates only that child. Keep and report setup failures;
do not bypass checks, kill by port, alter permissions broadly or repeatedly retry.
Shutdown waits for the owned child's exit and stdio close, escalates only that
child after a bounded SIGTERM grace period, and fails if closure is unobserved.
It awaits log completion and report persistence, flushes its stdout summary, then
exits its standalone CLI so lingering web3 reconnect timers cannot keep it alive.
The next tester must verify termination for the actual observed outcome (PASS
or FAIL); these source changes alone do not prove a leak-free run. Active-run
interrupt recovery is not accepted by this post-report shutdown repair.

The eleven `COMM-01`–`COMM-11` cases cover fixed-supply custody, bootstrap
signatures, pre-graduation fences, terminal buy/change and actual pool funding,
threshold/delay, stale reserve quotes, owner/recipient/sum-proof isolation,
complete claims/replay, separate competition budgets, donations/overspending
and canonical governed team release. Critical rejection codes are checked.
A proposal/approve/activate transaction cannot mature its positive delay in that
same transaction; accepted activation later waits on actual Clock.

Fixture values are1billionOMNI,12%sale cap,400mquest/300mcompetition budgets,
8-seconddelay and arbitrary exact awards. They are not production economics.
The quote mint is not USDT. Disposable wallets exist only in process memory;
generated validator data stays in the isolated Linux runtime directory. Quest
amounts test settlement rather than the geometric conversion formula.

An intentional competition duplicate remains unclaimable after the quest
receipt is used;5fixtureOMNI remains permanently committed. Do not call the batch
fully paid or add a reclaim. The publisher must prevent such duplicates before
real activation. All other original inventory and unpaid debts stay backed.

`report.json` retains Linux/Node/executable/filesystem metadata, exact candidate
artifacts, local genesis, public identities, every case, critical signed receipts,
logs/errors/compute usage and owned-process shutdown. An environment error is
not a security PASS. After a fail-fast stop, later cases remain NOT_RUN.
SPL setup helper transactions are not all individually journaled; resulting
mint/token states and faucet signature are read back/retained.

Copy only public reports/logs/evidence to the canonical universal QA run folder.
Do not export the ledger, generated keys or wallet files. Carry the already
passing43host tests; do not repeat them unless source drift or a concrete new
failure justifies it. This round does not accept app point settlement, automatic
quest calculation, fee payouts, staking, Founder issuance, provider admission,
production parameters or Mainnet readiness.
