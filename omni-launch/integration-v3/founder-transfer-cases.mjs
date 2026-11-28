// Founder NFT rewards follow the NFT (owner question, 27 November 2026), on a fresh LOCAL validator with the launch v3
// program, the deployed quote-rewards, treasury-reserve and Metaplex Core programs (run.sh). Throwaway keys only.
// Full cycle: sell out and graduate, governed Founder root, mint two Founders (weights 3 and 1), seal, forward fees,
// then move Alice's NFT to Carol and on to Dave and check who can claim what.
import { writeFileSync } from 'node:fs';
import { Keypair, PublicKey, SystemProgram, TransactionInstruction } from '@solana/web3.js';
import { createAssociatedTokenAccountIdempotentInstruction, getAssociatedTokenAddressSync } from '@solana/spl-token';
import { createHash } from 'node:crypto';
import { graduateInstructionV2 } from '../../../scripts/omni-launch/instructions.mjs';
import { forwardProtocolFeesInstruction, quoteRewardsAddresses } from '../../../scripts/omni-launch/quote-fees.mjs';
import { activateFoundingRootInstruction, approveFoundingRootInstruction, claimFounderInstruction, createCollectionInstruction,
  founderLeaf, mintFounderInstruction, proposeFoundingRootInstruction, sealFoundersInstruction } from '../../../scripts/omni-quote-rewards/client.mjs';
import { OMNI, PROGRAM, TERMS, USDT, airdrop, balance, createLaunch, createQuote, errorOf, invariants, refusedWith, rpc, send,
  state, swap, wallet } from './attacks/lib.mjs';

const CORE = new PublicKey('CoREENxT6tW1HoK8ypY1SxRMZTcVPm7R94rH4PZNhX7d');
const report = { startedAt: new Date().toISOString(), program: PROGRAM, cases: [] };
const record = (id, title, pass, detail = {}) => { report.cases.push({ id, title, pass, ...detail });
  console.log(`${pass ? 'PASS' : 'FAIL'} ${id} ${title}${pass ? '' : ` ${JSON.stringify(detail)}`}`); };
const step = async (label, ixs, signers) => { const r = await send(ixs, signers); if (!r.ok) throw Error(`${label}: ${errorOf(r)}`); return r; };
const now = async () => (await rpc.getBlockTime(await rpc.getSlot())) ?? Math.floor(Date.now() / 1000);
const waitUntil = async t => { for (let i = 0; i < 60 && await now() < t; i++) await new Promise(z => setTimeout(z, 3000)); };

const L = await createLaunch(await createQuote(), 'founders');
const m = L.mint.toBase58(), qm = L.quoteMint.toBase58(), owner = L.owner, [g0, g1] = L.g;
const q = quoteRewardsAddresses({ programId: PROGRAM, mint: m, quoteMint: qm, treasuryOwner: owner });

// ---------- sell out the curve and graduate (fees accrue for the Founder bucket) ----------
{ let size = 9n * USDT, guard = 0, current = null;
  while ((await state(L)).phase === 0 && guard++ < 400) {
    if (!current || current.bought >= 1_800_000n * OMNI) current = { w: await wallet(L, 2_000n * USDT), bought: 0n };
    const before = await balance(current.w.base), r = await send([await swap(L, current.w, 'curve', 'buy', size)], [current.w.key]);
    if (r.ok) { const got = await balance(current.w.base) - before; current.bought += got; if (got < 800_000n * OMNI) size = size * 115n / 100n; }
    else if (refusedWith(r, 'BuyTooLarge')) size = size * 85n / 100n;
    else if (refusedWith(r, 'WalletWindowCap')) current.bought = 2_000_000n * OMNI;
    else if (!refusedWith(r, 'Phase')) throw Error(`fill: ${errorOf(r)}`);
  }
  await step('graduate', [graduateInstructionV2({ programId: PROGRAM, mint: m, quoteMint: qm })], [L.payer]);
  record('N01', 'the curve sold out and graduated', (await state(L)).phase === 2); }

// ---------- governed Founder root, two Founders, seal ----------
const [alice, bob, carol, dave] = [Keypair.generate(), Keypair.generate(), Keypair.generate(), Keypair.generate()];
for (const k of [alice, bob, carol, dave]) await airdrop(k.publicKey, 2);
const W = { alice: 3n, bob: 1n }, random = () => createHash('sha256').update(Keypair.generate().publicKey.toBuffer()).digest('hex');
const terms = { cutoffSlot: (await state(L)).graduationSlot, snapshotDigest: random(), exclusionsDigest: random(), metadataUri: TERMS.founderMetadataUri };
const leaf = (k, weight) => founderLeaf({ programId: PROGRAM, mint: m, originalWallet: k.publicKey.toBase58(), weight, ...terms });
const node = (x, y) => { const [a, b] = [Buffer.from(x, 'hex'), Buffer.from(y, 'hex')].sort(Buffer.compare);
  return createHash('sha256').update(Buffer.concat([Buffer.from('OMNI_FOUNDER_NODE_V1'), a, b])).digest('hex'); };
const [leafA, leafB] = [leaf(alice, W.alice), leaf(bob, W.bob)], root = node(leafA, leafB);
const rootInput = { programId: PROGRAM, mint: m, treasuryOwner: owner, nonce: 0n };
await step('propose root', [proposeFoundingRootInstruction({ ...rootInput, proposer: g0.publicKey.toBase58(), root,
  snapshotDigest: terms.snapshotDigest, exclusionsDigest: terms.exclusionsDigest, cutoffSlot: terms.cutoffSlot,
  expectedWeight: W.alice + W.bob, expectedCount: 2, expiresAt: BigInt(await now() + 3600) })], [g0]);
await step('approve root', [approveFoundingRootInstruction({ ...rootInput, approver: g1.publicKey.toBase58() })], [g1]);
await waitUntil(await now() + 62);
await step('activate root', [activateFoundingRootInstruction(rootInput)], [L.payer]);
await step('collection', [createCollectionInstruction({ programId: PROGRAM, mint: m, payer: L.payer.publicKey.toBase58() })], [L.payer]);
for (const [k, weight, proof] of [[alice, W.alice, [leafB]], [bob, W.bob, [leafA]]]) {
  await step('mint founder', [mintFounderInstruction({ programId: PROGRAM, mint: m, payer: L.payer.publicKey.toBase58(),
    originalWallet: k.publicKey.toBase58(), weight, proof })], [L.payer]);
}
await step('seal', [sealFoundersInstruction({ programId: PROGRAM, mint: m })], [L.payer]);
record('N02', 'two Founders minted from a governed root and the registry sealed', true);

// ---------- helpers: fees, claims, Core transfers ----------
const assetOf = original => PublicKey.findProgramAddressSync([Buffer.from('asset'), q.quoteRewards.toBuffer(), original.publicKey.toBuffer()], q.quoteProgram)[0];
const coreOwner = async original => new PublicKey((await rpc.getAccountInfo(assetOf(original))).data.subarray(1, 33)).toBase58();
const quoteAta = k => getAssociatedTokenAddressSync(L.quoteMint, k.publicKey);
for (const k of [alice, bob, carol, dave]) await step('ata', [createAssociatedTokenAccountIdempotentInstruction(L.payer.publicKey, quoteAta(k), k.publicKey, L.quoteMint)], [L.payer]);
const forward = () => step('forward fees', [forwardProtocolFeesInstruction({ programId: PROGRAM, mint: m, quoteMint: qm, treasuryOwner: owner })], [L.payer]);
const trader = await wallet(L, 5_000n * USDT);
async function newFees() { // pool trades earn new Founder fees, then forward them
  for (let i = 0; i < 6; i++) { await step('pool buy', [await swap(L, trader, 'pool', 'buy', 60n * USDT)], [trader.key]);
    await step('pool sell', [await swap(L, trader, 'pool', 'sell', (await balance(trader.base)) / 2n)], [trader.key]); }
  await forward();
}
const claim = (original, by) => send([claimFounderInstruction({ programId: PROGRAM, mint: m, originalWallet: original.publicKey.toBase58(),
  owner: by.publicKey.toBase58(), quoteMint: qm })], [by]);
async function claimed(original, by) { const before = await balance(quoteAta(by)), r = await claim(original, by);
  return { ok: r.ok, error: errorOf(r), amount: await balance(quoteAta(by)) - before }; }
// Metaplex Core TransferV1 (instruction 14, no compression proof); optional accounts left out are passed as the Core ID.
const transfer = (original, from, to) => step(`transfer ${from === alice ? 'A' : 'C'}`, [new TransactionInstruction({ programId: CORE, keys: [
  { pubkey: assetOf(original), isSigner: false, isWritable: true }, { pubkey: q.collection, isSigner: false, isWritable: false },
  { pubkey: from.publicKey, isSigner: true, isWritable: true }, { pubkey: from.publicKey, isSigner: true, isWritable: false },
  { pubkey: to.publicKey, isSigner: false, isWritable: false }, { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
  { pubkey: CORE, isSigner: false, isWritable: false }], data: Buffer.from([14, 0]) })], [from]);
const near = (x, y) => (x > y ? x - y : y - x) <= 2n; // floor rounding on each claim

// ---------- the cases ----------
await forward();
const a1 = await claimed(alice, alice), b1 = await claimed(bob, bob);
record('N03', 'each original Founder claims its share (3:1)', a1.ok && b1.ok && a1.amount > 0n && near(a1.amount, 3n * b1.amount),
  { alice: a1.amount.toString(), bob: b1.amount.toString() });

await transfer(alice, alice, carol);
record('N04', 'the NFT moved to Carol (Metaplex Core owner)', await coreOwner(alice) === carol.publicKey.toBase58());
let r = await claimed(alice, alice); record('N05', 'Alice can no longer claim after selling the NFT', !r.ok && r.amount === 0n, { error: r.error });
r = await claimed(alice, carol); record('N06', 'Carol cannot claim what Alice already took (the paid record moves with the NFT)', !r.ok && r.error === 'NothingToClaim', { error: r.error });

await newFees();
const c1 = await claimed(alice, carol), b2 = await claimed(bob, bob);
record('N07', 'Carol claims exactly the NFT\'s share of fees earned since she got it', c1.ok && c1.amount > 0n && near(c1.amount, 3n * b2.amount),
  { carol: c1.amount.toString(), bob: b2.amount.toString() });
r = await claimed(alice, alice); record('N08', 'Alice still cannot claim the new fees', !r.ok && r.amount === 0n, { error: r.error });

await transfer(alice, carol, dave);
r = await claimed(alice, carol); record('N09', 'after a second sale Carol is refused too', !r.ok && r.amount === 0n, { error: r.error });
await newFees();
const d1 = await claimed(alice, dave), b3 = await claimed(bob, bob);
record('N10', 'Dave claims only the fees earned since he got it', d1.ok && d1.amount > 0n && near(d1.amount, 3n * b3.amount),
  { dave: d1.amount.toString(), bob: b3.amount.toString() });
r = await claimed(alice, dave); record('N11', 'a repeat claim pays nothing', !r.ok && r.error === 'NothingToClaim', { error: r.error });
const nftTotal = a1.amount + c1.amount + d1.amount, bobTotal = b1.amount + b2.amount + b3.amount;
record('N12', 'over three owners the NFT was paid exactly 3x what Bob\'s untouched NFT got: nothing lost or paid twice',
  (nftTotal > 3n * bobTotal ? nftTotal - 3n * bobTotal : 3n * bobTotal - nftTotal) <= 6n,
  { nftTotal: nftTotal.toString(), bobTotal: bobTotal.toString() });
const inv = await invariants(L); record('N13', 'launch invariants hold', inv.ok, { issues: inv.issues });

report.finishedAt = new Date().toISOString();
report.passed = report.cases.filter(c => c.pass).length; report.failed = report.cases.filter(c => !c.pass).length;
if (process.env.OMNI_V3_FOUNDER_REPORT) writeFileSync(process.env.OMNI_V3_FOUNDER_REPORT, JSON.stringify(report, (k, v) => typeof v === 'bigint' ? v.toString() : v, 2));
console.log(`\n${report.passed} passed, ${report.failed} failed`);
process.exit(report.failed ? 2 : 0);
