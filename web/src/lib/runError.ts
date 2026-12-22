import type { CheckStatus } from '@/config/checks'
import type { ApiErrorKind } from '@/services/api'
import type { CheckRun } from './types'

export interface RunErrorView {
  /** Picks the banner icon; only an unexplained error looks like a failure. */
  status: CheckStatus
  tone: string
  title: string
  sub: string
  /** What the checker itself reported, shown apart from the explanation. */
  detail: string | null
}

const NOT_ABOUT_THE_VAULT = 'No result was produced, and this says nothing about the vault.'

const KINDS: Record<ApiErrorKind, Omit<RunErrorView, 'detail'>> = {
  vault_not_supported: {
    status: 'not_applicable',
    tone: 'text-fg',
    title: 'This address is not supported',
    sub: 'The checks need a SEP-56 vault on Testnet, so none of them ran. This is not a failed check.',
  },
  network_unavailable: {
    status: 'inconclusive',
    tone: 'text-warn',
    title: 'Testnet could not be reached',
    sub: NOT_ABOUT_THE_VAULT,
  },
  timeout: {
    status: 'inconclusive',
    tone: 'text-warn',
    title: 'The run took too long and was stopped',
    sub: NOT_ABOUT_THE_VAULT,
  },
  checker_unavailable: {
    status: 'inconclusive',
    tone: 'text-warn',
    title: 'The checker is not available',
    sub: `The problem is on the checker's side. ${NOT_ABOUT_THE_VAULT}`,
  },
  bad_output: {
    status: 'inconclusive',
    tone: 'text-warn',
    title: 'The checker stopped unexpectedly',
    sub: `The problem is on the checker's side. ${NOT_ABOUT_THE_VAULT}`,
  },
}

/** What to say about a run that ended without results; null for one without a known `error_kind`. */
export function describeRunError(run: CheckRun): RunErrorView | null {
  const view = run.error && Object.hasOwn(KINDS, run.error.kind) ? KINDS[run.error.kind] : undefined
  if (!run.error || !view) return null
  const sub = run.error.retryable ? `${view.sub} Try again in a few minutes.` : view.sub
  // The backend's timeout text only repeats the title.
  return { ...view, sub, detail: run.error.kind === 'timeout' ? null : run.message }
}
