// Who can read, change and delete what, asked through the API like an attacker would.
import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import { before, beforeEach, test } from 'node:test'
import { anon, backend, clear, signUp, sql, storeCheck, storeVisit } from './helpers.mjs'

const TABLES = ['admins', 'checks', 'check_requests', 'visits', 'daily_totals', 'admin_log']
const PANEL = [
  ['admin_overview', { days: 30 }], ['admin_checks', { days: 30 }], ['admin_problems', { days: 30 }], ['admin_users', {}],
  ['admin_open_report', { wanted: randomUUID() }], ['admin_log_export', {}],
]
const OPEN_COLUMNS = 'id,network,vault,outcome,statuses'

let a
let b
let owner
let admin
before(async () => {
  ;[a, b, owner] = await Promise.all([signUp(), signUp(), signUp()])
  admin = await owner.secondStep()
})
beforeEach(() => {
  clear()
  sql(`insert into public.admins (user_id) values ('${owner.id}');`)
})

const refused = ({ status, data }, what) => assert.ok([401, 403].includes(status) && data.code === '42501', `${what}: ${status} ${JSON.stringify(data)}`)

test('a visitor who is not signed in can read, write and call nothing', async () => {
  await storeCheck()
  for (const table of TABLES) refused(await anon.select(table), `select ${table}`)
  refused(await anon.select('checks', OPEN_COLUMNS), 'select checks by column')
  refused(await anon.insert('visits', { id: randomUUID(), session_id: randomUUID(), path: '/', device: 'desktop' }), 'insert a visit')
  refused(await anon.insert('admins', { user_id: a.id }), 'insert an admin')
  for (const [name, body] of [...PANEL, ['admin_state', {}], ['my_history', {}], ['delete_my_history', {}], ['purge_expired', {}]]) refused(await anon.rpc(name, body), name)
})

test('a signed-in user gets nothing of the panel and sees no row of anyone else', async () => {
  const mine = await storeCheck({ requests: [{ user: a.id }] })
  await storeCheck({ requests: [{ user: b.id }, {}] })
  await storeVisit()
  assert.equal((await a.rpc('admin_state')).data, 'none')
  for (const [name, body] of PANEL) refused(await a.rpc(name, body), name)
  refused(await a.rpc('purge_expired'), 'purge_expired')
  for (const table of ['admins', 'daily_totals', 'checks']) refused(await a.select(table), `select ${table}`)
  for (const [table, columns] of [['checks', OPEN_COLUMNS], ['visits', '*'], ['admin_log', '*']]) {
    assert.deepEqual(await a.select(table, columns), { status: 200, data: [] }, table)
  }
  assert.deepEqual((await a.select('check_requests', 'check_id,user_id')).data, [{ check_id: mine, user_id: a.id }])
  for (const [table, row] of [
    ['checks', { id: randomUUID(), network: 'testnet', vault: `C${'A'.repeat(55)}` }], ['check_requests', { check_id: mine, network: 'testnet', user_id: a.id }],
    ['visits', { id: randomUUID(), session_id: randomUUID(), path: '/', device: 'desktop' }], ['admins', { user_id: a.id }],
    ['admin_log', { admin_id: a.id, action: 'open_report' }],
  ]) refused(await a.insert(table, row), `insert ${table}`)
  refused(await a.patch('checks', mine, { outcome: 'failed' }), 'change a check')
  for (const table of ['checks', 'check_requests']) refused(await a.remove(table, mine), `delete from ${table}`)
})

test('a user who calls themself admin in user_metadata is not one, with or without two steps', async () => {
  const liar = await signUp({ role: 'admin', is_admin: true })
  await liar.changeMetadata({ role: 'admin', aal: 'aal2', app_metadata: { role: 'admin' } })
  for (const caller of [await liar.signInAgain(), await liar.secondStep()]) {
    assert.equal((await caller.rpc('admin_state')).data, 'none')
    for (const [name, body] of PANEL) refused(await caller.rpc(name, body), name)
  }
})

test('an admin without the second step is told so and gets no data', async () => {
  await storeCheck()
  await storeVisit()
  for (const caller of [owner, await owner.signInAgain()]) {
    assert.equal((await caller.rpc('admin_state')).data, 'needs_aal2')
    for (const [name, body] of PANEL) refused(await caller.rpc(name, body), name)
    for (const [table, columns] of [['checks', OPEN_COLUMNS], ['check_requests', '*'], ['visits', '*'], ['admin_log', '*']]) {
      assert.deepEqual((await caller.select(table, columns)).data, [], table)
    }
  }
  assert.equal(sql('select count(*) from public.admin_log'), '0')
})

test('an admin with the second step reads the panel, and every opened report is logged', async () => {
  const session = randomUUID()
  const id = await storeCheck({ requests: [{ user: a.id, session }, { joined: true }] })
  await storeCheck({ network: 'mainnet', vault: 'B', end: { outcome: 'timeout', error_kind: 'timeout', statuses: null, report: null } })
  await storeCheck({ vault: 'D', end: null, at: Date.now() - 2 * 3600 * 1000 })
  await backend.insert('check_requests', { network: 'testnet', refused: 'queue_full' })
  await storeVisit({ session, active: 1000 })
  await storeVisit({ session, active: 2000, path: '/docs' })
  await storeVisit({ active: 9000 })

  assert.equal((await admin.rpc('admin_state')).data, 'ok')
  const { data: overview } = await admin.rpc('admin_overview', { days: 7 })
  const { daily, oldest, ...totals } = overview
  assert.deepEqual(totals, {
    checks: 3, joined: 1, testnet: 2, mainnet: 1, sessions: 2, active_users: 1, median_active_ms: 6000, sessions_with_check: 1,
    failing: [{ check: 'donation_attack', count: 1 }],
  })
  assert.ok(Date.parse(oldest) < Date.now())
  assert.equal(daily.length, 7)
  assert.equal(daily.reduce((sum, day) => sum + day.checks, 0), 3)
  assert.equal(daily.reduce((sum, day) => sum + day.sessions, 0), 2)

  const { data: checks } = await admin.rpc('admin_checks', { days: 7 })
  assert.equal(checks.total, 3)
  assert.ok(checks.rows.every((row) => !('report' in row)))
  const row = checks.rows.find((each) => each.id === id)
  assert.deepEqual([row.requests, row.signed_in, row.outcome], [2, true, 'completed'])
  const count = async (filters) => (await admin.rpc('admin_checks', { days: 7, ...filters })).data.total
  assert.deepEqual(await Promise.all([{ network_filter: 'mainnet' }, { outcome_filter: 'running' }, { vault_filter: 'cbbb' }, { vault_filter: '%' }].map(count)), [1, 1, 1, 0])
  const second = (await admin.rpc('admin_checks', { days: 7, page: 2, page_size: 2 })).data
  assert.deepEqual([second.total, second.rows.length], [3, 1])

  const { data: problems } = await admin.rpc('admin_problems', { days: 7 })
  assert.deepEqual([problems.total, problems.counts], [3, { timeout: 1, lost: 1, refused: 1 }])

  const { data: users } = await admin.rpc('admin_users', { page_size: 100 })
  assert.deepEqual(Object.keys(users.rows[0]).sort(), ['checks', 'created_at', 'id', 'last_active'])
  assert.equal(users.rows.find((each) => each.id === a.id).checks, 1)
  assert.ok(!JSON.stringify(users).includes('@'), 'no email address')

  // The report only comes out through the function that logs it.
  refused(await admin.select('checks', 'id,report'), 'the report column')
  assert.equal(sql('select count(*) from public.admin_log'), '0')
  assert.equal((await admin.rpc('admin_open_report', { wanted: id })).data.report.result[0].detail, '<b>sample</b>')
  assert.equal((await admin.rpc('admin_open_report', { wanted: randomUUID() })).data, null)
  await admin.rpc('admin_log_export')
  const { data: log } = await admin.select('admin_log', 'admin_id,action,check_id')
  assert.deepEqual(log, [{ admin_id: owner.id, action: 'open_report', check_id: id }, { admin_id: owner.id, action: 'export_checks', check_id: null }])

  // Not even an admin changes records, the log, or who is an admin.
  for (const table of TABLES) refused(await admin.remove(table, id), `delete from ${table}`)
  refused(await admin.insert('admins', { user_id: a.id }), 'add an admin')
  refused(await admin.insert('admin_log', { admin_id: a.id, action: 'open_report' }), 'write the log')
  refused(await admin.rpc('purge_expired'), 'purge_expired')
})

test('someone who is no longer an admin loses access at once', async () => {
  sql('delete from public.admins')
  assert.equal((await admin.rpc('admin_state')).data, 'none')
  for (const [name, body] of PANEL) refused(await admin.rpc(name, body), name)
})

test('the backend can write, but not read reports, admins, people or the log', async () => {
  const id = await storeCheck()
  for (const table of ['checks', 'admins', 'check_requests', 'daily_totals', 'admin_log']) refused(await backend.select(table), `select ${table}`)
  refused(await backend.select('checks', 'report'), 'the report')
  refused(await backend.insert('admins', { user_id: a.id }), 'add an admin')
  for (const table of TABLES) refused(await backend.remove(table, id), `delete from ${table}`)
  for (const [name, body] of [...PANEL, ['purge_expired', {}]]) refused(await backend.rpc(name, body), name)
})

test('a page view is updated in place', async () => {
  const visit = await storeVisit({ active: 1000 })
  const { started_at, ...later } = visit
  await backend.insert('visits', { ...later, active_ms: 5000 }, ',resolution=merge-duplicates')
  assert.equal(sql('select count(*), max(active_ms) from public.visits'), '1|5000')
})

test('the database refuses what the backend should never send', async () => {
  const visit = { id: randomUUID(), session_id: randomUUID(), path: '/', device: 'desktop' }
  for (const change of [{ path: '/?q=1' }, { device: 'iPhone 19' }, { country: 'Indonesia' }, { referrer: 'x.test/page' }]) {
    assert.equal((await backend.insert('visits', { ...visit, ...change })).status, 400, JSON.stringify(change))
  }
})

// --- A user's own history ----------------------------------------------------------

test('a user deletes their own history: links, page views, and runs nobody else asked for', async () => {
  const session = randomUUID()
  const alone = await storeCheck({ requests: [{ user: a.id, session }] })
  const shared = await storeCheck({ requests: [{ user: a.id }, { user: b.id, joined: true }] })
  const withAnonymous = await storeCheck({ requests: [{ user: a.id }, { joined: true }] })
  const others = await storeCheck({ requests: [{ user: b.id }] })
  await storeVisit({ session })
  const kept = await storeVisit()
  assert.equal((await a.rpc('my_history')).data.checks, 3)
  assert.equal((await a.rpc('delete_my_history')).data, 3)
  assert.equal((await a.rpc('my_history')).data.checks, 0)
  assert.equal((await b.rpc('my_history')).data.checks, 2)
  assert.deepEqual(sql('select id from public.checks').split('\n').sort(), [shared, withAnonymous, others].sort())
  assert.equal(sql(`select count(*) from public.check_requests where user_id = '${a.id}'`), '0')
  assert.equal(sql('select id from public.visits'), kept.id)

  // A run that was going while it was deleted does not come back when it ends.
  await backend.patch('checks', alone, { outcome: 'completed', report: {} })
  assert.equal(sql(`select count(*) from public.checks where id = '${alone}'`), '0')
})

test('deleting an account deletes its history', async () => {
  const gone = await signUp()
  const alone = await storeCheck({ requests: [{ user: gone.id }] })
  const shared = await storeCheck({ requests: [{ user: gone.id }, { user: b.id, joined: true }] })
  sql(`delete from auth.users where id = '${gone.id}'`)
  assert.equal(sql(`select id from public.checks where id in ('${alone}', '${shared}')`), shared)
})

// --- Twelve months -----------------------------------------------------------------

test('after twelve months only the totals of a day are left', async () => {
  const day = 24 * 3600 * 1000
  const old = new Date(Date.now() - 400 * day)
  const session = randomUUID()
  await storeCheck({ at: old, requests: [{ user: a.id, session }, { joined: true }] })
  await storeCheck({ at: old, network: 'mainnet', end: { outcome: 'failed', report: null } })
  await storeVisit({ at: old, session })
  await storeVisit({ at: old, session, path: '/docs' })
  const recent = await storeCheck({ at: Date.now() - 360 * day })
  const recentVisit = await storeVisit({ at: Date.now() - 360 * day })

  assert.equal(sql('select public.purge_expired()'), '1')
  assert.equal(sql('select id from public.checks'), recent)
  assert.equal(sql('select id from public.visits'), recentVisit.id)
  assert.equal(sql('select count(*) from public.check_requests'), '1')
  const totals = `${old.toISOString().slice(0, 10)}|2|1|1|1|2`
  assert.equal(sql('select * from public.daily_totals'), totals)

  assert.equal(sql('select public.purge_expired()'), '0')
  assert.equal(sql('select * from public.daily_totals'), totals)
})

test('the deletion is scheduled inside the database', { skip: !process.env.EXPECT_CRON && 'this database has no pg_cron' }, () => {
  assert.equal(sql("select schedule, command, active from cron.job where jobname = 'aegis-purge-expired'"), '17 3 * * *|select public.purge_expired()|t')
})
