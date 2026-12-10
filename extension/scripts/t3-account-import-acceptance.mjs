// Real T3 backend test. All settings, auth and projects are disposable.
import assert from 'node:assert/strict';
import { createServer } from 'node:net';
import { spawn, execFile } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { once } from 'node:events';
import { mkdir, mkdtemp, readFile, readdir, rm, writeFile, realpath } from 'node:fs/promises';
import { setTimeout as delay } from 'node:timers/promises';
import { promisify } from 'node:util';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { localService, syntheticAuth } from '../tests/fixtures/local-service.mjs';

const t3 = process.env.MULTI_CODEX_TEST_T3;
const engine = process.env.MULTI_CODEX_TEST_ENGINE;
const setup = process.env.MULTI_CODEX_TEST_HISTORY_FIXTURE;
const helper = process.env.MULTI_CODEX_TEST_ACCOUNT_HELPER;
if (!t3 || !engine || !setup || !helper) {
  throw new Error('Set MULTI_CODEX_TEST_T3, MULTI_CODEX_TEST_ENGINE, MULTI_CODEX_TEST_HISTORY_FIXTURE and MULTI_CODEX_TEST_ACCOUNT_HELPER.');
}
const entry = process.env.MULTI_CODEX_TEST_T3_ENTRY;
const t3Args = entry ? [entry] : [];
const root = await realpath(await mkdtemp(join(tmpdir(), 'multi-codex-real-t3-')));
const home = join(root, 't3');
const workspace = join(root, 'project');
const managed = join(root, 'managed');
const fixture = await localService();
const exec = promisify(execFile);
const ids = { a: '019abb40-5d00-7000-8000-000000000001', b: '019abb40-5d00-7000-8000-000000000002' };
const accountHome = id => join(managed, 'profiles', id, 'codex-home');
const isolatedEnv = Object.fromEntries(Object.entries(process.env).filter(([key]) =>
  !/^(T3CODE_|CODEX_|OPENAI_|ELECTRON_RUN_AS_NODE$|NODE_OPTIONS$|GH_TOKEN$|GITHUB_TOKEN$|ACTIONS_|TAURI_SIGNING_)/i.test(key)));
Object.assign(isolatedEnv, { HOME: join(root, 'home'), XDG_DATA_HOME: join(root, 'data'), XDG_CONFIG_HOME: join(root, 'config') });
if (process.platform === 'win32') isolatedEnv.USERPROFILE = isolatedEnv.HOME;
const t3Env = { ...isolatedEnv, ...(entry ? { ELECTRON_RUN_AS_NODE: '1' } : {}) };
let server, serverDiagnostic = '';
function cli(...args) {
  return exec(t3, [...t3Args, ...args, '--base-dir', home], { env: t3Env, cwd: workspace, timeout: 45_000 });
}
async function startT3() {
  serverDiagnostic = '';
  const probe = createServer().listen(0, '127.0.0.1');
  await once(probe, 'listening');
  const port = String(probe.address().port);
  await new Promise(resolve => probe.close(resolve));
  server = spawn(t3, [...t3Args, 'serve', '--mode', 'desktop', '--base-dir', home, '--host', '127.0.0.1', '--port', port],
    { env: t3Env, cwd: workspace, stdio: ['ignore', 'pipe', 'pipe'] });
  for (const out of [server.stdout, server.stderr]) out.on('data', data => {
    serverDiagnostic = (serverDiagnostic + String(data)).slice(-10000);
  });
  // Packaged Electron can take longer to launch and migrate a fresh database on Intel runners.
  const deadline = Date.now() + 45_000;
  while (Date.now() < deadline) {
    if (server.exitCode !== null || server.signalCode !== null) throw new Error(serverDiagnostic);
    const state = await readFile(join(home, 'userdata/server-runtime.json'), 'utf8').then(JSON.parse).catch(() => null);
    if (state?.pid === server.pid) {
      return state;
    }
    await delay(150);
  }
  throw new Error('T3 server did not start: ' + serverDiagnostic);
}
async function stopT3() {
  if (server && server.exitCode === null && server.signalCode === null) {
    const stopped = once(server, 'exit');
    server.kill();
    await stopped;
  }
}
async function nativeRollouts(home) {
  return (await readdir(join(home, 'sessions'), { recursive: true }))
    .filter(path => path.endsWith('.jsonl'));
}
async function switchProvider(state, threadId, instanceId) {
  const pairing = await cli('auth', 'pairing', 'create', '--json');
  const { credential } = JSON.parse(pairing.stdout);
  assert.ok(credential, 'Pairing code is available in the disposable server');
  const session = await fetch(state.origin + '/api/auth/browser-session', {
    method: 'POST', headers: { 'Content-Type': 'application/json', Origin: state.origin },
    body: JSON.stringify({ credential }),
  });
  assert.ok(session.ok, `T3 browser session returned ${session.status}`);
  const cookie = session.headers.get('set-cookie')?.split(';')[0];
  assert.ok(cookie, 'T3 browser session returned a fixture cookie');
  const response = await fetch(state.origin + '/api/auth/websocket-ticket', {
    method: 'POST', headers: { Cookie: cookie, Origin: state.origin },
  });
  assert.ok(response.ok, `T3 WebSocket ticket returned ${response.status}`);
  const { ticket } = await response.json();
  const url = new URL(state.origin.replace('http:', 'ws:') + '/ws');
  url.searchParams.set('orchestrationProtocol', '2');
  url.searchParams.set('wsTicket', ticket);
  const socket = new WebSocket(url);
  try {
    await new Promise((resolve, reject) => {
      socket.addEventListener('open', resolve, { once: true });
      socket.addEventListener('error', () => reject(new Error('Could not open fixture T3 WebSocket')), { once: true });
    });
    await Promise.race([new Promise((resolve, reject) => {
      socket.addEventListener('message', event => {
        const packets = JSON.parse(event.data);
        for (const packet of Array.isArray(packets) ? packets : [packets]) {
          if (packet._tag === 'Exit' && packet.requestId === '1') {
            if (packet.exit._tag === 'Success') resolve();
            else reject(new Error(JSON.stringify(packet.exit)));
          } else if (packet._tag === 'Defect') reject(new Error(JSON.stringify(packet)));
        }
      });
      socket.send(JSON.stringify({ _tag: 'Request', id: '1', tag: 'orchestration.dispatchCommand', headers: [],
        payload: { type: 'thread.model-selection.set', commandId: randomUUID(), threadId,
          modelSelection: { instanceId, model: 'gpt-6.2-sol' } },
      }));
    }), delay(10000, undefined, { ref: false }).then(() => { throw new Error('T3 model switch timed out'); })]);
  } finally { socket.close(); }
}
try {
  await mkdir(workspace);
  await exec('git', ['init', '-q'], { cwd: workspace, env: isolatedEnv });
  await mkdir(isolatedEnv.HOME);
  await mkdir(join(home, 'userdata'), { recursive: true });
  const timestamp = new Date().toISOString();
  for (const [label, id] of Object.entries(ids)) {
    const path = accountHome(id);
    await mkdir(path, { recursive: true });
    await writeFile(join(path, 'auth.json'), JSON.stringify(syntheticAuth(`synthetic-account-${label}`)), {mode:0o600});
    await writeFile(join(path, 'config.toml'), 'cli_auth_credentials_store = "file"\n' + fixture.config);
  }
  await writeFile(join(managed, 'profiles.json'), JSON.stringify(Object.entries(ids).map(([name, id]) => ({
    id, name, authMode: 'chatgpt', createdAt: timestamp, updatedAt: timestamp,
  }))));
  const settingsPath = join(home, 'userdata/settings.json');
  await writeFile(settingsPath, JSON.stringify({ providerInstances: {
    'fixture-a': { driver: 'codex', displayName: 'Fixture A', enabled: true,
      config: { setupMode: 'existing', binaryPath: engine, homePath: accountHome(ids.a) } },
  }}));
  await startT3();
  await cli('project', 'add', workspace);
  const first = await cli('thread', 'start', workspace, 'First T3 fixture turn.', '--provider', 'fixture-a', '--model', 'gpt-6.2-sol', '--wait', '--json');
  const firstTurn = JSON.parse(first.stdout);
  assert.equal(firstTurn.status, 'completed');
  const paths = await nativeRollouts(accountHome(ids.a));
  assert.equal(paths.length, 1);
  const previousRollout = await readFile(join(accountHome(ids.a), 'sessions', paths[0]), 'utf8');
  await stopT3();
  const importArgs = [root, engine, helper];
  await exec(setup, importArgs, { env: isolatedEnv, timeout: 45_000 });
  const importedSettings = await readFile(settingsPath, 'utf8');
  await exec(setup, importArgs, { env: isolatedEnv, timeout: 45_000 });
  assert.equal(await readFile(settingsPath, 'utf8'), importedSettings);
  const settings = JSON.parse(importedSettings).providerInstances;
  const secondProviderId = `multi-codex-${ids.b}`;
  assert.equal(settings['fixture-a'].config.homePath, settings[secondProviderId].config.homePath);
  assert.deepEqual(Object.keys(settings).sort(), ['fixture-a', secondProviderId]);
  const state = await startT3();
  await switchProvider(state, firstTurn.threadId, secondProviderId);
  const next = JSON.parse((await cli('thread', 'send', firstTurn.threadId, 'Continue in the same T3 thread.', '--wait', '--json')).stdout);
  assert.equal(next.threadId, firstTurn.threadId);
  assert.equal(next.status, 'completed');
  const history = join(managed, 'native-history');
  assert.deepEqual(await nativeRollouts(history), paths);
  const continued = await readFile(join(history, 'sessions', paths[0]), 'utf8');
  assert.ok(continued.startsWith(previousRollout));
  assert.ok(continued.includes('Continue in the same T3 thread.'));
  assert.deepEqual(fixture.requests.filter(request => /responses(?:\?|$)/.test(request.path)).map(request => request.account),
    ['synthetic-account-a', 'synthetic-account-b']);
  console.log('T3 kept the original native thread after import and completed the next turn under account B.');
} catch (error) {
  console.error(error.message, error.stdout, error.stderr);
  console.error('T3 diagnostic:', serverDiagnostic.split('T3 Code server is ready.')[0].split('\n').slice(-9).join('\n'));
  process.exitCode = 1;
} finally {
  await stopT3();
  await fixture.close();
  await rm(root, { recursive: true, force: true, maxRetries: 12, retryDelay: 250 });
}
