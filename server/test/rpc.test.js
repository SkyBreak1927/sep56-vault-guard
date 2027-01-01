// The local address in front of the Mainnet RPC (rpc.js), against an RPC made here.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const http = require('http');
const { createRpcGateway } = require('../rpc.js');

/** Runs `fn` with a gateway to an RPC whose answer to call number n is `reply(n, method)`. */
async function withRpc({ perSecond = 1000, reply = () => ({}) }, fn) {
  const calls = [];
  const rpc = http.createServer(async (req, res) => {
    let body = '';
    for await (const chunk of req) body += chunk;
    const { method } = JSON.parse(body);
    calls.push({ method, at: performance.now(), key: req.headers['x-key'], path: req.url });
    const { status = 200, headers = {}, cut } = reply(calls.length, method);
    if (cut) return req.socket.destroy();
    return res.writeHead(status, { 'content-type': 'application/json', ...headers }).end(JSON.stringify({ number: calls.length, method }));
  });
  await new Promise((resolve) => rpc.listen(0, '127.0.0.1', resolve));
  const gateway = createRpcGateway({ upstream: () => `http://127.0.0.1:${rpc.address().port}/v1/KEY`, perSecond });
  const url = await gateway.listen();
  const call = async (method, params = {}) => {
    const res = await fetch(url, { method: 'POST', headers: { 'x-key': 'abc' }, body: JSON.stringify({ id: 1, method, params }) });
    return { http: res.status, ...(await res.json().catch(() => ({}))) };
  };
  try {
    await fn({ call, calls, gateway, url });
  } finally {
    rpc.closeAllConnections();
    rpc.close();
  }
}

test('a call goes through with its path and headers, and the answer comes back unchanged', async () => {
  await withRpc({}, async ({ call, calls }) => {
    assert.deepEqual(await call('simulateTransaction'), { http: 200, number: 1, method: 'simulateTransaction' });
    assert.deepEqual([calls[0].key, calls[0].path], ['abc', '/v1/KEY']);
  });
});

test('calls made together are spread over time', async () => {
  await withRpc({ perSecond: 20 }, async ({ call, calls }) => {
    await Promise.all(Array.from({ length: 21 }, () => call('simulateTransaction')));
    // 21 calls have 20 gaps of 50 ms; a little is left for the timer.
    assert.ok(calls[20].at - calls[0].at > 900, `${calls[20].at - calls[0].at} ms`);
  });
});

test('a 429 is tried again after the time it names, holds the other calls back, and never reaches the CLI', async () => {
  await withRpc({ perSecond: 100, reply: (n) => (n === 1 ? { status: 429, headers: { 'retry-after': '1' } } : {}) }, async ({ call, calls, gateway }) => {
    const answers = await Promise.all(Array.from({ length: 8 }, () => call('simulateTransaction')));
    assert.deepEqual(answers.map((a) => a.http), Array(8).fill(200));
    assert.deepEqual([gateway.count.sent, gateway.count.limited], [9, 1]);
    const during = calls.filter((c) => c.at > calls[0].at + 100 && c.at < calls[0].at + 900);
    assert.equal(during.length, 0);
  });
});

test('another error status is passed on at once', async () => {
  await withRpc({ reply: () => ({ status: 503 }) }, async ({ call, calls }) => {
    assert.equal((await call('getNetwork')).http, 503);
    assert.equal(calls.length, 1);
  });
});

test('a connection that fails is tried again', async () => {
  await withRpc({ reply: (n) => ({ cut: n === 1 }) }, async ({ call }) => {
    assert.equal((await call('simulateTransaction')).number, 2);
  });
});

test('the same ledger read is sent once; simulations, other reads and bad answers are not kept', async () => {
  await withRpc({ reply: (n) => ({ status: n === 1 ? 500 : 200 }) }, async ({ call, calls }) => {
    assert.equal((await call('getLedgerEntries', { keys: ['a'] })).http, 500);
    const same = await Promise.all(Array.from({ length: 5 }, () => call('getLedgerEntries', { keys: ['a'] })));
    assert.deepEqual(same.map((answer) => answer.number), [2, 2, 2, 2, 2]);
    assert.equal((await call('getLedgerEntries', { keys: ['b'] })).number, 3);
    await call('simulateTransaction');
    await call('simulateTransaction');
    assert.equal(calls.length, 5);
  });
});

test('a transaction is refused here and never reaches the RPC', async () => {
  await withRpc({}, async ({ call, calls, url }) => {
    assert.equal((await call('sendTransaction')).http, 403);
    assert.equal((await fetch(url)).status, 403);
    assert.equal(calls.length, 0);
  });
});

test('a caller that is gone ends its call', async () => {
  await withRpc({ perSecond: 4 }, async ({ call, calls, url }) => {
    await call('simulateTransaction');
    const body = JSON.stringify({ method: 'simulateTransaction' });
    await assert.rejects(fetch(url, { method: 'POST', body, signal: AbortSignal.timeout(50) }));
    await new Promise((resolve) => setTimeout(resolve, 600));
    assert.equal(calls.length, 1);
  });
});
