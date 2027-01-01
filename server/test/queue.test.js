// The two lanes of the queue and what happens to a client that waits long. Each
// test has a server process of its own, so no queue reaches the next test. The
// CLI is test/fake-cli.js: nothing here reaches a network.
const { test, before, after } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn } = require('child_process');
const { vaultFor, writeWrapper } = require('./helpers.js');

const TMP = fs.mkdtempSync(path.join(os.tmpdir(), 'aegis-queue-test-'));
let cli;
before(() => {
  cli = writeWrapper(TMP);
});
after(() => fs.rmSync(TMP, { recursive: true, force: true }));

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** Runs `fn` with a server; `scale` makes its clock run that much faster. */
async function withServer({ timeoutMs, scale }, fn) {
  const port = 20000 + Math.floor(Math.random() * 20000);
  const preload = scale ? ['-r', path.join(__dirname, 'fast-clock.js')] : [];
  const child = spawn(process.execPath, [...preload, path.join(__dirname, '..', 'index.js')], {
    env: {
      ...process.env,
      PORT: String(port),
      CLI_BINARY_PATH: cli,
      CHECK_TIMEOUT_MS: String(timeoutMs),
      AEGIS_MAINNET_RPC_URL: 'https://rpc.example.test',
      TEST_CLOCK_SCALE: String(scale || 1),
    },
    stdio: 'ignore',
  });
  const base = `http://127.0.0.1:${port}`;
  const get = async (jobId) => {
    const res = await fetch(`${base}/api/check/${jobId}`);
    return { http: res.status, ...(await res.json()) };
  };
  const post = async (ip, scenario, network) => {
    const res = await fetch(`${base}/api/check`, {
      method: 'POST',
      headers: { 'content-type': 'application/json', 'x-forwarded-for': ip },
      body: JSON.stringify({ vault: vaultFor(scenario), network }),
    });
    return { http: res.status, ...(await res.json()) };
  };
  const finished = async (jobId) => {
    for (const deadline = performance.now() + 15000; performance.now() < deadline; await sleep(50)) {
      const job = await get(jobId);
      if (job.status !== 'processing') return job;
    }
    throw new Error(`job ${jobId} still processing`);
  };
  try {
    for (const deadline = performance.now() + 10000; ; await sleep(50)) {
      if (await fetch(`${base}/health`).then((r) => r.ok, () => false)) break;
      if (performance.now() > deadline) throw new Error('the server did not start');
    }
    await fn({ get, post, finished });
  } finally {
    child.kill();
  }
}

// One real second is ten minutes of the server's clock.
const TEN_MINUTES_PER_SECOND = 600;

test('a client that waited more than 10 minutes keeps its place and can start again afterwards', async () => {
  await withServer({ timeoutMs: 3000, scale: TEN_MINUTES_PER_SECOND }, async ({ get, post, finished }) => {
    // The run ahead takes 30 minutes of the server's clock.
    const ahead = await post('198.51.100.1', 'HANG', 'testnet');
    const waiting = await post('198.51.100.2', 'COMPLETE', 'testnet');
    assert.equal(waiting.position, 1);

    const seen = [];
    for (let i = 0; i < 5; i += 1) {
      await sleep(400);
      seen.push((await get(waiting.jobId)).http);
    }
    await finished(ahead.jobId);
    await sleep(1000);

    const again = await post('198.51.100.2', 'COMPLETE', 'testnet');
    assert.deepEqual({ whileWaiting: seen, again: again.http }, { whileWaiting: [200, 200, 200, 200, 200], again: 202 });
  });
});

test('a finished job is still forgotten after 10 minutes', async () => {
  await withServer({ timeoutMs: 3000, scale: TEN_MINUTES_PER_SECOND }, async ({ get, post, finished }) => {
    const job = await post('198.51.100.1', 'COMPLETE', 'testnet');
    assert.equal((await finished(job.jobId)).status, 'complete');
    await sleep(1500);
    assert.equal((await get(job.jobId)).http, 404);
  });
});

for (const [busy, free] of [['testnet', 'mainnet'], ['mainnet', 'testnet']]) {
  test(`a ${free} run starts and finishes while a ${busy} run is going`, async () => {
    await withServer({ timeoutMs: 6000 }, async ({ get, post, finished }) => {
      const long = await post('198.51.100.1', 'HANG', busy);
      const short = await post('198.51.100.2', 'COMPLETE', free);
      assert.equal(short.http, 202);
      assert.equal(short.queued, undefined);
      assert.equal((await finished(short.jobId)).status, 'complete');
      const still = await get(long.jobId);
      assert.equal(still.status, 'processing');
      assert.equal(still.queued, undefined);
    });
  });
}

for (const network of ['testnet', 'mainnet']) {
  test(`two ${network} runs still go one after the other`, async () => {
    await withServer({ timeoutMs: 2000 }, async ({ get, post, finished }) => {
      const first = await post('198.51.100.1', 'HANG', network);
      const second = await post('198.51.100.2', 'COMPLETE', network);
      assert.equal(second.queued, true);
      assert.equal(second.position, 1);
      assert.equal((await get(second.jobId)).position, 1);
      assert.equal((await finished(first.jobId)).error_kind, 'timeout');
      assert.equal((await finished(second.jobId)).status, 'complete');
    });
  });
}

test('one address has one job at a time, over both networks', async () => {
  await withServer({ timeoutMs: 6000 }, async ({ post }) => {
    const first = await post('198.51.100.1', 'HANG', 'testnet');
    const second = await post('198.51.100.1', 'COMPLETE', 'mainnet');
    assert.equal(second.http, 429);
    assert.equal(second.jobId, first.jobId);
  });
});

test('five jobs may wait per network, and a full Testnet queue does not refuse Mainnet', async () => {
  await withServer({ timeoutMs: 9000 }, async ({ post }) => {
    for (let i = 0; i <= 5; i += 1) {
      const job = await post(`198.51.100.${i + 1}`, 'HANG', 'testnet');
      assert.equal(job.http, 202);
      assert.equal(job.position, i || undefined);
    }
    assert.equal((await post('198.51.100.20', 'HANG', 'testnet')).http, 503);
    assert.equal((await post('198.51.100.21', 'HANG', 'mainnet')).http, 202);
  });
});
