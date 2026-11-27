#!/usr/bin/env bash
# Builds the GPU release program (SBF) with the pinned toolchain. Pass the timing feature: devnet-rehearsal or production.
set -euo pipefail
repoRoot="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
feature="${1:?usage: build-sbf.sh devnet-rehearsal|production [out-dir]}"
toolsPath="${OMNI_SOLANA_TOOLS_ROOT:-$HOME/.local/share/omnilore-tools}"
export CARGO_HOME="$toolsPath/cargo" RUSTUP_HOME="$toolsPath/rustup"
export PATH="$toolsPath/cargo/bin:$toolsPath/solana-release/bin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/omni-gpu-release-target}"
command -v cargo-build-sbf >/dev/null || { echo 'Configured Solana build tools are unavailable' >&2; exit 1; }
outputDir="${2:-/tmp/omni-gpu-release-sbf-$feature}"
mkdir -p "$outputDir"
cargo-build-sbf --manifest-path "$repoRoot/contracts/omni-gpu-release/Cargo.toml" --features "$feature" \
  --sbf-out-dir "$outputDir" -- --locked
sha256sum "$outputDir"/*.so
