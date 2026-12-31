# Mainnet demo vault: read-only run and account history

Aegis checked the project's demo vault on Stellar **Mainnet** on 31 December 2026.
Result: **10 PASS, 1 FAIL (`donation_attack`), exit code 1.** The three demo accounts
sent no transaction during the run.

**TERBUKTI** = run or read, with the source named; **BELUM** = not shown.

> **This vault is for the demo only. It is not meant for public deposits; do not
> deposit into it.** It runs the project's reference code, which has the known
> `donation_attack` finding ([`SECURITY.md`](../../../../SECURITY.md)). It holds 1 XLM
> of the project.

## 1. Vault and accounts

| Role | Public address |
|---|---|
| Demo vault | `CA43MY6NHRSBVIDGXA3SAHJB5AZXVE5WUT5LAFTIIFEXZDAAGRD4QLUB` |
| Underlying asset (native XLM contract) | `CAS3J7GYLGXMF6TDJBBYYSE3HQ6BBSMLNUQ34T6TZMYMW2EVH34XOWMA` |
| `demo-deployer`: uploaded and deployed the vault | `GCULD2CNZXVNF63YF3MV2H36H6TZ5K4F4PNALMVXA3LTWSBB5XQQEIOB` |
| `demo-holder`: holds the shares | `GALSGOH4SDSYJFYBHRDPLPAIMWV3GKHAFICHRDR6Z6IYKSH57WKHYWJC` |
| `demo-depositor`: holds XLM, also the `--source-address` | `GBME6Y74G2LC7OA7ZM4ZJQ4ZLEDSC46XR77OHV3CWFNK3Y42UJC7GUWQ` |

Code hash: `8e9f12ca88aa575eaa28fd959f124eeceb636a3bf28d053254ae1a3ed3f60b3d`, the
same as the Testnet Reference Vault. TERBUKTI (read by the run)

Pandebu set the vault up before the run, outside Claude Code. The fees were compared
with Horizon Mainnet (`fee_charged`) and are equal to the ones noted at the time.
TERBUKTI

| Step | Time (UTC) | Transaction | Fee (XLM) |
|---|---|---|---|
| Upload of the code | 14:37:33 | `b75698126033517cbf0f719461a17583931fe4f5e3611993debbfec821edf7d4` | 37.1033805 |
| **Deploy of the vault** | 14:39:38 | `a9e52aab7ec1629a1ef40bb787594c265a7ca7126deb1b2d1efd513213f66b11` | 0.0612154 |
| Deposit of 1 XLM | 14:42:58 | `ce5270a439d573f336a417397fac06a611bd2e78c2e20b7fcfeaea87ebcf0fff` | 0.0720201 |

## 2. The run

| Field | Value |
|---|---|
| Checker | `sep56-vault-guard` 0.6.0, built from `dev-sow2` at `3716e5de4143e80c89e1a8772437a002ffb541ad` (not a release) |
| SHA-256 of `sep56-vault-guard.exe` | `306b3a513607ed97beffd078fb55074824c595c7b51aaab6a9ee776252be67f4` |
| Stellar CLI | 28.0.0 |
| Mainnet RPC | `https://mainnet.sorobanrpc.com` (public) |
| JSON run | 14:49:57 to 14:51:16 UTC, exit code 1 |
| Markdown run | 14:51:16 to 14:52:57 UTC, exit code 1 |

The tool writes one format per run, so [`report.json`](report.json) and
[`report.md`](report.md) come from two runs, one after the other. All 11 statuses are
the same in both.

```
sep56-vault-guard --network mainnet --rpc-url https://mainnet.sorobanrpc.com
  --vault <demo vault> --source-address <demo-depositor>
  --depositor <demo-depositor> --holder <demo-holder>
  --output json --command-log <file> --summary-file <file>
```

## 3. Results

TERBUKTI, [`report.md`](report.md) and [`report.json`](report.json).

| # | Check | Result | Where it ran | What was observed |
|---|---|---|---|---|
| 01 | `total_assets` | PASS | Mainnet, read | 10000000 |
| 02 | `deposit` | PASS | Mainnet, simulated | Equal to `preview_deposit` |
| 03 | `mint` | PASS | Mainnet, simulated | Equal to `preview_mint` |
| 04 | `withdraw` | PASS | Mainnet, simulated | Equal to `preview_withdraw` |
| 05 | `redeem` | PASS | Mainnet, simulated | Equal to `preview_redeem` |
| 06 | `convert_to_shares` | PASS | Mainnet, read | 4000000 there and back |
| 07 | `convert_to_assets` | PASS | Mainnet, read | 4000000 there and back |
| 08 | `donation_attack` | **FAIL** | Temporary copy on Testnet | `security_finding`: after a direct donation of 100000000, a deposit of 5000000 received 0 shares |
| 09 | `overflow_protection` | PASS | Temporary copy on Testnet | The largest deposit failed cleanly. **The limit of the XLM asset contract stopped it, not the vault** |
| 10 | `rounding_direction` | PASS | Temporary copy on Testnet | Rounding favoured the vault in both directions tested |
| 11 | `access_control_probing` | PASS | Temporary copy on Testnet | A withdrawal without approval, and one above the allowance, were rejected |

The FAIL is the known finding on this code; the Testnet Reference Vault gives the
same result.

Vault summary ([`summary.json`](summary.json)), read on Mainnet: asset `native`, 7
decimals for asset and vault, total assets 1.0000000 XLM, total supply 1.0000000
shares, share price 1.0000000 XLM.

## 4. No Mainnet transaction

**Before and after.** Taken at 14:49:37 and 14:53:19 UTC, from Horizon Mainnet and two
`--send=no` reads of the vault: [`accounts.json`](accounts.json). TERBUKTI

| | Before | After |
|---|---|---|
| `demo-deployer` sequence | 284700935236616196 | the same |
| `demo-holder` sequence | 284701283128967169 | the same |
| `demo-depositor` sequence | 284701291718901760 | the same |
| Transactions listed (deployer / holder / depositor) | 7 / 3 / 1 | the same hashes |
| `total_assets`, `total_supply` | 10000000, 10000000 | the same |

**Command log.** Both logs hold the same counts
([JSON run](commands-json-run.jsonl), [Markdown run](commands-markdown-run.jsonl)).
TERBUKTI

| Commands of one run | Count |
|---|---|
| All `stellar` commands | 94 |
| To Mainnet | 40 |
| Mainnet `invoke` | 34 |
| **Mainnet `invoke` with `--send=no`** | **34 of 34** |
| Other Mainnet commands, all reads (`contract info`, `contract fetch`, `contract id`, `network info`) | 6 |
| Mainnet `upload`, `deploy` or `tx send` | 0 |
| To Testnet, for the temporary copy | 30 |
| Local (version, addresses of the Testnet identities) | 24 |

**Why 7, 3 and 1.** All of these are older than the run. TERBUKTI (Horizon)

| Account | Sent by the account | Received |
|---|---|---|
| `demo-deployer`, 7 | 4: two accounts created, upload, deploy | 3: its own funding, two payments of 0.0001 XLM from outside |
| `demo-holder`, 3 | 1: the deposit | 2: its own funding, one payment of 0.0001 XLM from outside |
| `demo-depositor`, 1 | 0 | 1: its own funding |

The sequence number of each account has moved by exactly 4, 1 and 0 since the account
was created, which agrees with the "sent" column.

The three payments of 0.0001 XLM came from accounts that are not part of the project.
Each sender's address starts and ends like one of the demo addresses. This fits
**address poisoning**, where someone hopes the wrong address is copied from the
history later. Take the addresses from section 1, never from an account's history.

| Time (UTC) | Sender | Looks like | Transaction |
|---|---|---|---|
| 14:30:58 | `GALSR…YWJC` | `demo-holder` | `a05eb4c94c388736160980c461a3aa57cfb1f2cadd3df0c2bc1939639d3bca35` |
| 14:30:58 | `GCULE…EIOB` | `demo-deployer` | `b0ef4fe6f50d145914eaf14df837c57ff368bcaf3665cf750f9fbf6e859f3abb` |
| 14:31:18 | `GBMEE…GUWQ` | `demo-depositor` | `bac932b1705f82be35ab5038884f5649a1cfb1613f255e35b1b8d08d627a7b0a` |

## 5. Limits of this evidence

- **A simulation does not check signatures.** It also changes nothing, so the effect
  of `deposit`, `mint`, `withdraw` and `redeem` on `total_assets` and `total_supply` was
  not checked.
- **Checks 8 to 11 did not run on the Mainnet vault.** They ran on copies of its code
  on Testnet, with Testnet XLM. A copy has none of the vault's state.
- **`overflow_protection` says nothing about the vault's own protection** in this run,
  because the asset's limit was reached first.
- The account history covers the three demo accounts and this time span. That the
  tool cannot send to Mainnet is shown by tests:
  [`coverage-matrix.md`](../../coverage-matrix.md), "What read-only means".
- The command log is written by the tool itself. The history on Horizon does not
  depend on the tool.
- The keys of the demo accounts were on the same PC as the checker, in a separate key
  store that the checker was not given. The runbook asks for two PCs.
- A result describes the scenarios that were run. It is not a statement that the vault
  is safe or correct.

## 6. What was changed in the files

- **Command logs:** the Windows folder for temporary files, which holds the name of the
  PC user, is replaced by `<temp>/` in three lines of each log (one `fetch`, two
  `upload`). Nothing else differs.
- **`accounts.json`** is compiled from the Horizon answers, not a raw copy. The
  addresses of accounts outside the project are left out and named `funding account`
  or `outside account`; the transaction hashes are kept.
- `report.json`, `report.md` and `summary.json` are unchanged.

## 7. Recording

Video of a read-only run on this vault: **BELUM**.

| Field | Value |
|---|---|
| Link | BELUM |
| Date and time (UTC) | BELUM |
| Result and exit code shown | BELUM |
