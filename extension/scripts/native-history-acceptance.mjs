// Test the native thread ID and account used by each turn with disposable homes.
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { mkdir, mkdtemp, realpath, rm, symlink, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { localService, syntheticAuth } from '../tests/fixtures/local-service.mjs';

const { JsonLines, RpcPeer, spawnExecutable, terminateExecutable } =
  createRequire(import.meta.url)('../dist/core.cjs');
const engine = process.env.MULTI_CODEX_TEST_ENGINE;
if (!engine) throw new Error('Set MULTI_CODEX_TEST_ENGINE to the native Codex executable.');
const root = await realpath(await mkdtemp(join(tmpdir(), 'multi-codex-native-history-')));
const fixture = await localService();
const active = new Set();

async function open(name, binary = engine) {
  const home = join(root, name);
  const history = process.argv.includes('--shared') ? join(root, 'shared') : home;
  await mkdir(home);
  await writeFile(join(home, 'auth.json'), JSON.stringify(syntheticAuth(`synthetic-account-${name}`)));
  await writeFile(join(home, 'config.toml'), 'cli_auth_credentials_store = "file"\n' + fixture.config);
  if (history !== home) {
    for (const directory of ['sessions', 'archived_sessions', 'thread-writer-locks']) {
      const shared = join(history, directory);
      await mkdir(shared, { recursive: true });
      await symlink(shared, join(home, directory), process.platform === 'win32' ? 'junction' : 'dir');
    }
  }
  const inherited = Object.fromEntries(Object.entries(process.env).filter(([key]) => !/^(CODEX_|OPENAI_)/i.test(key)));
  const child = spawnExecutable(binary, ['app-server', '--stdio', '--disable', 'plugins'], {
    cwd: root, env: { ...inherited, CODEX_HOME: home, CODEX_SQLITE_HOME: history },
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
  backend.rpc.close();
  await terminateExecutable(backend.child);
  active.delete(backend);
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
  const first = await open('a');
  const { thread } = await first.rpc.request('thread/start', { cwd: root, approvalPolicy: 'never', sandbox: 'read-only' });
  const threadId = thread.id;
  await turn(first, threadId, 'First turn belongs to account A.');
  const original = (await first.rpc.request('thread/read', { threadId, includeTurns: true })).thread;
  assert.equal(original.turns.length, 1);
  await close(first);

  const second = await open('b', process.env.MULTI_CODEX_TEST_PEER_ENGINE);
  const visible = await second.rpc.request('thread/list', { cwd: root });
  assert.ok(visible.data.some(row => row.id === threadId), 'The original native thread is missing from account B history.');
  const resumed = (await second.rpc.request('thread/resume', { threadId })).thread;
  assert.equal(resumed.id, threadId);
  assert.deepEqual(resumed.turns, original.turns);
  await turn(second, threadId, 'Second turn belongs to account B.');
  const continued = (await second.rpc.request('thread/read', { threadId, includeTurns: true })).thread;
  assert.equal(continued.turns.length, 2);
  assert.deepEqual(continued.turns.slice(0, 1), original.turns);
  assert.deepEqual(fixture.requests.filter(request => /responses(?:\?|$)/.test(request.path)).map(request => request.account),
    ['synthetic-account-a', 'synthetic-account-b']);
  console.log('Native history lists and resumes the original thread under account B.');
} finally {
  for (const backend of active) await close(backend);
  await fixture.close();
  await rm(root, { recursive: true, force: true, maxRetries: 8, retryDelay: 250 });
}
