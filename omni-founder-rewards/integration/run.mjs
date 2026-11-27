import fs from 'node:fs/promises';
import { createWriteStream } from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import { spawn } from 'node:child_process';
import { finished } from 'node:stream/promises';
import { root,sha,web3,FOUNDER,STAKING,CORE,sleep } from './runtime.mjs';
import { prepareFixtures } from './fixtures.mjs';
import { founderCases,ownerTransferCases } from './founder-cases.mjs';
import { revenueCases } from './revenue-cases.mjs';
import { stakingCases } from './staking-cases.mjs';

process.title='omni-founder-staking-local-validator-integration';
const options={};
for(let i=2;i<process.argv.length;i+=2) {
  if(!/^--(?:validator|founder-sbf|staking-sbf|core-sbf|out)$/.test(process.argv[i])||!process.argv[i+1])throw Error('Unknown or missing option');
  options[process.argv[i].slice(2)]=path.resolve(process.argv[i+1]);
}
for(const field of ['validator','founder-sbf','staking-sbf','core-sbf'])if(!options[field])throw Error(`--${field} required; missing Core never skips acceptance`);
const runId=new Date().toISOString().replace(/[-:.]/g,'');
const output=options.out??path.join(root,'.runtime/founder-staking-integration',runId);
await fs.mkdir(output,{recursive:true});
const privateDir=await fs.mkdtemp(path.join(os.tmpdir(),'omni-founder-validator-'));
const startedAt=new Date().toISOString();
const h={...(await prepareFixtures(privateDir)),cases:[],receipts:[]};
const port=Number(process.env.OMNI_VALIDATOR_RPC_PORT??18899);
h.url=`http://127.0.0.1:${port}`;h.rpc=new web3.Connection(h.url,{commitment:'confirmed',confirmTransactionInitialTimeout:30_000});
const binaries={};
for(const [label,option] of [['founder','founder-sbf'],['stakingShortFixture','staking-sbf'],['officialCoreInput','core-sbf']]) {
  const bytes=await fs.readFile(options[option]);binaries[label]={sha256:sha(bytes).toString('hex'),bytes:bytes.length};
}
const manifest={version:1,runId,startedAt,network:'local-validator-only',rpc:h.url,
  fixture:{controlledGenesis:true,controlledClassicMint:true,tokenDecimals:6,noMintAuthority:true,
    epochSeconds:4,productionStakingArtifact:false,privateUserWalletAccess:false,prefundedCollectorLamports:h.prefund},
  programs:{founder:FOUNDER.toBase58(),staking:STAKING.toBase58(),core:CORE.toBase58()},
  artifacts:binaries,publicFixtureIdentities:Object.fromEntries(Object.entries(h.ids).map(([label,k])=>[label,k.publicKey.toBase58()])),
  coreProvenance:'Caller-supplied official Core SBF; CI must independently read-only dump/check Devnet identity and retain hash evidence.'};
await fs.writeFile(path.join(output,'manifest.json'),JSON.stringify(manifest,null,2));
const stdout=createWriteStream(path.join(output,'validator.stdout.log'));
const stderr=createWriteStream(path.join(output,'validator.stderr.log'));
const args=['--reset','--quiet','--ledger',path.join(privateDir,'ledger'),'--rpc-port',String(port),
  '--faucet-port',String(port+2),'--gossip-port',String(port+3),'--bind-address','127.0.0.1'];
for(const [id,option] of [[FOUNDER,'founder-sbf'],[STAKING,'staking-sbf'],[CORE,'core-sbf']])
  args.push('--upgradeable-program',id.toBase58(),options[option],h.ids.deployer.publicKey.toBase58());
for(const [key,file] of h.files)args.push('--account',key,file);
let validator;let failure;let validatorExitCode=null;
const deadline=setTimeout(()=>{failure??=new Error('Bounded integration deadline exceeded (10minutes)');validator?.kill();},600_000);
try {
  validator=spawn(options.validator,args,{stdio:['ignore','pipe','pipe'],windowsHide:true});
  validator.stdout.pipe(stdout);validator.stderr.pipe(stderr);
  validator.on('exit',code=>{validatorExitCode=code;});
  validator.on('error',error=>{failure=error;validatorExitCode=-1;});
  let ready=false;
  for(let attempt=0;attempt<120;attempt++) {
    if(validatorExitCode!==null)throw failure??Error(`Validator exited before ready: ${validatorExitCode}`);
    try {if((await h.rpc.getVersion())&&await h.rpc.getSlot('confirmed')>0){ready=true;break;}}catch{}
    await sleep(500);
  }
  if(!ready)throw Error('Validator readiness deadline exceeded');
  manifest.genesisHash=await h.rpc.getGenesisHash();manifest.validatorVersion=await h.rpc.getVersion();
  await founderCases(h);await revenueCases(h);await ownerTransferCases(h);await stakingCases(h);
}catch(error){failure=error;}
finally {
  clearTimeout(deadline);
  if(validator?.pid&&validator.exitCode===null&&validator.signalCode===null){
    const stopped=new Promise(resolve=>validator.once('exit',()=>resolve(true)));
    validator.kill('SIGTERM');
    if(!await Promise.race([stopped,sleep(5000).then(()=>false)])){
      validator.kill('SIGKILL');await Promise.race([stopped,sleep(5000)]);
    }
  }
  const validatorStopped=!validator?.pid||validator.exitCode!==null||validator.signalCode!==null;
  if(!validatorStopped)failure??=new Error('Owned validator shutdown could not be observed');
  stdout.end();stderr.end();
  await Promise.all([finished(stdout),finished(stderr)]);
  const result={version:1,runId,network:'local-validator-only',rpc:h.url,startedAt,finishedAt:new Date().toISOString(),
    result:failure?'FAIL':'PASS',fixture:manifest.fixture,genesisHash:manifest.genesisHash??null,
    programs:manifest.programs,artifacts:binaries,cases:h.cases,transactions:h.receipts,
    failure:failure?{message:failure.message,stack:failure.stack}:null,validatorExitCode,
    validatorSignal:validator?.signalCode??null,validatorStopped};
  await fs.writeFile(path.join(output,'manifest.json'),JSON.stringify(manifest,null,2));
  await fs.writeFile(path.join(output,'result.json'),JSON.stringify(result,null,2));
  process.exitCode=failure?1:0;
  // Flush the CLI summary after reports/logs; Web3 reconnect timers are not ongoing work.
  process.stdout.write(`${JSON.stringify({result:result.result,output,cases:h.cases.map(c=>({id:c.id,status:c.status})),failure:failure?.message})}\n`,()=>process.exit(process.exitCode));
}
