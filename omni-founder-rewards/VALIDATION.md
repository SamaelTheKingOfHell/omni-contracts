# Founder program validation — 2026-10-21

## Returned runtime failure and repair candidate

WSL run `20261021T134224723Z`, reported source `52c3317`, actually passed
BOOTSTRAP-01 and failed CORE-01 at `mint-founder-alice`: Core custom29/0x1d.
The remaining seven cases were not reached. Real payout, transfer inheritance,
staking and rollback acceptance therefore remain pending.

The repair removes the explicit asset update authority from `CreateV2` while
retaining its collection and authorized collector signer. Core assets inherit
the collection authority. Collection creation still supplies its own update
authority; owner/collection/URI validation and immutable plugins are unchanged.

The repair builds successfully with the same native Windows pinned SBF tools:
`.runtime/founder-sbf-core-fix/omni_founder_rewards.so`, **470,376 bytes**,
SHA256 `d236389de96077a39b687f6c94ddb726e4c70b063f6a76110d86f42bb2af4953`.
Build log: `.runtime/founder-sbf-core-fix-build.log`. This is a compilation result,
not a passing retest. No validator, QA suite or CI was started for this repair.
The historical binaries below are preserved and must not substitute for it.
Repair source: `3332d104a9ecea3b724790b80e414c9183a20f10`.
See `docs/qa/creator-revenue/CONTRACT_REPAIR_REVIEW_20261021.md` for the evidence
reconciliation and `docs/QA_OMNI_CORE_REPAIR_HANDOFF_20261021.md` for the rerun.

## Measured implementation checks

| Check | Result |
| --- | --- |
| `cargo +1.89 check --locked` | PASS |
| `cargo +1.89 test --locked` | PASS: 16 focused host tests + declared program ID test (17 total), zero failures |
| `cargo +1.89 clippy --all-targets --locked -- -D warnings` | PASS |
| `cargo +1.89 fmt -- --check` | PASS |
| Native Windows Agave `cargo-build-sbf`, platform-tools1.57, architecture v0, `--locked` | PASS, no stack-overflow diagnostics |
| Source/test module size | Maximum254 lines, all below300 |

Commands use `--manifest-path contracts/omni-founder-rewards/Cargo.toml` from
repository root. Isolated ignored target/output folders were used. The SBF tool
warned that `cdylib` + `lib` prevents its LTO optimization; both are intentionally
retained for executable output and host tests. No SBF correctness or acceptance
claim is inferred from this optimization warning.

Pre-URI-hardening candidate binary: **459,808 bytes** (historical only; source
was subsequently tightened to content-addressed production URIs and requires
the CI SBF rebuild before use).
SHA256: `4346993d8cdc7e65f69dc337887883cf276b0c3b5dc39216dcca24b8d3db6535`.

The final URI-hardened source was subsequently rebuilt successfully on Windows,
using the same pinned tools and v0 architecture. Historical failed execution input:
`.runtime/founder-sbf-final/omni_founder_rewards.so`, SHA256
`683564f585c6f2d296e725b04478584cbe8db98b96bd2015ca42a532523d09d1`.
Linux CI also built this source, with its own recorded platform-specific output
digest. Neither build is a passed Core/staking execution result.
Lockfile SHA256:
`f6974976ff767d31ea25725a464e2b93a43761e7b82955fb701d9d43b86fed61`.
Direct dependencies are Anchor0.32.1, Core0.11.2, Solana-program2.2.1 and the
sibling no-dependency revenue arithmetic crate; the lockfile pins transitives.

Retained local logs: `.runtime/founder-host-tests.log`,
`.runtime/founder-clippy.log`, `.runtime/founder-sbf-build.log`.
Binary: `.runtime/founder-sbf/omni_founder_rewards.so`.
The SBF builder automatically generated an ignored random build keypair. It is
**not** the deployment key for the declared `HfhZahh…` program identity and must
not be used as such. No private key was read by this implementation task.

## What the host checks establish

- Unique 2–5 governor configuration, minimum2 threshold, no duplicate-signature
  inflation, and actual unsigned AccountInfo rejection.
- Explicit local metadata fixtures and bounded URI inputs; production CIDv0
  multihash/CIDv1 base32/Arweave validation; mutable HTTPS/IPNS, invalid digest
  encodings, query/fragment/traversal rejection. Upload evidence remains separate.
- Leaf binding across collector/genesis/campaign/original-wallet/contribution/
  URI/asset, sorted node domains, bounded/tampered proofs and singleton proofs.
- Fixed funding end, one root approval, positive feasible snapshot totals,
  exact mint count/weight, pre-seal restrictions and no post-seal issuance.
- Parsing actual Core account byte layouts, wrong program owner/asset/collection/
  update authority rejection, current-owner change/old-owner denial, URI digest.
- Rent subtraction and underflow rejection, byte offsets for Collector and
  FounderRecord, canonical PDA scoping and settlement account privileges.
- Full initializer-funded rent preserves0/1/9/10/11-lamport, rent-boundary and
  1SOL pre-funded receipts; cumulative founder allocation retains `floor(gross/10)`.
  Overflow of prefund plus full rent fails closed.

These are deterministic controlled host fixtures. The sibling revenue core has
its own arithmetic/property suite; its checks are separate from these17 tests.

## Required acceptance before any deployment

No deployment, NFT mint, mainnet transaction, public allocation or authority
revocation was performed by this task. The following remain mandatory:

1. Actual Genesis Launch Pool→Raydium creator-reward claim into the original
   collector PDA, retained upstream recipient/authority proof and no redirect.
   Later fundraising campaigns must route to the **same original collector**.
2. Validator test of canonical ProgramData bootstrap, attacker-first init denial,
   repeated init denial, signer-threshold rejection and revoked-authority denial.
3. Actual system-CPI init of an unallocated **pre-funded collector**, proving
   full separate rent preservation, exact first distribution and no replay payout.
4. Actual Core collection/asset CPIs and plugins, wrong proof rejection, exact
   seal, forbidden later mint, real wallet transfer, prior-owner denial and
   new-owner unclaimed reward inheritance. Host-mutated owner fixtures are not
   evidence a real Core transfer succeeded.
5. Real staking sibling integration: transfer+record atomicity; valid epoch
   assignment; stale/missing/catch-up failure rollback; zero-staker rollover;
   concurrent claims; no principal or prior obligation leakage.
6. Finalized/refund-adjusted Genesis snapshot reconciliation and explicit
   authorized snapshot/root/metadata approvals. Merkle validity alone does not
   establish eligibility or completeness.
7. Independent review/audit and explicit owner approval for any immutable
   deployment or upgrade-authority revocation. The code must not be advertised
   immutable while its upgrade authority remains active.

This candidate enforces no new-token minting or treasury campaign authorization
itself; those belong to the separately reviewed existing-token treasury reserve.

## Real integration runner status

`integration/run.mjs` implements nine actual transaction cases covering Core
mint/plugins/transfer/current-owner claims, prior NFT debt, immutable registry,
prefunding, cumulative fixed10%, atomic staking rollback, prospective policies,
actual SPL principal, runtime token-seconds and historical rewards/rollover.
All JavaScript modules passed syntax checks. Windows run
`20261021T084029165Z` failed before RPC with genesis-unpack OS error5: **zero
chain cases executed**. Required Linux CI executes the suite and retains actual
transaction receipts; no historical startup failure is counted as coverage.
