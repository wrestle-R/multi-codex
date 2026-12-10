// Test the native thread ID and account used by each turn with disposable homes.
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { access, mkdir, mkdtemp, readFile, realpath, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { execFile } from 'node:child_process';
import { once } from 'node:events';
import { setTimeout as delay } from 'node:timers/promises';
import { promisify } from 'node:util';
import { localService, syntheticAuth } from '../tests/fixtures/local-service.mjs';

const { JsonLines, RpcPeer, spawnExecutable, terminateExecutable } =
  createRequire(import.meta.url)('../dist/core.cjs');
const engine = process.env.MULTI_CODEX_TEST_ENGINE;
if (!engine) throw new Error('Set MULTI_CODEX_TEST_ENGINE to the native Codex executable.');
const root = await realpath(await mkdtemp(join(tmpdir(), 'multi-codex-native-history-')));
const fixture = await localService();
const active = new Set();
const runner = process.env.MULTI_CODEX_TEST_HISTORY_FIXTURE;
const data = join(root, 'managed');
const catalog = join(data, 'native-history');
const workspace = join(root, 'workspace');
const ids = { a: '019abb40-5d00-7000-8000-000000000001', b: '019abb40-5d00-7000-8000-000000000002' };
const profileHome = account => join(data, 'profiles', ids[account], 'codex-home');
const run = promisify(execFile);

function environment(name, history = profileHome(name)) {
  const inherited = Object.fromEntries(Object.entries(process.env).filter(([key]) => !/^(CODEX_|OPENAI_)/i.test(key)));
  return { ...inherited, CODEX_HOME: profileHome(name), CODEX_SQLITE_HOME: history };
}

async function open(name, binary = engine, history = profileHome(name)) {
  const child = spawnExecutable(binary, ['app-server', '--stdio', '--disable', 'plugins'], {
    cwd: workspace, env: environment(name, history),
  });
  child.stderr.resume();
  const lines = new JsonLines(child.stdout, child.stdin);
  const rpc = new RpcPeer(lines);
  const backend = { child, lines, rpc };
  active.add(backend);
  await rpc.request('initialize', {
    clientInfo: { name: 'multi_codex_native_history', version: '1' },
    capabilities: { experimentalApi: true },
  });
  lines.send({ method: 'initialized' });
  return backend;
}

async function close(backend) {
  const { child, rpc } = backend;
  rpc.close();
  if (child.exitCode === null && child.signalCode === null) {
    const exited = once(child, 'exit');
    child.stdin.end();
    await Promise.race([exited, delay(3000, undefined, { ref: false })]);
  }
  await terminateExecutable(child);
  active.delete(backend);
}

async function enableHistory() {
  const deadline = Date.now() + 10_000;
  for (;;) {
    try {
      await run(runner, [root], { timeout: 45_000 });
      return;
    } catch (error) {
      // An engine child can exit immediately after its owner. Keep the
      // production running-client guard in place while waiting for it.
      if (!error.stderr?.includes('Close all managed Codex') || Date.now() >= deadline) throw error;
      await delay(200);
    }
  }
}

async function turn({ rpc, lines }, threadId, text) {
  let listener;
  let timer;
  try {
    const completion = new Promise((resolve, reject) => {
      timer = setTimeout(() => reject(new Error('Native turn did not complete')), 30_000);
      listener = message => {
        if (message.method === 'turn/completed' && message.params.threadId === threadId)
          resolve(message.params.turn);
      };
      lines.on('message', listener);
    });
    const [, result] = await Promise.all([rpc.request('turn/start', {
      threadId, input: [{ type: 'text', text }],
    }), completion]);
    assert.equal(result.status, 'completed');
  } finally {
    clearTimeout(timer);
    lines.off('message', listener);
  }
}

try {
  const timestamp = '2026-11-24T01:02:03Z';
  await mkdir(workspace);
  for (const name of Object.keys(ids)) {
    const home = profileHome(name);
    await mkdir(home, { recursive: true });
    await writeFile(join(home, 'auth.json'), JSON.stringify(syntheticAuth(`synthetic-account-${name}`)));
    await writeFile(join(home, 'config.toml'), 'cli_auth_credentials_store = "file"\n' + fixture.config);
  }
  await writeFile(join(data, 'profiles.json'), JSON.stringify(Object.entries(ids).map(([name, id]) => ({
    id, name, authMode: 'chatgpt', createdAt: timestamp, updatedAt: timestamp,
  }))));
  if (!runner && !process.argv.includes('--isolated-baseline'))
    throw new Error('Set MULTI_CODEX_TEST_HISTORY_FIXTURE to the production setup fixture.');

  const first = await open('a');
  const { thread } = await first.rpc.request('thread/start', { cwd: workspace, approvalPolicy: 'never', sandbox: 'read-only' });
  const threadId = thread.id;
  await turn(first, threadId, 'First turn belongs to account A.');
  const original = (await first.rpc.request('thread/read', { threadId, includeTurns: true })).thread;
  assert.equal(original.turns.length, 1);
  await close(first);

  if (runner) {
    await enableHistory();
    await enableHistory();
    await assert.rejects(access(join(catalog, 'auth.json')), { code: 'ENOENT' });
    assert.equal(JSON.parse(await readFile(join(profileHome('a'), 'auth.json'))).tokens.account_id, 'synthetic-account-a');
    assert.equal(JSON.parse(await readFile(join(profileHome('b'), 'auth.json'))).tokens.account_id, 'synthetic-account-b');
  }

  const second = await open('b', process.env.MULTI_CODEX_TEST_PEER_ENGINE, runner ? catalog : undefined);
  const visible = await second.rpc.request('thread/list', { cwd: workspace });
  assert.ok(visible.data.some(row => row.id === threadId), 'The original native thread is missing from account B history.');
  const resumed = (await second.rpc.request('thread/resume', { threadId })).thread;
  assert.equal(resumed.id, threadId);
  assert.deepEqual(resumed.turns, original.turns);
  await turn(second, threadId, 'Second turn belongs to account B.');
  const contender = await open('a', engine, catalog);
  await assert.rejects(
    contender.rpc.request('thread/resume', { threadId }),
    /active writer|already.*writ/i,
  );
  await close(contender);
  const continued = (await second.rpc.request('thread/read', { threadId, includeTurns: true })).thread;
  assert.equal(continued.turns.length, 2);
  assert.deepEqual(continued.turns.slice(0, 1), original.turns);
  await close(second);

  const resumedByCli = await run(engine, [
    'exec', 'resume', '--json', '--skip-git-repo-check', '--disable', 'plugins',
    threadId, 'Third turn resumes the same thread from the CLI.',
  ], { cwd: workspace, env: environment('a', catalog), timeout: 30_000 });
  const events = resumedByCli.stdout.trim().split('\n').map(line => JSON.parse(line));
  assert.equal(events.find(event => event.type === 'thread.started')?.thread_id, threadId);
  assert.ok(events.some(event => event.type === 'turn.completed'));

  const lifecycle = await open('a', engine, catalog);
  const fromCli = (await lifecycle.rpc.request('thread/read', { threadId, includeTurns: true })).thread;
  assert.equal(fromCli.turns.length, 3);
  await lifecycle.rpc.request('thread/name/set', { threadId, name: 'Shared continuation fixture' });
  await lifecycle.rpc.request('thread/archive', { threadId });
  await close(lifecycle);

  const archivePeer = await open('b', process.env.MULTI_CODEX_TEST_PEER_ENGINE, catalog);
  const archived = await archivePeer.rpc.request('thread/list', { cwd: workspace, archived: true });
  assert.ok(archived.data.some(row => row.id === threadId && row.name === 'Shared continuation fixture'));
  const current = await archivePeer.rpc.request('thread/list', { cwd: workspace, archived: false });
  assert.ok(current.data.every(row => row.id !== threadId));
  await archivePeer.rpc.request('thread/unarchive', { threadId });
  await close(archivePeer);
  const finalWriter = await open('a', engine, catalog);
  const finalThread = (await finalWriter.rpc.request('thread/read', { threadId, includeTurns: true })).thread;
  assert.equal(finalThread.turns.length, 3);
  await close(finalWriter);
  await rm(profileHome('a'), { recursive: true, force: true });
  const remainingAccount = await open('b', process.env.MULTI_CODEX_TEST_PEER_ENGINE, catalog);
  const afterRemoval = (await remainingAccount.rpc.request('thread/read', { threadId, includeTurns: true })).thread;
  assert.deepEqual(afterRemoval.turns, finalThread.turns);

  assert.deepEqual(fixture.requests.filter(request => /responses(?:\?|$)/.test(request.path)).map(request => request.account),
    ['synthetic-account-a', 'synthetic-account-b', 'synthetic-account-a']);
  console.log('Native history lists and resumes the original thread under account B.');
} finally {
  for (const backend of active) await close(backend);
  await fixture.close();
  await rm(root, { recursive: true, force: true, maxRetries: 8, retryDelay: 250 });
}
