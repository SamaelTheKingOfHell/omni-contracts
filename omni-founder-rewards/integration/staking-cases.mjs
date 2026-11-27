import assert from 'node:assert/strict';
import { runCase,config,clock,data,bigAt,weightAt,send,SystemProgram,rejects } from './runtime.mjs';
import { catchGlobal,catchPosition,finalizeClosed,waitClock,runtimeEpoch,changeStake,directStake,stakingClaim } from './client.mjs';

export async function stakingCases(h) {
  await runCase(h,'STAKING-01-real-SPL-deposit-late-entry-and-time-weight',async()=>{
    await catchGlobal(h);const c=await config(h);const target=(await runtimeEpoch(h))+1;
    await waitClock(h,c.origin+target*c.duration);const index=await catchGlobal(h);
    await directStake(h,h.ids.alice,1_000_000,index);h.weightEpoch=index;
    const principalAfterA=await h.rpc.getTokenAccountBalance(h.a.principal);
    assert.equal(principalAfterA.value.amount,'1000000');
    const aStart=Number((await data(h,h.a.position(h.ids.alice.publicKey))).readBigInt64LE(88));
    await waitClock(h,Math.max(aStart+1,c.origin+index*c.duration+2));
    await directStake(h,h.ids.bob,1_000_000,index);
    const bStart=Number((await data(h,h.a.position(h.ids.bob.publicKey))).readBigInt64LE(88));
    await waitClock(h,c.origin+(index+1)*c.duration+1);
    await catchGlobal(h);await catchPosition(h,h.ids.alice);await catchPosition(h,h.ids.bob);await finalizeClosed(h);
    const e=await data(h,h.a.epoch(index));
    const ar=await data(h,h.a.receipt(h.ids.alice.publicKey,index));
    const br=await data(h,h.a.receipt(h.ids.bob.publicKey,index));
    const aw=weightAt(ar,112),bw=weightAt(br,112),total=weightAt(e,64);
    const end=BigInt(c.origin+(index+1)*c.duration);
    assert.equal(aw,1_000_000n*(end-BigInt(aStart)));assert.equal(bw,1_000_000n*(end-BigInt(bStart)));
    assert.equal(aw+bw,total);assert.ok(bw<aw);assert.equal(e[96],1);
    h.epochBudget=bigAt(e,80);h.aliceWeight=aw;h.bobWeight=bw;h.totalWeight=total;
    return {epoch:index,aliceStart:aStart,bobStart:bStart,aliceWeight:aw.toString(),bobWeight:bw.toString(),
      totalWeight:total.toString(),budget:h.epochBudget.toString(),lateFullEpochAward:false};
  });
  await runCase(h,'STAKING-02-unstake-retains-historical-claim-and-replay-rejects',async()=>{
    await changeStake(h,h.ids.alice,1_000_000,false);
    assert.equal(bigAt(await data(h,h.a.position(h.ids.alice.publicKey)),72),0n);
    assert.equal((await h.rpc.getTokenAccountBalance(h.a.token(h.ids.alice.publicKey))).value.amount,'1000000000');
    const before=await h.rpc.getBalance(h.ids.alice.publicKey);
    await stakingClaim(h,h.ids.alice,h.weightEpoch);
    const expected=h.epochBudget*h.aliceWeight/h.totalWeight;
    assert.equal(BigInt((await h.rpc.getBalance(h.ids.alice.publicKey))-before),expected);
    assert.ok(expected>0n);
    const replayBefore=await h.rpc.getBalance(h.ids.alice.publicKey);
    await rejects(h,'replayed-staking-claim',()=>stakingClaim(h,h.ids.alice,h.weightEpoch));
    assert.equal(await h.rpc.getBalance(h.ids.alice.publicKey),replayBefore);
    const bBefore=await h.rpc.getBalance(h.ids.bob.publicKey);
    await stakingClaim(h,h.ids.bob,h.weightEpoch);
    const bobExpected=h.epochBudget*h.bobWeight/h.totalWeight;
    assert.equal(BigInt((await h.rpc.getBalance(h.ids.bob.publicKey))-bBefore),bobExpected);
    await changeStake(h,h.ids.bob,1_000_000,false);
    assert.equal((await h.rpc.getTokenAccountBalance(h.a.principal)).value.amount,'0');
    return {aliceHistoricalPayout:expected.toString(),bobPayout:bobExpected.toString(),principalFullyRestored:true};
  });
  await runCase(h,'STAKING-03-zero-staker-budget-rolls-once-with-prior-obligations-protected',async()=>{
    await catchGlobal(h);await finalizeClosed(h);const c=await config(h);
    assert.equal(c.total,0n);assert.ok(c.accounted>=0n);
    const first=await data(h,h.a.epoch(h.zeroBudgetEpoch));assert.equal(weightAt(first,64),0n);
    assert.equal(first[96],1);assert.equal(bigAt(first,80),0n);
    assert.equal(c.recorded,c.accounted+c.claimed);
    const rent=await h.rpc.getMinimumBalanceForRentExemption(41);
    assert.ok(BigInt(await h.rpc.getBalance(h.a.stakingVault))-BigInt(rent)>=c.accounted);
    return {totalRecorded:c.recorded.toString(),remainingObligations:c.accounted.toString(),claimed:c.claimed.toString(),
      zeroWeightEpoch:h.zeroBudgetEpoch,realBudgetBeforeRollover:h.zeroBudgetInitial.toString(),
      zeroWeightEpochFinalized:true,zeroEpochBudgetAfterRollover:'0'};
  });
}
