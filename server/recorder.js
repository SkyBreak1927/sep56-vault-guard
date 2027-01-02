// Writes checks and page visits to the database, next to the runs and never in
// their way: callers only put a write in a queue and go on. When the database is
// slow or down, writes are dropped and counted. Design: docs/design-admin-panel.md.

const WRITE_LIMIT_MS = 5 * 1000;
const ATTEMPTS = 3;
const FIRST_PAUSE_MS = 1000;
// Writes that may wait. A check makes three, a page view two or more.
const QUEUE_LIMIT = 500;
const LOG_EVERY_MS = 60 * 1000;
// A report is about 15 kB. One that is far larger is left out.
const REPORT_LIMIT = 512 * 1024;

const UUID_RE = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const isUuid = (value) => typeof value === 'string' && UUID_RE.test(value);

// Pages of this site only. The admin panel and the sign-in callback are left out.
const PATH_RE = /^\/[a-z0-9/-]{0,99}$/;
const UNRECORDED_PATH_RE = /^\/(admin|auth)(\/|$)/;
const HOST_RE = /^[a-z0-9.-]{1,253}$/;
const BOT_RE = /bot|crawl|spider|slurp|headless|preview|monitor/i;

/** The kind of device, all that is kept of a user agent; null for a program. */
function deviceOf(userAgent) {
  const text = String(userAgent || '');
  if (!text || BOT_RE.test(text)) return null;
  if (/iPad|Tablet|Android(?!.*Mobile)/i.test(text)) return 'tablet';
  return /Mobi|iPhone/i.test(text) ? 'phone' : 'desktop';
}

/** Whether the browser asks not to be followed (Do Not Track, Global Privacy Control). */
const asksForPrivacy = (headers) => headers.dnt === '1' || headers['sec-gpc'] === '1';

/** The `visits` row of a request to POST /api/visit, or null when it is not one to keep. */
function visitOf(text, headers) {
  if (asksForPrivacy(headers)) return null;
  const device = deviceOf(headers['user-agent']);
  let body;
  try {
    body = JSON.parse(text);
  } catch {
    return null;
  }
  if (!device || !body || !isUuid(body.id) || !isUuid(body.session)) return null;
  if (typeof body.path !== 'string' || !PATH_RE.test(body.path) || UNRECORDED_PATH_RE.test(body.path)) return null;
  const active = Number(body.active_ms);
  const country = headers['cf-ipcountry'];
  return {
    id: body.id,
    session_id: body.session,
    path: body.path,
    active_ms: Number.isFinite(active) ? Math.min(Math.max(Math.round(active), 0), 24 * 60 * 60 * 1000) : 0,
    device,
    // XX is "unknown" and T1 is Tor.
    country: /^[A-Z]{2}$/.test(country || '') && country !== 'XX' ? country : null,
    referrer: typeof body.referrer === 'string' && HOST_RE.test(body.referrer) ? body.referrer : null,
  };
}

/** How a finished job is stored. */
function outcomeOf(job) {
  if (job.status === 'complete') return 'completed';
  if (job.error_kind === 'vault_not_supported') return 'not_supported';
  return job.error_kind === 'timeout' ? 'timeout' : 'failed';
}

function reportOf(job, meta) {
  if (!job.result && !job.preflight) return null;
  const { result, summary, notice, preflight } = job;
  const report = { result, summary, notice, preflight, meta };
  return JSON.stringify(report).length > REPORT_LIMIT ? null : report;
}

/**
 * `env` holds RECORDING_ENABLED, SUPABASE_URL and SUPABASE_SECRET_KEY. Every
 * method returns at once and never throws; without `enabled` none does anything.
 */
function createRecorder({ env, log = console.log }) {
  const url = (env.SUPABASE_URL || '').trim().replace(/\/+$/, '');
  const key = (env.SUPABASE_SECRET_KEY || '').trim();
  const wanted = env.RECORDING_ENABLED === 'true';
  const missing = [!url && 'SUPABASE_URL', !key && 'SUPABASE_SECRET_KEY'].filter(Boolean);
  const enabled = wanted && missing.length === 0;
  if (wanted && !enabled) log(`[recording] off: ${missing.join(' and ')} not set`);

  const queue = [];
  let working = false;
  let dropped = 0;
  let loggedAt = 0;

  function drop(why) {
    dropped += 1;
    if (Date.now() - loggedAt < LOG_EVERY_MS) return;
    loggedAt = Date.now();
    log(`[recording] ${dropped} writes dropped since the server started; the last one: ${why}`);
  }

  const call = (path, { bearer = key, ...options }) =>
    fetch(`${url}${path}`, {
      ...options,
      headers: { apikey: key, authorization: `Bearer ${bearer}`, 'content-type': 'application/json', ...options.headers },
      signal: AbortSignal.timeout(WRITE_LIMIT_MS),
    });

  /** One write. Tried again unless the database itself refused it. */
  async function write(method, path, row, prefer = '') {
    for (let attempt = 1, pause = FIRST_PAUSE_MS; ; attempt += 1, pause *= 2) {
      let why;
      try {
        const res = await call(`/rest/v1/${path}`, { method, headers: { prefer: `return=minimal${prefer}` }, body: JSON.stringify(row) });
        await res.arrayBuffer();
        if (res.ok) return;
        why = `HTTP ${res.status}`;
        if (res.status < 500 && res.status !== 408 && res.status !== 429) attempt = ATTEMPTS;
      } catch (error) {
        why = error.name === 'TimeoutError' ? 'no answer in time' : 'no connection';
      }
      if (attempt >= ATTEMPTS) return drop(why);
      await new Promise((resolve) => setTimeout(resolve, pause).unref());
    }
  }

  /** The user a sign-in token belongs to, asked from Supabase; null when it is not valid. */
  async function userOf(token) {
    if (!token) return null;
    try {
      const res = await call('/auth/v1/user', { bearer: token });
      const user = await res.json();
      return res.ok && isUuid(user.id) ? user.id : null;
    } catch {
      return null;
    }
  }

  // One at a time and in order, so a run is stored before it is completed.
  async function work() {
    if (working) return;
    working = true;
    while (queue.length > 0) {
      try {
        await queue.shift()();
      } catch (error) {
        drop(error.name);
      }
    }
    working = false;
  }

  function add(task) {
    if (!enabled) return;
    if (queue.length >= QUEUE_LIMIT) return drop('too many writes are waiting');
    queue.push(task);
    work();
  }

  return {
    enabled,

    /** A request that starts `job` or joins it. `first`: nothing of this run is stored yet. */
    requested({ job, first, joined, token, session }) {
      const { jobId, network, vault } = job;
      const at = new Date().toISOString();
      const requestedAt = new Date(job.createdAt).toISOString();
      if (first) add(() => write('POST', 'checks', { id: jobId, network, vault, requested_at: requestedAt }, ',resolution=ignore-duplicates'));
      add(async () => {
        const user = await userOf(token);
        await write('POST', 'check_requests', { check_id: jobId, network, joined, user_id: user, session_id: session, requested_at: at });
      });
    },

    /** A request the server turned away. */
    refused({ network, reason, token, session }) {
      const at = new Date().toISOString();
      add(async () => {
        const user = await userOf(token);
        await write('POST', 'check_requests', { network, refused: reason, user_id: user, session_id: session, requested_at: at });
      });
    },

    /**
     * The end of a run. Only changes the row that is there: one that its owner
     * deleted in the meantime must not come back.
     */
    finished(jobId, job, meta) {
      const end = Date.now();
      const iso = (ms) => (ms ? new Date(ms).toISOString() : null);
      const row = {
        started_at: iso(job.startedAt),
        finished_at: iso(end),
        duration_ms: job.startedAt ? end - job.startedAt : null,
        tool_version: meta.cli_version,
        tool_commit: meta.cli_commit,
        outcome: outcomeOf(job),
        error_kind: job.error_kind || null,
        statuses: job.result ? Object.fromEntries(job.result.map(({ name, status }) => [name, status])) : null,
        report: reportOf(job, meta),
      };
      add(() => write('PATCH', `checks?id=eq.${jobId}`, row));
    },

    /** A page view, or a later report of how long it was looked at. */
    visited(row) {
      add(() => write('POST', 'visits?on_conflict=id', row, ',resolution=merge-duplicates'));
    },
  };
}

module.exports = { asksForPrivacy, createRecorder, deviceOf, isUuid, visitOf };
