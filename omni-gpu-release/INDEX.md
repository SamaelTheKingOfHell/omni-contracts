# OMNI GPU release program

Immutable settlement program for the launch's 325M GPU allocation (design: `docs/OMNI_GPU_RELEASE_PROGRAM.md`). Built against launch v3: Devnet program ID `BwkK8ZTuepAXeBdudBu5vt7hxF7vzsAuvbmwcai8XfCG` (deployed 27 November, rehearsal timing, upgradeable; key in both key folders). The v2 rehearsal's build stays deployed at `3LUY3oJoHXnq54ENbSQjxyrn9iE3tFBhP4dfpsx5GfzA`.

- `src/lib.rs`: Entry points: parameter-free initialize, rate propose/approve/activate, batch propose/approve/activate, claim, close.
- `src/constants.rs`: Every economic bound as code (start rate, bounds, one-step limit, per-batch and per-epoch caps); timing per build feature (`devnet-rehearsal` or `production`, one required).
- `src/state.rs`: Config (rate, version, live proposal, commitments, epoch), rate proposals, batches with governor-bound terms, receipts.
- `src/contexts.rs`: Accounts: launch, treasury reserve, settlement authority PDA and its vault all derived from the launch.
- `src/rate.rs`: The rate controller: one live proposal, pinned version, bounds and one step re-checked at activation, notice from the threshold.
- `src/payout.rs`: Batches: unit caps, activation-time quest-rule total capped by the batch and the epoch, owner claims, dust and unclaimed release.
- `src/math.rs`: The quest rule in Q127 fixed point with 256-bit products, never above the exact value; tests against exact references.
- `src/merkle.rs`: Domain-separated merkle-sum proofs binding program, launch, batch, index, owner and units.
- `reference_vectors.py` / `reference_vectors.rs.in`: 480 exact (80-digit) references for the math tests.
- `build-sbf.sh`: SBF build with the pinned toolchain for one timing feature.
