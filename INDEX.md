# Contracts

- `omni-jupiter-adapter/`: Forkable host-only official AMM interface candidate using the same Rust quote kernel; external parity/provider approval pending.

- `omni-curve-core/`: Integer custom curve/pool pricing, protected supply and immutable fee arithmetic; no custody or deployment.
- `omni-launch/`: Undeployed direct-mint/custom-pool candidate, real-backed graduation, governed team/community transfers and versioned quote-fee forwarding; new execution and app integration remain pending.
- `omni-quote-rewards/`: New separate SPL quote staking and permanent Founder NFT payout candidate; no legacy migration, public activation or deployment.
- `omni-membership/`: Isolated Solana membership escrow prototype; no paid app entitlement or public launch deployment.
- `omni-revenue-core/`: Checked no_std creator-fee, immutable founding-weight and token-second arithmetic.
- `omni-founder-rewards/`: Fixed10% native-receipt splitter and transferable Core Founder NFT registry/claims; no deployment implied.
- `omni-staking-rewards/`: Separate fixed-supply OMNI principal and time-weighted SOL fee-reward escrow.
- `omni-treasury-reserve/`: Existing unlocked OMNI custody with exact, independently approved future fundraising allocations.
- `omni-gpu-release/`: Immutable GPU allocation release: the quest rule enforced on-chain, a bounded governor-signed rate controller and owner-claimed merkle batches; Devnet build only, not deployed.
- `verified-build/`: the root workspace and lock that `scripts/omni-contracts-publish.mjs` places at the root of the public repository for `solana-verify` builds.
