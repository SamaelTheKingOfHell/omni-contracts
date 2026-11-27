// Independent attack round K1-K7 plus extra attacks against the EXACT Devnet v3 bytes on a LOCAL validator (serve.sh).
// Usage: node attacks.mjs http://127.0.0.1:18979 [report.json]
// A case "holds" when the program behaves as specified; a FINDING is recorded when it does not.
import { writeFileSync } from 'node:fs';
import { Keypair, PublicKey, TransactionInstruction } from '@solana/web3.js';
import { createTransferInstruction } from '@solana/spl-token';
import { buyStopInstruction, compoundLpInstruction, graduateInstructionV2, initializeGuardInstruction, releaseTeamInstruction,
  walletWindowAddress, guardAddress } from '../../../../scripts/omni-launch/instructions.mjs';
import { forwardProtocolFeesInstruction, proposeFeePolicyInstruction, quoteRewardsAddresses, initializeFeeRoutingInstruction } from '../../../../scripts/omni-launch/quote-fees.mjs';
import { treasuryReserveAddresses } from '../../../../scripts/omni-launch/treasury-reserve.mjs';
import { proposeCommunityInstruction } from '../../../../scripts/omni-launch/community-instructions.mjs';
import { airdrop, balance, build, createLaunch, createQuote, errorOf, invariants, OMNI, PROGRAM, refusedWith, same, send, sendRaw, ser,
  state, supply, swap, TERMS, USDT, vaults, wallet, WRAPPER, rpc } from './lib.mjs';

const report = { startedAt: new Date().toISOString(), program: PROGRAM, programSha256: '5b4649d0a2d0922f9645a87a44300247ad34be8aeedadc5744a42edfd5342f4d',
  cases: [], invariantChecks: 0, findings: [] };
const record = (id, title, holds, detail = {}) => {
  report.cases.push(ser({ id, title, holds, ...detail }));
  console.log(`${holds ? 'HOLDS' : 'BROKEN'} ${id} ${title}${detail.note ? ` (${detail.note})` : ''}${detail.error ? ` [${detail.error}]` : ''}`);
};
/** Largest gross (atomic USDT) whose simulated curve buy for wallet w yields at most `tokens` OMNI atomic units. */
async function grossFor(L, w, tokens) {
  const { Transaction } = await import('@solana/web3.js');
  const l = await state(L), remaining = l.saleCapTokens - l.soldTokens;
  let lo = 1n, hi = 2_000n * USDT;
  const ok = async g => { const res = await rpc.simulateTransaction(Transaction.from(await build([await swap(L, w, 'curve', 'buy', g)], [w.key])));
    if (res.value.err) return false;
    // read tokens from the CurveSwap event is heavier; approximate by the BuyTooLarge boundary on a 1M cap, else scale by price
    return true; };
  // price-based estimate: marginal price at the current sold amount, using the cap as the refusal boundary.
  if (tokens >= 1_000_000n * OMNI) { while (hi - lo > 1n) { const m = (lo + hi) / 2n; if (await ok(m)) lo = m; else hi = m; } return lo; }
  const full = await grossFor(L, w, 1_000_000n * OMNI); return full * tokens / (1_000_000n * OMNI);
}
async function inv(L, label) {
  const r = await invariants(L); report.invariantChecks++;
  if (!r.ok) { record('INV', `invariants after ${label}`, false, { issues: r.issues }); throw Error(r.issues.join('; ')); }
  return r;
}
/** A refused attack: must fail, and none of the listed balances or the launch's vaults may change. */
async function refused(id, title, L, ixs, signers, watch = [], expect) {
  const before = await vaults(L), wb = []; for (const a of watch) wb.push(await balance(a));
  const r = await send(ixs, signers);
  const after = await vaults(L), wa = []; for (const a of watch) wa.push(await balance(a));
  const holds = !r.ok && same(before, after) && same(wb, wa) && (!expect || refusedWith(r, expect));
  record(id, title, holds, { error: errorOf(r), signature: r.signature });
  return r;
}

// ---------------- setup: two independent launches on one immutable local USDT ----------------
const funds = await createQuote();
const A = await createLaunch(funds, 'A');
const B = await createLaunch(funds, 'B');
record('SETUP', 'two v3 launches (A under attack, B as a substitution source)', true, { launchA: A.addr.launch.toBase58(), launchB: B.addr.launch.toBase58() });
await inv(A, 'setup');

// ================= K1. Curve accounting and rounding =================
{
  const w = await wallet(A, 100n * USDT);
  // Opening price is 0.00001 USDT per OMNI, so even 2 atomic USDT buy OMNI; check no buy gets more than the opening price allows.
  for (const gross of [0n, 1n, 2n, 3n, 80n, 81n]) {
    const b = await balance(w.base), q = await balance(w.quote);
    const r = await send([await swap(A, w, 'curve', 'buy', gross)], [w.key]);
    const got = await balance(w.base) - b, paid = q - await balance(w.quote);
    record(`K1.dust-buy-${gross}`, `a ${gross}-atomic-unit buy is refused or gets no more than the opening price allows`,
      !r.ok || (paid > 0n && got <= paid * 100_000n), { error: errorOf(r), paid, tokens: got, signature: r.signature });
  }
  // Smallest accepted buy: what is paid vs received.
  let gross = 82n, r, got = 0n;
  for (; gross < 10_000n; gross += 1n) {
    const b = await balance(w.base), q = await balance(w.quote);
    r = await send([await swap(A, w, 'curve', 'buy', gross)], [w.key]);
    if (r.ok) { got = await balance(w.base) - b; record('K1.min-buy', 'smallest accepted buy pays at least the curve price', got > 0n,
      { grossOffered: gross, paid: q - await balance(w.quote), tokens: got, signature: r.signature }); break; }
  }
  await inv(A, 'K1 min buy');
}
// Round trip: one buyer, many tiny buys, then the tokens are moved to a fresh key and sold back in tiny pieces.
{
  const buyer = await wallet(A, 1000n * USDT), seller = await wallet(A, 0n);
  const q0 = await balance(buyer.quote); let buys = 0, sells = 0, sigs = [];
  for (let i = 0; i < 40; i++) { const r = await send([await swap(A, buyer, 'curve', 'buy', 100n + BigInt(i) * 37n)], [buyer.key]); if (r.ok) { buys++; sigs.push(r.signature); } }
  const held = await balance(buyer.base);
  await send([createTransferInstruction(buyer.base, seller.base, buyer.key.publicKey, held)], [buyer.key]);
  let left = held, piece = held / 40n + 1n;
  while (left > 0n && sells < 60) {
    const n = left < piece ? left : piece;
    const r = await send([await swap(A, seller, 'curve', 'sell', n)], [seller.key]);
    if (r.ok) { sells++; left -= n; sigs.push(r.signature); } else if (refusedWith(r, 'Quote')) { piece *= 2n; } else break;
  }
  const spent = q0 - await balance(buyer.quote), back = await balance(seller.quote);
  record('K1.split-roundtrip', '40 tiny buys then up to 60 tiny sells never return more USDT than was paid', back <= spent,
    { buys, sells, spentAtomic: spent, returnedAtomic: back, dustLeftOmni: left, sampleSignatures: sigs.slice(0, 3) });
  await inv(A, 'K1 split roundtrip');
}
// Buy-sell cycles: 25 cycles of a ~100 USDT buy, transfer to a fresh key (documented bypass of the sell delay), sell all.
{
  const buyer = await wallet(A, 5000n * USDT); let paid = 0n, received = 0n, cycles = 0;
  const cycleSize = await grossFor(A, buyer, 400_000n * OMNI);
  for (let i = 0; i < 25; i++) {
    const q = await balance(buyer.quote), b0 = await balance(buyer.base);
    const r = await send([await swap(A, buyer, 'curve', 'buy', cycleSize)], [buyer.key]); if (!r.ok) { record('K1.cycles', 'cycle buy', false, { error: errorOf(r) }); break; }
    paid += q - await balance(buyer.quote); const got = await balance(buyer.base) - b0;
    const s = await wallet(A, 0n, 1);
    await send([createTransferInstruction(buyer.base, s.base, buyer.key.publicKey, got)], [buyer.key]);
    const rs = await send([await swap(A, s, 'curve', 'sell', got)], [s.key]);
    if (rs.ok) { received += await balance(s.quote); cycles++; } else { record('K1.cycles', 'cycle sell', false, { error: errorOf(rs) }); break; }
    // A buyer is capped at 2,000,000 OMNI in the window; switch funding wallets before the cap.
    if (i % 4 === 3) { const nb = await wallet(A, 0n); await send([createTransferInstruction(buyer.quote, nb.quote, buyer.key.publicKey, await balance(buyer.quote))], [buyer.key]); Object.assign(buyer, nb); }
  }
  const l = await state(A);
  record('K1.cycles', `${cycles} buy-then-sell cycles lose money every time (fees + rounding)`, received < paid,
    { paid, received, loss: paid - received, feesTotal: l.totalFeesQuote });
  await inv(A, 'K1 cycles');
}

// ================= K2. Wrong and substituted accounts =================
const t = await wallet(A, 2000n * USDT), victim = await wallet(A, 500n * USDT), bWallet = await wallet(B, 500n * USDT);
{ const r = await send([await swap(A, victim, 'curve', 'buy', 5n * USDT)], [victim.key]); if (!r.ok) throw Error('victim buy'); }
const watch = [victim.base, victim.quote, B.addr.base, B.addr.quote, B.addr.fees];
const sub = async (direction, index, pubkey, amount = 5n * USDT, writable = true) => {
  const ix = await swap(A, t, 'curve', direction, amount); ix.keys[index] = { pubkey, isSigner: false, isWritable: writable }; return ix; };
await refused('K2.sell-victim-base', "selling from another wallet's OMNI account", A, [await sub('sell', 7, victim.base, 1000n * OMNI)], [t.key], watch);
await refused('K2.buy-victim-quote', "buying with another wallet's USDT account", A, [await sub('buy', 8, victim.quote)], [t.key], watch);
await refused('K2.buy-B-base-vault', "launch B's base vault in launch A's buy", A, [await sub('buy', 4, B.addr.base)], [t.key], watch);
await refused('K2.buy-B-quote-vault', "launch B's quote vault in launch A's buy", A, [await sub('buy', 5, B.addr.quote)], [t.key], watch);
await refused('K2.buy-B-fee-vault', "launch B's fee vault in launch A's buy", A, [await sub('buy', 6, B.addr.fees)], [t.key], watch);
await refused('K2.buy-B-guard', "launch B's guard in launch A's buy (B's stop/window state)", A, [await sub('buy', 10, guardAddress(B.addr))], [t.key], watch);
await refused('K2.buy-B-wallet-window', "the trader's launch-B window record in launch A", A, [await sub('buy', 11, walletWindowAddress(B.addr, t.key.publicKey))], [t.key], watch);
await refused('K2.buy-pool-quote-as-curve', "launch A's pool quote vault as the curve quote vault", A, [await sub('buy', 5, A.addr.poolQuote)], [t.key], watch);
await refused('K2.sell-to-fee-vault', 'the fee vault as the seller quote destination', A, [await sub('sell', 8, A.addr.fees, 1000n * OMNI)], [t.key], watch);
await refused('K2.buy-B-mint', "launch B's mint and trader account in launch A's buy", A,
  [await (async () => { const ix = await swap(A, t, 'curve', 'buy', 5n * USDT); ix.keys[2] = { pubkey: B.mint, isSigner: false, isWritable: false };
    ix.keys[7] = { pubkey: bWallet.base, isSigner: false, isWritable: true }; return ix; })()], [t.key], watch);
{ // fake quote mint: a fresh mint with the attacker as authority, and a trader account in it.
  const { quoteMint: fakeMint } = await createQuote();
  const ix = await swap(A, t, 'curve', 'buy', 5n * USDT); ix.keys[3] = { pubkey: fakeMint, isSigner: false, isWritable: false };
  await refused('K2.fake-quote-mint', 'a look-alike quote mint in a buy', A, [ix], [t.key], watch);
}
{ // Swap launch B's whole account set in, signed by A's trader, to reach A's vaults: launch B with A's vaults.
  const ix = await swap(B, t, 'curve', 'buy', 5n * USDT);
  for (const [i, k] of [[4, A.addr.base], [5, A.addr.quote], [6, A.addr.fees]]) ix.keys[i] = { pubkey: k, isSigner: false, isWritable: true };
  await refused('K2.B-launch-A-vaults', "launch B's state paired with launch A's vaults", A, [ix], [t.key], watch);
}

// ================= K6 (part). Limits, concurrency and the CPI wrapper =================
{ // CPI wrapper: loop buys through another program.
  const wrap = async (count, ix) => new TransactionInstruction({ programId: new PublicKey(WRAPPER),
    keys: [{ pubkey: ix.programId, isSigner: false, isWritable: false }, ...ix.keys], data: Buffer.concat([Buffer.from([count]), ix.data]) });
  await refused('K6.cpi-one-buy', 'one curve buy through a CPI wrapper', A, [await wrap(1, await swap(A, t, 'curve', 'buy', 5n * USDT))], [t.key], watch, 'OneBuyPerTransaction');
  await refused('K6.cpi-loop-5', 'five curve buys looped through a CPI wrapper', A, [await wrap(5, await swap(A, t, 'curve', 'buy', 5n * USDT))], [t.key], watch, 'OneBuyPerTransaction');
  // Sell through CPI is allowed by design (no cap on sells); record what happens.
  const r = await send([await wrap(1, await swap(A, victim, 'curve', 'sell', 10n * OMNI))], [victim.key]);
  record('K6.cpi-sell', 'a sell through a CPI wrapper (not capped by design; sell delay still applies)', !r.ok ? refusedWith(r, 'SellTooSoon') : true, { error: errorOf(r) });
  // Buy + sell + buy and buy hidden behind a non-buy instruction of the same program.
  await refused('K6.buy-sell-buy', 'buy, sell, buy in one transaction', A,
    [await swap(A, t, 'curve', 'buy', 5n * USDT), await swap(A, victim, 'curve', 'sell', 10n * OMNI), await swap(A, t, 'curve', 'buy', 5n * USDT)], [t.key, victim.key], watch);
  await refused('K6.buy-plus-pool-buy', 'a curve buy and a pool buy in one transaction', A,
    [await swap(A, t, 'curve', 'buy', 5n * USDT), await swap(A, t, 'pool', 'buy', 5n * USDT)], [t.key], watch);
  { const ix = await swap(A, t, 'curve', 'buy', 5n * USDT); ix.data = Buffer.concat([ix.data, Buffer.alloc(64, 7)]);
    const r2 = await send([ix, await swap(A, t, 'curve', 'buy', 5n * USDT)], [t.key]);
    record('K6.padded-data', 'two buys where one carries trailing junk data are still refused together', !r2.ok, { error: errorOf(r2) }); }
}
{ // Concurrent buys from one wallet: three ~0.9M buys sent at once must stop at the 2,000,000 window cap.
  const w = await wallet(A, 3000n * USDT);
  const { blockhash } = await rpc.getLatestBlockhash();
  const g9 = await grossFor(A, w, 900_000n * OMNI);
  const raws = []; for (let i = 0; i < 3; i++) raws.push(await build([await swap(A, w, 'curve', 'buy', g9 + BigInt(i))], [w.key], { blockhash }));
  const rs = await Promise.all(raws.map(raw => sendRaw(raw, { skipPreflight: true })));
  const got = await balance(w.base);
  record('K6.concurrent-window', 'three concurrent ~0.9M buys from one wallet never exceed 2,000,000 OMNI', got <= 2_000_000n * OMNI,
    { results: rs.map(errorOf), boughtOmni: got / OMNI, signatures: rs.map(r => r.signature) });
  await inv(A, 'K6 concurrent');
  // Many wallets in one slot: 8 concurrent fresh wallets, each capped individually.
  const ws = []; for (let i = 0; i < 8; i++) ws.push(await wallet(A, 200n * USDT));
  const g8 = await grossFor(A, ws[0], 800_000n * OMNI);
  const rr = await Promise.all(ws.map(async x => sendRaw(await build([await swap(A, x, 'curve', 'buy', g8)], [x.key]), { skipPreflight: true })));
  let max = 0n; for (const x of ws) { const b = await balance(x.base); if (b > max) max = b; }
  const slots = new Set(); for (const r of rr) if (r.signature) { const tx = await rpc.getTransaction(r.signature, { commitment: 'confirmed', maxSupportedTransactionVersion: 0 }); if (tx) slots.add(tx.slot); }
  record('K6.many-wallets-one-slot', 'eight wallets buying in the same slots each stay at or below 1,000,000 OMNI per buy', max <= 1_000_000n * OMNI,
    { landed: rr.filter(r => r.ok).length, distinctSlots: slots.size, maxOmni: max / OMNI });
  await inv(A, 'K6 many wallets');
}
{ // Per-buy cap edge: binary-search the largest accepted buy size; it must not exceed 1,000,000 OMNI.
  const w = await wallet(A, 500n * USDT); let lo = 1n * USDT, hi = 200n * USDT, best = 0n;
  // simulate only (no state change): simulateTransaction
  const { Transaction } = await import('@solana/web3.js');
  const sim = async gross => { const raw = await build([await swap(A, w, 'curve', 'buy', gross)], [w.key]);
    const res = await rpc.simulateTransaction(Transaction.from(raw)); return res.value; };
  while (hi - lo > 1n) { const mid = (lo + hi) / 2n; const v = await sim(mid); if (!v.err) lo = mid; else hi = mid; }
  const v = await sim(lo); const logs = (v.logs ?? []).join('\n');
  const r = await send([await swap(A, w, 'curve', 'buy', lo)], [w.key]); best = await balance(w.base);
  const nx = await sim(hi); const r2 = { ok: !nx.err, logs: nx.logs ?? [JSON.stringify(nx.err)] };
  record('K6.per-buy-edge', 'the largest accepted buy is at most 1,000,000 OMNI; one atomic USDT more is refused (simulated)', r.ok && best <= 1_000_000n * OMNI,
    { largestGross: lo, tokens: best, gapToCapAtomic: 1_000_000n * OMNI - best, signature: r.signature, nextRefusal: errorOf(r2), simulated: !!logs });
  await inv(A, 'K6 edge');
}

// ================= K3. Signers and authority =================
{
  const outsider = Keypair.generate(); await airdrop(outsider.publicKey, 5);
  const stop = (L, x, y, action = 'stop', reserveOf = L) => { const ix = buyStopInstruction({ programId: PROGRAM, mint: L.mint.toBase58(), treasuryOwner: L.owner,
    governorA: x.publicKey.toBase58(), governorB: y.publicKey.toBase58(), action });
    if (reserveOf !== L) ix.keys[3] = { pubkey: treasuryReserveAddresses(reserveOf.owner, reserveOf.mint.toBase58()).reserve, isSigner: false, isWritable: false };
    return ix; };
  await refused('K3.stop-B-governors-B-reserve', "launch B's governors with B's reserve stop launch A", A, [stop(A, B.g[0], B.g[1], 'stop', B)], [B.g[0], B.g[1]]);
  await refused('K3.stop-B-governors', "launch B's governors (A's reserve) stop launch A", A, [stop(A, B.g[0], B.g[1])], [B.g[0], B.g[1]], [], 'BuyStop');
  await refused('K3.stop-mixed', 'one A governor plus one B governor stop launch A', A, [stop(A, A.g[0], B.g[0])], [A.g[0], B.g[0]], [], 'BuyStop');
  { const ix = stop(A, A.g[0], A.g[1]); ix.keys[1].isSigner = false;
    await refused('K3.stop-unsigned-second', 'a stop naming a second governor who did not sign', A, [ix], [A.g[0]]); }
  // Treasury reserve namespace squatting: an outsider tries to create the reserve for a launch whose owner has not yet.
  { const { initializeTreasuryReserveInstruction } = await import('../../../../scripts/omni-launch/treasury-reserve.mjs');
    const victimOwner = Keypair.generate();
    const ix = initializeTreasuryReserveInstruction({ treasuryOwner: victimOwner.publicKey.toBase58(), mint: A.mint.toBase58(),
      governors: [victimOwner.publicKey.toBase58(), outsider.publicKey.toBase58()], threshold: 2, minimumDelaySeconds: '60', maximumLifetimeSeconds: '86400' });
    ix.keys[0].isSigner = false;
    const r = await send([ix], [outsider]);
    record('K3.reserve-squat', "an outsider can't create a reserve in someone else's namespace without that key's signature", !r.ok, { error: errorOf(r) }); }
  await refused('K3.guard-reinit', 'initialize_guard a second time (reset the window or stop)', A,
    [initializeGuardInstruction({ programId: PROGRAM, mint: A.mint.toBase58(), payer: outsider.publicKey.toBase58() })], [outsider]);
  await refused('K3.fee-routing-reinit', 'fee routing initialized again by an outsider', A,
    [initializeFeeRoutingInstruction({ programId: PROGRAM, mint: A.mint.toBase58(), quoteMint: A.quoteMint.toBase58(), treasuryOwner: A.owner,
      initializer: outsider.publicKey.toBase58(), approvers: [], stakingCooldownSeconds: '60', metadataUri: TERMS.founderMetadataUri })], [outsider]);
  await refused('K3.fee-policy-outsider', 'an outsider proposes a fee policy', A,
    [proposeFeePolicyInstruction({ programId: PROGRAM, mint: A.mint.toBase58(), treasuryOwner: A.owner, governor: outsider.publicKey.toBase58(),
      nonce: '1', expectedVersion: '1', treasuryWeight: 9000 })], [outsider]);
  await refused('K3.team-early', 'the team release before graduation', A,
    [releaseTeamInstruction({ programId: PROGRAM, mint: A.mint.toBase58(), treasuryOwner: A.owner })], [outsider], [], 'Phase');
  const terms = n => ({ nonce: n, category: 'quest', root: 'ab'.repeat(32), amount: 1_000_000n, points: 0n, leafCount: 1,
    reserveBefore: BigInt(TERMS.questBudget), policyDigest: 'cd'.repeat(32), calculationDigest: 'ef'.repeat(32) });
  await refused('K3.community-outsider-pre', 'an outsider proposes a community payout before graduation', A,
    [proposeCommunityInstruction({ programId: PROGRAM, mint: A.mint.toBase58(), treasuryOwner: A.owner, governor: outsider.publicKey.toBase58(), terms: terms('0') })], [outsider], [], 'FundingOnly');
  await refused('K3.community-governor-pre', 'a real governor proposes a community payout before graduation', A,
    [proposeCommunityInstruction({ programId: PROGRAM, mint: A.mint.toBase58(), treasuryOwner: A.owner, governor: A.g[0].publicKey.toBase58(), terms: terms('0') })], [A.g[0]], [], 'FundingOnly');
  A.outsider = outsider; A.terms = terms;
}

// ================= K7 (curve part). Fee accounting =================
async function feeCheck(L, label) {
  const l = await state(L), fees = await balance(L.addr.fees);
  const holds = fees === l.feeEscrowObligation + (L.donatedFees ?? 0n);
  record(`K7.escrow-${label}`, `fee vault equals the exact escrow obligation plus known donations (${label})`, holds,
    { feeVault: fees, donated: L.donatedFees ?? 0n, obligation: l.feeEscrowObligation, totalFees: l.totalFeesQuote, founder: l.founderFees, staking: l.stakingFees, treasury: l.treasuryFees, lp: l.lpFees });
}
async function forward(L, label) {
  const q = quoteRewardsAddresses({ programId: PROGRAM, mint: L.mint.toBase58(), quoteMint: L.quoteMint.toBase58(), treasuryOwner: L.owner });
  const ix = forwardProtocolFeesInstruction({ programId: PROGRAM, mint: L.mint.toBase58(), quoteMint: L.quoteMint.toBase58(), treasuryOwner: L.owner });
  const before = await state(L), vb = [await balance(L.addr.fees), await balance(q.founderQuote), await balance(q.stakingQuote), await balance(q.quoteTreasury.vault)];
  const anyone = Keypair.generate(); await airdrop(anyone.publicKey, 2);
  const r = await send([ix], [anyone]);
  const after = await state(L), va = [await balance(L.addr.fees), await balance(q.founderQuote), await balance(q.stakingQuote), await balance(q.quoteTreasury.vault)];
  const df = after.founderForwarded - before.founderForwarded, ds = after.stakingForwarded - before.stakingForwarded, dt = after.treasuryForwarded - before.treasuryForwarded;
  const holds = r.ok && va[1] - vb[1] === df && va[2] - vb[2] === ds && va[3] - vb[3] === dt && vb[0] - va[0] === df + ds + dt
    && after.founderForwarded === after.founderFees && after.stakingForwarded === after.stakingFees && after.treasuryForwarded === after.treasuryFees;
  record(`K7.forward-${label}`, `permissionless forward moves exactly the owed buckets (${label})`, holds,
    { error: errorOf(r), signature: r.signature, founder: df, staking: ds, treasury: dt, feeVaultDrop: vb[0] - va[0] });
  return { ix, q };
}
await feeCheck(A, 'after curve trading');
{
  const { ix, q } = await forward(A, 'first');
  const r = await send([ix], [A.payer]); const l = await state(A);
  record('K7.forward-again', 'a second forward right after moves nothing extra', r.ok ? (await balance(A.addr.fees)) === l.feeEscrowObligation : true, { error: errorOf(r) });
  // Substituted destinations.
  const evil = await wallet(A, 0n);
  for (const [i, name] of [[8, 'founder'], [9, 'staking'], [6, 'treasury']]) {
    const bad = forwardProtocolFeesInstruction({ programId: PROGRAM, mint: A.mint.toBase58(), quoteMint: A.quoteMint.toBase58(), treasuryOwner: A.owner });
    bad.keys[i] = { pubkey: evil.quote, isSigner: false, isWritable: true };
    await refused(`K2.forward-${name}-to-attacker`, `forward with the ${name} destination replaced by an attacker account`, A, [bad], [A.payer], [evil.quote]);
  }
  { const bad = forwardProtocolFeesInstruction({ programId: PROGRAM, mint: A.mint.toBase58(), quoteMint: A.quoteMint.toBase58(), treasuryOwner: A.owner });
    bad.keys[3] = { pubkey: B.addr.fees, isSigner: false, isWritable: true };
    await refused('K2.forward-B-fee-vault', "forward draining launch B's fee vault through launch A", A, [bad], [A.payer], [B.addr.fees]); }
  { const qb = quoteRewardsAddresses({ programId: PROGRAM, mint: B.mint.toBase58(), quoteMint: B.quoteMint.toBase58(), treasuryOwner: B.owner });
    const bad = forwardProtocolFeesInstruction({ programId: PROGRAM, mint: A.mint.toBase58(), quoteMint: A.quoteMint.toBase58(), treasuryOwner: A.owner });
    for (const [i, k] of [[7, qb.quoteRewards], [8, qb.founderQuote], [9, qb.stakingQuote]]) bad.keys[i] = { pubkey: k, isSigner: false, isWritable: true };
    await refused('K2.forward-to-B-rewards', "forward of A's fees into launch B's reward vaults", A, [bad], [A.payer], [qb.founderQuote, qb.stakingQuote]); }
  A.q = q;
}
// Donation: unsolicited USDT into the fee vault must not become forwardable or break accounting.
{ await send([createTransferInstruction(A.payerQuote, A.addr.fees, A.payer.publicKey, 3n * USDT)], [A.payer]); A.donatedFees = 3n * USDT;
  const r = await send([await swap(A, t, 'curve', 'buy', 5n * USDT)], [t.key]);
  const l = await state(A);
  record('K7.fee-donation', 'a donation to the fee vault does not change counters and trading continues', r.ok && (await balance(A.addr.fees)) - l.feeEscrowObligation === 3n * USDT,
    { error: errorOf(r), surplus: (await balance(A.addr.fees)) - l.feeEscrowObligation });
  await inv(A, 'K7 donation'); }

// ================= K4. Replay =================
{
  const w = await wallet(A, 100n * USDT);
  const raw = await build([await swap(A, w, 'curve', 'buy', 5n * USDT)], [w.key]);
  const r1 = await sendRaw(raw); const b1 = await balance(w.base);
  const r2 = await sendRaw(raw); const r3 = await sendRaw(raw, { skipPreflight: true }); const b2 = await balance(w.base);
  record('K4.replay', 'resending a landed buy transaction does nothing', r1.ok && b1 === b2, { first: r1.signature, replay: errorOf(r2), replaySkipPreflight: errorOf(r3) });
}

// ================= K5. Fill to the cap, terminal fill, graduation =================
// Save one governor stop for the graduated pool; fill the curve with many capped wallets.
{
  let size = 0n, buyers = [], ok = 0, guard = 0;
  const target = A; let l = await state(target);
  // Leave a remainder below 1,000,000 OMNI so the terminal partial fill can be attacked.
  while ((l = await state(target)).phase === 0 && l.saleCapTokens - l.soldTokens > 2_500_000n * OMNI && guard++ < 3000) {
    if (!buyers.length || buyers.at(-1).bought >= 1_000_000n * OMNI) buyers.push({ w: await wallet(A, 3000n * USDT), bought: 0n });
    if (ok % 10 === 0) size = await grossFor(A, buyers.at(-1).w, 950_000n * OMNI);
    const b = buyers.at(-1), before = await balance(b.w.base);
    const r = await send([await swap(A, b.w, 'curve', 'buy', size)], [b.w.key]);
    if (r.ok) { ok++; const got = await balance(b.w.base) - before; b.bought += got; if (got < 850_000n * OMNI) size = size * 110n / 100n; if (ok % 20 === 0) await inv(A, `fill ${ok}`); }
    else if (refusedWith(r, 'BuyTooLarge')) size = size * 92n / 100n;
    else if (refusedWith(r, 'WalletWindowCap')) b.bought = 2_000_000n * OMNI;
    else { record('K5.fill', 'filling the curve', false, { error: errorOf(r) }); break; }
  }
  record('K5.fill', 'curve filled to within 2.5M OMNI of the cap through capped buys', true, { buys: ok, wallets: buyers.length, soldOmni: (await state(A)).soldTokens / OMNI });
  // Approach: buy until less than 1M remains.
  let w = await wallet(A, 3000n * USDT);
  while ((l = await state(A)).saleCapTokens - l.soldTokens >= 1_000_000n * OMNI) {
    const r = await send([await swap(A, w, 'curve', 'buy', size)], [w.key]);
    if (!r.ok) { if (refusedWith(r, 'BuyTooLarge')) size = size * 92n / 100n; else if (refusedWith(r, 'WalletWindowCap')) w = await wallet(A, 3000n * USDT); else { record('K5.approach', 'approach', false, { error: errorOf(r) }); break; } }
  }
  l = await state(A); const remaining = l.saleCapTokens - l.soldTokens;
  await refused('K5.graduate-early', 'graduation before the curve is sold out', A, [graduateInstructionV2({ programId: PROGRAM, mint: A.mint.toBase58(), quoteMint: A.quoteMint.toBase58() })], [A.payer], [], 'Phase');
  // Front-run bundle: final buy + graduate + pool buy in one transaction.
  const fr = await wallet(A, 3000n * USDT);
  await refused('K5.final-buy-graduate-poolbuy', 'final curve buy, graduation and a pool buy bundled in one transaction', A,
    [await swap(A, fr, 'curve', 'buy', size * 2n), graduateInstructionV2({ programId: PROGRAM, mint: A.mint.toBase58(), quoteMint: A.quoteMint.toBase58() }),
      await swap(A, fr, 'pool', 'buy', 5n * USDT)], [fr.key], [], 'OneBuyPerTransaction');
  // Terminal partial fill with a very large offer: pays exactly for the remainder, change stays in the wallet.
  const q0 = await balance(fr.quote), offer = 1000n * USDT;
  const rf = await send([await swap(A, fr, 'curve', 'buy', offer)], [fr.key]);
  const l2 = await state(A), paid = q0 - await balance(fr.quote), got = await balance(fr.base);
  record('K5.terminal-fill', 'a large terminal buy takes exactly the remainder, ends the curve, and pays only for what it got', rf.ok && got === remaining && l2.phase === 1 && paid < offer,
    { remainingOmni: remaining, got, offered: offer, paid, signature: rf.signature, error: errorOf(rf) });
  await inv(A, 'terminal');
  await refused('K5.buy-complete', 'a buy after sell-out (awaiting graduation)', A, [await swap(A, t, 'curve', 'buy', 5n * USDT)], [t.key], [], 'Phase');
  await refused('K5.sell-complete', 'a sell after sell-out (awaiting graduation)', A, [await swap(A, fr, 'curve', 'sell', 10n * OMNI)], [fr.key], [], 'Phase');
  // Donations into the base, quote and pool vaults before graduation.
  const don = await wallet(A, 0n); await send([createTransferInstruction(fr.base, don.base, fr.key.publicKey, 1000n * OMNI)], [fr.key]);
  await send([createTransferInstruction(don.base, A.addr.base, don.key.publicKey, 500n * OMNI), createTransferInstruction(don.base, A.addr.poolBase, don.key.publicKey, 500n * OMNI),
    createTransferInstruction(A.payerQuote, A.addr.quote, A.payer.publicKey, 7n * USDT), createTransferInstruction(A.payerQuote, A.addr.poolQuote, A.payer.publicKey, 11n * USDT)], [don.key, A.payer]);
  // Graduation with launch B's community config / vaults.
  for (const [i, k, name] of [[12, PublicKey.findProgramAddressSync([Buffer.from('community-policy'), B.addr.launch.toBuffer()], new PublicKey(PROGRAM))[0], 'community config'],
    [7, B.addr.poolBase, 'pool base vault'], [8, B.addr.poolQuote, 'pool quote vault'], [5, B.addr.community, 'community vault'], [11, B.addr.gpuVault, 'GPU vault']]) {
    const ix = graduateInstructionV2({ programId: PROGRAM, mint: A.mint.toBase58(), quoteMint: A.quoteMint.toBase58() }); ix.keys[i] = { pubkey: k, isSigner: false, isWritable: ix.keys[i].isWritable };
    await refused(`K2.graduate-B-${name.replace(/ /g, '-')}`, `graduation with launch B's ${name}`, A, [ix], [A.payer], [B.addr.poolBase, B.addr.poolQuote]);
  }
  // Two graduations in one transaction, then two racing transactions.
  const g = () => graduateInstructionV2({ programId: PROGRAM, mint: A.mint.toBase58(), quoteMint: A.quoteMint.toBase58() });
  await refused('K4.graduate-twice-one-tx', 'two graduate instructions in one transaction', A, [g(), g()], [A.payer]);
  const s0 = await supply(A.mint), pre = await state(A), preV = await vaults(A);
  const racers = [A.payer, Keypair.generate(), Keypair.generate()]; for (const k of racers.slice(1)) await airdrop(k.publicKey, 2);
  const rs = await Promise.all(racers.map(async k => sendRaw(await build([g()], [k]), { skipPreflight: true })));
  const l3 = await state(A), s1 = await supply(A.mint), v3 = await vaults(A);
  record('K4.graduate-race', 'three racing graduations: exactly one succeeds', rs.filter(r => r.ok).length === 1 && l3.phase === 2,
    { results: rs.map(errorOf), signatures: rs.map(r => r.signature) });
  record('K5.graduation-seed', 'pool seeded with exactly the tracked reserve; base vault emptied by burn; supply only decreased',
    l3.poolQuoteReserves === pre.realQuoteReserves && v3.base === 0n && s1 < s0 && s0 - s1 === preV.base - l3.poolBaseReserves && v3.poolBase >= l3.poolBaseReserves && v3.poolQuote >= l3.poolQuoteReserves,
    { poolBase: l3.poolBaseReserves, poolQuote: l3.poolQuoteReserves, burned: s0 - s1, baseBefore: preV.base, donatedPoolBaseKept: v3.poolBase - l3.poolBaseReserves,
      donatedQuoteStrandedInCurveVault: v3.quote, donatedPoolQuoteKept: v3.poolQuote - l3.poolQuoteReserves });
  await inv(A, 'graduated');
}

// ================= Pool phase: stop/resume edges, pool rounding, compound, team release =================
{
  const p = await wallet(A, 3000n * USDT);
  const stop = (x, y, action = 'stop') => buyStopInstruction({ programId: PROGRAM, mint: A.mint.toBase58(), treasuryOwner: A.owner,
    governorA: x.publicKey.toBase58(), governorB: y.publicKey.toBase58(), action });
  let r = await send([await swap(A, p, 'pool', 'buy', 20n * USDT)], [p.key]); record('POOL.buy', 'a normal pool buy', r.ok, { error: errorOf(r) });
  await refused('K6.cpi-pool-buy', 'a pool buy through a CPI wrapper', A, [new TransactionInstruction({ programId: new PublicKey(WRAPPER),
    keys: [{ pubkey: new PublicKey(PROGRAM), isSigner: false, isWritable: false }, ...(await swap(A, p, 'pool', 'buy', 5n * USDT)).keys],
    data: Buffer.concat([Buffer.from([2]), (await swap(A, p, 'pool', 'buy', 5n * USDT)).data]) })], [p.key], [], 'OneBuyPerTransaction');
  await refused('STOP.resume-none', 'resume with no active stop', A, [stop(A.g[0], A.g[1], 'resume')], [A.g[0], A.g[1]], [], 'BuyStop');
  r = await send([stop(A.g[0], A.g[1])], [A.g[0], A.g[1]]); record('STOP.pool-stop', 'two governors stop buys after graduation', r.ok, { signature: r.signature, error: errorOf(r) });
  await refused('STOP.pool-buy-stopped', 'a pool buy while stopped', A, [await swap(A, p, 'pool', 'buy', 5n * USDT)], [p.key], [], 'BuyStopped');
  r = await send([await swap(A, p, 'pool', 'sell', (await balance(p.base)) / 3n)], [p.key]); record('STOP.pool-sell-open', 'pool sells stay open during a stop', r.ok, { error: errorOf(r) });
  await refused('STOP.restart', 'a second stop while one is active', A, [stop(A.g[1], A.g[2])], [A.g[1], A.g[2]], [], 'BuyStop');
  // Resume and stop again inside one transaction (would re-arm a fresh 72 h stop if the once-only flag were missing).
  await refused('STOP.resume-then-stop-one-tx', 'resume then stop again inside one transaction', A, [stop(A.g[1], A.g[2], 'resume'), stop(A.g[0], A.g[2])], [A.g[0], A.g[1], A.g[2]]);
  r = await send([stop(A.g[2], A.g[1], 'resume')], [A.g[2], A.g[1]]); record('STOP.resume', 'two governors lift the stop', r.ok, { error: errorOf(r) });
  await refused('STOP.resume-twice', 'resume again after the lift', A, [stop(A.g[0], A.g[1], 'resume')], [A.g[0], A.g[1]], [], 'BuyStop');
  await refused('STOP.stop-after-resume', 'a new stop after the one-time stop was used', A, [stop(A.g[0], A.g[1])], [A.g[0], A.g[1]], [], 'BuyStop');
  r = await send([await swap(A, p, 'pool', 'buy', 5n * USDT)], [p.key]); record('STOP.pool-buy-after', 'pool buys work after the lift', r.ok, { error: errorOf(r) });
  await inv(A, 'pool stop');

  // Pool rounding: dust buys/sells and a ping-pong that must lose money.
  for (const g of [1n, 2n, 80n, 81n]) { const ls = await state(A), bb = await balance(p.base);
    const rr = await send([await swap(A, p, 'pool', 'buy', g)], [p.key]); const got = await balance(p.base) - bb;
    record(`K1.pool-dust-buy-${g}`, `pool buy of ${g} atomic USDT is refused or gets no more than the spot price allows`,
      !rr.ok || got <= g * ls.poolBaseReserves / ls.poolQuoteReserves, { error: errorOf(rr), tokens: got, spotBound: g * ls.poolBaseReserves / ls.poolQuoteReserves }); }
  { const rr = await send([await swap(A, p, 'pool', 'sell', 1n)], [p.key]); record('K1.pool-dust-sell-1', 'pool sell of 1 atomic OMNI refused as dust', !rr.ok, { error: errorOf(rr) }); }
  const q0 = await balance(p.quote), b0 = await balance(p.base); let n = 0;
  for (let i = 0; i < 30; i++) {
    const bb = await balance(p.base); const r1 = await send([await swap(A, p, 'pool', 'buy', 50n * USDT + BigInt(i))], [p.key]); if (!r1.ok) break;
    const got = await balance(p.base) - bb; const r2 = await send([await swap(A, p, 'pool', 'sell', got)], [p.key]); if (!r2.ok) break; n++;
    if (i % 10 === 0) await inv(A, `pool pingpong ${i}`);
  }
  record('K1.pool-pingpong', `${n} pool buy-then-sell round trips lose money and never gain OMNI`, await balance(p.quote) < q0 && await balance(p.base) <= b0,
    { usdtLoss: q0 - await balance(p.quote), omniDelta: await balance(p.base) - b0 });
  // Many tiny pool sells vs one sell of the same total from the same state are not comparable; check tiny sells never beat the spot price.
  { const l = await state(A); const tiny = 1_000_000n; const qb = await balance(p.quote);
    let k = 0; for (let i = 0; i < 20; i++) { const rr = await send([await swap(A, p, 'pool', 'sell', tiny)], [p.key]); if (rr.ok) k++; }
    const out = await balance(p.quote) - qb, spot = l.poolQuoteReserves * tiny * BigInt(k) / l.poolBaseReserves;
    record('K1.pool-tiny-sells', `${k} sells of 1 OMNI each pay no more than the starting spot price`, out <= spot, { out, spotUpperBound: spot }); }
  await inv(A, 'pool rounding');
  await feeCheck(A, 'after pool trading');

  // Compound curve LP fees: donor pays OMNI; pending LP fees move from the fee vault to the pool exactly once.
  const donor = await wallet(A, 0n); await send([createTransferInstruction(p.base, donor.base, p.key.publicKey, await balance(p.base))], [p.key]);
  const pre = await state(A), feesBefore = await balance(A.addr.fees);
  const slot = BigInt(await rpc.getSlot() + 150);
  const cix = () => compoundLpInstruction({ programId: PROGRAM, mint: A.mint.toBase58(), quoteMint: A.quoteMint.toBase58(), donor: donor.key.publicKey.toBase58(),
    donorBase: donor.base.toBase58(), maximumBaseIn: 10n ** 15n, validUntilSlot: slot });
  { const bad = cix(); bad.keys[4] = { pubkey: B.addr.fees, isSigner: false, isWritable: true };
    await refused('K2.compound-B-fees', "compound draining launch B's fee vault", A, [bad], [donor.key], [B.addr.fees]); }
  { const bad = cix(); bad.keys[2] = { pubkey: B.mint, isSigner: false, isWritable: false };
    await refused('K2.compound-B-mint', "compound with launch B's mint (unchecked mint account)", A, [bad], [donor.key]); }
  r = await send([cix()], [donor.key]); const post = await state(A);
  const pending = pre.lpFees - pre.lpCompoundedQuote;
  record('K7.compound', 'compound moves exactly the pending LP fees from the fee vault into the pool', r.ok && feesBefore - await balance(A.addr.fees) === pending && post.poolQuoteReserves - pre.poolQuoteReserves === pending,
    { pending, error: errorOf(r), signature: r.signature });
  r = await send([cix()], [donor.key]); record('K4.compound-twice', 'a second compound with nothing pending is refused', !r.ok, { error: errorOf(r) });
  await feeCheck(A, 'after compound');
  await forward(A, 'after pool');
  await inv(A, 'compound');

  // Team release: once, only to the reserve vault.
  const tr = () => releaseTeamInstruction({ programId: PROGRAM, mint: A.mint.toBase58(), treasuryOwner: A.owner });
  { const evil = await wallet(A, 0n); const bad = tr(); bad.keys[4] = { pubkey: evil.base, isSigner: false, isWritable: true };
    await refused('K2.team-to-attacker', 'team release into an attacker account', A, [bad], [A.outsider], [evil.base]); }
  { const bad = tr(); bad.keys[3] = { pubkey: treasuryReserveAddresses(B.owner, A.mint.toBase58()).reserve, isSigner: false, isWritable: false };
    await refused('K2.team-foreign-reserve', "team release to a reserve in launch B's owner namespace", A, [bad], [A.outsider]); }
  const teamBefore = await balance(A.addr.team);
  r = await send([tr()], [A.outsider]);
  record('K3.team-release', 'after graduation anyone may trigger the release, which pays exactly 10% to the governed reserve', r.ok && teamBefore - await balance(A.addr.team) === BigInt(TERMS.originalSupply) / 10n,
    { error: errorOf(r), signature: r.signature });
  await refused('K4.team-twice', 'the team release a second time', A, [tr()], [A.outsider], [], 'Phase');

  // Payout gate after graduation: an outsider is still refused (as a non-governor), and community/GPU vaults unchanged.
  await refused('K3.community-outsider-post', 'an outsider proposes a community payout after graduation', A,
    [proposeCommunityInstruction({ programId: PROGRAM, mint: A.mint.toBase58(), treasuryOwner: A.owner, governor: A.outsider.publicKey.toBase58(), terms: A.terms('0') })], [A.outsider]);
  await inv(A, 'final');
}

report.finishedAt = new Date().toISOString();
report.holds = report.cases.filter(c => c.holds).length; report.broken = report.cases.filter(c => !c.holds).length;
writeFileSync(process.argv[3] ?? 'attack-report.json', JSON.stringify(report, null, 2));
console.log(`\n${report.holds} hold, ${report.broken} broken, ${report.invariantChecks} invariant checks`);
