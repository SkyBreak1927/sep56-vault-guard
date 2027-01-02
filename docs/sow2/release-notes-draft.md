# Release notes 0.6.0 (working version with proofs)

**Released on 1 Jan 2027: [v0.6.0](https://github.com/SkyBreak1927/sep56-vault-guard/releases/tag/v0.6.0).** The text of the release page is
[`release-notes-0.6.0.md`](release-notes-0.6.0.md). This longer version describes the
same changes after v0.5.0 and is kept for its marks. Each item
is marked **TERBUKTI** (run or tested) or **BELUM** (not shown yet); details are
in [`changelog.md`](changelog.md).

The tool checks 7 core SEP-56 functions and four basic security risks.

## Read this first

**A Testnet run of v0.5.0 can be sent to another network.** `STELLAR_RPC_URL`
together with `STELLAR_NETWORK_PASSPHRASE`, or a local Stellar CLI network entry
named `testnet` that points elsewhere, replaces the network the tool asks for.
There is no record that this happened to anyone. This version removes the
`STELLAR_*` variables from every `stellar` process and stops with
`network_mismatch` when `testnet` is not Testnet. TERBUKTI (process tests). See
[SECURITY.md](../../SECURITY.md#fixed-after-v050-a-testnet-run-could-be-sent-to-another-network).

## New

- **Mainnet read-only mode**, `--network mainnet`. Nothing is signed for or sent
  to Mainnet. Three checks read the vault, four simulate the call, and the four
  security checks run on a Testnet copy of the vault's code.
  TERBUKTI in automated tests, and in a finished run on the project's Mainnet demo
  vault ([evidence](evidence/mainnet-demo/README.md)). BELUM: a Mainnet vault of
  another team.
- **`--read-only` on Testnet**: the same mode, with the target only read and
  simulated. TERBUKTI (9 fixtures, no change of `total_assets` or `total_supply`).
- **Vault summary** at the start of the text and Markdown reports, and in
  `--summary-file`. TERBUKTI on Testnet and on the Mainnet demo vault.
- **`--command-log`**: every `stellar` command of a run, one JSON line each,
  with RPC URLs shortened. TERBUKTI.
- **Web app**: a Mainnet option with a read-only notice, the vault summary, and a
  message for each kind of run error. An input that looks like a secret key is
  refused. TERBUKTI on the live site since 1 Jan 2027
  ([evidence](evidence/release-0.6.0/README.md)); BELUM there: the error messages and
  the refusal, which are shown by tests.
- **Backend queue per network**: a Mainnet run does not wait for a Testnet run. Each
  network has one run at a time and up to five waiting jobs (before: five in total).
  One address still has one active job, over both networks. TERBUKTI (server tests; a
  Testnet run and a mocked Mainnet run at the same time, locally); BELUM on Render.

## Changed results

- A contract without the SEP-56 functions the checks call stops before any check
  with `unsupported_interface`, exit code 2. In v0.5.0 it gave FAIL rows and exit
  code 1. TERBUKTI.
- `access_control_probing` uses the parameter names the vault declares for
  `approve` and `allowance`, so a vault with the SEP-41 names is now checked
  instead of INCONCLUSIVE. Types that do not fit give NOT_APPLICABLE
  `token_interface_mismatch`. TERBUKTI.
- A constructor other than `(name, symbol, asset, decimals_offset)` gives
  INCONCLUSIVE `constructor_mismatch` before anything is deployed, with both
  argument lists. TERBUKTI.
- A test account with too little of a custom token gives
  `insufficient_token_balance` with the amounts, instead of `unclassified_error`.
  TERBUKTI.
- A `stellar` command that does not answer is stopped after 60 seconds
  (`AEGIS_COMMAND_TIMEOUT_SECS`) and gives `rpc_timeout`; HTTP 429 gives
  `rpc_rate_limited`. TERBUKTI (tests with a local server); BELUM for a real
  provider's limit.
- A call that only reads and fails without an error text is tried once more. If it
  fails again the check is INCONCLUSIVE `read_failed` (before:
  `unclassified_error`). A transaction is never sent twice. TERBUKTI (unit tests);
  BELUM seen in a real run.

On the 9 Testnet fixtures there are two intended differences from v0.5.0, besides
the new fields. TERBUKTI, see [`regression-v050.md`](regression-v050.md):

- the SEP-41 Names Vault now passes `access_control_probing` (exit code 3 → 0);
- the text of `detail` was reworded on 3 to 5 rows per fixture (wording pass, #64).
  Example: "VULNERABLE to donation/inflation attack" is now "Finding in the donation
  scenario". `status`, `reason_code` and the exit codes did not change with it. All
  replacements are in
  [`scripts/text-maps/wording-pass.json`](../../scripts/text-maps/wording-pass.json).
  A program that searches `detail` for the old words has to be adapted; use `status`
  and `reason.code` instead.

## Fixed in the backend

- After a wait or run of more than 10 minutes an address could get HTTP 429 for every
  new check until the server restarted, and 404 for its job. TERBUKTI (a test that
  fails on the old code and passes now).
- A run that never reports back is now ended as `timeout`. Before, its job stayed
  `processing` until it was removed. BELUM: read in the code, no test of its own.

## Report format

- JSON rows gain `mode`, `spec`, `runs_on`, and on rows that are not PASS
  `reason {code, message}` and sometimes `raw_error`. No field was removed, and
  the exit codes keep their meaning.
- Markdown tables gain the columns `Mode`, `Spec` and `Runs on`, a
  `## Vault summary` and a `## Reasons` section. A script that reads the table by
  column position has to be adapted.

## Behaviour to know when upgrading

- `STELLAR_RPC_URL` and the other `STELLAR_*` network variables no longer reach a
  run. To use a private Testnet RPC, set it in a local Stellar CLI network entry
  named `testnet` that has the Testnet passphrase.
- The backend answers with other HTTP codes than before, and takes `network`,
  `depositor` and `holder`: see
  [`release-notes-backend.md`](release-notes-backend.md). Mainnet runs need
  `AEGIS_MAINNET_RPC_URL` on the server.
- `render.yaml` names `plan: starter` (0.5 CPU / 512 MB), as in the dashboard; before,
  `plan: free`.

## Limits

- A simulation does not check signatures, and writes nothing.
- A Testnet copy has the code of the Mainnet vault, not its state, its asset or
  its history.
- Events are not checked in any mode.
- `donation_attack` tries one donation size.
- A PASS describes the scenario that was run. It does not say that a vault is safe.

## Before the release

Done on 1 Jan 2027: merge into `main` (#101), tag, the three binaries, the release,
`AEGIS_MAINNET_RPC_URL` on the backend, then backend and web app live. Record:
[`handoff.md`](handoff.md), section 12.

Still open:

- The macOS binary on Testnet. The Linux binary was run in CI only.
- A read-only run on an outside builder's vault. The run on the Mainnet demo vault is done.
