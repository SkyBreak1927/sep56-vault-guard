import Link from 'next/link'
import { notFound } from 'next/navigation'
import type { ReactNode } from 'react'
import { StatusBadge } from '@/components/StatusBadge'
import { codeBlock, panel, secondaryButton } from '@/components/styles'
import { CHECK_STATUSES, type CheckStatus } from '@/config/checks'
import { adminState, openReport, type StoredCheck } from '@/lib/admin'
import { CAUSES, duration, OUTCOMES, utc } from '@/lib/adminView'
import { AdminShell } from '@/sections/admin/AdminShell'

const UUID_RE = /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/

/** A copy of one stored report. Everything in it is shown as text: it came from a contract. */
export default async function ReportPage({ params }: PageProps<'/admin/checks/[id]'>) {
  const { id } = await params
  // Opening is logged, so it is only asked for once the visitor is known to be an admin.
  const check = (await adminState()) === 'ok' && UUID_RE.test(id) ? await openReport(id) : null
  if (!check && (await adminState()) === 'ok') notFound()
  return (
    <AdminShell
      page="Report"
      actions={
        <Link href="/admin/checks" prefetch={false} className={`${secondaryButton} pointer-coarse:h-11`}>
          All checks
        </Link>
      }
    >
      {check && <Report check={check} />}
    </AdminShell>
  )
}

const Fact = ({ label, children, mono }: { label: string; children: ReactNode; mono?: boolean }) => (
  <div className="flex min-w-0 flex-col gap-space-xs">
    <dt className="text-body-md text-muted">{label}</dt>
    <dd className={`break-all text-fg ${mono ? 'font-mono text-code-md' : 'text-body-md'}`}>{children}</dd>
  </div>
)

function Report({ check }: { check: StoredCheck }) {
  const { report } = check
  const rows = report?.result ?? []
  const status = (value: string) => {
    const known = value.toLowerCase() as CheckStatus
    return CHECK_STATUSES.includes(known) ? known : 'pending'
  }
  return (
    <>
      <p className="text-body-md text-muted">Opening this report was logged.</p>
      <dl className={`${panel} grid gap-space-lg p-space-lg md:grid-cols-3`}>
        <div className="md:col-span-2">
          <Fact label="Vault" mono>{check.vault}</Fact>
        </div>
        <Fact label="Network">{check.network === 'mainnet' ? 'Mainnet' : 'Testnet'}</Fact>
        <Fact label="Outcome">{OUTCOMES[check.outcome ?? 'running']}</Fact>
        <Fact label="Cause">{check.error_kind ? (CAUSES[check.error_kind] ?? check.error_kind) : '–'}</Fact>
        <Fact label="Asked by">{check.requests === 1 ? '1 visitor' : `${check.requests} visitors`}</Fact>
        <Fact label="Asked at (UTC)">{utc(check.requested_at)}</Fact>
        <Fact label="Duration">{duration(check.duration_ms)}</Fact>
        <Fact label="Tool version" mono>{[check.tool_version, check.tool_commit?.slice(0, 7)].filter(Boolean).join(' · ') || '–'}</Fact>
      </dl>

      {report?.preflight && (
        <section className={`${panel} flex flex-col gap-space-sm p-space-lg`}>
          <h2 className="text-headline-md text-fg">No check ran</h2>
          <p className="text-body-md break-words text-muted">{report.preflight.problem}</p>
          <p className={`${codeBlock} text-muted`}>{report.preflight.code}</p>
        </section>
      )}

      {rows.length > 0 && (
        <section className={panel}>
          <h2 className="border-b border-line px-space-lg py-space-md text-headline-md text-fg max-md:px-space-md">Results</h2>
          <ul>
            {rows.map((row) => (
              <li key={row.name} className="flex flex-col gap-space-sm border-b border-line-row px-space-lg py-space-md last:border-0 max-md:px-space-md">
                <div className="flex flex-wrap items-center justify-between gap-space-sm">
                  <span className="font-mono text-code-md text-fg">{row.name}</span>
                  <StatusBadge status={status(row.status)} />
                </div>
                {row.reason && <p className="text-body-md text-pretty text-muted">{row.reason.message}</p>}
                {row.detail && <p className={`${codeBlock} whitespace-pre-wrap text-muted`}>{row.detail}</p>}
                {row.raw_error && <p className={`${codeBlock} whitespace-pre-wrap text-muted`}>{row.raw_error}</p>}
              </li>
            ))}
          </ul>
        </section>
      )}

      {report ? (
        <details className={`${panel} p-space-lg text-body-md text-muted max-md:p-space-md`}>
          <summary className="flex min-h-6 cursor-pointer items-center rounded-sm pointer-coarse:min-h-11 can-hover:text-fg">Full report as JSON</summary>
          <pre className={`${codeBlock} mt-space-md max-h-120 overflow-auto whitespace-pre`} tabIndex={0}>
            {JSON.stringify(report, null, 2)}
          </pre>
        </details>
      ) : (
        <p className="text-body-md text-muted">This check ended without a report.</p>
      )}
    </>
  )
}
