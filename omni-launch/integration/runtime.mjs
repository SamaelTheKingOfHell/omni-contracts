import assert from 'node:assert/strict';
import * as web3 from '@solana/web3.js';
import * as spl from '@solana/spl-token';
import { createHash } from 'node:crypto';
import { decodeLaunchAccount } from '../../../scripts/omni-launch/launch-account.mjs';

export { web3, spl };
export const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
export const sha = value => createHash('sha256').update(value).digest('hex');
export const json = value => JSON.stringify(value, (_, n) => typeof n === 'bigint' ? n.toString() : n, 2);

/** Retain actual on-chain receipt errors; a timeout/provider error cannot pass an expected rejection. */
export async function send(h, label, instructions, signers = []) {
  const latest = await h.rpc.getLatestBlockhash('confirmed');
  const tx = new web3.Transaction({ ...latest, feePayer: h.payer.publicKey }).add(
    web3.ComputeBudgetProgram.setComputeUnitLimit({ units: 1_400_000 }), ...instructions);
  const unique = [...new Map([h.payer, ...signers].map(s => [s.publicKey.toBase58(), s])).values()];
  tx.sign(...unique);
  const signature = await h.rpc.sendRawTransaction(tx.serialize(), { skipPreflight: true, maxRetries: 2 });
  const retained = { label, signature, status: 'submitted' }; h.report.receipts.push(retained);
  let confirmationError;
  try { await h.rpc.confirmTransaction({ signature, ...latest }, 'confirmed'); }
  catch (error) { confirmationError = error.message; }
  let receipt;
  for (let attempt = 0; attempt < 40; attempt++) {
    receipt = await h.rpc.getTransaction(signature, { commitment: 'confirmed', maxSupportedTransactionVersion: 0 });
    if (receipt?.meta) break;
    await sleep(250);
  }
  if (!receipt?.meta) {
    Object.assign(retained, { status: 'receipt-unavailable', confirmationError });
    throw Error(`${label}: actual transaction receipt unavailable`);
  }
  Object.assign(retained, { slot: receipt.slot, error: receipt.meta.err,
    logs: receipt.meta.logMessages ?? [], fee: receipt.meta.fee,
    computeUnits: receipt.meta.computeUnitsConsumed ?? null,
    status: receipt.meta.err ? 'failed-on-chain' : 'confirmed' });
  if (receipt.meta.err) {
    const error = Error(`${label}: ${JSON.stringify(receipt.meta.err)}`);
    error.chain = true; error.receipt = retained; throw error;
  }
  return retained;
}

/** Only an observed failed chain transaction satisfies an expected rejection. */
export async function rejects(h, label, instructions, signers = [], expectedCode) {
  try { await send(h, label, instructions, signers); }
  catch (error) {
    if (error.chain !== true) throw error;
    if (expectedCode !== undefined) {
      assert.deepEqual(error.receipt.error?.InstructionError?.[1], { Custom: expectedCode },
        `${label}: rejection must reach the intended program guard`);
    }
    return error.receipt;
  }
  throw Error(`${label}: expected rejection but transaction succeeded`);
}

/** Scope each result to its observed receipts; fail-fast preserves later cases as NOT_RUN. */
export async function runCase(h, id, execute) {
  const entry = h.report.cases.find(item => item.id === id);
  assert.ok(entry); entry.startedAt = new Date().toISOString();
  const offset = h.report.receipts.length;
  try { entry.detail = await execute(); entry.status = 'PASS'; }
  catch (error) { entry.status = 'FAIL'; entry.error = error.stack; throw error; }
  finally {
    entry.finishedAt = new Date().toISOString();
    entry.receipts = h.report.receipts.slice(offset).map(r => r.signature);
  }
}

/** Exact fixed account ownership/length validation precedes controlled state decoding. */
async function owned(h, address, name, size) {
  const info = await h.rpc.getAccountInfo(address, 'confirmed');
  assert.ok(info && info.owner.equals(h.program)); assert.equal(info.data.length, size);
  const expected = createHash('sha256').update(`account:${name}`).digest().subarray(0, 8);
  assert.ok(info.data.subarray(0, 8).equals(expected)); return info.data;
}

/** Read actual launch program data with the public exact-layout decoder. */
export async function launchState(h) {
  const a = await h.rpc.getAccountInfo(h.a.launch, 'confirmed'); assert.ok(a);
  return decodeLaunchAccount({ programId: h.program.toBase58(), address: h.a.launch.toBase58(),
    owner: a.owner.toBase58(), data: a.data });
}

/** Read separated community budgets/debts; offsets match the compiled account schema. */
export async function communityState(h) {
  const d = await owned(h, h.a.config, 'CommunityConfig', 129);
  return Object.fromEntries(['questBudget', 'competitionBudget', 'questCommitted', 'competitionCommitted',
    'questPaid', 'competitionPaid', 'nextNonce'].map((name, i) => [name, d.readBigUInt64LE(72 + i * 8)]));
}

/** Read pending/activated status and exact immutable batch totals. */
export async function distributionState(h, address) {
  const d = await owned(h, address, 'CommunityDistribution', 204);
  return { notBefore: Number(d.readBigInt64LE(173)), expiresAt: Number(d.readBigInt64LE(181)),
    paid: d.readBigUInt64LE(189), claimedCount: d.readUInt32LE(197), approvals: d[201], activated: d[202] === 1 };
}

/** SPL token balance readback, never a UI-estimated balance. */
export const balance = async (h, address) => (await spl.getAccount(h.rpc, address, 'confirmed')).amount;
export const chainClock = async h => Number((await h.rpc.getAccountInfo(web3.SYSVAR_CLOCK_PUBKEY)).data.readBigInt64LE(32));

/** Bounded real Clock wait; only testers invoke this harness. */
export async function mature(h, addresses) {
  const states = await Promise.all(addresses.map(a => distributionState(h, a)));
  const until = Math.max(...states.map(s => s.notBefore)), deadline = Date.now() + 30000;
  while (await chainClock(h) < until) {
    if (Date.now() > deadline) throw Error('Local Clock did not reach approval delay within30s');
    await sleep(250);
  }
}
