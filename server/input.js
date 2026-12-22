// What a visitor may send: checksum-checked public addresses, and a refusal of
// anything that looks like a secret. Nothing here logs or repeats an input.

const SECRET_MESSAGE =
  'Never paste a secret key. The input looks like a secret key or a recovery phrase, so it was refused and not stored. The checker only needs public addresses.';

// A Stellar secret key: "S" and 56 characters in all, anywhere in a text.
const SECRET_KEY_RE = /(?:^|[^A-Za-z0-9])S[A-Za-z0-9]{55}(?![A-Za-z0-9])/i;
// A recovery phrase has 12 to 24 short words, sometimes numbered.
const PHRASE_WORD_RE = /^(?:\d{1,2}[.):]?)?[a-z]{3,8}[.,;]?$/i;
const PHRASE_MIN_WORDS = 12;

function looksLikeSecret(text) {
  if (SECRET_KEY_RE.test(text)) return true;
  return text.split(/[\s,;]+/).filter((word) => PHRASE_WORD_RE.test(word)).length >= PHRASE_MIN_WORDS;
}

/** Whether any key or value of a parsed JSON body looks like a secret. */
function containsSecret(value) {
  if (typeof value === 'string') return looksLikeSecret(value);
  if (!value || typeof value !== 'object') return false;
  return Object.entries(value).some(([key, inner]) => looksLikeSecret(key) || containsSecret(inner));
}

const BASE32 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
const VERSION_BYTE = { G: 6 << 3, C: 2 << 3 };

function crc16(bytes) {
  let crc = 0;
  for (const byte of bytes) {
    crc ^= byte << 8;
    for (let i = 0; i < 8; i += 1) crc = crc & 0x8000 ? ((crc << 1) ^ 0x1021) & 0xffff : (crc << 1) & 0xffff;
  }
  return crc;
}

function base32Decode(text) {
  const out = [];
  let bits = 0;
  let count = 0;
  for (const char of text) {
    bits = ((bits << 5) | BASE32.indexOf(char)) & 0xfff;
    count += 5;
    if (count >= 8) {
      count -= 8;
      out.push((bits >> count) & 0xff);
    }
  }
  return Buffer.from(out);
}

function base32Encode(bytes) {
  let out = '';
  let bits = 0;
  let count = 0;
  for (const byte of bytes) {
    bits = ((bits << 8) | byte) & 0xfff;
    count += 8;
    while (count >= 5) {
      count -= 5;
      out += BASE32[(bits >> count) & 31];
    }
  }
  return out;
}

/** The Stellar address (StrKey) of 32 bytes: "G" for an account, "C" for a contract. */
function encodeAddress(kind, payload) {
  const body = Buffer.concat([Buffer.from([VERSION_BYTE[kind]]), payload]);
  const crc = crc16(body);
  return base32Encode(Buffer.concat([body, Buffer.from([crc & 0xff, crc >> 8])]));
}

/** Whether `text` is a well-formed address of that kind with a correct checksum. */
function isAddress(kind, text) {
  if (typeof text !== 'string' || !/^[A-Z2-7]{56}$/.test(text)) return false;
  const bytes = base32Decode(text);
  return bytes[0] === VERSION_BYTE[kind] && crc16(bytes.subarray(0, 33)) === bytes.readUInt16LE(33);
}

module.exports = { SECRET_MESSAGE, containsSecret, encodeAddress, isAddress };
