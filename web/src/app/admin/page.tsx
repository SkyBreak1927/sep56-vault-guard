import { Suspense } from 'react'
import { panel } from '@/components/styles'
import { adminState, readOverview } from '@/lib/admin'
import { duration, percent, readQuery } from '@/lib/adminView'
import { AdminShell } from '@/sections/admin/AdminShell'
import { DailyChart } from '@/sections/admin/DailyChart'
import { Empty, Loading, PeriodFilter } from '@/sections/admin/parts'

/** Records are kept for 12 months; an older one means that the daily deletion does not run. */
const isOverdue = (oldest: string | null) => oldest !== null && Date.now() - Date.parse(oldest) > 370 * 24 * 3600 * 1000

export default async function OverviewPage({ searchParams }: PageProps<'/admin'>) {
  const { days } = readQuery(await searchParams)
  return (
    <AdminShell page="Overview" actions={<PeriodFilter path="/admin" days={days} />}>
      <Suspense key={days} fallback={<Loading />}>
        <Numbers days={days} />
      </Suspense>
    </AdminShell>
  )
}

/** Amounts side by side, as bars of one length scale. */
function Bars({ title, rows, empty }: { title: string; rows: { label: string; count: number; mono?: boolean }[]; empty: string }) {
  const most = Math.max(...rows.map(({ count }) => count), 1)
  const shown = rows.some(({ count }) => count > 0)
  return (
    <section className={`${panel} flex flex-col gap-space-md p-space-lg max-md:p-space-md`}>
      <h2 className="text-headline-md text-fg">{title}</h2>
      {shown ? (
        <dl className="flex flex-col gap-space-md">
          {rows.map(({ label, count, mono }) => (
            <div key={label} className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-space-md gap-y-space-xs">
              <dt className={`truncate ${mono ? 'font-mono text-code-md text-fg' : 'text-body-md text-fg'}`}>{label}</dt>
              <dd className="text-body-md text-fg tabular-nums">{count}</dd>
              <dd aria-hidden="true" className="col-span-2 h-1.5 rounded-full bg-raised">
                <span className="block h-full rounded-full bg-accent" style={{ width: `${(count / most) * 100}%` }} />
              </dd>
            </div>
          ))}
        </dl>
      ) : (
        <p className="text-body-md text-muted">{empty}</p>
      )}
    </section>
  )
}

async function Numbers({ days }: { days: number }) {
  if ((await adminState()) !== 'ok') return null
  const data = await readOverview(days)
  const overdue = isOverdue(data.oldest)
  const numbers = [
    { label: 'Checks', value: data.checks, note: data.joined === 1 ? '1 more visitor joined one' : `${data.joined} more visitors joined one` },
    { label: 'Visits', value: data.sessions, note: 'browser tabs, not people' },
    { label: 'Active accounts', value: data.active_users, note: 'signed in and ran a check' },
    { label: 'Time on site', value: duration(data.median_active_ms), note: 'median per visit' },
    { label: 'Visits with a check', value: percent(data.sessions_with_check, data.sessions), note: `${data.sessions_with_check} of ${data.sessions}` },
  ]
  return (
    <>
      {overdue && (
        <p role="alert" className="rounded border border-warn/30 bg-warn/5 p-space-md text-body-md text-pretty text-fg">
          Some records are older than 12 months. The daily deletion in the database is not running: check the job
          “aegis-purge-expired”.
        </p>
      )}
      {data.checks === 0 && data.sessions === 0 ? (
        <Empty title={`Nothing in the last ${days} days`}>Checks and visits show up here once recording is switched on and someone uses the site.</Empty>
      ) : (
        <>
          <dl className={`${panel} grid grid-cols-2 gap-px overflow-hidden bg-line lg:grid-cols-5`}>
            {numbers.map(({ label, value, note }) => (
              <div key={label} className="flex flex-col gap-space-xs bg-surface p-space-md max-lg:last:col-span-2 lg:px-space-lg">
                <dt className="text-body-md text-muted">{label}</dt>
                <dd className="text-headline-lg text-fg tabular-nums">{value}</dd>
                <dd className="text-body-sm text-pretty text-muted">{note}</dd>
              </div>
            ))}
          </dl>
          <div className="grid items-start gap-space-lg lg:grid-cols-2">
            <DailyChart title="Checks per day" unit={['check', 'checks']} days={data.daily.map(({ day, checks }) => ({ day, count: checks }))} />
            <DailyChart title="Visits per day" unit={['visit', 'visits']} days={data.daily.map(({ day, sessions }) => ({ day, count: sessions }))} />
            <Bars
              title="Network"
              empty="No checks in this period."
              rows={[
                { label: 'Testnet', count: data.testnet },
                { label: 'Mainnet', count: data.mainnet },
              ]}
            />
            <Bars
              title="Checks that fail most"
              empty="No check failed in this period."
              rows={data.failing.map(({ check, count }) => ({ label: check, count, mono: true }))}
            />
          </div>
          <p className="text-body-md text-pretty text-muted">
            Days are in UTC. Visitors whose browser asks not to be tracked are not in the visits, so the real numbers are higher.
          </p>
        </>
      )}
    </>
  )
}
