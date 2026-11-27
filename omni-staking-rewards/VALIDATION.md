# Staking implementation validation — 2026-10-21

## Measured checks

- `cargo +1.89 check --manifest-path contracts/omni-staking-rewards/Cargo.toml`:
  passed on Windows with an isolated target directory.
- `cargo +1.89 test --manifest-path contracts/omni-staking-rewards/Cargo.toml
  --locked -j 2`: **33 passed, 0 failed**, including the generated program-ID test.
  Retained transcript: `.runtime/staking-host-tests.log`.
- The same suite with `--features dev-fixtures`: **33 passed, 0 failed**;
  `.runtime/staking-fixture-host-tests.log`. This separately verifies that only
  the explicit fixture feature permits short epochs. The production artifact
  below was compiled without that feature.
- `cargo +1.89 clippy --manifest-path contracts/omni-staking-rewards/Cargo.toml
  --locked --all-targets -- -D warnings`: passed.
- `cargo +1.89 fmt --manifest-path contracts/omni-staking-rewards/Cargo.toml
  -- --check`: passed. Scoped `git diff --check`: passed.

The host suite executes the handlers' checked transition functions and actual
generated Anchor account validators. It covers equal stakes, late entry,
early withdrawal with retained claims, full-supply weekly u128 weights, runtime
epoch boundaries, bounded catch-up, fixed foreign collector identity, balance
delta recording, replay, overflows, rent/obligation insolvency, zero-staker
rollover, ordered finalization, immutable completed receipts, pro-rata dust,
wrong account owners/PDAs/config/position/recipient identities, missing signer
and writable privileges. It also fixes the argument-free eight-byte instruction
ABI and serialized account sizes: config210, reward vault41, reward epoch98,
stake position97 and position-epoch receipt139 bytes.

The generated-context fixtures are controlled serialized accounts. A host test
marking a PDA as a signer checks account-validation behavior; it does not prove
a real transaction can forge or produce that signature. Only actual program CPI
execution can establish the successful foreign collector path. Bootstrap
ProgramData constraints compile but their complete runtime initialization and
post-revocation behavior still require validator execution.

## Produced SBF artifact

Native Windows Agave4.3.2 with official platform-tools1.57 produced a production
SBF binary using explicit platform Rust/LLVM paths, isolated target directory,
`--skip-tools-install --no-rustup-override --arch v0 -- --locked -j 2`.
Release build completed in1m33s. Transcript: `.runtime/staking-sbf-build.log`.
No stack-offset error/warning or compiler error was emitted. The tool reported
the expected cdylib/lib LTO limitation; it did not fail the build.

- Artifact: `.runtime/staking-sbf/omni_staking_rewards.so`.
- Size: **462728 bytes**.
- SHA-256: `1f54b32b2247d15cb5eda28d2056fcc091914f64b0214995b7112acb3daca264`.
- ELF64 little-endian, machine263, flags0; requested SBPFv0.
- Declared isolated fixture program ID:
  `tDFfxXzjfGoFadDP664DzNEfuwzKbTQJSDkMc3a7MFY`.

The build tool's automatically generated output keypair is not the declared-ID
fixture key. No keypair or secret belongs in version control, and this binary
hash does not demonstrate deployment or instruction execution.

A separate explicitly `dev-fixtures` SBF artifact was produced for the parent's
accelerated local-validator integration, allowing `initialize(4)`:
`.runtime/staking-sbf-fixture/omni_staking_rewards.so`, 462752 bytes,
SHA-256 `47bc1a249fb72676a14df19b5cbb1742bf18d831e1955861f7c13e6ddccbbea9`.
Its build completed in5.63s without a stack diagnostic; transcript
`.runtime/staking-sbf-fixture-build.log`. The production file/hash above remained
unchanged. This short-epoch binary is a controlled fixture and is unsuitable for
production. Its creation is not a deployment or runtime test result.

## Unexecuted acceptance and deployment boundary

This module task did not run a validator, deploy a program, revoke authority,
send a public-network transaction, inspect user wallets, alter app release locks
or touch an existing membership/staking/vesting position. Parent coordinates
the complete Genesis/Raydium and cross-program integration evidence.

Still required: actual canonical ProgramData bootstrap, unauthorized initialization
rejection, real signed OMNI deposits/withdrawals, partial/full withdrawals with
historical SOL claims, fixed-collector transfer plus atomic `record_rewards`
CPI, stale-epoch rollback, replay/forged-account failures, zero-staker rollover
and epoch-boundary races in a validator. Public Devnet fee provenance and the
immutable Founder10% routing must be verified independently before the owner
permits deployment or activation. Source/host tests/SBF output alone do not
prove that guarantee; the deployed upgrade authority remains a trust boundary
until separately reviewed and explicitly revoked.

Parent owns review, repository-level architecture/roadmap/index updates and the
scoped commit/push. No root or sibling-program files were changed by this task.
