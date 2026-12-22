# SOW 2 evidence list

One row per commitment in [`commitments.md`](../commitments.md), as of 23 Dec
2026. **ADA** = the evidence exists in this repository (or at the named place) and
was produced by a run, a test or a reading that is named there. **BELUM** = it does
not exist yet. Nothing here is on `main` or in a release.

## Deliverable 1: Mainnet read-only mode (CLI)

| Commitment | Status | Evidence, or what is missing |
|---|---|---|
| Every Mainnet call is a read or a simulation with `--send=no`; nothing signed or sent; no flag enables a state-changing call | ADA | Tests listed in [`coverage-matrix.md`](../coverage-matrix.md), "What read-only means" |
| Automated test that the Mainnet path never signs or submits | ADA | `mainnet_read_only_checks_never_sign_or_submit` (`cli/src/main.rs`), `mainnet_path_never_signs_or_submits_a_transaction` (`cli/src/preflight.rs`) |
| RPC URL and passphrase are settings, no built-in endpoint | ADA | `--rpc-url`, `AEGIS_MAINNET_RPC_URL`, `--network-passphrase`; `cli/tests/mainnet_cli.rs` |
| Vault summary from read functions | ADA on Testnet | [`changelog.md`](../changelog.md), 21 Dec 2026. On Mainnet: BELUM |
| Coverage matrix of the 11 checks | ADA | [`coverage-matrix.md`](../coverage-matrix.md) |
| Fixtures give the same results as v0.5.0 | ADA | [`regression-v050.md`](../regression-v050.md), files in [`regress-v050/`](regress-v050/). Two intended differences: SEP-41 names, and the approved text changes |
| Simulated and real results on the 6 reference vaults | ADA | [`sim-vs-real-testnet.md`](../sim-vs-real-testnet.md): 24 of 24 equal |
| Simulated `deposit`, `mint`, `withdraw`, `redeem` | ADA on Testnet | `--read-only` on 9 fixtures, [`changelog.md`](../changelog.md), 21 Dec 2026. On a Mainnet vault: BELUM |
| Security checks on a Testnet copy of the Mainnet Wasm | ADA in parts | [`copy-upload-cost.md`](../copy-upload-cost.md), [`changelog.md`](../changelog.md), 22 and 23 Dec 2026. The whole path from a Mainnet vault: BELUM |
| Full read-only run on the Mainnet demo vault, with its summary | BELUM | Needs the demo vault. Steps: [`demo-vault-mainnet-runbook.md`](../demo-vault-mainnet-runbook.md) |
| Recording of that run, and the account history that shows no transaction | BELUM | As above |

## Deliverable 2: report clarity and check reliability

| Commitment | Status | Evidence, or what is missing |
|---|---|---|
| Unsupported interface found at the start, on the two negative-test contracts, before and after | ADA | [`d2/`](d2/README.md), section 1. The "before" reports are the builders' own and are linked, not stored here |
| Structured reason, raw error in its own field, JSON and Markdown | ADA | [`regress-v050/`](regress-v050/) (JSON), [`samples/`](../samples/) (Markdown) |
| Mode and SEP-56 draft version on each row | ADA | [`d2/`](d2/README.md), section 2 |
| `approve` and `allowance` with the names of the contract spec, on a fixture with SEP-41 names | ADA | [`d2/`](d2/README.md), section 3 |
| Constructor parameter names documented | ADA | [`d2/`](d2/README.md), section 4 |
| One custom-token vault, per check | ADA | [`custom-token-results.md`](../custom-token-results.md); [`d2/`](d2/README.md), section 5 |
| Wording pass | ADA | [`design-wording.md`](../design-wording.md), `scripts/text-maps/wording-pass.json` |
| Changelog of each tester request | ADA | [`changelog.md`](../changelog.md) |

## Deliverable 3: web UI, demo vault, documentation

| Commitment | Status | Evidence, or what is missing |
|---|---|---|
| Mainnet option with a read-only notice in the web UI | ADA on `dev-sow2` | #85, #90; seen in a local browser. On the live site: BELUM |
| The hosted backend holds no Mainnet secret key | ADA in the code | `server/` tests; [`SECURITY.md`](../../../SECURITY.md). It takes public addresses only |
| RPC errors, timeouts and rate limits are not reported as vault failures; release notes | ADA | [`release-notes-backend.md`](../release-notes-backend.md). Deployed: BELUM |
| Vault summary in the web UI | ADA on `dev-sow2` | #80. On the live site: BELUM |
| Public coverage matrix | ADA on `dev-sow2` | [`coverage-matrix.md`](../coverage-matrix.md) and the page `/docs/coverage` (#89). On `main`: BELUM |
| README and SECURITY.md updated | ADA on `dev-sow2` | #86. On `main`: BELUM |
| Read-only run on a custom-token vault | ADA on Testnet | Blind Vault with `--read-only`, [`changelog.md`](../changelog.md), 21 Dec 2026: 9 PASS, 1 FAIL, 1 INCONCLUSIVE (short balance). On Mainnet: BELUM |
| Mainnet demo vault owned by the project, with its address | BELUM | To be deployed by Pandebu |
| Read-only run on an outside builder's Mainnet vault, with the owner's agreement | BELUM | No vault or owner yet |
| Demo video of a read-only Mainnet run | BELUM | Needs the demo vault |
| Live web UI with the Mainnet option | BELUM | Needs `dev-sow2` on `main`, and `AEGIS_MAINNET_RPC_URL` on the backend |
| Release with the new CLI | BELUM | No tag; draft text in [`release-notes-draft.md`](../release-notes-draft.md) |
| Completion Report | BELUM | Not submitted. Draft: [`completion-report-draft.md`](../completion-report-draft.md) |
