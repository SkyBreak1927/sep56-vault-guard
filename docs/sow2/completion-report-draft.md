# Aegis Vault: Completion Report, SOW 2 (draft)

**Draft, 1 January 2027. Not submitted.** It holds only what can be shown in this
repository, in the release or on the live site. A result is marked **TERBUKTI** when it was run or
read and the source is named, and **BELUM** when it was not. Items that wait for
something outside the repository are written as `[MENUNGGU: …]`.

The tool checks 7 core SEP-56 functions and four basic security risks.

## 1. Project

| Field | Value |
|---|---|
| Project | Aegis Vault, https://aegisvault.site |
| Repository | https://github.com/SkyBreak1927/sep56-vault-guard |
| Statement of work | Instawards SOW 2 Revised; list of commitments: [`commitments.md`](commitments.md) |
| Sprint | 15 December 2026 to 13 January 2027 |
| Released version | [v0.6.0](https://github.com/SkyBreak1927/sep56-vault-guard/releases/tag/v0.6.0), 1 January 2027, from `main` at `f147125` |

## 2. Summary

| Deliverable | State on 1 Jan 2027 |
|---|---|
| D1: Mainnet read-only mode (CLI) | Released in v0.6.0, with a full read-only run on the Mainnet demo vault. [MENUNGGU: video] |
| D2: report clarity and check reliability | Released in v0.6.0, shown on Testnet |
| D3: web UI, demo vault, documentation | Web UI, backend and documents are live; the Mainnet demo vault is deployed. [MENUNGGU: vault builder luar, video] |

## 3. Deliverable 1: Mainnet read-only mode

| Item | Result | Status |
|---|---|---|
| `--network mainnet` is always read-only | Three checks read the vault, four simulate the call with `--send=no`. No option allows a call that changes state on Mainnet, and no secret key is asked for | TERBUKTI (code and tests, section 6) |
| Settings | RPC URL and passphrase are given by the user; there is no built-in Mainnet endpoint | TERBUKTI |
| Security checks | The CLI runs the four security checks on a temporary Testnet copy of the vault's code | TERBUKTI, as one run from the Mainnet demo vault: [`evidence/mainnet-demo/`](evidence/mainnet-demo/README.md) |
| Vault summary | Asset, symbol, decimals, total assets, total supply, share price | TERBUKTI on Testnet and on the Mainnet demo vault |
| Coverage matrix | 11 checks by mode: [`coverage-matrix.md`](coverage-matrix.md) | TERBUKTI |
| Testnet results against v0.5.0 | 9 fixtures: the same statuses, reason codes and exit codes, except the SEP-41 Names Vault, which now passes `access_control_probing`. New fields, and approved changes of report texts: [`regression-v050.md`](regression-v050.md) | TERBUKTI |
| Simulated against real results | 24 transactions on 6 reference vaults, 24 equal: [`sim-vs-real-testnet.md`](sim-vs-real-testnet.md) | TERBUKTI, on Testnet |
| Full run on the Mainnet demo vault | 31 Dec 2026: **10 PASS, 1 FAIL (`donation_attack`), exit code 1**. The FAIL is the known finding on this reference code | TERBUKTI |

On Testnet the seven core checks change the state of the vault with Testnet funds.
Only the four security checks use a temporary copy. On Mainnet there is no
transaction.

## 4. Deliverable 2: report clarity and check reliability

Before and after for each request: [`evidence/d2/`](evidence/d2/README.md). Every
request and what was done: [`changelog.md`](changelog.md).

| Item | Result | Status |
|---|---|---|
| Unsupported interface | Celengan and StellarBin stop before any check with `unsupported_interface`, exit code 2. In v0.5.0 their builders got 7 and 6 FAIL rows | TERBUKTI |
| Reason of a result | `reason {code, message}` on every row that is not PASS, the raw error text in its own field, in JSON and Markdown | TERBUKTI |
| Labels | Mode, SEP-56 draft version and where the check ran, on every row | TERBUKTI |
| `approve` and `allowance` | Called with the parameter names of the contract's spec. The SEP-41 Names Vault went from INCONCLUSIVE to PASS | TERBUKTI |
| Constructor | Names and types documented; another constructor gives `constructor_mismatch` and names the arguments, with nothing deployed | TERBUKTI |
| Custom token | Blind Vault, result per check, with and without a token balance: [`custom-token-results.md`](custom-token-results.md) | TERBUKTI |
| Wording | Report texts state what was observed in a scenario instead of a verdict on the vault | TERBUKTI |

## 5. Deliverable 3: web UI, demo vault, documentation

| Item | Result | Status |
|---|---|---|
| Mainnet option in the web UI | Network choice, read-only notice, two optional public addresses, a section on the home page | TERBUKTI on the live site, 1 Jan 2027: a run on the Mainnet demo vault gave 7 PASS, 4 NOT_APPLICABLE ([`evidence/release-0.6.0/`](evidence/release-0.6.0/README.md)) |
| Secrets | An input that looks like a secret key or recovery phrase is refused by the form and the server and is not logged | TERBUKTI (tests) |
| Backend errors | RPC failure, timeout and rate limit have their own answers and are not reported as a vault failure: [`release-notes-backend.md`](release-notes-backend.md) | TERBUKTI (tests, local server). Deployed on 1 Jan 2027; BELUM: such a failure on the live backend, and a real provider's rate limit |
| Vault summary in the web UI | Card above the results | TERBUKTI on the live site, Testnet and Mainnet |
| Coverage matrix in the web docs | `/docs/coverage`, compared with the matrix file by a test | TERBUKTI, live: https://aegisvault.site/docs/coverage |
| README, SECURITY.md, INTEGRATE.md | Mainnet mode, its security model and its limits | TERBUKTI on `main` |
| Mainnet demo vault | `CA43MY6NHRSBVIDGXA3SAHJB5AZXVE5WUT5LAFTIIFEXZDAAGRD4QLUB`, deployed by Pandebu on 31 Dec 2026. For the demo only, not for public deposits | TERBUKTI |
| Release of the CLI | v0.6.0 for Windows, Linux and macOS. Checksums match; the Windows binary was run | TERBUKTI; BELUM: the macOS binary on Testnet |
| Outside builder's Mainnet vault | [MENUNGGU: vault builder luar, dengan izin pemiliknya] | BELUM |
| Custom-token vault, read-only | Blind Vault on Testnet with `--read-only` | TERBUKTI on Testnet; BELUM on Mainnet |
| Demo video | [MENUNGGU: video] | BELUM |

## 6. Mainnet technical verification

What is shown today:

| Claim | How it is shown | Status |
|---|---|---|
| The Mainnet checks make only calls that the gate allows | `mainnet_read_only_checks_never_sign_or_submit` | TERBUKTI |
| The same for the Mainnet preflight | `mainnet_path_never_signs_or_submits_a_transaction` | TERBUKTI |
| State-changing calls pointed at Mainnet are refused before a process starts | `pointed_at_mainnet_the_gate_refuses_every_invoke_and_deploy_the_checks_make`, `an_upload_or_deploy_for_mainnet_is_refused_before_it_is_run` | TERBUKTI |
| Uploads and deploys of the copy go to Testnet only | `upload_and_deploy_always_go_to_testnet_and_mainnet_is_only_read` | TERBUKTI |
| No process starts outside the gate | `no_process_is_started_outside_run_stellar` | TERBUKTI |
| Real read-only runs on Mainnet | 20 to 23 Dec 2026, on contracts that are not SEP-56 vaults. They stopped at the interface check, exit code 2; in the logged runs the only `invoke` carried `--send=no` ([`handoff.md`](handoff.md), [`changelog.md`](changelog.md)) | TERBUKTI |
| Full read-only run on the Mainnet demo vault | 31 Dec 2026, 14:49:57 to 14:52:57 UTC, version 0.6.0 at `3716e5d`: 34 of 34 Mainnet `invoke` carried `--send=no`, and there was no upload or deploy to Mainnet ([command logs](evidence/mainnet-demo/README.md)) | TERBUKTI |
| Read-only run with the released Windows binary | 1 Jan 2027, same vault, `--skip-security-copy`: 7 PASS, 4 NOT_APPLICABLE, 31 of 31 `invoke` carried `--send=no` ([`evidence/release-0.6.0/`](evidence/release-0.6.0/README.md)) | TERBUKTI |
| The demo accounts sent nothing during the run of 31 Dec | Sequence numbers, transaction lists, `total_assets` and `total_supply` are the same before and after ([`accounts.json`](evidence/mainnet-demo/accounts.json)) | TERBUKTI |

The tests use a recorded stand-in for the `stellar` program. They passed again on 1 Jan
2027, with 273 CLI tests in total (261 unit, 12 process, 1 ignored).

What is missing:

- Recording of a run on the demo vault: [MENUNGGU: video]
- Report of the outside builder's vault: [MENUNGGU: vault builder luar]

The steps for the demo vault are in
[`demo-vault-mainnet-runbook.md`](demo-vault-mainnet-runbook.md).

## 7. Limitations

- **A simulation does not check signatures.** One that works does not show that the
  signed call would be accepted. It also writes nothing, so the changes of
  `total_assets` and `total_supply` are not compared on Mainnet.
- **The web app does not run the four security checks for a Mainnet vault.** Only
  the CLI can, on a Testnet copy. The copy has the vault's code, not its state or
  its asset. Checks 8 to 11 of the demo vault's report ran on such copies; only checks
  1 to 7 were read or simulated on Mainnet.
- **`overflow_protection` on the demo vault was stopped by the limit of the XLM asset,
  not by the vault.** Its PASS does not show the vault's own protection.
- **The demo vault runs the reference code with the known `donation_attack` finding.**
  It is for the demo only and not meant for public deposits.
- **Events are not checked**, in any mode.
- **The second try of a failed read is shown by unit tests only.** It has not been
  seen in a real run.
- **The cause of one failed transfer is not known.** In the regression of 23 Dec
  2026 (`sow2/read-retry`) a `transfer` on a temporary copy of the Demo Vault failed
  once without a text, so `rounding_direction` was INCONCLUSIVE. It passed when
  repeated. A Testnet RPC disturbance is likely, but the cause is BELUM known.
- **"`approve` and `allowance` positionally" was done in another way.** Stellar CLI
  v28 takes named arguments only. The tool reads the parameter names from the
  contract's spec and maps its values to them by position.
- **`donation_attack` tries one donation size.** A PASS says nothing about larger
  donations.
- **`max_*` is checked as a lower bound only.**
- **v0.5.0 can be sent to another network** by environment variables or a local
  network entry. It is fixed in v0.6.0.
  See [`SECURITY.md`](../../SECURITY.md).
- A result describes the scenarios that were run. It is not a statement that a
  vault is safe or correct.

## 8. Evidence

The list per commitment, with ADA or BELUM: [`evidence/README.md`](evidence/README.md).

| Evidence | Place |
|---|---|
| Regression against v0.5.0 | [`regression-v050.md`](regression-v050.md), [`evidence/regress-v050/`](evidence/regress-v050/) |
| Before and after, D2 | [`evidence/d2/`](evidence/d2/README.md) |
| Simulated and real results | [`sim-vs-real-testnet.md`](sim-vs-real-testnet.md) |
| Coverage matrix | [`coverage-matrix.md`](coverage-matrix.md) |
| Custom token | [`custom-token-results.md`](custom-token-results.md) |
| Changelog of the requests | [`changelog.md`](changelog.md) |
| Release notes | [`release-notes-backend.md`](release-notes-backend.md); v0.6.0: [`release-notes-0.6.0.md`](release-notes-0.6.0.md) |
| Demo vault run, account history | [`evidence/mainnet-demo/`](evidence/mainnet-demo/README.md) |
| Outside builder's vault | [MENUNGGU: vault builder luar] |
| Demo video | [MENUNGGU: video] |
| Release and live web UI | [`evidence/release-0.6.0/`](evidence/release-0.6.0/README.md) |
