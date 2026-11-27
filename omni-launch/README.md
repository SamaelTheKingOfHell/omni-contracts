# Custom OMNI launch candidate

Status: source implementation only. No public deployment, mint, live trade,
verified security claim or runtime acceptance. **Do not fund this candidate.**
The public app release policy remains locked.

## Implemented instruction boundary

`initialize` creates a new classic-SPL six-decimal mint, mints the fixed supply
into separate 37.5% V1 community, 32.5% deferred GPU, 10% team and 20%
trading/migration vaults, and removes mint authority atomically. Original supply
must divide exactly by forty. GPU custody has its own reserve PDA authority;
ordinary launch and community instructions cannot authorize its transfers.
There is no freeze authority, parameter update, delegate, close, arbitrary
withdrawal, fee sweep or liquidity withdrawal instruction. Restricted community
claims are described below; they are not administrative withdrawals.

The Anchor mint-initialization macros need the `anchor-spl/token_2022` and
`token_2022_extensions` dependency features to compile; this does not enable
Token-2022 at the interface.
Accounts use classic `Mint`/`TokenAccount` and canonical `Program<Token>` only.

`buy` / `sell` use the shared `omni-curve-core` checked integer kernel. User
signatures bind amount limits and a slot deadline. Terminal buy change remains
in the wallet; only used capital and fees are transferred. Fee capital has its
own token vault, and unsolicited donations cannot move the tracked price or
fake earned backing. Every swap rechecks actual trading and fee custody.

Starting FDV is 10,000 quote tokens and the target is 5,000 net quote tokens,
both represented in six-decimal units. These are USDT economics only if the
actual quote mint is independently verified as the approved USDT mint. The
program accepts an explicit classic quote mint for controlled development;
that is not a stablecoin identity/oracle guarantee or final launch configuration.
The sale cap remains an explicit development parameter, not an approved
Mainnet curve or economic recommendation.

Total fee is 125 bps of gross quote: 100 bps OMNI and 25 bps liquidity. There is
no Raydium or other external venue fee. Founder rights receive cumulative 10% of protocol
fees; treasury and staking split the remaining 90% initially 65:25. Carry
rounding is documented in the core and does not discard small Founder accruals.
Launch v2 appends separate forwarding counters and prospective policy epochs.
Before any trade, initializer and threshold governors pin canonical quote custody
with matching immutable OMNI/quote reserve policies. Permissionless atomic
forwarding pays full earned buckets to new SPL-aware Founder/staking vaults and
the governed quote treasury. Lifetime counters remain intact. Future treasury/
staking weights alone may change under the original threshold/timelock.
Custom-pool LP fees compound directly and cannot be forwarded. The new reward
namespace and its remaining acceptance limits are documented in
`../omni-quote-rewards/README.md`; existing SOL reward positions remain intact.

## Custom graduation and permanent liquidity

The final curve purchase enters a completed state; subsequent curve trades
are closed. Anyone can call `graduate`. It checks the original V1 community,
GPU and team allocations independently still exist, the sale cap is reached, and at least 5,000 actual net
quote capital is backed. It atomically seeds custom pool vaults with real
capital and the ceiling of tokens needed at terminal marginal curve price.
Only then is graduation recorded. Replay and early graduation fail.

The owner rejected Raydium and selected the custom engine plus 1% OMNI/0.25%
liquidity. No external program, migration fee or creator permission is involved.
The initial pool has no redeemable LP token or withdrawal instruction. Price
rounding is bounded by one base unit at the selected initial quote; donations
do not alter accounted pricing. Any unpaired trading inventory remains locked
and has no sweep path. No administrator can assert a pool exists instead.

`pool_buy` / `pool_sell` settle against real pool balances with fees, slippage,
slot deadlines and a nondecreasing product. The 0.25% LP share compounds in
pool reserves on each pool swap. Accrued curve LP fees can be added only with
a voluntary matching OMNI contribution at current price, never by borrowing
community or team inventory. Matching donors acquire no LP withdrawal rights.

The exact 10% original team allocation can move once, after graduation, only
to the canonical `omni-treasury-reserve` account keyed by the pinned treasury
owner and mint. That reserve requires at least two approvals and a positive
delay for subsequent spending. Team-vault donations are not swept. Community
funds remain in their original restricted vault and can settle only the exact
governed, owner-requested awards described below.

## Restricted community settlement candidate

`initialize_community` requires launch authority plus threshold consent from the
canonical treasury reserve's fixed governors. It pins exactly 27.5% of original
supply for quests and 10% for competitions. The separate 32.5% GPU allocation
cannot back these awards. The combined community allocation remains 70%.
`propose_community` fixes a complete Merkle-sum root, category/token/point totals,
reserve snapshot and policy/calculation digests. `approve_community` counts actual
unique governor signatures; `activate_community` checks threshold, positive delay,
pending expiry and unchanged available reserve. These paths require graduation.
Pending proposals consume nothing; activated awards cannot expire, be cancelled,
repriced or withdrawn. Competition funds do not borrow from quest funds.

`claim_community` requires the published wallet's signature and own token account.
It checks the complete proof and both sums, transfers only the proven amount and
records a permanent launch/business-receipt PDA across all batches/categories.
Original remaining inventory and unpaid obligations stay backed. Donations do not
expand allocation; no minting or bulk community unlock is added.

The contract does not prove app usage or calculate the geometric quest rate.
Governors must independently verify awards calculated under an approved policy;
the server still needs point holds, proof publication and finalized settlement.
False/duplicate/withheld approved awards can strand committed funds. This trust
boundary and all unexecuted cases are explicit in
`docs/OMNI_COMMUNITY_IMPLEMENTATION_20261021.md` and `integration/README.md`.

## Deferred GPU reserve

GPU custody is initialized atomically with minting. Its 145-byte reserve account
does not change the existing 351-byte Launch v2 layout. A future proposal pins
an exact immutable Loader-v3 program, code length/hash and settlement-policy
digest. The original fixed governor roster must meet its threshold; repeated
signatures add no weight. Each proposal gives seven days of public notice,
followed by a seven-day execution window. Any executor may migrate exactly the
original GPU allocation once into the approved program's canonical settlement
PDA token account. Target code is rechecked at execution; only the canonical
Token Program receives reserve signing authority. Donations are excluded.

No direct administrator withdrawal, delegate, authority change, sweep or close
path exists. Governors can still approve malicious future code: immutable hash
and notice constrain governance, rather than prove correct GPU work. The current
QA keys are not independent production governors. V2 video, image and text job
generation, provider attribution, verification, metering and payouts are deferred;
generated output alone is not verified work. Source/controlled tests do not prove
live custody, independent governance, security audit or public-release readiness.

No frontend controls, live RPC integration, Jupiter adapter, chart-provider listing,
live holdings-root finalization or new membership activation are enabled here.
Separate SPL payout source is implemented but its chain acceptance is still pending.
Build output is engineering evidence only. Agent-owned chain execution and
independent review remain required before real funds or authority removal.

## Authorities and custody

The code contains no administrative withdrawal method, but an upgrade authority
can replace code until removed. The development program ID is only an example;
it is not deployed or backed by a production signer. An immutable-custody claim
requires source-to-bytecode verification, actual addresses, review and explicit
approval before irreversible authority removal. The owner-provided treasury
public key identifies the canonical governed treasury namespace; it has no
direct withdrawal authority over launch reserve or liquidity vaults.
