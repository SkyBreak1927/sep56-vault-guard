import { act, renderHook } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { CHECK_DEFS } from '@/config/checks'
import { getJob, startCheck, type JobUpdate } from '@/services/api'
import type { CheckRun } from '../types'
import { fullSummary } from './summaryFixtures'
import { allSettled, countSettled, countStatuses, formatDuration, useCheckRun, useElapsed } from '../useCheckRun'

vi.mock('@/services/api', () => ({ startCheck: vi.fn(), getJob: vi.fn() }))

const startCheckMock = vi.mocked(startCheck)
const getJobMock = vi.mocked(getJob)

const VAULT = 'CVAULT'
const POLL_INTERVAL_MS = 5000
const T0 = new Date('2026-01-01T00:00:00Z').getTime()

/** Lets pending promises (the hook's awaits) settle, then moves the clock. */
const advance = (ms = 0) => act(async () => void (await vi.advanceTimersByTimeAsync(ms)))

function renderRun() {
  const hook = renderHook(() => useCheckRun())
  const start = (vault = VAULT) => act(async () => void hook.result.current.start(vault))
  return { ...hook, start }
}

beforeEach(() => {
  vi.useFakeTimers()
  vi.setSystemTime(T0)
  startCheckMock.mockResolvedValue({ jobId: 'job-1', position: null })
})

afterEach(() => {
  vi.useRealTimers()
  vi.resetAllMocks()
})

describe('useCheckRun', () => {
  it('starts idle with every check pending', () => {
    const { result } = renderRun()
    expect(result.current.run.phase).toBe('idle')
    expect(result.current.run.vault).toBeNull()
    expect(Object.keys(result.current.run.checks)).toEqual(CHECK_DEFS.map((d) => d.id))
    for (const check of Object.values(result.current.run.checks)) {
      expect(check).toMatchObject({ status: 'pending', detail: null, settledAt: null })
    }
  })

  it('shows the queue position returned by startCheck', async () => {
    startCheckMock.mockResolvedValue({ jobId: 'job-1', position: 3 })
    getJobMock.mockReturnValue(new Promise(() => {}))
    const { result, start } = renderRun()

    await start()

    expect(startCheckMock).toHaveBeenCalledWith(VAULT)
    expect(result.current.run).toMatchObject({ phase: 'running', vault: VAULT, startedAt: T0, message: 'Waiting in queue — position 3' })
  })

  it('keeps the place in the queue and its reason until the run starts', async () => {
    startCheckMock.mockResolvedValue({ jobId: 'job-1', position: 2, waitReason: 'slots_full' })
    getJobMock
      .mockResolvedValueOnce({ status: 'processing', queued: true, position: 1, wait_reason: 'slots_full' })
      .mockResolvedValueOnce({ status: 'processing', queued: true, position: 1 })
      .mockResolvedValueOnce({ status: 'processing' })
      .mockResolvedValueOnce({ status: 'complete', checks: [] })
    const { result, start } = renderRun()

    await start()
    expect(result.current.run.waiting).toEqual({ position: 1, reason: 'slots_full' })
    await advance(POLL_INTERVAL_MS)
    // A backend from before the reasons sends the position alone.
    expect(result.current.run.waiting).toEqual({ position: 1, reason: undefined })
    await advance(POLL_INTERVAL_MS)
    expect(result.current.run).toMatchObject({ phase: 'running', waiting: undefined, message: 'Processing… this can take about a minute or longer.' })
    await advance(POLL_INTERVAL_MS)
    expect(result.current.run).toMatchObject({ phase: 'done', waiting: undefined })
  })

  it('counts a joined run from its own start, and keeps saying that it was joined', async () => {
    const joined = { startedAt: T0 - 20_000 }
    startCheckMock.mockResolvedValue({ jobId: 'job-1', position: null, joined })
    getJobMock.mockResolvedValueOnce({ status: 'complete', checks: [] })
    const { result, start } = renderRun()

    await start()
    expect(result.current.run).toMatchObject({ phase: 'done', joined, startedAt: T0 - 20_000 })
  })

  it.each([null, T0 + 60_000])('never starts a joined run in the future (server start: %s)', async (startedAt) => {
    startCheckMock.mockResolvedValue({ jobId: 'job-1', position: 1, joined: { startedAt } })
    getJobMock.mockReturnValue(new Promise(() => {}))
    const { result, start } = renderRun()

    await start()
    expect(result.current.run).toMatchObject({ joined: { startedAt }, startedAt: T0, waiting: { position: 1 } })
  })

  it('does not give up while the run is still in the queue', async () => {
    getJobMock.mockResolvedValue({ status: 'processing', queued: true, position: 1 })
    const { result, start } = renderRun()
    await start()
    await advance(300 * POLL_INTERVAL_MS)
    expect(result.current.run).toMatchObject({ phase: 'running', waiting: { position: 1 } })
  })

  it('keeps the message of a full queue, which can be tried again', async () => {
    startCheckMock.mockRejectedValue(Object.assign(new Error('Too many checks.'), { kind: 'queue_full', retryable: true }))
    const { result, start } = renderRun()
    await start()
    expect(result.current.run).toMatchObject({ phase: 'error', message: 'Too many checks.', error: { kind: 'queue_full', retryable: true } })
  })

  it('errors when the run cannot be started', async () => {
    startCheckMock.mockRejectedValue(new Error('Invalid vault address.'))
    const { result, start } = renderRun()

    await start()

    expect(result.current.run).toMatchObject({ phase: 'error', message: 'Invalid vault address.', completedAt: T0 })
    expect(getJobMock).not.toHaveBeenCalled()
  })

  it('passes the options of a Mainnet run on and remembers the network', async () => {
    getJobMock.mockReturnValue(new Promise(() => {}))
    const { result, start } = renderRun()
    await start()
    expect(result.current.run.network).toBe('testnet')

    const options = { network: 'mainnet', holder: 'GHOLDER' } as const
    await act(async () => void result.current.start(VAULT, options))
    expect(startCheckMock).toHaveBeenLastCalledWith(VAULT, options)
    expect(result.current.run).toMatchObject({ phase: 'running', network: 'mainnet' })
  })

  it('keeps the kind of a run the backend refused to start', async () => {
    startCheckMock.mockRejectedValue(Object.assign(new Error('Not set up.'), { kind: 'mainnet_unavailable' }))
    const { result } = renderRun()
    await act(async () => void result.current.start(VAULT, { network: 'mainnet' }))
    expect(result.current.run).toMatchObject({ phase: 'error', message: 'Not set up.', error: { kind: 'mainnet_unavailable', retryable: false } })
  })

  it('applies snapshots while processing, then completes', async () => {
    getJobMock
      .mockResolvedValueOnce({ status: 'processing', queued: true, position: 2 })
      .mockResolvedValueOnce({
        status: 'processing',
        checks: [
          { id: 'deposit', group: 'conformance', status: 'pass', detail: 'ok' },
          { id: 'mint', group: 'conformance', status: 'running', detail: null },
        ],
      })
      .mockResolvedValueOnce({
        status: 'complete',
        checks: [
          { id: 'deposit', group: 'conformance', status: 'pass', detail: 'ok' },
          { id: 'mint', group: 'conformance', status: 'fail', detail: 'minted too few shares' },
        ],
      })
    const { result, start } = renderRun()

    await start()
    expect(result.current.run.message).toBe('Waiting in queue — position 2')

    await advance(POLL_INTERVAL_MS)
    expect(result.current.run.message).toBe('Processing… this can take about a minute or longer.')
    expect(result.current.run.checks.deposit).toEqual({ status: 'pass', detail: 'ok', settledAt: T0 + POLL_INTERVAL_MS, group: 'conformance' })
    expect(result.current.run.checks.mint).toEqual({ status: 'running', detail: null, settledAt: null, group: 'conformance' })

    await advance(POLL_INTERVAL_MS)
    const { run } = result.current
    expect(run).toMatchObject({ phase: 'done', message: 'Done.', completedAt: T0 + 2 * POLL_INTERVAL_MS })
    // A check keeps the time it first settled; one settling now gets the current time.
    expect(run.checks.deposit.settledAt).toBe(T0 + POLL_INTERVAL_MS)
    expect(run.checks.mint).toEqual({ status: 'fail', detail: 'minted too few shares', settledAt: T0 + 2 * POLL_INTERVAL_MS, group: 'conformance' })
    expect(run.checks.redeem.status).toBe('pending')
    expect(getJobMock).toHaveBeenCalledTimes(3)
    expect(getJobMock).toHaveBeenCalledWith('job-1')
  })

  it('ignores check ids it does not know and defaults missing fields', async () => {
    getJobMock.mockResolvedValue({
      status: 'complete',
      checks: [
        { id: 'not_a_check', group: 'security', status: 'fail', detail: 'x' },
        { id: 'deposit', group: 'conformance' } as never,
        { id: 'mint', group: 'conformance', status: 'pass', detail: '' },
      ],
    })
    const { result, start } = renderRun()

    await start()

    expect(result.current.run.checks).not.toHaveProperty('not_a_check')
    expect(result.current.run.checks.deposit).toEqual({ status: 'pending', detail: null, settledAt: null, group: 'conformance' })
    // An empty detail is no detail, as in app.js.
    expect(result.current.run.checks.mint.detail).toBeNull()
  })

  it('falls back to the legacy result rows when a completed job has no snapshot', async () => {
    getJobMock.mockResolvedValue({
      status: 'complete',
      checks: null,
      result: [
        { name: 'deposit', category: 'conformance', status: 'PASS', detail: '' },
        { name: 'donation_attack', category: 'security', status: 'FAIL', detail: 'share price inflated' },
      ],
    })
    const { result, start } = renderRun()

    await start()

    expect(result.current.run.phase).toBe('done')
    expect(result.current.run.checks.deposit).toEqual({ status: 'pass', detail: null, settledAt: T0, group: 'conformance' })
    expect(result.current.run.checks.donation_attack).toEqual({ status: 'fail', detail: 'share price inflated', settledAt: T0, group: 'security' })
  })

  it('maps legacy INCONCLUSIVE / NOT_APPLICABLE rows and their CLI categories', async () => {
    getJobMock.mockResolvedValue({
      status: 'complete',
      result: [
        { name: 'deposit', category: 'Security/Adversarial', status: 'INCONCLUSIVE', detail: 'no balance' },
        { name: 'donation_attack', category: 'Security/Adversarial', status: 'NOT_APPLICABLE', detail: '' },
        { name: 'mint', category: 'Positive Conformance', status: 'ERROR' as 'FAIL', detail: '' },
      ],
    })
    const { result, start } = renderRun()

    await start()

    const { checks } = result.current.run
    expect(checks.deposit).toEqual({ status: 'inconclusive', detail: 'no balance', settledAt: T0, group: 'security' })
    expect(checks.donation_attack).toMatchObject({ status: 'not_applicable', settledAt: T0, group: 'security' })
    expect(checks.mint).toMatchObject({ status: 'fail', group: 'conformance' })
  })

  it('treats inconclusive and not applicable as final, keeps a known group, and shows unknown statuses as pending', async () => {
    getJobMock.mockResolvedValue({
      status: 'complete',
      checks: [
        { id: 'deposit', group: 'security', status: 'inconclusive', detail: null },
        { id: 'mint', group: 'bogus', status: 'not_applicable', detail: null },
        { id: 'redeem', group: 'conformance', status: 'skipped' as 'pass', detail: null },
      ],
    })
    const { result, start } = renderRun()

    await start()

    const { checks } = result.current.run
    expect(checks.deposit).toMatchObject({ status: 'inconclusive', settledAt: T0, group: 'security' })
    expect(checks.mint).toMatchObject({ status: 'not_applicable', settledAt: T0, group: 'conformance' })
    expect(checks.redeem).toMatchObject({ status: 'pending', settledAt: null })
  })

  it('normalizes status case in both the snapshot and the legacy result rows', async () => {
    getJobMock
      .mockResolvedValueOnce({
        status: 'processing',
        checks: [{ id: 'deposit', group: 'conformance', status: 'PASS' as 'pass', detail: null }],
      })
      .mockResolvedValueOnce({
        status: 'complete',
        checks: null,
        result: [
          { name: 'deposit', category: 'Positive Conformance', status: 'pass' as 'PASS', detail: '' },
          { name: 'mint', category: 'Positive Conformance', status: 'Not_Applicable' as 'NOT_APPLICABLE', detail: '' },
        ],
      })
    const { result, start } = renderRun()

    await start()
    expect(result.current.run.checks.deposit.status).toBe('pass')

    await advance(POLL_INTERVAL_MS)
    expect(result.current.run.checks.mint.status).toBe('not_applicable')
  })

  it('completes with nothing to apply when a job has neither checks nor result', async () => {
    getJobMock.mockResolvedValue({ status: 'complete' })
    const { result, start } = renderRun()

    await start()

    expect(result.current.run.phase).toBe('done')
    expect(countStatuses(result.current.run).pending).toBe(CHECK_DEFS.length)
  })

  it('errors with the job error and keeps its last snapshot', async () => {
    getJobMock.mockResolvedValue({
      status: 'error',
      error: 'CLI exited with code 1',
      checks: [{ id: 'deposit', group: 'conformance', status: 'pass', detail: null }],
    })
    const { result, start } = renderRun()

    await start()

    expect(result.current.run).toMatchObject({ phase: 'error', message: 'CLI exited with code 1', completedAt: T0 })
    expect(result.current.run.checks.deposit.status).toBe('pass')
  })

  it('errors on a job error without a snapshot', async () => {
    getJobMock.mockResolvedValue({ status: 'error', error: 'boom' })
    const { result, start } = renderRun()

    await start()

    expect(result.current.run).toMatchObject({ phase: 'error', message: 'boom' })
    expect(countStatuses(result.current.run).pending).toBe(CHECK_DEFS.length)
  })

  it('errors when polling loses the connection', async () => {
    getJobMock.mockRejectedValue(new Error('Could not reach the checker backend: offline'))
    const { result, start } = renderRun()

    await start()

    expect(result.current.run).toMatchObject({
      phase: 'error',
      message: 'Lost connection while checking job status: Could not reach the checker backend: offline',
    })
  })

  it('gives up after the maximum number of polls', async () => {
    getJobMock.mockResolvedValue({ status: 'processing' })
    const { result, start } = renderRun()

    await start()
    await advance(150 * POLL_INTERVAL_MS)

    expect(getJobMock).toHaveBeenCalledTimes(150)
    expect(result.current.run.phase).toBe('error')
    expect(result.current.run.message).toMatch(/^Gave up waiting for a result/)
  })

  it('lets a new run supersede one still in flight', async () => {
    let resolveFirst!: (value: JobUpdate) => void
    getJobMock
      .mockReturnValueOnce(new Promise((resolve) => (resolveFirst = resolve)))
      .mockResolvedValueOnce({ status: 'complete', checks: [{ id: 'mint', group: 'conformance', status: 'warn', detail: null }] })
    startCheckMock
      .mockResolvedValueOnce({ jobId: 'job-1', position: null })
      .mockResolvedValueOnce({ jobId: 'job-2', position: null })
    const { result, start } = renderRun()

    await start('CFIRST')
    await start('CSECOND')
    await act(async () => resolveFirst({ status: 'complete', checks: [{ id: 'deposit', group: 'conformance', status: 'fail', detail: null }] }))

    expect(result.current.run.vault).toBe('CSECOND')
    expect(result.current.run.checks.mint.status).toBe('warn')
    expect(result.current.run.checks.deposit.status).toBe('pending')
  })

  it('drops a startCheck result that arrives after a newer run began', async () => {
    let resolveFirst!: (value: { jobId: string; position: number | null }) => void
    startCheckMock
      .mockReturnValueOnce(new Promise((resolve) => (resolveFirst = resolve)))
      .mockResolvedValueOnce({ jobId: 'job-2', position: null })
    getJobMock.mockReturnValue(new Promise(() => {}))
    const { result, start } = renderRun()

    await start('CFIRST')
    await start('CSECOND')
    await act(async () => resolveFirst({ jobId: 'job-1', position: 7 }))

    expect(result.current.run.message).not.toBe('Waiting in queue — position 7')
    expect(getJobMock).toHaveBeenCalledTimes(1)
    expect(getJobMock).toHaveBeenCalledWith('job-2')
  })

  it('stops polling after unmount', async () => {
    getJobMock.mockResolvedValue({ status: 'processing' })
    const { start, unmount } = renderRun()

    await start()
    expect(getJobMock).toHaveBeenCalledTimes(1)
    unmount()
    await advance(10 * POLL_INTERVAL_MS)

    expect(getJobMock).toHaveBeenCalledTimes(1)
  })
})

describe('useCheckRun with the newer backend fields', () => {
  const reason = { code: 'network_error', message: 'The RPC could not be reached.' }

  it('keeps the summary, and joins reasons with the raw error of the result rows', async () => {
    getJobMock.mockResolvedValue({
      status: 'complete',
      checks: [
        { id: 'deposit', group: 'conformance', status: 'inconclusive', detail: 'd', reason },
        { id: 'mint', group: 'conformance', status: 'pass', detail: 'ok' },
      ],
      result: [
        { name: 'deposit', category: 'Positive Conformance', status: 'INCONCLUSIVE', detail: 'd', reason, raw_error: 'boom' },
        { name: 'mint', category: 'Positive Conformance', status: 'PASS', detail: 'ok' },
        { name: 'unknown_check', category: '', status: 'FAIL', detail: '', raw_error: 'x' },
      ],
      summary: fullSummary,
    })
    const { result, start } = renderRun()
    await start()

    const { run } = result.current
    expect(run.summary).toEqual(fullSummary)
    expect(run.checks.deposit).toMatchObject({ status: 'inconclusive', reason, rawError: 'boom' })
    expect(run.checks.mint).not.toHaveProperty('reason')
    expect(run.checks.mint).not.toHaveProperty('rawError')
    expect(run.checks).not.toHaveProperty('unknown_check')
  })

  it('takes the reason from the result rows when there is no snapshot', async () => {
    getJobMock.mockResolvedValue({
      status: 'complete',
      result: [{ name: 'deposit', category: 'Positive Conformance', status: 'INCONCLUSIVE', detail: 'd', reason }],
    })
    const { result, start } = renderRun()
    await start()

    expect(result.current.run.checks.deposit.reason).toEqual(reason)
    expect(result.current.run.summary).toBeNull()
  })

  it('keeps the error kind, and drops it when the next run starts', async () => {
    const preflight = { code: 'unsupported_interface', problem: 'p', fix: 'f' }
    getJobMock.mockResolvedValueOnce({ status: 'error', error: 'p f', error_kind: 'vault_not_supported', retryable: false, preflight })
    const { result, start } = renderRun()
    await start()
    expect(result.current.run).toMatchObject({ phase: 'error', message: 'p f', error: { kind: 'vault_not_supported', retryable: false, preflight } })

    getJobMock.mockReturnValue(new Promise(() => {}))
    await start()
    expect(result.current.run.error).toBeUndefined()
    expect(result.current.run.summary).toBeUndefined()
  })
})

describe('useElapsed', () => {
  const baseRun = renderHook(() => useCheckRun()).result.current.run
  const at = (patch: Partial<CheckRun>): CheckRun => ({ ...baseRun, ...patch })

  it('is 0 before a run starts', () => {
    const { result } = renderHook(() => useElapsed(at({ phase: 'idle' })))
    expect(result.current).toBe(0)
  })

  it('ticks every second while running', async () => {
    const { result } = renderHook(() => useElapsed(at({ phase: 'running', startedAt: T0 })))
    expect(result.current).toBe(0)

    await advance(3000)

    expect(result.current).toBe(3000)
  })

  it('measures to completedAt once the run stops', () => {
    const { result } = renderHook(() => useElapsed(at({ phase: 'done', startedAt: T0, completedAt: T0 + 65_000 })))
    expect(result.current).toBe(65_000)
  })

  it('is 0 for a stopped run with no completion time', () => {
    const { result } = renderHook(() => useElapsed(at({ phase: 'error', startedAt: T0 })))
    expect(result.current).toBe(0)
  })
})

describe('formatDuration', () => {
  it.each([
    [0, '00:00'],
    [999, '00:01'],
    [65_000, '01:05'],
    [600_000, '10:00'],
  ])('%i ms → %s', (ms, expected) => {
    expect(formatDuration(ms)).toBe(expected)
  })
})

describe('countStatuses', () => {
  const run = renderHook(() => useCheckRun()).result.current.run
  const withStatuses: CheckRun = {
    ...run,
    checks: {
      ...run.checks,
      deposit: { status: 'pass', detail: null, settledAt: T0, group: 'conformance' },
      mint: { status: 'fail', detail: null, settledAt: T0, group: 'conformance' },
      donation_attack: { status: 'warn', detail: null, settledAt: T0, group: 'security' },
      overflow_protection: { status: 'running', detail: null, settledAt: null, group: 'security' },
      rounding_direction: { status: 'inconclusive', detail: null, settledAt: T0, group: 'security' },
      // Reported by the backend as a security check.
      redeem: { status: 'not_applicable', detail: null, settledAt: T0, group: 'security' },
    },
  }

  it('counts every check', () => {
    expect(countStatuses(withStatuses)).toEqual({
      pass: 1,
      fail: 1,
      warn: 1,
      running: 1,
      inconclusive: 1,
      not_applicable: 1,
      pending: CHECK_DEFS.length - 6,
    })
  })

  it('counts every final status as settled, but not pending or running', () => {
    expect(countSettled(countStatuses(withStatuses))).toBe(5)
  })

  it('is settled only once every check has a final status', () => {
    expect(allSettled(withStatuses)).toBe(false)
    const final = Object.fromEntries(Object.entries(run.checks).map(([id, c]) => [id, { ...c, status: 'inconclusive' as const }]))
    expect(allSettled({ ...run, checks: final })).toBe(true)
  })

  it('counts one group only, by the group in the data', () => {
    const security = CHECK_DEFS.filter((d) => d.group === 'security').length
    expect(countStatuses(withStatuses, 'security')).toEqual({
      pass: 0,
      fail: 0,
      warn: 1,
      running: 1,
      inconclusive: 1,
      not_applicable: 1,
      pending: security - 3,
    })
  })
})
