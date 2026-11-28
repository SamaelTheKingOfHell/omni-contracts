// Launch v3 flow and attack cases on a fresh LOCAL validator (run.sh). Throwaway keys only.
// Every case states the expected outcome; refusals must carry the exact program error, and nothing may move.
import { writeFileSync } from 'node:fs';
import { ComputeBudgetProgram, Connection, Keypair, LAMPORTS_PER_SOL, PublicKey, Transaction } from '@solana/web3.js';
import { AuthorityType, createAssociatedTokenAccountIdempotentInstruction, createMint, createTransferInstruction, getAccount,
  getAssociatedTokenAddressSync, getMint, getOrCreateAssociatedTokenAccount, mintTo, setAuthority } from '@solana/spl-token';
import { buyStopInstruction, graduateInstructionV2, guardAddress, initializeGuardInstruction, initializeInstruction,
  launchAddresses, swapInstruction, walletWindowAddress } from '../../../scripts/omni-launch/instructions.mjs';
import { initializeTreasuryReserveInstruction } from '../../../scripts/omni-launch/treasury-reserve.mjs';
import { initializeFeeRoutingInstruction } from '../../../scripts/omni-launch/quote-fees.mjs';
import { initializeCommunityInstruction, proposeCommunityInstruction } from '../../../scripts/omni-launch/community-instructions.mjs';
import { decodeLaunchAccount } from '../../../scripts/omni-launch/launch-account.mjs';

const endpoint = process.argv[2];
if (!/^http:\/\/127\.0\.0\.1:\d+$/.test(endpoint ?? '')) throw Error('Local validator endpoint only');
// The program address the validator loads (run.sh exports it); the program checks its own ID.
const PROGRAM = process.env.OMNI_V3_PROGRAM ?? '7GdGenKTgzXycWdbpEyxC3K2gN4Rb42H8Dy6MMi33yqv';
const rpc = new Connection(endpoint, 'confirmed');
const USDT = 1_000_000n, OMNI = 1_000_000n;
// The approved launch terms (docs/qa/key-loss-recovery-20261108/m09-snapshot/intake/DEPLOYMENT_INPUTS.json).
const TERMS = { originalSupply: '1000000000000000', saleCapTokens: '100000000000000', questBudget: '275000000000000', competitionBudget: '100000000000000',
  metadataUri: 'ipfs://bafkreice764hs3qfeiaisjxvawiz2qvkpn5q2yaborudlz27xwtxokksqi', founderMetadataUri: 'ipfs://bafkreihf5cav7che775qptreposk54yi37nnftshignitzotqcfgapdrru' };
const report = { startedAt: new Date().toISOString(), endpoint, program: PROGRAM, cases: [], invariantChecks: 0 };
const record = (id, title, pass, detail = {}) => { report.cases.push({ id, title, pass, ...detail }); console.log(`${pass ? 'PASS' : 'FAIL'} ${id} ${title}${detail.note ? ` (${detail.note})` : ''}`); };

// ---------- helpers ----------
let seed = 0x0dd5eedn;
const random = () => { seed ^= seed << 13n; seed &= (1n << 64n) - 1n; seed ^= seed >> 7n; seed ^= seed << 17n; seed &= (1n << 64n) - 1n; return seed; };
const budget = () => ComputeBudgetProgram.setComputeUnitLimit({ units: 1_000_000 });
async function airdrop(key, sol) {
  const sig = await rpc.requestAirdrop(key, sol * LAMPORTS_PER_SOL);
  await rpc.confirmTransaction({ signature: sig, ...(await rpc.getLatestBlockhash()) });
}
/** Send with preflight; returns { ok, logs }. */
async function send(instructions, signers) {
  const tx = new Transaction().add(budget(), ...instructions);
  tx.feePayer = signers[0].publicKey; tx.recentBlockhash = (await rpc.getLatestBlockhash()).blockhash; tx.sign(...signers);
  try {
    const sig = await rpc.sendRawTransaction(tx.serialize());
    const res = await rpc.confirmTransaction({ signature: sig, ...(await rpc.getLatestBlockhash()) }, 'confirmed');
    if (res.value.err) return { ok: false, logs: [JSON.stringify(res.value.err)] };
    return { ok: true, signature: sig };
  } catch (error) { return { ok: false, logs: error.logs ?? (await error.getLogs?.(rpc).catch(() => null)) ?? [String(error.message)] }; }
}
const refusedWith = (result, name) => !result.ok && result.logs.join('\n').includes(`Error Code: ${name}`);
const balance = async account => { try { return (await getAccount(rpc, account)).amount; } catch { return 0n; } };

const a = { };
async function launchState() {
  const info = await rpc.getAccountInfo(a.addr.launch);
  return decodeLaunchAccount({ programId: PROGRAM, address: a.addr.launch.toBase58(), owner: info.owner.toBase58(), data: info.data });
}
/** Solvency invariants after every successful trade. */
async function invariants(label) {
  const l = await launchState(), mint = await getMint(rpc, a.mint);
  const issues = [];
  if (l.phase === 0 || l.phase === 1) {
    if (await balance(a.addr.quote) < l.realQuoteReserves) issues.push('curve quote vault below tracked reserve');
    if (mint.supply !== BigInt(TERMS.originalSupply)) issues.push('supply changed before graduation');
    if (l.soldTokens > BigInt(TERMS.saleCapTokens)) issues.push('sold above the sale cap');
  } else {
    if (await balance(a.addr.poolBase) < l.poolBaseReserves || await balance(a.addr.poolQuote) < l.poolQuoteReserves) issues.push('pool vaults below tracked reserves');
    if (mint.supply > BigInt(TERMS.originalSupply)) issues.push('supply increased');
  }
  report.invariantChecks++;
  if (issues.length) { record('INV', `invariants after ${label}`, false, { issues }); throw Error(issues.join('; ')); }
}

function trade(w, phase, direction, amountIn, minimumOut = 1n, slotOffset = 150) {
  return async () => swapInstruction({ programId: PROGRAM, mint: a.mint.toBase58(), quoteMint: a.quoteMint.toBase58(), trader: w.key.publicKey.toBase58(),
    traderBase: w.base.toBase58(), traderQuote: w.quote.toBase58(), phase, direction, amountIn: BigInt(amountIn), minimumOut: BigInt(minimumOut),
    validUntilSlot: BigInt(await rpc.getSlot() + slotOffset), guarded: true });
}
async function wallet(usdt) {
  const key = Keypair.generate(); await airdrop(key.publicKey, 5);
  const w = { key, base: getAssociatedTokenAddressSync(a.mint, key.publicKey), quote: getAssociatedTokenAddressSync(a.quoteMint, key.publicKey) };
  await send([createAssociatedTokenAccountIdempotentInstruction(key.publicKey, w.base, key.publicKey, a.mint),
    createAssociatedTokenAccountIdempotentInstruction(key.publicKey, w.quote, key.publicKey, a.quoteMint)], [key]);
  if (usdt) await send([createTransferInstruction(a.payerQuote, w.quote, a.payer.publicKey, BigInt(usdt) * USDT)], [a.payer]);
  return w;
}

// ---------- setup: the approved terms, local governors ----------
a.payer = Keypair.generate(); await airdrop(a.payer.publicKey, 1000);
a.g = [Keypair.generate(), Keypair.generate(), Keypair.generate()]; for (const g of a.g) await airdrop(g.publicKey, 10);
const mintKey = Keypair.generate(); a.mint = mintKey.publicKey;
a.quoteMint = await createMint(rpc, a.payer, a.payer.publicKey, null, 6);
// The reserve accepts only an immutable quote mint: mint the whole local test supply, then revoke the authority.
a.payerQuote = (await getOrCreateAssociatedTokenAccount(rpc, a.payer, a.quoteMint, a.payer.publicKey)).address;
await mintTo(rpc, a.payer, a.quoteMint, a.payerQuote, a.payer, 10_000_000n * USDT);
await setAuthority(rpc, a.payer, a.quoteMint, a.payer, AuthorityType.MintTokens, null);
a.addr = launchAddresses(PROGRAM, a.mint.toBase58());
const owner = a.g[0].publicKey.toBase58(), governors = a.g.map(g => g.publicKey.toBase58());
const steps = [
  ['initialize', [initializeInstruction({ programId: PROGRAM, mint: a.mint.toBase58(), quoteMint: a.quoteMint.toBase58(), initializer: a.payer.publicKey.toBase58(),
    originalSupply: TERMS.originalSupply, saleCapTokens: TERMS.saleCapTokens, treasuryOwner: owner, metadataUri: TERMS.metadataUri })], [a.payer, mintKey]],
  ['omni reserve', [initializeTreasuryReserveInstruction({ treasuryOwner: owner, mint: a.mint.toBase58(), governors, threshold: 2, minimumDelaySeconds: '60', maximumLifetimeSeconds: '86400' })], [a.g[0]]],
  ['quote reserve', [initializeTreasuryReserveInstruction({ treasuryOwner: owner, mint: a.quoteMint.toBase58(), governors, threshold: 2, minimumDelaySeconds: '60', maximumLifetimeSeconds: '86400' })], [a.g[0]]],
  ['fee routing', [initializeFeeRoutingInstruction({ programId: PROGRAM, mint: a.mint.toBase58(), quoteMint: a.quoteMint.toBase58(), treasuryOwner: owner,
    initializer: a.payer.publicKey.toBase58(), approvers: governors.slice(0, 2), stakingCooldownSeconds: '60', metadataUri: TERMS.founderMetadataUri })], [a.payer, a.g[0], a.g[1]]],
  ['community', [initializeCommunityInstruction({ programId: PROGRAM, mint: a.mint.toBase58(), treasuryOwner: owner, initializer: a.payer.publicKey.toBase58(),
    approvers: governors.slice(0, 2), questBudget: TERMS.questBudget, competitionBudget: TERMS.competitionBudget })], [a.payer, a.g[0], a.g[1]]],
  ['guard', [initializeGuardInstruction({ programId: PROGRAM, mint: a.mint.toBase58(), payer: a.payer.publicKey.toBase58() })], [a.payer]],
];
for (const [name, ixs, signers] of steps) {
  const result = await send(ixs, signers);
  record("SETUP", name, result.ok, result.ok ? {} : { logs: result.logs.slice(-6) });
  if (!result.ok) console.log(result.logs.slice(-8).join('\n'));
  if (!result.ok) throw Error(`setup failed: ${name}`);
}
await invariants('setup');

// ---------- curve: attacks and guards ----------
const t0 = await wallet(500), t1 = await wallet(500), victim = await wallet(500);
const q = async () => (await launchState());
let r = await send([await trade(t0, 'curve', 'buy', 5n * USDT)()], [t0.key]);
record('C01', 'first buy succeeds and starts the window', r.ok && (await rpc.getAccountInfo(guardAddress(a.addr))).data.readBigInt64LE(40) > 0n);
await invariants('C01');

r = await send([await trade(t1, 'curve', 'buy', 30n * USDT)()], [t1.key]);
record('C02', 'a buy above 1,000,000 OMNI is refused', refusedWith(r, 'BuyTooLarge'));

r = await send([await trade(t1, 'curve', 'buy', 2n * USDT)(), await trade(t1, 'curve', 'buy', 2n * USDT)()], [t1.key]);
record('C03', 'two buys in one transaction are refused', refusedWith(r, 'OneBuyPerTransaction'));

{ const ix = await trade(t1, 'curve', 'buy', 2n * USDT)(); ix.data.writeBigUInt64LE(0n, 16);
  r = await send([ix], [t1.key]); record('C04', 'a zero minimum output is refused (builder bypassed)', refusedWith(r, 'MinimumRequired')); }

{ const ix = await trade(t1, 'curve', 'buy', 2n * USDT, 10n ** 15n)(); r = await send([ix], [t1.key]);
  record('C05', 'a minimum output above the quote is refused (slippage)', refusedWith(r, 'Slippage')); }

{ const ix = await trade(t1, 'curve', 'buy', 2n * USDT, 1n, -5)(); r = await send([ix], [t1.key]);
  record('C06', 'an expired slot deadline is refused', refusedWith(r, 'Expired')); }

const t0Omni = await balance(t0.base);
r = await send([await trade(t0, 'curve', 'sell', t0Omni / 2n)()], [t0.key]);
record('C07', 'selling within 10 minutes of a buy is refused (window)', refusedWith(r, 'SellTooSoon'));

{ const fresh = await wallet(0), part = t0Omni / 4n;
  const moved = await send([createTransferInstruction(t0.base, fresh.base, t0.key.publicKey, part)], [t0.key]);
  r = moved.ok ? await send([await trade(fresh, 'curve', 'sell', part)()], [fresh.key]) : moved;
  record('C08', 'KNOWN LIMIT: tokens moved to a fresh key can be sold at once (sell delay is a speed bump)', r.ok, { note: 'expected to succeed; documented' });
  if (r.ok) await invariants('C08'); }

// Substituted accounts: nothing of the victim's may move.
{ const before = await balance(victim.quote);
  const ix = await trade(t1, 'curve', 'buy', 2n * USDT)(); ix.keys[8] = { pubkey: victim.quote, isSigner: false, isWritable: true };
  r = await send([ix], [t1.key]);
  record('C09', "paying with another wallet's quote account is refused", !r.ok && await balance(victim.quote) === before); }
{ const ix = await trade(t1, 'curve', 'buy', 2n * USDT)(); ix.keys[11] = { pubkey: walletWindowAddress(a.addr, victim.key.publicKey), isSigner: false, isWritable: true };
  r = await send([ix], [t1.key]); record('C10', "using another wallet's window record is refused", !r.ok); }
{ const ix = await trade(t1, 'curve', 'buy', 2n * USDT)(); ix.keys[10] = { pubkey: a.addr.base, isSigner: false, isWritable: true };
  r = await send([ix], [t1.key]); record('C11', 'a substituted guard account is refused', !r.ok); }
{ const ix = await trade(t1, 'curve', 'buy', 2n * USDT)(); ix.keys[13] = { pubkey: a.addr.base, isSigner: false, isWritable: false };
  r = await send([ix], [t1.key]); record('C12', 'a fake instructions sysvar is refused', !r.ok); }

// Wallet window cap: keep buying ~0.9M until refused.
{ let bought = 0n, refused = false;
  for (let i = 0; i < 6 && !refused; i++) {
    const before = await balance(t1.base);
    r = await send([await trade(t1, 'curve', 'buy', 9n * USDT)()], [t1.key]);
    if (r.ok) { bought += await balance(t1.base) - before; await invariants('C13 buy'); } else refused = refusedWith(r, 'WalletWindowCap');
  }
  record('C13', 'the wallet cap stops buys past 2,000,000 OMNI in the window', refused && bought <= 2_000_000n * OMNI, { boughtOmni: (bought / OMNI).toString() }); }

// Emergency stop.
{ const stop = (x, y, action = 'stop') => buyStopInstruction({ programId: PROGRAM, mint: a.mint.toBase58(), treasuryOwner: owner,
    governorA: x.publicKey.toBase58(), governorB: y.publicKey.toBase58(), action });
  const outsider = Keypair.generate(); await airdrop(outsider.publicKey, 2);
  r = await send([stop(a.g[0], outsider)], [a.g[0], outsider]); record('C14', 'a stop with a non-governor is refused', refusedWith(r, 'BuyStop'));
  r = await send([stop(a.g[0], a.g[0])], [a.g[0]]); record('C15', 'a stop with the same governor twice is refused', refusedWith(r, 'BuyStop'));
  r = await send([stop(a.g[1], a.g[0], 'resume')], [a.g[1], a.g[0]]); record('C16', 'resume without an active stop is refused', refusedWith(r, 'BuyStop'));
  r = await send([stop(a.g[0], a.g[1])], [a.g[0], a.g[1]]); record('C17', 'two governors stop buys', r.ok);
  const buyer = await wallet(50);
  r = await send([await trade(buyer, 'curve', 'buy', 2n * USDT)()], [buyer.key]); record('C18', 'buys are refused while stopped', refusedWith(r, 'BuyStopped'));
  const seller = await wallet(0), part = (await balance(t1.base)) / 10n;
  await send([createTransferInstruction(t1.base, seller.base, t1.key.publicKey, part)], [t1.key]);
  r = await send([await trade(seller, 'curve', 'sell', part)()], [seller.key]); record('C19', 'sells keep working during a stop', r.ok);
  r = await send([stop(a.g[1], a.g[2], 'resume')], [a.g[1], a.g[2]]); record('C20', 'two governors lift the stop early', r.ok);
  r = await send([await trade(buyer, 'curve', 'buy', 2n * USDT)()], [buyer.key]); record('C21', 'buys work again after the lift', r.ok);
  r = await send([stop(a.g[0], a.g[2])], [a.g[0], a.g[2]]); record('C22', 'the stop can be used only once', refusedWith(r, 'BuyStop'));
  await invariants('stop cases'); }

// Payouts before graduation.
const terms = n => ({ nonce: n, category: 'competition', root: 'ab'.repeat(32), amount: 1_000_000n, points: 0n, leafCount: 1,
  reserveBefore: BigInt(TERMS.competitionBudget), policyDigest: 'cd'.repeat(32), calculationDigest: 'ef'.repeat(32) });
r = await send([proposeCommunityInstruction({ programId: PROGRAM, mint: a.mint.toBase58(), treasuryOwner: owner, governor: a.g[0].publicKey.toBase58(), terms: terms('0') })], [a.g[0]]);
record('C23', 'a community payout proposal before graduation is refused, even by a governor', refusedWith(r, 'FundingOnly'));

// ---------- fill the curve with many capped wallets, then graduate ----------
{ let guard = 0, ok = 0, size = 9n * USDT;  // the price rises along the curve, so the buy size adapts toward ~0.9M OMNI
  const buyers = [];
  while ((await q()).phase === 0 && guard++ < 1500) {
    if (!buyers.length || buyers[buyers.length - 1].bought >= 1_900_000n * OMNI) buyers.push({ w: await wallet(1500), bought: 0n });
    const b = buyers[buyers.length - 1], before = await balance(b.w.base);
    r = await send([await trade(b.w, 'curve', 'buy', size)()], [b.w.key]);
    if (r.ok) { ok++; const got = await balance(b.w.base) - before; b.bought += got;
      if (got < 800_000n * OMNI) size = size * 115n / 100n;
      if (ok % 25 === 0) await invariants(`fill ${ok}`); }
    else if (refusedWith(r, 'BuyTooLarge')) size = size * 85n / 100n;
    else if (refusedWith(r, 'WalletWindowCap')) b.bought = 2_000_000n * OMNI;
    else if (!refusedWith(r, 'Phase')) { record('F01', 'filling the curve', false, { logs: r.logs.slice(-4) }); break; }
  }
  const l = await q();
  record('F01', 'the curve sells out through capped buys from many wallets', l.phase === 1, { buys: ok, wallets: buyers.length, sold: (l.soldTokens / OMNI).toString() });
  await invariants('sold out'); }

{ const supplyBefore = (await getMint(rpc, a.mint)).supply;
  r = await send([graduateInstructionV2({ programId: PROGRAM, mint: a.mint.toBase58(), quoteMint: a.quoteMint.toBase58() })], [a.payer]);
  const l = await q(), supplyAfter = (await getMint(rpc, a.mint)).supply;
  record('G01', 'graduation seeds the pool and burns the surplus (supply only decreases)', r.ok && l.phase === 2 && supplyAfter <= supplyBefore,
    { burned: ((supplyBefore - supplyAfter) / OMNI).toString(), logs: r.ok ? undefined : r.logs.slice(-6) });
  r = await send([graduateInstructionV2({ programId: PROGRAM, mint: a.mint.toBase58(), quoteMint: a.quoteMint.toBase58() })], [a.payer]);
  record('G02', 'graduation cannot run twice', !r.ok);
  await invariants('graduated'); }

// ---------- pool ----------
const p0 = await wallet(2000);
r = await send([await trade(p0, 'pool', 'buy', 1500n * USDT)()], [p0.key]); record('P01', 'a pool buy above 1,000,000 OMNI is refused', refusedWith(r, 'BuyTooLarge'));
r = await send([await trade(p0, 'pool', 'buy', 5n * USDT)(), await trade(p0, 'pool', 'buy', 5n * USDT)()], [p0.key]); record('P02', 'two pool buys in one transaction are refused', refusedWith(r, 'OneBuyPerTransaction'));
r = await send([await trade(p0, 'pool', 'buy', 5n * USDT)()], [p0.key]); record('P03', 'a normal pool buy works', r.ok);
r = await send([await trade(p0, 'pool', 'sell', (await balance(p0.base)) / 2n)()], [p0.key]); record('P04', 'a pool sell right after a buy works (no pool delay)', r.ok);
await invariants('pool');
r = await send([proposeCommunityInstruction({ programId: PROGRAM, mint: a.mint.toBase58(), treasuryOwner: owner, governor: a.g[0].publicKey.toBase58(), terms: terms('0') })], [a.g[0]]);
record('P05', 'after graduation the payout gate opens (a proposal is no longer refused as FundingOnly)', !refusedWith(r, 'FundingOnly'), { proposalAccepted: r.ok });

// ---------- seeded random pool trading with invariants after every trade ----------
{ const traders = []; for (let i = 0; i < 6; i++) traders.push(await wallet(500));
  let trades = 0, refusedOk = 0;
  for (let i = 0; i < 150; i++) {
    const w = traders[Number(random() % 6n)], buy = random() % 2n === 0n || await balance(w.base) === 0n;
    const amount = buy ? (1n + random() % 12n) * USDT : (await balance(w.base)) * (1n + random() % 100n) / 100n;
    if (amount === 0n) continue;
    r = await send([await trade(w, 'pool', buy ? 'buy' : 'sell', amount)()], [w.key]);
    if (r.ok) { trades++; await invariants(`random ${i}`); } else if (refusedWith(r, 'BuyTooLarge') || refusedWith(r, 'Quote')) refusedOk++;
    else { record('R01', 'seeded random pool trading keeps every invariant', false, { at: i, logs: r.logs.slice(-4) }); trades = -1; break; }
  }
  if (trades >= 0) record('R01', 'seeded random pool trading keeps every invariant', true, { trades, expectedRefusals: refusedOk }); }

report.finishedAt = new Date().toISOString();
report.passed = report.cases.filter(c => c.pass).length; report.failed = report.cases.filter(c => !c.pass).length;
if (process.env.OMNI_V3_HARNESS_REPORT) writeFileSync(process.env.OMNI_V3_HARNESS_REPORT, JSON.stringify(report, (k, v) => typeof v === 'bigint' ? v.toString() : v, 2));
console.log(`\n${report.passed} passed, ${report.failed} failed, ${report.invariantChecks} invariant checks`);
process.exit(report.failed ? 2 : 0);
