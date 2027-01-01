const { generateKeyPairSync, randomUUID } = require('crypto');
const { spawn, spawnSync } = require('child_process');
const fs = require('fs');
const fsp = require('fs/promises');
const os = require('os');
const path = require('path');

const express = require('express');
const cors = require('cors');
const rateLimit = require('express-rate-limit');

const { SECRET_MESSAGE, containsSecret, encodeAddress, isAddress } = require('./input');

const PORT = process.env.PORT || 3000;
const CLI_BINARY = process.env.CLI_BINARY_PATH || 'sep56-vault-guard';
const CHECK_TIMEOUT_MS = Number(process.env.CHECK_TIMEOUT_MS) || 280000;
const JOB_MAX_AGE_MS = 10 * 60 * 1000;
const JOB_SWEEP_INTERVAL_MS = 60 * 1000;
// How many jobs may wait behind the one that is running, per network. The CLI
// drives seven shared testnet accounts, so two Testnet runs at once make the
// second one race the first for transaction sequence numbers and report
// failures that say nothing about the vault. One Testnet run at a time is a
// correctness requirement, not tuning.
const QUEUE_MAX = 5;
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

function withoutRpcUrl(text) {
  const url = mainnetRpcUrl();
  return url ? text.split(url).join('[Mainnet RPC]') : text;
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
    '--rpc-url', mainnetRpcUrl(),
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
const CLI_THROUGH_SHELL = process.platform === 'win32' && /\.(cmd|bat)$/i.test(CLI_BINARY);

function cliCommand(args) {
  if (!CLI_THROUGH_SHELL) return { file: CLI_BINARY, args, options: {} };
  const quote = (value) => `"${String(value).replace(/"/g, '')}"`;
  return { file: [CLI_BINARY, ...args].map(quote).join(' '), args: [], options: { shell: true } };
}

// Stops the CLI. Through the Windows shell the CLI is a grandchild, so the
// whole tree is stopped.
function stopCli(child) {
  if (CLI_THROUGH_SHELL && child.pid) {
    spawnSync('taskkill', ['/pid', String(child.pid), '/T', '/F'], { stdio: 'ignore' });
    return;
  }
  child.kill('SIGKILL');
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

// In-memory job store: jobId -> { status: 'processing'|'complete'|'error',
// result?, checks?, error?, createdAt, statusFilePath }. Fine for this
// scale — a single instance, no need to survive restarts, and swept on a
// timer below.
const jobs = new Map();

// One lane per network, each with exactly one CLI run at a time: `running` is
// the jobId executing right now, `queue` holds the ones waiting in arrival
// order. The lanes do not wait for each other: a Mainnet run from here signs
// nothing and uses none of the testnet accounts. `ipHolders` maps a client IP
// to the one job it currently has in flight, over both lanes, so a single
// visitor cannot take a whole queue.
const lanes = {
  testnet: { running: null, queue: [] },
  mainnet: { running: null, queue: [] },
};
const ipHolders = new Map();

// Position a waiting job would be told it is in, 1-based. 0 means it is not
// waiting — either it is running now, or it has already finished.
function queuePosition(lane, jobId) {
  return lane.queue.findIndex((entry) => entry.jobId === jobId) + 1;
}

// Starts the lane's next job if nothing is running in it. Called when a job is
// queued and again every time one finishes, so the queue keeps moving on its
// own.
function pump(lane) {
  if (lane.running || lane.queue.length === 0) return;

  const next = lane.queue.shift();
  lane.running = next.jobId;

  let released = false;
  const release = (why) => {
    if (released) return;
    released = true;
    clearTimeout(stallGuard);
    lane.running = null;
    // The address comes from the queue entry, not from `jobs`: a client must
    // never stay locked out because its job is no longer stored.
    if (ipHolders.get(next.ip) === next.jobId) ipHolders.delete(next.ip);
    if (why) console.log(`[${new Date().toISOString()}] [job ${next.jobId}] queue released: ${why}`);
    pump(lane);
  };

  // The guard only fires if the run never reports back at all; a run that
  // ends -- including by its own timeout -- releases the queue itself.
  // Its job is ended here, because only an ended job is ever swept.
  const stallGuard = setTimeout(() => {
    jobs.set(next.jobId, {
      ...jobs.get(next.jobId),
      ...failure('timeout', 'Check timed out.'),
      createdAt: Date.now(),
    });
    release('stall guard fired');
  }, QUEUE_STALL_GUARD_MS);
  stallGuard.unref();

  runCheckJob(next.jobId, next, () => release(null));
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
  max: 5,
  standardHeaders: true,
  legacyHeaders: false,
  message: { error: 'Too many requests — limit is 5 per minute per IP. Please try again shortly.' },
});

app.get('/health', (_req, res) => {
  res.json({ status: 'ok' });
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
function runCheckJob(jobId, request, onFinished) {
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

  log(`started for vault=${vault} network=${network}`);

  let child;
  try {
    const command = cliCommand(cliArgs(request));
    child = spawn(command.file, command.args, command.options);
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
  if (network === 'mainnet' && !mainnetRpcUrl()) {
    return res
      .status(ERROR_KINDS.mainnet_unavailable.http)
      .json(failure('mainnet_unavailable', 'Mainnet checks are not set up on this server.'));
  }

  // One in-flight job per client. `req.ip` is the real client address
  // because of the `trust proxy` setting above; without it every visitor
  // behind the platform's proxy would look like one caller and the first of
  // them would lock everyone else out.
  const ip = req.ip;
  const held = ipHolders.get(ip);
  if (held) {
    return res.status(429).json({
      error: 'You already have a check running. Wait for it to finish before starting another.',
      jobId: held,
    });
  }

  const lane = lanes[network];
  if (lane.queue.length >= QUEUE_MAX) {
    return res.status(503).json({
      error: 'The checker is busy — too many checks are already waiting. Please try again in a few minutes.',
    });
  }

  const jobId = randomUUID();
  const statusFilePath = path.join(STATUS_DIR, `${jobId}.json`);
  jobs.set(jobId, { status: 'processing', createdAt: Date.now(), statusFilePath, network });
  ipHolders.set(ip, jobId);

  // Queued rather than started directly: the CLI drives seven shared testnet
  // accounts, so a second concurrent Testnet run races the first for
  // transaction sequence numbers and reports failures that are about the
  // collision, not about the vault. `pump` starts this one immediately when
  // nothing else is running in its lane, which is the common case.
  lane.queue.push({ jobId, vault, network, ...accounts, statusFilePath, ip });
  const position = queuePosition(lane, jobId);
  pump(lane);

  // `status` stays 'processing' whether the job started or is waiting, so a
  // client that knows nothing about queueing behaves exactly as before. The
  // queue fields are additive.
  // `network` tells a client that this server understood the field: an older
  // one ignores it and would run on Testnet.
  const reply = { jobId, status: 'processing', network };
  if (lane.running !== jobId) {
    reply.queued = true;
    reply.position = position;
  }
  res.status(202).json(reply);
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
    const position = queuePosition(lanes[job.network], req.params.jobId);
    if (position > 0) {
      body.queued = true;
      body.position = position;
    }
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
  });
}

module.exports = { app };
