# SOW 2 commitments (approved version)

Source: "Aegis Vault - Instawards SOW 2 Revised" (accepted). This file lists what was promised and is the reference for every SOW 2 task. Results stay marked TERBUKTI or BELUM elsewhere.

## Goal
Within 30 days, Aegis Vault checks a deployed SEP-56 vault on Stellar Mainnet in a read-only mode that sends no transaction, through the CLI and the hosted web UI. A coverage matrix states which of the 11 checks run in this mode and which stay Testnet-only. The mode is verified on a Mainnet demo vault deployed by the project and on at least one SEP-56 vault deployed on Mainnet by an outside builder (with the owner's agreement). Simulated results are compared with real Testnet runs.

## Deliverable 1: Mainnet read-only mode (CLI)
- --network mainnet only in a read-only mode: every call simulated with --send=no; nothing signed or sent; the hosted service stores no Mainnet secret key; no flag enables state-changing calls on Mainnet.
- Mainnet has no built-in RPC endpoint: RPC URL and network passphrase are settings.
- Each report opens with a vault summary (underlying asset, decimals, total assets, share price) built only from read functions.
- Committed: read functions (total_assets, convert_to_shares, convert_to_assets, max_*).
- Target, reported openly in either outcome: deposit and mint simulated; withdraw and redeem simulated as an existing shareholder; the 4 security checks on a Testnet copy of the Mainnet WASM.
- Testnet behaviour and exit codes (0, 1, 2, 3) unchanged.
- Success targets: a full read-only run against the Mainnet demo vault with its vault summary; evidence that the run submitted no transaction; existing Testnet fixtures return the same results as v0.5.0; a comparison of simulated results against real Testnet transaction results on the 6 reference vaults; an automated test showing the Mainnet code path never signs or submits a transaction.

## Deliverable 2: Report clarity and check reliability
Status: done, on main and released in v0.6.0 (1 Jan 2027).
- Unsupported interface detected at the start of a run and reported as such; structured reason field (JSON and Markdown) with the raw error text in a separate field; each row labelled with its mode and SEP-56 draft version; approve and allowance called with the parameter names from the contract spec (the SOW says "positionally"; Stellar CLI v28 has no positional arguments); constructor parameter names documented; at least one custom-token vault recorded per check (ran, or could not run because the simulation needs a token balance); a wording pass.
- Success targets: unsupported-interface case reproduced on the two negative-test contracts; the approve/allowance fix shown on a fixture with SEP-41 parameter names; one custom-token vault run in the coverage matrix, whatever the outcome; a changelog of each tester request and what was done.

## Deliverable 3: Web UI, Mainnet demo vault, documentation
- Mainnet option in the web UI with a visible read-only notice; the hosted backend holds no Mainnet secret keys.
- Backend handling of RPC errors, timeouts and rate limits hardened, so an RPC failure is not reported as a vault failure; release notes for it.
- Mainnet demo vault owned by the project (deployed by Pandebu, outside Claude Code).
- Vault summary shown in the web UI.
- Public coverage matrix: per check, read-only on Mainnet or Testnet only.
- Read-only checks on at least one SEP-56 vault deployed on Mainnet by an outside builder (with the owner's agreement) and on one custom-token vault.
- README and SECURITY.md updated; a short demo video of a read-only Mainnet run; the Completion Report.

## Evidence the SOW lists
- D1: recording of a read-only run against the Mainnet demo vault, with the public address of the account used showing no transaction submitted during the run; coverage matrix of the 11 checks; regression output on the Testnet fixtures; simulated vs real comparison on the 6 reference vaults; the automated no-transaction test.
- D2: before and after reports for the unsupported-interface case; JSON and Markdown reports with the structured reason; the custom-token vault result; a changelog mapping each tester request to what was done or deferred.
- D3: live web UI with the Mainnet option; demo vault address and the outside builder's vault address with their read-only reports; release notes for the backend error handling; demo video; Completion Report.

## Out of scope
State-changing checks on any Mainnet vault; holding funds or storing Mainnet secret keys in the hosted service; formal security assurance or third-party review; event checks and multi-size donation tests (stay documented limits); deep WASM analysis; CI service, hosted runner, paid support; networks other than Testnet and Mainnet; marketing, user recruitment, surveys and usability testing (team-run, unfunded).

## Team-run and unfunded (Customer Development Plan)
A survey with at least 10 responses from new projects that ran the tool; usability testing with about 3-5 testers; 10 new projects running the tool in Mainnet read-only mode on SEP-56 vaults deployed on Mainnet, at least one on a vault the user built; one developer interview. A project counts after it runs the tool in Mainnet read-only mode and completes the survey. The 5 earlier projects are optional and not counted. Targets are planned participation.
