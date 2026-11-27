# Integer custom curve core

Arithmetic source candidate only. This crate moves no funds, proves no external
pool or authority state, and cannot declare graduation. It does not select a
Mainnet sale cap or quote mint. Host tests are provided for another agent;
execution and chain acceptance have not been performed for this implementation.

## Curve and inventory

Let `T` be original token supply, `L` the sale cap, `F` starting FDV in quote
base units and `Q` the endpoint quote target. Define `B = Q - floor(F*L/T)`.
Marginal price is `p(x) = F/T + 2*B*x/L^2`; interval capital is the exact
integral `F*n/T + B*((x+n)^2-x^2)/L^2`. No floating point is used. Its endpoint
integral lies in `[Q,Q+1)` quote base units because the baseline is floored.
Buys round that integral up; sells round it down. Tokens remain in base units.

Original supply must divide by ten for exact 70/10/20 allocations. The curve
uses only the 20% allocation, split between the explicit sale cap and reserved
migration inventory. `validate` checks strictly increasing price and whether
the reserved tokens can pair the endpoint quote at terminal marginal price.
It does not budget an external engine's migration costs or authorize deployment.

The multiplication helper divides potentially 192-bit products with checked
u128 quotient/remainder operations and at most 64 multiplier-bit iterations.
Large unsupported results return an error rather than wrap. Typical six-decimal
billion-token supplies fit this representation. Exact fraction comparisons avoid
overflowing cross-products.

## Settlement contract

Persist `CurveState` and `FeeLedger` atomically with successful token transfers.
`quote_buy` takes a maximum gross quote amount and finds a bounded affordable
token output; the unconsumed maximum is change, not earned capital. `quote_sell`
takes an exact token input and fails if actual tracked capital cannot pay it.
Donated balances and fee vaults never count as tracked curve backing.

State validation preserves room for one final purchase to the cap. Repeated
ceil/floor rounding cannot silently overconsume reserved migration inventory;
a trade that would exhaust that room rejects. A tight final configuration can
therefore reject dust patterns and must be reviewed for practical sell liveness.
This is a disclosed economic/acceptance limit, not an unrestricted redemption
guarantee. No full-price purchase refund is implied.

## Gross fees and cumulative dust

Total fee is `ceil(gross*125/10000)`. For a buy requiring capital `C`, minimum
gross debit is `ceil(C*10000/9875)`; its fee is the difference. Sell fees apply
to gross quote output. Dust with no positive output fails.

Cumulative assessed fees `A` are split hierarchically and monotonically:

- Protocol `P = floor(A*100/125)`.
- Liquidity receives the full remainder `A-P`; no external venue receives a fee.
- Founder `H = floor(P/10)`; nonfounder `R = P-H`.
- Treasury `floor(R*65/90)`; staking is the remainder of `R`.

Every new fee quantum belongs to exactly one bucket. Differences between old
and new cumulative totals are the current trade allocation. At complete cycles
the split is exactly 100/25, then 65/25/10. Independent floor residuals would
sometimes decrease an earlier bucket; this construction avoids that defect.
Never reset the ledger per trade or direct rounding dust into operational cash.

## Custom pool

Post-graduation exact-input quotes use real constant-product reserves. Buy fees
apply to gross quote input; sell fees apply to gross quote output. The protocol
share goes to fee escrow and the full LP remainder stays in pool liquidity.
Both directions check positive reserves and a nondecreasing product. There is
no external venue slice. `liquidity_token_match` quotes a voluntary price-matched
base contribution when adding accrued curve LP quote fees to an existing pool.
