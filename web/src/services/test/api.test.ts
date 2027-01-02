import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

// API_BASE is read when the module loads, so import it after stubbing the env.
async function loadApi() {
  vi.resetModules()
  return import('../api')
}

function respond(status: number, body: unknown) {
  vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response(JSON.stringify(body), { status })))
}

beforeEach(() => vi.stubEnv('NEXT_PUBLIC_API_BASE', 'https://checker.test/'))

afterEach(() => {
  vi.unstubAllEnvs()
  vi.unstubAllGlobals()
})

describe('getJob', () => {
  it('returns the error and snapshot from a 502 body instead of throwing', async () => {
    const checks = [{ id: 'deposit', group: 'conformance', status: 'pass', detail: null }]
    respond(502, { status: 'error', error: 'CLI exited with code 1', checks })
    const { getJob } = await loadApi()

    await expect(getJob('job-1')).resolves.toEqual({ status: 'error', error: 'CLI exited with code 1', checks })
    expect(fetch).toHaveBeenCalledWith('https://checker.test/api/check/job-1', undefined)
  })

  it('reports an unknown or expired job (404) as expired', async () => {
    respond(404, { error: 'Job not found' })
    const { getJob, JOB_EXPIRED_MESSAGE } = await loadApi()

    await expect(getJob('gone')).resolves.toEqual({ status: 'error', error: JOB_EXPIRED_MESSAGE })
  })

  it('keeps an old backend response without the new fields exactly as before', async () => {
    respond(502, { status: 'error', error: 'Check timed out.' })
    const { getJob } = await loadApi()

    const update = await getJob('job-1')
    expect(update).toEqual({ status: 'error', error: 'Check timed out.', checks: undefined })
    expect(Object.keys(update).sort()).toEqual(['checks', 'error', 'status'])
  })

  it('passes a 503 network_unavailable through as a retryable error', async () => {
    respond(503, { status: 'error', error: 'The testnet RPC could not be reached.', error_kind: 'network_unavailable', retryable: true })
    const { getJob } = await loadApi()

    await expect(getJob('job-1')).resolves.toEqual({
      status: 'error',
      error: 'The testnet RPC could not be reached.',
      checks: undefined,
      error_kind: 'network_unavailable',
      retryable: true,
    })
  })

  it('passes a 504 timeout through with the checks that had finished', async () => {
    const checks = [{ id: 'total_assets', group: 'conformance', status: 'pass', detail: null }]
    respond(504, { status: 'error', error: 'Check timed out.', checks, error_kind: 'timeout', retryable: true })
    const { getJob } = await loadApi()

    await expect(getJob('job-1')).resolves.toEqual({
      status: 'error',
      error: 'Check timed out.',
      checks,
      error_kind: 'timeout',
      retryable: true,
    })
  })

  it.each([
    [503, 'The checker could not reach the network. Try again in a few minutes.'],
    [504, 'The check took too long and was stopped. Try again in a few minutes.'],
  ])('uses a clear fallback for a non-JSON HTTP %i while polling', async (status, message) => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response('<html>Gateway</html>', { status })))
    const { getJob } = await loadApi()

    await expect(getJob('job-1')).resolves.toEqual({ status: 'error', error: message, checks: undefined })
  })

  it('passes the vault summary through, for a finished run and for an error', async () => {
    const { getJob } = await loadApi()
    respond(200, { status: 'complete', result: [], summary: { vault: 'C1' } })
    expect(await getJob('j')).toMatchObject({ status: 'complete', summary: { vault: 'C1' } })
    respond(200, { status: 'error', error: 'p f', error_kind: 'vault_not_supported', retryable: false, summary: { vault: 'C1' } })
    expect(await getJob('j')).toMatchObject({ status: 'error', summary: { vault: 'C1' } })
  })

  it('passes a 200 vault_not_supported through with its preflight object', async () => {
    const preflight = { code: 'unsupported_interface', problem: 'p', fix: 'f', missing_functions: ['deposit'] }
    respond(200, { status: 'error', error: 'p f', error_kind: 'vault_not_supported', retryable: false, preflight })
    const { getJob } = await loadApi()

    await expect(getJob('job-1')).resolves.toEqual({
      status: 'error',
      error: 'p f',
      checks: undefined,
      error_kind: 'vault_not_supported',
      retryable: false,
      preflight,
    })
  })

  it('passes a completed job with a notice through unchanged', async () => {
    respond(200, { status: 'complete', result: [], checks: [], notice: { network_inconclusive: 2 } })
    const { getJob } = await loadApi()

    await expect(getJob('job-1')).resolves.toEqual({ status: 'complete', result: [], checks: [], notice: { network_inconclusive: 2 } })
  })

  it('passes processing updates through, queue fields included', async () => {
    respond(200, { status: 'processing', queued: true, position: 2 })
    const { getJob } = await loadApi()

    await expect(getJob('job-1')).resolves.toEqual({ status: 'processing', queued: true, position: 2 })
  })
})

describe('startCheck', () => {
  it('posts the vault and returns the job id, with no position when it runs right away', async () => {
    respond(202, { jobId: 'job-1', status: 'processing' })
    const { startCheck } = await loadApi()

    await expect(startCheck('CVAULT')).resolves.toEqual({ jobId: 'job-1', position: null })
    expect(fetch).toHaveBeenCalledWith('https://checker.test/api/check', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ vault: 'CVAULT' }),
    })
  })

  it('sends the network and the accounts of a Mainnet run', async () => {
    respond(202, { jobId: 'job-1', status: 'processing', network: 'mainnet' })
    const { startCheck } = await loadApi()

    await expect(startCheck('CVAULT', { network: 'mainnet', holder: 'GHOLDER' })).resolves.toEqual({ jobId: 'job-1', position: null })
    const [, init] = vi.mocked(fetch).mock.calls[0]
    expect(JSON.parse(String(init!.body))).toEqual({ vault: 'CVAULT', network: 'mainnet', holder: 'GHOLDER' })
  })

  it('does not follow a Mainnet run that an older backend started on Testnet', async () => {
    respond(202, { jobId: 'job-1', status: 'processing' })
    const { startCheck } = await loadApi()

    await expect(startCheck('CVAULT', { network: 'mainnet' })).rejects.toThrow(/does not support Mainnet yet/)
  })

  it('keeps the kind of a 503 mainnet_unavailable', async () => {
    respond(503, { status: 'error', error: 'Mainnet checks are not set up on this server.', error_kind: 'mainnet_unavailable', retryable: false })
    const { startCheck } = await loadApi()

    await expect(startCheck('CVAULT', { network: 'mainnet' })).rejects.toMatchObject({
      message: 'Mainnet checks are not set up on this server.',
      kind: 'mainnet_unavailable',
    })
  })

  it('returns the queue position when the job is queued', async () => {
    respond(202, { jobId: 'job-2', status: 'processing', queued: true, position: 3 })
    const { startCheck } = await loadApi()

    await expect(startCheck('CVAULT')).resolves.toEqual({ jobId: 'job-2', position: 3 })
  })

  it('returns why the job waits when the backend says so', async () => {
    respond(202, { jobId: 'job-2', status: 'processing', queued: true, position: 1, wait_reason: 'slots_full' })
    const { startCheck } = await loadApi()

    await expect(startCheck('CVAULT')).resolves.toEqual({ jobId: 'job-2', position: 1, waitReason: 'slots_full' })
  })

  it('says when the run was joined, and when that one started', async () => {
    respond(202, { jobId: 'job-2', status: 'processing', joined: true, started_at: '2027-01-01T07:02:11.000Z' })
    const { startCheck } = await loadApi()
    await expect(startCheck('CVAULT')).resolves.toEqual({ jobId: 'job-2', position: null, joined: { startedAt: Date.UTC(2027, 0, 1, 7, 2, 11) } })

    respond(202, { jobId: 'job-2', status: 'processing', joined: true, queued: true, position: 1, wait_reason: 'slots_full' })
    await expect(startCheck('CVAULT')).resolves.toEqual({ jobId: 'job-2', position: 1, waitReason: 'slots_full', joined: { startedAt: null } })
  })

  it('keeps the kind of a full queue', async () => {
    respond(503, { error: 'The checker is busy.', error_kind: 'queue_full', retryable: true })
    const { startCheck } = await loadApi()

    await expect(startCheck('CVAULT')).rejects.toMatchObject({ message: 'The checker is busy.', kind: 'queue_full', retryable: true })
  })

  it.each([
    [400, 'Invalid "vault" field — expected a Stellar contract address (starts with "C", 56 characters).'],
    [429, 'You already have a check running. Wait for it to finish before starting another.'],
    [503, 'The checker is busy — too many checks are already waiting. Please try again in a few minutes.'],
    // Messages as sent by server/index.js.
  ])('throws the backend message on HTTP %i', async (status, error) => {
    respond(status, { error })
    const { startCheck } = await loadApi()

    await expect(startCheck('CVAULT')).rejects.toThrow(error)
  })

  it('falls back to a generic message when the error body is not JSON', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response('<html>Bad Gateway</html>', { status: 502 })))
    const { startCheck } = await loadApi()

    await expect(startCheck('CVAULT')).rejects.toThrow('Failed to start the check.')
  })

  it.each([
    [429, 'Too many requests. Wait a moment, then try again.'],
    [503, 'The checker is busy or unavailable right now. Try again in a few minutes.'],
  ])('uses a clear fallback for a non-JSON HTTP %i', async (status, message) => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response('<html></html>', { status })))
    const { startCheck } = await loadApi()

    await expect(startCheck('CVAULT')).rejects.toThrow(message)
  })
})

describe('request', () => {
  it('reports an unreachable backend', async () => {
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new TypeError('Failed to fetch')))
    const { startCheck } = await loadApi()

    await expect(startCheck('CVAULT')).rejects.toThrow('Could not reach the checker backend: Failed to fetch')
  })

  it('refuses to run without a configured backend', async () => {
    vi.stubEnv('NEXT_PUBLIC_API_BASE', '')
    vi.stubGlobal('fetch', vi.fn())
    const { getJob } = await loadApi()

    await expect(getJob('job-1')).rejects.toThrow(/not configured/)
    expect(fetch).not.toHaveBeenCalled()
  })
})
