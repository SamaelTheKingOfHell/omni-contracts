# Treasury reserve validation —2026-10-20

## Measured local checks

`CARGO_TARGET_DIR=.runtime/treasury-windows-target cargo +1.89 test
--manifest-path contracts/omni-treasury-reserve/Cargo.toml --locked`:
**24 passed /0 failed** (23 focused host regressions plus Anchor program-ID test).
Exact final transcript: repository-local ignored
`.runtime/treasury-cargo-tests-final.log`.

`cargo +1.89 fmt --manifest-path contracts/omni-treasury-reserve/Cargo.toml --
--check`: pass. `git diff --check -- contracts/omni-treasury-reserve`: pass.
Repository `scripts/check-architecture.ps1`:15/15 pass. Every Rust source file is
below300 lines; the largest is219 lines at validation time.

Coverage includes unique nonzero signer sets, threshold>=2, unauthorized actors,
exact campaign term binding, nonce/time overflow, no implicit proposal approval,
duplicate votes, independent reservations, overcommit/insolvency, post-quorum
minimum delay, late quorum rejection, exact execution eligibility, once-only
completion and expiry, maximumu64 balance and independently reapproved later campaigns,
account allocation sizes395/259bytes, and actual generated
Anchor account validators. Negative context fixtures reject foreign program-owned
config, substituted vault/mint/authority/destination, wrong proposal PDA, missing
signatures and nonwritable custody. The ATA negative fixture caught that an ATA
address constraint alone did not inspect the serialized mint field; explicit
vault mint/owner constraints were added, and that regression now passes.

## Actual native SBF build

Native Windows build succeeded with Agave4.3.2 and official platform-toolsv1.57,
using explicit platform Rust/LLVM paths, `--no-rustup-override`,
`--skip-tools-install`, `--arch v0`, jobs2 and Cargo `--locked`.
Build transcript: `.runtime/treasury-sbf-build.log`; release compilation1m36s.

Artifact: `.runtime/treasury-sbf/omni_treasury_reserve.so`.
Size:297096bytes.
SHA-256:`4e0847deadef2a339087faaca4b12f275fd4fba6017c7385d64b53e08474b979`.
ELF64 little-endian, e_machine263, flags0; build target requestedSBPFv0.
No error/stack-offset-exceeded diagnostic was emitted. This proves a produced
SBF binary, not a successful executed token transfer or runtime acceptance.
Use the dedicated fixture ID/key prepared by the parent; never substitute an
auto-generated SBF-output keypair for the declared program ID.

## Scope and remaining acceptance

These are host Rust tests, including generated account checks. They do not prove
an executed SBF transaction, successful actual SPL token CPI, local-validator or
public Devnet execution. Parent coordinates actual validator integration; native SBF compilation now passes.
No deployment, authority revocation, real token sale, user-wallet access, account
migration, app configuration or existing membership/staking/vesting contract was
performed by this module task.

The existing WSL toolchain is currently unavailable with
HCS_E_HYPERV_NOT_INSTALLED; native Windows tooling provides the compiled SBF
alternative. No host/BIOS/virtualization changes were made.
Default native Rust1.85 could not compile ctutils requiring1.87; the already
installed toolchain named1.89 successfully compiled the locked dependencies.
A redundant1.89.0 rustup acquisition failed during rollback; that process ended.
Two upstream Solana-entrypoint target_os=solana cfg warnings remain in host builds;
they did not fail compilation or tests.

Parent owns repository-level docs, review, commit/push and any separately approved
runtime deployment. The fixture program public ID is
`A1cB1hrn7bVkisuFq3ZmrTvz8oa7UvXr9oj7UWMtEcaU`; private fixture material stays in
ignored runtime and is not part of the module.
