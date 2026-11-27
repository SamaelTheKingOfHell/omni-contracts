import { createRequire } from 'node:module';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
export const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../..');
export const requireSdk = createRequire(path.join(root, 'scripts/omni-revenue/package.json'));
export const web3 = requireSdk('@solana/web3.js');
export const spl = requireSdk('@solana/spl-token');
export const coreSdk = requireSdk('@metaplex-foundation/mpl-core');
export const umiSdk = requireSdk('@metaplex-foundation/umi');
export const { createUmi } = requireSdk('@metaplex-foundation/umi-bundle-defaults');
export const { PublicKey, Keypair, SystemProgram, Transaction, TransactionInstruction } = web3;
export const FOUNDER = new PublicKey('HfhZahh76pAcwYYxCHRmnknhrkK4QQyxNbnHpQiT7XW7');
export const STAKING = new PublicKey('tDFfxXzjfGoFadDP664DzNEfuwzKbTQJSDkMc3a7MFY');
export const GENESIS = new PublicKey('GNS1S5J5AspKXgpjz6SvKL66kPaKWAhaGRhCqPRxii2B');
export const CORE = new PublicKey(coreSdk.MPL_CORE_PROGRAM_ID);
export const LOADER = new PublicKey('BPFLoaderUpgradeab1e11111111111111111111111');
export const sha = value => createHash('sha256').update(value).digest();
export const deterministic = label => Keypair.fromSeed(sha(`OMNI_CONTROLLED_LOCAL_ONLY_${label}`));
export const u64 = value => { const b=Buffer.alloc(8);b.writeBigUInt64LE(BigInt(value));return b; };
export const u32 = value => { const b=Buffer.alloc(4);b.writeUInt32LE(value);return b; };
export const str = value => Buffer.concat([u32(Buffer.byteLength(value)),Buffer.from(value)]);
export const bool = value => Buffer.from([value ? 1 : 0]);
export const disc = name => sha(`global:${name}`).subarray(0,8);
export const pda = (program,...seeds) => PublicKey.findProgramAddressSync(seeds.map(s =>
  typeof s==='string' ? Buffer.from(s) : s instanceof PublicKey ? s.toBuffer() : s),program)[0];
export const meta = (pubkey,writable=false,signer=false) => ({pubkey,isWritable:writable,isSigner:signer});
export const ix = (program,name,accounts,args=Buffer.alloc(0)) => new TransactionInstruction({programId:program,
  keys:accounts,data:Buffer.concat([disc(name),args])});
export const sleep = ms => new Promise(resolve=>setTimeout(resolve,ms));
export const keyAt = (data,offset) => new PublicKey(data.subarray(offset,offset+32));
export const bigAt = (data,offset) => data.readBigUInt64LE(offset);
export const weightAt = (data,offset) => bigAt(data,offset)+(bigAt(data,offset+8)<<64n);

/** A failed chain transaction is distinct from an RPC/network failure. All receipts retain logs. */
export async function send(h,label,instructions,signers=[]) {
  const latest=await h.rpc.getLatestBlockhash('confirmed');
  const tx=new Transaction({...latest,feePayer:h.ids.deployer.publicKey});
  tx.add(web3.ComputeBudgetProgram.setComputeUnitLimit({units:1_000_000}),...instructions);
  const unique=[...new Map([h.ids.deployer,...signers].map(s=>[s.publicKey.toBase58(),s])).values()];
  tx.sign(...unique);
  const signature=await h.rpc.sendRawTransaction(tx.serialize(),{skipPreflight:true,maxRetries:2});
  const retained={label,signature,slot:null,error:null,logs:[],fee:null,status:'submitted'};
  h.receipts.push(retained);
  let confirmError;try {await h.rpc.confirmTransaction({signature,...latest},'confirmed');}
  catch(error){confirmError=error?.message??JSON.stringify(error);}
  let receipt;
  for(let attempt=0;attempt<40;attempt++) {
    const status=(await h.rpc.getSignatureStatuses([signature])).value[0];
    if(status&&['confirmed','finalized'].includes(status.confirmationStatus)) {
      receipt=await h.rpc.getTransaction(signature,{commitment:'confirmed',maxSupportedTransactionVersion:0});
      if(receipt?.meta)break;
    }
    await sleep(250);
  }
  if(!receipt?.meta) {retained.status='receipt-unavailable';retained.confirmError=confirmError??null;
    throw Error(`${label}: confirmed transaction receipt unavailable; rejection cannot be certified`);}
  Object.assign(retained,{slot:receipt.slot,error:receipt.meta.err,logs:receipt.meta.logMessages??[],
    fee:receipt.meta.fee,status:receipt.meta.err?'failed-on-chain':'confirmed',confirmError:confirmError??null});
  if (receipt.meta.err) {
    const error=new Error(`${label}: ${JSON.stringify(receipt.meta.err)}`);
    error.chain=true;error.signature=signature;error.logs=receipt.meta.logMessages??[];throw error;
  }
  return signature;
}

/** Expected rejection must be an executed chain failure, never a provider outage. */
export async function rejects(h,label,fn) {
  try { await fn(); } catch (error) {
    if (error.chain===true) return error;
    throw new Error(`${label}: expected chain rejection, got ${error.message}`);
  }
  throw new Error(`${label}: transaction unexpectedly succeeded`);
}

export async function data(h,key) {
  const account=await h.rpc.getAccountInfo(key,'confirmed');
  if (!account) throw Error(`Missing account ${key}`);
  return account.data;
}
export async function clock(h) { return Number((await data(h,web3.SYSVAR_CLOCK_PUBKEY)).readBigInt64LE(32)); }
export async function config(h) {
  const d=await data(h,h.a.stakeConfig);
  return {origin:Number(d.readBigInt64LE(136)),duration:Number(bigAt(d,144)),global:Number(bigAt(d,152)),
    total:bigAt(d,168),nextFinalize:Number(bigAt(d,176)),accounted:bigAt(d,184),recorded:bigAt(d,192),claimed:bigAt(d,200)};
}
export async function counters(h) {
  const d=await data(h,h.a.collector);
  return {gross:bigAt(d,409),founders:bigAt(d,417),staking:bigAt(d,425),treasury:bigAt(d,433),
    version:bigAt(d,441),bps:d.readUInt16LE(449),claimed:bigAt(d,401),sealed:d[341]===1};
}
export async function runCase(h,id,fn) {
  const started=new Date().toISOString();const offset=h.receipts.length;
  try { const detail=await fn();h.cases.push({id,status:'PASS',started,finished:new Date().toISOString(),
    receiptLabels:h.receipts.slice(offset).map(r=>r.label),detail:detail??null}); }
  catch(error) {h.cases.push({id,status:'FAIL',started,finished:new Date().toISOString(),
    receiptLabels:h.receipts.slice(offset).map(r=>r.label),error:error.stack});throw error;}
}
