import { act, cleanup, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const path = vi.hoisted(() => ({ current: '/' }))
vi.mock('next/navigation', () => ({ usePathname: () => path.current }))
vi.mock('@/lib/supabase', () => ({
  getSupabase: () => ({ auth: { getSession: async () => ({ data: { session: { access_token: 'token-1' } } }) } }),
}))

const beacon = vi.fn((_url: string, _body: string) => true)
const fetchMock = vi.fn()
const sent = () => beacon.mock.calls.map(([, body]) => JSON.parse(body))
const show = (state: 'visible' | 'hidden') => {
  Object.defineProperty(document, 'visibilityState', { value: state, configurable: true })
  document.dispatchEvent(new Event('visibilitychange'))
}

/** The modules remember the backend's answer, so each test loads them afresh. */
async function visit(enabled: unknown) {
  fetchMock.mockImplementation(async () => {
    if (enabled instanceof Error) throw enabled
    return enabled === 404 ? new Response('', { status: 404 }) : Response.json({ enabled })
  })
  const { VisitNotice } = await import('@/components/RecordingNotice')
  const view = render(<VisitNotice />)
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0))
  })
  return { ...view, go: (to: string) => ((path.current = to), view.rerender(<VisitNotice />)) }
}

beforeEach(() => {
  vi.resetModules()
  vi.stubEnv('NEXT_PUBLIC_API_BASE', 'https://api.example.test')
  vi.stubGlobal('fetch', fetchMock)
  Object.assign(navigator, { sendBeacon: beacon })
  path.current = '/'
  sessionStorage.clear()
  show('visible')
})
afterEach(() => {
  cleanup()
  beacon.mockClear()
  fetchMock.mockReset()
  vi.unstubAllEnvs()
  vi.unstubAllGlobals()
  Reflect.deleteProperty(navigator, 'doNotTrack')
  Reflect.deleteProperty(navigator, 'globalPrivacyControl')
})

describe('page views', () => {
  it.each([false, 'true', 1, null, 404, new Error('offline')])('no notice and nothing sent when the backend answers %s', async (answer) => {
    const { container, unmount } = await visit(answer)
    expect(container.innerHTML).toBe('')
    unmount()
    expect(beacon).not.toHaveBeenCalled()
  })

  it('shows the notice and sends the page, then the time it was in view', async () => {
    const { go } = await visit(true)
    expect(screen.getByRole('link', { name: 'Privacy' }).getAttribute('href')).toBe('/privacy')
    show('hidden')
    show('visible')
    go('/docs')
    const [first, hidden, left, next] = sent()
    expect(beacon.mock.calls[0][0]).toBe('https://api.example.test/api/visit')
    expect([first.path, first.active_ms, next.path]).toEqual(['/', 0, '/docs'])
    expect([hidden.id, left.id]).toEqual([first.id, first.id])
    expect(next.id).not.toBe(first.id)
    expect(next.session).toBe(first.session)
    expect(Object.keys(first).sort()).toEqual(['active_ms', 'id', 'path', 'session'])
  })

  it('never reports the admin panel', async () => {
    path.current = '/admin/checks'
    const { container } = await visit(true)
    expect(container.innerHTML).toBe('')
    expect(beacon).not.toHaveBeenCalled()
  })

  it.each([{ doNotTrack: '1' }, { globalPrivacyControl: true }])('sends nothing and keeps no id with %o', async (signal) => {
    for (const [name, value] of Object.entries(signal)) Object.defineProperty(navigator, name, { value, configurable: true })
    const { unmount } = await visit(true)
    expect(screen.getByText(/this visit is not recorded/)).toBeTruthy()
    unmount()
    expect(beacon).not.toHaveBeenCalled()
    expect(sessionStorage.length).toBe(0)
  })
})

describe('checks', () => {
  const body = () => JSON.parse(fetchMock.mock.calls.at(-1)![1].body)
  const answer = () => fetchMock.mockImplementation(async () => Response.json({ jobId: 'j', network: 'testnet' }, { status: 202 }))

  it('a check without a notice carries nothing extra', async () => {
    answer()
    const { startCheck } = await import('@/services/api')
    await startCheck('CVAULT')
    expect(body()).toEqual({ vault: 'CVAULT' })
    expect(fetchMock.mock.calls[0][1].headers).toEqual({ 'Content-Type': 'application/json' })
  })

  it('a check with a notice says so, with the tab and the sign-in', async () => {
    answer()
    const { startCheck } = await import('@/services/api')
    const { recordingFields } = await import('@/lib/recording')
    await startCheck('CVAULT', undefined, recordingFields)
    expect(body()).toEqual({ vault: 'CVAULT', recording_notice: true, session: sessionStorage.getItem('aegis-tab') })
    expect(fetchMock.mock.calls[0][1].headers).toMatchObject({ Authorization: 'Bearer token-1' })
  })
})
