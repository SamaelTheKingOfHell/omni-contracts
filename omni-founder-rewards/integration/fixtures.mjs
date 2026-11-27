import fs from 'node:fs/promises';
import path from 'node:path';
import { deterministic,pda,u64,FOUNDER,STAKING,GENESIS,LOADER,PublicKey,SystemProgram,spl,requireSdk,umiSdk } from './runtime.mjs';

/** All identities and account bytes are controlled LOCAL fixtures, never public account evidence. */
export async function prepareFixtures(directory) {
  const ids=Object.fromEntries(['deployer','governor2','alice','bob','carol','treasury','outsider','mint','genesis']
    .map(label=>[label,deterministic(label)]));
  const genesis=ids.genesis.publicKey,mint=ids.mint.publicKey;
  const collector=pda(FOUNDER,'collector',genesis),stakeConfig=pda(STAKING,'staking',genesis);
  const a={genesis,mint,collector,stakeConfig,founderVault:pda(FOUNDER,'founder-vault',collector),
    collection:pda(FOUNDER,'collection',collector),stakingVault:pda(STAKING,'staking-rewards',genesis),
    founderProgramData:pda(LOADER,FOUNDER),stakingProgramData:pda(LOADER,STAKING),
    principal:spl.getAssociatedTokenAddressSync(mint,stakeConfig,true)};
  a.epoch=index=>pda(STAKING,'epoch',stakeConfig,u64(index));
  a.position=owner=>pda(STAKING,'position',stakeConfig,owner);
  a.receipt=(owner,index)=>pda(STAKING,'weight',a.position(owner),u64(index));
  a.token=owner=>spl.getAssociatedTokenAddressSync(mint,owner,true);
  a.record=owner=>pda(FOUNDER,'founder',collector,owner);
  a.asset=owner=>pda(FOUNDER,'asset',collector,owner);
  const files=[];
  async function write(key,owner,bytes,lamports=100_000_000) {
    const file=path.join(directory,`${key}.json`);
    await fs.writeFile(file,JSON.stringify({pubkey:key.toBase58(),account:{lamports,data:[bytes.toString('base64'),'base64'],
      owner:owner.toBase58(),executable:false,rentEpoch:0,space:bytes.length}}));files.push([key.toBase58(),file]);
  }
  for (const name of ['deployer','governor2','alice','bob','carol','treasury','outsider'])
    await write(ids[name].publicKey,SystemProgram.programId,Buffer.alloc(0),100_000_000_000);
  // Preserve an actual pre-existing SYSTEM-owned fee recipient, not a preinitialized program account.
  const prefund=1_000_000;await write(collector,SystemProgram.programId,Buffer.alloc(0),prefund);
  const genesisSdk=requireSdk('@metaplex-foundation/genesis');
  const genesisBytes=genesisSdk.getGenesisAccountV2AccountDataSerializer().serialize({key:18,bump:0,index:241,
    finalized:true,padding:[0,0,0],authority:umiSdk.publicKey(ids.deployer.publicKey.toBase58()),
    baseMint:umiSdk.publicKey(mint.toBase58()),quoteMint:umiSdk.publicKey(spl.NATIVE_MINT.toBase58()),
    totalSupplyBaseToken:2_000_000_000n,totalAllocatedSupplyBaseToken:2_000_000_000n,totalProceedsQuoteToken:1_000_000n,
    fundingMode:1,launchType:0,endPadding:[0,0],bucketCount:1});
  await write(genesis,GENESIS,Buffer.from(genesisBytes));
  const mintData=Buffer.alloc(spl.MINT_SIZE);
  spl.MintLayout.encode({mintAuthorityOption:0,mintAuthority:PublicKey.default,supply:2_000_000_000n,decimals:6,
    isInitialized:true,freezeAuthorityOption:0,freezeAuthority:PublicKey.default},mintData);
  await write(mint,spl.TOKEN_PROGRAM_ID,mintData);
  for (const owner of [ids.alice.publicKey,ids.bob.publicKey]) {
    const tokenData=Buffer.alloc(spl.ACCOUNT_SIZE);
    spl.AccountLayout.encode({mint,owner,amount:1_000_000_000n,delegateOption:0,delegate:PublicKey.default,
      state:1,isNativeOption:0,isNative:0n,delegatedAmount:0n,closeAuthorityOption:0,closeAuthority:PublicKey.default},tokenData);
    await write(a.token(owner),spl.TOKEN_PROGRAM_ID,tokenData);
  }
  return {ids,a,files,prefund};
}
