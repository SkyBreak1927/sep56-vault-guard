# Run the checks in GitHub Actions

`action.yml` downloads Aegis Vault 0.6.0, runs the 11 checks against one vault, writes the report
to the job summary and uploads it. It works on Linux x86_64 runners (`ubuntu-latest`).

## Before you use it

- **On Testnet, 7 of the 11 checks CHANGE the state of the vault.** They make real `deposit`, `mint`,
  `withdraw` and `redeem` transactions with Testnet funds. Use a vault that is yours and that nobody
  relies on. The other 4 run on temporary copies.
- **On Mainnet the vault is only read.** Nothing is signed or sent: the write functions are simulated
  with `--send=no`. The 4 security checks are left out and end as `NOT_APPLICABLE`.
- **One Testnet run per vault at a time.** Two at once can report a FAIL that is not there. The
  `concurrency` group in the example prevents it.

## Testnet

```yaml
name: Vault checks
on: workflow_dispatch

permissions:
  contents: read

concurrency:
  group: vault-checks

jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - uses: SkyBreak1927/sep56-vault-guard@<commit>
        with:
          vault: C…
```

Replace `<commit>` with the full commit SHA you reviewed. The action makes seven Testnet accounts for
the run, funds them with Friendbot and deletes their keys at the end. A vault with another asset than
Testnet XLM needs accounts that hold it, which this action does not offer; its deposit checks end as
`INCONCLUSIVE`.

## Mainnet

```yaml
      - uses: SkyBreak1927/sep56-vault-guard@<commit>
        with:
          vault: C…
          network: mainnet
          rpc-url: ${{ secrets.MAINNET_RPC_URL }}
          source-address: G…
          depositor: G…   # holds the underlying asset
          holder: G…      # holds shares of the vault
```

The addresses are public keys. Never give a secret key: the action has no input for one.

## Inputs

| Input | Default | Meaning |
|---|---|---|
| `vault` | required | The contract address (`C…`) |
| `network` | `testnet` | `testnet` or `mainnet` |
| `fail-on-fail` | `true` | `false` lets the job go on when a check is FAIL |
| `rpc-url` | | Mainnet only, required there. Use a secret when it holds a key |
| `source-address` | | Mainnet only, required there. Simulations are made from it |
| `depositor`, `holder` | | Mainnet only. Without one, the two checks that need it are `INCONCLUSIVE` |
| `artifact-name` | `aegis-vault-<network>-<vault>` | Set it when one workflow checks a vault twice |

## Result

The step ends with the exit code of the checker, which is also the output `exit-code`:

| Code | Meaning | Step |
|---|---|---|
| `0` | No FAIL and nothing inconclusive | passes |
| `1` | At least one FAIL | fails, or passes with a warning when `fail-on-fail` is `false` |
| `2` | The checks did not run, or an input was refused | fails |
| `3` | No FAIL, but at least one `INCONCLUSIVE` | fails |

The artifact holds `report.md`, `report.json` (the status of each check) and `summary.json` (the vault
summary). After exit code 2 some of them can be missing. The output `report-dir` is their folder.

A pass says that these checks found nothing. It does not say that a vault is safe.

## How it protects your workflow

- The SHA-256 of both downloads, the checker and Stellar CLI 28.0.0, is written in
  `scripts/action/install.sh`. A file with another checksum is refused and nothing runs.
- Inputs reach the scripts as environment variables only, and each must match a strict pattern.
- Text that comes from the vault cannot act as a workflow command.
- It needs no permission beyond `contents: read`, and no secret on Testnet.
