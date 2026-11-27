import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { createWriteStream } from 'node:fs';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import net from 'node:net';

process.title = 'omnilore-treasury-owned-local-validator';
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../..');
const exe = path.join(root, '.runtime/tools/agave-4.3.2/solana-release/bin/solana-test-validator.exe');
const artifact = path.join(root, '.runtime/treasury-sbf/omni_treasury_reserve.so');
const programId = 'A1cB1hrn7bVkisuFq3ZmrTvz8oa7UvXr9oj7UWMtEcaU';
const rpcPort = 18999;
const endpoint = `http://127.0.0.1:${rpcPort}`;
const stamp = new Date().toISOString().replace(/[-:.]/g, '');
const runtime = path.join(root, '.runtime/treasury-local', stamp);
await mkdir(runtime, { recursive: true });
for (const port of [rpcPort, rpcPort + 1, 19001, 19002]) {
  const probe = net.createServer();
  await new Promise((resolve, reject) => probe.once('error', reject).listen(port, '127.0.0.1', resolve));
  await new Promise(resolve => probe.close(resolve));
}
const binary = await readFile(artifact);
const report = { startedAt: new Date().toISOString(), scope: 'isolated-native-local-validator', endpoint, programId,
  artifact: { path: artifact, bytes: binary.length, sha256: createHash('sha256').update(binary).digest('hex') },
  runtime, checks: [], outcomes: {}, publicNetwork: false };
const args = ['--quiet', '--ledger', path.join(runtime, 'ledger'), '--bind-address', '127.0.0.1',
  '--rpc-port', String(rpcPort), '--gossip-port', '19002', '--dynamic-port-range', '19100-19130',
  '--faucet-port', '19001', '--faucet-sol', '1000', '--limit-ledger-size', '100000',
  '--rpc-pubsub-worker-threads', '1', '--rpc-pubsub-notification-threads', '1',
  '--bpf-program', programId, artifact];
const stdout = createWriteStream(path.join(runtime, 'validator.stdout.log'));
const stderr = createWriteStream(path.join(runtime, 'validator.stderr.log'));
const child = spawn(exe, args, { cwd: root, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'],
  env: { ...process.env, RAYON_NUM_THREADS: '2', SOLANA_RAYON_THREADS: '2', RUST_LOG: 'warn' } });
child.stdout.pipe(stdout); child.stderr.pipe(stderr);
report.validatorPid = child.pid;
let exitRecord;
let spawnFailure;
const finished = new Promise(resolve => {
  child.once('error', error => { spawnFailure = error; resolve(); });
  child.once('exit', (code, signal) => { exitRecord = { code, signal }; resolve(); });
});
const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
try {
  const deadline = Date.now() + 60000;
  while (Date.now() < deadline) {
    if (spawnFailure) throw spawnFailure;
    if (exitRecord) throw new Error(`Owned validator exited before readiness: ${JSON.stringify(exitRecord)}`);
    try {
      const response = await fetch(endpoint, { method: 'POST', headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'getHealth' }), signal: AbortSignal.timeout(1500) });
      const value = await response.json();
      if (value.result === 'ok') { report.readyAt = new Date().toISOString(); break; }
    } catch {}
    await sleep(500);
  }
  assert.ok(report.readyAt, 'Local validator readiness deadline exceeded');
  if (process.argv.includes('--startup-only')) report.outcomes.startup = 'pass';
  else {
    const { executeCases } = await import('./cases.mjs');
    await executeCases({ endpoint, root, runtime, report, programId });
  }
  report.result = 'pass';
} catch (error) {
  report.result = 'failed'; report.error = error?.stack || String(error); process.exitCode = 1;
} finally {
  if (!exitRecord && !spawnFailure) {
    child.kill();
    await Promise.race([finished, sleep(10000)]);
  }
  report.validatorExit = exitRecord || { error: spawnFailure?.message || 'Shutdown not observed within10s' };
  report.finishedAt = new Date().toISOString();
  stdout.end(); stderr.end();
  await writeFile(path.join(runtime, 'report.json'), JSON.stringify(report, null, 2) + '\n');
  await writeFile(path.join(root, '.runtime/treasury-local/latest-run.json'), JSON.stringify({ runtime, result: report.result }, null, 2) + '\n');
  console.log(JSON.stringify({ result: report.result, runtime, error: report.error, outcomes: report.outcomes, validatorExit: report.validatorExit }, null, 2));
}
