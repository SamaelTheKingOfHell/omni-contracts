# Jupiter custom market adapter

- `Cargo.toml`, `Cargo.lock`: Host-only adapter and pinned dependency resolution; never a deployed program.
- `src/`: Official AMM trait, strict cached-account validation, shared-kernel quoting and native swap encoding.
- `README.md`: Exact-input limitations, provider approval and delegated parity requirements.
- `PARITY.md`: Official test-kit parameter/output limitations and additional native debit/custody assertions.
