# SOW 2 evidence list

One row per commitment in [`commitments.md`](../commitments.md), as of 1 Jan
2027. **ADA** = the evidence exists in this repository (or at the named place) and
was produced by a run, a test or a reading that is named there. **BELUM** = it does
not exist yet. The code and documents named here are on `main` since 1 Jan 2027 (#101,
`f147125`) and in release [v0.6.0](https://github.com/SkyBreak1927/sep56-vault-guard/releases/tag/v0.6.0).

## Deliverable 1: Mainnet read-only mode (CLI)

| Commitment | Status | Evidence, or what is missing |
|---|---|---|
| Every Mainnet call is a read or a simulation with `--send=no`; nothing signed or sent; no flag enables a state-changing call | ADA | Tests listed in [`coverage-matrix.md`](../coverage-matrix.md), "What read-only means" |
| Automated test that the Mainnet path never signs or submits | ADA | `mainnet_read_only_checks_never_sign_or_submit` (`cli/src/main.rs`), `mainnet_path_never_signs_or_submits_a_transaction` (`cli/src/preflight.rs`) |
| RPC URL and passphrase are settings, no built-in endpoint | ADA | `--rpc-url`, `AEGIS_MAINNET_RPC_URL`, `--network-passphrase`; `cli/tests/mainnet_cli.rs` |
| Vault summary from read functions | ADA | Testnet: [`changelog.md`](../changelog.md), 21 Dec 2026. Mainnet: [`mainnet-demo/`](mainnet-demo/README.md), section 3 |
| Coverage matrix of the 11 checks | ADA | [`coverage-matrix.md`](../coverage-matrix.md) |
| Fixtures give the same results as v0.5.0 | ADA | [`regression-v050.md`](../regression-v050.md), files in [`regress-v050/`](regress-v050/). Two intended differences: SEP-41 names, and the approved text changes |
| Simulated and real results on the 6 reference vaults | ADA | [`sim-vs-real-testnet.md`](../sim-vs-real-testnet.md): 24 of 24 equal |
| Simulated `deposit`, `mint`, `withdraw`, `redeem` | ADA | `--read-only` on 9 Testnet fixtures, [`changelog.md`](../changelog.md), 21 Dec 2026. On the Mainnet demo vault: [`mainnet-demo/`](mainnet-demo/README.md) |
| Security checks on a Testnet copy of the Mainnet Wasm | ADA | The whole path from the Mainnet demo vault: [`mainnet-demo/`](mainnet-demo/README.md). An upload of new code: [`copy-upload-cost.md`](../copy-upload-cost.md) |
| Full read-only run on the Mainnet demo vault, with its summary | ADA | [`mainnet-demo/`](mainnet-demo/README.md): 10 PASS, 1 FAIL (`donation_attack`), exit code 1, 31 Dec 2026 |
| Account history that shows no transaction during the run | ADA | [`mainnet-demo/`](mainnet-demo/README.md), section 4; 34 of 34 Mainnet `invoke` with `--send=no` |
| Recording of a run on that vault | BELUM | Place for the link: [`mainnet-demo/`](mainnet-demo/README.md), section 7 |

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
| Mainnet option with a read-only notice in the web UI | ADA | #85, #90. Live: [`release-0.6.0/`](release-0.6.0/README.md), section 3 |
| The hosted backend holds no Mainnet secret key | ADA in the code | `server/` tests; [`SECURITY.md`](../../../SECURITY.md). It takes public addresses only. The live backend runs this code (`f147125`) |
| RPC errors, timeouts and rate limits are not reported as vault failures; release notes | ADA | [`release-notes-backend.md`](../release-notes-backend.md); `server/` tests. Deployed 1 Jan 2027: [`release-0.6.0/`](release-0.6.0/README.md), section 2. Such a failure on the live backend, and the rate limit of a real provider: BELUM |
| Vault summary in the web UI | ADA | #80. Live, for Testnet and Mainnet: [`release-0.6.0/`](release-0.6.0/README.md), section 3 |
| Public coverage matrix | ADA | [`coverage-matrix.md`](https://github.com/SkyBreak1927/sep56-vault-guard/blob/main/docs/sow2/coverage-matrix.md) on `main`, and the live page https://aegisvault.site/docs/coverage (#89) |
| README and SECURITY.md updated | ADA | #86, #100. On `main`: [`README.md`](https://github.com/SkyBreak1927/sep56-vault-guard/blob/main/README.md), [`SECURITY.md`](https://github.com/SkyBreak1927/sep56-vault-guard/blob/main/SECURITY.md) |
| Read-only run on a custom-token vault | ADA on Testnet | Blind Vault with `--read-only`, [`changelog.md`](../changelog.md), 21 Dec 2026: 9 PASS, 1 FAIL, 1 INCONCLUSIVE (short balance). On Mainnet: BELUM |
| Mainnet demo vault owned by the project, with its address | ADA | `CA43MY6NHRSBVIDGXA3SAHJB5AZXVE5WUT5LAFTIIFEXZDAAGRD4QLUB`, deployed by Pandebu on 31 Dec 2026; for the demo only, not for public deposits. [`mainnet-demo/`](mainnet-demo/README.md) |
| Read-only run on an outside builder's Mainnet vault, with the owner's agreement | BELUM | No vault or owner yet |
| Demo video of a read-only Mainnet run | BELUM | The vault is there; the video is not |
| Live web UI with the Mainnet option | ADA | https://aegisvault.site since 1 Jan 2027. A Mainnet run through the page: [`release-0.6.0/`](release-0.6.0/README.md), section 3 |
| Release with the new CLI | ADA | [v0.6.0](https://github.com/SkyBreak1927/sep56-vault-guard/releases/tag/v0.6.0), 1 Jan 2027. Checksums and a run of the Windows binary: [`release-0.6.0/`](release-0.6.0/README.md), section 1 |
| Completion Report | BELUM | Not submitted. Draft: [`completion-report-draft.md`](../completion-report-draft.md) |
