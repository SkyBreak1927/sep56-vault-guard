// Shared by the server tests: wrappers for the fake programs, vault addresses and
// a server process of one's own.
const fs = require('fs');
const path = require('path');
const { spawn } = require('child_process');
const { encodeAddress } = require('../input.js');

// A wrapper the server can start directly: a .cmd on Windows, a shell script
// elsewhere. Written to a temporary folder so no executable bit is needed in git.
function writeWrapper(dir, name = 'fake-cli') {
  const fake = path.join(__dirname, `${name}.js`);
  if (process.platform === 'win32') {
    const file = path.join(dir, `${name}.cmd`);
    fs.writeFileSync(file, `@"${process.execPath}" "${fake}" %*\r\n`);
    return file;
  }
  const file = path.join(dir, `${name}.sh`);
  fs.writeFileSync(file, `#!/bin/sh\nexec "${process.execPath}" "${fake}" "$@"\n`, { mode: 0o755 });
  return file;
}

// A contract address with a correct checksum that tells the fake CLI what to do.
const BASE32 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
function vaultFor(scenario) {
  const text = `CA${scenario}`.padEnd(56, 'A');
  const bits = [...text].map((c) => BASE32.indexOf(c).toString(2).padStart(5, '0')).join('');
  const bytes = Buffer.from(bits.match(/.{8}/g).map((b) => parseInt(b, 2)));
  return encodeAddress('C', bytes.subarray(1, 33));
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/**
 * Returns `withServer(options, fn)`, which runs `fn` against a server process of
 * its own that uses `cli`. `scale` makes its clock run that much faster, `preload`
 * names a file here that is loaded before the server, `env` adds variables.
 */
const serverWith = (cli) => async ({ timeoutMs, scale, preload, env }, fn) => {
  const port = 20000 + Math.floor(Math.random() * 20000);
  const loaded = [scale && 'fast-clock.js', preload].filter(Boolean).flatMap((file) => ['-r', path.join(__dirname, file)]);
  const child = spawn(process.execPath, [...loaded, path.join(__dirname, '..', 'index.js')], {
    env: {
      ...process.env,
      PORT: String(port),
      CLI_BINARY_PATH: cli,
      CHECK_TIMEOUT_MS: String(timeoutMs),
      AEGIS_MAINNET_RPC_URL: 'https://rpc.example.test',
      TEST_CLOCK_SCALE: String(scale || 1),
      ...env,
    },
    stdio: 'ignore',
  });
  const base = `http://127.0.0.1:${port}`;
  const get = async (jobId) => {
    const res = await fetch(`${base}/api/check/${jobId}`);
    return { http: res.status, ...(await res.json()) };
  };
  const health = async () => (await fetch(`${base}/health`)).json();
  const post = async (ip, scenario, network, accounts) => {
    const res = await fetch(`${base}/api/check`, {
      method: 'POST',
      headers: { 'content-type': 'application/json', 'x-forwarded-for': ip },
      body: JSON.stringify({ vault: vaultFor(scenario), network, ...accounts }),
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
    await fn({ base, get, post, finished, health });
  } finally {
    child.kill();
  }
};

module.exports = { serverWith, sleep, vaultFor, writeWrapper };
