# Verified-build workspace

`solana-verify` builds a program from a repository whose root holds a Cargo workspace and its `Cargo.lock`. The
crates here are separate, so `scripts/omni-contracts-publish.mjs` places these two files at the root of the public
[omni-contracts](https://github.com/SamaelTheKingOfHell/omni-contracts) repository.

- `Cargo.toml`: the workspace: `omni-launch` and its path crates as members; the other programs excluded. No profile is
  set, so compiler settings are each crate's defaults, as in a standalone build.
- `Cargo.lock`: `omni-launch/Cargo.lock` with one added line: `omni-founder-rewards` lists its test-only `borsh 0.10.4`,
  which the lock already pins. Same versions and checksums; the publish script refuses to publish if they ever differ.

Build: `solana-verify build <clone>/omni-launch --workspace-path <clone> --library-name omni_launch` (Docker).
