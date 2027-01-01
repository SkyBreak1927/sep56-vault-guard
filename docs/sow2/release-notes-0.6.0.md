# Aegis Vault 0.6.0

Checks 7 core SEP-56 functions and four basic security risks of a tokenized vault on
Stellar Testnet and, new in this version, read-only on Mainnet.

## Upgrade from v0.5.0

A Testnet run of v0.5.0 can be sent to another network, Mainnet included, when
`STELLAR_RPC_URL` and `STELLAR_NETWORK_PASSPHRASE` are both set, or when a local
Stellar CLI network entry named `testnet` points elsewhere. There is no record that this
happened. 0.6.0 removes the `STELLAR_*` variables from every `stellar` process and stops
with `network_mismatch` when `testnet` is not Testnet.
[Details](https://github.com/SkyBreak1927/sep56-vault-guard/blob/v0.6.0/SECURITY.md#fixed-after-v050-a-testnet-run-could-be-sent-to-another-network)

## New

- **Mainnet read-only mode** (`--network mainnet`). Nothing is signed for or sent to
  Mainnet. Three checks read the vault, four simulate the call, and the four security
  checks run on a Testnet copy of the vault's code. It needs your own RPC URL
  (`--rpc-url` or `AEGIS_MAINNET_RPC_URL`).
- **`--read-only`**: the same mode for a Testnet vault.
- **Vault summary** in the text and Markdown reports, and with `--summary-file`.
- **`--command-log`**: every `stellar` command of a run, one JSON line each.
- **Reports** say how each check ran (`mode`, `spec`, `runs_on`) and why a check did not
  pass (`reason`).
- **Web checker**: a Mainnet option, the vault summary, and a clear message when a run
  ends without results.

## Changed results

- A contract without the SEP-56 functions stops before any check with
  `unsupported_interface`, exit code 2 (before: FAIL rows, exit code 1).
- `access_control_probing` also checks vaults that use the SEP-41 names for `approve` and
  `allowance` (before: INCONCLUSIVE).
- A constructor other than `(name, symbol, asset, decimals_offset)` gives INCONCLUSIVE
  `constructor_mismatch`, and nothing is deployed.
- New reason codes: `insufficient_token_balance`, `rpc_timeout`, `rpc_rate_limited`,
  `read_failed`.

On the project's 9 Testnet fixtures no check changed between PASS and FAIL
([comparison with v0.5.0](https://github.com/SkyBreak1927/sep56-vault-guard/blob/v0.6.0/docs/sow2/regression-v050.md)).

## If a program reads the output

- The JSON has new fields; none was removed, and the exit codes keep their meaning.
- Some `detail` texts were reworded. Use `status` and `reason.code`, not `detail`.
- The Markdown tables have new columns.
- To use a private Testnet RPC, set it in a Stellar CLI network entry named `testnet`.
  `STELLAR_RPC_URL` no longer reaches a run.

## Limits

- A simulation does not check signatures, and writes nothing.
- A Testnet copy has the vault's code, not its state or its asset.
- On Mainnet one vault has been checked to the end, the project's own demo vault
  ([evidence](https://github.com/SkyBreak1927/sep56-vault-guard/blob/v0.6.0/docs/sow2/evidence/mainnet-demo/README.md)). No
  Mainnet vault of another team has been checked yet.
- Events are not checked. `donation_attack` tries one donation size.
- A PASS describes the scenario that was run. It does not say that a vault is safe.

## Install

Stellar CLI v28.0.0 or newer is needed. Check the archive against its `.sha256` file
first: [installation guide](https://github.com/SkyBreak1927/sep56-vault-guard/blob/v0.6.0/docs/INSTALL.md). The Windows and Linux binaries are not
signed; the macOS binary is ad-hoc signed and not notarized.
