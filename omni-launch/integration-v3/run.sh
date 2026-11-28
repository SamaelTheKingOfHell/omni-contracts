#!/usr/bin/env bash
# Launch v3 local-validator flow and attack tests (docs/OMNI_FUNDING_ONLY_HARDENING.md). WSL/Linux only.
# Loads the deployed v3 bytes (hash-checked; --local-build for a build of this checkout), reads the exact deployed dependency programs from Devnet (read-only dumps), starts a
# fresh local validator with all of them, runs cases.mjs against it, and always stops the validator. No keys, no
# public network writes: every wallet is a throwaway key on the local validator.
set -euo pipefail
[[ "$(uname -s)" == Linux ]] || { echo 'Run inside WSL/Linux' >&2; exit 1; }
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
tools="$HOME/.local/share/omnilore-tools"
export PATH="$tools/node-v22.21.1-linux-x64/bin:$tools/cargo/bin:$tools/solana-release/bin:$PATH"
work="$HOME/.cache/omni-v3-harness"; mkdir -p "$work/programs"
run="$work/run-$(date -u +%Y%m%dT%H%M%SZ)"; mkdir -p "$run"

# 1. The program under test. By default the EXACT deployed Devnet bytes (read-only dump), refused unless their SHA-256 is
#    the deployed one: SBF builds differ by checkout path, so a rebuild is not the deployed program (contract-attack
#    round, low finding). --local-build tests a build of this checkout instead, recorded as such in the run folder.
# The address the validator loads the program at (the program checks its own ID): the dress-rehearsal identity by
# default, OMNI_V3_PROGRAM=GqwNGan48cjVyt2kCquygdianxb5bLVoi5AHcXmn8cvt for the upgradeable v3 rehearsal. Exported for cases.mjs.
export OMNI_V3_PROGRAM="${OMNI_V3_PROGRAM:-7GdGenKTgzXycWdbpEyxC3K2gN4Rb42H8Dy6MMi33yqv}"
# Deployed program hashes (solana-verify: SHA-256 of the executable without trailing zero padding).
case "$OMNI_V3_PROGRAM" in
  GqwNGan48cjVyt2kCquygdianxb5bLVoi5AHcXmn8cvt) expected=efb7c3e45feec124564cb19ea677a8f58162442594cca39cde44a6621553cb80 ;;  # public 202fcf5, 27 November
  *) expected=NOT_DEPLOYED ;;
esac
features=""
if [[ "${1:-}" == --local-build ]]; then
  shift
  # --rehearsal-timing: the 60-second forced-graduation notice, so forced-cases.mjs can run the whole forced path.
  if [[ "${1:-}" == --rehearsal-timing ]]; then shift; features=rehearsal-timing; fi
  OMNI_LAUNCH_FEATURES="$features" CARGO_TARGET_DIR="$HOME/.cache/omni-launch-sbf-target" bash "$repo/contracts/omni-launch/build-sbf.sh" "$work/v3" >"$run/build.log" 2>&1
  cp "$work/v3/omni_launch.so" "$work/programs/omni_launch_v3.so"
  echo "LOCAL BUILD${features:+ ($features)} (not the deployed bytes): $(sha256sum "$work/programs/omni_launch_v3.so" | cut -c1-64)" | tee "$run/PROGRAM_SOURCE"
elif [[ "${1:-}" == --so ]]; then
  # --so <file> [--rehearsal-timing]: exactly these bytes, e.g. a verified (Docker) build before it is deployed.
  cp "$2" "$work/programs/omni_launch_v3.so"; shift 2
  if [[ "${1:-}" == --rehearsal-timing ]]; then shift; features=rehearsal-timing; fi
  echo "GIVEN BYTES${features:+ ($features)}: $(sha256sum "$work/programs/omni_launch_v3.so" | cut -c1-64)" | tee "$run/PROGRAM_SOURCE"
else
  solana program dump -u devnet "$OMNI_V3_PROGRAM" "$work/programs/omni_launch_v3.so" >/dev/null
  [[ "$(solana-verify get-executable-hash "$work/programs/omni_launch_v3.so")" == "$expected" ]] || { echo 'Devnet v3 bytes do not match the deployed program hash' >&2; exit 1; }
  echo "DEPLOYED DEVNET BYTES (program hash): $expected" | tee "$run/PROGRAM_SOURCE"
fi
# 2. Dependencies exactly as deployed on Devnet (read-only), with Metaplex Core for the Founder NFTs.
for p in metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s:metadata 8mGvcwcSEbz1MvZBn41XbW75c3A45RJnGSATbVPtUK8d:treasury BxwJvLGgNojWHpiSxSp2fYJdtivD1axEQWFS1tCSLruv:quote CoREENxT6tW1HoK8ypY1SxRMZTcVPm7R94rH4PZNhX7d:core; do
  id="${p%%:*}"; name="${p##*:}"
  [[ -s "$work/programs/$name.so" ]] || solana program dump -u devnet "$id" "$work/programs/$name.so" >/dev/null
done
sha256sum "$work/programs/"*.so > "$run/programs.sha256"

# 3. A fresh validator that owns nothing public.
solana-test-validator --quiet --reset --ledger "$run/ledger" --bind-address 127.0.0.1 --rpc-port 18979 \
  --faucet-port 18981 --gossip-port 18982 --dynamic-port-range 19200-19230 --faucet-sol 100000 \
  --bpf-program "$OMNI_V3_PROGRAM" "$work/programs/omni_launch_v3.so" \
  --bpf-program metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s "$work/programs/metadata.so" \
  --bpf-program 8mGvcwcSEbz1MvZBn41XbW75c3A45RJnGSATbVPtUK8d "$work/programs/treasury.so" \
  --bpf-program BxwJvLGgNojWHpiSxSp2fYJdtivD1axEQWFS1tCSLruv "$work/programs/quote.so" \
  --bpf-program CoREENxT6tW1HoK8ypY1SxRMZTcVPm7R94rH4PZNhX7d "$work/programs/core.so" \
  >"$run/validator.log" 2>&1 &
validator=$!
trap 'kill $validator 2>/dev/null; wait $validator 2>/dev/null || true' EXIT
for _ in $(seq 1 60); do solana -u http://127.0.0.1:18979 cluster-version >/dev/null 2>&1 && break; sleep 1; done

# With --serve (no Linux Node available): keep the validator up for cases.mjs run from Windows Node over the WSL2
# localhost forward, until "$work/stop" appears.
if [[ "${1:-}" == --serve ]]; then
  rm -f "$work/stop"; echo "READY http://127.0.0.1:18979 run=$run"
  while [[ ! -f "$work/stop" ]]; do sleep 2; done; rm -f "$work/stop"; exit 0
fi
cd "$repo"
OMNI_V3_HARNESS_REPORT="$run/report.json" node contracts/omni-launch/integration-v3/cases.mjs http://127.0.0.1:18979 "$@" 2>&1 | tee "$run/cases.log"
if [[ "$features" == rehearsal-timing ]]; then
  OMNI_V3_FORCED_REPORT="$run/forced-report.json" node contracts/omni-launch/integration-v3/forced-cases.mjs http://127.0.0.1:18979 2>&1 | tee "$run/forced-cases.log"
fi
echo "report: $run/report.json"
