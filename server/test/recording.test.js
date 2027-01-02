// What is recorded, and that recording never gets in the way of a check. The
// database is a stand-in here; supabase/tests/ uses a real one.
const { test, before, after } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const http = require('http');
const os = require('os');
const path = require('path');
const { randomUUID } = require('crypto');
const { createRecorder, deviceOf, visitOf } = require('../recorder.js');
const { serverWith, sleep, vaultFor, writeWrapper } = require('./helpers.js');

const TMP = fs.mkdtempSync(path.join(os.tmpdir(), 'aegis-recording-test-'));
let cli;
before(() => {
  cli = writeWrapper(TMP);
});
after(() => fs.rmSync(TMP, { recursive: true, force: true }));

const KEY = 'test-service-key';
const USER = '11111111-1111-4111-8111-111111111111';
const PHONE = 'Mozilla/5.0 (iPhone; CPU iPhone OS 19_0 like Mac OS X) Mobile/15E148';

/** A database that answers as `mode` says and remembers what it was sent. */
async function withDatabase(mode, fn) {
  const calls = [];
  const server = http.createServer(async (req, res) => {
    let text = '';
    for await (const chunk of req) text += chunk;
    calls.push({ method: req.method, url: req.url, headers: req.headers, row: text ? JSON.parse(text) : null });
    if (mode === 'silent') return;
    if (mode === 'failing') return res.writeHead(500).end();
    if (req.url === '/auth/v1/user') {
      const good = req.headers.authorization === 'Bearer good-token';
      return res.writeHead(good ? 200 : 401).end(JSON.stringify(good ? { id: USER } : {}));
    }
    res.writeHead(req.method === 'POST' ? 201 : 204).end();
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const url = `http://127.0.0.1:${server.address().port}`;
  if (mode === 'down') server.close();
  try {
    await fn(url, calls);
  } finally {
    server.closeAllConnections();
    server.close();
  }
}

async function withRecording({ mode = 'ok', enabled = 'true', key = KEY, ...options }, fn) {
  await withDatabase(mode, async (url, calls) => {
    const env = { RECORDING_ENABLED: enabled, SUPABASE_URL: url, SUPABASE_SECRET_KEY: key };
    await serverWith(cli)({ timeoutMs: 6000, ...options, env }, async (server) => {
      const check = async (ip, scenario, body = {}, headers = {}, network = 'testnet') => {
        const res = await fetch(`${server.base}/api/check`, {
          method: 'POST',
          headers: { 'content-type': 'application/json', 'x-forwarded-for': ip, ...headers },
          body: JSON.stringify({ vault: vaultFor(scenario), network, recording_notice: true, ...body }),
        });
        return { http: res.status, ...(await res.json()) };
      };
      const visit = (row, headers = {}) =>
        fetch(`${server.base}/api/visit`, {
          method: 'POST',
          headers: { 'content-type': 'text/plain', 'user-agent': PHONE, ...headers },
          body: typeof row === 'string' ? row : JSON.stringify(row),
        });
      const rows = (table, method = 'POST') => calls.filter((call) => call.method === method && call.url.startsWith(`/rest/v1/${table}`)).map((call) => call.row);
      const until = async (fn2) => {
        for (const deadline = performance.now() + 8000; performance.now() < deadline; await sleep(30)) if (fn2()) return;
        throw new Error(`not recorded: ${JSON.stringify(calls.map((call) => [call.method, call.url]))}`);
      };
      await fn({ ...server, calls, check, visit, rows, until });
    });
  });
}

// --- Off ------------------------------------------------------------------------

for (const [how, options] of [
  ['RECORDING_ENABLED is not set', { enabled: '' }],
  ['RECORDING_ENABLED=false', { enabled: 'false' }],
  ['RECORDING_ENABLED=1, which is not "true"', { enabled: '1' }],
  ['the key is missing', { key: '' }],
]) {
  test(`${how}: nothing is sent to the database, and the web is told so`, async () => {
    await withRecording(options, async ({ base, calls, check, finished, visit }) => {
      assert.deepEqual(await (await fetch(`${base}/api/recording`)).json(), { enabled: false });
      const job = await check('198.51.100.1', 'COMPLETE', { session: randomUUID() }, { authorization: 'Bearer good-token' });
      assert.equal((await finished(job.jobId)).status, 'complete');
      assert.equal((await visit({ id: randomUUID(), session: randomUUID(), path: '/' })).status, 204);
      await sleep(300);
      assert.deepEqual(calls, []);
    });
  });
}

test('a request from a page that showed no notice is not recorded', async () => {
  await withRecording({}, async ({ calls, check, finished }) => {
    for (const recording_notice of [undefined, false, 'true', 1]) {
      const job = await check('198.51.100.1', 'COMPLETE', { recording_notice });
      assert.equal((await finished(job.jobId)).status, 'complete');
    }
    await sleep(300);
    assert.deepEqual(calls, []);
  });
});

// --- Checks ---------------------------------------------------------------------

test('a check is stored when it starts and completed when it ends', async () => {
  await withRecording({}, async ({ calls, check, finished, rows, until }) => {
    const session = randomUUID();
    const job = await check('198.51.100.1', 'COMPLETE', { session }, { authorization: 'Bearer good-token' });
    const { result } = await finished(job.jobId);
    await until(() => rows('checks', 'PATCH').length === 1);
    const [started] = rows('checks');
    assert.deepEqual([started.id, started.network, started.vault], [job.jobId, 'testnet', vaultFor('COMPLETE')]);
    const [request] = rows('check_requests');
    assert.deepEqual([request.check_id, request.joined, request.user_id, request.session_id], [job.jobId, false, USER, session]);
    const [ended] = rows('checks', 'PATCH');
    assert.deepEqual([ended.outcome, ended.error_kind, ended.tool_version], ['completed', null, '0.0.0-fake']);
    assert.ok(ended.duration_ms >= 0 && ended.started_at <= ended.finished_at);
    assert.equal(Object.keys(ended.statuses).length, 11);
    assert.deepEqual(ended.report.result, result);
    // No address of the visitor and no token, anywhere.
    const rest = JSON.stringify(calls.filter((call) => call.url.startsWith('/rest/')).map((call) => [call.row, call.headers]));
    assert.doesNotMatch(rest, /198\.51\.100|good-token/);
    for (const call of calls.filter(({ url }) => url.startsWith('/rest/'))) assert.equal(call.headers.apikey, KEY);
  });
});

test('people who join are stored as requests of the same run, and an invalid token as nobody', async () => {
  await withRecording({}, async ({ check, finished, rows, until }) => {
    const first = await check('198.51.100.1', 'SLOW');
    await check('198.51.100.2', 'SLOW', {}, { authorization: 'Bearer forged' });
    await finished(first.jobId);
    await until(() => rows('checks', 'PATCH').length === 1);
    assert.equal(rows('checks').length, 1);
    assert.deepEqual(rows('check_requests').map((row) => [row.check_id, row.joined, row.user_id]), [[first.jobId, false, null], [first.jobId, true, null]]);
  });
});

test('a run started without a notice is stored from the first person who saw one', async () => {
  await withRecording({}, async ({ check, finished, rows, until }) => {
    const first = await check('198.51.100.1', 'SLOW', { recording_notice: undefined });
    await check('198.51.100.2', 'SLOW');
    await finished(first.jobId);
    await until(() => rows('checks', 'PATCH').length === 1);
    assert.deepEqual(rows('check_requests').map((row) => row.joined), [true]);
  });
});

for (const [scenario, outcome, kind] of [
  ['HANG', 'timeout', 'timeout'], ['DIES', 'failed', 'bad_output'], ['RPCDOWN', 'failed', 'network_unavailable'], ['UNSUPPORTED', 'not_supported', 'vault_not_supported'],
]) {
  test(`a run that ends as ${kind} is stored as ${outcome}`, async () => {
    await withRecording({ timeoutMs: 1500 }, async ({ check, finished, rows, until }) => {
      const job = await check('198.51.100.1', scenario);
      assert.equal((await finished(job.jobId)).error_kind, kind);
      await until(() => rows('checks', 'PATCH').length === 1);
      const [ended] = rows('checks', 'PATCH');
      assert.deepEqual([ended.outcome, ended.error_kind, ended.statuses], [outcome, kind, null]);
    });
  });
}

test('requests that are turned away are stored with the reason and without the vault', async () => {
  await withRecording({ timeoutMs: 15000 }, async ({ check, rows, until }) => {
    await check('198.51.100.1', 'HANG');
    assert.equal((await check('198.51.100.1', 'HANGB')).http, 429);
    for (let i = 2; i <= 6; i += 1) await check(`198.51.100.${i}`, `HANG${'ABCDEFG'[i]}`);
    assert.equal((await check('198.51.100.9', 'HANGH')).error_kind, 'queue_full');
    await until(() => rows('check_requests').filter((row) => row.refused).length === 2);
    const refused = rows('check_requests').filter((row) => row.refused);
    assert.deepEqual(refused.map((row) => [row.refused, row.check_id, row.vault]), [['already_running', undefined, undefined], ['queue_full', undefined, undefined]]);
  });
});

test('an input that is refused as a wrong address or a secret is not recorded', async () => {
  await withRecording({}, async ({ calls, check }) => {
    assert.equal((await check('198.51.100.1', 'COMPLETE', { vault: 'hello' })).http, 400);
    assert.equal((await check('198.51.100.1', 'COMPLETE', { vault: `S${'A'.repeat(55)}` })).error_kind, 'secret_refused');
    await sleep(300);
    assert.deepEqual(calls, []);
  });
});

// --- A database in trouble --------------------------------------------------------

for (const mode of ['down', 'silent', 'failing']) {
  test(`checks go on as usual while the database is ${mode}`, async () => {
    await withRecording({ mode }, async ({ check, finished, visit }) => {
      for (const scenario of ['COMPLETE', 'RPCDOWN', 'COMPLETE']) {
        const asked = performance.now();
        const job = await check('198.51.100.1', scenario, { session: randomUUID() }, { authorization: 'Bearer good-token' });
        assert.ok(performance.now() - asked < 1000, 'the answer does not wait for the database');
        assert.equal(job.http, 202);
        assert.equal((await finished(job.jobId)).status, scenario === 'COMPLETE' ? 'complete' : 'error');
        assert.equal((await visit({ id: randomUUID(), session: randomUUID(), path: '/' })).status, 204);
      }
      // Two identical requests still share a run.
      const first = await check('198.51.100.2', 'SLOW');
      assert.equal((await check('198.51.100.3', 'SLOW')).jobId, first.jobId);
    });
  });
}

test('writes that pile up are dropped, not kept without end', async () => {
  await withDatabase('silent', async (url) => {
    const lines = [];
    const recorder = createRecorder({ env: { RECORDING_ENABLED: 'true', SUPABASE_URL: url, SUPABASE_SECRET_KEY: KEY }, log: (line) => lines.push(line) });
    for (let i = 0; i < 2000; i += 1) recorder.visited({ id: randomUUID() });
    assert.equal(lines.length, 1, 'one line, not one per write');
    assert.match(lines[0], /too many writes are waiting/);
    assert.ok(!lines[0].includes(KEY));
  });
});

// --- Visits -----------------------------------------------------------------------

test('a page view is stored without the user agent, and updated by its next report', async () => {
  await withRecording({}, async ({ calls, visit, rows, until }) => {
    const row = { id: randomUUID(), session: randomUUID(), path: '/docs/limits', referrer: 'example.org' };
    await visit(row, { 'cf-ipcountry': 'ID' });
    await visit({ ...row, active_ms: 4200.4 }, { 'cf-ipcountry': 'ID' });
    await until(() => rows('visits').length === 2);
    assert.deepEqual(rows('visits')[1], {
      id: row.id, session_id: row.session, path: '/docs/limits', active_ms: 4200, device: 'phone', country: 'ID', referrer: 'example.org',
    });
    assert.doesNotMatch(JSON.stringify(calls.map((call) => [call.row, call.headers])), /iPhone/);
  });
});

test('Do Not Track and Global Privacy Control: no visit, and no tab on a check', async () => {
  await withRecording({}, async ({ calls, check, finished, visit, rows, until }) => {
    const row = { id: randomUUID(), session: randomUUID(), path: '/' };
    await visit(row, { dnt: '1' });
    await visit(row, { 'sec-gpc': '1' });
    await sleep(200);
    assert.deepEqual(calls, []);
    const job = await check('198.51.100.1', 'COMPLETE', { session: randomUUID() }, { 'sec-gpc': '1' });
    await finished(job.jobId);
    await until(() => rows('check_requests').length === 1);
    assert.equal(rows('check_requests')[0].session_id, null);
  });
});

test('a page view that is not one is refused', () => {
  const good = { id: randomUUID(), session: randomUUID(), path: '/' };
  const headers = { 'user-agent': PHONE };
  assert.ok(visitOf(JSON.stringify(good), headers));
  for (const change of [
    { id: 'x' }, { session: undefined }, { path: '/?code=secret' }, { path: '/a#b' }, { path: 'https://x.test/' }, { path: '/admin' }, { path: '/admin/users' },
    { path: '/auth/callback' }, { path: `/${'a'.repeat(100)}` }, { path: '/<script>' },
  ]) assert.equal(visitOf(JSON.stringify({ ...good, ...change }), headers), null, JSON.stringify(change));
  assert.equal(visitOf('not json', headers), null);
  assert.equal(visitOf('null', headers), null);
  assert.equal(visitOf(JSON.stringify(good), {}), null);
  assert.equal(visitOf(JSON.stringify(good), { 'user-agent': 'Googlebot/2.1' }), null);
  assert.equal(visitOf(JSON.stringify({ ...good, referrer: 'x.test/path?q=1' }), headers).referrer, null);
  assert.equal(visitOf(JSON.stringify({ ...good, active_ms: -5 }), headers).active_ms, 0);
  for (const country of ['XX', 'T1', 'id', '<b>']) assert.equal(visitOf(JSON.stringify(good), { ...headers, 'cf-ipcountry': country }).country, null);
});

test('the kind of device', () => {
  assert.equal(deviceOf(PHONE), 'phone');
  assert.equal(deviceOf('Mozilla/5.0 (Linux; Android 16; Pixel 10) Chrome/140 Mobile Safari/537.36'), 'phone');
  assert.equal(deviceOf('Mozilla/5.0 (Linux; Android 16; SM-X910) Chrome/140 Safari/537.36'), 'tablet');
  assert.equal(deviceOf('Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/140 Safari/537.36'), 'desktop');
  assert.equal(deviceOf(undefined), null);
});

test('page views have a limit per address', async () => {
  await withRecording({}, async ({ visit }) => {
    const send = () => visit({ id: randomUUID(), session: randomUUID(), path: '/' }, { 'x-forwarded-for': '198.51.100.7' });
    const answers = await Promise.all(Array.from({ length: 65 }, send));
    assert.equal(answers.filter((res) => res.status === 429).length, 5);
  });
});
