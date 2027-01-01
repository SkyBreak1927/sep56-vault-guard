import { describe, expect, it } from 'vitest'
import { ACCOUNT_ADDRESS_RE, looksLikeSecret } from '../addressInput'

// Shaped like secrets, made of one repeated letter or word: no real key.
const FAKE_SECRET = `S${'A'.repeat(55)}`

describe('looksLikeSecret', () => {
  it.each([
    ['a secret key', FAKE_SECRET],
    ['one with spaces around it', `  ${FAKE_SECRET}\n`],
    ['one in lower case', FAKE_SECRET.toLowerCase()],
    ['one inside other text', `key=${FAKE_SECRET};`],
    ['12 words', Array(12).fill('example').join(' ')],
    ['24 numbered words', Array.from({ length: 24 }, (_, i) => `${i + 1}. example`).join('\n')],
  ])('recognises %s', (_, text) => expect(looksLikeSecret(text)).toBe(true))

  it.each([
    ['nothing', ''],
    ['a contract address', 'CAPH3KBZTQQCCP6QD5DRXFFFRAMTQVAGBTW5TLHEHLNJMXY7GKGIJBNQ'],
    ['an account address', 'GCGHPXBYJVLZVL3V4XTJFBSQO6WMHS76CZKVPXPBAF2S7T6CZT2F5INR'],
    ['a short key', FAKE_SECRET.slice(0, 55)],
    ['a few words', 'my vault address goes here'],
  ])('leaves %s alone', (_, text) => expect(looksLikeSecret(text)).toBe(false))
})

it('accepts account addresses only', () => {
  expect(ACCOUNT_ADDRESS_RE.test('GCGHPXBYJVLZVL3V4XTJFBSQO6WMHS76CZKVPXPBAF2S7T6CZT2F5INR')).toBe(true)
  expect(ACCOUNT_ADDRESS_RE.test('CAPH3KBZTQQCCP6QD5DRXFFFRAMTQVAGBTW5TLHEHLNJMXY7GKGIJBNQ')).toBe(false)
  expect(ACCOUNT_ADDRESS_RE.test(FAKE_SECRET)).toBe(false)
})
