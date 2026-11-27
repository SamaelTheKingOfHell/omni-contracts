// Forced graduation and wind-down on a fresh LOCAL validator (run.sh --local-build --rehearsal-timing). Throwaway keys only.
// Needs the rehearsal-timing build: its forced-graduation notice is 60 seconds instead of 7 days.
import { writeFileSync } from 'node:fs';
import { Keypair, PublicKey } from '@solana/web3.js';
import { createTransferInstruction } from '@solana/spl-token';
import { announceForcedGraduationInstruction, buyStopInstruction, forcedGraduateInstruction, releaseTeamInstruction }
  from '../../../scripts/omni-launch/instructions.mjs';
import { treasuryReserveAddresses } from '../../../scripts/omni-launch/treasury-reserve.mjs';
import { OMNI, PROGRAM, TERMS, USDT, airdrop, balance, createLaunch, createQuote, errorOf, invariants, refusedWith, rpc, send,
  state, supply, swap, wallet } from './attacks/lib.mjs';

const report = { startedAt: new Date().toISOString(), program: PROGRAM, cases: [], invariantChecks: 0 };
const record = (id, title, pass, detail = {}) => { report.cases.push({ id, title, pass, ...detail });
  console.log(`${pass ? 'PASS' : 'FAIL'} ${id} ${title}${pass ? '' : ` ${JSON.stringify(detail)}`}`); };
const check = async label => { const inv = await invariants(L); report.invariantChecks++;
  if (!inv.ok) { record('INV', `invariants after ${label}`, false, { issues: inv.issues }); throw Error(inv.issues.join('; ')); } };

const L = await createLaunch(await createQuote(), 'forced');
const [g0, g1, g2] = L.g, m = L.mint.toBase58(), qm = L.quoteMint.toBase58();
const announce = (x, y) => announceForcedGraduationInstruction({ programId: PROGRAM, mint: m, treasuryOwner: L.owner,
  governorA: x.publicKey.toBase58(), governorB: y.publicKey.toBase58() });
const guardAction = (x, y, action) => buyStopInstruction({ programId: PROGRAM, mint: m, treasuryOwner: L.owner,
  governorA: x.publicKey.toBase58(), governorB: y.publicKey.toBase58(), action });
const forced = () => forcedGraduateInstruction({ programId: PROGRAM, mint: m, quoteMint: qm });
const CAP = BigInt(TERMS.saleCapTokens), SUPPLY = BigInt(TERMS.originalSupply), TEAM = SUPPLY / 10n;

let r = await send([announce(g0, g1)], [g0, g1]);
record('X01', 'a forced graduation cannot be announced before any buy', refusedWith(r, 'ForceGraduation'), { error: errorOf(r) });

/** Buy from fresh capped wallets until at least `target` OMNI has sold (each wallet stays under the window cap). */
async function fillTo(target) {
  let size = 9n * USDT, guard = 0, current = null;
  while ((await state(L)).soldTokens < target && guard++ < 400) {
    if (!current || current.bought >= 1_800_000n * OMNI) current = { w: await wallet(L, 2_000n * USDT), bought: 0n };
    const before = await balance(current.w.base);
    r = await send([await swap(L, current.w, 'curve', 'buy', size)], [current.w.key]);
    if (r.ok) { const got = await balance(current.w.base) - before; current.bought += got; if (got < 800_000n * OMNI) size = size * 115n / 100n; }
    else if (refusedWith(r, 'BuyTooLarge')) size = size * 85n / 100n;
    else if (refusedWith(r, 'WalletWindowCap')) current.bought = 2_000_000n * OMNI;
    else throw Error(`fill: ${errorOf(r)}`);
  }
  await check(`fill to ${target / OMNI}`);
  return current.w;
}

await fillTo(CAP / 2n - 3_000_000n * OMNI);
r = await send([announce(g0, g1)], [g0, g1]);
record('X02', 'under half sold and before 90 days, announcing is refused', refusedWith(r, 'ForceGraduation'), { error: errorOf(r) });
const outsider = Keypair.generate(); await airdrop(outsider.publicKey, 2);
r = await send([announce(g0, outsider)], [g0, outsider]); record('X03', 'announcing with a non-governor is refused', refusedWith(r, 'BuyStop'));
r = await send([announce(g0, g0)], [g0]); record('X04', 'announcing with the same governor twice is refused', refusedWith(r, 'BuyStop'));

// A margin above half, so the sells below keep the launch at half sold.
const lastBuyer = await fillTo(CAP / 2n + 1_000_000n * OMNI);
const holder = await wallet(L, 0n);
await send([createTransferInstruction(lastBuyer.base, holder.base, lastBuyer.key.publicKey, 100_000n * OMNI)], [lastBuyer.key]);

// Wind-down: buys stop for good, sells stay open, nothing lifts it.
r = await send([guardAction(g0, outsider, 'wind-down')], [g0, outsider]); record('X05', 'a wind-down with a non-governor is refused', refusedWith(r, 'BuyStop'));
r = await send([guardAction(g1, g2, 'wind-down')], [g1, g2]); record('X06', 'two governors wind down buys', r.ok, { error: errorOf(r) });
const buyer = await wallet(L, 50n * USDT);
r = await send([await swap(L, buyer, 'curve', 'buy', 2n * USDT)], [buyer.key]); record('X07', 'buys are refused after a wind-down', refusedWith(r, 'BuyStopped'));
r = await send([await swap(L, holder, 'curve', 'sell', 40_000n * OMNI)], [holder.key]); record('X08', 'sells keep working after a wind-down', r.ok, { error: errorOf(r) });
await check('wind-down sell');
r = await send([guardAction(g0, g1, 'resume')], [g0, g1]); record('X09', 'a wind-down cannot be lifted', refusedWith(r, 'BuyStop'));
r = await send([guardAction(g0, g1, 'stop')], [g0, g1]); record('X10', 'the one-time stop is no longer available', refusedWith(r, 'BuyStop'));
r = await send([guardAction(g0, g2, 'wind-down')], [g0, g2]); record('X11', 'a second wind-down is refused', refusedWith(r, 'BuyStop'));

// Half sold: two governors can announce, also after a wind-down.
r = await send([announce(g0, g1)], [g0, g1]);
record('X12', 'two governors announce a forced graduation once half the sale sold', r.ok,
  { soldOmni: ((await state(L)).soldTokens / OMNI).toString(), error: errorOf(r) });
if (!r.ok) throw Error('announcement failed');
const announcedAt = (await rpc.getBlockTime(await rpc.getSlot())) ?? 0;
r = await send([announce(g1, g2)], [g1, g2]); record('X13', 'a forced graduation can be announced only once', !r.ok);
r = await send([forced()], [L.payer]); record('X14', 'carrying it out before the notice ends is refused', refusedWith(r, 'ForceGraduation'), { error: errorOf(r) });
r = await send([await swap(L, holder, 'curve', 'sell', 10_000n * OMNI)], [holder.key]); record('X15', 'sells keep working during the notice', r.ok);

for (let i = 0; i < 40; i++) { const now = await rpc.getBlockTime(await rpc.getSlot()); if (now >= announcedAt + 62) break; await new Promise(z => setTimeout(z, 3000)); }

// Carry it out: anyone may, and the result must match the contract's published rules exactly.
const before = await state(L), supplyBefore = await supply(L.mint), baseBefore = await balance(L.addr.base);
const communityBefore = await balance(L.addr.community), gpuBefore = await balance(L.addr.gpuVault);
const caller = Keypair.generate(); await airdrop(caller.publicKey, 2);
r = await send([forced()], [caller]);
const after = await state(L), supplyAfter = await supply(L.mint);
const F = 10_000_000_000n, Q = 5_000_000_000n, B = Q - F * CAP / SUPPLY, sold = before.soldTokens, quote = before.realQuoteReserves;
const numerator = F * CAP + (2n * B * SUPPLY * sold) / CAP, denominator = SUPPLY * CAP;
const expectedTokens = (quote * denominator + numerator - 1n) / numerator;
const earned = TEAM * sold / CAP, teamBurned = TEAM - earned, surplus = baseBefore - expectedTokens;
// The community budgets (quests 27.5%, competitions 10%) and the GPU 32.5% shrink the same way, each rounded down.
const share = x => x * sold / CAP, QUESTS = SUPPLY * 11n / 40n, COMPETITIONS = SUPPLY * 4n / 40n, GPU = SUPPLY * 13n / 40n;
const communityKept = share(QUESTS) + share(COMPETITIONS), gpuKept = share(GPU);
const communityBurned = communityBefore - communityKept, gpuBurned = gpuBefore - gpuKept;
record('X16', 'anyone carries out the forced graduation after the notice', r.ok && after.phase === 2, { error: errorOf(r) });
record('X17', 'the pool gets the reserve actually raised, at the current curve price',
  await balance(L.addr.poolQuote) === quote && await balance(L.addr.poolBase) === expectedTokens,
  { quote: quote.toString(), tokens: expectedTokens.toString(), pool: (await balance(L.addr.poolBase)).toString() });
record('X18', 'every unsold token and every unearned share are burned', await balance(L.addr.base) === 0n
  && await balance(L.addr.team) === earned && supplyBefore - supplyAfter === surplus + teamBurned + communityBurned + gpuBurned,
  { burned: ((supplyBefore - supplyAfter) / OMNI).toString(), teamKept: (earned / OMNI).toString() });
record('X18b', 'the community and GPU allocations shrink to the same share (supply shrinks with the sale)',
  await balance(L.addr.community) === communityKept && await balance(L.addr.gpuVault) === gpuKept,
  { communityKept: (communityKept / OMNI).toString(), gpuKept: (gpuKept / OMNI).toString(), supplyAfter: (supplyAfter / OMNI).toString() });
await check('forced graduation');
r = await send([forced()], [caller]); record('X19', 'it runs once', !r.ok);

const p = await wallet(L, 2_000n * USDT);
r = await send([await swap(L, p, 'pool', 'buy', 5n * USDT)], [p.key]); record('X20', 'the pool trades after a forced graduation (buy stop lifted)', r.ok, { error: errorOf(r) });
r = await send([await swap(L, p, 'pool', 'buy', 1_500n * USDT)], [p.key]); record('X21', 'the per-buy cap still applies in the pool', refusedWith(r, 'BuyTooLarge'));
await check('pool after forced');
const vault = new PublicKey(treasuryReserveAddresses(L.owner, m).vault);
const vaultBefore = await balance(vault);
r = await send([releaseTeamInstruction({ programId: PROGRAM, mint: m, treasuryOwner: L.owner })], [L.payer]);
record('X22', 'the team release moves only the earned share to the governed reserve', r.ok && await balance(vault) - vaultBefore === earned,
  { error: errorOf(r), moved: ((await balance(vault) - vaultBefore) / OMNI).toString() });

report.finishedAt = new Date().toISOString();
report.passed = report.cases.filter(c => c.pass).length; report.failed = report.cases.filter(c => !c.pass).length;
if (process.env.OMNI_V3_FORCED_REPORT) writeFileSync(process.env.OMNI_V3_FORCED_REPORT, JSON.stringify(report, (k, v) => typeof v === 'bigint' ? v.toString() : v, 2));
console.log(`\n${report.passed} passed, ${report.failed} failed, ${report.invariantChecks} invariant checks`);
process.exit(report.failed ? 2 : 0);
