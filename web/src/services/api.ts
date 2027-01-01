import type { CheckStatus } from '@/config/checks'

/**
 * Client for the check-suite backend in server/ (Express, runs the CLI).
 * POST /api/check queues a run and returns a job id; GET /api/check/:jobId
 * reports progress, with `checks` taken from the CLI's --status-file.
 */
const API_BASE = (process.env.NEXT_PUBLIC_API_BASE ?? '').replace(/\/+$/, '')

/** One entry of the CLI's --status-file snapshot. */
export interface ApiCheck {
  id: string
  group: string
  /** Lowercase, but normalized before use; see useCheckRun. */
  status: CheckStatus
  detail: string | null
  /** Machine-readable cause for inconclusive / not_applicable, e.g. `insufficient_token_balance`. */
  reason_code?: string | null
  /** Set on finished checks that did not pass; absent on older backends. */
  reason?: ApiReason | null
}

/** Why a check did not pass: a code and one fixed sentence. */
export interface ApiReason {
  code: string
  message: string
}

/** The CLI's --output json shape, sent as `result` once a job completes. */
export interface ApiLegacyResult {
  name: string
  category: string
  status: 'PASS' | 'FAIL' | 'INCONCLUSIVE' | 'NOT_APPLICABLE'
  detail: string
  reason_code?: string | null
  reason?: ApiReason | null
  /** The error text of a failed call, when the CLI captured one. */
  raw_error?: string | null
}

/** An on-chain amount: the integer, and the same number with its decimals applied when those are known. */
export interface ApiAmount {
  raw: string
  formatted: string | null
}

/**
 * The CLI's --summary-file: what the vault reported before the checks ran. A
 * field that could not be read is null, with the cause under `unavailable`.
 */
export interface ApiVaultSummary {
  vault: string
  network: string
  mode: string
  underlying_asset: string | null
  asset_symbol: string | null
  asset_decimals: number | null
  vault_decimals: number | null
  total_assets: ApiAmount | null
  total_supply: ApiAmount | null
  share_price: ApiAmount | null
  unavailable?: Record<string, string>
}

/** Build info the backend sends with a completed job (absent on older backends). */
export interface ApiMeta {
  cli_version?: string | null
  cli_commit?: string | null
}

/**
 * Why a job ended without results. Sent by newer backends only; an older one
 * sends `status: 'error'` and `error` alone, which stays enough.
 */
export type ApiErrorKind = 'vault_not_supported' | 'network_unavailable' | 'mainnet_unavailable' | 'checker_unavailable' | 'timeout' | 'bad_output'

/** The CLI's preflight answer, sent with `vault_not_supported`. */
export interface ApiPreflight {
  code: string
  problem: string
  fix: string
  missing_functions?: string[]
}

/** Sent with a completed job when some INCONCLUSIVE rows were caused by the RPC or network. */
export interface ApiNotice {
  network_inconclusive?: number
}

export type JobUpdate =
  | { status: 'processing'; checks?: ApiCheck[]; queued?: boolean; position?: number }
  | {
      status: 'complete'
      checks?: ApiCheck[] | null
      result?: ApiLegacyResult[]
      meta?: ApiMeta | null
      notice?: ApiNotice
      summary?: ApiVaultSummary
    }
  | {
      status: 'error'
      error: string
      checks?: ApiCheck[] | null
      error_kind?: ApiErrorKind
      retryable?: boolean
      preflight?: ApiPreflight
      summary?: ApiVaultSummary
    }

export type Network = 'testnet' | 'mainnet'

/** How to run the checks; without it, a normal Testnet run. */
export interface RunOptions {
  network: Network
  /** Mainnet only: public addresses the calls are simulated from. */
  depositor?: string
  holder?: string
}

export class CheckerApiError extends Error {
  /** Set when the backend refused to start the run and said what kind of problem it is. */
  kind?: ApiErrorKind
}

async function request(path: string, init?: RequestInit) {
  if (!API_BASE) throw new CheckerApiError('The checker backend is not configured (NEXT_PUBLIC_API_BASE is unset).')
  let res: Response
  try {
    res = await fetch(`${API_BASE}${path}`, init)
  } catch (err) {
    throw new CheckerApiError(`Could not reach the checker backend: ${(err as Error).message}`)
  }
  const body = await res.json().catch(() => ({}))
  return { ok: res.ok, status: res.status, body }
}

/** Fallback when the response has no JSON `error` (e.g. a proxy or a sleeping host answered). */
function startFailureMessage(status: number) {
  if (status === 429) return 'Too many requests. Wait a moment, then try again.'
  if (status === 503) return 'The checker is busy or unavailable right now. Try again in a few minutes.'
  return 'Failed to start the check.'
}

/** Queues a run; resolves with the job id and, if it is waiting, its queue position. */
export async function startCheck(vault: string, options?: RunOptions): Promise<{ jobId: string; position: number | null }> {
  const { ok, status, body } = await request('/api/check', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(options?.network === 'mainnet' ? { vault, ...options } : { vault }),
  })
  if (!ok || typeof body.jobId !== 'string') {
    const error = new CheckerApiError(body.error || startFailureMessage(status))
    if (body.error_kind === 'mainnet_unavailable') error.kind = body.error_kind
    throw error
  }
  // A backend from before the Mainnet option ignores `network` and runs on Testnet.
  if (options?.network === 'mainnet' && body.network !== 'mainnet') {
    throw new CheckerApiError('This checker backend does not support Mainnet yet. No Mainnet result was produced.')
  }
  return { jobId: body.jobId, position: body.queued ? body.position : null }
}

/** Shown when the backend no longer knows the job: kept 10 minutes, and lost on a server restart. */
export const JOB_EXPIRED_MESSAGE = 'This result has expired. Run the check again.'

/** Fallback when a failed job's response has no JSON `error` (e.g. a gateway answered). */
function jobFailureMessage(status: number) {
  if (status === 503) return 'The checker could not reach the network. Try again in a few minutes.'
  if (status === 504) return 'The check took too long and was stopped. Try again in a few minutes.'
  return 'The check failed for an unknown reason.'
}

/**
 * Polls one job. A run that ended without results (HTTP 200, 500, 502, 503 or
 * 504, with `error` in the body) comes back as `{ status: 'error' }`, not a
 * throw; so does an unknown or expired job (404). `error_kind`, `retryable`,
 * `preflight` and `summary` are passed on when the backend sends them.
 */
export async function getJob(jobId: string): Promise<JobUpdate> {
  const { status, body } = await request(`/api/check/${encodeURIComponent(jobId)}`)
  if (status === 404) return { status: 'error', error: JOB_EXPIRED_MESSAGE }
  if (body.status === 'processing' || body.status === 'complete') return body
  const update: Extract<JobUpdate, { status: 'error' }> = { status: 'error', error: body.error || jobFailureMessage(status), checks: body.checks }
  if (typeof body.error_kind === 'string') update.error_kind = body.error_kind
  if (typeof body.retryable === 'boolean') update.retryable = body.retryable
  if (body.preflight && typeof body.preflight === 'object') update.preflight = body.preflight
  if (body.summary && typeof body.summary === 'object') update.summary = body.summary
  return update
}
