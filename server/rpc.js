// A local address in front of the Mainnet RPC. Every Mainnet run is given this
// address, so all of them together stay under one rate, however many go at once:
// a public RPC answers HTTP 429 when it is asked too often, and the checks that
// hit it would end without a result.
const http = require('http');

// The CLI stops a command after this long.
const COMMAND_LIMIT_MS = 60 * 1000;
// How long a call that is answered with 429 is tried again, so that the CLI
// still gets that answer in time.
const CALL_LIMIT_MS = 45 * 1000;
// Pause after a 429 that names no time of its own, and after a failed
// connection; doubles per attempt.
const FIRST_PAUSE_MS = 1000;
const LONGEST_PAUSE_MS = 10 * 1000;
// `stellar` reads the network and the contract's code again for every command:
// half of a run's calls. Their answers are kept this long. Simulations, which
// carry every value a check compares, are always sent.
const KEPT_METHODS = new Set(['getNetwork', 'getLedgerEntries']);
const KEEP_MS = 10 * 1000;
// Headers of one connection, and the ones fetch sets itself.
const OWN_HEADERS = new Set(['host', 'connection', 'content-length', 'transfer-encoding', 'accept-encoding', 'expect']);

function methodOf(body) {
  try {
    return JSON.parse(body).method;
  } catch {
    return undefined;
  }
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/**
 * Returns `{ listen, count }`. `listen()` resolves with the local address;
 * `count` holds the calls sent, and how many of them were answered with 429.
 * `perSecond` is the most calls sent to `upstream()` in a second. Nothing of the
 * upstream address is ever logged or sent to the caller.
 */
function createRpcGateway({ upstream, perSecond }) {
  const count = { sent: 0, limited: 0 };
  // When the next call may be sent, and until when the RPC refuses every call.
  let free = 0;
  let blockedUntil = 0;
  // Call -> the promise of its answer.
  const kept = new Map();

  /** Resolves when the caller may send. Turns are given in order of arrival. */
  async function turn() {
    do {
      const at = Math.max(Date.now(), free, blockedUntil);
      free = at + 1000 / perSecond;
      await sleep(at - Date.now());
      // A 429 may have come while this call waited.
    } while (Date.now() < blockedUntil);
  }

  /**
   * Sends one call until it is answered with something other than 429, and
   * returns the last answer when time is up. A connection that failed is tried
   * again until `signal` ends it: the CLI then reports a timeout, as it is.
   */
  async function send(body, headers, signal) {
    const deadline = Date.now() + CALL_LIMIT_MS;
    for (let pause = FIRST_PAUSE_MS; ; pause = Math.min(pause * 2, LONGEST_PAUSE_MS)) {
      await turn();
      signal.throwIfAborted();
      count.sent += 1;
      try {
        const res = await fetch(upstream(), { method: 'POST', headers, body, signal });
        const answer = { status: res.status, type: res.headers.get('content-type') || 'application/json', body: Buffer.from(await res.arrayBuffer()) };
        if (answer.status !== 429) return answer;
        count.limited += 1;
        const wait = Math.min(Number(res.headers.get('retry-after')) * 1000 || pause, LONGEST_PAUSE_MS);
        if (Date.now() + wait > deadline) return answer;
        blockedUntil = Math.max(blockedUntil, Date.now() + wait);
      } catch {
        signal.throwIfAborted();
        await sleep(pause);
      }
    }
  }

  /** The same, for a call that is kept: callers that ask together share one call. Only good answers stay. */
  function sendKept(body, headers) {
    const key = body.toString();
    if (!kept.has(key)) {
      const forget = () => kept.delete(key);
      const answer = send(body, headers, AbortSignal.timeout(COMMAND_LIMIT_MS));
      kept.set(key, answer);
      answer.then(({ status }) => (status === 200 ? setTimeout(forget, KEEP_MS).unref() : forget()), forget);
    }
    return kept.get(key);
  }

  const server = http.createServer(async (req, res) => {
    // The CLI stops a command that takes too long; its call ends with it.
    const gone = new AbortController();
    res.on('close', () => gone.abort());
    try {
      const chunks = [];
      for await (const chunk of req) chunks.push(chunk);
      const body = Buffer.concat(chunks);
      // Mainnet is only read. The CLI refuses to send there; so does this.
      if (req.method !== 'POST' || body.includes('sendTransaction')) return res.writeHead(403).end();
      const headers = Object.fromEntries(Object.entries(req.headers).filter(([name]) => !OWN_HEADERS.has(name)));
      const answer = await (KEPT_METHODS.has(methodOf(body)) ? sendKept(body, headers) : send(body, headers, gone.signal));
      return res.writeHead(answer.status, { 'content-type': answer.type }).end(answer.body);
    } catch {
      return res.destroy();
    }
  });
  server.unref();

  return {
    count,
    listen: () =>
      new Promise((resolve, reject) => {
        server.once('error', reject);
        server.listen(0, '127.0.0.1', () => resolve(`http://127.0.0.1:${server.address().port}`));
      }),
  };
}

module.exports = { createRpcGateway };
