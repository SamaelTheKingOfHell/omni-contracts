# Program source

- `lib.rs`: Declared program identity and instruction entry points.
- `state.rs`: Bounded collector/registry accounts and initialization/root arguments.
- `contexts.rs`: PDA, ownership, signer and fixed-destination Anchor account contracts.
- `governance.rs`: Fixed unique threshold signers and approved initialization.
- `bootstrap.rs`: Explicit full-rent initialization preserving every pre-funded collector receipt.
- `metadata_uri.rs`: Content-addressed production CID/Arweave validation and canonical path restrictions.
- `registry.rs`: Domain-separated immutable-root proof, mint accounting and exact seal.
- `core_assets.rs`: Official Core CPI minting and current-owner/collection validation.
- `revenue.rs`: Actual native receipt settlement, atomic staking recording and NFT-debt claims.
- `errors.rs`: Closed program failures.
