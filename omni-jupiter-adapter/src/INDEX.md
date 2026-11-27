# Adapter sources

- `lib.rs`: Official `Amm` implementation using externally supplied cached accounts, no RPC/signing.
- `state.rs`: Exact Launch v2 decoding and canonical PDA identities.
- `custody.rs`: Classic mint/token validation and accounted-liability backing.
- `quote.rs`: Shared Rust kernel quotes, strict ExactIn admission and instruction encoder.
- `tests.rs`: Authored encoding, layout and pricing regression cases; execution delegated.
