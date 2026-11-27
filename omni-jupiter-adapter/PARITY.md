# Consolidated native parity requirements

Use the pinned official test kit from upstream commit
`70f56e0495b7c818e4c38e37b2007656892ca2a1`. Its `PoolTest.params` must contain
the approved `programId`, and `fixtures_dir` must contain authentic raw accounts
captured from the controlled execution with a retained source/SBF manifest.
Do not create fixtures from invented financial state and call them chain evidence.

The adapter's `get_swap_and_account_metas` returns only canonical accounts and
minimal operation bits. `SwapParams.out_amount` is not used to invent an output
floor: the official kit supplies input amount in that field. The real native
encoder and application transaction builder must bind the separately reviewed
minimum output and deadline. Production callers use `nativeSwapPlan`; an SVM
parity closure may use minimum output 1 and snapshot clock slot plus 150 solely
inside the disposable SVM.

The upstream kit asserts output delta only. The consolidated signed local-chain
cases must independently assert actual input debit, exact quote/fee/principal
custody and rejected-transaction rollback. Do not report output parity alone as
complete trade-accounting acceptance.

Required snapshot variants: untouched curve, nonzero sold/backing state, exact
normalized curve buy, cap-limited maximum-input rejection in ExactIn, graduated
pool, nonzero cumulative fee dust, prospective policy endpoints and donated
vault balances. Also verify stale refresh clears readiness, substituted owner/
PDA/mint/vault/authority is denied, unsupported ExactOut is denied and a failed
native swap cannot mutate protected 70/10 custody or any fee entitlement.

Compilation of this adapter is preparation evidence. Executing this matrix and
retaining authentic fixtures/results belongs to the owner's single final QA round.
