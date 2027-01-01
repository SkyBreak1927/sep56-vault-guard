import { cleanup, render, screen, within } from '@testing-library/react'
import { afterEach, describe, expect, it } from 'vitest'
import { CHECK_DEFS } from '@/config/checks'
import { emptySummary, fullSummary } from '@/lib/test/summaryFixtures'
import type { CheckRun, RunError } from '@/lib/types'
import type { ApiErrorKind } from '@/services/api'
import { VerificationReport } from '../VerificationReport'

afterEach(cleanup)

const T0 = Date.parse('2026-01-01T00:00:00Z')

function makeRun(patch: Partial<CheckRun> = {}): CheckRun {
  return {
    phase: 'done',
    vault: fullSummary.vault,
    message: 'Done.',
    startedAt: T0,
    completedAt: T0 + 60_000,
    checks: Object.fromEntries(CHECK_DEFS.map((d) => [d.id, { status: 'pass', detail: null, settledAt: T0, group: d.group }])),
    ...patch,
  }
}

const failed = (kind: ApiErrorKind, patch: Partial<RunError> = {}, message = 'checker text') =>
  makeRun({ phase: 'error', message, error: { kind, retryable: false, ...patch } })

describe('vault summary card', () => {
  /** The definition next to `label`. */
  const field = (label: string) => screen.getByText(label, { selector: 'dt' }).parentElement!.querySelector('dd')!

  it('shows every field above the results', () => {
    render(<VerificationReport run={makeRun({ summary: fullSummary })} />)

    const card = screen.getByRole('region', { name: 'Vault summary' })
    expect(within(field('Underlying asset')).getByText(fullSummary.underlying_asset!)).toBeTruthy()
    expect(field('Asset decimals').textContent).toBe('7')
    expect(field('Vault decimals').textContent).toBe('10')
    expect(field('Total assets').textContent).toBe('1.2500000 B_LINDraw 12500000')
    expect(field('Total supply (shares)').textContent).toBe('1.2500000000raw 12500000000')
    expect(field('Share price (assets per 1 share)').textContent).toBe('1.0000000 B_LINDraw 10000000')
    expect(within(card).getByRole('button', { name: 'Copy asset address' })).toBeTruthy()
    const firstCheck = screen.getByRole('button', { name: new RegExp(CHECK_DEFS[0].name) })
    expect(card.compareDocumentPosition(firstCheck) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  })

  it('says "Not available" and why for a field that could not be read', () => {
    render(<VerificationReport run={makeRun({ summary: emptySummary })} />)

    expect(field('Underlying asset').textContent).toBe('Not availablequery_asset on the vault could not be read')
    expect(field('Asset symbol').textContent).toBe('Not availablethe underlying asset is unknown')
    // No cause was sent for this one.
    expect(field('Share price (assets per 1 share)').textContent).toBe('Not availablenot read')
    expect(field('Total assets').textContent).toBe('raw 12500000 (decimals unknown)')
    expect(screen.queryByRole('button', { name: 'Copy asset address' })).toBeNull()
  })

  it('is absent when the backend sent no summary', () => {
    render(<VerificationReport run={makeRun()} />)
    expect(screen.queryByRole('region', { name: 'Vault summary' })).toBeNull()
  })
})

describe('a run that ended without results', () => {
  it('does not call an unsupported vault a failure, and says what is missing', () => {
    const preflight = { code: 'unsupported_interface', problem: 'Missing: deposit, mint.', fix: 'Check another vault.', missing_functions: ['deposit', 'mint'] }
    render(<VerificationReport run={failed('vault_not_supported', { preflight })} />)

    expect(screen.getByRole('status').textContent).toBe('This address is not supported')
    expect(screen.getByText(/This is not a failed check/)).toBeTruthy()
    const why = screen.getByRole('region', { name: 'Why no check ran' })
    expect(within(why).getByText('Missing: deposit, mint.')).toBeTruthy()
    expect(within(why).getByText('Check another vault.')).toBeTruthy()
    expect(screen.queryByText('Run failed')).toBeNull()
  })

  it.each([
    ['network_unavailable', 'Testnet could not be reached'],
    ['timeout', 'The run took too long and was stopped'],
  ] as const)('%s: says to try again later, and nothing about the vault', (kind, title) => {
    render(<VerificationReport run={failed(kind, { retryable: true })} />)

    expect(screen.getByRole('status').textContent).toBe(title)
    expect(screen.getByText(/says nothing about the vault\. Try again in a few minutes\.$/)).toBeTruthy()
  })

  it.each([
    ['checker_unavailable', 'The checker is not available'],
    ['bad_output', 'The checker stopped unexpectedly'],
  ] as const)("%s: puts the problem on the checker's side and keeps its message", (kind, title) => {
    render(<VerificationReport run={failed(kind)} />)

    expect(screen.getByRole('status').textContent).toBe(title)
    expect(screen.getByText(/The problem is on the checker's side/).textContent).not.toMatch(/Try again/)
    expect(screen.getByText('Message from the checker')).toBeTruthy()
    expect(screen.getByText('checker text')).toBeTruthy()
  })

  it('looks as before when the backend sent no kind, or one this page does not know', () => {
    for (const run of [makeRun({ phase: 'error', message: 'Old text' }), failed('something_new' as ApiErrorKind, {}, 'Old text')]) {
      render(<VerificationReport run={run} />)
      expect(screen.getByRole('status').textContent).toBe('Run failed')
      expect(screen.getByText('Old text')).toBeTruthy()
      expect(screen.queryByText('Message from the checker')).toBeNull()
      cleanup()
    }
  })
})

describe('the network of a run', () => {
  it('is Testnet unless the run says otherwise', () => {
    render(<VerificationReport run={makeRun()} />)
    expect(screen.getByText('Testnet')).toBeTruthy()
    expect(screen.getByText(/Live Soroban testnet execution/)).toBeTruthy()
  })

  it('shows a read-only badge for Mainnet, and why the security checks were not run', () => {
    const reason = { code: 'skipped_by_user', message: 'left out' }
    const checks = Object.fromEntries(
      CHECK_DEFS.map((d) => [
        d.id,
        d.group === 'security'
          ? { status: 'not_applicable' as const, detail: '--skip-security-copy was given', settledAt: T0, group: d.group, reason }
          : { status: 'pass' as const, detail: null, settledAt: T0, group: d.group },
      ]),
    )
    render(<VerificationReport run={makeRun({ network: 'mainnet', checks })} />)
    expect(screen.getByText('Mainnet · Read-only')).toBeTruthy()
    expect(screen.getByText(/Read-only on Mainnet, nothing sent/)).toBeTruthy()
    expect(screen.queryByText(/testnet execution/)).toBeNull()
    expect(screen.getByRole('status').textContent).toBe('All applicable checks passed')
    // The first listed check is a security check, so its explanation is open.
    expect(screen.getByText('Not run from this page.')).toBeTruthy()
    expect(screen.getByText(/The CLI can run them on a temporary Testnet copy/)).toBeTruthy()
  })

  it('says that Mainnet is not available, without calling it a failure', () => {
    render(<VerificationReport run={{ ...failed('mainnet_unavailable'), network: 'mainnet' }} />)
    expect(screen.getByRole('status').textContent).toBe('Mainnet checks are not available')
    expect(screen.getByText(/says nothing about the vault/)).toBeTruthy()
  })

  it('names the network of an unsupported address', () => {
    render(<VerificationReport run={{ ...failed('vault_not_supported'), network: 'mainnet' }} />)
    expect(screen.getByText(/need a SEP-56 vault on Mainnet/)).toBeTruthy()
  })
})
