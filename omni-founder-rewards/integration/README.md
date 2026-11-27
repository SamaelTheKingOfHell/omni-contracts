# Real local-validator founder and staking integration

`run.mjs` executes real signed transactions against an owned loopback validator.
It loads both candidate SBF programs through the upgradeable loader with an
explicit controlled upgrade authority, plus the **actual official Core SBF**
obtained by read-only Devnet dump. Core is mandatory: missing binaries or
provider failures fail the run, never skip acceptance.

Run from repository root after installing the locked isolated SDK packages:

```sh
node contracts/omni-founder-rewards/integration/run.mjs \
  --validator /path/to/solana-test-validator \
  --founder-sbf /path/to/omni_founder_rewards.so \
  --staking-sbf /path/to/dev-fixtures/omni_staking_rewards.so \
  --core-sbf /path/to/read-only-devnet-core.so
```

The staking binary must be separately compiled with `--features dev-fixtures`.
The suite initializes **4-second controlled epochs**. It never changes the
production604800-second restriction and retains the distinct input binary hash.
Fixtures supply an official-layout serialized Genesis account, a six-decimal
classic mint with no mint/freeze authorities, existing owner token balances and
deterministic local-only wallets. They establish no public Genesis eligibility,
fundraising outcome, public wallet access or actual live fee provenance.

No public deployment, mint, spending or authority revocation is performed. Only
the CI fetch step reads public Devnet Core program state. Default RPC is
`http://127.0.0.1:18899`; `OMNI_VALIDATOR_RPC_PORT` can change its port, never its
host. The runner owns its validator child, uses a private short temporary ledger
and terminates that child on completion/failure. A10-minute hard bound and
bounded checkpoint/receipt loops prevent open-ended runs.

## Nine concrete executed case definitions

| Case | Actual transactions and assertions |
| --- | --- |
| BOOTSTRAP-01 | Actual canonical ProgramData bootstrap; outsider/repeated init rejection; full separate initializer rent preserves the complete pre-funded collector gross. |
| CORE-01 | Official Core collection and two real asset mint CPIs; actual ImmutableMetadata/AddBlocker plugins; wrong proof, root replacement, early seal and later extra-NFT rejection; exact positive registry seal. |
| REVENUE-01 | First pre-funded distribution and repeated1/9/13/17/99-lamport receipts; cumulative fixed10%, conservation, staking ledger reconciliation and zero-income replay. |
| REVENUE-02 | Wrong staking epoch makes the actual transfer+signed CPI fail; all four destination balances and collector counters roll back; pending gross remains recoverable. |
| REVENUE-03 | A real original-owner payout establishes nonzero NFT debt; single-governor rejection; pending income settles before prospective policy change; old debt preserved, future45/45/10 verified. |
| CORE-02 | Actual official Core Alice→Carol transfer; old-owner and counterfeit-asset rejection; new owner receives exactly the remaining entitlement after prior NFT debt; replay pays zero and no stake/OMNI is required. |
| STAKING-01 | Actual checked SPL deposits at distinct runtime timestamps; exact u128 token-seconds for both positions and total denominator; later entry earns less than a full epoch. |
| STAKING-02 | Actual complete principal return before historical reward claim; exact prorata SOL payout, replay rejection, both owner payouts and full principal restoration. |
| STAKING-03 | A real previously funded zero-weight epoch finalizes with zero budget after rollover; recorded=claimed+unpaid, and actual escrow covers all prior unpaid obligations plus rent. |

The table defines runnable assertions; only cases retained as `PASS` in a
completed run's result count as coverage. Failure before readiness executes
**zero** chain cases. A host fake owner or marked PDA signer is never substituted
for the actual Core transfer or signed fee-router CPI.

## Evidence and current execution limit

Every run writes `.runtime/founder-staking-integration/<UTC>/result.json`,
`manifest.json`, `validator.stdout.log` and `validator.stderr.log`. The result
contains the complete actual transaction signature/slot/error/log ledger and
per-case assertions. Signatures are retained immediately on submission;
expected failures require a confirmed actual transaction receipt with
`meta.err`, including when web3 confirmation throws raw instruction errors.
RPC outages and missing receipts cannot pass negative cases. CI exports only
these allowlisted public files; private fixture accounts and validator ledger
are never uploaded.

On2026-10-21 the supplied Windows validator could not start: genesis archive
unpacking failed with OS error5 before RPC, including a short temporary ledger.
Run `20261021T084029165Z` retains that blocker and **zero executed cases**.
The actual official Core read-only dump succeeded (855888bytes,
SHA256 `7e033fd24ce189d9e7dc2600152c6c88ce80d662deeeb7ecc64f0c8437867cf7`).
All JavaScript modules passed syntax checks. The first Linux CI run built all
contracts, but a treasury-runner assertion stopped the job before this suite.
WSL2 is now operational. The owner assigned further execution and monitoring
to other QA agents; use `docs/QA_OMNI_CONTRACTS_EXECUTION_HANDOFF_20261021.md`.
The CLI now flushes report/log streams and exits after owned-validator cleanup;
that lifecycle repair still needs runtime verification. No combined-case pass
is claimed from prepared code or successful compilation.
