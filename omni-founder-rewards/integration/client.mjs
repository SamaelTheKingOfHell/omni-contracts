import { meta as m,ix,send,pda,u64,FOUNDER,STAKING,SystemProgram,spl,config,clock,data,bigAt,sleep } from './runtime.mjs';

export function settlement(h,index,badEpoch=null) {
  return [m(h.a.collector,true),m(h.a.founderVault,true),m(h.ids.treasury.publicKey,true),m(h.a.stakingVault,true),
    m(h.a.stakeConfig,true),m(badEpoch??h.a.epoch(index),true),m(STAKING)];
}
export async function waitClock(h,target) {
  const deadline=Date.now()+30_000;
  while(await clock(h)<target) {if(Date.now()>deadline)throw Error('Local runtime Clock did not advance');await sleep(100);}
}
export async function runtimeEpoch(h) {const c=await config(h);return Math.floor(((await clock(h))-c.origin)/c.duration);}
export async function prepareEpoch(h,index) {
  await send(h,`prepare-epoch-${index}`,[ix(STAKING,'prepare_epoch',[m(h.ids.deployer.publicKey,true,true),
    m(h.a.stakeConfig),m(h.a.epoch(index),true),m(SystemProgram.programId)],u64(index))]);
}
export async function catchGlobal(h) {
  for(let i=0;i<32;i++) {
    const c=await config(h);if(c.global===await runtimeEpoch(h)){await prepareEpoch(h,c.global);return c.global;}
    await send(h,`checkpoint-global-${c.global}`,[ix(STAKING,'checkpoint_global',[
      m(h.ids.deployer.publicKey,true,true),m(h.a.stakeConfig,true),m(h.a.epoch(c.global),true),m(SystemProgram.programId)])]);
  }
  throw Error('Bounded global checkpoint limit exceeded');
}
export async function catchPosition(h,owner) {
  const position=h.a.position(owner.publicKey);
  for(let i=0;i<32;i++) {
    const d=await data(h,position),index=Number(bigAt(d,80));
    if(index===await runtimeEpoch(h))return;
    await send(h,`checkpoint-position-${owner.publicKey}-${index}`,[ix(STAKING,'checkpoint_position',[
      m(h.ids.deployer.publicKey,true,true),m(h.a.stakeConfig),m(position,true),
      m(h.a.receipt(owner.publicKey,index),true),m(SystemProgram.programId)])]);
  }
  throw Error('Bounded position checkpoint limit exceeded');
}
export async function finalizeClosed(h) {
  for(let i=0;i<32;i++) {
    const c=await config(h);if(c.nextFinalize>=c.global)return;
    await send(h,`finalize-epoch-${c.nextFinalize}`,[ix(STAKING,'finalize_epoch',[
      m(h.ids.deployer.publicKey,true,true),m(h.a.stakeConfig,true),m(h.a.epoch(c.nextFinalize),true),
      m(h.a.epoch(c.nextFinalize+1),true),m(SystemProgram.programId)])]);
  }
  throw Error('Bounded finalization limit exceeded');
}
export async function settle(h) {
  for(let attempt=0;attempt<5;attempt++) {
    const index=await catchGlobal(h);
    try {await send(h,'settle-revenue',[ix(FOUNDER,'settle_revenue',settlement(h,index))]);return;}
    catch(error){if(!error.chain||!(error.logs??[]).some(l=>/CatchUp|ConstraintSeeds/.test(l)))throw error;}
  }
  throw Error('Repeated settlement epoch-boundary race');
}
export async function changeStake(h,owner,amount,deposit) {
  for(let attempt=0;attempt<5;attempt++) {
    const index=await catchGlobal(h);
    if(await h.rpc.getAccountInfo(h.a.position(owner.publicKey)))await catchPosition(h,owner);
    try {
      await send(h,deposit?'stake':'unstake',[ix(STAKING,deposit?'stake':'unstake',[
        m(owner.publicKey,true,true),m(h.a.stakeConfig,true),m(h.a.mint),m(h.a.token(owner.publicKey),true),
        m(h.a.principal,true),m(h.a.position(owner.publicKey),true),m(h.a.epoch(index),true),
        m(h.a.receipt(owner.publicKey,index),true),m(spl.TOKEN_PROGRAM_ID),m(spl.ASSOCIATED_TOKEN_PROGRAM_ID),
        m(SystemProgram.programId)],u64(amount))],[owner]);return index;
    }catch(error){if(!error.chain||!(error.logs??[]).some(l=>/CatchUp|ConstraintSeeds/.test(l)))throw error;}
  }
  throw Error('Repeated stake epoch-boundary race');
}
/** One already-prepared epoch transaction for controlled runtime-boundary measurements. */
export async function directStake(h,owner,amount,index) {
  await send(h,'direct-stake',[ix(STAKING,'stake',[
    m(owner.publicKey,true,true),m(h.a.stakeConfig,true),m(h.a.mint),m(h.a.token(owner.publicKey),true),
    m(h.a.principal,true),m(h.a.position(owner.publicKey),true),m(h.a.epoch(index),true),
    m(h.a.receipt(owner.publicKey,index),true),m(spl.TOKEN_PROGRAM_ID),m(spl.ASSOCIATED_TOKEN_PROGRAM_ID),
    m(SystemProgram.programId)],u64(amount))],[owner]);
}
export async function founderClaim(h,owner,original) {
  const index=await catchGlobal(h);
  return send(h,'claim-founder',[ix(FOUNDER,'claim_founder_rewards',[m(owner.publicKey,true,true),
    ...settlement(h,index),m(h.a.record(original),true),m(h.a.asset(original)),m(h.a.collection)])],[owner]);
}
export async function stakingClaim(h,owner,index) {
  return send(h,'claim-staking',[ix(STAKING,'claim_rewards',[m(owner.publicKey,true,true),m(h.a.stakeConfig,true),
    m(h.a.position(owner.publicKey)),m(h.a.epoch(index),true),m(h.a.receipt(owner.publicKey,index),true),m(h.a.stakingVault,true)])],[owner]);
}
