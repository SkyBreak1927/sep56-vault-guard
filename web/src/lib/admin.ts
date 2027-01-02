import { cache } from 'react'
import type { ApiLegacyResult, ApiNotice, ApiPreflight, ApiVaultSummary, Network } from '@/services/api'
import { PAGE_SIZE } from './adminView'
import { getServerSupabase } from './supabase-server'

/**
 * Data of the admin panel. Every answer comes from a database function that
 * checks for itself that the caller is an admin who passed the second step
 * (supabase/migrations/), so a page that forgot to ask would still get nothing.
 */

export type Outcome = 'completed' | 'not_supported' | 'failed' | 'timeout'

export interface Overview {
  checks: number
  joined: number
  testnet: number
  mainnet: number
  sessions: number
  active_users: number
  median_active_ms: number | null
  sessions_with_check: number
  oldest: string | null
  daily: { day: string; checks: number; sessions: number }[]
  failing: { check: string; count: number }[]
}

export interface CheckRow {
  id: string
  network: Network
  vault: string
  requested_at: string
  duration_ms: number | null
  tool_version: string | null
  tool_commit: string | null
  /** null while the check runs, or when the server stopped before it ended. */
  outcome: Outcome | null
  error_kind: string | null
  statuses: Record<string, string> | null
  requests: number
  signed_in: boolean
}

export interface StoredCheck extends Omit<CheckRow, 'signed_in'> {
  started_at: string | null
  finished_at: string | null
  report: { result?: ApiLegacyResult[]; summary?: ApiVaultSummary; notice?: ApiNotice; preflight?: ApiPreflight } | null
}

export interface ProblemRow {
  id: string
  at: string
  network: Network
  vault: string | null
  kind: 'failed' | 'timeout' | 'lost' | 'refused'
  cause: string | null
  check_id: string | null
}

export interface UserRow {
  id: string
  created_at: string
  last_active: string | null
  checks: number
}

export interface Page<Row> {
  total: number
  rows: Row[]
}

/** Whether the visitor may use the panel. Anything unclear is `none`. Asked once per request. */
export const adminState = cache(async (): Promise<'none' | 'needs_aal2' | 'ok'> => {
  const supabase = await getServerSupabase()
  const { data } = (await supabase?.rpc('admin_state')) ?? {}
  return data === 'ok' || data === 'needs_aal2' ? data : 'none'
})

async function ask<Answer>(name: string, args?: Record<string, unknown>): Promise<Answer> {
  const supabase = await getServerSupabase()
  if (!supabase) throw new Error('Supabase is not configured')
  const { data, error } = await supabase.rpc(name, args)
  if (error) throw new Error(`${name}: ${error.code} ${error.message}`)
  return data as Answer
}

export interface CheckFilters {
  days: number
  network?: string
  outcome?: string
  vault?: string
}

export const readOverview = (days: number) => ask<Overview>('admin_overview', { days })
export const readProblems = (days: number, page: number) =>
  ask<Page<ProblemRow> & { counts: Partial<Record<ProblemRow['kind'], number>> }>('admin_problems', { days, page, page_size: PAGE_SIZE })
export const readUsers = (page: number) => ask<Page<UserRow>>('admin_users', { page, page_size: PAGE_SIZE })
export const readChecks = ({ days, network, outcome, vault }: CheckFilters, page: number, size = PAGE_SIZE) =>
  ask<Page<CheckRow>>('admin_checks', {
    days,
    network_filter: network ?? null,
    outcome_filter: outcome ?? null,
    vault_filter: vault ?? null,
    page,
    page_size: size,
  })

/** One stored report, null when there is none. Opening it is logged by the database. */
export const openReport = (id: string) => ask<StoredCheck | null>('admin_open_report', { wanted: id })
export const logExport = () => ask<null>('admin_log_export')
