# SPL quote rewards source candidate

This undeployed program receives classic SPL quote tokens from Launch v2.
The deterministic program ID is a disposable source fixture, never a production
identity. No public rewards, new membership benefits or deployment are enabled.

Launch signs the one-time bootstrap by CPI. It pins its actual program owner,
mint, quote mint, original governed reserve, explicit immutable cooldown and
content-addressed metadata URI. Config, Founder quote, staking quote and OMNI
principal have separate canonical PDAs. There is no sweep, close, extra mint,
mutable destination or administrative principal withdrawal.

`record_deposit` accepts only cumulative earned totals authenticated by the
actual source Launch signer and backed by the corresponding quote vaults.
Donations do not earn credit. Launch forwards its entire unpaid protocol buckets
atomically; lifetime earnings stay intact and separate forwarded counters advance.
The 0.25% liquidity share never enters this program.

New staking uses a checked Q64 reward index and permanent owner-position debt.
Every principal change requires the actual source's earned staking total,
forwarded total and swap sequence to match this program's receipt checkpoint.
A caller may compose permissionless forwarding before its stake/withdrawal.
This prevents a late depositor receiving an earlier cohort's unforwarded fees.
Deposits made with zero stake are recorded as permanently unallocated; no future
cohort or administrator can claim them. Cohort division dust is not reassigned.
Principal cooldown is explicit, immutable and reset on the owner's own top-up;
earned rewards can be claimed independently. Old SOL/token-second positions and
their exit rights remain unchanged. App membership integration is still separate.

Founder registry governance uses the original reserve's fixed signer threshold
and timelock. It commits an independently reconciled graduation-slot holdings
root, snapshot/exclusions digests, positive count and immutable total weight.
The program authenticates that commitment; it cannot itself reconstruct historical
wallet balances or certify an off-chain holdings calculation. New staking rejects
deposits until that final root is committed, keeping principal out of the
graduation snapshot and preserving original wallet holdings. Pre-staking receipts
remain unallocated. No public staking activation is included.

Anyone may fund minting a proved original holder's NFT. The original wallet,
weight, exact asset, launch, cutoff and metadata hash are leaf-bound. Official
Core collection/assets have immutable metadata and plugin additions blocked.
The deployment ceremony must independently verify the pinned URI contains the
approved original Omnilore logo. URI syntax alone does not prove its content.
Issuance seals only after the complete committed count and weight are minted.
Current exact Core ownership controls claims; permanent NFT-bound claimed debt
survives transfer. The entire Founder fee bucket remains protected before sealing.

Host compiler checks and SBF builds are engineering evidence only. Actual SPL
transfers, rollback, Core mint/transfer/claims, governance timing, source
synchronization and independent review need fresh local-chain QA. No live RPC,
wallet, phone or transaction is required for the first execution round.
