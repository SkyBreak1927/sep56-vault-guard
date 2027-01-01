import type { ApiVaultSummary } from '@/services/api'

export const fullSummary: ApiVaultSummary = {
  vault: 'CCW5GTIFMGRPURESMVVFDFRQHX5ZBW3BTDKVPFNV2KFWY6Q7MVZLHGV7',
  network: 'testnet',
  mode: 'testnet',
  underlying_asset: 'CCNIPWVKCN225GVSFC77LBI6Y4TZLQRR3LUTS7JLGBXED3Y2PMDI6SSG',
  asset_symbol: 'B_LIND',
  asset_decimals: 7,
  vault_decimals: 10,
  total_assets: { raw: '12500000', formatted: '1.2500000' },
  total_supply: { raw: '12500000000', formatted: '1.2500000000' },
  share_price: { raw: '10000000', formatted: '1.0000000' },
  unavailable: {},
}

/** The asset cannot be read, so everything that depends on it is missing too. */
export const emptySummary: ApiVaultSummary = {
  ...fullSummary,
  underlying_asset: null,
  asset_symbol: null,
  asset_decimals: null,
  total_assets: { raw: '12500000', formatted: null },
  share_price: null,
  unavailable: {
    underlying_asset: '`query_asset` on the vault could not be read',
    asset_symbol: 'the underlying asset is unknown',
    asset_decimals: 'the underlying asset is unknown',
  },
}
