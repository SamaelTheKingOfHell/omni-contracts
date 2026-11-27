# Custom launch and community execution harness

- `run.mjs`: Explicit Linux-only tester entry point; verifies the separately fingerprinted repair candidate, owns one native validator, flushes reports/logs and terminates its CLI without lingering RPC reconnect timers.
- `run-wsl.sh`: Uses the existing pinned Linux Node/validator tools; no installs, Windows executable fallback, test dispatch or network override.
- `runtime.mjs`: Actual signed-transaction receipts, chain-only rejection checks and exact account/balance readbacks.
- `fixtures.mjs`: Fresh disposable local wallets/mints, governed reserve and custom launch setup; no public funds or existing keys.
- `community-cases.mjs`: Real graduation, threshold/time, custody, Merkle-sum, wallet isolation and permanent receipt scenarios; COMM-04 records residual inventory and COMM-05 permits exactly one successful proposal nonce advance while preserving all other custody fields.
- `README.md`: Tester invocation, artifact identity, isolated inputs and unexecuted acceptance boundaries.

Creating or syntax-checking these files does not start the validator or run QA.
