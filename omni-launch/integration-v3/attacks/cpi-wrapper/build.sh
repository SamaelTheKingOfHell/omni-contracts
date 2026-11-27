#!/usr/bin/env bash
# Build the attack-only CPI wrapper offline with the repository's Solana tools (WSL). Output: ~/.cache/omni-cpi-wrapper/omni_cpi_wrapper.so
set -euo pipefail
tools="$HOME/.local/share/omnilore-tools"
export CARGO_HOME="$tools/cargo" RUSTUP_HOME="$tools/rustup" PATH="$tools/cargo/bin:$tools/solana-release/bin:/usr/bin:/bin"
cd "$(dirname "${BASH_SOURCE[0]}")"
CARGO_TARGET_DIR="$HOME/.cache/omni-cpi-wrapper-target" cargo-build-sbf --sbf-out-dir "$HOME/.cache/omni-cpi-wrapper" -- --offline
sha256sum "$HOME/.cache/omni-cpi-wrapper/omni_cpi_wrapper.so"
