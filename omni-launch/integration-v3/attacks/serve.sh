#!/usr/bin/env bash
# Attack-round validator (WSL). Unlike ../run.sh it loads the EXACT Devnet v3 bytes (read-only dump, SHA-256 checked
# against 5b4649d0...), the same dependency dumps, and the attack-only CPI wrapper. Stops when $work/stop appears.
# Run attacks.mjs with OMNI_V3_PROGRAM=GqwNGan48cjVyt2kCquygdianxb5bLVoi5AHcXmn8cvt (the address this loads).
set -euo pipefail
tools="$HOME/.local/share/omnilore-tools"
export PATH="$tools/solana-release/bin:$PATH"
work="$HOME/.cache/omni-v3-harness"; mkdir -p "$work/programs"
run="$work/attack-$(date -u +%Y%m%dT%H%M%SZ)"; mkdir -p "$run"
v3="$work/programs/omni_launch_v3_devnet.so"
[[ -s "$v3" ]] || solana program dump -u devnet GqwNGan48cjVyt2kCquygdianxb5bLVoi5AHcXmn8cvt "$v3" >/dev/null
echo "5b4649d0a2d0922f9645a87a44300247ad34be8aeedadc5744a42edfd5342f4d  $v3" | sha256sum -c - >/dev/null || { echo 'v3 dump hash mismatch' >&2; exit 1; }
for p in metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s:metadata 8mGvcwcSEbz1MvZBn41XbW75c3A45RJnGSATbVPtUK8d:treasury BxwJvLGgNojWHpiSxSp2fYJdtivD1axEQWFS1tCSLruv:quote; do
  id="${p%%:*}"; name="${p##*:}"
  [[ -s "$work/programs/$name.so" ]] || solana program dump -u devnet "$id" "$work/programs/$name.so" >/dev/null
done
wrapper="$HOME/.cache/omni-cpi-wrapper/omni_cpi_wrapper.so"
sha256sum "$v3" "$work/programs/"{metadata,treasury,quote}.so "$wrapper" > "$run/programs.sha256"
solana-test-validator --quiet --reset --ledger "$run/ledger" --bind-address 127.0.0.1 --rpc-port 18979 \
  --faucet-port 18981 --gossip-port 18982 --dynamic-port-range 19200-19230 --faucet-sol 1000000 \
  --bpf-program GqwNGan48cjVyt2kCquygdianxb5bLVoi5AHcXmn8cvt "$v3" \
  --bpf-program metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s "$work/programs/metadata.so" \
  --bpf-program 8mGvcwcSEbz1MvZBn41XbW75c3A45RJnGSATbVPtUK8d "$work/programs/treasury.so" \
  --bpf-program BxwJvLGgNojWHpiSxSp2fYJdtivD1axEQWFS1tCSLruv "$work/programs/quote.so" \
  --bpf-program CPiWrapper1111111111111111111111111111111111 "$wrapper" \
  >"$run/validator.log" 2>&1 &
validator=$!
trap 'kill $validator 2>/dev/null; wait $validator 2>/dev/null || true' EXIT
for _ in $(seq 1 60); do solana -u http://127.0.0.1:18979 cluster-version >/dev/null 2>&1 && break; sleep 1; done
rm -f "$work/stop"; echo "READY http://127.0.0.1:18979 run=$run"; cat "$run/programs.sha256"
while [[ ! -f "$work/stop" ]]; do sleep 2; done; rm -f "$work/stop"
