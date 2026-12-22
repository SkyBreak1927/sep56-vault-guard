import type { ApiAmount, ApiVaultSummary } from '@/services/api'

export interface SummaryRow {
  id: 'underlying_asset' | 'asset_symbol' | 'asset_decimals' | 'vault_decimals' | 'total_assets' | 'total_supply' | 'share_price'
  /** The same label the CLI's report uses. */
  label: string
  /** null when the value could not be read; `reason` then says why. */
  value: string | null
  /** The on-chain integer, when `value` is that number with decimals applied. */
  raw?: string
  reason?: string
}

/** The rows of the vault summary, in the order of the CLI's report (`rows` in cli/src/summary.rs). */
export function summaryRows(summary: ApiVaultSummary): SummaryRow[] {
  const row = (id: SummaryRow['id'], label: string, value: string | null, raw?: string): SummaryRow =>
    value === null ? { id, label, value, reason: summary.unavailable?.[id] ?? 'not read' } : { id, label, value, ...(raw && { raw }) }
  const text = (value: string | number | null | undefined) => (value === null || value === undefined ? null : String(value))
  const amount = (id: SummaryRow['id'], label: string, value: ApiAmount | null | undefined, unit?: string | null) => {
    if (!value) return row(id, label, null)
    if (value.formatted === null) return row(id, label, `raw ${value.raw} (decimals unknown)`)
    return row(id, label, unit ? `${value.formatted} ${unit}` : value.formatted, value.raw)
  }

  return [
    row('underlying_asset', 'Underlying asset', text(summary.underlying_asset)),
    row('asset_symbol', 'Asset symbol', text(summary.asset_symbol)),
    row('asset_decimals', 'Asset decimals', text(summary.asset_decimals)),
    row('vault_decimals', 'Vault decimals', text(summary.vault_decimals)),
    amount('total_assets', 'Total assets', summary.total_assets, summary.asset_symbol),
    amount('total_supply', 'Total supply (shares)', summary.total_supply),
    amount('share_price', 'Share price (assets per 1 share)', summary.share_price, summary.asset_symbol),
  ]
}
