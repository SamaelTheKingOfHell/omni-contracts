# OMNI treasury reserve — isolated development program

This program makes already-unlocked OMNI held in a dedicated treasury ATA
available for later, individually approved fundraising campaigns. It never
mints tokens and has no instruction to touch founder revenue, earned staking,
community reward reserves, membership positions or vesting contracts.

## Approval and custody contract

The config is namespaced by initializer and immutable mint; a new config cannot
impersonate an established one. Bootstrap requires a classic SPL mint with six
decimals and no mint/freeze authority. The canonical reserve PDA's ATA accepts
only the configured mint. At least two distinct signers are required; there are
at most eight. This program exposes no signer or threshold edit instruction.

A configured signer proposes exact campaign ID/terms digest, mint, receiver token
account/owner, amount, not-before, expiry and the next nonce. Proposing authorizes
nothing and reserves zero tokens. Every approval is a separate signed action;
replaying a signer cannot add a vote. Crossing quorum atomically checks actual
vault balance minus existing approved reservations. Failed or competing approval
cannot overcommit the reserve or partially record a final vote.

The earliest execution is the later of the proposal's not-before and the last
required approval plus the immutable minimum delay. Late quorum that cannot
execute before expiry is rejected. Anyone may execute the approved exact transfer
once during that window. The only asset-disbursal CPI is classic SPL `transfer_checked` from the
canonical ATA to the exact bound recipient. No minting, approval, authority-change,
account-close, arbitrary CPI or discretionary treasury withdrawal instruction
exists. Bootstrap/proposal account creation uses the normal System/ATA program
CPIs with rent funded by the initializer/proposer, separate from token custody.
Expired draft/approved proposals can be expired permissionlessly, releasing
reserved capacity only once. Completed or expired proposals stay allocated to
prevent nonce replay; their rent is not reclaimed by a privileged close.

## Preserving existing restrictions

Only tokens already delivered into this isolated treasury ATA are available.
Vesting contracts must enforce their own release before sending tokens here;
there is no vesting-withdrawal instruction or trusted client "unlocked" flag.
Existing membership/staking principal, accrued SOL rewards, founder rewards and
community reserves remain in their separate accounts/programs. The reserve PDA
cannot sign for them. Substituting another ATA, mint, config, proposal or recipient
is rejected by Anchor account/PDA/token ownership constraints.

This program authorizes a transfer to a campaign; it does not create a Genesis
launch, verify economic sale terms or automatically approve later allocations.
An existing-token launch adapter must bind the campaign digest to the reviewed
sale configuration and must fail closed instead of minting a replacement token.
Production signer identities, delay/lifetime and campaign terms require owner
review. The supplied public program ID belongs to a dedicated local fixture.

## Instruction/account contract for integration

- `initialize(signers: Vec<Pubkey>, threshold: u8, minimum_delay_seconds: u64,
  maximum_lifetime_seconds: u64)`: initializer signer/writable, classic mint,
  new reserve PDA/writable, ATA/writable, classic token program, associated token
  program and system program. Reserve seeds: `reserve, initializer, mint`.
- `propose(CampaignTerms)`: proposer signer/writable, reserve/writable, mint,
  receiver owner, receiver token account, new proposal/writable, system program.
  Terms Borsh order: nonce u64, campaignID[32], termsHash[32], amount u64,
  notBefore i64, expiresAt i64. Proposal seeds: `campaign, reserve, nonceLE`.
- `approve()`: approver signer, reserve/writable, proposal/writable, mint, vault.
- `execute()`: reserve/writable, proposal/writable, mint, vault/writable,
  exact receiver owner, exact receiver/writable, classic token program.
- `expire()`: reserve/writable, proposal/writable. Real Solana Clock gates all
  windows; neither caller-supplied time nor an off-chain approval is accepted.

Events record config policy, full proposal terms, unique approvals/quorum,
execution recipient/amount and expiry/reservation changes. A downstream dashboard
must retain transaction/slot proof rather than treating database state as custody.

## Validation and limits

Run `cargo +1.89 test --manifest-path contracts/omni-treasury-reserve/Cargo.toml
--locked` with an isolated CARGO_TARGET_DIR. Host tests exercise the same checked
transition functions as handlers: signer uniqueness, threshold, nonce/time bounds,
vote replay, reservation races, insolvency, post-quorum delay, once-only execution
and expiry. Additional host tests execute the actual generated Anchor account
validators against serialized SPL/PDA fixtures, rejecting unsigned approvals,
foreign config owners, wrong proposal PDAs, substituted custody/mint/receiver
accounts and missing writable privileges. They do not execute the token CPI;
A native Windows SBF build now passes; actual local-validator adversarial execution
and independent security review remain
separate acceptance requirements. WSL was unavailable when this module began
(HCS_E_HYPERV_NOT_INSTALLED); no host configuration or device changes were made.

The code does not make itself immutable: a deployed upgradeable loader retains
its actual upgrade authority until separately and explicitly revoked. Never
claim finalized immutable guarantees from source alone. No deployment or upgrade
revocation is part of this module's authoring task.
