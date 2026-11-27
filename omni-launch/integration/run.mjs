import { spawn } from 'node:child_process';
import { constants, createWriteStream } from 'node:fs';
import { access, mkdir, readFile, realpath, statfs, writeFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { homedir } from 'node:os';
import { finished as streamFinished } from 'node:stream/promises';
import path from 'node:path';
import net from 'node:net';
import { web3, sleep, sha, json } from './runtime.mjs';
import { CASE_IDS, execute } from './community-cases.mjs';

process.title = 'omni-community-linux-local-validator-qa';
if (process.platform !== 'linux') throw Error('Use the existing Linux tools through integration/run-wsl.sh; Windows validator execution is disabled');
if (process.argv.length !== 2) throw Error('No endpoint, key or network overrides are accepted');
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../..');
const manifest = JSON.parse(await readFile(path.join(root, 'docs/OMNI_COMMUNITY_CHAIN_REPAIR_BUILD_20261021.json'), 'utf8'));
const expected = manifest.artifacts;
for (const source of manifest.sources) {
  const bytes = await readFile(path.join(root, source.path), 'utf8');
  if (sha(bytes.replace(/\r\n/g, '\n')) !== source.sha256LfNormalized) throw Error(`Candidate source mismatch: ${source.path}`);
}
for (const entry of expected) {
  const bytes = await readFile(path.join(root, entry.path));
  if (sha(bytes) !== entry.sha256 || bytes.length !== entry.bytes) throw Error(`Candidate binary mismatch: ${entry.path}`);
}
const linuxHome = await realpath(homedir());
const exe = path.join(linuxHome, '.local/share/omnilore-tools/solana-release/bin/solana-test-validator');
await access(exe, constants.X_OK);
const endpoint = 'http://127.0.0.1:18979';
const runtimeParent = path.join(linuxHome, '.local/state/omnilore-qa/community-integration');
await mkdir(runtimeParent, { recursive: true, mode: 0o700 });
const nativeRuntimeParent = await realpath(runtimeParent);
const filesystem = await statfs(nativeRuntimeParent);
if (nativeRuntimeParent !== runtimeParent || filesystem.type !== 0xef53) {
  throw Error('The QA ledger must use the native Linux ext4 home filesystem, without a redirected runtime path');
}
const runtime = path.join(runtimeParent, new Date().toISOString().replace(/[-:.]/g, ''));
await mkdir(runtime, { recursive: false, mode: 0o700 });
for (const port of [18979, 18980, 18981, 18982]) {
  const server = net.createServer();
  await new Promise((resolve, reject) => server.once('error', reject).listen(port, '127.0.0.1', resolve));
  await new Promise(resolve => server.close(resolve));
}
const report = { startedAt: new Date().toISOString(), scope: 'controlled-fresh-local-validator-only', endpoint,
  publicNetwork: false, productionEconomics: false, runtime, artifacts: expected,
  executionPlatform: { os: process.platform, node: process.version, nodePid: process.pid,
    validatorExecutable: exe, ledgerFilesystemType: filesystem.type, ledgerFilesystem: 'native-linux-ext4' },
  cases: CASE_IDS.map(id => ({ id, status: 'NOT_RUN' })), receipts: [] };
const stdout = createWriteStream(path.join(runtime, 'validator.stdout.log'));
const stderr = createWriteStream(path.join(runtime, 'validator.stderr.log'));
let logError;
const logsFinished = Promise.all([streamFinished(stdout), streamFinished(stderr)]).catch(error => { logError = error; });
const args = ['--quiet', '--ledger', path.join(runtime, 'ledger'), '--bind-address', '127.0.0.1',
  '--rpc-port', '18979', '--faucet-port', '18981', '--gossip-port', '18982', '--dynamic-port-range', '19200-19230',
  '--faucet-sol', '1000', '--limit-ledger-size', '100000', '--rpc-pubsub-worker-threads', '1',
  '--rpc-pubsub-notification-threads', '1',
  ...expected.flatMap(entry => ['--bpf-program', entry.programId, path.join(root, entry.path)])];
const child = spawn(exe, args, { cwd: root, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'],
  env: { ...process.env, RAYON_NUM_THREADS: '2', SOLANA_RAYON_THREADS: '2', RUST_LOG: 'warn' } });
child.stdout.pipe(stdout); child.stderr.pipe(stderr);
report.validatorPid = child.pid;
let exited, spawnError, closed = false;
const terminationAttempts = [];
let interrupted = false;
const interrupt = () => { interrupted = true; child.kill(); };
process.once('SIGINT', interrupt); process.once('SIGTERM', interrupt);
const finished = new Promise(resolve => {
  child.once('error', error => { spawnError = error; });
  child.once('exit', (code, signal) => { exited = { code, signal }; });
  child.once('close', () => { closed = true; resolve(); });
});
try {
  const deadline = Date.now() + 60000;
  while (!report.readyAt) {
    if (spawnError) throw spawnError;
    if (exited) throw Error(`Owned validator exited before readiness: ${JSON.stringify(exited)}`);
    if (Date.now() > deadline) throw Error('Fresh local-validator startup deadline exceeded');
    try {
      const response = await fetch(endpoint, { method: 'POST', headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'getHealth' }), signal: AbortSignal.timeout(1500) });
      if ((await response.json()).result === 'ok') report.readyAt = new Date().toISOString();
    } catch {}
    if (!report.readyAt) await sleep(300);
  }
  const h = { rpc: new web3.Connection(endpoint, 'confirmed'), report,
    program: new web3.PublicKey('Fg6PaFpoGXkYsidMpWxTWqkZ7FEfcYkgMQHGj8YQhYkJ') };
  report.localGenesisHash = await h.rpc.getGenesisHash();
  await execute(h);
  report.result = 'PASS';
} catch (error) {
  report.result = 'FAIL'; report.error = error.stack; process.exitCode = 1;
} finally {
  if (!exited && !spawnError) {
    terminationAttempts.push('SIGTERM'); child.kill('SIGTERM');
    await Promise.race([finished, sleep(10000)]);
    if (!exited) {
      terminationAttempts.push('SIGKILL'); child.kill('SIGKILL');
      await Promise.race([finished, sleep(2000)]);
    }
  }
  if (!closed) await Promise.race([finished, sleep(2000)]);
  report.validatorExit = exited ?? { error: spawnError?.message ?? 'Owned process exit not observed within bounded shutdown window' };
  if (interrupted || !exited && !spawnError || !closed) { report.result = 'FAIL'; process.exitCode = 1; }
  report.interrupted = interrupted;
  report.terminationAttempts = terminationAttempts;
  report.validatorStdioClosed = closed;
  process.removeListener('SIGINT', interrupt); process.removeListener('SIGTERM', interrupt);
  stdout.end(); stderr.end();
  await logsFinished;
  report.logFlushComplete = !logError;
  if (logError) { report.shutdownError = logError.message; report.result = 'FAIL'; process.exitCode = 1; }
  report.finishedAt = new Date().toISOString();
  await writeFile(path.join(runtime, 'report.json'), json(report) + '\n');
  const summary = json({ result: report.result, runtime, cases: report.cases.map(({ id, status }) => ({ id, status })),
    validatorExit: report.validatorExit, logFlushComplete: report.logFlushComplete, error: report.error });
  await new Promise((resolve, reject) => process.stdout.write(summary + '\n', error => error ? reject(error) : resolve()));
}
// This standalone CLI owns its RPC sockets. Exit only after child shutdown and durable reports/logs,
// so web3's reconnect timers cannot keep a completed run alive after the validator is stopped.
process.exit(process.exitCode ?? 0);
