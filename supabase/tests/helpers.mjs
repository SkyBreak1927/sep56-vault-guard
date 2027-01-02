// A throwaway Supabase, reached the way a browser and the backend reach it.
// Needs SUPABASE_URL, SUPABASE_ANON_KEY, SUPABASE_SERVICE_KEY and TEST_DB_COMMAND,
// a command that runs the SQL on its input as the owner of the database.
import { execSync } from 'node:child_process'
import { createHmac, randomUUID } from 'node:crypto'

const { SUPABASE_URL: URL_, SUPABASE_ANON_KEY: ANON, SUPABASE_SERVICE_KEY: SERVICE, TEST_DB_COMMAND } = process.env
if (!/^http:\/\/(127\.0\.0\.1|localhost)[:/]/.test(URL_ ?? '')) throw new Error('these tests only run against a local Supabase')

/** Runs SQL as the owner; rows come back as text, columns separated by "|". */
export const sql = (text) => execSync(TEST_DB_COMMAND, { input: text, encoding: 'utf8' }).trim()

async function call(path, { token = ANON, key = ANON, method = 'POST', body, prefer } = {}) {
  const res = await fetch(`${URL_}${path}`, {
    method,
    headers: { apikey: key, authorization: `Bearer ${token}`, 'content-type': 'application/json', ...(prefer && { prefer }) },
    body: body === undefined ? undefined : JSON.stringify(body),
  })
  const text = await res.text()
  return { status: res.status, data: text ? JSON.parse(text) : null }
}

// For the tables without an `id`.
const FILTER = { admins: `user_id=eq.${randomUUID()}`, daily_totals: 'day=eq.2020-01-01', admin_log: 'id=eq.1' }
/** The database as one caller sees it. */
const as = (token, key = ANON) => ({
  rpc: (name, body = {}) => call(`/rest/v1/rpc/${name}`, { token, key, body }),
  select: (table, columns = '*') => call(`/rest/v1/${table}?select=${columns}`, { token, key, method: 'GET' }),
  insert: (table, body, prefer = '') => call(`/rest/v1/${table}`, { token, key, body, prefer: `return=minimal${prefer}` }),
  patch: (table, id, body) => call(`/rest/v1/${table}?id=eq.${id}`, { token, key, method: 'PATCH', body, prefer: 'return=minimal' }),
  remove: (table, id) => call(`/rest/v1/${table}?${FILTER[table] ?? `id=eq.${id}`}`, { token, key, method: 'DELETE' }),
})
export const anon = as(ANON)
export const backend = as(SERVICE, SERVICE)

/** The six digits an authenticator app shows for `secret`. */
export function totp(secret) {
  const bits = [...secret.replace(/=+$/, '')].map((c) => 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567'.indexOf(c).toString(2).padStart(5, '0')).join('')
  const key = Buffer.from(bits.match(/.{8}/g).map((b) => parseInt(b, 2)))
  const counter = Buffer.alloc(8)
  counter.writeBigUInt64BE(BigInt(Math.floor(Date.now() / 30000)))
  const mac = createHmac('sha1', key).update(counter).digest()
  return String((mac.readUInt32BE(mac[19] & 15) & 0x7fffffff) % 1e6).padStart(6, '0')
}

/** A new account with a session; `secondStep()` enrols an authenticator and returns a caller that passed it. */
export async function signUp(data = {}) {
  const email = `sample-${randomUUID()}@example.test`
  const password = randomUUID()
  const { data: session } = await call('/auth/v1/signup', { body: { email, password, data } })
  const token = session.access_token
  if (!token) throw new Error(`no session: ${JSON.stringify(session)}`)
  return {
    ...as(token),
    id: session.user.id,
    session,
    token,
    email,
    password,
    changeMetadata: (changes) => call('/auth/v1/user', { token, method: 'PUT', body: { data: changes } }),
    async signInAgain() {
      const { data: next } = await call('/auth/v1/token?grant_type=password', { body: { email, password } })
      return as(next.access_token)
    },
    async secondStep() {
      const { data: factor } = await call('/auth/v1/factors', { token, body: { factor_type: 'totp', friendly_name: 'test' } })
      const { data: challenge } = await call(`/auth/v1/factors/${factor.id}/challenge`, { token, body: {} })
      const { data: next } = await call(`/auth/v1/factors/${factor.id}/verify`, { token, body: { challenge_id: challenge.id, code: totp(factor.totp.secret) } })
      if (!next.access_token) throw new Error(`second step: ${JSON.stringify(next)}`)
      return { ...as(next.access_token), token: next.access_token, session: next, secret: factor.totp.secret }
    },
  }
}

const VAULT = (letter) => `C${letter.repeat(55)}`
/** Stores a run the way the backend does, asked for by `requests` ({ user, session, joined }). */
export async function storeCheck({ vault = 'A', network = 'testnet', at = new Date(), requests = [{}], end } = {}) {
  const id = randomUUID()
  const requested_at = new Date(at).toISOString()
  const good = ({ status, data }) => {
    if (status >= 300) throw new Error(`${status} ${JSON.stringify(data)}`)
  }
  good(await backend.insert('checks', { id, network, vault: VAULT(vault), requested_at }, ',resolution=ignore-duplicates'))
  for (const { user = null, session = null, joined = false } of requests) {
    good(await backend.insert('check_requests', { check_id: id, network, joined, user_id: user, session_id: session, requested_at }))
  }
  if (end !== null) {
    good(await backend.patch('checks', id, {
      started_at: requested_at, finished_at: requested_at, duration_ms: 1000, outcome: 'completed',
      statuses: { total_assets: 'PASS', donation_attack: 'FAIL' }, report: { result: [{ name: 'donation_attack', detail: '<b>sample</b>' }] }, ...end,
    }))
  }
  return id
}
export async function storeVisit({ session = randomUUID(), at = new Date(), active = 1000, path = '/' } = {}) {
  const row = { id: randomUUID(), session_id: session, path, active_ms: active, device: 'desktop', country: null, referrer: null, started_at: new Date(at).toISOString() }
  const { status, data } = await backend.insert('visits', row, ',resolution=merge-duplicates')
  if (status >= 300) throw new Error(`${status} ${JSON.stringify(data)}`)
  return row
}
export const clear = () => sql('delete from public.check_requests; delete from public.checks; delete from public.visits; delete from public.daily_totals; delete from public.admin_log; delete from public.admins;')
