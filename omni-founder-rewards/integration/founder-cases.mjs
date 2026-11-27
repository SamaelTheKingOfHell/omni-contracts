import assert from 'node:assert/strict';
import { founderLeaf,parentHash } from '../../../scripts/omni-revenue/founding-snapshot.mjs';
import { meta as m,ix,send,rejects,runCase,u64,u32,str,bool,FOUNDER,STAKING,CORE,SystemProgram,spl,
  clock,data,bigAt,counters,coreSdk,createUmi,umiSdk,TransactionInstruction,PublicKey } from './runtime.mjs';
import { founderClaim,catchGlobal,settlement } from './client.mjs';

function initArgs(h,end) {
  return Buffer.concat([h.a.genesis.toBuffer(),Buffer.alloc(32,0xab),u64(end),h.ids.treasury.publicKey.toBuffer(),
    h.a.stakingVault.toBuffer(),u32(2),h.ids.deployer.publicKey.toBuffer(),h.ids.governor2.publicKey.toBuffer(),
    Buffer.from([2]),str('fixture://original-logo-collection'),bool(true)]);
}
function initAccounts(h,initializer=h.ids.deployer) {
  return [m(initializer.publicKey,true,true),m(FOUNDER),m(h.a.founderProgramData),m(h.a.collector,true),
    m(h.a.founderVault,true),m(SystemProgram.programId),m(h.ids.governor2.publicKey,false,true)];
}
function mintIx(h,owner,contribution,uri,proof) {
  return ix(FOUNDER,'mint_founder',[m(h.ids.deployer.publicKey,true,true),m(h.a.collector,true),m(owner),
    m(h.a.collection,true),m(h.a.record(owner),true),m(h.a.asset(owner),true),m(CORE),m(SystemProgram.programId)],
    Buffer.concat([u64(contribution),str(uri),u32(proof.length),...proof]));
}
export async function founderCases(h) {
  await runCase(h,'BOOTSTRAP-01-deployment-authority-and-prefunded-PDA',async()=>{
    const end=(await clock(h))-1;
    await rejects(h,'unauthorized-init',()=>send(h,'unauthorized-init',[
      ix(FOUNDER,'initialize',initAccounts(h,h.ids.outsider),initArgs(h,end))],[h.ids.outsider,h.ids.governor2]));
    await send(h,'initialize-staking',[ix(STAKING,'initialize',[m(h.ids.deployer.publicKey,true,true),m(STAKING),
      m(h.a.stakingProgramData),m(h.a.genesis),m(h.a.mint),m(h.a.stakeConfig,true),m(h.a.principal,true),
      m(h.a.stakingVault,true),m(h.a.epoch(0),true),m(spl.TOKEN_PROGRAM_ID),m(spl.ASSOCIATED_TOKEN_PROGRAM_ID),
      m(SystemProgram.programId)],u64(4))]);
    const expectedRent=await h.rpc.getMinimumBalanceForRentExemption(671);
    await send(h,'initialize-founder',[ix(FOUNDER,'initialize',initAccounts(h),initArgs(h,end))],[h.ids.governor2]);
    assert.equal(await h.rpc.getBalance(h.a.collector),expectedRent+h.prefund);
    assert.equal(bigAt(await data(h,h.a.collector),409),0n);
    await rejects(h,'repeat-init',()=>send(h,'repeat-init',[
      ix(FOUNDER,'initialize',initAccounts(h),initArgs(h,end))],[h.ids.governor2]));
    return {prefundedGross:h.prefund,fullSeparateRent:expectedRent,collectorBalance:expectedRent+h.prefund};
  });
  await runCase(h,'CORE-01-actual-collection-mint-proof-exact-seal',async()=>{
    await send(h,'create-core-collection',[ix(FOUNDER,'create_collection',[
      m(h.ids.deployer.publicKey,true,true),m(h.a.collector,true),m(h.a.collection,true),m(CORE),m(SystemProgram.programId),
      m(h.ids.governor2.publicKey,false,true)])],[h.ids.governor2]);
    const rows=[{owner:h.ids.alice.publicKey,weight:3,uri:'fixture://original-logo-founder-a'},
      {owner:h.ids.bob.publicKey,weight:7,uri:'fixture://original-logo-founder-b'}];
    const leaves=rows.map(row=>founderLeaf({collector:h.a.collector.toBase58(),genesis:h.a.genesis.toBase58(),
      campaignId:'ab'.repeat(32),wallet:row.owner.toBase58(),contribution:String(row.weight),
      metadataUri:row.uri,asset:h.a.asset(row.owner).toBase58()}));
    const root=parentHash(...leaves);
    const governed=[m(h.ids.deployer.publicKey,false,true),m(h.a.collector,true),m(h.ids.governor2.publicKey,false,true)];
    await send(h,'approve-root',[ix(FOUNDER,'approve_founding_root',governed,Buffer.concat([root,u64(10),u32(2)]))],[h.ids.governor2]);
    await rejects(h,'root-replacement',()=>send(h,'root-replacement',[
      ix(FOUNDER,'approve_founding_root',governed,Buffer.concat([root,u64(10),u32(2)]))],[h.ids.governor2]));
    await rejects(h,'wrong-mint-proof',()=>send(h,'wrong-mint-proof',[
      mintIx(h,rows[0].owner,4,rows[0].uri,[leaves[1]])]));
    await send(h,'mint-founder-alice',[mintIx(h,rows[0].owner,3,rows[0].uri,[leaves[1]])]);
    await rejects(h,'early-seal',()=>send(h,'early-seal',[ix(FOUNDER,'seal_founding',governed)],[h.ids.governor2]));
    await send(h,'mint-founder-bob',[mintIx(h,rows[1].owner,7,rows[1].uri,[leaves[0]])]);
    await send(h,'seal-founders',[ix(FOUNDER,'seal_founding',governed)],[h.ids.governor2]);
    assert.equal((await data(h,h.a.collector))[341],1);
    await rejects(h,'post-seal-extra-NFT',()=>send(h,'post-seal-extra-NFT',[
      mintIx(h,h.ids.carol.publicKey,1,'fixture://forbidden-new-founder',[leaves[0]])]));
    const umi=createUmi(h.url);const collection=await coreSdk.fetchCollection(umi,umiSdk.publicKey(h.a.collection.toBase58()));
    const asset=await coreSdk.fetchAsset(umi,umiSdk.publicKey(h.a.asset(rows[0].owner).toBase58()));
    assert.ok(collection.immutableMetadata);assert.ok(collection.addBlocker);
    assert.ok(asset.immutableMetadata);assert.ok(asset.addBlocker);
    assert.equal(asset.owner,rows[0].owner.toBase58());
    return {collection:h.a.collection.toBase58(),root:root.toString('hex'),weight:10,count:2,
      actualCorePlugins:['ImmutableMetadata','AddBlocker']};
  });
}

/** Actual official Core transfer, then entitlement transfer without an OMNI/stake prerequisite. */
export async function ownerTransferCases(h) {
  await runCase(h,'CORE-02-real-transfer-current-owner-and-NFT-debt',async()=>{
    const umi=createUmi(h.url);
    umi.use(umiSdk.keypairIdentity(umi.eddsa.createKeypairFromSecretKey(h.ids.alice.secretKey)));
    const builder=coreSdk.transferV1(umi,{asset:umiSdk.publicKey(h.a.asset(h.ids.alice.publicKey).toBase58()),
      collection:umiSdk.publicKey(h.a.collection.toBase58()),newOwner:umiSdk.publicKey(h.ids.carol.publicKey.toBase58())});
    const instructions=builder.getInstructions().map(i=>new TransactionInstruction({programId:new PublicKey(i.programId),
      keys:i.keys.map(k=>m(new PublicKey(k.pubkey),k.isWritable,k.isSigner)),data:Buffer.from(i.data)}));
    await send(h,'real-core-transfer-alice-to-carol',instructions,[h.ids.alice]);
    const asset=await coreSdk.fetchAsset(umi,umiSdk.publicKey(h.a.asset(h.ids.alice.publicKey).toBase58()));
    assert.equal(asset.owner,h.ids.carol.publicKey.toBase58());
    await rejects(h,'former-owner-claim',()=>founderClaim(h,h.ids.alice,h.ids.alice.publicKey));
    const index=await catchGlobal(h);
    await rejects(h,'counterfeit-entitlement-asset',()=>send(h,'counterfeit-entitlement-asset',[
      ix(FOUNDER,'claim_founder_rewards',[m(h.ids.carol.publicKey,true,true),...settlement(h,index),
        m(h.a.record(h.ids.alice.publicKey),true),m(h.a.asset(h.ids.bob.publicKey)),m(h.a.collection)])],[h.ids.carol]));
    const recordBefore=await data(h,h.a.record(h.ids.alice.publicKey));
    const balanceBefore=await h.rpc.getBalance(h.ids.carol.publicKey);
    await founderClaim(h,h.ids.carol,h.ids.alice.publicKey);
    const recordAfter=await data(h,h.a.record(h.ids.alice.publicKey));
    const paid=bigAt(recordAfter,112)-bigAt(recordBefore,112);
    assert.equal(paid,(await counters(h)).founders*3n/10n-bigAt(recordBefore,112));
    assert.equal(BigInt((await h.rpc.getBalance(h.ids.carol.publicKey))-balanceBefore),paid);assert.ok(paid>0n);
    const replayBefore=await h.rpc.getBalance(h.ids.carol.publicKey);
    await founderClaim(h,h.ids.carol,h.ids.alice.publicKey);
    assert.equal(await h.rpc.getBalance(h.ids.carol.publicKey),replayBefore);
    return {newOwner:asset.owner,paid:paid.toString(),priorDebt:bigAt(recordBefore,112).toString(),claimReplay:0,omniPrerequisite:false};
  });
}
