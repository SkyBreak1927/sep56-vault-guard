# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Aegis Vault: a Rust CLI (`sep56-vault-guard`) that runs 11 checks (7 conformance + 4 security) against a SEP-56 tokenized vault contract on Stellar **testnet**, plus a Node backend that runs the CLI for a Next.js web UI. Some internal docs (`.claude/skills/aegis-vault-design/`) are in Indonesian.

## Commands

Rust (repo root, Cargo workspace):

```bash
cargo build --release -p sep56-vault-guard   # always pass -p; plain `cargo build` also builds the 5 contracts in contracts/
cargo test -p sep56-vault-guard              # unit tests + process tests in cli/tests/ (no testnet; process tests need `stellar` on PATH)
./target/release/sep56-vault-guard --vault <CONTRACT_ID> --output text|json [--status-file <path>] [--command-log <path>]
```

Mainnet (read-only, `--network mainnet`): nothing is signed for or sent to Mainnet. When preflight passes, the run reads the vault summary and then runs the checks in the read-only mode, with the normal exit codes (0/1/2/3):
- `total_assets`, `convert_to_shares`, `convert_to_assets`: reads of the target.
- `deposit`, `mint`, `withdraw`, `redeem`: simulated with `--send=no` (`runs_on: simulation`). Kept: the result equals `preview_*`, and `max_*` is not smaller. Dropped: the `total_assets`/`total_supply` changes.
- The 4 security checks run on a **Testnet** copy of the vault's Wasm (`mainnet_copy.rs`), with Testnet XLM as the asset. They need the Testnet identities; not ready → INCONCLUSIVE `testnet_not_ready` on those 4 rows only. A copy that cannot be made → INCONCLUSIVE `copy_not_reproducible`. `--skip-security-copy` (Mainnet only) → NOT_APPLICABLE `skipped_by_user`.
- `--depositor <G…>` (holds the underlying asset) and `--holder <G…>` (holds shares): the sources of the simulated calls. Optional; without them the two checks that need each are INCONCLUSIVE `missing_input`. A local identity's address → `mainnet_address_refused`.

`--read-only` gives the same mode on Testnet: the target is only read and simulated, and the 4 security checks still run on a temporary copy. There `--depositor`/`--holder` default to the address of `alice`; without `--read-only` they are refused.

Mainnet flags, all refused (usage error, exit 2) without `--network mainnet`, and `--vault` must be given explicitly:
- `--rpc-url <URL>`, falling back to env `AEGIS_MAINNET_RPC_URL`; neither → `mainnet_rpc_missing`.
- `--network-passphrase`: accepted only if it is the Mainnet passphrase.
- `--source-address <G…>`: required; the public key simulations are made from. A local identity's address → `mainnet_address_refused`.

`--summary-file <path>` (either network) writes the vault summary (`summary.rs`) as one JSON object, only when it was read: on Testnet after preflight and before the checks, on Mainnet only when preflight passed. The summary also opens the Markdown report (`## Vault summary`) and the text output; `--output json` is unchanged.

`--compare-simulation --compare-file <path>` (hidden, normal Testnet run only; refused with exit 2 for `--read-only` and Mainnet): `compare.rs` simulates each `deposit`/`mint`/`withdraw`/`redeem` on the target right before the real transaction and appends one JSON line with both results. It changes no status, reason or exit code; without it no extra call is made. `scripts/sim-vs-real-testnet.sh` runs it on the 6 reference vaults.

`--command-log <path>` (either network) appends every `stellar` command of the run as one JSON line (args with URLs redacted, gate verdict, env vars removed).

The 11 `STELLAR_*` env vars in `net::SCRUBBED_ENV` (e.g. `STELLAR_RPC_URL`, `STELLAR_NETWORK_PASSPHRASE`, `STELLAR_SEND`, `STELLAR_ACCOUNT`) are removed from every `stellar` process on **both** networks, so they cannot redirect a Testnet run or select another RPC. A local network entry named `testnet` whose endpoint reports another passphrase → `network_mismatch`, exit 2, before any check.

Running the CLI needs Stellar CLI ≥ v28 on PATH (spawned directly, not via a shell) and seven funded testnet identities: `alice bob carol dave erin frank grace` (`stellar keys generate <name> --network testnet --fund`). A run takes ~1 min of real testnet round trips. Exit codes (`exit_code` in `cli/src/main.rs`):
- `0`: no check failed and none was inconclusive. NOT_APPLICABLE counts neither way.
- `1`: at least one FAIL. A FAIL always wins.
- `2`: preflight failed and no check ran. The JSON output is then a single `{error: "preflight_failed", code, problem, fix}` object instead of an array. This includes `code: "unsupported_interface"`: the target does not declare the SEP-56 functions the conformance checks call. That object adds `missing_functions` and `mismatched_functions`, and nothing is invoked on the target.
- `3`: no FAIL, but at least one INCONCLUSIVE.

Web (`cd web`):

```bash
npm run dev        # http://localhost:3000
npm run build      # production build (.next)
npm run lint       # oxlint
npm test           # vitest (jsdom), tests in src/**/test/*.test.ts
npx vitest run src/lib/test/report.test.ts   # single test file
npm run coverage
```

Server (`cd server`): `npm start`. For local dev with the web UI: `PORT=4000 ALLOWED_ORIGINS=http://localhost:3000 npm start` and set `NEXT_PUBLIC_API_BASE=http://localhost:4000` in `web/.env.local`. Needs the CLI binary on PATH or `CLI_BINARY_PATH`.

## Architecture

**CLI (`cli/src/`)**
- `main.rs` — clap args, runs preflight, then two concurrent groups via `tokio::join!`: the 7 conformance checks run **sequentially** on the target vault as `alice`; the 4 security checks run **concurrently** with each other and with the conformance sequence. Each concurrent check has its own named identity(ies) because concurrent `stellar` transactions from the same account race on sequence numbers. Adding a check means assigning it a dedicated account (and adding it to `docker-entrypoint.sh` and the README list).
- `checks/mod.rs` — all 11 checks. Conformance checks call `deposit`/`mint`/`withdraw`/`redeem` on the real target vault and **mutate its state**. The target's wasm hash/asset/`decimals_offset` are read once for the 4 security checks (`read_target`, called in `main.rs` before they start; one more try after 3 s when the RPC was not reached, answered 429, or the failure had no text; a timeout is not repeated), and each check gets the same `TargetRead`. An error there is the result of all four, with no deploy. Every other read (`READ_FUNCTIONS`) that fails without a text is tried once more after 1 s, always with `--send=no` (`call_read_twice`); a second silent failure is INCONCLUSIVE `read_failed`. Transactions are never repeated. The checks then deploy a throwaway clone, and attack the clone; they require the vault constructor `(name, symbol, asset, decimals_offset)` and a `query_asset` fn.
- `rpc.rs` — every chain interaction shells out to `stellar` through `run_stellar`, the only process spawn. It applies the read-only gate (`net::mainnet_policy`), removes the `STELLAR_*` env vars, writes the command log, and redacts URLs in stderr for non-Testnet commands. Each command is stopped after `AEGIS_COMMAND_TIMEOUT_SECS` (default 60) → INCONCLUSIVE `rpc_timeout`; a timed-out command is never run again. HTTP 429 text → `rpc_rate_limited`.
- `net.rs` — network passphrases and flags, the gate (only reads and `--send=no` simulations may reach a non-Testnet network), the env scrub list, URL redaction.
- `mainnet_copy.rs` — the security checks of a Mainnet run. `prepare`: exact constructor, target reads and 7-decimal asset (Mainnet, reads only), `preflight::testnet_ready` (includes the Testnet passphrase), `contract fetch` with a sha256 comparison, then upload with `--optimize=false` to `--network testnet` paid by the optional identity `aegis-copy` when it holds the simulated fee plus 200 XLM (it then also deploys the four copies, one at a time), otherwise from the account with the most XLM, each check deploying its own. Nobody can pay → `copy_not_reproducible` before the upload. New code of 40 kB cost 7,702 Testnet XLM on 22 Dec 2026 (`docs/sow2/copy-upload-cost.md`). An `#[ignore]` test runs the upload and the four checks on real Testnet (`AEGIS_COPY_WASM`, `AEGIS_COPY_OFFSET`).
- `command_log.rs` — the `--command-log` JSON lines.
- `compare.rs` — `--compare-simulation`, called from `invoke_checked` only.
- `summary.rs` — the vault summary: 7 simulated reads (`--send=no`), integer amounts as `{raw, formatted}`, a field that cannot be read is `null` with a reason under `unavailable`. Never changes a result or an exit code.
- `preflight.rs` — stellar version, the Testnet network check (`network_mismatch`; an RPC that cannot be reached, does not answer or answers 429 → `rpc_unavailable`, not `vault_not_a_contract`), identities, target-is-a-contract, the interface probe, balances → exit 2 on failure. `run_mainnet` is the separate read-only Mainnet preflight (RPC, passphrase, source address not a local identity, one `--send=no` simulation, contract and interface reads).
- `interface.rs` — the interface probe. It reads the target's spec with `stellar contract info interface --output json`, a ledger read with no invoke. It then compares the 16 SEP-56 functions the conformance checks call by name, argument names and types, and return type. Missing or different → preflight `unsupported_interface`. An unreadable spec → a warning, and the run goes ahead as before. `query_asset`, `decimals` and the constructor, which only the security checks need, never stop a run in preflight. A vault without `query_asset` still gets NOT_APPLICABLE on those checks.
  - The constructor's arguments come from the same read (`Constructor`). Anything but exactly `name: string, symbol: string, asset: address, decimals_offset: u32` (any order) ends the 4 security checks INCONCLUSIVE `constructor_mismatch` before a deploy, with both argument lists in the detail. Fixture specs live in `cli/testdata/interface/`.
  - The same spec read also gives the parameter names of `approve` and `allowance` (`token_arg_names`). `access_control_probing` passes its values under those names, by position, because Stellar CLI v28 takes named arguments only.
  - Rule (b-anchored): the types must be `address, address, i128, u32` and `address, address -> i128`, and the second argument must be named `spender`.
  - Any other shape, or an unreadable spec, makes that check NOT_APPLICABLE with `token_interface_mismatch`.
- `labels.rs` — the report labels.
  - `mode` (`testnet`, `testnet_read_only`, `mainnet_read_only`), `spec` (`SEP-0056 v0.1.2 (Draft)`) and `runs_on` (`target` / `temporary_copy` / `simulation`) go on every JSON row. `mode` and `spec` also go on the preflight object.
  - `reason {code, message}` goes on every non-PASS row:
    - FAIL rows get `behavior_mismatch` (conformance), `security_finding` (security) or `interface_missing` (from `Stop::CommandFail`), with no `reason_code`.
    - INCONCLUSIVE and NOT_APPLICABLE rows get `reason.code` = `reason_code`.
  - `message` is one fixed sentence per code.
  - The Markdown tables carry `Mode`, `Spec` and `Runs on` columns; a `## Reasons` section after the tables lists each non-PASS row's `reason` and, in its own code block, its `raw_error`. A preflight report's reason is its `code` + `problem`. The status file carries `reason`.
  - Additive only: statuses, `reason_code`, `detail` and exit codes are unchanged, and there is no schema version.
- `status.rs` — optional `--status-file` JSON snapshot rewritten as each check starts/finishes (`run_tracked`); purely reporting, never affects results.
- `[profile.release] overflow-checks = true` is set at workspace level deliberately.

The check ids, groups and order are a shared contract across `cli/src/status.rs`, `web/src/config/checks.ts`, and `VAULT_CHECKS.md`; keep them in sync.

**Contracts (`contracts/`)** — Soroban `cdylib` crates (edition 2021, soroban-sdk + OpenZeppelin `stellar-tokens`) used as test fixtures: `reference-vault` (default `--vault` target; known donation-attack failure, see SECURITY.md), `rounding-bug-vault` (intentionally buggy), `hardened-vault` (dead-shares mitigation), `blind-vault` + `blind-asset` (blind generalization test; `blind-asset`'s mint admin is `alice`), `positive-control-vault`, `reverting-max-vault`, `sep41-names-vault` (positive control with SEP-41 `approve`/`allowance` parameter names), `extra-arg-vault` (constructor with one more argument, not a regression fixture). Not needed to build the checker.

**Server (`server/index.js`)** — Express. `POST /api/check {vault}` enqueues a job and returns `jobId`/queue position; `GET /api/check/:jobId` returns progress read from the CLI's `--status-file`, then the CLI's `--output json` as `result`. A job without results keeps `status: "error"` and its `error` text, plus `error_kind`/`retryable` and an HTTP status: `vault_not_supported` 200 (with `preflight`), `network_unavailable` 503, `checker_unavailable` 500, `timeout` 504 (partial `checks`), `bad_output` 500; a complete job may carry `notice.network_inconclusive`. The body may also carry `network: "mainnet"` with optional `depositor`/`holder`: the CLI then runs with the RPC of `AEGIS_MAINNET_RPC_URL` (unset → 503 `mainnet_unavailable`) and always `--skip-security-copy`. `server/input.js` checks address checksums and refuses input that looks like a secret key, without logging it. Each run also gets `--summary-file`; the object is sent as `summary` with a complete job (and with `vault_not_supported` if the CLI wrote one). `index.js` exports `app`; `npm test` in `server/` runs `node:test` with the fake CLI `server/test/fake-cli.js`. Jobs live in memory. Deployed via `Dockerfile` (builds CLI, installs Stellar CLI 28.0.0, `docker-entrypoint.sh` generates/funds the 7 identities on start) and `render.yaml` (`plan: starter`, 0.5 CPU / 512 MB).
- Queue (`queue.js`): one lane per network, in order of arrival. `MAINNET_SLOTS` and `TESTNET_SLOTS` (default 1, no maximum) say how many runs go at once. At most 5 waiting jobs per open slot (then 503 `queue_full`); `position` counts within the lane, `wait_reason` is `slots_full`.
- Joining (`sameInputs`): a `POST` with the same network, vault, `depositor` and `holder` as a job that runs or waits gets that job's `jobId` with `joined: true` and `started_at`. A finished run is never reused. This is also what keeps two Testnet runs off one vault, where the conformance checks would report false FAILs.
- Accounts (`accounts.js`): Testnet slot 1 uses the identities of `docker-entrypoint.sh`. Every other slot has seven of its own in `<TESTNET_SLOTS_HOME>/testnet-slot-N` (default `~/.aegis-vault`), made one slot after the other once the server listens and selected with `XDG_CONFIG_HOME`/`XDG_DATA_HOME`. A slot stays closed until all seven are funded and is tried again after 1 minute, doubling to 15. `stellar keys generate --fund` exits 0 when the funding failed, so `keys fund` is run apart. With more than one slot `GET /health` adds `testnet_slots`.
- Mainnet RPC (`rpc.js`): Mainnet runs get a local address that sends at most `MAINNET_RPC_PER_SECOND` (default 4) calls a second over all runs, waits and tries again on a 429, keeps `getNetwork`/`getLedgerEntries` answers for 10 s and refuses `sendTransaction`. Without it the public RPC answered 429 from two runs at once.
- Per address: one started job over both networks (429 with its `jobId`) and 5 `POST`s a minute, both times `VISITORS_PER_ADDRESS` (default 1) for people who share one address. Joining does not count as a started job. Addresses are kept as a keyed hash, in memory only.
- A run past `CHECK_TIMEOUT_MS` is stopped together with its `stellar` processes. Only ended jobs are swept, 10 minutes after their run started. A run that never reports back is ended as `timeout` by the stall guard (`CHECK_TIMEOUT_MS` + 30 s).
- Recording (`recorder.js`, off unless `RECORDING_ENABLED=true` with `SUPABASE_URL` and `SUPABASE_SECRET_KEY`): checks (`checks`, `check_requests`) and page views (`POST /api/visit`) go to Supabase through a queue in memory; a slow or dead database never delays a run. Only a request with `recording_notice: true` is recorded, and the web sends that only when `GET /api/recording` said `enabled` and the notice is shown. Never record a request without it. No IP address, user agent or query string is stored. Design, evidence and switching on: `docs/design-admin-panel.md`.
- Tests: `lane.test.js` (rules, no server), `slots.test.js` (several slots, joining, limits, endings), `rpc.test.js` (the local RPC address), `queue.test.js` (one slot, with a fast clock loaded from outside the server). Design and measurements: `docs/concurrent-runs.md`.

**Web (`web/`)** — Next.js 16 App Router + Tailwind v4, deployed on Vercel (Next.js preset, Root Directory `web/`; optional sub-path via `NEXT_BASE_PATH`). Not a static export: Supabase Auth keeps the session in cookies via `@supabase/ssr` — `src/lib/supabase.ts` (browser client), `src/lib/supabase-server.ts` (server components/route handlers; trust `getClaims()`/`getUser()`, not `getSession()`), `src/proxy.ts` (Next 16's renamed middleware; refreshes the session). Pages are still prerendered static; no `next/image` optimization. `src/services/api.ts` is the backend client; `src/lib/useCheckRun.ts` drives start + polling; `src/config/site.ts` reads `NEXT_PUBLIC_*` link env vars (inlined at build time — see `web/.env.example`). `web/AGENTS.md` warns this Next.js version differs from training data: read `web/node_modules/next/dist/docs/` before using Next APIs.

**Admin panel (`/admin`)** — server components that read through database functions as the signed-in admin; the secret key is never in `web/`. Roles live in the table `admins`, never in `user_metadata`, and every function and policy also wants `aal2`. `AdminShell` answers 404 to everyone else and must stay outside any `Suspense`. Link to a report with `<a>` (`reportHref`), not `<Link>`: opening one is logged, so nothing may load it ahead. Tables, policies and the nightly deletion after 12 months: `supabase/migrations/`; tests in `supabase/tests/` run against a throwaway Supabase in CI.

**UI work in `web/`** must follow the `aegis-vault-design` skill (`.claude/skills/aegis-vault-design/SKILL.md`). Key rules: tokens come from `design-reference/DESIGN.md` mapped into `@theme` in `web/src/app/globals.css` (Tailwind's default palette/scale is cleared — use token classes, no new hex/arbitrary values); copy follows `design-reference/CORRECTED_CONTENT.md`; additive only — don't remove/rewrite existing design elements unless asked; no new dependencies or CDNs; don't change check data model (`config/checks.ts`, `CheckRun`/`CheckState`); reuse `components/styles.ts` and `Section`; run `npm run lint` and `npm run build` before handing off.

## Test scenarios

There are no automated end-to-end tests. Checker changes are verified by running the CLI against the fixture vaults already deployed on testnet and comparing with the expected results recorded in `VAULT_CHECKS.md` ("Demo/Validation Vaults"). Conformance checks mutate the target, so only use these fixtures (or your own deployments), never someone else's vault.

| Scenario | `--vault` | Expected | What it proves |
|---|---|---|---|
| Reference vault (default, no `--vault`) | `CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF` | 10 PASS, 1 FAIL (`donation_attack`), exit 1 | Baseline; known inflation-attack finding |
| Demo Vault | `CAPH3KBZTQQCCP6QD5DRXFFFRAMTQVAGBTW5TLHEHLNJMXY7GKGIJBNQ` | 10 PASS, 1 FAIL (`donation_attack`) | Same as baseline, no config drift |
| Vault A (`decimals_offset = 6`) | `CAWUBSRHD4DUDWAJENO7XHI3QVEXKIU3ZZ4HRM3RFZ4PNBSCCYXH4VTA` | 10 PASS, 1 FAIL (`donation_attack`) | Offset generalization; no false results |
| Vault B (rounding bug) | `CAZBXMYP5TQWEHCFMUD6ZEON7DUWAC2BCKNCKKVBIRX7GZN7M6I2P6HV` | 9 PASS, 2 FAIL (`donation_attack`, `rounding_direction`) | `rounding_direction` catches the injected bug |
| Hardened Vault | `CCVC5VLAH2RNCPWLR76P3IP6PCLOGG4AIOXXIQ5RNNG3DCKJ3ULBJUVG` | 10 PASS, 1 FAIL (`donation_attack`) | Mitigation doesn't break conformance (non-1:1 ratio) |
| Blind Vault (custom asset, offset 3) | `CCW5GTIFMGRPURESMVVFDFRQHX5ZBW3BTDKVPFNV2KFWY6Q7MVZLHGV7` | 10 PASS, 1 FAIL (`donation_attack`) | Non-native asset, unusual offset |
| Positive Control Vault (`DEAD_SHARES = 100_000_000`, offset 0) | `CAHMH3VSMNCYDCRTCZBJOKJE65HT2LJBZQFQULMRH6E2OGGGPMSNG376` | 11 PASS, exit 0 | Positive control: `donation_attack` passes for one donation size |
| SEP-41 Names Vault (positive control with SEP-41 `approve`/`allowance` names) | `CDTVHZ2EGTROAUVERX2YVN6GF7PTRWBMHHLKSWCQYQEYXIUTPXILUEIM` | 11 PASS, exit 0 (v0.5.0: `access_control_probing` INCONCLUSIVE, exit 3) | `access_control_probing` uses the names the target declares |
| Extra Argument Vault (constructor also needs `admin`; not in the regression set) | `CA2C5X74JTABF5HD6F2SWHQYRFJIEJLV5CBELQYIH66DH5LG65LMSPZW` | 7 PASS, 4 INCONCLUSIVE (`constructor_mismatch`), exit 3 | The target's constructor is reported and nothing is deployed |

Any deviation from this table after a checker change is a regression (or an intended change that must also be recorded in `VAULT_CHECKS.md` and, for findings, `SECURITY.md`). These addresses are also the showcase vaults in `web/src/config/checks.ts`.

Preflight (exit 2) scenarios to cover when touching `preflight.rs` or `interface.rs`:
- `stellar` missing or older than v28.
- A missing identity.
- A `--vault` that is not a contract on testnet (`code: "vault_not_a_contract"` under `--output json`).
- A contract without the SEP-56 interface (`code: "unsupported_interface"`). Two non-SEP-56 contracts from other teams are used for this, and running against them is safe because the run stops at the read-only probe:
  - Celengan: `CCM6TNVNYYFUYXDON5HAGWMBL6IWMWIOZJFUNEWDUAJAGSJE326RWD2O`, all 16 functions missing.
  - StellarBin: `CCDVBRMT3BI65JV2C7AQJOSIGT76MNNTXSVYDKGXKPBSOKVWQRGKU7VI`, 13 missing; `deposit` and `withdraw` declared differently.

  Sample outputs are in `docs/sow2/samples/`.

Backend/web flow: run the server locally (see Commands) with the CLI binary on PATH, `POST /api/check` with `{"vault": "<address>"}`, then poll `GET /api/check/:jobId` and confirm `checks` progresses from `pending` → `running` → `pass`/`fail` and ends `complete` with `result`. Also exercise the queue (a second request for the same network from another IP while one runs returns `queued`/`position`; one for the other network starts at once) and `GET /health`.

Unit tests: `web/src/lib/test/` covers `useCheckRun` (polling, queue position, supersede/unmount, legacy `result` fallback), `findings` (donation-attack detail parsing), and `report` (JSON/Markdown export). Rust unit tests (`cargo test -p sep56-vault-guard`) cover:
- preflight messages;
- the interface probe, on saved specs;
- error classification and status mapping;
- JSON, Markdown and status-file shapes.

The checks' on-chain logic itself depends on testnet and has no unit tests.

## CI

- `web/` is deployed by Vercel's Git integration (Root Directory `web`, not the repo root: the root holds `Cargo.toml`, `cli/`, `server/`). Production only: the Render backend's CORS allows the production origin, so preview deployments can't reach it.
- `.github/workflows/tests.yml` — on pull requests to `main`, `dev-queue`, `dev-sow2` and `dev-extramile`: server, web and Rust tests on Ubuntu, then the image of `Dockerfile` checked by `scripts/image-check.mjs` (two Testnet slots with their own accounts, two real Testnet runs within 512 MB, no `stellar` process left after a timeout). Its job `Database` runs `supabase/tests/` against a throwaway Supabase and the built web app. No secrets; it makes 14 throwaway Testnet accounts per run.
- `.github/workflows/release.yml` — on `v*` tag: builds Windows (static CRT) then Linux (Ubuntu 22.04, fails if binary needs glibc > 2.35) and creates a **draft** release with `.sha256` files.

## Reference docs

`VAULT_CHECKS.md` (what each check asserts), `SECURITY.md` (known findings/limitations), `docs/INTEGRATE.md` (funding the test accounts for a custom-token vault).
