#!/usr/bin/env bash
set -euo pipefail
[[ $# -eq 0 ]] || { echo 'No endpoint, key or network overrides are accepted' >&2; exit 1; }
repoRoot="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
toolsRoot="$HOME/.local/share/omnilore-tools"
nodePath="$toolsRoot/node-v22.21.1-linux-x64/bin/node"
validatorPath="$toolsRoot/solana-release/bin/solana-test-validator"
[[ "$(uname -s)" == Linux ]] || { echo 'Run this entry point inside WSL Ubuntu/Linux' >&2; exit 1; }
[[ -x "$nodePath" ]] || { echo 'The existing pinned Linux Node runtime is unavailable' >&2; exit 1; }
[[ -x "$validatorPath" ]] || { echo 'The existing native Linux validator is unavailable' >&2; exit 1; }
export PATH="$(dirname "$nodePath"):$(dirname "$validatorPath"):$PATH"
cd "$repoRoot"
exec "$nodePath" contracts/omni-launch/integration/run.mjs
