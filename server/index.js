const { createHmac, generateKeyPairSync, randomBytes, randomUUID } = require('crypto');
const { spawn, spawnSync } = require('child_process');
const fs = require('fs');
const fsp = require('fs/promises');
const os = require('os');
const path = require('path');

const express = require('express');
const cors = require('cors');
const rateLimit = require('express-rate-limit');

const { accountsEnv, prepareAccounts } = require('./accounts');
const { SECRET_MESSAGE, containsSecret, encodeAddress, isAddress } = require('./input');
const { createLane } = require('./queue');
const { asksForPrivacy, createRecorder, isUuid, visitOf } = require('./recorder');
const { createRpcGateway } = require('./rpc');

const PORT = process.env.PORT || 3000;
const CLI_BINARY = process.env.CLI_BINARY_PATH || 'sep56-vault-guard';
const CHECK_TIMEOUT_MS = Number(process.env.CHECK_TIMEOUT_MS) || 280000;
const JOB_MAX_AGE_MS = 10 * 60 * 1000;
const JOB_SWEEP_INTERVAL_MS = 60 * 1000;
const STELLAR_BINARY = process.env.STELLAR_BINARY_PATH || 'stellar';

// A whole number from 1 up; anything else is 1.
function atLeastOne(value) {
  const number = Number(value);
  return Number.isSafeInteger(number) && number > 0 ? number : 1;
}

// How many runs may go at once, per network. On Testnet the CLI drives seven
// accounts by name, and two runs on the same accounts race for transaction
// sequence numbers and report failures that say nothing about the vault, so
// every slot has seven accounts of its own. That, and never two Testnet runs on
// one vault (`sameInputs`), are correctness requirements, not tuning.
const TESTNET_SLOTS = atLeastOne(process.env.TESTNET_SLOTS);
const MAINNET_SLOTS = atLeastOne(process.env.MAINNET_SLOTS);
// How many people may share one address, such as a room on one Wi-Fi. The limits
// per address are for one person and are multiplied by this.
const VISITORS_PER_ADDRESS = atLeastOne(process.env.VISITORS_PER_ADDRESS);
// The most calls a second to the Mainnet RPC, over all runs together. One run
// alone makes about 4. The public RPC blocked for 10 s after about 60 calls in
// 9 s (docs/concurrent-runs.md).
const MAINNET_RPC_PER_SECOND = Number(process.env.MAINNET_RPC_PER_SECOND) > 0 ? Number(process.env.MAINNET_RPC_PER_SECOND) : 4;
// Where the accounts of the Testnet slots after the first are kept, one folder
// per slot. Testnet keys only.
const SLOTS_HOME = process.env.TESTNET_SLOTS_HOME || path.join(os.homedir(), '.aegis-vault');
// Wait before the accounts of a slot are tried again; doubles up to the maximum.
const SLOT_RETRY_MS = Number(process.env.TESTNET_SLOT_RETRY_MS) || 60 * 1000;
const SLOT_RETRY_MAX_MS = 15 * 60 * 1000;
// If a run somehow never reports back, release the queue anyway rather than
// stalling every job behind it. Comfortably past the CLI's own timeout, which
// kills the subprocess and makes it report back normally.
const QUEUE_STALL_GUARD_MS = CHECK_TIMEOUT_MS + 30 * 1000;
const ALLOWED_ORIGINS = (process.env.ALLOWED_ORIGINS || 'https://skybreak1927.github.io')
  .split(',')
  .map((origin) => origin.trim())
  .filter(Boolean);

// How a finished run is reported when it did not produce check results. The
// response keeps `status: 'error'` and the same `error` text as before, so an
// older client is unaffected; the HTTP status and the fields `error_kind`,
// `retryable` and (for a vault the checker does not support) `preflight` are
// additive.
const ERROR_KINDS = {
  // The run worked and the answer is about the vault: it is not a SEP-56 vault
  // the checks can run on. Not a server failure, hence 200.
  vault_not_supported: { http: 200, retryable: false },
  // The Testnet RPC could not be reached during preflight (CLI code
  // `rpc_unavailable`). Says nothing about the vault; try again later.
  network_unavailable: { http: 503, retryable: true },
  // This server has no Mainnet RPC (AEGIS_MAINNET_RPC_URL is not set).
  mainnet_unavailable: { http: 503, retryable: false },
  // The checker itself is not set up right (no `stellar`, missing identities,
  // a network entry that points elsewhere, the process could not start).
  checker_unavailable: { http: 500, retryable: false },
  // The whole run took longer than CHECK_TIMEOUT_MS and was stopped.
  timeout: { http: 504, retryable: true },
  // The CLI ended without output the server can read.
  bad_output: { http: 500, retryable: false },
};

// CLI preflight codes that mean "this address is not a vault the checks can
// run on". Every other preflight code is about the checker or the network.
const VAULT_NOT_SUPPORTED_CODES = new Set(['unsupported_interface', 'vault_not_a_contract', 'vault_address_malformed']);

// Reason codes of INCONCLUSIVE rows caused by the RPC or the network, counted
// in `notice.network_inconclusive` of a completed job.
const NETWORK_REASON_CODES = new Set(['network_error', 'rpc_timeout', 'rpc_rate_limited']);

// Longest stretch of CLI stderr kept in an error message.
const STDERR_LIMIT = 2000;

function errorKindOfPreflight(code) {
  if (VAULT_NOT_SUPPORTED_CODES.has(code)) return 'vault_not_supported';
  if (code === 'rpc_unavailable') return 'network_unavailable';
  if (code === 'mainnet_rpc_missing') return 'mainnet_unavailable';
  return 'checker_unavailable';
}

function truncate(text, limit) {
  return text.length > limit ? `${text.slice(0, limit)} [truncated]` : text;
}

// The job fields of a run that ended without check results.
function failure(kind, error, extra) {
  return { status: 'error', error, error_kind: kind, retryable: ERROR_KINDS[kind].retryable, ...extra };
}

// Counts the INCONCLUSIVE rows of a finished run that the network caused.
function networkInconclusive(result) {
  return result.filter((row) => row && row.status === 'INCONCLUSIVE' && NETWORK_REASON_CODES.has(row.reason_code)).length;
}

// The Mainnet RPC endpoint, or undefined. Its path or query can hold a provider
// key, so it is never logged and is removed from every text sent to a client.
function mainnetRpcUrl() {
  return (process.env.AEGIS_MAINNET_RPC_URL || '').trim() || undefined;
}

// What a Mainnet run gets in its place: a local address that keeps all runs
// together under MAINNET_RPC_PER_SECOND.
const rpcGateway = createRpcGateway({ upstream: mainnetRpcUrl, perSecond: MAINNET_RPC_PER_SECOND });
let rpcGatewayUrl;
rpcGateway.listen().then(
  (url) => {
    rpcGatewayUrl = url;
  },
  (error) => console.error(`the local address for the Mainnet RPC could not be opened: ${error.message}`)
);

function withoutRpcUrl(text) {
  return [mainnetRpcUrl(), rpcGatewayUrl].filter(Boolean).reduce((out, url) => out.split(url).join('[Mainnet RPC]'), text);
}

// A public key that belongs to nobody, for the simulated calls of one Mainnet
// run. The private half is dropped here and never leaves this function.
function throwawayPublicKey() {
  const { publicKey } = generateKeyPairSync('ed25519');
  return encodeAddress('G', publicKey.export({ type: 'spki', format: 'der' }).subarray(-32));
}

// The CLI arguments of one run. Everything in it is validated or made here.
function cliArgs({ vault, network, depositor, holder, statusFilePath }) {
  const args = [
    '--vault', vault,
    '--output', 'json',
    '--status-file', statusFilePath,
    '--summary-file', summaryPathFor(statusFilePath),
  ];
  if (network !== 'mainnet') return args;
  // Read-only: the CLI signs and sends nothing on Mainnet. The security checks
  // would send transactions on Testnet, to a copy of the vault's code, which
  // costs thousands of Testnet XLM; a run from the web always leaves them out.
  args.push(
    '--network', 'mainnet',
    '--rpc-url', rpcGatewayUrl,
    '--source-address', throwawayPublicKey(),
    '--skip-security-copy'
  );
  if (depositor) args.push('--depositor', depositor);
  if (holder) args.push('--holder', holder);
  return args;
}

// Where the CLI's --status-file JSON snapshots (one per in-flight job) are
// written. Created up front so the first job doesn't race directory
// creation with its own spawn.
const STATUS_DIR = path.join(os.tmpdir(), 'aegis-vault-status');
fs.mkdirSync(STATUS_DIR, { recursive: true });

// Which build produced the results, sent with every completed job so a report
// can say what ran. The version comes from the CLI itself (`--version`); the
// commit from Render's RENDER_GIT_COMMIT when present. Either is null when
// unknown (an older CLI without --version, or a host that sets no commit).
// On Windows a `.cmd` or `.bat` file (the fake CLI in server/test) can only be
// started through the shell, as one command line. The arguments here are
// validated addresses, the configured RPC URL and values the server builds, so
// quoting each one is enough.
function commandFor(binary, args) {
  if (process.platform !== 'win32' || !/\.(cmd|bat)$/i.test(binary)) return { file: binary, args, options: {} };
  const quote = (value) => `"${String(value).replace(/"/g, '')}"`;
  return { file: [binary, ...args].map(quote).join(' '), args: [], options: { shell: true } };
}

const cliCommand = (args) => commandFor(CLI_BINARY, args);

// Stops the CLI together with the `stellar` processes it started: one left
// behind could still send a transaction after the vault and the accounts have
// been given to the next run. Elsewhere than on Windows the CLI leads a process
// group of its own (`detached` in runCheckJob).
function stopCli(child) {
  if (!child.pid) return;
  if (process.platform === 'win32') {
    spawnSync('taskkill', ['/pid', String(child.pid), '/T', '/F'], { stdio: 'ignore' });
    return;
  }
  try {
    process.kill(-child.pid, 'SIGKILL');
  } catch {
    child.kill('SIGKILL');
  }
}

function readCliVersion() {
  try {
    const command = cliCommand(['--version']);
    const out = spawnSync(command.file, command.args, { encoding: 'utf8', timeout: 5000, ...command.options });
    if (out.status !== 0) return null;
    const match = /(\d+\.\d+\.\d+\S*)/.exec(out.stdout || '');
    return match ? match[1] : null;
  } catch {
    return null;
  }
}
const BUILD_META = {
  cli_version: readCliVersion(),
  cli_commit: (process.env.RENDER_GIT_COMMIT || '').slice(0, 7) || null,
};
console.log(`Build: cli_version=${BUILD_META.cli_version} cli_commit=${BUILD_META.cli_commit}`);

// Off unless RECORDING_ENABLED is 'true' and the database is configured.
const recorder = createRecorder({ env: process.env });

// In-memory job store: jobId -> { status: 'processing'|'complete'|'error',
// result?, checks?, error?, createdAt, statusFilePath }. Fine for this
// scale — a single instance, no need to survive restarts, and swept on a
// timer below.
const jobs = new Map();

// One lane per network. They do not wait for each other: a Mainnet run from here
// signs nothing and uses none of the testnet accounts. The first Testnet slot
// uses the accounts of docker-entrypoint.sh; the others open one by one, once
// their own accounts are ready (`openSlots`).
const testnetSlots = Array.from({ length: TESTNET_SLOTS }, (_, i) => {
  if (i === 0) return { id: 1, ready: true };
  const home = path.join(SLOTS_HOME, `testnet-slot-${i + 1}`);
  return { id: i + 1, ready: false, home, env: accountsEnv(home) };
});
const lanes = {
  testnet: createLane(testnetSlots),
  mainnet: createLane(Array.from({ length: MAINNET_SLOTS }, (_, i) => ({ id: i + 1, ready: true }))),
};

// Two requests to one lane that would start the same run. The second one joins
// the first. On Testnet only the vault can differ, so two Testnet runs never
// share a vault: the checks compare the vault's totals before and after their
// own transactions, and a second run on it makes both report failures that are
// not there.
const sameInputs = (a, b) => ['vault', 'depositor', 'holder'].every((name) => a[name] === b[name]);

// Visitors are told apart by a hash of their address under a key that is never
// written down and ends with this process, so no address is stored.
const VISITOR_KEY = randomBytes(32);
function visitorOf(req) {
  return createHmac('sha256', VISITOR_KEY).update(String(req.ip)).digest('base64');
}

// Starts every job that can start now. Called when a job is queued, every time
// one finishes and when a slot opens, so the queue keeps moving on its own.
function pump(lane) {
  for (let started = lane.next(); started; started = lane.next()) startRun(lane, started);
}

function startRun(lane, { slot, job }) {
  let released = false;
  const release = (why) => {
    if (released) return;
    released = true;
    clearTimeout(stallGuard);
    // Frees the vault and the visitor too: both are held by the job in the slot.
    lane.release(slot);
    if (job.recorded) recorder.finished(job.jobId, jobs.get(job.jobId), BUILD_META);
    if (why) console.log(`[${new Date().toISOString()}] [job ${job.jobId}] slot ${slot.id} released: ${why}`);
    pump(lane);
  };

  // The guard only fires if the run never reports back at all; a run that
  // ends -- including by its own timeout -- releases the slot itself.
  // Its job is ended here, because only an ended job is ever swept.
  const stallGuard = setTimeout(() => {
    jobs.set(job.jobId, {
      ...jobs.get(job.jobId),
      ...failure('timeout', 'Check timed out.'),
      createdAt: Date.now(),
    });
    release('stall guard fired');
  }, QUEUE_STALL_GUARD_MS);
  stallGuard.unref();

  runCheckJob(job.jobId, job, slot, () => release(null));
}

// Opens the other Testnet slots one by one, each once its accounts exist and hold
// XLM. Until then the server runs on the slots it has. A slot that cannot be
// opened is tried again before the next one: the cause, mostly Friendbot, would
// be the same.
async function openSlots() {
  for (const slot of testnetSlots.filter(({ ready }) => !ready)) {
    const log = (msg) => console.log(`[${new Date().toISOString()}] testnet slot ${slot.id}: ${msg}`);
    for (let delay = SLOT_RETRY_MS; !slot.ready; delay = Math.min(delay * 2, SLOT_RETRY_MAX_MS)) {
      try {
        await prepareAccounts(slot.home, (args) => commandFor(STELLAR_BINARY, args));
        slot.ready = true;
      } catch (error) {
        log(`not open, ${error.message}; next try in ${Math.round(delay / 1000)} s`);
        await new Promise((resolve) => setTimeout(resolve, delay).unref());
      }
    }
    log('accounts ready, slot open');
    pump(lanes.testnet);
  }
}

setInterval(() => {
  const cutoff = Date.now() - JOB_MAX_AGE_MS;
  for (const [jobId, job] of jobs) {
    // A job that waits or runs is kept however old it is: its client is still
    // polling for it.
    if (job.status !== 'processing' && job.createdAt < cutoff) {
      jobs.delete(jobId);
      if (job.statusFilePath) {
        fsp.unlink(job.statusFilePath).catch(() => {});
        fsp.unlink(summaryPathFor(job.statusFilePath)).catch(() => {});
      }
    }
  }
}, JOB_SWEEP_INTERVAL_MS).unref();

const app = express();

// Render (and most PaaS hosts) sit behind a reverse proxy, so req.ip needs
// the X-Forwarded-For chain to reflect the real client IP for rate limiting.
// On Render the chain seen by this app is `client, Cloudflare edge, Render
// internal proxy` and the socket peer is one more internal hop (confirmed in
// the production logs on 2026-10-11). `1` therefore resolved req.ip to an
// internal 10.x address shared by many visitors, so two people on different
// networks could block each other (429). Trusting three hops yields the client.
app.set('trust proxy', 3);

app.use(
  cors({
    origin: ALLOWED_ORIGINS,
    methods: ['GET', 'POST'],
  })
);

app.use(express.json());

const checkLimiter = rateLimit({
  windowMs: 60 * 1000,
  max: 5 * VISITORS_PER_ADDRESS,
  keyGenerator: visitorOf,
  standardHeaders: true,
  legacyHeaders: false,
  message: { error: `Too many requests — limit is ${5 * VISITORS_PER_ADDRESS} per minute per IP. Please try again shortly.` },
});

app.get('/health', (_req, res) => {
  const body = { status: 'ok' };
  // Only with more than one slot configured: how many have opened.
  if (TESTNET_SLOTS > 1) body.testnet_slots = { configured: TESTNET_SLOTS, ready: testnetSlots.filter((slot) => slot.ready).length };
  res.json(body);
});

// Whether checks and visits are recorded. The web shows its notice only when they
// are, and only a request from a page that shows it is recorded.
app.get('/api/recording', (_req, res) => res.set('cache-control', 'no-store').json({ enabled: recorder.enabled }));

const visitLimiter = rateLimit({
  windowMs: 60 * 1000,
  max: 60 * VISITORS_PER_ADDRESS,
  keyGenerator: visitorOf,
  standardHeaders: false,
  legacyHeaders: false,
});

// Sent as text, because a page that is being closed cannot wait for the extra
// request a browser makes before it sends JSON to another site. Always the same
// answer: the page has no use for another one.
app.post('/api/visit', visitLimiter, express.text({ type: () => true, limit: '2kb' }), (req, res) => {
  const row = recorder.enabled && visitOf(req.body, req.headers);
  if (row) recorder.visited(row);
  res.status(204).end();
});

// Reads and parses a CLI --status-file snapshot, returning its `checks`
// array or null if the file doesn't exist yet (e.g. a brief race right
// after the job was created, before the CLI's first write) or can't be
// parsed. Never throws.
async function readStatusFile(statusFilePath) {
  try {
    const raw = await fsp.readFile(statusFilePath, 'utf8');
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed.checks) ? parsed.checks : null;
  } catch {
    return null;
  }
}

// Where the CLI's --summary-file of the same job goes, next to its status file.
function summaryPathFor(statusFilePath) {
  return statusFilePath.replace(/\.json$/, '.summary.json');
}

// Reads the vault summary of a job, or undefined when the CLI did not write one
// (it only does so once preflight has passed) or it cannot be read. Never
// throws: the summary is extra information and never decides an outcome.
async function readSummaryFile(statusFilePath) {
  try {
    const parsed = JSON.parse(await fsp.readFile(summaryPathFor(statusFilePath), 'utf8'));
    return parsed && typeof parsed === 'object' && !Array.isArray(parsed) ? parsed : undefined;
  } catch {
    return undefined;
  }
}

// Runs the CLI in the background for one queued request and writes the outcome
// into `jobs.get(jobId)` — never touches `res`, since the HTTP response for
// this job was already sent by the time this settles.
function runCheckJob(jobId, request, slot, onFinished) {
  const { vault, network, statusFilePath } = request;
  const startedAt = Date.now();
  // Called exactly once, from every path this function can leave by, so the
  // queue advances whether the run succeeded, failed, timed out, or never
  // started at all.
  let reported = false;
  const finished = () => {
    if (reported) return;
    reported = true;
    if (onFinished) onFinished();
  };
  const elapsed = () => `${Date.now() - startedAt}ms`;
  const log = (msg) => console.log(`[${new Date().toISOString()}] [job ${jobId}] ${withoutRpcUrl(msg)}`);

  log(`started for vault=${vault} network=${network} slot=${slot.id}`);
  jobs.set(jobId, { ...jobs.get(jobId), startedAt });

  let child;
  try {
    const command = cliCommand(cliArgs(request));
    child = spawn(command.file, command.args, {
      ...command.options,
      detached: process.platform !== 'win32',
      ...(slot.env && { env: { ...process.env, ...slot.env } }),
    });
  } catch (spawnError) {
    log(`spawn threw: ${spawnError.message}`);
    jobs.set(jobId, {
      ...jobs.get(jobId),
      ...failure('checker_unavailable', 'Failed to start check process.'),
      createdAt: startedAt,
    });
    finished();
    return;
  }
  log(`subprocess spawned (pid=${child.pid})`);

  let stdout = '';
  let stderr = '';
  let settled = false;
  let timedOut = false;

  // NOTE on what this logging can and can't show: the CLI runs all 11
  // checks in-process and only writes to stdout once, at the very end — a
  // stdout 'data' event firing means the *entire* run just completed, not
  // that one check completed. What it does tell us is whether the process
  // is still alive-but-silent when the timeout fires (a true hang) versus
  // whether it finishes (however slowly) before that.
  child.stdout.on('data', (chunk) => {
    stdout += chunk;
    log(`stdout: ${chunk.length} bytes received at ${elapsed()}`);
  });

  child.stderr.on('data', (chunk) => {
    stderr += chunk;
    log(`stderr: ${chunk.length} bytes received at ${elapsed()} — ${chunk.toString().trim().slice(0, 500)}`);
  });

  const timer = setTimeout(() => {
    timedOut = true;
    log(`TIMEOUT — no completed process after ${elapsed()} (limit ${CHECK_TIMEOUT_MS}ms), killing pid=${child.pid}`);
    stopCli(child);
  }, CHECK_TIMEOUT_MS);

  child.on('error', (error) => {
    if (settled) return;
    settled = true;
    clearTimeout(timer);
    log(`subprocess failed to start at ${elapsed()}: ${error.message}`);
    jobs.set(jobId, {
      ...jobs.get(jobId),
      ...failure('checker_unavailable', 'Failed to start check process.'),
      createdAt: startedAt,
      statusFilePath,
    });
    finished();
  });

  child.on('close', async (code, signal) => {
    if (settled) return;
    settled = true;
    clearTimeout(timer);
    log(`subprocess closed at ${elapsed()} (exitCode=${code}, signal=${signal})`);
    if (network === 'mainnet') log(`Mainnet RPC since the server started: ${rpcGateway.count.sent} calls, ${rpcGateway.count.limited} answered with 429`);

    if (timedOut) {
      // What had finished before the run was stopped, from the status file.
      const checks = await readStatusFile(statusFilePath);
      jobs.set(jobId, {
        ...jobs.get(jobId),
        ...failure('timeout', 'Check timed out.', { checks }),
        createdAt: startedAt,
        statusFilePath,
      });
      finished();
      return;
    }

    // The server does not use the CLI's exit code to decide the outcome. As
    // long as stdout parses as JSON, the job counts as a success. The exit
    // codes 0, 1 and 3 (check results) and 2 (a prerequisite failed, which
    // prints an error object that is handled just below) do not change this.
    if (stdout) {
      try {
        const result = JSON.parse(stdout);

        // A missing prerequisite (no `stellar`, a missing identity, an
        // address that is not a contract) makes the CLI print one error
        // object instead of the array of check results, and exit 2. Without
        // this branch that object would be stored as a 'complete' job whose
        // `result` has no checks in it, and the page would say "Done." over
        // an empty list rather than telling anyone what went wrong.
        if (!Array.isArray(result)) {
          if (!result || typeof result !== 'object' || result.error !== 'preflight_failed') {
            throw new Error('neither an array of check results nor a preflight object');
          }
          const { code, problem, fix } = result;
          log(`CLI reported a prerequisite failure: ${code}`);
          const kind = errorKindOfPreflight(code);
          const extra = {};
          if (kind === 'vault_not_supported') {
            extra.preflight = { code, problem, fix };
            if (Array.isArray(result.missing_functions)) extra.preflight.missing_functions = result.missing_functions;
            const summary = await readSummaryFile(statusFilePath);
            if (summary) extra.summary = summary;
          }
          jobs.set(jobId, {
            ...jobs.get(jobId),
            ...failure(
              kind,
              withoutRpcUrl([problem, fix].filter(Boolean).join(' ')) || 'The checker could not run: prerequisites are not met.',
              extra
            ),
            createdAt: startedAt,
            statusFilePath,
          });
          finished();
          return;
        }

        log(`parsed ${result.length} check results successfully`);
        // Cache the final per-check status snapshot too (best-effort — the
        // authoritative outcome is `result`, parsed straight from the
        // CLI's own stdout above; `checks` is read back from the same
        // file GET already polls during 'processing', purely so a client
        // that was rendering the granular list doesn't lose it on the
        // final poll).
        const checks = await readStatusFile(statusFilePath);
        const summary = await readSummaryFile(statusFilePath);
        // INCONCLUSIVE rows the RPC or network caused: the run is complete,
        // but those checks say nothing about the vault.
        const inconclusive = networkInconclusive(result);
        jobs.set(jobId, {
          ...jobs.get(jobId),
          status: 'complete',
          result,
          checks,
          summary,
          notice: inconclusive > 0 ? { network_inconclusive: inconclusive } : undefined,
          createdAt: startedAt,
          statusFilePath,
        });
        finished();
        return;
      } catch (parseError) {
        log(`failed to parse stdout as JSON: ${parseError.message}`);
      }
    }

    jobs.set(jobId, {
      ...jobs.get(jobId),
      ...failure('bad_output', truncate(withoutRpcUrl(stderr || `process exited with code ${code}`).trim(), STDERR_LIMIT)),
      createdAt: startedAt,
      statusFilePath,
    });
    finished();
  });
}

app.post('/api/check', checkLimiter, (req, res) => {
  const body = req.body || {};

  // First, before anything could store, log or repeat the input.
  if (containsSecret(body)) return res.status(400).json({ error: SECRET_MESSAGE, error_kind: 'secret_refused' });

  const { vault, network = 'testnet' } = body;
  if (!isAddress('C', vault)) {
    return res.status(400).json({
      error: 'Invalid "vault" field — expected a Stellar contract address (starts with "C", 56 characters) with a correct checksum. Check it for a typing error.',
    });
  }
  if (network !== 'testnet' && network !== 'mainnet') {
    return res.status(400).json({ error: 'Invalid "network" field — expected "testnet" or "mainnet".' });
  }
  const accounts = {};
  for (const name of ['depositor', 'holder']) {
    const value = body[name];
    if (value === undefined || value === null || value === '') continue;
    if (network !== 'mainnet') {
      return res.status(400).json({ error: `The "${name}" field is for "network": "mainnet" only.` });
    }
    if (!isAddress('G', value)) {
      return res.status(400).json({
        error: `Invalid "${name}" field — expected a public account address (starts with "G", 56 characters) with a correct checksum.`,
      });
    }
    accounts[name] = value;
  }

  // What is recorded of this request. Nothing, unless the page it came from said
  // so to the visitor (`recording_notice`).
  const noticed = recorder.enabled && body.recording_notice === true;
  const from = noticed && {
    token: /^Bearer (\S+)$/.exec(req.get('authorization') || '')?.[1],
    session: isUuid(body.session) && !asksForPrivacy(req.headers) ? body.session : null,
  };
  const turnedAway = (reason) => noticed && recorder.refused({ network, reason, ...from });
  const accepted = (job, joined) => {
    if (!noticed) return;
    recorder.requested({ job, first: !job.recorded, joined, ...from });
    job.recorded = true;
  };

  if (network === 'mainnet' && !(mainnetRpcUrl() && rpcGatewayUrl)) {
    turnedAway('mainnet_unavailable');
    return res
      .status(ERROR_KINDS.mainnet_unavailable.http)
      .json(failure('mainnet_unavailable', 'Mainnet checks are not set up on this server.'));
  }

  // Queue fields of a job that waits; `status` stays 'processing' either way, so
  // a client that knows nothing about queueing behaves exactly as before.
  // `network` tells a client that this server understood the field: an older
  // one ignores it and would run on Testnet.
  const lane = lanes[network];
  const answer = (jobId, extra) => {
    const place = lane.place(jobId);
    res.status(202).json({ jobId, status: 'processing', network, ...extra, ...(place && { queued: true, ...place }) });
  };

  // The same check is already going or waiting: this visitor follows that one.
  // It takes no slot, so it counts towards no limit but the request rate. A run
  // that has ended is never used again.
  const request = { vault, network, ...accounts };
  const same = lane.jobs().find((job) => sameInputs(job, request));
  if (same) {
    const { startedAt } = jobs.get(same.jobId);
    accepted(same, true);
    return answer(same.jobId, { joined: true, ...(startedAt && { started_at: new Date(startedAt).toISOString() }) });
  }

  // `req.ip` is the real client address because of the `trust proxy` setting
  // above; without it every visitor behind the platform's proxy would look like
  // one caller and the first of them would lock everyone else out.
  const visitor = visitorOf(req);
  const held = Object.values(lanes).flatMap((each) => each.jobs()).filter((job) => job.visitor === visitor);
  if (held.length >= VISITORS_PER_ADDRESS) {
    turnedAway('already_running');
    return res.status(429).json({
      error:
        VISITORS_PER_ADDRESS === 1
          ? 'You already have a check running. Wait for it to finish before starting another.'
          : `${held.length} checks from your network address are already running. Wait for one to finish before starting another.`,
      jobId: held[0].jobId,
    });
  }

  if (lane.isFull()) {
    turnedAway('queue_full');
    return res.status(503).json({
      error: 'The checker is busy — too many checks are already waiting. Please try again in a few minutes.',
      error_kind: 'queue_full',
      retryable: true,
    });
  }

  const jobId = randomUUID();
  const statusFilePath = path.join(STATUS_DIR, `${jobId}.json`);
  const createdAt = Date.now();
  jobs.set(jobId, { status: 'processing', createdAt, statusFilePath, network });

  // Queued rather than started directly, so that the lane decides what may run.
  // `pump` starts this one immediately when a slot is free, which is the common
  // case.
  const job = { jobId, ...request, statusFilePath, visitor, createdAt };
  lane.add(job);
  // Before the run can end, so that its end is stored too.
  accepted(job, false);
  pump(lane);
  return answer(jobId);
});

app.get('/api/check/:jobId', async (req, res) => {
  const job = jobs.get(req.params.jobId);

  if (!job) {
    return res.status(404).json({ error: 'Unknown job ID (it may have expired).' });
  }

  if (job.status === 'processing') {
    // Best-effort: the granular per-check list from the CLI's
    // --status-file. Right after the job is created there's a brief window
    // before the CLI has written anything yet, so `checks` may be absent
    // for the first poll or two — callers should treat a missing `checks`
    // field the same as an all-"pending" list, not an error.
    const checks = await readStatusFile(job.statusFilePath);
    const body = { status: 'processing' };
    if (checks) body.checks = checks;
    // A job that has not started yet says so alongside the unchanged
    // 'processing' status, so an older client simply keeps polling.
    const place = lanes[job.network].place(req.params.jobId);
    if (place) Object.assign(body, { queued: true, ...place });
    return res.json(body);
  }

  if (job.status === 'error') {
    // `error_kind` picks the HTTP status; a job without one (none is stored
    // that way today) keeps the old 502.
    const kind = ERROR_KINDS[job.error_kind];
    const body = { status: 'error', error: job.error, checks: job.checks };
    if (kind) {
      body.error_kind = job.error_kind;
      body.retryable = job.retryable;
      if (job.preflight) body.preflight = job.preflight;
      if (job.summary) body.summary = job.summary;
    }
    return res.status(kind ? kind.http : 502).json(body);
  }

  const body = { status: 'complete', result: job.result, checks: job.checks, meta: BUILD_META };
  if (job.notice) body.notice = job.notice;
  // The vault summary read before the checks, when the CLI wrote one. Additive.
  if (job.summary) body.summary = job.summary;
  return res.json(body);
});

// A body that cannot be read. Express's own handler would log the parser's
// message, which can quote the input.
app.use((error, _req, res, next) => {
  if (res.headersSent) return next(error);
  const status = error.status >= 400 && error.status < 500 ? error.status : 500;
  if (status === 500) console.error(`[${new Date().toISOString()}] request failed: ${error.name}`);
  return res.status(status).json({ error: status === 500 ? 'Internal server error.' : 'The request body could not be read as JSON.' });
});

if (require.main === module) {
  app.listen(PORT, () => {
    console.log(`Aegis Vault server listening on port ${PORT}`);
    console.log(
      `Recording: ${recorder.enabled ? 'on' : 'off'}. Slots: testnet=${TESTNET_SLOTS} mainnet=${MAINNET_SLOTS}; visitors per address: ${VISITORS_PER_ADDRESS}; Mainnet RPC: ${MAINNET_RPC_PER_SECOND} calls per second`
    );
    openSlots();
  });
}

module.exports = { app };
