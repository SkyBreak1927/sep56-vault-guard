import { code, optional, param, params, table, text } from '../blocks'
import type { DocsPage } from '../types'

export const api: DocsPage = {
  slug: 'api',
  tag: 'Backend',
  title: 'Check API',
  lead: 'The hosted backend runs the CLI for the web checker. A check is started as a job and polled until it completes.',
  sections: [
    {
      id: 'base-url',
      title: 'Base URL',
      blocks: [
        code('text', 'base url', 'https://aegis-vault-backend.onrender.com'),
        text('Browser requests are accepted only from allowed origins (the production web app).'),
      ],
    },
    {
      id: 'post-check',
      title: 'POST /api/check',
      blocks: [
        text('Starts a check. Returns a job id.'),
        params(
          [
            param('vault', 'string', 'Contract address of the vault, starts with `C`, 56 characters.'),
            optional('network', 'string', '`testnet` (default) or `mainnet`. A Mainnet run is read-only and leaves out the 4 security checks.'),
            optional('depositor', 'string', 'Mainnet only. A public address (`G…`) that holds the underlying asset, to simulate `deposit` and `mint`.'),
            optional('holder', 'string', 'Mainnet only. A public address (`G…`) that holds shares of the vault, to simulate `withdraw` and `redeem`.'),
          ],
          'PARAMETERS',
        ),
        text('Never send a secret key. An input that looks like a secret key or a recovery phrase is refused with `400` and not logged.'),
        code(
          'bash',
          'terminal',
          `curl -X POST https://aegis-vault-backend.onrender.com/api/check \\
  -H "Content-Type: application/json" \\
  -d '{"vault":"<CONTRACT_ADDRESS>"}'`,
          'EXAMPLE',
        ),
        table(
          ['Status', 'Body'],
          [
            [
              '`202`',
              '`{ "jobId": "…", "status": "processing", "network": "testnet" }`, plus `"queued": true, "position": N, "wait_reason": "slots_full"` when it is waiting, and `"joined": true, "started_at"?: "…"` when the same check was already in progress',
            ],
            ['`400`', '`{ "error": "…" }`: a field is not valid, for example `vault` is not a contract address'],
            [
              '`429`',
              '`{ "error": "…", "jobId": "…" }` when too many checks from your IP are running; `{ "error": "…" }` after too many requests in a minute',
            ],
            ['`503`', '`{ "error": "…", "error_kind": "queue_full", "retryable": true }`: the queue is full, try again in a few minutes'],
            ['`503`', '`{ "error": "…", "error_kind": "mainnet_unavailable" }`: Mainnet checks are not set up on this server'],
          ],
          'RETURNS',
        ),
      ],
    },
    {
      id: 'get-check',
      title: 'GET /api/check/:jobId',
      blocks: [
        text("Returns the job's progress, then its result."),
        table(
          ['Status', 'Body'],
          [
            ['`200`', '`{ "status": "processing", "checks": [...], "queued"?: true, "position"?: N, "wait_reason"?: "…" }`'],
            [
              '`200`',
              '`{ "status": "complete", "result": [...], "checks": [...], "meta": { "cli_version": "0.6.0", "cli_commit": "…" } }`',
            ],
            [
              '`200`',
              '`"error_kind": "vault_not_supported"`: the address is not a vault the checks can run on. `preflight` holds the CLI\'s explanation. Not retryable',
            ],
            [
              '`500`',
              '`"error_kind": "checker_unavailable"`: the checker on the server is not set up correctly. `"bad_output"`: the run ended without output the server can read. Not retryable',
            ],
            [
              '`503`',
              '`"error_kind": "network_unavailable"`: the RPC could not be reached, retryable. `"mainnet_unavailable"`: Mainnet checks are not set up on this server, not retryable',
            ],
            [
              '`504`',
              '`"error_kind": "timeout"`: the run took too long and was stopped. `checks` holds what was finished. Retryable',
            ],
            ['`404`', '`{ "error": "…" }`: unknown job id, or the job has expired'],
          ],
          'RETURNS',
        ),
        text(
          'A job that ended without results has the body `{ "status": "error", "error": "…", "error_kind": "…", "retryable": true | false, "checks"?: [...] }`. This also applies to the `200` answer with `vault_not_supported`, so read `status` and not only the HTTP code.',
        ),
        text(
          "`checks` is the status file (see Output and exit codes). It can be missing on the first poll or two; treat that as all checks pending. `result` is the CLI's JSON output.",
        ),
      ],
    },
    {
      id: 'health',
      title: 'GET /health',
      blocks: [code('json', 'response', '{ "status": "ok" }')],
    },
  ],
}
