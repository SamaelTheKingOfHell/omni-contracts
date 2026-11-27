import assert from 'node:assert/strict';
import { setTimeout as pause } from 'node:timers/promises';
import * as api from './client.mjs';
const { web3: w, token: t } = api;

/** Execute actual SBF transactions; all balances and program state are read back from RPC. */
export async function runSuite(connection, payer, summary) {
  let sequence = 0;
  const signatures = [];
  summary.transactions = signatures;
  async function send(label, ix, signers = [], reject = null) {
    const block = await connection.getLatestBlockhash('confirmed');
    const tx = new w.Transaction({ feePayer: payer.publicKey, ...block }).add(
      w.ComputeBudgetProgram.setComputeUnitLimit({ units: 400000 + ++sequence }), ix);
    tx.sign(payer, ...signers.filter(x => !x.publicKey.equals(payer.publicKey)));
    const signature = await connection.sendRawTransaction(tx.serialize(), { skipPreflight: true, maxRetries: 2 });
    const record = { label, signature }; signatures.push(record);
    try { await connection.confirmTransaction({ signature, ...block }, 'confirmed'); }
    catch (error) { record.confirmationObservation = error?.message ?? JSON.stringify(error) ?? String(error); }
    let receipt, status;
    const receiptDeadline = Date.now() + 45000;
    do {
      try {
        status = (await connection.getSignatureStatuses([signature], { searchTransactionHistory: true })).value[0];
        if (['confirmed', 'finalized'].includes(status?.confirmationStatus)) receipt = await connection.getTransaction(signature,
          { commitment: 'confirmed', maxSupportedTransactionVersion: 0 });
      } catch (error) { record.receiptReadObservation = error?.message ?? String(error); }
      if (!receipt) await pause(200);
    } while (!receipt && Date.now() < receiptDeadline);
    assert.ok(receipt, label + ': confirmed transaction receipt required');
    assert.ok(receipt.meta, label + ': transaction metadata required');
    assert.deepEqual(receipt.meta.err, status.err, label + ': receipt and status must agree');
    const logs = receipt.meta?.logMessages ?? [];
    Object.assign(record, { error: receipt.meta.err, slot: receipt.slot, confirmationStatus: status.confirmationStatus, logs });
    if (reject) {
      assert.ok(receipt.meta.err, label + ': rejection required');
      assert.match(logs.join('\n'), reject, label + ': expected failure reason');
    } else assert.equal(receipt.meta.err, null, label + ': transaction must succeed');
    return signature;
  }
  async function check(id, operation) {
    const began = Date.now();
    try { await operation(); summary.cases.push({ id, status: 'PASS', durationMs: Date.now() - began }); }
    catch (error) { summary.cases.push({ id, status: 'FAIL', error: String(error) }); throw error; }
  }
  const balance = async address => (await t.getAccount(connection, address)).amount;
  async function waitUntil(time) {
    const end = Date.now() + 30000;
    while (await api.clock(connection) < time) {
      if (Date.now() > end) throw Error('Bounded Clock wait exceeded');
      await pause(350);
    }
  }
  const signerB = w.Keypair.generate(), outsider = w.Keypair.generate(), recipientOwner = w.Keypair.generate();
  await send('fund-second-governor', w.SystemProgram.transfer({ fromPubkey: payer.publicKey, toPubkey: signerB.publicKey, lamports: 20000000 }));
  const mint = await t.createMint(connection, payer, payer.publicKey, null, 6);
  const source = await t.getOrCreateAssociatedTokenAccount(connection, payer, mint, payer.publicKey);
  await t.mintTo(connection, payer, mint, source.address, payer, 5000000n);
  await t.setAuthority(connection, payer, mint, payer, t.AuthorityType.MintTokens, null);
  const mintBefore = await t.getMint(connection, mint);
  assert.equal(mintBefore.mintAuthority, null); assert.equal(mintBefore.freezeAuthority, null);
  const reserve = api.reserveAddress(payer.publicKey, mint), vault = t.getAssociatedTokenAddressSync(mint, reserve, true);
  const recipient = (await t.getOrCreateAssociatedTokenAccount(connection, payer, mint, recipientOwner.publicKey)).address;
  const substitute = (await t.getOrCreateAssociatedTokenAccount(connection, payer, mint, outsider.publicKey)).address;
  const protectedOwner = w.Keypair.generate().publicKey;
  const protectedPrincipal = (await t.getOrCreateAssociatedTokenAccount(connection, payer, mint, protectedOwner)).address;
  await t.transfer(connection, payer, source.address, protectedPrincipal, payer, 500000n);
  const fixedSigners = [payer.publicKey, signerB.publicKey];
  const mutableMint = await t.createMint(connection, payer, payer.publicKey, null, 6);
  const mutableReserve = api.reserveAddress(payer.publicKey, mutableMint);
  const mutableVault = t.getAssociatedTokenAddressSync(mutableMint, mutableReserve, true);
  summary.fixture = { mint: mint.toBase58(), reserve: reserve.toBase58(), vault: vault.toBase58(),
    recipient: recipient.toBase58(), protectedPrincipal: protectedPrincipal.toBase58(), supply: String(mintBefore.supply) };
  await check('RESERVE-001-invalid-governance', async () => {
    await send('threshold-one', api.initialize(payer.publicKey, mint, reserve, vault, fixedSigners, 1), [], /InvalidGovernance/);
    assert.equal(await connection.getAccountInfo(reserve), null);
    await send('duplicate-signers', api.initialize(payer.publicKey, mint, reserve, vault, [payer.publicKey, payer.publicKey], 2), [], /InvalidGovernance/);
    await send('mutable-mint', api.initialize(payer.publicKey, mutableMint, mutableReserve, mutableVault, fixedSigners, 2), [], /InvalidMint/);
    assert.equal(await connection.getAccountInfo(mutableReserve), null);
  });
  await check('RESERVE-002-fixed-mint-custody', async () => {
    await send('initialize-valid', api.initialize(payer.publicKey, mint, reserve, vault, fixedSigners, 2));
    await t.transfer(connection, payer, source.address, vault, payer, 1000000n);
    assert.equal(await balance(vault), 1000000n);
  });
  const now = await api.clock(connection);
  const a = api.propose(payer.publicKey, reserve, mint, recipientOwner.publicKey, recipient, 0, 600000n, now + 4, now + 100);
  const b = api.propose(payer.publicKey, reserve, mint, recipientOwner.publicKey, recipient, 1, 500000n, now + 4, now + 100);
  await check('RESERVE-003-draft-no-approval', async () => {
    await send('propose-a', a.instruction);
    await send('propose-b', b.instruction);
    const s = await api.state(connection, reserve, a.proposal);
    assert.equal(s.reserved, 0n); assert.equal(s.approvals, 0); assert.equal(s.status, 0);
    await send('execute-draft', api.execute(reserve, a.proposal, mint, vault, recipientOwner.publicKey, recipient), [], /NotApproved/);
  });
  await check('RESERVE-004-unsigned-and-foreign-approval', async () => {
    await send('unsigned-second-governor', api.approve(signerB.publicKey, reserve, a.proposal, mint, vault, false), [], /AccountNotSigner/);
    await send('unauthorized-governor', api.approve(outsider.publicKey, reserve, a.proposal, mint, vault), [outsider], /Unauthorized/);
  });
  await check('RESERVE-005-duplicate-is-idempotent', async () => {
    await send('first-approval', api.approve(payer.publicKey, reserve, a.proposal, mint, vault));
    const before = await api.state(connection, reserve, a.proposal);
    await send('same-approval-new-transaction', api.approve(payer.publicKey, reserve, a.proposal, mint, vault));
    assert.deepEqual(await api.state(connection, reserve, a.proposal), before);
    assert.equal(before.reserved, 0n); assert.equal(before.approvals, 1);
    await send('execute-one-vote', api.execute(reserve, a.proposal, mint, vault, recipientOwner.publicKey, recipient), [], /NotApproved/);
  });
  await check('RESERVE-006-quorum-delay', async () => {
    await send('second-approval', api.approve(signerB.publicKey, reserve, a.proposal, mint, vault), [signerB]);
    const s = await api.state(connection, reserve, a.proposal);
    assert.equal(s.reserved, 600000n); assert.equal(s.approvals, 3); assert.equal(s.status, 1);
    assert.ok(await api.clock(connection) < s.executeAfter, 'Fixture must reach early-execution window');
    await send('early-execution', api.execute(reserve, a.proposal, mint, vault, recipientOwner.publicKey, recipient), [], /InvalidExecutionTime/);
  });
  await check('RESERVE-007-overcommit-atomicity', async () => {
    await send('campaign-b-first-approval', api.approve(payer.publicKey, reserve, b.proposal, mint, vault));
    await send('campaign-b-insufficient-reserve', api.approve(signerB.publicKey, reserve, b.proposal, mint, vault), [signerB], /InsufficientReserve/);
    const s = await api.state(connection, reserve, b.proposal);
    assert.equal(s.reserved, 600000n); assert.equal(s.approvals, 1); assert.equal(s.status, 0);
  });
  await waitUntil((await api.state(connection, reserve, a.proposal)).executeAfter);
  await check('RESERVE-008-bound-destination-and-principal', async () => {
    await send('substituted-recipient', api.execute(reserve, a.proposal, mint, vault, recipientOwner.publicKey, substitute), [], /ConstraintAddress/);
    await send('substituted-vault', api.execute(reserve, a.proposal, mint, protectedPrincipal, recipientOwner.publicKey, recipient), [], /ConstraintTokenOwner/);
    await send('substituted-owner', api.execute(reserve, a.proposal, mint, vault, outsider.publicKey, recipient), [], /ConstraintAddress/);
    await send('substituted-mint', api.execute(reserve, a.proposal, mutableMint, vault, recipientOwner.publicKey, recipient), [], /ConstraintAddress|ConstraintHasOne/);
    assert.equal(await balance(protectedPrincipal), 500000n);
  });
  await check('RESERVE-009-exact-cpi-once', async () => {
    await send('execute-approved', api.execute(reserve, a.proposal, mint, vault, recipientOwner.publicKey, recipient));
    assert.equal(await balance(vault), 400000n); assert.equal(await balance(recipient), 600000n);
    const s = await api.state(connection, reserve, a.proposal); assert.equal(s.reserved, 0n); assert.equal(s.status, 2);
    await send('execute-again', api.execute(reserve, a.proposal, mint, vault, recipientOwner.publicKey, recipient), [], /NotApproved/);
  });
  await check('RESERVE-010-expiry-releases-once', async () => {
    const current = await api.clock(connection);
    const expiring = api.propose(payer.publicKey, reserve, mint, recipientOwner.publicKey, recipient, 2, 300000n, current + 4, current + 12);
    await send('propose-expiring', expiring.instruction);
    await send('expiring-vote-one', api.approve(payer.publicKey, reserve, expiring.proposal, mint, vault));
    await send('expiring-vote-two', api.approve(signerB.publicKey, reserve, expiring.proposal, mint, vault), [signerB]);
    assert.equal((await api.state(connection, reserve, expiring.proposal)).reserved, 300000n);
    await send('expire-too-early', api.expire(reserve, expiring.proposal), [], /NotExpirable/);
    await waitUntil(current + 12);
    await send('execute-after-expiry', api.execute(reserve, expiring.proposal, mint, vault, recipientOwner.publicKey, recipient), [], /InvalidExecutionTime/);
    await send('expire-approved', api.expire(reserve, expiring.proposal));
    const s = await api.state(connection, reserve, expiring.proposal); assert.equal(s.reserved, 0n); assert.equal(s.status, 3);
    await send('expire-again', api.expire(reserve, expiring.proposal), [], /NotExpirable/);
  });
  await check('RESERVE-011-later-campaign-needs-fresh-quorum', async () => {
    const current = await api.clock(connection);
    const next = api.propose(payer.publicKey, reserve, mint, recipientOwner.publicKey, recipient, 3, 100000n, current + 4, current + 60);
    await send('propose-later-fundraising', next.instruction);
    await send('later-before-quorum', api.execute(reserve, next.proposal, mint, vault, recipientOwner.publicKey, recipient), [], /NotApproved/);
    const s = await api.state(connection, reserve, next.proposal); assert.equal(s.approvals, 0); assert.equal(s.reserved, 0n);
  });
  await check('RESERVE-012-supply-and-protected-obligations-preserved', async () => {
    const after = await t.getMint(connection, mint);
    assert.equal(after.supply, mintBefore.supply); assert.equal(after.mintAuthority, null); assert.equal(after.freezeAuthority, null);
    assert.equal(await balance(protectedPrincipal), 500000n); assert.equal(await balance(substitute), 0n);
  });
}
