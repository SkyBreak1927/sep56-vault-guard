import { Suspense } from 'react'
import { panel } from '@/components/styles'
import { adminState, readProblems, type ProblemRow } from '@/lib/admin'
import { CAUSES, PROBLEMS, readQuery, shortAddress } from '@/lib/adminView'
import { AdminShell } from '@/sections/admin/AdminShell'
import { Cell, Empty, Head, Loading, Pages, PeriodFilter, reportHref, Table, tableLink, Time } from '@/sections/admin/parts'

export default async function ProblemsPage({ searchParams }: PageProps<'/admin/problems'>) {
  const { days, page } = readQuery(await searchParams)
  return (
    <AdminShell page="Problems" actions={<PeriodFilter path="/admin/problems" days={days} />}>
      <p className="max-w-prose text-body-md text-pretty text-muted">
        Checks that ended without a result, and requests the server turned away. A vault that fails a check is not a problem and is
        not listed here.
      </p>
      <Suspense key={`${days} ${page}`} fallback={<Loading />}>
        <Rows days={days} page={page} />
      </Suspense>
    </AdminShell>
  )
}

const KINDS = Object.keys(PROBLEMS) as ProblemRow['kind'][]

async function Rows({ days, page }: { days: number; page: number }) {
  if ((await adminState()) !== 'ok') return null
  const { total, counts, rows } = await readProblems(days, page)
  if (total === 0) return <Empty title={`No problems in the last ${days} days`}>Every check that was asked for ran and gave a result.</Empty>
  return (
    <>
      <dl className={`${panel} grid grid-cols-2 gap-px overflow-hidden bg-line md:grid-cols-4`}>
        {KINDS.map((kind) => (
          <div key={kind} className="flex items-baseline justify-between gap-space-sm bg-surface p-space-md lg:px-space-lg">
            <dt className="text-body-md text-muted">{PROBLEMS[kind]}</dt>
            <dd className="text-headline-md text-fg tabular-nums">{counts[kind] ?? 0}</dd>
          </div>
        ))}
      </dl>
      <Table
        label="Problems"
        head={
          <>
            <Head>Time (UTC)</Head>
            <Head>What happened</Head>
            <Head wide>Network</Head>
            <Head>Vault</Head>
          </>
        }
      >
        {rows.map((row) => (
          <tr key={row.id}>
            <Cell mono>
              <Time at={row.at} />
            </Cell>
            <Cell wrap>
              <span className="text-fg">{PROBLEMS[row.kind]}</span>
              <span className="text-muted">{row.cause && row.cause !== row.kind ? `: ${CAUSES[row.cause] ?? row.cause}` : ''}</span>
            </Cell>
            <Cell wide>{row.network === 'mainnet' ? 'Mainnet' : 'Testnet'}</Cell>
            <Cell mono>
              {row.vault && row.check_id ? (
                <a href={reportHref(row.check_id)} title={row.vault} className={tableLink}>
                  <span className="max-md:hidden">{shortAddress(row.vault)}</span>
                  <span className="md:hidden">{row.vault.slice(0, 6)}…</span>
                </a>
              ) : (
                <span className="text-muted">not saved</span>
              )}
            </Cell>
          </tr>
        ))}
      </Table>
      <Pages path="/admin/problems" params={{ days }} page={page} total={total} />
    </>
  )
}
