import { web3, spl, send } from './runtime.mjs';
import { communityAddresses } from '../../../scripts/omni-launch/community-instructions.mjs';
import { initializeInstruction } from '../../../scripts/omni-launch/instructions.mjs';
import { initialize as initializeReserve, reserveAddress } from '../../omni-treasury-reserve/integration/client.mjs';

export const ORIGINAL = 1_000_000_000_000_000n;
export const SALE_CAP = 120_000_000_000_000n;
export const QUEST_BUDGET = 400_000_000_000_000n;
export const COMPETITION_BUDGET = 300_000_000_000_000n;

/** These arbitrary keys, token amounts and timings are local fixtures, never production policy. */
export async function setup(h) {
  h.payer = web3.Keypair.generate(); h.governor = web3.Keypair.generate();
  h.alice = web3.Keypair.generate(); h.bob = web3.Keypair.generate();
  const signature = await h.rpc.requestAirdrop(h.payer.publicKey, 100 * web3.LAMPORTS_PER_SOL);
  h.report.fixtureFundingSignature = signature;
  const latest = await h.rpc.getLatestBlockhash('confirmed');
  await h.rpc.confirmTransaction({ signature, ...latest }, 'confirmed');
  await send(h, 'fixture-user-rent', [h.alice, h.bob, h.governor].map(owner => web3.SystemProgram.transfer({
    fromPubkey: h.payer.publicKey, toPubkey: owner.publicKey, lamports: web3.LAMPORTS_PER_SOL,
  })));
  h.quoteMint = await spl.createMint(h.rpc, h.payer, h.payer.publicKey, null, 6);
  const quote = await spl.getOrCreateAssociatedTokenAccount(h.rpc, h.payer, h.quoteMint, h.payer.publicKey);
  h.traderQuote = quote.address;
  await spl.mintTo(h.rpc, h.payer, h.quoteMint, h.traderQuote, h.payer, 20_000_000_000n);
  const mint = web3.Keypair.generate(); h.mint = mint.publicKey;
  h.input = { programId: h.program.toBase58(), mint: h.mint.toBase58(), treasuryOwner: h.payer.publicKey.toBase58() };
  h.a = communityAddresses({ ...h.input, nonce: '0' });
  await send(h, 'initialize-custom-launch', [initializeInstruction({ ...h.input,
    quoteMint: h.quoteMint.toBase58(), initializer: h.payer.publicKey.toBase58(),
    originalSupply: ORIGINAL, saleCapTokens: SALE_CAP,
    metadataUri: 'ipfs://bafybeigdyrzt5sfp7udm7hu76uh7y26nf3g2urnw7k6c53m2ta7pgnwe7e/token.json' })], [mint]);
  h.traderBase = (await spl.getOrCreateAssociatedTokenAccount(h.rpc, h.payer, h.mint, h.payer.publicKey)).address;
  h.aliceTokens = (await spl.getOrCreateAssociatedTokenAccount(h.rpc, h.payer, h.mint, h.alice.publicKey)).address;
  h.bobTokens = (await spl.getOrCreateAssociatedTokenAccount(h.rpc, h.payer, h.mint, h.bob.publicKey)).address;
  h.reserve = reserveAddress(h.payer.publicKey, h.mint);
  h.reserveVault = spl.getAssociatedTokenAddressSync(h.mint, h.reserve, true);
  await send(h, 'initialize-governed-reserve', [initializeReserve(h.payer.publicKey, h.mint,
    h.reserve, h.reserveVault, [h.payer.publicKey, h.governor.publicKey], 2, 8, 300)]);
  h.report.identities = { program: h.program.toBase58(), mint: h.mint.toBase58(), quoteMint: h.quoteMint.toBase58(),
    payer: h.payer.publicKey.toBase58(), governor: h.governor.publicKey.toBase58(),
    alice: h.alice.publicKey.toBase58(), bob: h.bob.publicKey.toBase58(),
    launch: h.a.launch.toBase58(), communityConfig: h.a.config.toBase58(), reserve: h.reserve.toBase58() };
}
