# Custom OMNI Jupiter adapter candidate

This host-only Apache-2.0 crate implements the official `Amm` trait and reuses
`omni-curve-core`, the exact Rust kernel used by the deployed-candidate swaps.
It performs no RPC, signing or submission. A keyed account must include explicit
`params.programId`; ticker/name discovery never authenticates a program. The
integration owner must pin approved immutable executable identities separately.

The upstream interface is pinned to commit
`70f56e0495b7c818e4c38e37b2007656892ca2a1` (interface package 0.7.0).
That source version is not published as crates.io 0.7.0 at preparation time;
the exact Git revision and committed lockfile are intentional.

`get_accounts_to_update` names all ten cached accounts. `update` verifies exact
Launch v2 owner/discriminator/PDA/layout, fee accounting, six-decimal classic
mints, null OMNI mint/freeze authorities, canonical custody and backing before
enabling quotes. Donated balances never enter pricing. Failed refresh removes
readiness. No source call is made during quoting or account-meta construction.

Both pool directions and curve sells support ExactIn. Native curve buys take a
**maximum** input and retain change in the user account. The adapter rejects any
quote whose actual input differs from the requested input, including terminal
partial fills. Obtain the native consumed amount through `scripts/omni-market`
and requote it before proposing ExactIn routing. Do not misreport the maximum
debit as an actual token delta. ExactOut is unsupported.

`Swap::Placeholder` contains only `[phase, sellFlag]`. `encode_native` produces
the actual Anchor discriminator and amount/output-floor/deadline. Account metas
are in native order, without a leading program-ID account. A future approved
Jupiter encoder must preserve both user bounds; this source does not install an
encoder into Jupiter's routing program.

Compiler check (not QA):

```sh
cargo check --locked --manifest-path contracts/omni-jupiter-adapter/Cargo.toml --tests
```

The consolidated QA round must execute the authored host cases and official
LiteSVM quote/execution parity with authentic snapshots and current SBFs: curve
buy/sell, normalized maximum-input buy, terminal partial rejection, graduated
pool buy/sell, policy/dust boundaries, donated balances and rejected custody.
Use the official test kit's `PoolSnapshot::from_accounts` path to preserve the
explicit approved-program params. No snapshot, live liquidity or parity result
is fabricated by preparation. See the
[official integration guide](https://developers.jup.ag/docs/swap/routing/amm/integration)
and [test-kit contract](https://github.com/jup-ag/jupiter-amm-interface/tree/70f56e0495b7c818e4c38e37b2007656892ca2a1/test-kit).

Jupiter submission needs the parity evidence, forkable SDK, independent audit and
provider review. Chart-provider custom-program decoding/admission is a separate
gate. Neither listings nor automatic pre-graduation routing are promised.
