import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, openSync, readFileSync, writeFileSync, closeSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import os from 'node:os';
import net from 'node:net';
import { setTimeout as pause } from 'node:timers/promises';
import { runSuite } from './suite.mjs';

process.title = 'omnilore-treasury-reserve-local-validator';
const require = createRequire(import.meta.url);
const { Connection, Keypair } = require('@solana/web3.js');
const root = process.cwd();
const options = new Map();
for (let index = 2; index < process.argv.length; index++) {
  const option = process.argv[index];
  if (option === '--short-ledger') continue;
  if (!['--validator', '--sbf'].includes(option) || !process.argv[index + 1] || process.argv[index + 1].startsWith('--')) {
    throw Error('Only --validator <executable>, --sbf <artifact> and --short-ledger are supported');
  }
  if (options.has(option)) throw Error('Duplicate runner option: ' + option);
  options.set(option, path.resolve(process.argv[++index]));
}
const runId = new Date().toISOString().replace(/[-:.]/g, '');
const output = path.join(root, '.runtime/treasury-integration', runId);
mkdirSync(output, { recursive: true });
const payer = Keypair.generate();
writeFileSync(path.join(output, 'payer.json'), JSON.stringify([...payer.secretKey]));
const binary = options.get('--sbf') ?? path.join(root, '.runtime/treasury-sbf/omni_treasury_reserve.so');
const executable = options.get('--validator') ?? path.join(root, '.runtime/tools/agave-4.3.2/solana-release/bin/solana-test-validator.exe');
if (!existsSync(binary) || !existsSync(executable)) throw Error('Native validator and SBF are required');
const stdout = openSync(path.join(output, 'validator.stdout.log'), 'a');
const stderr = openSync(path.join(output, 'validator.stderr.log'), 'a');
const ledger = process.argv.includes('--short-ledger')
  ? path.join(os.tmpdir(), 'omni-treasury-' + runId) : path.join(output, 'ledger');
const args = ['--ledger', ledger, '--bind-address', '127.0.0.1',
  '--rpc-port', '18999', '--faucet-port', '19001', '--gossip-port', '19002',
  '--dynamic-port-range', '19010-19040', '--limit-blockstore-size', '100000',
  '--rpc-pubsub-worker-threads', '1', '--mint', payer.publicKey.toBase58(),
  '--bpf-program', 'A1cB1hrn7bVkisuFq3ZmrTvz8oa7UvXr9oj7UWMtEcaU', binary, '--quiet'];
const summary = { runId, network: 'isolated-local-validator', rpc: 'http://127.0.0.1:18999',
  sbfSha256: createHash('sha256').update(readFileSync(binary)).digest('hex'),
  program: 'A1cB1hrn7bVkisuFq3ZmrTvz8oa7UvXr9oj7UWMtEcaU', args,
  cases: [], startedAt: new Date().toISOString() };
let child;
try {
  for (const port of [18999, 19000, 19001]) {
    const probe = net.createServer();
    await new Promise((resolve, reject) => probe.once('error', reject).listen(port, '127.0.0.1', resolve));
    await new Promise(resolve => probe.close(resolve));
  }
  child = spawn(executable, args, { cwd: root, windowsHide: true,
    env: { ...process.env, RAYON_NUM_THREADS: '2', SOLANA_RAYON_THREADS: '2' },
    stdio: ['ignore', stdout, stderr] });
  summary.validatorPid = child.pid;
  let spawnError;
  child.once('error', error => { spawnError = error; });
  const connection = new Connection(summary.rpc, { commitment: 'confirmed',
    disableRetryOnRateLimit: true, fetch: (url, options) => fetch(url, {
      ...options, signal: AbortSignal.timeout(2000) }) });
  const deadline = Date.now() + 45000;
  while (Date.now() < deadline) {
    if (spawnError) throw spawnError;
    if (child.exitCode !== null) throw Error(`Native validator exited with code ${child.exitCode}`);
    try { summary.version = await connection.getVersion(); break; }
    catch { await pause(1000); }
  }
  if (!summary.version) throw Error('Native validator RPC unavailable after bounded 45-second startup');
  summary.genesisHash = await connection.getGenesisHash();
  summary.payerBalance = await connection.getBalance(payer.publicKey);
  console.log('LOCAL_VALIDATOR_READY', JSON.stringify({ output, version: summary.version, balance: summary.payerBalance }));
  await runSuite(connection, payer, summary);
} catch (error) {
  summary.failure = String(error);
  console.error(summary.failure);
  process.exitCode = 1;
} finally {
  if (child && child.exitCode === null && child.signalCode === null && child.pid) {
    const stopped = new Promise(resolve => child.once('exit', () => resolve(true)));
    child.kill('SIGTERM');
    if (!await Promise.race([stopped, pause(5000).then(() => false)])) {
      child.kill('SIGKILL');
      await Promise.race([stopped, pause(5000)]);
    }
  }
  summary.stoppedAt = new Date().toISOString();
  summary.validatorExitCode = child?.exitCode;
  summary.validatorSignal = child?.signalCode;
  summary.validatorStopped = !child?.pid || child.exitCode !== null || child.signalCode !== null;
  if (!summary.validatorStopped) {
    summary.failure ??= 'Owned validator shutdown could not be observed';
    process.exitCode = 1;
  }
  closeSync(stdout); closeSync(stderr);
  writeFileSync(path.join(output, 'result.json'), JSON.stringify(summary, null, 2) + '\n');
  // All owned resources and the durable report are closed before ending this CLI.
  // Web3's reconnecting subscription can otherwise keep a finished run alive indefinitely.
  process.stdout.write(`RESULT_DIRECTORY ${output}\n`, () => process.exit(process.exitCode ?? 0));
}
