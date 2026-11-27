# OMNI contracts

The Solana programs behind the OMNI token launch for [Omnilore](https://omnilore.ink), published so anyone can read
them and check that a deployed program is exactly this code.

- **Source commit:** `5272caeb213bb7e79efc7bb43c3fcd11cd531d9d` of the private Omnilore repository (`contracts/`).
- **Programs:** `omni-launch` (bonding curve, pool, funding-only guards, forced graduation and wind-down),
  `omni-curve-core` (curve and pool arithmetic), `omni-treasury-reserve` (governed reserves), `omni-quote-rewards`,
  `omni-founder-rewards`, `omni-gpu-release` and supporting crates. Each folder has an `INDEX.md`.
- **Not deployed on mainnet.** Development deployments live on Solana Devnet. The mainnet programs will be deployed
  immutable from a verified build of a commit of this repository; its hash will be published with the addresses.
- **Tests:** `cargo test` in each crate. The local-validator harnesses under `omni-launch/integration*` also use
  the app's instruction builders, which are not published here.
- **No external audit.** The contracts were tested by unit, randomized and local-validator tests and by separate
  review and attack rounds. Testing lowers risk but cannot prove the absence of bugs.

All rights reserved unless a licence file says otherwise.
