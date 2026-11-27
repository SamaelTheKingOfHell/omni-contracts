import assert from 'node:assert/strict';
import { ix,meta as m,send,rejects,runCase,SystemProgram,FOUNDER,u64,counters,config,data,bigAt } from './runtime.mjs';
import { catchGlobal,settlement,settle,founderClaim } from './client.mjs';

export async function revenueCases(h) {
  await runCase(h,'REVENUE-01-prefund-and-repeated-native-receipts',async()=>{
    await settle(h);let c=await counters(h);
    h.zeroBudgetEpoch=(await config(h)).global;
    h.zeroBudgetInitial=bigAt(await data(h,h.a.epoch(h.zeroBudgetEpoch)),80);
    assert.ok(h.zeroBudgetInitial>0n);
    assert.equal(c.gross,BigInt(h.prefund));assert.equal(c.founders,c.gross/10n);
    for(const amount of [1,9,13,17,99]) {
      await send(h,`new-receipt-${amount}`,[SystemProgram.transfer({fromPubkey:h.ids.deployer.publicKey,toPubkey:h.a.collector,lamports:amount})]);
      await settle(h);c=await counters(h);
      assert.equal(c.founders,c.gross/10n);assert.equal(c.founders+c.staking+c.treasury,c.gross);
    }
    const before=await counters(h);await settle(h);assert.deepEqual(await counters(h),before);
    const staking=await config(h);assert.equal(staking.recorded,c.staking);
    return {gross:c.gross.toString(),founders:c.founders.toString(),staking:c.staking.toString(),treasury:c.treasury.toString()};
  });
  await runCase(h,'REVENUE-02-failed-staking-CPI-rolls-back-every-allocation',async()=>{
    const index=await catchGlobal(h);
    await send(h,'pending-before-failed-CPI',[SystemProgram.transfer({fromPubkey:h.ids.deployer.publicKey,toPubkey:h.a.collector,lamports:10000})]);
    const keys=[h.a.collector,h.a.founderVault,h.ids.treasury.publicKey,h.a.stakingVault];
    const before=await Promise.all(keys.map(k=>h.rpc.getBalance(k)));const old=await counters(h);
    await rejects(h,'bad-staking-epoch',()=>send(h,'bad-staking-epoch',[
      ix(FOUNDER,'settle_revenue',settlement(h,index,h.a.record(h.ids.alice.publicKey)))]));
    assert.deepEqual(await Promise.all(keys.map(k=>h.rpc.getBalance(k))),before);
    assert.deepEqual(await counters(h),old);await settle(h);
    return {rollbackAccounts:keys.map(k=>k.toBase58()),preservedPendingGross:10000};
  });
  await runCase(h,'REVENUE-03-threshold-prospective-policy-preserves-old-debt',async()=>{
    await founderClaim(h,h.ids.alice,h.ids.alice.publicKey);
    const previousClaim=bigAt(await data(h,h.a.record(h.ids.alice.publicKey)),112);
    assert.ok(previousClaim>0n);
    await send(h,'pending-before-policy',[SystemProgram.transfer({fromPubkey:h.ids.deployer.publicKey,toPubkey:h.a.collector,lamports:9000})]);
    let index=await catchGlobal(h);const before=await counters(h);
    await rejects(h,'single-governor-policy',()=>send(h,'single-governor-policy',[
      ix(FOUNDER,'change_revenue_policy',[m(h.ids.deployer.publicKey,false,true),...settlement(h,index)],
        Buffer.concat([u64(2),Buffer.from([0x94,0x11])]))]));
    assert.deepEqual(await counters(h),before);
    index=await catchGlobal(h);
    await send(h,'approved-prospective-policy',[ix(FOUNDER,'change_revenue_policy',[
      m(h.ids.deployer.publicKey,false,true),...settlement(h,index),m(h.ids.governor2.publicKey,false,true)],
      Buffer.concat([u64(2),Buffer.from([0x94,0x11])]))],[h.ids.governor2]);
    const changed=await counters(h);
    assert.equal(changed.version,2n);assert.equal(changed.bps,4500);assert.equal(changed.gross,before.gross+9000n);
    assert.equal(changed.founders,changed.gross/10n);
    assert.equal(bigAt(await data(h,h.a.record(h.ids.alice.publicKey)),112),previousClaim);
    await send(h,'receipt-under-new-policy',[SystemProgram.transfer({fromPubkey:h.ids.deployer.publicKey,toPubkey:h.a.collector,lamports:10000})]);
    await settle(h);const after=await counters(h);
    assert.equal(after.founders-changed.founders,1000n);assert.equal(after.staking-changed.staking,4500n);
    assert.equal(after.treasury-changed.treasury,4500n);
    return {oldReceiptsSettledAtOldVersion:true,preservedPriorNFTDebt:previousClaim.toString(),newVersion:2,
      founderPercent:10,stakingGrossPercent:45,treasuryGrossPercent:45};
  });
}
