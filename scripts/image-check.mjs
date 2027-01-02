// Checks the built server image on Linux: `node scripts/image-check.mjs <image>`.
// Used by .github/workflows/tests.yml. Needs Docker, cgroup v2 and sudo.
//
// Testnet only. It makes 14 throwaway accounts inside the container and runs the
// real checker on two of our own vaults. The "Mainnet RPC" here is a local
// address that accepts calls and never answers, so nothing reaches Mainnet.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { appendFileSync, readFileSync } from 'node:fs';

const IMAGE = process.argv[2];
const PORT = 3100;
const BASE = `http://127.0.0.1:${PORT}`;
const VOLUME = 'aegis-check-home';
const TIMEOUT_MS = 20_000;
const NAMES = ['alice', 'bob', 'carol', 'dave', 'erin', 'frank', 'grace'];
const SLOT_2 = '/root/.aegis-vault/testnet-slot-2';
// Expected results: VAULT_CHECKS.md.
const POSITIVE_CONTROL = { vault: 'CAHMH3VSMNCYDCRTCZBJOKJE65HT2LJBZQFQULMRH6E2OGGGPMSNG376', failed: [] };
const HARDENED = { vault: 'CCVC5VLAH2RNCPWLR76P3IP6PCLOGG4AIOXXIQ5RNNG3DCKJ3ULBJUVG', failed: ['donation_attack'] };

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const docker = (...args) => execFileSync('docker', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim();
const quietly = (...args) => {
  try {
    return docker(...args);
  } catch {
    return '';
  }
};

const report = [];
function passed(what, how) {
  console.log(`PASS  ${what}: ${how}`);
  report.push(`| ${what} | ${how} |`);
}

async function until(what, limitMs, fn) {
  for (const deadline = Date.now() + limitMs; Date.now() < deadline; await sleep(250)) {
    const value = await fn();
    if (value) return value;
  }
  throw new Error(`not in ${limitMs / 1000} s: ${what}`);
}

const health = () => fetch(`${BASE}/health`).then((res) => res.json(), () => null);
const get = async (jobId) => (await fetch(`${BASE}/api/check/${jobId}`)).json();
async function post(ip, vault, network = 'testnet') {
  const res = await fetch(`${BASE}/api/check`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', 'x-forwarded-for': ip },
    body: JSON.stringify({ vault, network }),
  });
  return { http: res.status, ...(await res.json()) };
}

let container;
async function start(...options) {
  if (container) docker('rm', '-f', container);
  container = 'aegis-check';
  docker('run', '-d', '--name', container, '-p', `${PORT}:3000`, '-v', `${VOLUME}:/root`, ...options, IMAGE);
  // The first start makes and funds the seven accounts of slot 1 before it listens.
  await until('the server answers /health', 300_000, health);
}

/** The checker's and `stellar`'s processes, as the host sees them. */
function processes() {
  const rows = docker('top', container, '-eo', 'pid,ppid,stat,comm').split('\n').slice(1);
  const all = rows.map((row) => row.trim().split(/\s+/)).map(([pid, , stat, comm]) => ({ pid, stat, comm }));
  const live = all.filter(({ stat }) => !stat.startsWith('Z'));
  return {
    cli: live.filter(({ comm }) => comm.startsWith('sep56-vault')).map(({ pid }) => pid),
    stellar: live.filter(({ comm }) => comm === 'stellar').map(({ pid }) => pid),
    zombies: all.length - live.length,
  };
}

async function main() {
  docker('volume', 'create', VOLUME);

  // --- As on the smallest Render instance: 512 MB, half a CPU ---------------------
  await start('--memory', '512m', '--memory-swap', '512m', '--cpus', '0.5', '-e', 'TESTNET_SLOTS=2');
  const first = await health();
  assert.equal(first.status, 'ok');
  passed('The server starts', `\`/health\`: \`${JSON.stringify(first)}\``);

  const since = Date.now();
  await until('two slots ready', 300_000, async () => (await health()).testnet_slots?.ready === 2);
  passed('`TESTNET_SLOTS=2` reaches `"ready":2`', `${Math.round((Date.now() - since) / 1000)} s after the server listens`);

  const addresses = (...env) => NAMES.map((name) => docker('exec', ...env, container, 'stellar', 'keys', 'address', name));
  const slot1 = addresses();
  const slot2 = addresses('-e', `XDG_CONFIG_HOME=${SLOT_2}`, '-e', `XDG_DATA_HOME=${SLOT_2}`);
  assert.equal(new Set([...slot1, ...slot2]).size, 14);
  const keyFiles = docker('exec', container, 'find', '/root', '-path', '*identity*', '-name', '*.toml').split('\n');
  const inSlot2 = keyFiles.filter((file) => file.startsWith(`${SLOT_2}/`));
  assert.deepEqual([keyFiles.length, inSlot2.length], [14, 7]);
  passed('Each slot has an account folder of its own', '14 different addresses; 7 key files in the folder of slot 2, 7 in the default one');

  // --- The real checker on both slots at once ------------------------------------
  const cgroup = `/sys/fs/cgroup/system.slice/docker-${docker('inspect', '-f', '{{.Id}}', container)}.scope`;
  const number = (file, field) => Number(new RegExp(`^${field} (\\d+)`, 'm').exec(readFileSync(`${cgroup}/${file}`, 'utf8'))[1]);
  let anonymous = 0;
  const sampler = setInterval(() => {
    anonymous = Math.max(anonymous, number('memory.stat', 'anon'));
  }, 250);
  const cpuBefore = number('cpu.stat', 'usage_usec');
  const startedAt = Date.now();
  const a = await post('198.51.100.1', POSITIVE_CONTROL.vault);
  const b = await post('198.51.100.2', HARDENED.vault);
  for (const job of [a, b]) assert.deepEqual([job.http, job.queued, job.joined], [202, undefined, undefined]);
  const again = await post('198.51.100.1', POSITIVE_CONTROL.vault);
  assert.deepEqual([again.http, again.joined, again.jobId], [202, true, a.jobId]);
  passed('`VISITORS_PER_ADDRESS=1`, same address, same vault', 'the second request joins the first run');

  for (const [job, expected] of [[a, POSITIVE_CONTROL], [b, HARDENED]]) {
    const done = await until('the run ends', 290_000, async () => {
      const now = await get(job.jobId);
      return now.status !== 'processing' && now;
    });
    assert.equal(done.status, 'complete', JSON.stringify(done));
    const notPassed = done.result.filter((row) => row.status !== 'PASS').map((row) => `${row.name}:${row.status}:${row.reason_code || ''}`);
    assert.equal(done.result.length, 11);
    assert.deepEqual(notPassed, expected.failed.map((name) => `${name}:FAIL:`));
  }
  clearInterval(sampler);
  const seconds = Math.round((Date.now() - startedAt) / 1000);
  const log = docker('logs', container);
  assert.match(log, new RegExp(`vault=${POSITIVE_CONTROL.vault} network=testnet slot=1`));
  assert.match(log, new RegExp(`vault=${HARDENED.vault} network=testnet slot=2`));
  passed('Two Testnet runs at once, one per slot', `both as expected alone (11 PASS; 10 PASS + \`donation_attack\`), ${seconds} s`);

  const MB = 1024 * 1024;
  assert.equal(number('memory.events', 'oom_kill'), 0);
  const peak = Math.round(Number(readFileSync(`${cgroup}/memory.peak`, 'utf8')) / MB);
  const cpu = ((number('cpu.stat', 'usage_usec') - cpuBefore) / 1e6).toFixed(1);
  passed('Memory and CPU with 512 MB and 0.5 CPU', `programs ${Math.round(anonymous / MB)} MB; with file cache ${peak} MB at most; no process killed for memory; ${cpu} CPU s`);

  // --- A run that is stopped for time --------------------------------------------
  // The same accounts, from the volume: this start makes none.
  await start('-e', `CHECK_TIMEOUT_MS=${TIMEOUT_MS}`, '-e', 'AEGIS_MAINNET_RPC_URL=http://127.0.0.1:9999');
  docker('exec', '-d', container, 'node', '-e', "require('net').createServer(() => {}).listen(9999, '127.0.0.1')");

  // The control: when only the checker is killed, its `stellar` stays. Without
  // this the two tests below could pass on processes that end by themselves.
  await post('198.51.100.3', POSITIVE_CONTROL.vault, 'mainnet');
  // Not one of the short commands the checker starts with.
  const hanging = await until('a hanging stellar', 15_000, async () => {
    const { stellar } = processes();
    await sleep(1500);
    const now = processes();
    return now.stellar.length && now.stellar.join() === stellar.join() && now;
  });
  execFileSync('sudo', ['kill', '-9', ...hanging.cli]);
  await sleep(2000);
  const left = processes();
  assert.deepEqual([left.cli, left.stellar], [[], hanging.stellar]);
  execFileSync('sudo', ['kill', '-9', ...left.stellar]);
  passed('Control: only the checker is killed', `${left.stellar.length} \`stellar\` process still runs 2 s later`);

  for (const [network, what] of [['mainnet', 'an RPC that never answers'], ['testnet', 'a real Testnet run']]) {
    const job = await post('198.51.100.4', POSITIVE_CONTROL.vault, network);
    assert.equal(job.http, 202, JSON.stringify(job));
    let before = processes();
    let ended;
    for (const deadline = Date.now() + TIMEOUT_MS + 10_000; Date.now() < deadline; ) {
      const now = processes();
      if (now.cli.length && now.stellar.length) before = now;
      ended = await get(job.jobId);
      if (ended.status !== 'processing') break;
      await sleep(50);
    }
    const after = processes();
    assert.equal(ended.error_kind, 'timeout', JSON.stringify(ended));
    assert.ok(before.stellar.length > 0, 'a stellar process ran until the timeout');
    assert.deepEqual([after.cli, after.stellar], [[], []]);
    await sleep(3000);
    const later = processes();
    assert.deepEqual([later.cli, later.stellar], [[], []]);
    passed(
      `Timeout, ${what}`,
      `before: ${before.cli.length} checker and ${before.stellar.length} \`stellar\`; after: none, and none 3 s later (${later.zombies} ended entries not collected)`
    );
  }
  assert.equal((await health()).status, 'ok');
}

try {
  await main();
} catch (error) {
  console.error(`FAIL  ${error.stack}`);
  report.push(`| **FAILED** | ${String(error.message).split('\n')[0]} |`);
  process.exitCode = 1;
} finally {
  // The server never logs key material; see server/accounts.js.
  if (container) console.log(`\n--- server log ---\n${quietly('logs', '--tail', '60', container)}`);
  quietly('rm', '-f', container || 'aegis-check');
  quietly('volume', 'rm', VOLUME);
  const table = ['## Server image on Linux', '', '| Test | Result |', '|---|---|', ...report, ''].join('\n');
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, table);
}
