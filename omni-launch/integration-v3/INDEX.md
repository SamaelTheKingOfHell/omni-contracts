# Launch v3 local-validator flow and attack tests

- `run.sh`: WSL runner:
  - loads the deployed Devnet v3 bytes, refused unless the SHA-256 is the deployed one (`--local-build` tests a build of this checkout, labelled in `PROGRAM_SOURCE`);
  - reads the deployed metadata, treasury-reserve, quote-rewards and Metaplex Core programs from Devnet (read-only dumps);
  - `--so <file> [--rehearsal-timing]` tests exactly the given bytes (a verified build before it is deployed);
  - starts a fresh local validator with all four;
  - runs `cases.mjs`, or with `--serve` keeps the validator up for Windows Node until a stop file appears.
- `cases.mjs`: Setup with the approved terms and throwaway local governors and wallets, then:
  - 23 curve attack and guard cases;
  - selling out the curve through capped buys, then graduation;
  - pool cases;
  - seeded random pool trading;
  - solvency invariants after every successful trade.
- `forced-cases.mjs`: Forced graduation and wind-down on a fresh launch (needs `run.sh --local-build --rehearsal-timing`, 60-second notice): who may announce and when, buys stopped and sells open, the exact pool amounts, the burns, the earned team, community and GPU shares, and the team release.
- `founder-transfer-cases.mjs`: Founder NFT rewards follow the NFT: the whole Founder cycle on a fresh launch, then real Metaplex Core transfers A to C to D, checking who may claim and that nothing is lost or paid twice.
- `attacks/`: independent attack round (exact Devnet bytes, CPI wrapper, K1 to K7); see its INDEX.md.
