// Shared helpers for the independent v3 attack round (LOCAL validator only, throwaway keys only).
// Setup mirrors ../cases.mjs (approved terms, immutable local test USDT, local governors) but can build several launches.
import { ComputeBudgetProgram, Connection, Keypair, LAMPORTS_PER_SOL, Transaction } from '@solana/web3.js';
import { AuthorityType, createAssociatedTokenAccountIdempotentInstruction, createMint, createTransferInstruction, getAccount,
  getAssociatedTokenAddressSync, getMint, getOrCreateAssociatedTokenAccount, mintTo, setAuthority } from '@solana/spl-token';
import { initializeGuardInstruction, initializeInstruction, launchAddresses, swapInstruction } from '../../../../scripts/omni-launch/instructions.mjs';
import { initializeTreasuryReserveInstruction } from '../../../../scripts/omni-launch/treasury-reserve.mjs';
import { initializeFeeRoutingInstruction } from '../../../../scripts/omni-launch/quote-fees.mjs';
import { initializeCommunityInstruction } from '../../../../scripts/omni-launch/community-instructions.mjs';
import { decodeLaunchAccount } from '../../../../scripts/omni-launch/launch-account.mjs';

export const PROGRAM = process.env.OMNI_V3_PROGRAM ?? '7GdGenKTgzXycWdbpEyxC3K2gN4Rb42H8Dy6MMi33yqv';  // run.sh / serve.sh export the loaded address
export const WRAPPER = 'CPiWrapper1111111111111111111111111111111111';
export const USDT = 1_000_000n, OMNI = 1_000_000n;
export const TERMS = { originalSupply: '1000000000000000', saleCapTokens: '100000000000000', questBudget: '275000000000000', competitionBudget: '100000000000000',
  metadataUri: 'ipfs://bafkreice764hs3qfeiaisjxvawiz2qvkpn5q2yaborudlz27xwtxokksqi', founderMetadataUri: 'ipfs://bafkreihf5cav7che775qptreposk54yi37nnftshignitzotqcfgapdrru' };

const endpoint = process.argv[2];
if (!/^http:\/\/127\.0\.0\.1:\d+$/.test(endpoint ?? '')) throw Error('Local validator endpoint only');
export const rpc = new Connection(endpoint, 'confirmed');
export const budget = () => ComputeBudgetProgram.setComputeUnitLimit({ units: 1_000_000 });

export async function airdrop(key, sol) {
  const sig = await rpc.requestAirdrop(key, sol * LAMPORTS_PER_SOL);
  await rpc.confirmTransaction({ signature: sig, ...(await rpc.getLatestBlockhash()) });
}

/** Build and sign without sending (for replay and concurrency attacks). */
export async function build(instructions, signers, { blockhash } = {}) {
  const tx = new Transaction().add(budget(), ...instructions);
  tx.feePayer = signers[0].publicKey; tx.recentBlockhash = blockhash ?? (await rpc.getLatestBlockhash()).blockhash; tx.sign(...signers);
  return tx.serialize();
}
/** Send raw bytes; returns { ok, signature, logs }. skipPreflight lets a failing tx land so its signature is evidence. */
export async function sendRaw(raw, { skipPreflight = false } = {}) {
  let sig;
  try {
    sig = await rpc.sendRawTransaction(raw, { skipPreflight });
    const res = await rpc.confirmTransaction({ signature: sig, ...(await rpc.getLatestBlockhash()) }, 'confirmed');
    if (res.value.err) {
      const tx = await rpc.getTransaction(sig, { commitment: 'confirmed', maxSupportedTransactionVersion: 0 });
      return { ok: false, signature: sig, logs: [JSON.stringify(res.value.err), ...(tx?.meta?.logMessages ?? [])] };
    }
    return { ok: true, signature: sig };
  } catch (error) { return { ok: false, signature: sig, logs: error.logs ?? (await error.getLogs?.(rpc).catch(() => null)) ?? [String(error.message)] }; }
}
export const send = async (instructions, signers, options) => sendRaw(await build(instructions, signers), options);
export const refusedWith = (result, name) => !result.ok && result.logs.join('\n').includes(`Error Code: ${name}`);
export const errorOf = result => result.ok ? 'ok' : (result.logs.join('\n').match(/Error Code: (\w+)/)?.[1]
  ?? result.logs.find(l => /failed|error/i.test(l))?.slice(0, 160) ?? result.logs.at(-1)?.slice(0, 160));
export const balance = async account => { try { return (await getAccount(rpc, account)).amount; } catch { return 0n; } };
export const supply = async mint => (await getMint(rpc, mint)).supply;
export const ser = v => JSON.parse(JSON.stringify(v, (k, x) => typeof x === 'bigint' ? x.toString() : x));

/** Funds: one payer holding the whole immutable local test USDT supply. */
export async function createQuote() {
  const payer = Keypair.generate(); await airdrop(payer.publicKey, 5000);
  const quoteMint = await createMint(rpc, payer, payer.publicKey, null, 6);
  const payerQuote = (await getOrCreateAssociatedTokenAccount(rpc, payer, quoteMint, payer.publicKey)).address;
  await mintTo(rpc, payer, quoteMint, payerQuote, payer, 50_000_000n * USDT);
  await setAuthority(rpc, payer, quoteMint, payer, AuthorityType.MintTokens, null);
  return { payer, quoteMint, payerQuote };
}

/** A full v3 launch with the approved terms and its own three local governors. */
export async function createLaunch(funds, label) {
  const L = { label, ...funds };
  L.g = [Keypair.generate(), Keypair.generate(), Keypair.generate()]; for (const g of L.g) await airdrop(g.publicKey, 10);
  const mintKey = Keypair.generate(); L.mint = mintKey.publicKey;
  L.addr = launchAddresses(PROGRAM, L.mint.toBase58());
  L.owner = L.g[0].publicKey.toBase58(); const governors = L.g.map(g => g.publicKey.toBase58());
  const P = L.payer, m = L.mint.toBase58(), qm = L.quoteMint.toBase58();
  const steps = [
    [[initializeInstruction({ programId: PROGRAM, mint: m, quoteMint: qm, initializer: P.publicKey.toBase58(),
      originalSupply: TERMS.originalSupply, saleCapTokens: TERMS.saleCapTokens, treasuryOwner: L.owner, metadataUri: TERMS.metadataUri })], [P, mintKey]],
    [[initializeTreasuryReserveInstruction({ treasuryOwner: L.owner, mint: m, governors, threshold: 2, minimumDelaySeconds: '60', maximumLifetimeSeconds: '86400' })], [L.g[0]]],
    [[initializeTreasuryReserveInstruction({ treasuryOwner: L.owner, mint: qm, governors, threshold: 2, minimumDelaySeconds: '60', maximumLifetimeSeconds: '86400' })], [L.g[0]]],
    [[initializeFeeRoutingInstruction({ programId: PROGRAM, mint: m, quoteMint: qm, treasuryOwner: L.owner,
      initializer: P.publicKey.toBase58(), approvers: governors.slice(0, 2), stakingCooldownSeconds: '60', metadataUri: TERMS.founderMetadataUri })], [P, L.g[0], L.g[1]]],
    [[initializeCommunityInstruction({ programId: PROGRAM, mint: m, treasuryOwner: L.owner, initializer: P.publicKey.toBase58(),
      approvers: governors.slice(0, 2), questBudget: TERMS.questBudget, competitionBudget: TERMS.competitionBudget })], [P, L.g[0], L.g[1]]],
    [[initializeGuardInstruction({ programId: PROGRAM, mint: m, payer: P.publicKey.toBase58() })], [P]],
  ];
  for (const [ixs, signers] of steps) { const r = await send(ixs, signers); if (!r.ok) throw Error(`${label} setup failed: ${r.logs.slice(-6).join('\n')}`); }
  L.baseInitial = await balance(L.addr.base);
  return L;
}

export async function state(L) {
  const info = await rpc.getAccountInfo(L.addr.launch);
  return decodeLaunchAccount({ programId: PROGRAM, address: L.addr.launch.toBase58(), owner: info.owner.toBase58(), data: info.data });
}

export async function wallet(L, usdt, sol = 5) {
  const key = Keypair.generate(); await airdrop(key.publicKey, sol);
  const w = { key, base: getAssociatedTokenAddressSync(L.mint, key.publicKey), quote: getAssociatedTokenAddressSync(L.quoteMint, key.publicKey) };
  const r = await send([createAssociatedTokenAccountIdempotentInstruction(key.publicKey, w.base, key.publicKey, L.mint),
    createAssociatedTokenAccountIdempotentInstruction(key.publicKey, w.quote, key.publicKey, L.quoteMint)], [key]);
  if (!r.ok) throw Error('wallet setup failed');
  if (usdt) await send([createTransferInstruction(L.payerQuote, w.quote, L.payer.publicKey, BigInt(usdt))], [L.payer]);
  return w;
}

/** Swap builder; amountIn/minimumOut in atomic units. */
export async function swap(L, w, phase, direction, amountIn, minimumOut = 1n, slotOffset = 150) {
  return swapInstruction({ programId: PROGRAM, mint: L.mint.toBase58(), quoteMint: L.quoteMint.toBase58(), trader: w.key.publicKey.toBase58(),
    traderBase: w.base.toBase58(), traderQuote: w.quote.toBase58(), phase, direction, amountIn: BigInt(amountIn), minimumOut: BigInt(minimumOut),
    validUntilSlot: BigInt(await rpc.getSlot() + slotOffset), guarded: true });
}

/** Every balance the launch controls, for "nothing moved" checks. */
export async function vaults(L) {
  const out = {};
  for (const k of ['base', 'quote', 'fees', 'community', 'team', 'poolBase', 'poolQuote', 'gpuVault']) out[k] = await balance(L.addr[k]);
  out.supply = await supply(L.mint);
  return out;
}
export const same = (x, y) => JSON.stringify(ser(x)) === JSON.stringify(ser(y));

/** Solvency invariants checked after every successful attack trade. */
export async function invariants(L) {
  const l = await state(L), v = await vaults(L), issues = [];
  if (v.fees < l.feeEscrowObligation) issues.push(`fee vault ${v.fees} < obligation ${l.feeEscrowObligation}`);
  if (l.phase < 2) {
    if (v.quote < l.realQuoteReserves) issues.push('curve quote vault below tracked reserve');
    if (v.supply !== BigInt(TERMS.originalSupply)) issues.push('supply changed before graduation');
    if (l.soldTokens > BigInt(TERMS.saleCapTokens)) issues.push('sold above the sale cap');
    if (v.base < L.baseInitial - l.soldTokens) issues.push('base vault below unsold + migration inventory');
  } else {
    if (v.poolBase < l.poolBaseReserves || v.poolQuote < l.poolQuoteReserves) issues.push('pool vaults below tracked reserves');
    if (v.supply > BigInt(TERMS.originalSupply)) issues.push('supply increased');
  }
  return { ok: issues.length === 0, issues, state: l, vaults: v };
}
