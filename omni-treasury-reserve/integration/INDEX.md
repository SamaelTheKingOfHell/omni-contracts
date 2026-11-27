# Treasury reserve executed integration

- `run.mjs`: Starts an isolated loopback native validator, loads the built fixture
  program, runs real signed adversarial transactions and stops its own validator.
- `client.mjs`: Exact instruction serialization, PDA derivation and RPC state decoding.
- `suite.mjs`: Twelve adversarial custody/governance scenarios with retained receipts.
- `run-local-validator.mjs`: Preserved earlier startup runner; its `cases.mjs`
  import is incomplete. Use `run.mjs` for the indexed suite in this update.
- `README.md`: Invocation, safety scope and measured execution limits.
- `VALIDATION.md`: Retained execution result and exact SBF identity.

All ledgers, generated private fixture keys and raw transaction/log evidence live
under the ignored repository `.runtime/treasury-integration/` directory.
