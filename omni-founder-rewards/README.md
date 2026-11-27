# Founder revenue candidate

This isolated program routes **native SOL already received** by a campaign collector.
Lifetime founder allocation is permanently `floor(total_gross / 10)`, regardless
of claims, NFT transfers or later policy changes. The default remaining split is
65% treasury / 25% staking / 10% founders at full precision. Cumulative arithmetic
preserves all lamports across tiny receipts; independent rounded withdrawals
cannot overdraw a receipt.

This is an implementation candidate, **not a deployed or immutable service**.
No OMNI issuance, fundraising allocation, vesting withdrawal, deployment or
authority revocation is performed by this crate. Existing treasury-reserve and
staking programs retain their own custody constraints.

## Activation boundaries

1. Verify actual Genesis Launch Pool → Raydium CPMM creator-fee recipient routing,
   including a collector PDA recipient and permissionless claims. A docs table,
   fixture or successful compilation does not prove this integration.
2. Independently derive and review the finalized Genesis net-contribution
   snapshot, accounting for withdrawals, refund/floor outcomes and any softcap
   rounding. The fixed funding deadline alone does not prove finalization.
3. Approve the exact snapshot root, expected count/weight, content-addressed logo
   metadata and fixed destinations with the configured threshold signers.
   Production references accept canonical content-addressed IPFS CIDv0/CIDv1
   or Arweave transaction IDs; gateway HTTPS and IPNS are rejected. Queries,
   fragments, encoded/traversing or empty path segments are forbidden.
   `fixture://` is allowed only by the explicit, permanently pinned local-fixture
   flag and must never be used for activation. HTTPS is also limited to that
   explicit local-fixture mode. URI validation does not prove content was uploaded.
4. Prove Core collection/asset CPIs, owner transfers, fee settlement and staking
   atomic rollback on a real validator and then the intended test network.
5. Audit the program and route, obtain explicit owner approval, and revoke the
   verified upgrade authority before advertising immutable enforcement. While
   upgradeable, replacement code could bypass any current restriction.

The approved snapshot is a **provenance trust boundary**: threshold signers must
verify the original chain evidence. This program verifies Merkle membership and
fixed registry totals; it does not independently read every Genesis contribution
or prove the proposed root was complete. Once sealed, the on-chain records,
immutable total weight and actual Core current owners determine all claims.
An off-chain database cannot grant, replace or revoke an entitlement.

## Custody and policy

Initialization requires the actual canonical upgradeable-loader ProgramData
authority **and** at least two distinct configured governor signatures. Governors
and threshold are fixed (2–5 unique nonzero keys, threshold 2–count). This prevents
a public caller from preemptively initializing a predictable collector PDA.
After upgrade authority revocation no new collector can pass this bootstrap.

The collector may receive creator fees while still an unallocated off-curve
system account. Bootstrap therefore uses explicit allocate/assign and charges
the initializer a **full, separate rent reserve**, even if receipts already
exceed rent. Every pre-funded lamport remains pending gross above that reserve;
none is silently consumed as rent. The initialization event reports this amount.
The first permissionless settlement applies the same fixed founder10% rule.

Future fundraising campaigns must reuse this **original sealed founding
collector** as their fee recipient. A new campaign's Genesis identity does not
create a new founder registry or dilute/replace existing NFT rights.

Treasury recipient and canonical staking reward vault are pinned forever.
Governors can only select a strictly later policy version and prospective
staking basis points `0..9000` within the remaining 90%. They cannot change the
founder 10%, root, registry weights, recipients or governors. Every pending
receipt settles under the old version before a version change. Each version
has its own cumulative nonfounder rounding accumulator.

Each settlement excludes collector rent, then drains the actual pending SOL to
the three destinations. It signs a `record_rewards()` CPI to the fixed staking
program immediately after transferring the staking share. A missing/stale epoch,
uncaught-up staking checkpoint or failed CPI rolls back the complete settlement.
Permissionless staking checkpoint/epoch preparation must therefore precede it.
Zero staking allocation skips the CPI. No treasury or founder withdrawal can
skip pending receipt settlement. Repeated settlement without new income is a
zero-income no-op. Native donations are treated as revenue; token/wSOL balances
are never counted. A wSOL provider requires an independently verified unwrap
path before its native receipt can be distributed.

Founder escrow excludes its own rent and must cover all allocated-but-unclaimed
founder rewards. Donations to that vault do not increase NFT entitlements.
There is no admin sweep, close or recovery instruction for either collector or
founder escrow. Treasury expenses use the fixed treasury recipient's separate
approved withdrawal policy; this crate cannot spend staking principal or vesting.

## Founder NFT registry

Collection name is `OMNI — Founder's Collection`. Each positive original final
contribution receives exactly one deterministic Core asset and one registry
record, keyed by original wallet. Official Core CPIs create the collection and
assets with ImmutableMetadata and AddBlocker plugins, plugin authority `None`;
no freeze, transfer or burn delegate is installed. Owners can freely transfer
assets. An owner may voluntarily burn an NFT; there is no replacement-mint path
and its abandoned entitlement stays protected in escrow.

The snapshot root can be approved once after the fixed funding end. Minting is
permissionless with a valid proof; the asset's initial owner is always the
proved original wallet, regardless of rent payer. Sealing requires **exactly**
the approved positive weight and count. A sealed collection cannot receive new
reward-bearing entitlements through this program.

Claim entitlement is
`floor(total_founder_allocated * nft_weight / fixed_total_weight) - nft_claimed`.
The asset's current owner must sign. Exact registry NFT, actual Core program
ownership, Core collection membership, pinned collection authority and immutable
URI digest are checked each time. Claimed debt stays attached to the NFT record:
a new owner receives all unclaimed rewards; the old owner is denied. No OMNI
balance, membership purchase or staking position is required. Claim replay pays
zero. Individual floor remainders remain in protected escrow until later income.

## Instructions and ordered accounts

All instructions use Anchor's standard 8-byte discriminator. Integers are Borsh
little-endian. `S` means transaction signer, `W` means writable; accounts not
marked are readonly. Governance approvals also include additional configured
governors as signer remaining accounts; duplicate metas do not increase approval.

| Instruction | Ordered accounts |
| --- | --- |
| `initialize(args)` | initializer(S,W), program, canonicalProgramData, collector(W,new), founderVault(W,new), systemProgram, additional governor signers |
| `create_collection()` | authority(S,W), collector(W), collection(W,new), officialCoreProgram, systemProgram, additional governor signers |
| `approve_founding_root(args)` | authority(S), collector(W), additional governor signers |
| `mint_founder(args)` | payer(S,W), collector(W), originalWallet, collection(W), founderRecord(W,new), asset(W,new), officialCoreProgram, systemProgram |
| `seal_founding()` | authority(S), collector(W), additional governor signers |
| `settle_revenue()` | collector(W), founderVault(W), treasuryReceiver(W), stakingRewardVault(W), stakingConfig(W), currentStakingEpoch(W), stakingProgram |
| `change_revenue_policy(version:u64,staking_bps:u16)` | authority(S), the complete ordered settlement accounts, additional governor signers |
| `claim_founder_rewards()` | currentOwner(S,W), the complete ordered settlement accounts, founderRecord(W), asset, collection |

Initialization args order: genesis Pubkey, campaign `[u8;32]`, funding_end i64,
treasury_receiver Pubkey, staking_receiver Pubkey, governors Vec<Pubkey>,
threshold u8, collection_uri String, fixture_metadata bool. Root args order:
root `[u8;32]`, expected_weight u64, expected_count u32. Mint args order:
contribution u64, metadata_uri String, proof Vec<[u8;32]> (at most 32 siblings).

Staking CPI is `record_rewards()` with no args: collector(S,readonly),
stakingConfig(W), currentEpoch(W), stakingRewardVault(W). Collector signs with
its canonical PDA seeds. No user-selected program or delayed accounting is used.

Program: `HfhZahh76pAcwYYxCHRmnknhrkK4QQyxNbnHpQiT7XW7`.
Staking program: `tDFfxXzjfGoFadDP664DzNEfuwzKbTQJSDkMc3a7MFY`.

## PDA and proof contracts

| Account | Seeds (under this program unless specified) |
| --- | --- |
| Collector | `"collector", genesisPubkey` |
| Founder escrow | `"founder-vault", collectorPubkey` |
| Core collection | `"collection", collectorPubkey` |
| Founder record | `"founder", collectorPubkey, originalWalletPubkey` |
| Core asset | `"asset", collectorPubkey, originalWalletPubkey` |
| Staking config | `"staking", genesisPubkey` under fixed staking program |
| Staking vault | `"staking-rewards", genesisPubkey` under fixed staking program |

Leaf SHA256 input concatenates: ASCII `OMNI_FOUNDER_V1`, collector32, genesis32,
campaign32, originalWallet32, contribution u64LE, SHA256(metadata URI UTF8)32,
assetPDA32. Every internal node is SHA256(ASCII `OMNI_FOUNDER_NODE_V1` followed by
the lexicographically smaller child32 then larger child32). The proof folds
siblings from leaf to root. Singleton proofs are empty. Snapshot construction
must document its chosen tree shape and provide each valid leaf's exact proof.

## Account byte offsets

Offsets include the Anchor discriminator. Accounts have fixed allocated maximum
size; collection URI is a bounded Borsh String. Client parsers must verify owner,
discriminator and account length as well as offsets.

| Collector field | Offset/type |
| --- | --- |
| genesis / campaign / funding_end | 8 Pubkey / 40 bytes32 / 72 i64 |
| collection / treasury / stakingReceiver | 80 / 112 / 144 Pubkey |
| governors | 176, five Pubkeys (160 bytes) |
| governorCount / threshold / collectorBump / founderVaultBump / collectionBump | 336 / 337 / 338 / 339 / 340 u8 |
| sealed / rootSet / collectionCreated / fixtureMetadata | 341 / 342 / 343 / 344 bool |
| root / expectedWeight / expectedCount | 345 bytes32 / 377 u64 / 385 u32 |
| mintedWeight / mintedCount / founderClaimed | 389 u64 / 397 u32 / 401 u64 |
| gross / founderAllocated / stakingAllocated / treasuryAllocated | 409 / 417 / 425 / 433 u64 |
| policyVersion / stakingBps | 441 u64 / 449 u16 |
| versionNonFounder / versionStaking | 451 / 459 u64 |
| URI length / URI bytes | 467 u32 / 471, at most 200 bytes |

Collector maximum size: **671 bytes**. Founder escrow: **40 bytes**, collector
Pubkey at8. FounderRecord: **153 bytes**, collector8, originalWallet40, asset72,
weight104u64, claimed112u64, URIhash120bytes32, bump152u8.

## Focused local checks

From repository root, use Rust1.89 for host dependency compatibility:
`cargo +1.89 test --locked --manifest-path contracts/omni-founder-rewards/Cargo.toml`.
Retain the lockfile. SBF build uses the installed Agave platform tools and an
ignored output directory. Measured results and remaining acceptance gates are
recorded in `VALIDATION.md`.

The nine actual signed transaction cases and Linux runner are indexed under
`integration/`. Their source defines real execution; only a completed retained
Linux result establishes they passed. The Windows validator startup failure
establishes no chain-case coverage.
