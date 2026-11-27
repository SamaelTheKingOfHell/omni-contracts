import { createHash } from 'node:crypto';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
export const web3 = require('@solana/web3.js');
export const token = require('@solana/spl-token');
export const program = new web3.PublicKey('A1cB1hrn7bVkisuFq3ZmrTvz8oa7UvXr9oj7UWMtEcaU');
export const key = (pubkey, isWritable = false, isSigner = false) => ({ pubkey, isWritable, isSigner });
export const u64 = value => { const b = Buffer.alloc(8); b.writeBigUInt64LE(BigInt(value)); return b; };
export const i64 = value => { const b = Buffer.alloc(8); b.writeBigInt64LE(BigInt(value)); return b; };
export const digest = value => createHash('sha256').update(value).digest();
export function instruction(name, keys, data = Buffer.alloc(0)) {
  return new web3.TransactionInstruction({ programId: program, keys,
    data: Buffer.concat([digest('global:' + name).subarray(0, 8), data]) });
}
export const reserveAddress = (initializer, mint) => web3.PublicKey.findProgramAddressSync(
  [Buffer.from('reserve'), initializer.toBuffer(), mint.toBuffer()], program)[0];
export const proposalAddress = (reserve, nonce) => web3.PublicKey.findProgramAddressSync(
  [Buffer.from('campaign'), reserve.toBuffer(), u64(nonce)], program)[0];
export function initialize(payer, mint, reserve, vault, signers, threshold, delay = 3, lifetime = 300) {
  const count = Buffer.alloc(4); count.writeUInt32LE(signers.length);
  return instruction('initialize', [key(payer, true, true), key(mint), key(reserve, true), key(vault, true),
    key(token.TOKEN_PROGRAM_ID), key(token.ASSOCIATED_TOKEN_PROGRAM_ID), key(web3.SystemProgram.programId)],
  Buffer.concat([count, ...signers.map(x => x.toBuffer()), Buffer.from([threshold]), u64(delay), u64(lifetime)]));
}
export function propose(payer, reserve, mint, owner, recipient, nonce, amount, notBefore, expiry) {
  const proposal = proposalAddress(reserve, nonce);
  return { proposal, instruction: instruction('propose', [key(payer, true, true), key(reserve, true), key(mint),
    key(owner), key(recipient), key(proposal, true), key(web3.SystemProgram.programId)],
  Buffer.concat([u64(nonce), digest('campaign:' + nonce), digest('terms:' + nonce), u64(amount), i64(notBefore), i64(expiry)])) };
}
export function approve(approver, reserve, proposal, mint, vault, signed = true) {
  return instruction('approve', [key(approver, false, signed), key(reserve, true), key(proposal, true), key(mint), key(vault)]);
}
export function execute(reserve, proposal, mint, vault, owner, recipient) {
  return instruction('execute', [key(reserve, true), key(proposal, true), key(mint), key(vault, true),
    key(owner), key(recipient, true), key(token.TOKEN_PROGRAM_ID)]);
}
export const expire = (reserve, proposal) => instruction('expire', [key(reserve, true), key(proposal, true)]);
export async function clock(connection) {
  const account = await connection.getAccountInfo(web3.SYSVAR_CLOCK_PUBKEY);
  if (!account) throw Error('Clock sysvar unavailable');
  return Number(account.data.readBigInt64LE(32));
}
export async function state(connection, reserve, proposal) {
  const [config, campaign] = await connection.getMultipleAccountsInfo([reserve, proposal]);
  if (!config || !campaign) throw Error('Expected program state missing');
  return { nextNonce: config.data.readBigUInt64LE(378), reserved: config.data.readBigUInt64LE(386),
    approvals: campaign.data[256], status: campaign.data[257],
    executeAfter: Number(campaign.data.readBigInt64LE(248)), expiresAt: Number(campaign.data.readBigInt64LE(232)) };
}
