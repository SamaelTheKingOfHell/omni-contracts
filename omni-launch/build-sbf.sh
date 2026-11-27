#!/usr/bin/env bash
set -euo pipefail
repoRoot="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
toolsPath="${OMNI_SOLANA_TOOLS_ROOT:-$HOME/.local/share/omnilore-tools}"
export CARGO_HOME="$toolsPath/cargo" RUSTUP_HOME="$toolsPath/rustup"
export PATH="$toolsPath/cargo/bin:$toolsPath/solana-release/bin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$repoRoot/.runtime/quote-launch-target}"
command -v cargo-build-sbf >/dev/null || { echo 'Configured Solana build tools are unavailable' >&2; exit 1; }
outputDir="${1:-$repoRoot/.runtime/custom-launch-sbf}"
mkdir -p "$outputDir"
# OMNI_LAUNCH_FEATURES=rehearsal-timing builds the short-notice rehearsal program; mainnet builds leave it unset.
cargo-build-sbf --manifest-path "$repoRoot/contracts/omni-launch/Cargo.toml" \
  --sbf-out-dir "$outputDir" ${OMNI_LAUNCH_FEATURES:+--features "$OMNI_LAUNCH_FEATURES"} -- --locked
