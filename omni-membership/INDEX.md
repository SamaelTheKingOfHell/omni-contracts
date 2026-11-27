# OMNI membership program

- `Cargo.toml`, `Cargo.lock`: Pinned Anchor dependencies for the prototype.
- `src/lib.rs`: Config initialization, quoted locks, unlock requests and direct owner withdrawal.
- `src/state.rs`: Bounded terms, immutable position snapshots and errors.
- `src/contexts.rs`: Signer, PDA, standard SPL mint and vault constraints.
- `src/INDEX.md`: Program module map.

Build outputs and fixture keys belong only in ignored `.runtime/`. See `docs/OMNI_V1_DEVNET.md` for validation and deployment status.
