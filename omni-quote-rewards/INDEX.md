# SPL quote rewards candidate

- `Cargo.toml` / `Cargo.lock`: Isolated pinned Anchor candidate; classic SPL-token custody and checked shared arithmetic.
- `README.md`: Custody, source synchronization, registry policy and unexecuted acceptance gates.
- `build-sbf.sh`: Explicit local compiler helper with checkout-local output; does not execute tests or deploy.
- `.gitattributes`: Preserve Linux shell line endings on Windows checkouts.
- `src/`: Launch-authenticated deposits, principal staking and immutable Founder NFT claims.
- `src/tests.rs`: Authored arithmetic, source-layout and serialization regressions; execution delegated.
