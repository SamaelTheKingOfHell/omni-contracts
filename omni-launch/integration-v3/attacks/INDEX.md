# Independent v3 attack round (26 November 2026)

Attack scripts for the K1 to K7 round in `docs/qa/contract-attack-20261121/` (report: `CONTRACT_ATTACK_REPORT.md`). LOCAL validator only, throwaway keys only; nothing here touches Devnet custody or mainnet.

- `serve.sh`: WSL validator for the round. Loads the exact Devnet v3 bytes (read-only dump, SHA-256 `5b4649d0…` checked before start), the deployed metadata, treasury-reserve and quote-rewards programs, and the CPI wrapper at `CPiWrapper1111111111111111111111111111111111`. Stops when `~/.cache/omni-v3-harness/stop` exists.
- `lib.mjs`: shared helpers:
  - immutable local test USDT;
  - full launches with the approved terms and their own local governors (so a second launch can supply substituted accounts);
  - send, replay and concurrency helpers;
  - vault snapshots and solvency invariants.
- `attacks.mjs`: the round itself:
  - K1 to K7;
  - CPI-wrapper loops;
  - account aliasing in graduation, forward-fees, compound and team release;
  - stop and resume edges in the pool phase;
  - donations;
  - graduation races.

  Usage: `node attacks.mjs http://127.0.0.1:18979 evidence/attack-report.json`.
- `cpi-wrapper/`: attack-only native program that re-invokes one instruction of a target program N times through CPI:
  - `src/lib.rs`: the program;
  - `Cargo.toml`: its manifest;
  - `build.sh`: offline build with the repository's Solana tools.
- `evidence/`: the run's results:
  - `attack-report.json`: every case with its signatures and balances;
  - `attack-run.log`: console output;
  - `programs.sha256`: hashes of the programs loaded into the validator.
