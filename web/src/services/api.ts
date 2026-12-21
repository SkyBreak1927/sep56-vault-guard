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
}

/** The CLI's --output json shape, sent as `result` once a job completes. */
export interface ApiLegacyResult {
  name: string
  category: string
  status: 'PASS' | 'FAIL' | 'INCONCLUSIVE' | 'NOT_APPLICABLE'
  detail: string
  reason_code?: string | null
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
export type ApiErrorKind = 'vault_not_supported' | 'network_unavailable' | 'checker_unavailable' | 'timeout' | 'bad_output'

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
    }
  | {
      status: 'error'
      error: string
      checks?: ApiCheck[] | null
      error_kind?: ApiErrorKind
      retryable?: boolean
      preflight?: ApiPreflight
    }

export class CheckerApiError extends Error {}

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
export async function startCheck(vault: string): Promise<{ jobId: string; position: number | null }> {
  const { ok, status, body } = await request('/api/check', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ vault }),
  })
  if (!ok || typeof body.jobId !== 'string') throw new CheckerApiError(body.error || startFailureMessage(status))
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
 * throw; so does an unknown or expired job (404). `error_kind`, `retryable`
 * and `preflight` are passed on when the backend sends them.
 */
export async function getJob(jobId: string): Promise<JobUpdate> {
  const { status, body } = await request(`/api/check/${encodeURIComponent(jobId)}`)
  if (status === 404) return { status: 'error', error: JOB_EXPIRED_MESSAGE }
  if (body.status === 'processing' || body.status === 'complete') return body
  const update: Extract<JobUpdate, { status: 'error' }> = { status: 'error', error: body.error || jobFailureMessage(status), checks: body.checks }
  if (typeof body.error_kind === 'string') update.error_kind = body.error_kind
  if (typeof body.retryable === 'boolean') update.retryable = body.retryable
  if (body.preflight && typeof body.preflight === 'object') update.preflight = body.preflight
  return update
}
