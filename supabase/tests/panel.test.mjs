// The panel and the recording together: the real web app (WEB_URL, built for the
// throwaway Supabase), the real backend with a stand-in for the CLI, and the database.
import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import { mkdtempSync } from 'node:fs'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { before, beforeEach, test } from 'node:test'
import { clear, signUp, sql, storeCheck, storeVisit } from './helpers.mjs'

const require = createRequire(import.meta.url)
const { serverWith, sleep, vaultFor, writeWrapper } = require('../../server/test/helpers.js')
const { WEB_URL, SUPABASE_URL, SUPABASE_SERVICE_KEY } = process.env

/** The session cookies @supabase/ssr sets for a signed-in browser. */
function cookiesOf(session) {
  const name = `sb-${new URL(SUPABASE_URL).hostname.split('.')[0]}-auth-token`
  const value = `base64-${Buffer.from(JSON.stringify(session)).toString('base64url')}`
  const parts = value.match(/.{1,3000}/g)
  return parts.map((part, i) => `${parts.length > 1 ? `${name}.${i}` : name}=${part}`).join('; ')
}
const open = async (path, cookie = '') => {
  const res = await fetch(`${WEB_URL}${path}`, { headers: { cookie }, redirect: 'manual' })
  return { status: res.status, headers: res.headers, text: await res.text() }
}

const REPORT = (id) => `/admin/checks/${id}`
let visitor
let owner
let ownerCookie
let adminCookie
before(async () => {
  ;[visitor, owner] = await Promise.all([signUp({ role: 'admin' }), signUp()])
  ownerCookie = cookiesOf(owner.session)
  adminCookie = cookiesOf((await owner.secondStep()).session)
})
beforeEach(() => {
  clear()
  sql(`insert into public.admins (user_id) values ('${owner.id}');`)
})

const MARK = 'sample-detail-7f3'
const opened = () => sql("select count(*) from public.admin_log where action = 'open_report'")
const check = () =>
  storeCheck({ vault: 'Q', end: { report: { result: [{ name: 'donation_attack', status: 'FAIL', detail: `${MARK}<img src=x onerror=alert(1)></script><script>alert(2)</script>` }] } } })

test('everyone but an admin gets the same 404 as for a page that does not exist', async () => {
  const id = await check()
  const missing = await open('/no-such-page')
  assert.equal(missing.status, 404)
  const title = /<title>.*?<\/title>/.exec(missing.text)[0]
  for (const [who, cookie] of [['anonymous', ''], ['a user', cookiesOf(visitor.session)], ['a forged cookie', cookiesOf({ ...visitor.session, access_token: 'x.y.z' })]]) {
    for (const path of ['/admin', '/admin/checks', REPORT(id), '/admin/users', '/admin/problems', '/admin/checks/export', '/admin/nothing']) {
      const { status, text } = await open(path, cookie)
      assert.equal(status, 404, `${who} ${path}`)
      assert.doesNotMatch(text, new RegExp(`>ADMIN<|Admin · Aegis|${MARK}|CQQQQQ`), `${who} ${path}`)
      if (text.includes('<title>')) assert.ok(text.includes(title), `${who} ${path}: title`)
    }
  }
  assert.equal(opened(), '0')
})

test('an admin without the second step is asked for it and sees no data', async () => {
  const id = await check()
  for (const path of ['/admin', '/admin/checks', REPORT(id), '/admin/users', '/admin/problems']) {
    const { status, text } = await open(path, ownerCookie)
    assert.equal(status, 200, path)
    assert.match(text, /Six-digit code/, path)
    assert.doesNotMatch(text, new RegExp(`${MARK}|CQQQQQ|Visits per day`), path)
  }
  assert.equal((await open('/admin/checks/export', ownerCookie)).status, 404)
  assert.equal(sql('select count(*) from public.admin_log'), '0')
})

test('an admin with the second step sees the pages; only opening a report is logged', async () => {
  const id = await check()
  await storeVisit()
  for (const [path, expected] of [['/admin', 'Visits per day'], ['/admin/checks', 'CQQQQQ'], ['/admin/users', owner.id.slice(0, 8)], ['/admin/problems', 'No problems in the last 30 days']]) {
    const { status, text } = await open(path, adminCookie)
    assert.equal(status, 200, path)
    assert.ok(text.includes(expected), path)
  }
  assert.equal(opened(), '0')
  const { status, text } = await open(REPORT(id), adminCookie)
  assert.equal(status, 200)
  assert.equal(opened(), '1')
  // What a contract wrote is shown, as text.
  assert.ok(text.includes(`${MARK}&lt;img`))
  assert.doesNotMatch(text, /<img src=x|<script>alert/)
  for (const missing of [randomUUID(), 'x', '../users']) assert.equal((await open(REPORT(encodeURIComponent(missing)), adminCookie)).status, 404, missing)
  assert.equal(opened(), '1')
})

test('the CSV has the filtered checks, no report, and is logged', async () => {
  await check()
  await storeCheck({ vault: 'B', network: 'mainnet' })
  const { status, headers, text } = await open('/admin/checks/export?network=testnet&days=7', adminCookie)
  assert.equal(status, 200)
  assert.match(headers.get('content-type'), /text\/csv/)
  assert.match(headers.get('cache-control'), /no-store/)
  assert.equal(text.trim().split('\r\n').length, 2)
  assert.match(text, /CQQQQ/)
  assert.ok(!text.includes(MARK))
  assert.equal(sql("select count(*) from public.admin_log where action = 'export_checks'"), '1')
})

test('a check that runs is in the database from start to end, and stays deleted when its owner deletes it', async () => {
  const cli = writeWrapper(mkdtempSync(join(tmpdir(), 'aegis-panel-test-')))
  const env = { RECORDING_ENABLED: 'true', SUPABASE_URL, SUPABASE_SECRET_KEY: SUPABASE_SERVICE_KEY }
  await serverWith(cli)({ timeoutMs: 15000, env }, async ({ base, finished }) => {
    const start = async (scenario) => {
      const res = await fetch(`${base}/api/check`, {
        method: 'POST',
        headers: { 'content-type': 'application/json', authorization: `Bearer ${visitor.token}` },
        body: JSON.stringify({ vault: vaultFor(scenario), recording_notice: true, session: randomUUID() }),
      })
      return (await res.json()).jobId
    }
    const until = async (query, value) => {
      for (let i = 0; i < 100; i += 1, await sleep(50)) if (sql(query) === value) return
      assert.equal(sql(query), value)
    }
    const first = await start('COMPLETE')
    await finished(first)
    await until(`select outcome, report is not null as stored, duration_ms is not null as timed from public.checks where id = '${first}'`, 'completed|t|t')
    assert.equal(sql(`select user_id from public.check_requests where check_id = '${first}'`), visitor.id)

    const second = await start('SLOW')
    await until(`select count(*) from public.check_requests where check_id = '${second}'`, '1')
    assert.equal((await visitor.rpc('delete_my_history')).data, 2)
    await finished(second)
    await sleep(500)
    assert.equal(sql('select count(*) from public.checks'), '0')

    const row = { id: randomUUID(), session: randomUUID(), path: '/privacy' }
    for (const active_ms of [0, 1500]) await fetch(`${base}/api/visit`, { method: 'POST', headers: { 'user-agent': 'Mozilla/5.0 (Windows NT 10.0)' }, body: JSON.stringify({ ...row, active_ms }) })
    await until('select path, active_ms, device from public.visits', '/privacy|1500|desktop')
  })
})
