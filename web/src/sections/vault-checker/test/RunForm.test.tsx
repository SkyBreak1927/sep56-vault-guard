import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { RunForm } from '../RunForm'

// The walkthrough needs layout APIs jsdom does not have, and is not part of the form.
vi.mock('../WalkthroughPlayer', () => ({ WalkthroughPlayer: () => null }))

const VAULT = 'CAPH3KBZTQQCCP6QD5DRXFFFRAMTQVAGBTW5TLHEHLNJMXY7GKGIJBNQ'
const ACCOUNT = 'GCGHPXBYJVLZVL3V4XTJFBSQO6WMHS76CZKVPXPBAF2S7T6CZT2F5INR'
// Shaped like a secret key, made of one repeated letter: no real key.
const FAKE_SECRET = `S${'A'.repeat(55)}`

const onRun = vi.fn()
beforeEach(() => {
  vi.stubGlobal('matchMedia', () => ({ matches: true, addEventListener() {}, removeEventListener() {} }))
  render(<RunForm running={false} onRun={onRun} />)
})
afterEach(() => {
  cleanup()
  vi.unstubAllGlobals()
  onRun.mockReset()
})

const input = (label: RegExp) => screen.getByLabelText(label) as HTMLInputElement
const type = (label: RegExp, value: string) => fireEvent.change(input(label), { target: { value } })
const submit = () => fireEvent.click(screen.getByRole('button', { name: 'Check My Vault' }))
function chooseMainnet() {
  fireEvent.click(screen.getByRole('combobox', { name: /Network/ }))
  fireEvent.click(screen.getByRole('option', { name: /Mainnet/ }))
}

describe('Testnet, the default', () => {
  it('has the consent box and no Mainnet field, and runs with the vault alone', () => {
    expect(screen.getByText('Before you run this')).toBeTruthy()
    expect(screen.getByText(/To check a Mainnet vault, choose Mainnet above\./)).toBeTruthy()
    expect(screen.queryByText('Mainnet runs are read-only')).toBeNull()
    expect(screen.queryByLabelText(/Depositor address/)).toBeNull()

    type(/Contract address/, VAULT)
    submit()
    expect(onRun).not.toHaveBeenCalled()
    fireEvent.click(screen.getByRole('checkbox'))
    submit()
    expect(onRun.mock.calls).toEqual([[VAULT]])
  })
})

describe('Mainnet', () => {
  it('says that the run is read-only, links the coverage table, and asks for no consent', () => {
    chooseMainnet()
    const notice = screen.getByRole('group', { name: 'Mainnet runs are read-only' })
    expect(notice.textContent).toMatch(/No transaction is signed or sent, no private key is needed, and your vault is not touched/)
    expect(notice.textContent).toMatch(/four security checks are not run from this page\. The CLI can run them/)
    expect(notice.querySelector('a')!.getAttribute('href')).toBe('/docs/coverage')
    expect(screen.queryByRole('checkbox')).toBeNull()
    expect(screen.queryByText(/make real deposit, mint/)).toBeNull()
  })

  it('is chosen by a link to #check-mainnet, also a second time', () => {
    const link = document.createElement('a')
    link.href = '#check-mainnet'
    document.body.append(link)
    const notice = () => screen.queryByRole('group', { name: 'Mainnet runs are read-only' })
    expect(notice()).toBeNull()
    fireEvent.click(link)
    expect(notice()).not.toBeNull()
    fireEvent.click(screen.getByRole('combobox', { name: /Network/ }))
    fireEvent.click(screen.getByRole('option', { name: 'Testnet' }))
    expect(notice()).toBeNull()
    fireEvent.click(link)
    expect(notice()).not.toBeNull()
    link.remove()
    window.location.hash = ''
  })

  it('is chosen when the page is opened at #check-mainnet', () => {
    cleanup()
    window.location.hash = '#check-mainnet'
    render(<RunForm running={false} onRun={onRun} />)
    expect(screen.queryByRole('group', { name: 'Mainnet runs are read-only' })).not.toBeNull()
    window.location.hash = ''
  })

  it('runs without accounts, and with the ones that were given', () => {
    chooseMainnet()
    type(/Contract address/, VAULT)
    submit()
    expect(onRun).toHaveBeenLastCalledWith(VAULT, { network: 'mainnet' })
    type(/Holder address/, ` ${ACCOUNT} `)
    submit()
    expect(onRun).toHaveBeenLastCalledWith(VAULT, { network: 'mainnet', holder: ACCOUNT })
    type(/Depositor address/, ACCOUNT)
    submit()
    expect(onRun).toHaveBeenLastCalledWith(VAULT, { network: 'mainnet', depositor: ACCOUNT, holder: ACCOUNT })
  })

  it('does not run with an account that is not a public address', () => {
    chooseMainnet()
    type(/Contract address/, VAULT)
    type(/Depositor address/, VAULT)
    submit()
    expect(onRun).not.toHaveBeenCalled()
    expect(input(/Depositor address/).getAttribute('aria-invalid')).toBe('true')
    expect(screen.getByText(/^Invalid address\. It must start with "G"/)).toBeTruthy()
  })
})

describe('a pasted secret key', () => {
  it.each([/Contract address/, /Depositor address/, /Holder address/])('is removed from %s and never sent', (label) => {
    chooseMainnet()
    type(/Contract address/, VAULT)
    type(label, FAKE_SECRET)
    expect(input(label).value).toBe('')
    expect(input(label).getAttribute('aria-invalid')).toBe('true')
    expect(screen.getByText(/^Never paste a secret key/)).toBeTruthy()
    expect(document.body.innerHTML).not.toContain(FAKE_SECRET)
    submit()
    expect(JSON.stringify(onRun.mock.calls)).not.toContain(FAKE_SECRET)
    expect(screen.getByText(/^Never paste a secret key/)).toBeTruthy()
  })

  it('is also removed on Testnet', () => {
    type(/Contract address/, FAKE_SECRET)
    expect(input(/Contract address/).value).toBe('')
    expect(screen.getByText(/^Never paste a secret key/)).toBeTruthy()
  })
})
