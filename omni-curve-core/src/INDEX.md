# Arithmetic implementation

- `lib.rs`: Public API, common errors and arithmetic-only security boundary.
- `math.rs`: Checked exact multiply/divide and fraction comparison without wide products.
- `supply.rs`: Original-supply allocation and immutable launch configuration validation.
- `kernel.rs`: Analytically integrated monotonic linear price and migration budgets.
- `fees.rs`: Gross-volume fees and cumulative recipient accounting.
- `policy.rs`: Prospective treasury/staking epochs with permanent global Founder and liquidity rounding; callers preserve earlier earned buckets.
- `pool.rs`: Custom post-graduation constant-product swaps, real reserves, nondecreasing product and immediate 0.25% LP compounding.
- `trade.rs`: Bounded exact-input quotes with finite reserve and inventory protection.
