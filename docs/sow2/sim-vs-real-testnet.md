# Simulated and real results on Testnet: 6 reference vaults

Date: 22 Dec 2026. Network: **Testnet**. CLI build: commit `eb09e24`
(branch `sow2/sim-vs-real`, base `dev-sow2` `27c30cc`), Stellar CLI 28.0.0.
Status: **TERBUKTI** (run on this date, one normal run per vault).

For checks 2 to 5, the CLI simulated each `deposit`, `mint`, `withdraw` and
`redeem` with `--send=no` right before it sent the real transaction: the same
function, arguments and account (`alice`). The table compares the value both
calls returned. The run is made by `scripts/sim-vs-real-testnet.sh` with the
hidden flag `--compare-simulation`; the tables come from
`scripts/sim-vs-real-report.mjs` and were not edited.

`match` compares the parsed values. The possible reasons are `same`,
`value_differs`, `sim_failed_real_ok`, `real_failed_sim_ok`, `both_failed` and
`state_moved`. No transaction gave a reason other than `same`, so the other
five are shown by unit tests only. The statuses and exit codes of the six runs
were the expected ones in `CLAUDE.md`.

## Totals

24 transactions on 6 vaults; 24 with equal values.

| Reason | Transactions |
|---|---|
| `same` | 24 |

## Reference Vault

`CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF`

| Function | Simulated value | Real value | Match | Reason | State around the simulation | Ledgers (approximate) |
|---|---|---|---|---|---|---|
| `deposit` | `5000000` | `5000000` | yes | `same` | unchanged | 6375680 to 6375683 |
| `mint` | `3000000` | `3000000` | yes | `same` | unchanged | 6375684 to 6375687 |
| `withdraw` | `2000000` | `2000000` | yes | `same` | unchanged | 6375688 to 6375691 |
| `redeem` | `1000000` | `1000000` | yes | `same` | unchanged | 6375692 to 6375695 |

## Demo Vault

`CAPH3KBZTQQCCP6QD5DRXFFFRAMTQVAGBTW5TLHEHLNJMXY7GKGIJBNQ`

| Function | Simulated value | Real value | Match | Reason | State around the simulation | Ledgers (approximate) |
|---|---|---|---|---|---|---|
| `deposit` | `5000000` | `5000000` | yes | `same` | unchanged | 6375701 to 6375704 |
| `mint` | `3000000` | `3000000` | yes | `same` | unchanged | 6375705 to 6375708 |
| `withdraw` | `2000000` | `2000000` | yes | `same` | unchanged | 6375709 to 6375712 |
| `redeem` | `1000000` | `1000000` | yes | `same` | unchanged | 6375713 to 6375716 |

## Vault A

`CAWUBSRHD4DUDWAJENO7XHI3QVEXKIU3ZZ4HRM3RFZ4PNBSCCYXH4VTA`

| Function | Simulated value | Real value | Match | Reason | State around the simulation | Ledgers (approximate) |
|---|---|---|---|---|---|---|
| `deposit` | `5000000000000` | `5000000000000` | yes | `same` | unchanged | 6375722 to 6375725 |
| `mint` | `3` | `3` | yes | `same` | unchanged | 6375726 to 6375729 |
| `withdraw` | `2000000000000` | `2000000000000` | yes | `same` | unchanged | 6375730 to 6375733 |
| `redeem` | `1` | `1` | yes | `same` | unchanged | 6375734 to 6375737 |

## Vault B

`CAZBXMYP5TQWEHCFMUD6ZEON7DUWAC2BCKNCKKVBIRX7GZN7M6I2P6HV`

| Function | Simulated value | Real value | Match | Reason | State around the simulation | Ledgers (approximate) |
|---|---|---|---|---|---|---|
| `deposit` | `5000000` | `5000000` | yes | `same` | unchanged | 6375743 to 6375746 |
| `mint` | `3000000` | `3000000` | yes | `same` | unchanged | 6375747 to 6375750 |
| `withdraw` | `2000000` | `2000000` | yes | `same` | unchanged | 6375751 to 6375754 |
| `redeem` | `1000000` | `1000000` | yes | `same` | unchanged | 6375755 to 6375758 |

## Hardened Vault

`CCVC5VLAH2RNCPWLR76P3IP6PCLOGG4AIOXXIQ5RNNG3DCKJ3ULBJUVG`

| Function | Simulated value | Real value | Match | Reason | State around the simulation | Ledgers (approximate) |
|---|---|---|---|---|---|---|
| `deposit` | `5004993960` | `5004993960` | yes | `same` | unchanged | 6375764 to 6375767 |
| `mint` | `2998` | `2998` | yes | `same` | unchanged | 6375768 to 6375771 |
| `withdraw` | `2001997570` | `2001997570` | yes | `same` | unchanged | 6375772 to 6375775 |
| `redeem` | `999` | `999` | yes | `same` | unchanged | 6375776 to 6375779 |

## Blind Vault

`CCW5GTIFMGRPURESMVVFDFRQHX5ZBW3BTDKVPFNV2KFWY6Q7MVZLHGV7`

| Function | Simulated value | Real value | Match | Reason | State around the simulation | Ledgers (approximate) |
|---|---|---|---|---|---|---|
| `deposit` | `5000000000` | `5000000000` | yes | `same` | unchanged | 6375795 to 6375798 |
| `mint` | `3000` | `3000` | yes | `same` | unchanged | 6375799 to 6375802 |
| `withdraw` | `2000000000` | `2000000000` | yes | `same` | unchanged | 6375803 to 6375806 |
| `redeem` | `1000` | `1000` | yes | `same` | unchanged | 6375807 to 6375810 |

## Limits

- A simulation does not check signatures. An equal result does not show that a real signature would be accepted.
- Fees and resources are not compared, only the value the function returns.
- The results hold for Testnet and for these vaults at the time of the run. They say nothing about Mainnet.
- `total_assets` and `total_supply` are read before and after each simulation. A change between those reads gives `state_moved`. A change after the last read is not seen.
- The ledger numbers come from Horizon and are approximate.
- Each vault was run once, with one amount per function. The amounts are the fixed ones of the checks.
- The vaults are fixtures of this project built on the same library. Another vault design can behave differently.
