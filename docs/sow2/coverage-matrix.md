# Coverage matrix: the 11 checks by mode

The tool checks 7 core SEP-56 functions and four basic security risks. This
page shows what each check does in each mode. It describes the code on
`dev-sow2` at commit `3ca12b6` (branch
`sow2/mainnet-copy`, 22 Dec 2026) and SEP-0056 v0.1.2 (Draft).
These modes are released in [v0.6.0](https://github.com/SkyBreak1927/sep56-vault-guard/releases/tag/v0.6.0) (1 Jan 2027).
Anything that is not built yet is written as "pending".

| Mode | How it is started |
|---|---|
| Testnet (full run) | default |
| Testnet `--read-only` | `--read-only` |
| Mainnet read-only | `--network mainnet`; there is no other Mainnet mode [^gate] |

## Matrix

| # | Check | Testnet (full run) | Testnet `--read-only` | Mainnet read-only | Notes |
|---|---|---|---|---|---|
| 1 | `total_assets` | read [^t1] | read (`--send=no`) [^r1] | read (`--send=no`) [^r1] | Passes when the vault returns a number that is not negative. |
| 2 | `deposit` | runs (state-changing) [^t2] | simulated (`--send=no`) [^r2] | simulated (`--send=no`) [^r2] | Needs an account that holds at least 5,000,000 units of the underlying asset. |
| 3 | `mint` | runs (state-changing) [^t3] | simulated (`--send=no`) [^r3] | simulated (`--send=no`) [^r3] | Needs an account that holds the assets that 3,000,000 units of shares cost. |
| 4 | `withdraw` | runs (state-changing) [^t4] | simulated (`--send=no`) [^r4] | simulated (`--send=no`) [^r4] | Needs a holder with the shares that 2,000,000 units of the asset cost. |
| 5 | `redeem` | runs (state-changing) [^t5] | simulated (`--send=no`) [^r5] | simulated (`--send=no`) [^r5] | Needs a holder with at least 1,000,000 units of shares. |
| 6 | `convert_to_shares` | read [^t6] | read (`--send=no`) [^r6] | read (`--send=no`) [^r6] | No account balance is needed. |
| 7 | `convert_to_assets` | read [^t7] | read (`--send=no`) [^r7] | read (`--send=no`) [^r7] | No account balance is needed. |
| 8 | `donation_attack` | Testnet copy (temporary) [^s8] | Testnet copy (temporary) [^s8] | Testnet copy of the Mainnet code [^m] | Test accounts need the underlying asset. One donation size is tried. |
| 9 | `overflow_protection` | Testnet copy (temporary) [^s9] | Testnet copy (temporary) [^s9] | Testnet copy of the Mainnet code [^m] | Needs a constructor of `(name, symbol, asset, decimals_offset)`, as do 8, 10 and 11. |
| 10 | `rounding_direction` | Testnet copy (temporary) [^s10] | Testnet copy (temporary) [^s10] | Testnet copy of the Mainnet code [^m] | Test account needs the underlying asset. |
| 11 | `access_control_probing` | Testnet copy (temporary) [^s11] | Testnet copy (temporary) [^s11] | Testnet copy of the Mainnet code [^m] | Test account needs the underlying asset. Also needs a readable `approve` / `allowance` declaration. |

What the words mean:

- **runs (state-changing)**: a real Testnet transaction to the target vault,
  paid with Testnet funds. It changes the state of the target.
- **read**: a call to a function that only reads the target.
- **simulated (`--send=no`)**: the node runs the call against the current
  ledger and returns the result. Nothing is signed, sent or written.
- **Testnet copy (temporary)**: a new contract with the same code is deployed
  on Testnet and the scenario runs on that copy. The target is only read. In
  the read-only mode those reads also carry `--send=no` [^copyreads].
- **Testnet copy of the Mainnet code**: the vault's Wasm is read from Mainnet,
  its hash is compared, and the same bytes are uploaded and deployed on Testnet
  with Testnet XLM as the asset. The scenario runs on that copy. The result
  applies to the copy, not to the Mainnet instance: its state, its asset and its
  settings other than `decimals_offset` are not copied.

When the copy cannot be made, rows 8 to 11 say why and the other seven still run:

| Reason | Status | When |
|---|---|---|
| `copy_not_reproducible` | INCONCLUSIVE | The constructor is not exactly `(name, symbol, asset, decimals_offset)`, the underlying asset does not have 7 decimals, the bytes do not match the hash, or the upload or deploy on Testnet failed |
| `testnet_not_ready` | INCONCLUSIVE | A local Testnet identity is missing or not funded, or the Testnet RPC cannot be used |
| `skipped_by_user` | NOT_APPLICABLE | `--skip-security-copy` was given [^skip] |

The first upload of a contract's code pays rent for its storage: 7,702 Testnet
XLM for 40 kB on 22 Dec 2026, and the price moves
([`copy-upload-cost.md`](copy-upload-cost.md)). The optional identity
`aegis-copy` pays when it holds enough, otherwise the test account with the most
XLM.

## Accounts for the simulated checks

| Option | Used by | Testnet `--read-only` | Mainnet |
|---|---|---|---|
| `--depositor` (holds the underlying asset) | 2, 3 | default: the address of the local identity `alice` [^accounts] | no default; without it 2 and 3 are INCONCLUSIVE `missing_input` [^missing] |
| `--holder` (holds shares) | 4, 5 | default: as above | no default; without it 4 and 5 are INCONCLUSIVE `missing_input` |

Only public keys are accepted. A holder with too few shares gives INCONCLUSIVE
`insufficient_shares` [^shares]. A depositor with too little of the asset gives
INCONCLUSIVE `insufficient_token_balance` when the balance read confirms it
[^balance]. None of these is a finding about the vault.

## What read-only means

On Mainnet the tool signs nothing and sends nothing. It has no option that
allows it, and it takes no secret key. Checks 8 to 11 of a Mainnet run sign and
send on Testnet only, with the local test identities. Every `stellar` command passes one gate
before a process starts. For Mainnet the gate lets through only reads of
contract and network data, local address lookups, and simulations that carry
`--send=no` and a public key as the source [^gate].

Automated tests that show it:

| Test | What it shows |
|---|---|
| `mainnet_read_only_checks_never_sign_or_submit` [^e1] | The Mainnet checks make only calls that the gate allows |
| `mainnet_path_never_signs_or_submits_a_transaction` [^e2] | The same for the Mainnet preflight |
| `pointed_at_mainnet_the_gate_refuses_every_invoke_and_deploy_the_checks_make` [^e3] | The state-changing calls of the 11 Testnet checks are refused when they are pointed at Mainnet |
| `upload_and_deploy_always_go_to_testnet_and_mainnet_is_only_read` [^e5] | For 11 situations, each upload and deploy names Testnet and each Mainnet call is a read |
| `an_upload_or_deploy_for_mainnet_is_refused_before_it_is_run` [^e6] | The same upload and deploys pointed at Mainnet are refused |
| `no_process_is_started_outside_run_stellar` [^e4] | No code path starts a process without passing the gate |

These tests use a recorded stand-in for the `stellar` program. One real
read-only run to the end was made on Mainnet, on the project's own demo vault on
31 December 2026 ([evidence](evidence/mainnet-demo/README.md)). A run on a Mainnet
vault of another team is pending.

Limits of the simulated checks (2 to 5):

- **Signatures are not checked.** A simulation that works does not show that
  the real, signed call would be accepted.
- **Events are not checked**, in any mode.
- **`max_*` is only checked as a lower bound.** The check fails when `max_deposit`,
  `max_mint`, `max_withdraw` or `max_redeem` is smaller than the amount used. It
  does not show that the reported limit itself is right [^compare].
- **State changes are not checked.** A simulation writes nothing, so the changes
  of `total_assets` and `total_supply` are compared only in a full Testnet run
  [^compare].

On Testnet, simulated and real results were compared for 24 transactions on 6
vaults, and all 24 returned the same value
([`sim-vs-real-testnet.md`](sim-vs-real-testnet.md)). That says nothing about
Mainnet.

A result describes the scenarios that were run. It is not a statement that a
vault is safe or correct.

## Sources

Lines at commit `3ca12b6`.

[^t1]: `cli/src/checks/mod.rs:594`
[^r1]: `cli/src/checks/mod.rs:600`, called at `cli/src/main.rs:347`
[^t2]: `cli/src/checks/mod.rs:618`
[^r2]: `cli/src/checks/mod.rs:1127`, called at `cli/src/main.rs:348`
[^t3]: `cli/src/checks/mod.rs:737`
[^r3]: `cli/src/checks/mod.rs:1133`, called at `cli/src/main.rs:349`
[^t4]: `cli/src/checks/mod.rs:855`
[^r4]: `cli/src/checks/mod.rs:1141`, called at `cli/src/main.rs:350`
[^t5]: `cli/src/checks/mod.rs:974`
[^r5]: `cli/src/checks/mod.rs:1147`, called at `cli/src/main.rs:351`
[^t6]: `cli/src/checks/mod.rs:1366`
[^r6]: `cli/src/checks/mod.rs:1372`, called at `cli/src/main.rs:353`
[^t7]: `cli/src/checks/mod.rs:1436`
[^r7]: `cli/src/checks/mod.rs:1441`, called at `cli/src/main.rs:355`
[^s8]: `cli/src/checks/mod.rs:1569`
[^s9]: `cli/src/checks/mod.rs:1787`
[^s10]: `cli/src/checks/mod.rs:1949`
[^s11]: `cli/src/checks/mod.rs:2183`
[^m]: `cli/src/mainnet_copy.rs:181`, called through `cli/src/mainnet_copy.rs:269` at `cli/src/main.rs:493`
[^copyreads]: `cli/src/checks/mod.rs:2617`
[^accounts]: `cli/src/main.rs:548`
[^missing]: `cli/src/checks/mod.rs:1106`
[^shares]: `cli/src/checks/mod.rs:1274`
[^balance]: `cli/src/checks/mod.rs:478`
[^compare]: `cli/src/checks/mod.rs:1288`
[^gate]: `cli/src/net.rs:219`; `cli/src/main.rs:411`
[^e1]: `cli/src/main.rs:819`
[^e2]: `cli/src/preflight.rs:968`
[^e3]: `cli/src/net.rs:941`
[^e4]: `cli/src/net.rs:700`
[^e5]: `cli/src/mainnet_copy.rs:415`
[^e6]: `cli/src/mainnet_copy.rs:446`
[^skip]: `cli/src/main.rs:110`
