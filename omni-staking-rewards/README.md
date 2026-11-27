# OMNI creator-fee staking rewards

This isolated Solana program holds existing OMNI staking principal and native SOL
creator-fee rewards in different accounts. It does not mint OMNI, change the
existing membership program or import its positions. The public application stays
locked until the separate release and protocol acceptance gates are met.

## Immutable setup and custody

`initialize(epoch_seconds)` requires the actual deployed program, its canonical
upgradeable-loader ProgramData and the signing `Some(upgrade_authority_address)`.
An arbitrary wallet cannot front-run a predictable genesis config. ProgramData
ownership is checked by Anchor. After upgrade-authority revocation, this bootstrap
path is unavailable. Bootstrap also checks the official Genesis program owner,
V2 discriminator18 and base mint from the pinned SDK0.43.4 account layout.
The mint must be classic SPL, six decimals, with mint/freeze authorities absent.

Config seeds are `staking, genesis`; principal is that config's canonical OMNI
ATA. Reward-vault seeds are `staking-rewards, genesis`. The collector signer is
`collector, genesis` under the fixed sibling founder program
`HfhZahh76pAcwYYxCHRmnknhrkK4QQyxNbnHpQiT7XW7`.
The mint, genesis, collector, origin and epoch duration have no edit instruction.
No instruction closes custody, changes token authority, withdraws administrative
funds, reaches another program's PDA or creates tokens. Original founders and
other holders use exactly the same stake weighting.

Source restrictions do not revoke a deployed upgrade authority. Before independent
review and explicit owner-approved revocation, that authority remains a real trust
boundary. The declared program ID belongs to an isolated development fixture;
this module has not been deployed or enabled in the application.

## Epoch and earned-reward contract

Production epochs last604800 seconds from the actual initialization Clock time.
Only an explicitly compiled `dev-fixtures` artifact permits shorter test epochs;
it must never be used as a production artifact. There is no caller-supplied time
or privileged backdating API.

Every principal change first accounts the global amount and the position's
previous balance through the actual current timestamp. Rewards use u128 raw OMNI
token-seconds. Late deposits earn only their actual overlap; withdrawal stops
future weight and keeps all prior epoch receipts. Epoch and position history is
persistent, with no administrative expiry or erasure instruction.

Each checkpoint advances at most one epoch. After inactivity, clients or keepers
repeat `checkpoint_global` and `checkpoint_position` until both cursors are in the
current epoch, then prepare its reward epoch before receiving fees. Principal
changes and revenue recording fail closed while global/position catch-up is
required. Anyone can fund history-account rent and checkpoint/finalize; only the
position owner can change principal or claim its SOL.

Closed epochs finalize strictly in order after global accounting reaches their
end. Their budget and denominator are then fixed. Claim equals
`floor(epoch_budget * position_token_seconds / epoch_token_seconds)` and a
persistent receipt prevents replay. A position can claim after unstaking all OMNI.
An epoch with zero token-seconds rolls its whole budget forward, once; it creates
no new reward liability. Ordinary pro-rata rounding dust remains escrowed with
no administrator sweep. This conservatively preserves unpaid obligations.

## Fee-router CPI contract

`record_rewards()` has no arguments and exactly four accounts, in this order:

1. `collector_signer`: fixed foreign-program PDA signer.
2. `config`: writable canonical config.
3. `current_epoch`: writable canonical `epoch, config, indexLE(u64)` account;
   index must match both the caught-up cursor and actual Clock epoch.
4. `reward_vault`: writable canonical program-owned SOL escrow.

It records only `vault_lamports - current_rent_minimum - all_unpaid_obligations`.
Repeated recording cannot count the same lamports twice. The fee router must
transfer its authorized staking portion and invoke this instruction in the same
transaction. If the epoch is absent/stale or the CPI fails, Solana rolls back the
entire transfer and allocation. Prepay current-epoch rent with `prepare_epoch`;
this intentionally avoids a caller-selected amount, payer or epoch in the fee CPI.
SOL sent directly to this escrow is a donation, not proof of a Genesis creator-fee
receipt; the parent fee router owns gross-fee provenance and fixed Founder10%.

## Remaining instruction/account order

- `initialize(epoch_seconds:u64)`: upgradeAuthority signer/payer; this program;
  canonical ProgramData; Genesis account; mint; new config; principal ATA;
  new reward vault; new epoch0; Token; ATA; System. Creates epoch0 atomically.
- `stake(amount:u64)` / `unstake(amount:u64)`: owner signer/payer; config(mut);
  mint; owner ATA(mut); principal ATA(mut); position(mut); global current epoch(mut);
  current position-epoch receipt(mut); Token; ATA; System. Only exact classic
  `transfer_checked` CPIs move principal, with ownership and mint checks on both ATAs.
- `prepare_epoch(index:u64)`: payer signer; config; epoch(mut); System. Index
  cannot exceed the runtime current epoch. Existing data is never reset.
- `checkpoint_global()`: payer signer; config(mut); cursor epoch(mut); System.
- `checkpoint_position()`: payer signer; config; position(mut); cursor receipt(mut);
  System. Position seeds `position, config, owner`; receipt seeds
  `weight, position, epochIndexLE(u64)`.
- `finalize_epoch()`: payer signer; config(mut); next-to-finalize epoch(mut);
  following epoch(mut); System. The following account may already contain fees
  and is never reset by rollover preparation.
- `claim_rewards()`: owner signer(mut); config(mut); position; finalized epoch(mut);
  finished receipt(mut); reward vault(mut). Actual SOL is sent only to that owner;
  the vault must still cover rent and every other recorded obligation.

No instruction accepts an NFT status or changes membership/subscription benefits.
Integration must separately prove actual public Devnet fee collection, correct
gross65/25/10 routing, actual owner principal CPIs, epoch payout/rollover and
administrative bypass resistance before any revenue deployment or activation.
See `VALIDATION.md` for measured checks and explicit gaps.
