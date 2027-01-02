import { describe, expect, it } from 'vitest'
import { checksCsv, duration, percent, readQuery, withQuery } from '@/lib/adminView'
import type { CheckRow } from '@/lib/admin'

describe('readQuery', () => {
  it('falls back to 30 days, page 1 and no filter for anything it does not know', () => {
    const plain = { days: 30, page: 1, network: undefined, outcome: undefined, vault: undefined }
    expect(readQuery({})).toEqual(plain)
    expect(readQuery({ days: '31', page: '-2', network: 'futurenet', outcome: 'toString', vault: "'; drop table" })).toEqual(plain)
    expect(readQuery({ days: '1e9', page: '1.5', network: '', outcome: '', vault: ' ' })).toEqual(plain)
  })
  it('keeps what it knows, and the first of repeated values', () => {
    expect(readQuery({ days: '7', page: '3', network: ['mainnet', 'testnet'], outcome: 'running', vault: ' cab2 ' })).toEqual({
      days: 7, page: 3, network: 'mainnet', outcome: 'running', vault: 'CAB2',
    })
  })
})

it('withQuery leaves empty parameters out', () => {
  expect(withQuery('/a', { days: 7, page: undefined, vault: '' })).toBe('/a?days=7')
  expect(withQuery('/a', {})).toBe('/a')
})

it('formats durations and shares', () => {
  expect([duration(null), duration(400), duration(59_600), duration(65_000)]).toEqual(['–', '0 s', '1 min 0 s', '1 min 5 s'])
  expect([percent(1, 3), percent(0, 5), percent(0, 0)]).toEqual(['33%', '0%', '–'])
})

it('the CSV quotes what needs it and never starts a cell with a formula', () => {
  const row = {
    id: 'i', requested_at: 't', network: 'testnet', vault: '=HYPERLINK("http://x.test")', outcome: null, error_kind: 'a,b\nc', duration_ms: 5,
    tool_version: '@x', tool_commit: '-1', requests: 2, signed_in: true, statuses: { deposit: 'PASS' },
  } satisfies CheckRow
  const [head, ...rest] = checksCsv([row], ['deposit', 'mint']).split('\r\n')
  expect(head).toBe('id,requested_at,network,vault,outcome,error_kind,duration_ms,tool_version,tool_commit,requests,signed_in,deposit,mint')
  expect(rest.join('\r\n')).toBe(`i,t,testnet,"'=HYPERLINK(""http://x.test"")",,"a,b\nc",5,'@x,'-1,2,true,PASS,\r\n`)
})
