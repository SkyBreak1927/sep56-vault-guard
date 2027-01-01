# SOW 2 changelog

Tester requests and what was done about them. Each claim is marked
**TERBUKTI** (run or read in this repository) or **BELUM**. Request numbers
come from the validation tracker of the SOW 1 Final Report.

## 2027-01-01 — Release 0.6.0 (#101)

Everything below is on `main` (`f147125`), in [v0.6.0](https://github.com/SkyBreak1927/sep56-vault-guard/releases/tag/v0.6.0)
and on the live site and backend. Entries below that say "no release", "not on `main`" or
"BELUM on the live site" give the state on their date. TERBUKTI, see
[`evidence/release-0.6.0/`](evidence/release-0.6.0/README.md).

## 2026-12-31 — Corrections before the 0.6.0 release

Branch `sow2/release-fixes`, base `dev-sow2` at `ccf4ee0`. Texts, dependencies and the release workflow;
`cli/` is unchanged, so no regression run belongs to this branch.

| Item | What was done | Status |
|---|---|---|
| Mainnet claim | "No finished run on a Mainnet SEP-56 vault exists yet" was no longer true after the demo vault run. Corrected in README, SECURITY, INTEGRATE, the coverage matrix, the release notes and two web docs pages. They now name the one vault and say that no vault of another team was checked | TERBUKTI |
| Release page text | [`release-notes-0.6.0.md`](release-notes-0.6.0.md) | Published 1 Jan 2027 |
| Next.js | 16.3.8 to 16.4.6 (published advisories, two of them critical; the affected features are not used by this site) | TERBUKTI (tests, build) |
| `body-parser` | 1.20.8 to 1.20.9 (advisory GHSA-27r3-jxmh-p828) | TERBUKTI (tests) |
| Release workflow | The macOS job runs on `macos-15`. GitHub retired `macos-14` on 2 Nov 2026, so a tag would not have produced a draft release. Run without a tag: Windows, Linux and macOS built, macOS smoke test passed, no release made ([run](https://github.com/SkyBreak1927/sep56-vault-guard/actions/runs/53005359950)). The first macOS attempt was cancelled after 15 minutes because GitHub had no free macOS machine; the second passed | TERBUKTI |
| Regression for the release | 9 fixtures, v0.5.0 against a build of `ccf4ee0`: all as expected, no PASS↔FAIL. Two v0.5.0 runs had one temporary INCONCLUSIVE each; both pairs were clean when repeated once | TERBUKTI |

## 2026-12-31 — Read-only run on the Mainnet demo vault

Branch `sow2/mainnet-demo-evidence`, base `dev-sow2` at `3716e5d`. Documents and saved
run output only; `cli/`, `server/` and `web/` are unchanged.

| Item | What was done | Status |
|---|---|---|
| Demo vault | Deployed by Pandebu: `CA43MY6NHRSBVIDGXA3SAHJB5AZXVE5WUT5LAFTIIFEXZDAAGRD4QLUB`. For the demo only, not for public deposits | TERBUKTI |
| Run with 0.6.0 | 10 PASS, 1 FAIL (`donation_attack`, the known finding), exit code 1. Checks 1 to 7 on Mainnet, 8 to 11 on a Testnet copy | TERBUKTI |
| No Mainnet transaction | 34 of 34 Mainnet `invoke` with `--send=no`; the history of the three demo accounts is the same before and after | TERBUKTI |
| Recording | Not in the repository yet | BELUM |

Evidence and its limits: [`evidence/mainnet-demo/`](evidence/mainnet-demo/README.md).

## 2026-12-23 — One queue per network, and no lasting 429 (#97)

Branch `sow2/queue-mainnet-lane`, base `dev-sow2` at `2134c07`. `server/` and
`render.yaml`; `cli/` is unchanged, so no regression run. The documents and the web
page "Limits and queue" followed in `sow2/docs-queue`.

| Item | What was done | Status |
|---|---|---|
| Mainnet lane | Testnet and Mainnet have a queue each, with one run at a time. Neither waits for the other. Testnet runs keep the same accounts | TERBUKTI (tests; local run) |
| Limits | Five waiting jobs per network (before: five in total); `position` counts within the network. Unchanged: one active job per address over both networks, 5 requests a minute | TERBUKTI (tests) |
| Lasting 429 | A job older than 10 minutes was removed while it waited or ran, but its address stayed marked as busy until a restart. Only ended jobs are removed now, and the address is released from the queue entry | TERBUKTI: with a fast clock the old code gives 404 while waiting and then 429, the new code 200 and then 202 |
| Run that never reports back | The existing guard (310 s) now also ends its job as `timeout`; it would otherwise stay in memory | BELUM: read in the code, no test of its own |
| `render.yaml` | `plan: free` → `plan: starter`, as in the dashboard (0.5 CPU / 512 MB) | TERBUKTI (text); effect on the service: BELUM |

Local server with the real CLI, both started at once. TERBUKTI: Testnet Reference Vault
68 s, 10 PASS, 1 FAIL (`donation_attack`); mocked Mainnet run 30 s, 7 PASS, 4
NOT_APPLICABLE. The mock is a local proxy to the Testnet RPC; no Mainnet call was made.
BELUM: the load of two runs on Render.

Tests: server 33 passed (8 new), web 170, lint 0 errors, build works. TERBUKTI.

Not done on purpose, for after the SOW 2 release: measuring on Render, a second Testnet
slot, a lock per vault, a pool of accounts. The lock has to come before a second slot:
three Testnet runs at the same time on one vault gave four false FAIL rows each
(TERBUKTI, 23 Dec 2026; report outside the repo).

## 2026-12-23 — Version 0.6.0 and release preparation

Branch `sow2/release-prep`, base `dev-sow2` at `9be55f4`. No tag and no release. The
only change under `cli/` is the version number, so no regression run.

| Item | What was done | Status |
|---|---|---|
| Version | CLI 0.5.0 → 0.6.0 (`cli/Cargo.toml`, `Cargo.lock`), web 0.0.0 → 0.6.0, server 1.0.0 → 0.6.0 (`package.json` and `package-lock.json`). The contracts keep 0.1.0 | TERBUKTI (`--version` prints `sep56-vault-guard 0.6.0`) |
| Texts | Version examples in the web docs, "latest: v0.6.0", and "needs 0.6.0 or newer" for the Mainnet mode in the web docs, README, INTEGRATE and SECURITY. Saved reports and history keep 0.5.0 | TERBUKTI |
| `release-notes-draft.md` | The reworded `detail` texts (#64) are listed as an intended difference next to the SEP-41 names | TERBUKTI |
| `.gitignore` | `web/.vitest/` | TERBUKTI |

Tests: `cargo test` 273 passed (261 unit, 12 process), 1 ignored; clippy only the
old warning; web 170, server 25, lint 0 errors, build works. TERBUKTI.

## 2026-12-23 — Regression, evidence, report draft and runbook (#92 to #95)

Documents and saved run output only.

| PR | What was done | Status |
|---|---|---|
| #92 | v0.5.0 against `dev-sow2` on 9 Testnet fixtures: no PASS↔FAIL; 8 fixtures have the same statuses, codes and exit codes, the ninth is the intended SEP-41 difference; reworded `detail` texts accepted by Pandebu ([`regression-v050.md`](regression-v050.md)) | TERBUKTI |
| #93 | Before and after per tester request ([`evidence/d2/`](evidence/d2/README.md)) and one row per commitment ([`evidence/README.md`](evidence/README.md)) | TERBUKTI; the open rows are marked BELUM there |
| #94 | Draft of the Completion Report ([`completion-report-draft.md`](completion-report-draft.md)); not submitted | TERBUKTI |
| #95 | Runbook for the Mainnet demo vault ([`demo-vault-mainnet-runbook.md`](demo-vault-mainnet-runbook.md)), rehearsed on Testnet | TERBUKTI on Testnet; Mainnet: BELUM |

## 2026-12-23 — Mainnet section on the home page, Check API codes (#90, #91)

Web and documents only; `cli/` and `server/` are unchanged.

| PR | What was done | Status |
|---|---|---|
| #90 | Section "Vault already on Mainnet?" below the hero; its button opens the form with Mainnet chosen | TERBUKTI (tests; browser) |
| #91 | The Check API page lists the status codes the server sends (a test compares them with `server/index.js`); "View all 11 checks" opens `/docs/coverage`; the Testnet consent box points to the Mainnet option; `.claude/launch.json` starts the web app | TERBUKTI (tests; browser) |

## 2026-12-23 — Coverage page and empty report panel in the web app (Deliverable 3)

Branch `sow2/web-coverage-polish`, base `dev-sow2` at `11753ce`. `cli/` and
`server/` are unchanged, so no regression run.

| Item | What was done | Status |
|---|---|---|
| `/docs/coverage` | New page "Coverage table" in the docs menu: the 11 checks with Testnet, Mainnet read-only and how each runs. On a phone each check is a labelled group instead of a table that scrolls sideways | TERBUKTI (a test compares the rows with `coverage-matrix.md`; browser) |
| Link "See what each check covers in each mode" | Opens this page, no longer the file on GitHub | TERBUKTI (test; browser) |
| "No report yet" panel | From 768 to 1439 px the two lists have a row of their own, so no check name wraps. Before, the columns were 82 to 208 px wide between 1024 and 1280 px. At 375 and 1440 px the panel is the same | TERBUKTI (measured at 5 widths) |

`/impeccable critique` and `polish` in one context; the detector found nothing.
Screenshots: `sep56-binaries/web-polish-20261223/` (outside the repo).

## 2026-12-23 — Mainnet in the web docs and INTEGRATE.md (Deliverable 3)

Branch `sow2/docs-web-mainnet`, base `dev-sow2` at `2a12378`. Texts only; `cli/`
and `server/` are unchanged, so no regression run.

| Item | What was done | Status |
|---|---|---|
| Web docs | "The network is fixed to Testnet", "Testnet only" and the sidebar line are replaced. New sections on the Mainnet read-only mode in Getting Started and Running a check; `network`, `depositor` and `holder` in Check API; the read-only modes and their reason codes in Output | TERBUKTI (read in `cli/src/main.rs`, `labels.rs`, `server/index.js`) |
| `docs/INTEGRATE.md` | Same correction, and a new section 9 for a vault on Mainnet | TERBUKTI |
| Still said | On Testnet the 7 core checks change the state of the vault | TERBUKTI (test) |
| Left as it is | The consent box for a Testnet run says "This runs on Stellar Testnet only": agreed text, shown only when Testnet is chosen | |

## 2026-12-23 — A failed read is tried once more (Deliverable 1)

Branch `sow2/read-retry`, base `dev-sow2` at `39d1787`. First stopped by the
regression rule; Pandebu then allowed up to three repeats of `demo` (below).

| Item | What was done | Status |
|---|---|---|
| Second try | A call that only reads (16 functions, `READ_FUNCTIONS`) and fails without an error text is tried once more after 1 s. The second try always carries `--send=no`, so it cannot send anything | TERBUKTI (unit tests) |
| Still failing | INCONCLUSIVE with the new code `read_failed` (before: `unclassified_error`); its message says that a call that only reads failed twice | TERBUKTI (unit tests) |
| Not repeated | Transactions, deploys, a read stopped by the time limit, a read that failed with a text | TERBUKTI (unit tests; all 11 checks on a fake chain give the same results and the same transactions, none twice) |
| Target reads for checks 8 to 11 | Still repeated once as a whole (PR 6), not twice; a second silent failure now also gives `read_failed` | TERBUKTI (unit tests) |
| Seen in a real run | No read failed in the repeat of `demo` with `--command-log`, so the second try has not run on Testnet yet | BELUM |

Not covered: reads of preflight and of the vault summary, and the simulated
`deposit`, `mint`, `withdraw` and `redeem` of the read-only mode.

Tests: `cargo test` 273 passed (261 unit, 12 process), 1 ignored; clippy only the
old warning; web 163, server 25, lint 0 errors, build works. TERBUKTI.

Regression of the 9 fixtures, before `9ea9c4e` (same `cli/` as
`39d1787`), after `5a3ef1d`. TERBUKTI:

| Fixture | First run |
|---|---|
| reference, vault-a, vault-b, hardened, blind, positive-control, reverting-max, sep41-names | identical, expected counts and exit codes |
| demo | different: `rounding_direction` PASS before, INCONCLUSIVE `unclassified_error` after |

Runs of `demo` (`rounding_direction` row). There was never a PASS↔FAIL. TERBUKTI:

| Run | Binary | `rounding_direction` | All rows | Second try of a read |
|---|---|---|---|---|
| first | before | PASS | 10 PASS, 1 FAIL | not in this binary |
| first | after | INCONCLUSIVE `unclassified_error` | 9 PASS, 1 FAIL, 1 INCONCLUSIVE | not known, no command log |
| repeat 1 | before | PASS | 10 PASS, 1 FAIL | not in this binary |
| repeat 1 | after | PASS | 10 PASS, 1 FAIL, identical to before | none (92 commands) |
| control | before | PASS | 10 PASS, 1 FAIL, identical to repeat 1 after | not in this binary |

Recorded as a Testnet RPC disturbance ("gangguan RPC Testnet"): a `transfer`
transaction on the temporary copy failed once without a text. The older binary did
not show it in its three runs of `demo`, so the cause is likely but BELUM. What is
TERBUKTI in the code: a `transfer` passes the changed `call_checked`, but it is not in
`READ_FUNCTIONS`, so its first result is returned as before; and the second try is
always `simulate_contract`, which always adds `--send=no`.

## 2026-12-23 — README, SECURITY and draft release notes (Deliverable 3)

Branch `sow2/docs-mainnet`, base `dev-sow2` at `9c776eb`. Documents only, so no
regression run.

| Item | What was done | Status |
|---|---|---|
| `README.md` | The line that said there is no Mainnet flag is replaced; new section "Mainnet read-only mode" with flags, an example, what it does and does not do, and links to the coverage matrix and the comparison; the text on exit code 2 | TERBUKTI (flags read in `cli/src/main.rs`) |
| `SECURITY.md` | Security model of the Mainnet mode with the tests by name, its limits, and the network redirection of v0.5.0 with what v0.5.0 users can do | TERBUKTI (test names found in the code) |
| `release-notes-draft.md` | New draft. No tag, no release | TERBUKTI |

## 2026-12-23 — Mainnet option in the web app (Deliverable 3)

Branch `sow2/web-mainnet`, base `dev-sow2` at `77108c9`. The CLI is unchanged.

| Item | What was done | Status |
|---|---|---|
| `POST /api/check` | Takes `network` (`testnet` by default, or `mainnet`) and, for Mainnet, optional `depositor` and `holder` (public keys). The answer names the network, so the web app notices an older backend that would run on Testnet | TERBUKTI (server and web tests) |
| Mainnet run | `--network mainnet`, `--rpc-url` from `AEGIS_MAINNET_RPC_URL`, a new public key that belongs to nobody as the source, and always `--skip-security-copy`. The RPC URL is kept out of logs and answers | TERBUKTI (server tests; local e2e) |
| No RPC configured | HTTP 503 `mainnet_unavailable`, `retryable: false`, no job | TERBUKTI (tests; local e2e) |
| Secret keys and recovery phrases | Refused by the form (the field is emptied) and by the server in any field: "Never paste a secret key". Not logged and not repeated, also when the body is not JSON | TERBUKTI (tests; local e2e; browser) |
| Addresses | The server checks the checksum and the kind of every `C…` and `G…` address | TERBUKTI (server tests) |
| Web form | Testnet stays the default and unchanged. Mainnet shows a read-only notice in place of the Testnet consent box, the two optional addresses, and a link to the coverage matrix | TERBUKTI (component tests; browser) |
| Results | Badge "Mainnet · Read-only"; the four security rows say that the CLI can run them on a Testnet copy; `missing_input` names the address to enter; the exports carry the network and a Mainnet mode line | TERBUKTI (component and unit tests; browser with a mocked answer) |

Verification (23 Dec 2026):

- Server 25 passed (9 new), web 163 (36 new), lint 0 errors and the same 3
  warnings, `npm run build` works. `cargo test`: 267 passed. TERBUKTI.
- No regression run: `cli/`, `contracts/` and `Cargo.lock` are the same as on
  `dev-sow2`. TERBUKTI (`git diff` is empty).
- Local server with the real CLI. TERBUKTI. Testnet Reference Vault: 10 PASS, 1
  FAIL (`donation_attack`), with `summary`. Mainnet `CDXELK3C…O4IF`: HTTP 200
  `vault_not_supported` (`unsupported_interface`). Mainnet without the variable:
  503 `mainnet_unavailable`. An input shaped like a secret key: 400.
- No horizontal scroll at 375, 768, 1024 and 1440 px, no console error.
  `/impeccable critique` and `polish` on the new components, one context; the
  detector found nothing. Screenshots: `sep56-binaries/web-mainnet-20261223/`
  (outside the repo).
- BELUM: a finished Mainnet run in the browser with real results (no SEP-56 vault
  is known on Mainnet; the results view was seen with a mocked answer); the
  live site and backend.

## 2026-12-23 — Cost of the Testnet copy and the account that pays (Deliverable 1)

Branch `sow2/copy-funding`, base `dev-sow2` at `c2875df`. Measurements:
[`copy-upload-cost.md`](copy-upload-cost.md).

| Item | What was done | Status |
|---|---|---|
| Upload cost | Measured for 8 kB and 40 kB. 99.998% is rent, about 356 times the normal rate because Testnet's state is above its target size | TERBUKTI |
| `aegis-copy` | An optional Testnet identity that pays for the upload and the four deploys of a Mainnet run's copy when it holds enough. Without it the run is as before. Preflight does not ask for it | TERBUKTI (unit tests; real Testnet run) |
| Fee known first | The upload is simulated, unsigned, before it is sent. When no account holds the fee, nothing is uploaded and the detail names the amount and how to fund it | TERBUKTI (unit tests; the simulated limit equals the one of the real upload) |
| Friendbot | It does refill an existing account that has run low; the earlier note was wrong | TERBUKTI |
| New 40 kB code, uploaded by the tool, then the four checks | 3 PASS, 1 FAIL (`donation_attack`), as for the Blind Vault. 7,702 XLM for the upload, 51 XLM for four deploys. This was BELUM in PR 7 | TERBUKTI |

The whole path from a Mainnet SEP-56 vault is still BELUM: none is known.

Verification (23 Dec 2026):

- `cargo test`: 267 passed (255 unit, 12 process), 6 new; 1 ignored, run by hand.
  `clippy`: only the existing warning in `markdown.rs`. Web 127 and server 16
  passed, lint 0 errors. TERBUKTI.
- JSON regression, 9 fixtures, before = `3ca12b6` (the same `cli/` as
  `c2875df`), after = `9ea9c4e` (the same `cli/` as the head of the branch):
  passed under the rule below, with Testnet RPC disturbance. TERBUKTI.
  Six fixtures were identical in the first run. The other three needed repeats:

  | Fixture, run | Before | After | Cause of the INCONCLUSIVE row |
  |---|---|---|---|
  | Vault B, first | as expected | `redeem` INCONCLUSIVE | One `total_assets()` read failed without a text and worked when repeated |
  | Vault B, repeat 1 | `donation_attack` INCONCLUSIVE | as expected | The deploy of the copy failed without a text |
  | Vault B, repeat 2 | as expected | `withdraw` INCONCLUSIVE | One `total_assets()` read, as in the first run |
  | Vault B, repeat 3 | as expected | as expected, identical | |
  | Blind, first | as expected | `donation_attack` INCONCLUSIVE | A `deposit()` call failed without a text |
  | Blind, repeat 1 | as expected | as expected, identical | |
  | Positive Control, first | `mint` INCONCLUSIVE | as expected | A `mint()` call failed without a text |
  | Positive Control, repeat 1 | as expected | as expected, identical | |

  Rule (decision of Pandebu, 23 Dec 2026): a difference that is only
  INCONCLUSIVE rows may be repeated up to 3 times; it passes when one "after" run
  equals the expected result and no run has a PASS↔FAIL. No run had one. The
  branch changes one part of `donation_attack`, the account that deploys the
  copy. A normal Testnet run gives no such account, so the check's own account
  deploys as before (read). Pandebu accepted that row with this note.
  The failures occur with both binaries. Their root cause on Testnet: BELUM.
- The accounts below 5,000 XLM were refilled through Friendbot before repeat 2:
  alice 3,732 → 13,732, dave 4,808 → 14,808, erin 4,237 → 14,237, grace 3,182 →
  13,182. This shows again that Friendbot refills an existing account. TERBUKTI.
- The upload price is not fixed: nearly all of it is rent for storage on Testnet,
  and that rate moves with the size of Testnet's state
  ([`copy-upload-cost.md`](copy-upload-cost.md)). TERBUKTI for the measured hour;
  how it develops: BELUM.

## 2026-12-22 — Security checks of a Mainnet run on a Testnet copy, PR 7 of 8 (Deliverable 1)

Branch `sow2/mainnet-copy`, base `dev-sow2` at `fabe799`. Section 6 of
`design-mainnet-readonly.md`; decisions 5 to 7 in its section 11, deviations in
its section 12.

| Item | What was done | Status |
|---|---|---|
| The copy | `mainnet_copy.rs`: constructor, hash, `query_asset` and `decimals` are read on Mainnet, `contract fetch` with a sha256 comparison, then upload and deploy on Testnet with Testnet XLM as the asset | TERBUKTI in unit tests with the recording runner. As one real run from a Mainnet SEP-56 vault: BELUM, none is known |
| Upload and deploy go to Testnet only | Checked for 11 situations; the same commands pointed at Mainnet are refused before a process starts | TERBUKTI (unit tests) |
| `copy_not_reproducible` | INCONCLUSIVE: other constructor, asset without 7 decimals, other bytes, failed upload or deploy | TERBUKTI (unit tests; failed upload also on Testnet) |
| `testnet_not_ready` | INCONCLUSIVE on the four rows only; the other seven checks run | TERBUKTI (unit tests) |
| `--skip-security-copy` | Mainnet only; NOT_APPLICABLE `skipped_by_user`, no call for the copy | TERBUKTI (unit and process tests) |
| Report | `runs_on: temporary_copy`, the detail starts with "On a Testnet copy of the Mainnet code (hash …):", the `Scope:` line says the results apply to the copy | TERBUKTI (unit tests) |
| `security_checks_pending` | Removed; it was never in a release | TERBUKTI |

Real runs of 22 Dec 2026 (files in `sep56-binaries/mainnet-copy-20261222/`,
outside the repo):

| Run | Result |
|---|---|
| Mainnet run on `CDXELK3C…O4IF`, public RPC, a public key that is no local identity | `unsupported_interface`, exit 2; 15 commands, no upload or deploy. The copy step was not reached |
| `contract fetch` of the same contract from Mainnet | sha256 `8b31ad8d…e334e`, the hash known before |
| Upload of those bytes to Testnet, by hand with the same options | The same hash. It is not shown that this code was new to Testnet |
| The four checks on a copy of the Blind Vault code (already on Testnet) | 3 PASS, 1 FAIL (`donation_attack`), as for the Blind Vault itself |
| New code of 40 kB, uploaded by `grace` with 6,163 XLM | Refused: `TxInsufficientBalance`, fee limit 7,711.7 XLM. The tool gave `copy_not_reproducible` on all four rows. After this the account with the most XLM uploads, and the detail names the cost |
| New code of 7.9 kB (the bytes above with a marker section), uploaded by that account | Uploaded for 1,420 XLM and deployed. The four rows are FAIL because this contract has no `deposit`; in a normal run the interface probe stops it before |

All TERBUKTI. BELUM: an upload of new code of the size of a SEP-56 vault followed
by the four checks. On the same day one 40 kB upload of the Extra Argument Vault
cost 5,781 XLM, so two or three such uploads use up the test accounts; Friendbot
does not refill an existing account (corrected on 23 Dec 2026: it does). Uploads of code already on Testnet are cheap.

Verification (22 Dec 2026):

- `cargo test`: 261 passed (249 unit, 12 process), 17 new; 1 ignored, which sends
  Testnet transactions and was run by hand. `clippy`: only the existing warning in
  `markdown.rs`. Web 127 and server 16 passed, lint 0 errors. TERBUKTI.
- JSON regression, 9 fixtures, before = `e1627c6` (the same `cli/` as
  `fabe799`, fresh run), after = `3ca12b6`: identical, with the expected counts
  and exit codes. TERBUKTI.

## 2026-12-22 — The target is read once for the security checks, PR 6 of 8 (Deliverable 1)

Branch `sow2/security-preread`, base `dev-sow2` at `2487227`. F4 of
`design-constructor-params.md`; decision 4 in `design-mainnet-readonly.md`
section 11.

| Item | What was done | Status |
|---|---|---|
| One read for four checks | `checks::read_target` reads the Wasm hash, `query_asset` and the two `decimals` once, compares the constructor, and hands the result to the 4 security checks | TERBUKTI (unit tests; command log) |
| A mismatch or a failed read | It is the result of all four, with no deploy. The 7 conformance checks do not wait for it and still run | TERBUKTI (unit tests) |
| One more try | After 3 s, when the RPC was not reached, answered HTTP 429, or the failure had no text. Then INCONCLUSIVE `network_error` on the four rows | TERBUKTI (unit tests). In a real run: BELUM |

Chosen here, not in the decision text:

- HTTP 429 keeps its own reason (`rpc_rate_limited`) after the second try, and a
  read stopped by the time limit is not repeated (`rpc_timeout`), as documented
  since #76.
- A failure without any error text is tried again too. Such single reads were
  seen on 21 and 22 Dec 2026, and with one shared read a single one would now
  end four rows instead of one.

Commands of one run on the Reference Vault, from `--command-log`:

| Read of the target for the 4 security checks | Before (`2487227`) | After (`e1627c6`) |
|---|---|---|
| Wasm hash (without the one of preflight) | 4 | 1 |
| `query_asset` | 4 | 1 |
| `decimals` of the vault | 4 | 1 |
| `decimals` of the underlying asset | 4 | 1 |
| All `stellar` commands of the run | 104 | 92 |

TERBUKTI. The "before" binary was built at `cc3b437`, whose `cli/` is the same as
at `2487227`. Files: `sep56-binaries/preread-20261222/` (outside the repo).

Verification (22 Dec 2026):

- `cargo test`: 244 passed (232 unit, 12 process), 8 new. `clippy`: only the
  existing warning in `markdown.rs`. Web 127 and server 16 passed, lint 0
  errors. TERBUKTI.
- JSON regression, 9 fixtures, before = `cc3b437` (the same `cli/` as
  `2487227`, fresh run), after = `e1627c6`: identical, with the expected counts
  and exit codes. TERBUKTI.

## 2026-12-22 — The target's constructor in the report, PR 5 of 8 (Deliverable 1)

Branch `sow2/constructor-args`, base `dev-sow2` at `a37d906`. F1 and F2 of
`design-constructor-params.md`; decisions of Pandebu of 22 Dec 2026
(`design-mainnet-readonly.md` section 11).

| Item | What was done | Status |
|---|---|---|
| Constructor read | The preflight spec read also keeps the arguments of `__constructor` (`interface::Constructor`). No extra call | TERBUKTI (unit tests; Testnet run) |
| Compared before the deploy | Names and types must be exactly `name: string, symbol: string, asset: address, decimals_offset: u32`, in any order. Otherwise the 4 security checks end before any deploy | TERBUKTI (unit test with the recording runner; Testnet run: 0 deploys, 4 before) |
| Status | `constructor_mismatch` is now INCONCLUSIVE, not NOT_APPLICABLE, so such a run ends with exit code 3 instead of 0 when nothing failed | TERBUKTI |
| Detail | What the target needs, what the tool can pass, and which arguments differ | TERBUKTI |
| Spec that cannot be read | Nothing is decided; the deploy is tried as before, and an "unexpected argument" text is `constructor_mismatch` | TERBUKTI (unit tests) |
| Fixture | `contracts/extra-arg-vault`, `CA2C5X74JTABF5HD6F2SWHQYRFJIEJLV5CBELQYIH66DH5LG65LMSPZW` (Testnet), constructor with `admin: address`. Not in the 9 regression fixtures | TERBUKTI |

Extra Argument Vault, same vault, two runs: before (`a37d906`) 7 PASS and 4
INCONCLUSIVE `unclassified_error` with no error text; after, 7 PASS and 4
INCONCLUSIVE `constructor_mismatch` naming `admin: address`. Exit 3 both times.
Files: `sep56-binaries/extra-arg-20261222/` (outside the repo).

Consequence of the exact rule: a constructor with an additional argument of an
option type, or with `decimals_offset` of another integer type, is also a
mismatch. Whether Stellar CLI could have deployed such a copy without that value
was not tried (BELUM); no such vault is known.

Verification (22 Dec 2026):

- `cargo test`: 236 passed (224 unit, 12 process), 10 new. `clippy`: only the
  existing warning in `markdown.rs`. Web 127 and server 16 passed, lint 0
  errors. TERBUKTI.
- JSON regression, 9 fixtures, before = `a37d906`, after = `cc3b437`:
  identical, with the expected counts and exit codes. TERBUKTI.

## 2026-12-22 — Vault summary and run errors in the web app (Deliverable 3)

Branch `sow2/web-summary`, base `dev-sow2` at `da31d40`. Testnet only; the
Mainnet option of the web app is not part of it. The CLI is unchanged.

| Item | What was done | Status |
|---|---|---|
| Server | Each job runs the CLI with `--summary-file` and removes the file with the job. A complete job carries it as `summary`; `vault_not_supported` does when there is one (the CLI writes none when preflight fails). A missing or unreadable file leaves the field out and changes no outcome | TERBUKTI (server tests; local e2e) |
| "Vault summary" card | Above the results: underlying asset, symbol, decimals, total assets, total supply, share price, with the raw integers. A field that is `null` reads "Not available" and why. No card without `summary` | TERBUKTI (component tests; browser). "Not available" in component tests only |
| Messages per `error_kind` | `vault_not_supported`: "This address is not supported … not a failed check", with the CLI's problem and fix. `network_unavailable`, `timeout`: says nothing about the vault, try again. `checker_unavailable`, `bad_output`: a problem on the checker's side, with its message in a closed panel. No or unknown kind: "Run failed" as before | TERBUKTI (component tests); `vault_not_supported` also in the browser |
| Web Markdown export | `## Vault summary` and `## Reasons` (code, message, raw error in its own block) in the format of the CLI report | TERBUKTI (unit tests; export of a real run) |
| Web JSON export | Gains `vault_summary`, and `reason` / `raw_error` on the rows that have them. Without them the file is as before | TERBUKTI (unit tests) |

Verification (22 Dec 2026):

- Web 127 tests passed, lint 0 errors and the same 3 warnings, `npm run build`
  works. Server 16 passed. `cargo test`: 226 passed. TERBUKTI.
- Local server and web app with the real CLI, Testnet. TERBUKTI. Reference
  Vault: `summary` shown, 10 PASS, 1 FAIL (`donation_attack`). Celengan
  (`CCM6TNVN…WD2O`): `vault_not_supported`, no check ran. No horizontal scroll
  at 375, 768, 1024 and 1440 px; no console error.
- `/impeccable critique` and `polish` on the two new components, one context:
  the copy button moved next to the address, a second list of the missing
  functions was removed, two columns on a phone. The detector found nothing.
- The 9-fixture regression was not repeated: `cli/` and `Cargo.lock` are the
  same as at `eb09e24`, compared the same day (9 of 9 identical). TERBUKTI
  (`git diff` is empty).
- BELUM: `notice.network_inconclusive` is still not shown; the live site.

## 2026-12-22 — Coverage matrix (Deliverables 1 and 3)

Branch `sow2/coverage-matrix`. Document only: `coverage-matrix.md`, the 11
checks in three modes (Testnet, Testnet `--read-only`, Mainnet read-only), with
the source line of each cell, what "read-only" means, and its limits. The four
security checks on Mainnet are written as pending (PR 7). TERBUKTI (each cell
read from the code at `5442eaf`; the behaviour on a Mainnet vault is BELUM).
The README does not link to it yet.

## 2026-12-22 — Simulated and real results on 6 vaults (Deliverable 1)

Branch `sow2/sim-vs-real`, base `dev-sow2` at `27c30cc`. Results:
`sim-vs-real-testnet.md`.

| Item | What was done | Status |
|---|---|---|
| `--compare-simulation --compare-file <path>` | Hidden flags, normal Testnet run only; with `--read-only` or `--network mainnet` a usage error, exit 2. Before each real `deposit`, `mint`, `withdraw`, `redeem` on the target: read the state, simulate the same call from the same account, read the state again, send; then one JSON line (`cli/src/compare.rs`) | TERBUKTI (unit and process tests; 6 Testnet runs) |
| No effect on a run | Statuses, reasons and exit codes do not change; without the flag no extra call is made | TERBUKTI (unit test; regression) |
| Scripts | `scripts/sim-vs-real-testnet.sh`, `scripts/sim-vs-real-report.mjs`. The Testnet guard and the Blind top-up moved from `regress-testnet.sh` to `scripts/testnet-common.sh`, used by both | TERBUKTI (both scripts run) |
| Result | 24 transactions on 6 vaults: 24 `same`, 0 other | TERBUKTI |
| `CLAUDE.md` | The Mainnet part now describes the read-only checks of PR 4 instead of `mainnet_checks_not_available` | TERBUKTI (read) |

Rule for the reason: `state_moved` comes before the others, because the two
results then do not describe the same state; `match` still compares the values.
When a state read fails, `state_guard.unchanged` is `null` and the reason is the
one of the values.

Verification (TERBUKTI, 22 Dec 2026):

- `cargo test -p sep56-vault-guard`: 226 passed (214 unit, 12 process).
  `clippy --all-targets`: only the existing warning in `markdown.rs`. Web 110
  and server 13 passed, lint 0 errors; neither was changed.
- JSON regression without the flag, 9 fixtures, before = `27c30cc` (fresh),
  after = `eb09e24`: identical, expected counts and exit codes. Hardened differed
  once: one `preview_redeem` read failed in the "after" run and worked when it
  was repeated (`redeem` INCONCLUSIVE). A fresh pair was identical.
- BELUM in a real run: every reason other than `same`.

## 2026-12-21 — Read-only mode, PR 4 of 8 (Deliverable 1)

Branch `sow2/read-only`, base `dev-sow2` at `367a920`. Design:
`design-mainnet-readonly.md` sections 3.2, 4, 5. Decisions of Pandebu (final,
21 Dec 2026) as listed in the task.

| Item | What was done | Status |
|---|---|---|
| `--read-only` | Optional on Testnet; always on with `--network mainnet`. No option allows a state-changing call on Mainnet | TERBUKTI (unit and process tests) |
| `--depositor`, `--holder` | Public keys (`G…`). Testnet: default the public address of `alice`; refused without `--read-only`. Mainnet: optional, refused when not a public key or when equal to a local identity (`mainnet_address_refused`, D6) | TERBUKTI (unit and process tests) |
| `rpc::simulate_contract` | `invoke_args(…, quiet = true, simulate_only = true)` on any network (`invoke_args_on`); a failure is diagnosed by repeating it as a simulation on the same network. The Testnet argument lists of the normal run are unchanged (existing tests) | TERBUKTI (unit tests) |
| Checks 1, 6, 7 | Unchanged, every call simulated (`Caller::Simulate`) | TERBUKTI |
| Checks 2–5 | Simulated with `--send=no`; kept: result = `preview_*`, `max_*` not smaller; dropped: `total_assets` / `total_supply` deltas. `runs_on: simulation` | TERBUKTI (unit tests; 9 Testnet fixtures) |
| New codes | `missing_input` (INCONCLUSIVE), `insufficient_shares` (INCONCLUSIVE, from `balance` on the vault, as #62), `security_checks_pending` (NOT_APPLICABLE, Mainnet checks 8–11) | TERBUKTI (unit tests); `missing_input` and `security_checks_pending` not seen in a real run (BELUM) |
| Security checks, Testnet `--read-only` | Run on the temporary copy as before; the target's `query_asset` / `decimals` reads now carry `--send=no` | TERBUKTI (unit test; command logs of 9 fixtures) |
| Mainnet | After preflight and the summary, the read-only checks run; `mainnet_checks_not_available` is gone. Exit codes 0/1/2/3 as before | TERBUKTI in unit tests only; a real run past preflight BELUM (no SEP-56 vault on Mainnet) |
| Labels | `mode` `testnet_read_only` / `mainnet_read_only` on JSON rows, Markdown table, summary file (`mode`, also `testnet` in a normal run), status file (`mode` and per-entry `runs_on`, only in a read-only mode). New `Mode:` / `Scope:` texts | TERBUKTI (unit tests) |

Verification (21 Dec 2026):

- `cargo test -p sep56-vault-guard`: 218 passed (207 unit, 11 process: 8 in
  `mainnet_cli.rs`, 3 in `rpc_errors.rs`). `clippy --all-targets`: only the
  existing warning in `markdown.rs`. TERBUKTI.
- Web: 110 tests passed; lint 0 errors, the same 3 warnings. Server: 13 passed.
  Neither was changed. TERBUKTI.
- JSON regression, 9 fixtures, no flag, before = `367a920` (fresh, same day),
  after = `9b8e98b`: all identical, expected counts and exit codes. TERBUKTI.
- `--read-only` on the 9 fixtures with `--command-log` (Testnet, one after the
  other). TERBUKTI:

| Fixture | total_assets before = after | total_supply before = after | Exit | P/F/I | Invokes to target | without `--send=no` | Deploys (copies) | Copy writes |
|---|---|---|---|---|---|---|---|---|
| reference | 718501000 = | 718501000 = | 1 | 10/1/0 | 36 | 0 | 4 | 21 |
| demo | 503000001 = | 503000001 = | 1 | 10/1/0 | 36 | 0 | 4 | 21 |
| vault-a | 105000070 = | 105000070000000 = | 1 | 10/1/0 | 36 | 0 | 4 | 21 |
| vault-b | 161000000 = | 161000000 = | 1 | 9/2/0 | 36 | 0 | 4 | 21 |
| hardened | 120079960 = | 120199899618 = | 1 | 10/1/0 | 36 | 0 | 4 | 21 |
| blind | 82059000 = | 82059000000 = | 1 | 9/1/1 | 38 | 0 | 4 | 21 |
| positive-control | 117000039 = | 11699990735857688 = | 0 | 11/0/0 | 36 | 0 | 4 | 21 |
| reverting-max | 0 = | 0 = | 1 | 6/1/4 | 32 | 0 | 4 | 21 |
| sep41-names | 72000023 = | 7199995435046032 = | 0 | 11/0/0 | 36 | 0 | 4 | 21 |

  Blind: `deposit` INCONCLUSIVE `insufficient_token_balance` (`alice` held
  3,996,000 Blind after the regression, the simulation needs 5,000,000; no
  top-up was made for `alice`). Reverting Max: `deposit`/`mint`
  `unclassified_error` (its `max_*` revert), `withdraw`/`redeem`
  `insufficient_shares` (total supply 0). The FAIL rows are the same security
  findings as in a normal run. The four deploys and the copy writes are the
  temporary copies of the security checks. Files:
  `sep56-binaries/readonly-9b8e98b-20261221/` (outside the repo).
- Mainnet read only against `CDXELK3C…O4IF` (`https://mainnet.sorobanrpc.com`,
  a random public address that is not a local identity, also given as
  `--depositor`/`--holder`): `unsupported_interface`, exit 2, 15 commands, all
  allowed by the gate, one `invoke` (with `--send=no`), no deploy, upload or
  `tx`. Horizon gives 404 for the address before and after. TERBUKTI. A run
  that gets past preflight on Mainnet: BELUM.

## 2026-12-21 — Backend error handling (Deliverable 3)

Branch `sow2/backend-errors`, base `dev-sow2` at `f6e0c4a`. Release notes:
`release-notes-backend.md`. An RPC failure, a timeout or a rate limit is no
longer reported in the same way as a vault that cannot be checked.

| Item | What was done | Status |
|---|---|---|
| Server responses | `GET /api/check/:jobId` keeps `status: "error"` and the old `error` text, and adds the HTTP status, `error_kind`, `retryable` and, for `vault_not_supported`, `preflight`. Map: `vault_not_supported` 200, `network_unavailable` 503, `checker_unavailable` 500, `timeout` 504 (with the partial `checks`), `bad_output` 500 (stderr cut at 2,000 characters). A finished run gains `notice {network_inconclusive}` when the network made rows INCONCLUSIVE | TERBUKTI (server tests; local e2e) |
| CLI `rpc_unavailable` | New preflight code (exit 2) for an RPC that cannot be reached, does not answer or answers 429; before, `vault_not_a_contract` | TERBUKTI (unit tests; process tests with a local fake RPC) |
| CLI per-command limit | `AEGIS_COMMAND_TIMEOUT_SECS` (default 60) in `run_stellar`; INCONCLUSIVE `rpc_timeout`; a stopped command is never run again | TERBUKTI (unit tests; process test: limit 2 s, run ended in under 30 s) |
| CLI `rpc_rate_limited` | Only from the text ``Request rejected `429` ``, captured from Stellar CLI 28.0.0 against a local server that answered 429 | TERBUKTI for the text; a real provider limit BELUM |
| `render.yaml` | Same values as the Render dashboard (read by Pandebu, 21 Dec 2026): `ALLOWED_ORIGINS` only; `CHECK_TIMEOUT_MS` removed (not set there; code default 280 s) | TERBUKTI (read) |
| Web | `api.ts` passes the new fields on and has fallback texts for a non-JSON 503 or 504 while polling; nothing is shown in the UI yet. A timeout now hands the partial `checks` to the page, which already applies any `checks` it gets | TERBUKTI (web tests) |

Verification (TERBUKTI, 21 Dec 2026):

- `cargo test -p sep56-vault-guard`: 202 passed (192 unit, 10 process: 7 in
  `mainnet_cli.rs`, 3 new in `rpc_errors.rs`). `clippy --all-targets`: only the
  existing warning in `markdown.rs`.
- Server (`npm test` in `server/`, `node:test`, fake CLI): 13 passed.
- Web: 110 tests passed (7 new in `api.test.ts`); lint 0 errors, the same 3
  warnings; `tsc --noEmit` clean.
- JSON regression, 9 fixtures, before = `f6e0c4a` (fresh, same day), after =
  `3cd244a`: all identical, expected counts and exit codes.
- Local e2e, one step at a time, never during the regression (`PORT=4000`,
  `ALLOWED_ORIGINS=http://localhost:3000`):

| Step | Result |
|---|---|
| `GET /health` | 200 `{"status":"ok"}` |
| Reference Vault, real CLI | 202, then `complete`: 10 PASS, 1 FAIL (`donation_attack`); the status file went `running` → `pass`/`fail` while polling |
| Same address again while it ran | 429 with the running `jobId` |
| Celengan (`CCM6TNVN…WD2O`), real CLI | 200 `vault_not_supported`, `retryable: false`, `preflight.code: unsupported_interface`, 16 missing functions |
| Reference, `CHECK_TIMEOUT_MS=5000` | 504 `timeout`, `retryable: true`, `error: "Check timed out."`, no `checks`: after 5 s the CLI was still in preflight, and the status file is first written after preflight (`main.rs`) |
| Reference, `CHECK_TIMEOUT_MS=25000` (added to show the partial checks) | 504 `timeout` with `checks`: `total_assets` pass, `deposit` running, the other conformance checks pending, the 4 security checks running |
| RPC down, fake CLI (`rpc_unavailable`) | 503 `network_unavailable`, `retryable: true` |
| Rate limit inside a run, fake CLI (`rpc_rate_limited` row) | 200 `complete`, `notice {network_inconclusive: 1}` |

The two stopped Reference runs changed the Reference Vault's state (the
conformance checks had started); it is a project fixture. No `stellar` process
was left running afterwards (checked).

Not done (BELUM): the web UI does not show `error_kind`, `retryable`,
`preflight` or `notice`; the web docs pages do not list the three new codes;
the Horizon reads have no time limit; an RPC HTTP 503 stays
`unclassified_error`; nothing is deployed.

## 2026-12-21 — Vault summary, PR 3 of 8 (Deliverable 1)

Branch `sow2/vault-summary`. Each report opens with a vault summary built only
from read functions, each called as a simulation with `--send=no`
(`cli/src/summary.rs`).

| Item | What was done | Status |
|---|---|---|
| Fields | `underlying_asset` (`query_asset`), `asset_symbol` and `asset_decimals` (`symbol`, `decimals` on the asset), `vault_decimals` (`decimals`), `total_assets`, `total_supply`, `share_price` = `convert_to_assets(10^vault_decimals)` | TERBUKTI (unit tests; Testnet runs) |
| Amounts | No float: `{raw, formatted}`, raw is the exact integer as a string, formatted places the point with the asset's decimals (shares: the vault's) | TERBUKTI |
| A field that cannot be read | `null`, with a short reason under `unavailable`; the run, statuses and exit code are unchanged | TERBUKTI (unit tests) |
| Testnet | Read after preflight and before the 7 conformance checks, from `alice` with `--send=no`, so the numbers are the state at the start of the run | TERBUKTI |
| Mainnet | Read only when preflight passed, from `--source-address` with `--send=no`; the run still ends with `mainnet_checks_not_available`, exit 2 | TERBUKTI (unit test with the recording runner: every read passes the gate, none signs or sends). A real Mainnet run with a summary: BELUM (no SEP-56 vault on Mainnet known) |
| Output | `## Vault summary` after the header list in Markdown (run and Mainnet preflight reports); `--summary-file <path>` (one JSON object, written only when the summary was read); one block at the top of `--output text`. `--output json` stays the array of 11 rows | TERBUKTI |

Summaries read on Testnet on 21 Dec 2026 (TERBUKTI, `--summary-file` on the
"after" runs of the regression; each is the state at the start of that run;
no field unavailable):

| Vault | Asset | Asset dec. | Vault dec. | Total assets | Total supply | Share price |
|---|---|---|---|---|---|---|
| Reference | native (`CDLZFC3S…`) | 7 | 7 | 68.3501000 | 68.3501000 | 1.0000000 |
| Demo | native | 7 | 7 | 47.8000001 | 47.8000001 | 1.0000000 |
| Vault A | native | 7 | 13 | 9.0000060 | 9.0000060000000 | 1.0000000 |
| Vault B | native | 7 | 7 | 13.6000000 | 13.6000000 | 1.0000000 |
| Hardened | native | 7 | 7 | 10.5069965 | 10517.4916813 | 0.0009990 |
| Blind | BLND (`CCNIPWVK…`) | 7 | 10 | 6.7049000 | 6.7049000000 | 1.0000000 |

Verification (TERBUKTI): `cargo test` 187 passed; clippy no new warning; web
103 tests, lint 0 errors; JSON regression 9/9 identical with `2bd8fe5` (Vault
B differed once because the "before" run had `redeem` INCONCLUSIVE; a fresh
pair was identical). Mainnet, read only, `CDXELK3C…O4IF`: exit 2
`unsupported_interface`, no summary file written, 15 commands all allowed by
the gate, one `invoke` with `--send=no`; Horizon 404 for the source account
before and after.

Not done: the summary in the status file and in the web UI (BELUM; design D4
leaves the status file open). The design's other fields (name, Wasm hash,
`max_deposit`, number of SEP-56 functions declared) are not in this PR.

## 2026-12-21 — `reason` in the Markdown report (Deliverable 2)

Branch `sow2/md-reason`. `--output markdown` gains a `## Reasons` section after
the two tables. It has one item for every row that is not a PASS, with the
same `reason {code, message}` as the JSON row. The row's `raw_error`, when
there is one, goes in a code block of its own under that item. Table rows,
JSON, exit codes and statuses are unchanged; a run where every check passed
has no such section (TERBUKTI, unit tests).

For a result row the structured reason is the `reason` field; for a failed
preflight (for example `unsupported_interface`) it is `code` plus `problem`,
the same in JSON and Markdown, so the preflight report is unchanged (decision
Pandebu, 21 Dec 2026).

The Markdown export of the web checker (`web/src/lib/report.ts`) has its own
renderer and shows no `reason`; it is not changed here (BELUM).

Verification (TERBUKTI, 21 Dec 2026, before = `1e93266`):

- `cargo test`: 175 passed. `clippy`: no new warning. Web: 103 tests passed;
  lint 0 errors.
- JSON regression, 9 fixtures: all identical, expected counts and exit codes.
- Markdown, 9 fixture pairs (timestamps, numbers and addresses normalised):
  the only difference is the added `## Reasons` section, and Positive Control
  has none. SEP-41 Names differed once because one `total_supply()` call failed
  in the "after" run and could not be reproduced (INCONCLUSIVE); a fresh pair
  was identical.
- Celengan (`unsupported_interface`): Markdown identical before and after.

## 2026-12-20 — Mainnet network and preflight, PR 2 of 8 (Deliverable 1)

Branch `sow2/mainnet-network`. **No check runs on Mainnet yet:** a Mainnet run
ends after preflight with exit code 2.

### Security fix: a Testnet command could be sent to another network

**Affected:** `main`, release v0.5.0 and `dev-sow2` before this change. The fix
is on `dev-sow2` only.

The tool passes `--network testnet`, but Stellar CLI 28.0.0 lets two other
inputs replace that network. Either could make a `deploy` or `invoke` signed by
a local test identity go to another network, including Mainnet, if the account
exists and is funded there. There is no record that this happened.

| Cause | What was done | Status |
|---|---|---|
| `STELLAR_RPC_URL` together with `STELLAR_NETWORK_PASSPHRASE` override the flag | The 11 variables of `SCRUBBED_ENV` are now removed from **every** `stellar` process, not only from Mainnet ones | TERBUKTI (old binary followed the variables to a dead localhost URL; new binary ignored them; process tests) |
| A local network entry named `testnet` replaces the built-in one | Testnet preflight asks `network info` first; a passphrase that is not Testnet's gives `network_mismatch`, exit 2, before any check | TERBUKTI (process test) |

Behaviour change: `STELLAR_RPC_URL` can no longer point a Testnet run at a
private Testnet RPC. A local `testnet` network entry with the Testnet
passphrase still does. Each Testnet run makes one more read (`network info`).

### Mainnet network and preflight

| Item | What was done | Status |
|---|---|---|
| Flags | `--network testnet\|mainnet` (default `testnet`), `--rpc-url` or `AEGIS_MAINNET_RPC_URL` (no built-in endpoint), `--network-passphrase` (only the Mainnet one is accepted), `--source-address G…`, `--command-log <file>` | TERBUKTI |
| Preflight | RPC URL, source address shape, `stellar` version, not a local identity, endpoint passphrase, one `decimals` simulation on the native asset contract with `--send=no`, contract check, interface probe | TERBUKTI (unit and process tests) |
| New codes | `mainnet_rpc_missing`, `network_mismatch`, `mainnet_address_refused`, `mainnet_simulation_failed`, `mainnet_checks_not_available`, `command_log_unwritable` | TERBUKTI |
| Command log | One JSON line per `stellar` command: arguments, gate verdict, names of removed variables. RPC URLs are cut to scheme and host | TERBUKTI |
| Gate | `keys ls` without options added to the allow-list | TERBUKTI |
| Real Mainnet run | Native asset contract: `vault_not_a_contract` (Stellar Asset Contract). `CDXELK3C…O4IF`: `unsupported_interface`. Each log has one `invoke`, with `--send=no`, from a random public key; Horizon answered 404 for that account and its transactions before and after | TERBUKTI |
| Testnet regression | 9 fixtures, build of `1a98758` against this change: identical, expected counts and exit codes | TERBUKTI |
| Tests | `cargo test`: 170 (163 unit, 7 process; the process tests need Stellar CLI on PATH). Web: 103, unchanged | TERBUKTI |
| Deviations from the design | Section 10 of `design-mainnet-readonly.md` | |
| Mainnet run that reaches `mainnet_checks_not_available` | No SEP-56 vault on Mainnet is known | BELUM (unit test only) |

## 2026-11-17 — Read-only gate for Mainnet, PR 1 of 8 (Deliverable 1)

Branch `sow2/mainnet-policy`. Design: `docs/sow2/design-mainnet-readonly.md`
(sections 2 and 8). **No Mainnet code and no new flag yet:** this change is
the rule that later code has to pass, and its tests. The CLI's behaviour on
Testnet is unchanged.

| Item | What was done | Status |
|---|---|---|
| The gate | New `cli/src/net.rs` with `mainnet_policy`. `run_stellar` (the only place that starts a process) calls it before it starts one. A list with exactly one `--network testnet` and no RPC URL is Testnet-class and passes untouched; every other list must be on an allow-list or no process is started. Allowed: `--version`, `contract info hash\|interface`, `contract fetch`, `contract id asset`, `network info\|health`, `keys address <name>`, and `contract invoke` with exactly one `--send=no`, one `G…` public key as the source, `--rpc-url` and `--network-passphrase`, no `--network`, and none of `--build-only`, `--view`, `--sign-with…`, another `--send…`. Refused: everything else, including `contract deploy\|upload\|install\|bump\|extend\|restore`, `tx …`, `keys generate\|fund\|add\|rm\|show\|secret`, an identity name, an `S…` secret key, a muxed account or a seed phrase as the source. | TERBUKTI (unit tests) |
| Environment | For a list that is not Testnet-class the process loses `STELLAR_ACCOUNT`, `STELLAR_AUTH_MODE`, `STELLAR_CONTRACT_ID`, `STELLAR_INVOKE_VIEW`, `STELLAR_NETWORK`, `STELLAR_NETWORK_PASSPHRASE`, `STELLAR_RPC_URL`, `STELLAR_SEND`, `STELLAR_SIGN_WITH_KEY`, `STELLAR_SIGN_WITH_LAB`, `STELLAR_SIGN_WITH_LEDGER` (the `[env: …]` names in the CLI's `--help`). `STELLAR_RPC_HEADERS` is kept: it carries an RPC key and cannot make anything send. Testnet lists keep their environment as before. | TERBUKTI (unit test) |
| Recording runner | In tests, `run_stellar` writes the argument list down and takes its reply from a small fake vault instead of starting `stellar`. All 11 checks run against it (about 100 calls, every write path reached: deploy, deposit, mint, withdraw, redeem, transfer, approve, allowance). Every recorded call passes the gate on Testnet; **pointed at Mainnet, the gate refuses every `invoke` and `deploy` the checks make**, and lets only the read forms through. | TERBUKTI |
| Source scan | A test reads `cli/src` and **fails when a process is started anywhere but in `run_stellar`**, when `run_stellar` does not call the gate before it starts one, or when it does not scrub the environment. A second test fails on any Horizon URL that is not Testnet. Both were checked to fail on a planted violation (a second spawn site; the gate call removed). | TERBUKTI |

Also: two old comments that held a word the project does not use were
reworded (`rpc.rs`, `checks/mod.rs`; comments only).

Unit tests: 149 in total (113 before, 36 new in `net.rs`), all passing.
`clippy` reports the one warning that already existed. Web: lint and 103 tests
pass (no web change).

**Regression, 9 Testnet fixtures**, `scripts/regress-testnet.sh` without a text
map, the `dev-sow2` build (`7de0ecb`) against this branch: all rows identical
(name, status, `reason_code`, `reason`, keys, `detail` and `raw_error` after
masking numbers and addresses) and the same exit codes. **TERBUKTI**

| Fixture | Result | Same? |
|---|---|---|
| Reference, Demo, Vault A, Hardened, Blind | 10 PASS, 1 FAIL, exit 1 | Yes |
| Vault B | 9 PASS, 2 FAIL, exit 1 | Yes |
| Positive Control, SEP-41 Names | 11 PASS, exit 0 | Yes |
| Reverting Max | 6 PASS, 1 FAIL, 4 INCONCLUSIVE, exit 1 | Yes |

No call to Mainnet was made for this change; every proof is a unit test.

## 2026-11-16 — Wording pass on the report texts (Deliverable 2)

Branch `sow2/wording-pass`. Design: `docs/sow2/design-wording.md`. CLI, the
web docs page `output.ts`, tests, samples and the README example only. The
web export and page strings are a separate branch (`sow2/wording-web`).
Decisions: `Review required` as the headline for a FAIL; a `Scope:` line; no
verdict words in `detail`; one name for the copy ("temporary copy").

| Tester request | What was done | Status |
|---|---|---|
| **StellarBin #1**: "Remediation needed" does not fit | The headline for a run with a FAIL is now `Review required`. The report title is `Aegis Vault — SEP-56 Check Report` (it was `Conformance Verification Report`), and the two tables carry the group names of the summary (`Core function checks`, `Basic security checks`). | TERBUKTI (9 fixtures and 3 Markdown runs) |
| **Lumbung #2**: state clearly that only the security checks run on a temporary copy | The `Mode:` line now says the 7 conformance checks send real transactions to the target vault with Testnet funds and change its state, and the 4 security checks run on a temporary copy while the target is only read. A new `Scope:` line says what the run covers (7 core SEP-56 functions and four basic security risks, events not checked) and that a result describes the scenarios that were run. | TERBUKTI |
| Wording of PASS, FAIL and the reasons (handoff item) | `detail`: `VULNERABLE` became `Finding`, `resilient to … attack` became `In this scenario the vault held up`, "always favor" became a statement about the ratio tested, and `stroops` became `units of the underlying asset` in the deposit and withdraw rows. `reason.message` reworded for `behavior_mismatch`, `security_finding`, `unclassified_error`, `constructor_mismatch`, `token_interface_mismatch`. `output.ts` follows, with a note that `reason.message` may be reworded and programs should use `reason.code`. | TERBUKTI |

No field, status, `reason_code`, `reason.code`, key, row order or exit code
changed. The sentence the web parses in the donation row, the P&L sentence and
the `NOTE:` prefix are unchanged.

Tests: 113 in total, all passing (4 new in `labels.rs`; the tests pinning the
old Markdown texts and one JSON message were updated). `clippy` reports the one
warning that already existed. Web: lint, 96 tests, build pass.

**Regression, 9 Testnet fixtures**, `scripts/regress-testnet.sh --text-map
scripts/text-maps/wording-pass.json`, the `dev-sow2` build against this branch:
all rows identical in name, status, `reason_code`, `reason.code`, keys and exit
code; `reason.message` and `detail` differ only as the map lists (5 to 8
changes per fixture). Blind top-up was done by the script. Markdown runs on
Reference, Positive Control and Reverting Max differ only in the title, the
`Mode:`, `Scope:` and `Result:` lines, the table headings and the mapped
`detail` text. **TERBUKTI**

New samples: `docs/sow2/samples/*-wording-pass.*`. `docs/sample-reports/` is
kept as CLI 0.5.0 history and labelled.

## 2026-11-16 — Constructor requirements of the security checks documented (Deliverable 2)

Branch `sow2/constructor-docs`. Design: `docs/sow2/design-constructor-params.md`.
Documentation only: no Rust code changed. Decisions: the main text in
`docs/INTEGRATE.md`, one-sentence pointers from the README and two web docs
pages (text only), findings F1–F5 kept as a backlog, stale balance text fixed.

| Tester request | What was done | Status |
|---|---|---|
| **Feng Vault**: document the constructor parameter names the security checks need | New subsection "Constructor requirements for the security checks" in `docs/INTEGRATE.md`: the four named arguments (`name`, `symbol`, `asset`, `decimals_offset`), their types, where each value comes from, that none can be set from the command line, how to read a vault's own constructor, a deploy-by-hand example with a custom token and offset 3, and what each kind of mismatch looks like. One-sentence pointers in `README.md`, `web/src/docs/pages/security.ts` and `limitations.ts`. | Commands: TERBUKTI (run on Testnet). Checker result for a constructor that requires an extra argument: BELUM |
| Stale text found while writing it | `docs/INTEGRATE.md` still said the reason code of a short `grace` balance is not accurate. Replaced with the behavior since #62 (`insufficient_token_balance`, balance read). | TERBUKTI (read against #62) |

Findings F1–F5 are in the design document as a backlog and were not fixed.

## 2026-11-16 — Short token balance classified as `insufficient_token_balance` (Deliverable 2)

Branch `sow2/custom-token-classification`. Design: `docs/sow2/design-custom-token.md`.
Results: `docs/sow2/custom-token-results.md`. Decisions: C1 (balance read),
token-moving calls only, `detail` changes only on reclassified rows, native rule
kept as a fallback.

| Item | What was done | Status |
|---|---|---|
| Finding of the unsupported-interface entry: a short token balance gave `unclassified_error` | Cause traced: the repeat call prints one line (`Error(Contract, #100)`) in Stellar CLI 28.0.0, without the event text the old rule needs. Fix: after a rejected `deposit`, `mint` or asset `transfer`, the CLI reads the payer's `balance`; if it is below the amount needed the row is INCONCLUSIVE `insufficient_token_balance` with `holds X, needs Y` in `detail`. Blind with no balance: 5 rows changed from `unclassified_error`; exit code 3 both times. | TERBUKTI |
| `dave`'s need for `rounding_direction` | Measured 1,601 per run. | TERBUKTI |
| Native-XLM rule | Kept as a fallback; never seen to match in a real run. | BELUM |
| `scripts/regress-testnet.sh` | New: Testnet-only guard, identity names only, idempotent capped top-up of the Blind token from `alice`, balances printed before and after, 9-fixture comparison through `scripts/regress-compare.mjs`. | TERBUKTI (run once) |
| Web docs text | `custom-token.ts`, `limitations.ts`, `output.ts` (text only). | lint, 96 tests, build pass |

Unit tests: 109 in total, all passing (5 new). Regression, 9 fixtures: all
identical to the `dev-sow2` build, including `detail` after masking numbers and
addresses.

## 2026-11-16 — Structured reason, mode, SEP-56 label and `runs_on` on every row (Deliverable 2)

Branch `sow2/report-schema`. Design: `docs/sow2/design-report-schema.md`.
Decisions:

- A1: a `reason {code, message}` object; `reason_code` and `detail`
  unchanged.
- M1: one fixed sentence per code.
- FAIL codes `behavior_mismatch` / `security_finding` / `interface_missing`.
- B1: `mode` and `spec` per row.
- MD1: `Mode` and `Spec` columns per Markdown row, plus a header line.
- V1: no schema version.
- The status file carries `reason`.
- The web docs text (`web/src/docs/pages/output.ts`) is updated.
- The token-balance classification is left to the custom-token task.
- `runs_on` per row.

| Tester request | What was done | Status |
|---|---|---|
| **StellarBin #3**: a structured reason field (for example interface missing vs behavior mismatch), with the raw error text, which includes the CLI usage line and test account names, kept in a separate field | Every non-PASS row in `--output json` and in the status file now has `reason: {code, message}`. **FAIL codes:** `behavior_mismatch` (a conformance check: the function exists but its result broke the assertion), `security_finding` (a security check), and `interface_missing` (a SEP-56 function the vault does not declare; normally caught before the run as `unsupported_interface`, see #57). **INCONCLUSIVE and NOT_APPLICABLE rows:** `reason.code` equals the existing `reason_code`. `message` is one fixed sentence per code and holds no raw `stellar` text or account names. The raw text is in `raw_error` (added in #57) and still in `detail`. FAIL rows still have no `reason_code`, as documented. | TERBUKTI |
| **Lumbung #4**: label each result row with the SEP-56 draft version | Every JSON row has `mode: "testnet"` and `spec: "SEP-0056 v0.1.2 (Draft)"`, and so does the preflight object. Every Markdown table row has `Mode` and `Spec` columns, and the header has a `Mode:` line. | TERBUKTI |
| **Lumbung #2**: state clearly that the security checks run on a temporary copy | Every JSON row has `runs_on`: `target` (checks 1–7) or `temporary_copy` (checks 8–11). Every Markdown row has a `Runs on` column (`target vault` / `temporary copy`), and the header's `Mode:` line says the same. | TERBUKTI |

Unit tests: 104 in total, all passing. New tests cover:

- each `reason.code` from its source: conformance FAIL, security FAIL,
  `CommandFail`, and each INCONCLUSIVE / NOT_APPLICABLE code;
- a PASS row has no `reason`;
- every code has its own message, without raw text;
- `runs_on` per check;
- `mode` / `spec` on JSON rows and on the preflight object;
- the status file `reason`, written through `run_tracked`;
- the Markdown header line and columns.

Web docs: `web/src/docs/pages/output.ts` (text only) documents the new fields
and codes. `npm run lint` shows no errors, `npm test` passes 96 tests, and
`npm run build` succeeds. Looking at the rendered page in a browser was not
done (**BELUM**): the `web` entry in `.claude/launch.json` points to
`web/serve.ps1`, which does not exist.

Sample reports with every new field: `docs/sow2/samples/reference-vault-report-schema.json`
and `.md`.

### Regression: 9 Testnet fixtures, `dev-sow2` build vs this change

The two builds were run one after the other with `--output json` on Testnet
on 2026-11-16:

- "Before" is the `dev-sow2` build (`2dc02d3`).
- "After" is this branch.

Checked per row:

1. `name`, `status` and `reason_code` are identical, and so is the exit code.
2. No key was removed, and the only added keys are `reason`, `mode`, `spec`
   and `runs_on`.
3. Every row has `mode`, `spec` and `runs_on`.
4. `reason` is present exactly on the non-PASS rows.
5. `reason.code` = `reason_code` wherever `reason_code` exists.
6. `detail` reads the same once numbers and addresses are masked, so its
   wording did not change.

**TERBUKTI**

| Fixture | `dev-sow2` | This change | Same? | `reason` codes seen |
|---|---|---|---|---|
| Reference `CAMDXP2Q…YTNF` | 10 PASS, 1 FAIL, exit 1 | same, exit 1 | Yes | FAIL `security_finding` |
| Demo `CAPH3KBZ…JBNQ` | 10 PASS, 1 FAIL, exit 1 | same, exit 1 | Yes | FAIL `security_finding` |
| Vault A `CAWUBSRH…4VTA` | 10 PASS, 1 FAIL, exit 1 | same, exit 1 | Yes | FAIL `security_finding` |
| Vault B `CAZBXMYP…P6HV` | 9 PASS, 2 FAIL, exit 1 | same, exit 1 | Yes | FAIL `security_finding` (×2) |
| Hardened `CCVC5VLA…JUVG` | 10 PASS, 1 FAIL, exit 1 | same, exit 1 | Yes | FAIL `security_finding` |
| Blind `CCW5GTIF…HGV7` | 10 PASS, 1 FAIL, exit 1 | same, exit 1 | Yes | FAIL `security_finding` |
| Positive Control `CAHMH3VS…G376` | 11 PASS, exit 0 | same, exit 0 | Yes | none |
| Reverting Max `CBMB3D7H…H5O4` | 6 PASS, 1 FAIL, 4 INCONCLUSIVE, exit 1 | same, exit 1 | Yes | FAIL `security_finding`; INCONCLUSIVE `unclassified_error` (×4) |
| SEP-41 Names `CDTVHZ2E…UEIM` | 11 PASS, exit 0 | same, exit 0 | Yes | none |

No fixture produces `behavior_mismatch` or `interface_missing` today. Those
two codes are covered by unit tests only.

**Blind-token balances.** Before this regression, `alice` minted:

- `bob`: +10,000,000 (tx `f360cd53…d6e4`);
- `erin`: +20,000,000 (tx `48903de1…b086`);
- `grace`: +100,000,000 (tx `ac2bdbb4…83ed`).

| Balance | Before the top-up | After the top-up | After both Blind runs |
|---|---|---|---|
| `bob` | 0 | 10,000,000 | 0 |
| `erin` | 0 | 20,000,000 | 0 |
| `grace` | 110,166,739 | 210,166,739 | 110,214,379 |

`bob` and `erin` are at 0 again.

## 2026-11-16 — `approve` / `allowance` called by the target's own parameter names (Deliverable 2)

Branch `sow2/approve-allowance`. Design: `docs/sow2/design-approve-allowance.md`.
Decisions:

- b1: names from the preflight spec, mapped by position;
- b-anchored;
- no fit → NOT_APPLICABLE `token_interface_mismatch`;
- fixture based on the positive control.

| Tester request | What was done | Status |
|---|---|---|
| **Feng Vault**: `access_control_probing` calls `approve`/`allowance` with the names `owner` and `live_until_ledger`, while SEP-41 uses `from` and `expiration_ledger`. A vault with SEP-41 names is left INCONCLUSIVE. The suggestion was to call them positionally. | **Positional calls are not possible:** Stellar CLI v28 takes named arguments only. `approve --help` prints `Usage: approve [OPTIONS]`, and `allowance G… G…` fails with `unexpected argument 'G…'`. These were simulations with `--send=no` on our reference vault. **TERBUKTI.** So the parameter names are now read from the target's spec, during the same preflight read as the interface probe, and the check's values are passed under those names **by position**: `approve(owner, spender, amount, expiry)`, `allowance(owner, spender)`. The types must be `address, address, i128, u32` and `address, address -> i128`, and the second argument must be named `spender`. Anything else, or an unreadable spec, makes the check NOT_APPLICABLE with `reason_code: "token_interface_mismatch"` instead of INCONCLUSIVE `unclassified_error`. With OpenZeppelin's names, the arguments are byte-for-byte the same as before (unit test). | TERBUKTI |
| New fixture: **SEP-41 Names Vault** `CDTVHZ2EGTROAUVERX2YVN6GF7PTRWBMHHLKSWCQYQEYXIUTPXILUEIM` (`contracts/sep41-names-vault`). A copy of the positive control whose `approve`/`allowance` use SEP-41 names. Deployed by `alice`. | **CLI 0.5.0:** 10 PASS, `access_control_probing` INCONCLUSIVE `unclassified_error` (raw error `unexpected argument '--owner' found`), exit 3. **This change:** 11 PASS, exit 0. The Feng Vault itself was not run. | TERBUKTI |

Unit tests added (92 in total, all passing):

- names read from the reference spec (`owner`, `live_until_ledger`) and from
  the new fixture's spec (`from`, `expiration_ledger`);
- any other names accepted when the types fit and `spender` is second;
- a second argument not named `spender` → no names (→
  `token_interface_mismatch`);
- other types or a missing function → no names;
- an unreadable spec → no names;
- the argument lists built from OpenZeppelin names equal the old hard-coded
  ones;
- SEP-41 names are passed by position;
- the NOT_APPLICABLE result's reason code and detail.

### Regression: 8 Testnet fixtures, v0.5.0 vs this change

Both binaries were run one after the other with `--output json` on Testnet on
2026-11-16. "Before" is CLI v0.5.0 (`cli/` identical to tag `v0.5.0`).
"After" is this branch, which also contains the unsupported-interface
change. Name, `status` and `reason_code` are compared per check, plus the
exit code. **TERBUKTI**

| Fixture | v0.5.0 | This change | Same? |
|---|---|---|---|
| Reference `CAMDXP2Q…YTNF` | 10 PASS, 1 FAIL (`donation_attack`), exit 1 | same, exit 1 | Yes |
| Demo `CAPH3KBZ…JBNQ` | 10 PASS, 1 FAIL, exit 1 | same, exit 1 | Yes |
| Vault A `CAWUBSRH…4VTA` | 10 PASS, 1 FAIL, exit 1 | same, exit 1 | Yes |
| Vault B `CAZBXMYP…P6HV` | 9 PASS, 2 FAIL (`donation_attack`, `rounding_direction`), exit 1 | same, exit 1 | Yes |
| Hardened `CCVC5VLA…JUVG` | 10 PASS, 1 FAIL, exit 1 | same, exit 1 | Yes |
| Blind `CCW5GTIF…HGV7` | 10 PASS, 1 FAIL, exit 1 | same, exit 1 | Yes |
| Positive Control `CAHMH3VS…G376` | 11 PASS, exit 0 | same, exit 0 | Yes |
| Reverting Max `CBMB3D7H…H5O4` | 6 PASS, 1 FAIL, 4 INCONCLUSIVE `unclassified_error`, exit 1 | same, exit 1 | Yes |

All 8 OpenZeppelin-named fixtures call `approve`/`allowance` exactly as
before, and `access_control_probing` passes on every one of them.

**Blind-token balances.** Before this regression, `alice` (the Blind asset's
mint admin) topped up the Blind token for:

- `bob`: +10,000,000 (tx `0609d120…1a80`);
- `erin`: +20,000,000 (tx `e0d3b608…325a`);
- `grace`: +100,000,000 (tx `35a83398…0814`).

| Balance | Before the top-up | After the top-up | After both Blind runs |
|---|---|---|---|
| `bob` | 0 | 10,000,000 | 0 |
| `erin` | 0 | 20,000,000 | 0 |
| `grace` | 110,119,099 | 210,119,099 | 110,166,739 |

`bob` and `erin` are back at 0 and need a top-up before the next Blind run.

## 2026-11-16 — Unsupported interface detected at the start of a run (Deliverable 2)

Branch `sow2/unsupported-interface`. Design: `docs/sow2/design-unsupported-interface.md`.
Decisions:

- option P: stop like a preflight;
- exit code 2;
- probe by name + argument names + types;
- add `raw_error`, leave `detail` as it is;
- "Remediation needed" is handled separately, not in this change.

| Tester request | What was done | Status |
|---|---|---|
| **Celengan #1**: report the FAIL / N/A results for missing functions as one "unsupported interface" result | A contract without the SEP-56 functions the conformance checks call now ends in preflight with `code: "unsupported_interface"` and exit code 2, instead of 7 FAIL and 4 NOT_APPLICABLE rows. Text output says `Unsupported interface: …`, Markdown says `Result: Unsupported interface, no checks were run`. Celengan after the change: exit 2, 16 of 16 functions missing (`docs/sow2/samples/celengan-unsupported-interface.*`). Before: 0 passed, 7 failed, 4 not applicable, exit 1 (Completion Report L16–L17). | TERBUKTI |
| **Celengan #2**: detect the interface at the start of a run | New `cli/src/interface.rs`. One read of the contract spec (`stellar contract info interface --output json`) runs in preflight, before any check. A call log of every `stellar` command on the Celengan and StellarBin runs shows 10 calls: `--version`, 7 × `keys address`, `contract info hash`, `contract info interface`. None of them is `invoke`, `deploy` or `upload`. A run now takes about 2 s instead of 31–36 s. | TERBUKTI |
| **StellarBin #1**: "Remediation needed" does not fit a vault that is not SEP-56; detect the interface at the start, e.g. "SEP-56 interface not detected (6 of 7 required functions missing)" | Detection at the start: done, as for Celengan #2. StellarBin after the change: exit 2. The message reads `… does not have the SEP-56 vault interface this tool checks. Missing (13 of the 16 functions the checks call): …`, followed by the two functions declared differently (`docs/sow2/samples/stellarbin-unsupported-interface.*`). The count is of functions (16), not of checks (7), because one check calls several functions. Such a run no longer produces a "Remediation needed" headline, since no check runs. **The "Remediation needed" wording itself is deliberately left for a separate change (decision 5).** | Detection: TERBUKTI. Wording: separate change |
| **StellarBin #2**: missing functions are treated inconsistently (security N/A, conformance FAIL); tell "function does not exist" apart from "exists but gives a wrong result" | A function that does not exist, or that is declared with other argument names or types, is now reported before any check as `missing_functions` / `mismatched_functions` in the preflight object (`mismatched_functions` gives `expected` and `found` signatures). FAIL is left for functions that exist and behave wrongly. StellarBin: 13 missing, plus `deposit(depositor: address, amount: i128)` and `withdraw(caller: address, shares: i128)` declared differently. | TERBUKTI |

Also in this change (decision 4, from the tester feedback list in
`COMPLETION_REPORT.md`, Notes item 7): a new optional `raw_error` field in
`--output json` rows.

- It holds the `stellar` error text the tool captured for that result.
- It is written only when there is one, so existing rows keep their exact
  shape.
- `detail` is unchanged on purpose. The status file and the web are
  unchanged.

Status: TERBUKTI in unit tests. No run on a real vault has produced a
`raw_error` row yet: BELUM.

### Regression: 8 Testnet fixtures, v0.5.0 vs this change

Both binaries were run one after the other with `--output json` on Testnet
on 2026-11-16. "Before" is the CLI at `3f8c7d2`, whose `cli/` is identical to
tag `v0.5.0` (`git diff v0.5.0 -- cli/` is empty). For every check the
comparison covers name, `status` and `reason_code`, plus the exit code.
`detail` is not compared, because it holds amounts that change from run to
run. **TERBUKTI**

| Fixture | Before (v0.5.0) | After (this change) | Same? |
|---|---|---|---|
| Reference `CAMDXP2Q…YTNF` | 10 PASS, 1 FAIL (`donation_attack`), exit 1 | 10 PASS, 1 FAIL (`donation_attack`), exit 1 | Yes |
| Demo `CAPH3KBZ…JBNQ` | 10 PASS, 1 FAIL (`donation_attack`), exit 1 | same, exit 1 | Yes |
| Vault A `CAWUBSRH…4VTA` | 10 PASS, 1 FAIL (`donation_attack`), exit 1 | same, exit 1 | Yes |
| Vault B `CAZBXMYP…P6HV` | 9 PASS, 2 FAIL (`donation_attack`, `rounding_direction`), exit 1 | same, exit 1 | Yes |
| Hardened `CCVC5VLA…JUVG` | 10 PASS, 1 FAIL (`donation_attack`), exit 1 | same, exit 1 | Yes |
| Blind `CCW5GTIF…HGV7` (after topping up its test token, see below) | 10 PASS, 1 FAIL (`donation_attack`), exit 1 | same, exit 1 | Yes |
| Positive Control `CAHMH3VS…G376` | 11 PASS, exit 0 | 11 PASS, exit 0 | Yes |
| Reverting Max `CBMB3D7H…H5O4` | 6 PASS, 1 FAIL (`donation_attack`), 4 INCONCLUSIVE `unclassified_error` (`deposit`, `mint`, `withdraw`, `redeem`), exit 1 | same, exit 1 | Yes |

All 8 match `CLAUDE.md` and `VAULT_CHECKS.md`. All 8 also pass the new probe,
so none of them stops at `unsupported_interface`.

**Blind Vault and its test-token balance.**

The first Blind pair did **not** match, because the test accounts ran out of
the Blind test token (`CCNIPWVK…6SSG`), not because of the code:

- Before (v0.5.0): 9 PASS, 1 FAIL, 1 INCONCLUSIVE, exit 1.
- After (this change): 9 PASS, 2 INCONCLUSIVE, exit 3.

What happened:

- `erin` held 0 tokens. `access_control_probing` was INCONCLUSIVE in
  **both** runs, with `Error(Contract, #100)` on `deposit`.
- `grace` held 50,071,459 tokens after the v0.5.0 run. The donation needs
  100,000,001, so `donation_attack` in the second run was INCONCLUSIVE, with
  `Error(Contract, #100)` on `transfer`.
- In `stellar-tokens` 0.7.2, `#100` is `InsufficientBalance`.

Fix:

1. The token admin was read from the asset's instance storage. It is
   `alice`, whose key is on this machine.
2. `alice` minted:
   - 160,000,000 to `grace` (tx `fa851c56…a486`);
   - 20,000,000 to `erin` (tx `be549c64…be81`);
   - 5,000,000 to `bob` (tx `9f2800cd…2a9f`).
3. Blind was run again, one binary after the other.

Balances before each re-run:

| Balance | Before the v0.5.0 run | Before the new run | After both runs |
|---|---|---|---|
| `grace` | 210,071,459 | 160,095,279 | 110,119,099 |
| `bob` | 10,000,000 | 5,000,000 | 0 |
| `erin` | 20,000,000 | 10,000,000 | 0 |

Both re-runs gave identical results: 10 PASS, 1 FAIL, exit 1. **TERBUKTI**

One full Blind run uses:

- about 49,976,180 tokens from `grace`;
- all 5,000,000 of `bob`'s;
- all 10,000,000 of `erin`'s.

So `bob` and `erin` are now at 0 and need a top-up before the next Blind run.

### Finding (not fixed here; for the D2 custom-token vault item)

On a custom-token vault, a test account that holds too little of the token
gives `INCONCLUSIVE` with `reason_code: "unclassified_error"`, not
`insufficient_token_balance`. **TERBUKTI**

It was seen on Blind Vault with `Error(Contract, #100)`:

- on `access_control_probing`, account `erin`, call `deposit`;
- on `donation_attack`, account `grace`, call `transfer`.

The likely cause is in `classify_error_text` (`cli/src/rpc.rs`). It maps `#100`
to `InsufficientTokenBalance` only when the text also shows the failed
cross-contract `transfer` (`["contract call failed", transfer, …]`). Here the
captured text was the single line
`transaction simulation failed: HostError: Error(Contract, #100)`, without the
event log. **BELUM** (cause inferred from the code, not traced).

The status is right (no verdict about the vault). Only the reason code is
not, as the web docs already note for `donation_attack`
(`web/src/docs/pages/custom-token.ts`).

### Unchanged on purpose

- Exit codes 0/1/3 and the JSON array for every vault that passes the probe.
- `query_asset`, `decimals` and the constructor, used only by the security
  checks, are not probed. Those checks still give NOT_APPLICABLE without them.
- `server/`, `render.yaml` and `web/`: no change.
  - Server: an object on stdout becomes `status: 'error'` with
    `problem` + `fix`, from `server/index.js`, the branch for a non-array
    result.
  - Web: `getJob` turns the 502 into `{status: 'error', error}`, and
    `VerificationReport` shows it as the run's message.

  Read in the code: TERBUKTI. A local server and web run with the new CLI:
  BELUM.
