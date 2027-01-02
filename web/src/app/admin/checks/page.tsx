import { Suspense } from 'react'
import { DownloadIcon } from '@/components/Icons'
import { field, fieldLabel, secondaryButton } from '@/components/styles'
import { adminState, readChecks, type CheckRow } from '@/lib/admin'
import { duration, OUTCOMES, readQuery, shortAddress, utc, withQuery } from '@/lib/adminView'
import { AdminShell } from '@/sections/admin/AdminShell'
import { Cell, Empty, Head, Loading, Pages, PeriodFilter, reportHref, Table, tableLink } from '@/sections/admin/parts'

type Filters = ReturnType<typeof readQuery>

export default async function ChecksPage({ searchParams }: PageProps<'/admin/checks'>) {
  const query = readQuery(await searchParams)
  const { page, ...filters } = query
  return (
    <AdminShell page="Checks" actions={<PeriodFilter path="/admin/checks" params={filters} days={query.days} />}>
      <FilterForm {...query} />
      <Suspense key={JSON.stringify(query)} fallback={<Loading />}>
        <Rows {...query} />
      </Suspense>
    </AdminShell>
  )
}

function Choice({ name, label, value, options }: { name: string; label: string; value?: string; options: Record<string, string> }) {
  return (
    <div className="flex flex-col gap-space-xs">
      <label htmlFor={name} className={fieldLabel}>
        {label}
      </label>
      <select id={name} name={name} defaultValue={value ?? ''} className={`${field} cursor-pointer pointer-coarse:h-11`}>
        <option value="">All</option>
        {Object.entries(options).map(([key, text]) => (
          <option key={key} value={key}>
            {text}
          </option>
        ))}
      </select>
    </div>
  )
}

function FilterForm({ days, network, outcome, vault }: Filters) {
  return (
    <form key={`${network}${outcome}${vault}`} className="grid grid-cols-2 items-end gap-space-md lg:grid-cols-[10rem_12rem_minmax(0,1fr)_auto_auto]">
      <input type="hidden" name="days" value={days} />
      <Choice name="network" label="Network" value={network} options={{ testnet: 'Testnet', mainnet: 'Mainnet' }} />
      <Choice name="outcome" label="Outcome" value={outcome} options={OUTCOMES} />
      <div className="flex flex-col gap-space-xs max-lg:col-span-2">
        <label htmlFor="vault" className={fieldLabel}>
          Vault address starts with
        </label>
        <input id="vault" name="vault" defaultValue={vault} placeholder="C…" maxLength={56} spellCheck={false} autoComplete="off" className={`${field} font-mono text-code-md pointer-coarse:h-11`} />
      </div>
      <button type="submit" className={`${secondaryButton} pointer-coarse:h-11`}>
        Apply filters
      </button>
      <a href={withQuery(`${process.env.NEXT_PUBLIC_BASE_PATH ?? ''}/admin/checks/export`, { days, network, outcome, vault })} className={`${secondaryButton} pointer-coarse:h-11`}>
        <DownloadIcon className="size-4" />
        Export CSV
      </a>
    </form>
  )
}

/** "1 fail, 2 no verdict" of a completed check; otherwise how it ended. */
function Result({ outcome, statuses }: CheckRow) {
  if (outcome !== 'completed' || !statuses) return <span className="text-muted">{OUTCOMES[outcome ?? 'running']}</span>
  const values = Object.values(statuses)
  const failed = values.filter((status) => status === 'FAIL').length
  const open = values.filter((status) => status === 'INCONCLUSIVE').length
  return (
    <span className={failed ? 'text-fail' : open ? 'text-warn' : 'text-pass'}>
      {failed || open ? [failed && `${failed} fail`, open && `${open} no verdict`].filter(Boolean).join(', ') : 'No fail'}
    </span>
  )
}

async function Rows({ page, ...filters }: Filters) {
  if ((await adminState()) !== 'ok') return null
  const { total, rows } = await readChecks(filters, page)
  if (total === 0) return <Empty title="No checks found">Try a longer period or fewer filters.</Empty>
  return (
    <>
      <Table
        label="Checks"
        head={
          <>
            <Head>Time (UTC)</Head>
            <Head>Vault</Head>
            <Head wide>Network</Head>
            <Head>Result</Head>
            <Head wide right>Duration</Head>
            <Head wide right>Asked by</Head>
            <Head wide>Version</Head>
          </>
        }
      >
        {rows.map((row) => (
          <tr key={row.id}>
            <Cell mono>{utc(row.requested_at)}</Cell>
            <Cell mono>
              <a href={reportHref(row.id)} title={row.vault} className={tableLink}>
                <span className="max-md:hidden">{shortAddress(row.vault)}</span>
                <span className="md:hidden">{row.vault.slice(0, 6)}…</span>
              </a>
            </Cell>
            <Cell wide>{row.network === 'mainnet' ? 'Mainnet' : 'Testnet'}</Cell>
            <Cell>
              <Result {...row} />
            </Cell>
            <Cell wide right>{duration(row.duration_ms)}</Cell>
            <Cell wide right>{`${row.requests}${row.signed_in ? ', signed in' : ''}`}</Cell>
            <Cell wide mono>{row.tool_version ?? '–'}</Cell>
          </tr>
        ))}
      </Table>
      <Pages path="/admin/checks" params={filters} page={page} total={total} />
    </>
  )
}
