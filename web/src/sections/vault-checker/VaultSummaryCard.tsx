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

/** Whether the asset is the network's own asset contract, and then whose asset it is. */
function AssetType({ row }: { row: SummaryRow }) {
  return (
    <div className="flex min-w-0 flex-col gap-space-xs border-b border-line-row px-space-md py-3">
      <dt className="text-body-sm text-muted">{row.label}</dt>
      <dd className="text-body-md text-fg first-letter:uppercase">
        {row.value}
        {row.reason && <span className="block text-body-sm break-words text-muted">{row.reason.replaceAll('`', '')}</span>}
      </dd>
      {row.issuer && (
        <dd className="flex items-center gap-space-sm text-body-sm text-muted">
          <span className="min-w-0">
            Issued by <span className="font-mono text-code-sm break-all">{row.issuer}</span>
          </span>
          <CopyButton value={row.issuer} label="Copy issuer address" />
        </dd>
      )}
    </div>
  )
}

/** What the vault reported before the checks ran: its asset, decimals, totals and share price. */
export function VaultSummaryCard({ summary }: { summary: ApiVaultSummary }) {
  const [asset, ...others] = summaryRows(summary)
  const type = others.find((row) => row.id === 'asset_type')
  const rest = others.filter((row) => row !== type)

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
        {type && <AssetType row={type} />}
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
