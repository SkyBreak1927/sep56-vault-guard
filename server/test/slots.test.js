// Several runs at once, and visitors who join a run, on a real server process.
// Both the CLI and `stellar` are stand-ins: nothing here reaches a network.
const { test, before, after } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { encodeAddress } = require('../input.js');
const { serverWith, sleep, vaultFor, writeWrapper } = require('./helpers.js');

const ACCOUNT = encodeAddress('G', Buffer.alloc(32, 7));
const OTHER = encodeAddress('G', Buffer.alloc(32, 9));

const TMP = fs.mkdtempSync(path.join(os.tmpdir(), 'aegis-slots-test-'));
let cli;
let stellar;
before(() => {
  cli = writeWrapper(TMP);
  stellar = writeWrapper(TMP, 'fake-stellar');
});
after(() => fs.rmSync(TMP, { recursive: true, force: true }));

let servers = 0;
/** Runs `fn` with a server of `slots` Testnet slots, all open unless `friendbotDown`. */
async function withSlots({ slots = '2', mainnet = '1', visitors = '1', friendbotDown, ...options }, fn) {
  servers += 1;
  const dir = path.join(TMP, String(servers));
  fs.mkdirSync(dir);
  const file = (name) => path.join(dir, name);
  if (friendbotDown) fs.writeFileSync(file('down'), '');
  const lines = (name) => (fs.existsSync(file(name)) ? fs.readFileSync(file(name), 'utf8').trim().split('\n') : []);
  const env = {
    TESTNET_SLOTS: slots,
    MAINNET_SLOTS: mainnet,
    VISITORS_PER_ADDRESS: visitors,
    TESTNET_SLOTS_HOME: dir,
    TESTNET_SLOT_RETRY_MS: '300',
    STELLAR_BINARY_PATH: stellar,
    FAKE_CLI_LOG: file('cli.log'),
    FAKE_STELLAR_LOG: file('stellar.log'),
    FAKE_FRIENDBOT_DOWN: file('down'),
    XDG_CONFIG_HOME: '',
  };
  await serverWith(options.cli || cli)({ timeoutMs: 6000, ...options, env }, async (server) => {
    const ready = async (count) => {
      for (const deadline = performance.now() + 30000; performance.now() < deadline; await sleep(50)) {
        if ((await server.health()).testnet_slots?.ready === count) return;
      }
      throw new Error(`never ${count} slots ready`);
    };
    if (Number.isInteger(Number(slots)) && Number(slots) > 1 && !friendbotDown) await ready(Number(slots));
    await fn({
      ...server,
      ready,
      homeOf: (id) => file(`testnet-slot-${id}`),
      runs: () => lines('cli.log').map((line) => JSON.parse(line)),
      stellarCalls: () => lines('stellar.log'),
      friendbotUp: () => fs.rmSync(file('down')),
    });
  });
}

/** The most runs that were going at once, over all of them or counted per `key`. */
function most(runs, key = () => 'all') {
  const open = {};
  let highest = 0;
  for (const run of runs) {
    open[key(run)] = (open[key(run)] || 0) + (run.event === 'start' ? 1 : -1);
    highest = Math.max(highest, open[key(run)]);
  }
  return highest;
}
const startsOf = (runs) => runs.filter((run) => run.event === 'start');

// --- Slots ---------------------------------------------------------------------

for (const slots of ['1', '', 'many', '0', '-3', '1.5']) {
  test(`TESTNET_SLOTS="${slots}" is one slot, as before: no second accounts, two vaults one after the other`, async () => {
    await withSlots({ slots }, async ({ post, finished, health, runs, stellarCalls }) => {
      assert.deepEqual(await health(), { status: 'ok' });
      const first = await post('198.51.100.1', 'SLOW', 'testnet');
      const second = await post('198.51.100.2', 'SLOWB', 'testnet');
      assert.equal(first.queued, undefined);
      assert.deepEqual([second.queued, second.position, second.wait_reason], [true, 1, 'slots_full']);
      assert.equal((await finished(first.jobId)).status, 'complete');
      assert.equal((await finished(second.jobId)).status, 'complete');
      assert.equal(most(runs()), 1);
      assert.deepEqual(runs().map((run) => run.home), [null, null, null, null]);
      assert.deepEqual(stellarCalls(), []);
    });
  });
}

test('four Testnet vaults run together, each on accounts of its own', async () => {
  await withSlots({ slots: '4' }, async ({ post, finished, runs, homeOf, stellarCalls }) => {
    assert.equal(stellarCalls().filter((call) => call.startsWith('fund')).length, 21);
    const jobs = await Promise.all(['A', 'B', 'C', 'D'].map((x, i) => post(`198.51.100.${i + 1}`, `SLOW${x}`, 'testnet')));
    for (const job of jobs) assert.deepEqual([job.http, job.queued, job.joined], [202, undefined, undefined]);
    for (const job of jobs) assert.equal((await finished(job.jobId)).status, 'complete');
    assert.equal(most(runs()), 4);
    assert.equal(most(runs(), (run) => String(run.home)), 1);
    assert.deepEqual(new Set(runs().map((run) => run.home)), new Set([null, homeOf(2), homeOf(3), homeOf(4)]));
  });
});

test('Mainnet has slots of its own: three vaults run together, and use no Testnet accounts', async () => {
  await withSlots({ slots: '1', mainnet: '3' }, async ({ post, finished, runs, stellarCalls }) => {
    await post('198.51.100.9', 'HANG', 'testnet');
    const jobs = await Promise.all(['B', 'C', 'D'].map((x, i) => post(`198.51.100.${i + 1}`, `SLOW${x}`, 'mainnet')));
    for (const job of jobs) assert.deepEqual([job.http, job.queued], [202, undefined]);
    assert.equal((await post('198.51.100.5', 'SLOWE', 'mainnet')).position, 1);
    for (const job of jobs) assert.equal((await finished(job.jobId)).status, 'complete');
    assert.equal(most(runs().filter((run) => run.vault !== vaultFor('HANG'))), 3);
    assert.deepEqual(stellarCalls(), []);
  });
});

test('while Friendbot fails the server works on one slot, and the others open one by one once it answers', async () => {
  await withSlots({ slots: '3', friendbotDown: true }, async ({ post, finished, health, ready, friendbotUp, stellarCalls, runs }) => {
    const first = await post('198.51.100.1', 'SLOW', 'testnet');
    const second = await post('198.51.100.2', 'SLOWB', 'testnet');
    assert.equal(second.wait_reason, 'slots_full');
    assert.deepEqual(await health(), { status: 'ok', testnet_slots: { configured: 3, ready: 1 } });
    assert.equal((await finished(first.jobId)).status, 'complete');
    assert.equal((await finished(second.jobId)).status, 'complete');
    assert.equal(most(runs()), 1);
    assert.ok(stellarCalls().filter((call) => call === 'fund alice').length > 1, 'it tries again');
    assert.equal(stellarCalls().filter((call) => call === 'generate alice').length, 1, 'one slot at a time');

    friendbotUp();
    await ready(3);
    for (const [i, vault] of ['SLOW', 'SLOWB', 'SLOWC'].entries()) {
      assert.equal((await post(`198.51.100.${i + 3}`, vault, 'testnet')).queued, undefined);
    }
  });
});

test('a job that waits starts as soon as another slot opens', async () => {
  await withSlots({ friendbotDown: true, timeoutMs: 9000 }, async ({ get, post, friendbotUp, ready }) => {
    await post('198.51.100.1', 'HANG', 'testnet');
    const waiting = await post('198.51.100.2', 'HANGB', 'testnet');
    assert.equal(waiting.queued, true);
    friendbotUp();
    await ready(2);
    assert.equal((await get(waiting.jobId)).queued, undefined);
  });
});

// --- Joining -------------------------------------------------------------------

test('ten people who check one Testnet vault share one run and get the same result', async () => {
  await withSlots({ slots: '1' }, async ({ post, finished, runs }) => {
    const before = Date.now();
    const first = await post('198.51.100.1', 'SLOW', 'testnet');
    const others = await Promise.all(Array.from({ length: 9 }, (_, i) => post(`198.51.100.${i + 2}`, 'SLOW', 'testnet')));
    assert.equal(first.joined, undefined);
    for (const other of others) {
      assert.deepEqual([other.http, other.jobId, other.joined, other.queued], [202, first.jobId, true, undefined]);
      const started = Date.parse(other.started_at);
      assert.ok(started >= before - 1 && started <= Date.now(), other.started_at);
    }
    assert.equal((await finished(first.jobId)).status, 'complete');
    assert.equal(startsOf(runs()).length, 1);
  });
});

test('a run that has ended is not used again: the next request starts a new one', async () => {
  await withSlots({ slots: '1' }, async ({ post, finished, runs }) => {
    const first = await post('198.51.100.1', 'COMPLETE', 'testnet');
    await finished(first.jobId);
    const second = await post('198.51.100.2', 'COMPLETE', 'testnet');
    assert.notEqual(second.jobId, first.jobId);
    assert.equal(second.joined, undefined);
    await finished(second.jobId);
    assert.equal(startsOf(runs()).length, 2);
  });
});

test('a job that waits can be joined too, and says that it waits', async () => {
  await withSlots({ slots: '1' }, async ({ post }) => {
    await post('198.51.100.1', 'HANG', 'testnet');
    const waiting = await post('198.51.100.2', 'SLOW', 'testnet');
    const joined = await post('198.51.100.3', 'SLOW', 'testnet');
    assert.equal(joined.jobId, waiting.jobId);
    assert.deepEqual([joined.joined, joined.started_at, joined.queued, joined.position], [true, undefined, true, 1]);
  });
});

test('on Mainnet only a request with the same vault, depositor and holder joins', async () => {
  await withSlots({ slots: '1', mainnet: '5' }, async ({ post }) => {
    const ask = (i, accounts) => post(`198.51.100.${i}`, 'HANG', 'mainnet', accounts);
    const different = [
      await ask(1, {}),
      await ask(2, { depositor: ACCOUNT }),
      await ask(3, { holder: ACCOUNT }),
      await ask(4, { depositor: ACCOUNT, holder: OTHER }),
      await ask(5, { depositor: OTHER, holder: ACCOUNT }),
    ];
    assert.equal(new Set(different.map((job) => job.jobId)).size, 5);
    for (const job of different) assert.equal(job.joined, undefined);
    assert.equal((await ask(6, { holder: '', depositor: null })).jobId, different[0].jobId);
    assert.equal((await ask(7, { holder: OTHER, depositor: ACCOUNT })).jobId, different[3].jobId);
    // The same address on the other network is another run.
    assert.equal((await post('198.51.100.8', 'HANG', 'testnet')).joined, undefined);
  });
});

test('no Testnet vault is ever checked by two runs at once, under many requests', async () => {
  await withSlots({ slots: '3', timeoutMs: 15000 }, async ({ post, finished, runs }) => {
    const jobs = [];
    for (let i = 0; i < 24; i += 1) {
      jobs.push(await post(`198.51.100.${i + 1}`, `SLOW${'ABCDE'[(i * 7) % 5]}`, 'testnet'));
      await sleep(120);
    }
    for (const job of jobs) assert.equal((await finished(job.jobId)).status, 'complete');
    assert.equal(most(runs(), (run) => run.vault), 1);
    assert.equal(most(runs(), (run) => String(run.home)), 1);
    assert.equal(most(runs()), 3);
  });
});

// --- Limits --------------------------------------------------------------------

test('by default one address has one run, but may always join another', async () => {
  await withSlots({ slots: '2' }, async ({ post }) => {
    const mine = await post('198.51.100.1', 'HANG', 'testnet');
    const theirs = await post('198.51.100.2', 'HANGB', 'testnet');
    const refused = await post('198.51.100.1', 'HANGC', 'testnet');
    assert.deepEqual([refused.http, refused.jobId], [429, mine.jobId]);
    assert.equal((await post('198.51.100.1', 'HANGB', 'testnet')).jobId, theirs.jobId);
  });
});

// Two people behind one Wi-Fi who open the same vault, with the default limits.
for (const network of ['testnet', 'mainnet']) {
  test(`with VISITORS_PER_ADDRESS=1 a second person on the same address joins the same ${network} check; only the request rate holds them back`, async () => {
    await withSlots({ slots: '1' }, async ({ post, finished, runs }) => {
      const first = await post('198.51.100.1', 'SLOW', network);
      const second = await post('198.51.100.1', 'SLOW', network);
      assert.deepEqual([second.http, second.joined, second.jobId], [202, true, first.jobId]);
      for (let i = 3; i <= 5; i += 1) assert.equal((await post('198.51.100.1', 'SLOW', network)).joined, true);
      const sixth = await post('198.51.100.1', 'SLOW', network);
      assert.equal(sixth.http, 429);
      assert.match(sixth.error, /limit is 5 per minute/);
      assert.equal((await finished(first.jobId)).status, 'complete');
      assert.equal(startsOf(runs()).length, 1);
    });
  });
}

test('with VISITORS_PER_ADDRESS=10 a room on one address starts ten different checks at once', async () => {
  await withSlots({ slots: '5', mainnet: '5', visitors: '10' }, async ({ post }) => {
    const ask = (i) => post('198.51.100.1', `HANG${'ABCDE'[i % 5]}`, i < 5 ? 'testnet' : 'mainnet');
    const jobs = await Promise.all(Array.from({ length: 10 }, (_, i) => ask(i)));
    for (const job of jobs) assert.deepEqual([job.http, job.queued, job.joined], [202, undefined, undefined]);
    const more = await post('198.51.100.1', 'HANGF', 'testnet');
    assert.equal(more.http, 429);
    assert.match(more.error, /10 checks from your network address/);
  });
});

test('a full queue says so, and the vaults in it can still be joined', async () => {
  await withSlots({ slots: '1', timeoutMs: 15000 }, async ({ post }) => {
    for (let i = 0; i <= 5; i += 1) assert.equal((await post(`198.51.100.${i + 1}`, `HANG${'ABCDEF'[i]}`, 'testnet')).http, 202);
    const full = await post('198.51.100.20', 'HANGG', 'testnet');
    assert.deepEqual([full.http, full.error_kind, full.retryable], [503, 'queue_full', true]);
    assert.equal((await post('198.51.100.21', 'HANGC', 'testnet')).joined, true);
  });
});

// --- Endings -------------------------------------------------------------------

// The slot, the vault and the visitor must be free again however a run ends.
const ENDINGS = [
  ['times out', 'HANG', 'timeout', {}],
  ['dies', 'DIES', 'bad_output', {}],
  ['prints something unreadable', 'GARBLED', 'bad_output', {}],
  ['fails preflight', 'RPCDOWN', 'network_unavailable', {}],
  ['cannot be started', 'COMPLETE', 'checker_unavailable', { cli: path.join(TMP, 'missing.exe') }],
  ['never reports back', 'LEAVESCHILD', 'timeout', { preload: 'short-guard.js' }],
];
for (const [how, scenario, kind, options] of ENDINGS) {
  test(`the slot and the vault are free again when a run ${how}`, async () => {
    await withSlots({ slots: '1', timeoutMs: 1500, ...options }, async ({ post, finished }) => {
      for (let round = 1; round <= 3; round += 1) {
        const job = await post('198.51.100.1', scenario, 'testnet');
        assert.deepEqual([job.http, job.queued, job.joined], [202, undefined, undefined], `round ${round}`);
        assert.equal((await finished(job.jobId)).error_kind, kind);
      }
    });
  });
}
