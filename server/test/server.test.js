// Server tests with Node's built-in runner (`npm test` in server/). The CLI is
// replaced by test/fake-cli.js through CLI_BINARY_PATH, so nothing here reaches
// a network or uses a test account.
const { test, before, after } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn } = require('child_process');

// A wrapper the server can start directly: a .cmd on Windows, a shell script
// elsewhere. Written to a temporary folder so no executable bit is needed in git.
function writeWrapper(dir) {
  const fake = path.join(__dirname, 'fake-cli.js');
  if (process.platform === 'win32') {
    const file = path.join(dir, 'fake-cli.cmd');
    fs.writeFileSync(file, `@"${process.execPath}" "${fake}" %*\r\n`);
    return file;
  }
  const file = path.join(dir, 'fake-cli.sh');
  fs.writeFileSync(file, `#!/bin/sh\nexec "${process.execPath}" "${fake}" "$@"\n`, { mode: 0o755 });
  return file;
}

const TMP = fs.mkdtempSync(path.join(os.tmpdir(), 'aegis-server-test-'));
process.env.CLI_BINARY_PATH = writeWrapper(TMP);
process.env.CHECK_TIMEOUT_MS = '3000';
const { app } = require('../index.js');

let server;
let base;
before(async () => {
  server = app.listen(0);
  await new Promise((resolve) => server.once('listening', resolve));
  base = `http://127.0.0.1:${server.address().port}`;
});
after(() => {
  server.close();
  fs.rmSync(TMP, { recursive: true, force: true });
});

// A well-formed contract address that tells the fake CLI what to do.
function vaultFor(scenario) {
  return `C${scenario}`.padEnd(56, 'A');
}

// Each request comes from its own client address, so the per-IP limits of one
// test do not reach the next.
let nextIp = 1;
function newIp() {
  nextIp += 1;
  return `198.51.100.${nextIp}`;
}

async function start(scenario, ip = newIp()) {
  const res = await fetch(`${base}/api/check`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', 'x-forwarded-for': ip },
    body: JSON.stringify({ vault: vaultFor(scenario) }),
  });
  return { res, body: await res.json() };
}

async function waitFor(jobId) {
  const deadline = Date.now() + 15000;
  for (;;) {
    const res = await fetch(`${base}/api/check/${jobId}`);
    const body = await res.json();
    if (body.status !== 'processing') return { res, body };
    if (Date.now() > deadline) throw new Error(`job ${jobId} still processing`);
    await new Promise((r) => setTimeout(r, 100));
  }
}

async function run(scenario) {
  const { res, body } = await start(scenario);
  assert.equal(res.status, 202, JSON.stringify(body));
  return waitFor(body.jobId);
}

test('GET /health answers ok', async () => {
  const res = await fetch(`${base}/health`);
  assert.equal(res.status, 200);
  assert.deepEqual(await res.json(), { status: 'ok' });
});

test('a finished run is complete with its result, and no notice when nothing was network-inconclusive', async () => {
  const { res, body } = await run('COMPLETE');
  assert.equal(res.status, 200);
  assert.equal(body.status, 'complete');
  assert.equal(body.result.length, 11);
  assert.equal(body.result.filter((r) => r.status === 'FAIL').length, 1);
  assert.equal(body.checks.length, 11);
  assert.equal(body.notice, undefined);
  assert.equal(body.error_kind, undefined);
  assert.ok('meta' in body);
});

test('INCONCLUSIVE rows caused by the network are counted in notice; others are not', async () => {
  const { res, body } = await run('NETINCONCLUSIVE');
  assert.equal(res.status, 200);
  assert.equal(body.status, 'complete');
  assert.deepEqual(body.notice, { network_inconclusive: 2 });
});

test('an RPC rate limit inside the run is complete with a notice', async () => {
  const { res, body } = await run('RATELIMITED');
  assert.equal(res.status, 200);
  assert.equal(body.status, 'complete');
  assert.deepEqual(body.notice, { network_inconclusive: 1 });
});

test('a finished run carries the vault summary the CLI wrote, as it is', async () => {
  const { body } = await run('COMPLETE');
  assert.equal(body.summary.vault, vaultFor('COMPLETE'));
  assert.equal(body.summary.vault_decimals, 7);
  assert.deepEqual(body.summary.total_supply, { raw: '10000000', formatted: '1.0000000' });
  assert.equal(body.summary.share_price, null);
  assert.deepEqual(body.summary.unavailable, { underlying_asset: 'fake reason' });
});

test('a run without a summary, or with one that cannot be read, is still complete', async () => {
  for (const scenario of ['NETINCONCLUSIVE', 'RATELIMITED']) {
    const { res, body } = await run(scenario);
    assert.equal(res.status, 200);
    assert.equal(body.status, 'complete');
    assert.equal(body.result.length, 11);
    assert.equal('summary' in body, false, scenario);
  }
});

test('vault_not_supported carries a summary only when there is one', async () => {
  const without = await run('UNSUPPORTED');
  assert.equal('summary' in without.body, false);
  const { body } = await run('UNSUPPORTEDSUM');
  assert.equal(body.error_kind, 'vault_not_supported');
  assert.equal(body.summary.vault_decimals, 7);
});

test('an unsupported interface is HTTP 200 vault_not_supported with the preflight object', async () => {
  const { res, body } = await run('UNSUPPORTED');
  assert.equal(res.status, 200);
  assert.equal(body.status, 'error');
  // The same text as before this change: problem, then fix.
  assert.equal(body.error, 'problem for unsupported_interface. fix for unsupported_interface.');
  assert.equal(body.error_kind, 'vault_not_supported');
  assert.equal(body.retryable, false);
  assert.deepEqual(body.preflight, {
    code: 'unsupported_interface',
    problem: 'problem for unsupported_interface.',
    fix: 'fix for unsupported_interface.',
    missing_functions: ['deposit', 'mint'],
  });
});

test('an address that is not a contract is vault_not_supported without missing_functions', async () => {
  const { res, body } = await run('NOTCONTRACT');
  assert.equal(res.status, 200);
  assert.equal(body.error_kind, 'vault_not_supported');
  assert.equal(body.preflight.code, 'vault_not_a_contract');
  assert.equal('missing_functions' in body.preflight, false);
});

test('an unreachable RPC in preflight is 503 network_unavailable and retryable', async () => {
  const { res, body } = await run('RPCDOWN');
  assert.equal(res.status, 503);
  assert.equal(body.status, 'error');
  assert.equal(body.error, 'problem for rpc_unavailable. fix for rpc_unavailable.');
  assert.equal(body.error_kind, 'network_unavailable');
  assert.equal(body.retryable, true);
  assert.equal(body.preflight, undefined);
});

for (const [scenario, code] of [['MISMATCH', 'network_mismatch'], ['NOIDENTITIES', 'identities_missing']]) {
  test(`${code} is 500 checker_unavailable`, async () => {
    const { res, body } = await run(scenario);
    assert.equal(res.status, 500);
    assert.equal(body.error_kind, 'checker_unavailable');
    assert.equal(body.retryable, false);
    assert.equal(body.error, `problem for ${code}. fix for ${code}.`);
  });
}

test('output that cannot be read is 500 bad_output, with stderr cut short', async () => {
  const { res, body } = await run('GARBLED');
  assert.equal(res.status, 500);
  assert.equal(body.error_kind, 'bad_output');
  assert.ok(body.error.startsWith('xxxx'));
  assert.ok(body.error.endsWith('[truncated]'));
  assert.ok(body.error.length < 2100, `${body.error.length}`);
});

test('a run past CHECK_TIMEOUT_MS is 504 timeout with the checks that had finished', async () => {
  const started = Date.now();
  const { res, body } = await run('HANG');
  assert.ok(Date.now() - started < 10000);
  assert.equal(res.status, 504);
  assert.equal(body.status, 'error');
  assert.equal(body.error, 'Check timed out.');
  assert.equal(body.error_kind, 'timeout');
  assert.equal(body.retryable, true);
  assert.deepEqual(body.checks.slice(0, 3).map((c) => c.status), ['pass', 'pass', 'running']);
});

test('a second request from the same address while one runs is 429', async () => {
  const ip = newIp();
  const first = await start('HANG', ip);
  assert.equal(first.res.status, 202);
  const second = await start('COMPLETE', ip);
  assert.equal(second.res.status, 429);
  assert.equal(second.body.jobId, first.body.jobId);
  await waitFor(first.body.jobId);
});

test('a CLI that cannot be started is 500 checker_unavailable', async () => {
  // A second server process whose CLI path does not exist.
  const port = 40000 + Math.floor(Math.random() * 20000);
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'index.js')], {
    env: { ...process.env, PORT: String(port), CLI_BINARY_PATH: path.join(TMP, 'no-such-cli.exe') },
    stdio: 'ignore',
  });
  try {
    const url = `http://127.0.0.1:${port}`;
    const deadline = Date.now() + 10000;
    for (;;) {
      try {
        if ((await fetch(`${url}/health`)).ok) break;
      } catch {
        /* not listening yet */
      }
      if (Date.now() > deadline) throw new Error('second server did not start');
      await new Promise((r) => setTimeout(r, 100));
    }
    const post = await fetch(`${url}/api/check`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ vault: vaultFor('COMPLETE') }),
    });
    const { jobId } = await post.json();
    let res;
    let body;
    for (let i = 0; i < 100; i += 1) {
      res = await fetch(`${url}/api/check/${jobId}`);
      body = await res.json();
      if (body.status !== 'processing') break;
      await new Promise((r) => setTimeout(r, 100));
    }
    assert.equal(res.status, 500);
    assert.equal(body.error, 'Failed to start check process.');
    assert.equal(body.error_kind, 'checker_unavailable');
  } finally {
    child.kill();
  }
});
