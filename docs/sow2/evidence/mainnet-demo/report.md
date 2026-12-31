# Aegis Vault — SEP-56 Check Report

- Vault: `CA43MY6NHRSBVIDGXA3SAHJB5AZXVE5WUT5LAFTIIFEXZDAAGRD4QLUB`
- Network: Mainnet (read only)
- Mode: Mainnet read-only. No transaction is sent to Mainnet and no key is used there. Calls on Mainnet are reads, or simulations with --send=no: deposit, mint, withdraw and redeem are simulated on the Mainnet vault, and a simulation does not check signatures. The 4 security checks send transactions on Testnet only, to a temporary copy of the vault's code.
- Spec: SEP-0056 v0.1.2 (Draft)
- Checker: sep56-vault-guard 0.6.0
- Scope: checks 7 core SEP-56 functions and four basic security risks. On Mainnet, deposit, mint, withdraw and redeem are simulated, not executed, so their effect on total_assets and total_supply is not checked. The 4 security checks run on a copy of the vault's code deployed on Testnet, not on the Mainnet instance; the copy holds Testnet XLM and has none of the instance's state, and their results apply to that copy. Events are not checked. A result describes the scenarios that were run; it is not a statement that the vault is safe or correct.
- Started: 2026-12-31T14:51:25.315Z
- Completed: 2026-12-31T14:52:57.401Z
- Duration: 92 s
- Result: Review required
- Core function checks: 7 of 7 passed
- Basic security checks: 3 of 4 passed

## Vault summary

Read with simulated calls (--send=no); nothing was signed or sent.

| Field | Value |
|---|---|
| Underlying asset | `CAS3J7GYLGXMF6TDJBBYYSE3HQ6BBSMLNUQ34T6TZMYMW2EVH34XOWMA` |
| Asset symbol | native |
| Asset decimals | 7 |
| Vault decimals | 7 |
| Total assets | 1.0000000 native (raw 10000000) |
| Total supply (shares) | 1.0000000 (raw 10000000) |
| Share price (assets per 1 share) | 1.0000000 native (raw 10000000) |

## Core function checks

| # | Check | Status | Mode | Spec | Runs on | Detail |
|---|---|---|---|---|---|---|
| 01 | `total_assets` | PASS | mainnet\_read\_only | SEP-0056 v0.1.2 (Draft) | target vault | total\_assets = 10000000 |
| 02 | `deposit` | PASS | mainnet\_read\_only | SEP-0056 v0.1.2 (Draft) | simulation | simulated deposit(5000000) from GBME6Y74G2LC7OA7ZM4ZJQ4ZLEDSC46XR77OHV3CWFNK3Y42UJC7GUWQ: 5000000 shares matching preview\_deposit(); max\_deposit=170141183460469231731687303715884105727. Simulated with --send=no: nothing was signed or sent, and a simulation does not check signatures. total\_assets and total\_supply are not compared, because a simulation changes nothing. |
| 03 | `mint` | PASS | mainnet\_read\_only | SEP-0056 v0.1.2 (Draft) | simulation | simulated mint(3000000) from GBME6Y74G2LC7OA7ZM4ZJQ4ZLEDSC46XR77OHV3CWFNK3Y42UJC7GUWQ: 3000000 assets matching preview\_mint(); max\_mint=170141183460469231731687303715884105727. Simulated with --send=no: nothing was signed or sent, and a simulation does not check signatures. total\_assets and total\_supply are not compared, because a simulation changes nothing. |
| 04 | `withdraw` | PASS | mainnet\_read\_only | SEP-0056 v0.1.2 (Draft) | simulation | simulated withdraw(2000000) from GALSGOH4SDSYJFYBHRDPLPAIMWV3GKHAFICHRDR6Z6IYKSH57WKHYWJC: 2000000 shares matching preview\_withdraw(); max\_withdraw=10000000. Simulated with --send=no: nothing was signed or sent, and a simulation does not check signatures. total\_assets and total\_supply are not compared, because a simulation changes nothing. |
| 05 | `redeem` | PASS | mainnet\_read\_only | SEP-0056 v0.1.2 (Draft) | simulation | simulated redeem(1000000) from GALSGOH4SDSYJFYBHRDPLPAIMWV3GKHAFICHRDR6Z6IYKSH57WKHYWJC: 1000000 assets matching preview\_redeem(); max\_redeem=10000000. Simulated with --send=no: nothing was signed or sent, and a simulation does not check signatures. total\_assets and total\_supply are not compared, because a simulation changes nothing. |
| 06 | `convert_to_shares` | PASS | mainnet\_read\_only | SEP-0056 v0.1.2 (Draft) | target vault | convert\_to\_shares(4000000) = 4000000, round-trip convert\_to\_assets(4000000) = 4000000 (\<= 4000000, as required of floor/floor round-tripping), total\_assets unchanged at 10000000 |
| 07 | `convert_to_assets` | PASS | mainnet\_read\_only | SEP-0056 v0.1.2 (Draft) | target vault | convert\_to\_assets(4000000) = 4000000, round-trip convert\_to\_shares(4000000) = 4000000 (\<= 4000000, as required of floor/floor round-tripping), total\_assets unchanged at 10000000 |

## Basic security checks

| # | Check | Status | Mode | Spec | Runs on | Detail |
|---|---|---|---|---|---|---|
| 08 | `donation_attack` | FAIL | mainnet\_read\_only | SEP-0056 v0.1.2 (Draft) | temporary copy | On a Testnet copy of the Mainnet code (hash 8e9f12ca88aa575eaa28fd959f124eeceb636a3bf28d053254ae1a3ed3f60b3d): Finding in the donation scenario — fresh vault CCV6LPOLPKSP7YGNE3BXFP4KFP66FOBJP44RPSUDO6X4HNWDS3WW76MI (decimals\_offset=0): attacker deposited 1 stroop(s) then donated 100000000 stroops directly (bypassing deposit()); victim then deposited 5000000 stroops and received 0 shares (0% of the 5000000 expected from an undisturbed deposit at this vault's decimals\_offset); attacker P&L: net loss of 47500000 stroops (spent 100000001, redeemed 52500001) |
| 09 | `overflow_protection` | PASS | mainnet\_read\_only | SEP-0056 v0.1.2 (Draft) | temporary copy | On a Testnet copy of the Mainnet code (hash 8e9f12ca88aa575eaa28fd959f124eeceb636a3bf28d053254ae1a3ed3f60b3d): NOTE: this does not test the vault's own overflow protection. deposit(assets=i128::MAX) on fresh vault CDQSGLQNVORN2K5V3Z623MKEZYJNVAWEAABGUFULFO7YODXEG5GATCAF failed cleanly (rejected by the network, with no error text), and total\_assets remained 0 — no wrong result observed. at decimals\_offset=0, the vault's own share math does not overflow for i128::MAX (shares = assets exactly), so this failure is instead triggered by the classic Stellar Asset Contract's own int64 amount ceiling ("spent amount is too large for an i64") on the underlying asset transfer — a limit outside the vault's control, NOT a demonstration of the vault's own overflow protection. |
| 10 | `rounding_direction` | PASS | mainnet\_read\_only | SEP-0056 v0.1.2 (Draft) | temporary copy | On a Testnet copy of the Mainnet code (hash 8e9f12ca88aa575eaa28fd959f124eeceb636a3bf28d053254ae1a3ed3f60b3d): fresh vault CBJ2FTG2PNKM4TH2JEWZ6IWH5F66GYWBZ5AVAVEO2ATRLFV3OC3KK2YS at fractional ratio (seed 1000 + donation 500): Test A — deposit(100) minted 66 shares matching preview\_deposit() (floor, favors vault); Test B — mint(100 shares) pulled 151 assets matching preview\_mint() (ceil) and strictly greater than the idealized convert\_to\_assets() (150) — at this ratio, rounding favored the vault in both directions tested |
| 11 | `access_control_probing` | PASS | mainnet\_read\_only | SEP-0056 v0.1.2 (Draft) | temporary copy | On a Testnet copy of the Mainnet code (hash 8e9f12ca88aa575eaa28fd959f124eeceb636a3bf28d053254ae1a3ed3f60b3d): fresh vault CCQMOXOPW7NKSYJLQHPRLTWVKWMPVMSNLRN5RJKRYRSAKWS72GPEBDYT (decimals\_offset=0): unauthorized withdraw (no approval) correctly rejected; after owner approved operator for 1000000 shares, operator withdrew 500000 shares (allowance 1000000 -\> 500000, decremented exactly); operator's over-allowance withdraw attempt of 1500000 assets (requiring more shares than the remaining 500000-share allowance) correctly rejected with allowance left untouched at 500000 |

## Reasons

- 08 `donation_attack` FAIL: `security_finding` This check ran a scenario on a temporary copy of the vault and flagged the result. This applies to that scenario only, not to the vault as a whole. See detail.

_Timestamps are recorded by the CLI when the run starts and when it finishes._
