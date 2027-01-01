import type { ApiVaultSummary } from '@/services/api'
import { summaryRows, type SummaryRow } from '@/lib/vaultSummary'
import { CopyButton } from '@/components/CopyButton'
import { fieldLabel, panel } from '@/components/styles'

function Value({ row }: { row: SummaryRow }) {
  if (row.value === null) {
    return (
      <>
        <span className="text-body-md text-muted">Not available</span>
        {/* The CLI quotes function names in backticks, for its Markdown report. */}
        <span className="block text-body-sm break-words text-muted">{row.reason?.replaceAll('`', '')}</span>
      </>
    )
  }
  return (
    <>
      <span className="font-mono text-code-md break-all text-fg tabular-nums">{row.value}</span>
      {row.raw && <span className="block font-mono text-code-sm break-all text-muted tabular-nums">raw {row.raw}</span>}
    </>
  )
}

/** What the vault reported before the checks ran: its asset, decimals, totals and share price. */
export function VaultSummaryCard({ summary }: { summary: ApiVaultSummary }) {
  const [asset, ...rest] = summaryRows(summary)

  return (
    <section className={`${panel} overflow-hidden`} aria-labelledby="vault-summary-title">
      <div className="flex flex-wrap items-baseline justify-between gap-x-space-md gap-y-space-xs border-b border-line px-space-md py-2.5">
        <h3 id="vault-summary-title" className={fieldLabel}>
          Vault summary
        </h3>
        <p className="text-body-sm text-muted">Read before the checks ran</p>
      </div>
      <dl>
        <div className="flex min-w-0 flex-col gap-space-xs border-b border-line-row px-space-md py-3">
          <dt className="text-body-sm text-muted">{asset.label}</dt>
          <dd className="flex items-center gap-space-sm">
            <span className="min-w-0">
              <Value row={asset} />
            </span>
            {asset.value && <CopyButton value={asset.value} label="Copy asset address" />}
          </dd>
        </div>
        <div className="grid grid-cols-2 gap-x-space-lg gap-y-space-md px-space-md py-3 md:grid-cols-3">
          {rest.map((row) => (
            <div key={row.id} className="flex min-w-0 flex-col gap-space-xs">
              <dt className="text-body-sm text-muted">{row.label}</dt>
              <dd>
                <Value row={row} />
              </dd>
            </div>
          ))}
        </div>
      </dl>
    </section>
  )
}
