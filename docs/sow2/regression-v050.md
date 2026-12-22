# Regression against v0.5.0 (9 Testnet fixtures)

Date: 23 Dec 2026. Network: **Testnet** only. Stellar CLI 28.0.0, Windows. Status:
**TERBUKTI** (run on this date) unless marked otherwise.

**Result: no PASS↔FAIL on any row. The statuses, `reason_code` values and exit
codes are the same as in v0.5.0 on 8 of 9 fixtures; the ninth is the
intended SEP-41 names difference.** The other differences are new fields, and
report texts that were changed on purpose.

| Binary | Source | SHA-256 of `sep56-vault-guard.exe` |
|---|---|---|
| before | Release v0.5.0 on GitHub, Windows zip. Its SHA-256 `89cc9de8…b24e79` matches the published `.sha256` file | `e6c956e33b74c488f6bb2b1fcd7e0187727745fd7839d33e4800aaee121d3c6b` |
| after | Built from `dev-sow2`; `cli/`, `Cargo.toml` and `Cargo.lock` as at `08b2a94` (last change in `cli/`: `2a12378`) | `10d621c49d2a8200a464ea7444578a679ef56bd7a797a852d6242061dcfbcf9d` |

## Results

Each fixture was run with "before" and then "after", one after the other, with
`--output json`. "Text" counts the rows whose `detail` was reworded.

| Fixture | v0.5.0 | `dev-sow2` | Status, code, exit | Text | Other |
|---|---|---|---|---|---|
| Reference | 10 PASS, 1 FAIL, exit 1 | 10 PASS, 1 FAIL, exit 1 | same | 5 | none |
| Demo | 10 PASS, 1 FAIL, exit 1 | 10 PASS, 1 FAIL, exit 1 | same | 5 | none |
| Vault A | 10 PASS, 1 FAIL, exit 1 | 10 PASS, 1 FAIL, exit 1 | same | 5 | none |
| Vault B | 9 PASS, 2 FAIL, exit 1 | 9 PASS, 2 FAIL, exit 1 | same | 4 | none |
| Hardened | 10 PASS, 1 FAIL, exit 1 | 10 PASS, 1 FAIL, exit 1 | same | 5 | none |
| Blind | 10 PASS, 1 FAIL, exit 1 | 10 PASS, 1 FAIL, exit 1 | same | 5 | none |
| Positive Control | 11 PASS, exit 0 | 11 PASS, exit 0 | same | 5 | none |
| Reverting Max | 6 PASS, 1 FAIL, 4 INCONCLUSIVE, exit 1 | 6 PASS, 1 FAIL, 4 INCONCLUSIVE, exit 1 | same | 3 | none |
| SEP-41 Names | 10 PASS, 1 INCONCLUSIVE, exit 3 | 11 PASS, exit 0 | `access_control_probing` INCONCLUSIVE → PASS, exit 3 → 0 | 5 | none |

Repeats: none were needed. No run had a temporary read or network failure. The INCONCLUSIVE rows are the known ones: the four `max_*` rows of Reverting Max, and the SEP-41 row in v0.5.0.

## What differs, and why it is accepted

| Difference | Where | Reason |
|---|---|---|
| New keys `mode`, `spec`, `runs_on` | every row | Additive (#59) |
| New key `reason` | every row that is not PASS | Additive (#59) |
| New key `raw_error` | rows with an error text from `stellar` | Additive (#57) |
| `access_control_probing` INCONCLUSIVE → PASS, exit code 3 → 0 | SEP-41 Names Vault | Intended: the parameter names now come from the contract's spec (#58) |
| Reworded `detail` | see "Text" above | The wording pass (#64), approved on 16 Nov 2026 ([`design-wording.md`](design-wording.md), decision D5) |

**The reworded texts were not on the list of expected differences for this
regression.** The rule was new fields and the SEP-41 names only. The next
steps were held after the first fixture, and Pandebu accepted on 23 Dec 2026 exactly
the replacements listed in [`scripts/text-maps/wording-pass.json`](../../scripts/text-maps/wording-pass.json),
and nothing else. Example: "VULNERABLE to donation/inflation attack" is now
"Finding in the donation scenario". A program that searches `detail` for the old
words has to be adapted; `status` and `reason.code` are the fields to use.

The text report also starts with the vault summary, and the Markdown report has new
columns and sections. Those formats were not compared here (BELUM).

## How it was compared

[`compare.mjs`](evidence/regress-v050/compare.mjs) puts every difference in one of
the groups above. Numbers and addresses inside `detail` are masked, because the
fixtures change with every run: on Testnet the seven core checks change the state of
the target vault with Testnet funds, and only the four security checks use a
temporary copy. Any other difference is printed as `OTHER` and fails. There was none.

Files, in [`evidence/regress-v050/`](evidence/regress-v050/):

- `<fixture>.before.json`, `<fixture>.after.json`: the unchanged output of both runs;
- `summary.txt`: the output of `compare.mjs` for every fixture.

The runs were made with `scripts/regress-testnet.sh`, which topped up the Blind test
token first. That script reports every fixture as different here, because it accepts
neither new keys nor new texts; `compare.mjs` is the comparison that counts.

## Limits

- One pair of runs per fixture, on one day and on Windows only.
- An equal result shows the same behaviour on these fixtures, not on every vault.
- The second try of a failed read (#87) was not seen: these runs have no command log
  (BELUM).
