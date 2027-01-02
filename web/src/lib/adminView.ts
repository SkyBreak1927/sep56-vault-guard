/** Text and address-bar helpers of the admin panel; no data access, so they can be tested alone. */
import type { CheckRow, Outcome, ProblemRow } from './admin'

export const PAGE_SIZE = 25
export const PERIODS = [7, 30, 90] as const
export const OUTCOMES: Record<Outcome | 'running', string> = {
  completed: 'Completed',
  not_supported: 'Not supported',
  failed: 'Failed',
  timeout: 'Timed out',
  running: 'No result yet',
}
export const PROBLEMS: Record<ProblemRow['kind'], string> = {
  failed: 'Failed',
  timeout: 'Timed out',
  lost: 'Never finished',
  refused: 'Refused',
}
/** What the backend calls each cause, in words. */
export const CAUSES: Record<string, string> = {
  queue_full: 'The queue was full',
  already_running: 'The same address already had a check running',
  mainnet_unavailable: 'Mainnet was not available',
  network_unavailable: 'The Stellar network could not be reached',
  checker_unavailable: 'The checker could not start',
  timeout: 'Stopped at the time limit',
  bad_output: 'The checker gave no readable result',
}

export type Query = Record<string, string | string[] | undefined>

const one = (value: string | string[] | undefined) => (Array.isArray(value) ? value[0] : value)?.trim() || undefined

/** What the address bar asks for; anything unknown is left out. */
export function readQuery(query: Query) {
  const days = Number(one(query.days))
  const page = Number(one(query.page))
  const network = one(query.network)
  const outcome = one(query.outcome)
  const vault = one(query.vault)?.toUpperCase()
  return {
    days: (PERIODS as readonly number[]).includes(days) ? days : 30,
    page: Number.isInteger(page) && page >= 1 && page <= 1e6 ? page : 1,
    network: network === 'testnet' || network === 'mainnet' ? network : undefined,
    outcome: outcome && Object.hasOwn(OUTCOMES, outcome) ? outcome : undefined,
    vault: vault && /^[A-Z2-7]{1,56}$/.test(vault) ? vault : undefined,
  }
}

/** `path` with the given parameters, without the empty ones. */
export function withQuery(path: string, params: Record<string, string | number | undefined>) {
  const search = new URLSearchParams()
  for (const [name, value] of Object.entries(params)) if (value !== undefined && value !== '') search.set(name, String(value))
  const text = search.toString()
  return text ? `${path}?${text}` : path
}

/** 2027-01-02 12:34, in UTC like everything in the panel. */
export const utc = (iso: string | null) => (iso ? new Date(iso).toISOString().slice(0, 16).replace('T', ' ') : '–')

export function duration(ms: number | null) {
  if (ms === null) return '–'
  const seconds = Math.round(ms / 1000)
  return seconds < 60 ? `${seconds} s` : `${Math.floor(seconds / 60)} min ${seconds % 60} s`
}

export const percent = (part: number, whole: number) => (whole ? `${Math.round((part / whole) * 100)}%` : '–')
export const shortAddress = (address: string) => `${address.slice(0, 6)}…${address.slice(-6)}`

/** A spreadsheet would run a cell that starts with one of these as a formula. */
function cell(value: unknown) {
  const text = value === null || value === undefined ? '' : String(value)
  const safe = /^[=+\-@\t\r]/.test(text) ? `'${text}` : text
  return /[",\r\n]/.test(safe) ? `"${safe.replaceAll('"', '""')}"` : safe
}

/** The checks as CSV, one column per check id. */
export function checksCsv(rows: CheckRow[], checkIds: string[]) {
  const head = ['id', 'requested_at', 'network', 'vault', 'outcome', 'error_kind', 'duration_ms', 'tool_version', 'tool_commit', 'requests', 'signed_in', ...checkIds]
  const lines = rows.map((row) => [
    row.id, row.requested_at, row.network, row.vault, row.outcome, row.error_kind, row.duration_ms, row.tool_version, row.tool_commit, row.requests, row.signed_in,
    ...checkIds.map((id) => row.statuses?.[id]),
  ])
  return [head, ...lines].map((line) => line.map(cell).join(',')).join('\r\n') + '\r\n'
}
