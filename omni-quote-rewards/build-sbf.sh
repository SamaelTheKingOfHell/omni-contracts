#!/usr/bin/env bash
set -euo pipefail
repoRoot="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
toolsPath="${OMNI_SOLANA_TOOLS_ROOT:-$HOME/.local/share/omnilore-tools}"
export CARGO_HOME="$toolsPath/cargo" RUSTUP_HOME="$toolsPath/rustup"
export PATH="$toolsPath/cargo/bin:$toolsPath/solana-release/bin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$repoRoot/.runtime/quote-rewards-target}"
command -v cargo-build-sbf >/dev/null || { echo 'Configured Solana build tools are unavailable' >&2; exit 1; }
outputDir="${1:-$repoRoot/.runtime/quote-rewards-sbf}"
mkdir -p "$outputDir"
cargo-build-sbf --manifest-path "$repoRoot/contracts/omni-quote-rewards/Cargo.toml" \
  --sbf-out-dir "$outputDir" -- --locked
