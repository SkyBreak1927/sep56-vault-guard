# Release notes: backend error handling (SOW 2, Deliverable 3)

Branch `sow2/backend-errors`, base `dev-sow2` at `f6e0c4a`. On `main`,
released in [v0.6.0](https://github.com/SkyBreak1927/sep56-vault-guard/releases/tag/v0.6.0) and deployed since 1 Jan 2027. Each claim is marked **TERBUKTI** (run or read in this repository)
or **BELUM**.

Goal from `commitments.md`: an RPC failure, a timeout or a rate limit is not
reported as a finding about the vault.

## For web clients: what `GET /api/check/:jobId` returns

Compatible with every earlier client. A job that ended without results still
has `status: "error"` and the same `error` text as before (problem and fix of
the CLI's preflight object, `Check timed out.`, `Failed to start check
process.`, or the CLI's stderr). What is new is the HTTP status and three
fields. The web app of 21 Dec 2026 read only `status`, `error` and `checks`
while polling, so it worked unchanged (TERBUKTI, `web/src/services/api.ts` and
its tests).

| Outcome | HTTP | `error_kind` | `retryable` | Other fields |
|---|---|---|---|---|
| Not a vault the checks can run on: CLI preflight `unsupported_interface`, `vault_not_a_contract`, `vault_address_malformed` | 200 | `vault_not_supported` | `false` | `preflight {code, problem, fix, missing_functions?}` |
| Testnet RPC unreachable, silent or answering 429 during preflight: CLI preflight `rpc_unavailable` | 503 | `network_unavailable` | `true` | |
| Checker not set up: `network_mismatch`, `stellar_not_found`, `stellar_version_*`, `identities_missing`, `command_log_unwritable`, any other preflight code, or the CLI could not be started | 500 | `checker_unavailable` | `false` | |
| The whole run passed `CHECK_TIMEOUT_MS` (default 280 s) and was stopped | 504 | `timeout` | `true` | `checks`: what the status file held when it was stopped |
| The CLI ended without output the server can read | 500 | `bad_output` | `false` | `error` is the stderr, cut at 2,000 characters |
| Run finished | 200 | (none) | (none) | `notice {network_inconclusive: n}` when n > 0 rows are INCONCLUSIVE with `network_error`, `rpc_timeout` or `rpc_rate_limited` |

Before this change every one of the error rows was HTTP 502 and the run that
finished had no `notice`. `POST /api/check` is unchanged (202, 400, 429 for a
second job from the same address or more than 5 requests a minute, 503 when
the queue is full).

### Added on 23 Dec 2026 (`sow2/web-mainnet`)

`POST /api/check` also takes `network` (`testnet` by default, or `mainnet`) and,
for Mainnet, optional `depositor` and `holder`. The 202 answer carries
`network`. New answers:

| Outcome | HTTP | `error_kind` | `retryable` |
|---|---|---|---|
| Mainnet asked for, `AEGIS_MAINNET_RPC_URL` not set | 503 | `mainnet_unavailable` | `false` |
| An input that looks like a secret key or recovery phrase | 400 | `secret_refused` | |
| An address with a wrong checksum or of the wrong kind, another network, an account on Testnet, a body that is not JSON | 400 | | |

Before, an address with a wrong checksum got a job that ended
`vault_not_supported`. TERBUKTI (server tests).

## CLI changes behind it

| Change | Status |
|---|---|
| Every `stellar` command is stopped after `AEGIS_COMMAND_TIMEOUT_SECS` seconds (default 60; an empty, zero or non-number value means 60). The process is killed. | TERBUKTI (unit test; process test with an RPC that never answers: the run ended in under 30 s with the limit at 2 s) |
| A stopped command is never run again, not even as the simulation that diagnoses a silent failure. A check whose call was stopped is INCONCLUSIVE `rpc_timeout`; its detail says a transaction may still have reached the network. | TERBUKTI (unit tests) |
| Three calls the security checks expect the vault to reject (`deposit` of `i128::MAX`, the unauthorized and the over-allowance `withdraw`) count a stopped call as `rpc_timeout`, not as a rejection. Before, any error there counted as a rejection; with no time limit a hang could not happen. | TERBUKTI (unit test); not seen on Testnet (BELUM) |
| `rpc_rate_limited` (INCONCLUSIVE) when `stellar` prints ``Request rejected `429` ``. The text is the real output of Stellar CLI 28.0.0 against a local server that answered HTTP 429, for `network info`, `contract info hash` and `contract invoke --send=no`. | TERBUKTI for that text. A real RPC provider's rate limit was not produced (BELUM) |
| `rpc_timeout` also when `stellar` prints `error: Request timeout` (its own limit, about 60 s, seen against a local server that never answered). | TERBUKTI for that text |
| Preflight code `rpc_unavailable` (exit 2) when `network info` fails or the contract lookup fails because of the network, a timeout or a 429. Before, those cases were `vault_not_a_contract` with the sentence "The testnet RPC could not be reached". On Mainnet the same code replaces `vault_not_a_contract` for an unreachable endpoint. | TERBUKTI (unit and process tests) |
| Statuses, reason codes and exit codes of every other case are unchanged. | TERBUKTI (regression, below) |

With `--quiet`, which the checker always passes, `stellar` prints nothing for
an RPC error. The text above is only seen when a silent failure is repeated
without `--quiet` (as a simulation, for `invoke` and `info`). A silent
`network info` in preflight is always `rpc_unavailable`.

## Configuration

`render.yaml` now lists exactly the values of the Render dashboard (read by
Pandebu on 21 Dec 2026): `ALLOWED_ORIGINS` only. `CHECK_TIMEOUT_MS` was
removed from the file, because the dashboard does not set it and the code
default is the same 280 s. Nothing was changed on Render.

## Tests and verification

All TERBUKTI on 21 Dec 2026; details and every e2e step in `changelog.md`,
21 Dec 2026, "Backend error handling".

- Rust: 202 tests (192 unit, 10 process). Server: 13 (`npm test` in
  `server/`, Node's `node:test` with a fake CLI given through
  `CLI_BINARY_PATH`; on Windows a `.cmd` wrapper). Web: 110.
- Regression of the 9 Testnet fixtures against `f6e0c4a`: identical.
- Local e2e with the real CLI: Reference Vault complete (10 PASS, 1 FAIL);
  Celengan 200 `vault_not_supported`; a second request from the same address
  429; `CHECK_TIMEOUT_MS=5000` 504 (no `checks`, still in preflight) and
  `25000` 504 with partial `checks`. With the fake CLI: RPC down 503, rate
  limit inside a run 200 with `notice`. `/health` 200.

## Not done (BELUM)

- A real rate limit from a Testnet RPC provider.
- The web app does not show `notice` yet; it only passes it on (`api.ts`). Since
  `sow2/web-summary` (22 Dec 2026) it shows `error_kind`, `retryable` and
  `preflight`, and a response can also carry `summary`, the vault summary read
  before the checks. The docs pages of the web app
  (`web/src/docs/pages/output.ts`, `preflight.ts`) do not list
  `rpc_timeout`, `rpc_rate_limited` and `rpc_unavailable` yet.
- The Horizon reads (`fetch_current_ledger_sequence`, the balance read in
  preflight) have no time limit of their own.
- An HTTP 503 from the RPC (``Request rejected `503` ``) is not classified and
  stays `unclassified_error`.
- An RPC failure, a timeout or a rate limit seen on the live backend.

Done since: deployed on Render on 1 Jan 2027, `cli_version` 0.6.0 at `f147125`,
with one complete Testnet run and one complete Mainnet run. TERBUKTI, see
[`evidence/release-0.6.0/`](evidence/release-0.6.0/README.md).
