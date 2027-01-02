import type { CheckGroup, CheckStatus } from '@/config/checks'
import type { ApiErrorKind, ApiPreflight, ApiReason, ApiVaultSummary, ApiWaitReason, Network } from '@/services/api'

export interface CheckState {
  status: CheckStatus
  detail: string | null
  /**
   * Starts as the definition's group and is overwritten by what the backend
   * reports (`group` in the status file, `category` in the legacy result), so
   * group totals come from the data and not from a fixed 7 / 4 split.
   */
  group: CheckGroup
  /** Time the check reported a final status, as seen by this browser's polling. */
  settledAt: number | null
  /** Why a finished check did not pass, when the backend reports it. */
  reason?: ApiReason
  /** The error text behind the result, when the checker captured one. */
  rawError?: string
}

export type RunPhase = 'idle' | 'running' | 'done' | 'error'

/** Which build of the checker produced a run; null parts mean the backend did not say. */
export interface RunMeta {
  cliVersion: string | null
  cliCommit: string | null
}

/** What the backend said about a run that ended without results. */
export interface RunError {
  kind: ApiErrorKind
  retryable: boolean
  preflight?: ApiPreflight
}

/** A run that has not started yet: its place in the queue, and why it waits when the backend says so. */
export interface RunWaiting {
  position: number
  reason?: ApiWaitReason
}

export interface CheckRun {
  phase: RunPhase
  vault: string | null
  /** The network the run was started for; absent means Testnet. */
  network?: Network
  message: string | null
  /** Set while the run waits in the queue; absent once it has started. */
  waiting?: RunWaiting
  /** Set when this visitor follows a check someone else started; `startedAt` is null when it was still waiting. */
  joined?: { startedAt: number | null }
  /** When the run was requested; for a joined one that was already going, when it started. */
  startedAt: number | null
  /** Set when the run stops, whether it completed or errored. */
  completedAt: number | null
  checks: Record<string, CheckState>
  /** Set when a run completes against a backend that reports its build; absent otherwise. */
  meta?: RunMeta | null
  /** Set when the backend sent the vault summary read before the checks. */
  summary?: ApiVaultSummary | null
  /** Set when a run ends in 'error' and the backend says what kind; absent otherwise. */
  error?: RunError
}
