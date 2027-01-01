/** Stellar account address (public key): "G" + 55 base32 characters. */
export const ACCOUNT_ADDRESS_RE = /^G[A-Z2-7]{55}$/

export const SECRET_REFUSED = 'Never paste a secret key. That input looked like a secret key or a recovery phrase, so it was removed and not sent.'

// The same rules as server/input.js.
const SECRET_KEY_RE = /(?:^|[^A-Za-z0-9])S[A-Za-z0-9]{55}(?![A-Za-z0-9])/i
const PHRASE_WORD_RE = /^(?:\d{1,2}[.):]?)?[a-z]{3,8}[.,;]?$/i
const PHRASE_MIN_WORDS = 12

/** A Stellar secret key ("S", 56 characters) or a recovery phrase of 12 or more words. */
export function looksLikeSecret(text: string) {
  if (SECRET_KEY_RE.test(text)) return true
  return text.split(/[\s,;]+/).filter((word) => PHRASE_WORD_RE.test(word)).length >= PHRASE_MIN_WORDS
}
