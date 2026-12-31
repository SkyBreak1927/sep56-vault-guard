# D2 evidence: before and after

Deliverable 2 of SOW 2, one section per tester request. Every run here is on
**Testnet**. "Before" is CLI v0.5.0 unless another build is named.
**TERBUKTI** = run or read; **BELUM** = not shown.

| Binary | SHA-256 of `sep56-vault-guard.exe` | Used for |
|---|---|---|
| v0.5.0, GitHub release (Windows) | `e6c956e33b74c488f6bb2b1fcd7e0187727745fd7839d33e4800aaee121d3c6b` | "before" in sections 2, 3 and 5 |
| `dev-sow2`, `cli/` as at `2a12378` | `10d621c49d2a8200a464ea7444578a679ef56bd7a797a852d6242061dcfbcf9d` | "after" in sections 1, 2, 3 and 5 |
| `a37d906` | `48dee24e3f56be0fe0f2391536402394c2612e89c060eddfde26222039866f8a` | "before" in section 4 |
| `cc3b437` | `91cfd834397343dc4cbfa5726709da9ed1f06310cfd21b328d52a54854672a6c` | "after" in section 4 |

The builds after v0.5.0 also print "0.5.0": the version number was raised to
0.6.0 only after these runs. Tell them apart by the SHA-256.

## 1. Unsupported interface (Celengan, StellarBin)

Two contracts of other teams that are not SEP-56 vaults.

| Contract | Before (v0.5.0) | After (23 Dec 2026) |
|---|---|---|
| Celengan `CCM6TNVNYYFUYXDON5HAGWMBL6IWMWIOZJFUNEWDUAJAGSJE326RWD2O` | 0 PASS, 7 FAIL, 4 NOT_APPLICABLE | exit 2, `unsupported_interface`, 16 of 16 functions missing, no check run |
| StellarBin `CCDVBRMT3BI65JV2C7AQJOSIGT76MNNTXSVYDKGXKPBSOKVWQRGKU7VI` | 1 PASS, 6 FAIL, 4 NOT_APPLICABLE | exit 2, `unsupported_interface`, 13 missing, `deposit` and `withdraw` declared differently, no check run |

- **After: TERBUKTI.** [`celengan-after.json`](celengan-after.json),
  [`.md`](celengan-after.md), [`stellarbin-after.json`](stellarbin-after.json),
  [`.md`](stellarbin-after.md). The command logs
  ([Celengan](celengan-commands.jsonl), [StellarBin](stellarbin-commands.jsonl))
  hold 11 commands each: version, addresses, network, contract hash, contract
  interface. No `invoke`, no `deploy`, no `upload`.
- **Before:** the numbers are from the runs the builders made themselves with CLI
  0.5.0 (`COMPLETION_REPORT.md`, section 3.2, links L16 to L19). v0.5.0 was not
  run again here, because it would call functions on contracts that belong to
  others. The JSON of those runs is not in this repository.

## 2. Mode, spec and `runs_on` on every row (Lumbung)

Shown on the project's Reference Vault, not on Lumbung's vault. Files:
[before](../regress-v050/reference.before.json),
[after](../regress-v050/reference.after.json). **TERBUKTI**

| | Before | After |
|---|---|---|
| Keys of a PASS row | `name`, `category`, `status`, `detail` | the same, plus `mode`, `spec`, `runs_on` |
| `total_assets` | no label | `mode: testnet`, `spec: SEP-0056 v0.1.2 (Draft)`, `runs_on: target` |
| `donation_attack` | no label | the same `mode` and `spec`, `runs_on: temporary_copy`, and `reason.code: security_finding` |

`runs_on: target` is on the seven core checks: on Testnet they change the state of
the vault with Testnet funds. Only the four security checks run on a temporary
copy. In Markdown the same labels are columns:
[`reference-vault-wording-pass.md`](../../samples/reference-vault-wording-pass.md).

## 3. `approve` and `allowance` (Feng)

Shown on the SEP-41 Names Vault, a project fixture whose `approve` and
`allowance` use the SEP-41 parameter names. Files:
[before](../regress-v050/sep41-names.before.json),
[after](../regress-v050/sep41-names.after.json). **TERBUKTI**

| | Before | After |
|---|---|---|
| `access_control_probing` | INCONCLUSIVE `unclassified_error` | PASS |
| Whole run | 10 PASS, 1 INCONCLUSIVE, exit 3 | 11 PASS, exit 0 |

The tester asked for a positional call. Stellar CLI v28 takes named arguments
only, so the tool reads the parameter names from the contract's spec and maps its
values to them by position.

## 4. Constructor parameters (Feng)

- The four names and types the security checks need are documented in
  [`docs/INTEGRATE.md`](../../../INTEGRATE.md), section 3. **TERBUKTI** (read)
- A vault whose constructor needs something else is now named as such. Shown on
  the Extra Argument Vault
  `CA2C5X74JTABF5HD6F2SWHQYRFJIEJLV5CBELQYIH66DH5LG65LMSPZW`, 22 Dec 2026. Files:
  [before](extra-arg-before.json), [after](extra-arg-after.json). **TERBUKTI**

| | Before (`a37d906`) | After (`cc3b437`) |
|---|---|---|
| 7 core checks | PASS | PASS |
| 4 security checks | INCONCLUSIVE `unclassified_error`, "No error text was available" | INCONCLUSIVE `constructor_mismatch`, names `admin: address` as the argument the tool has no value for |
| Deploys tried | 4 | 0 |
| Exit code | 3 | 3 |

"Before" is a later build than v0.5.0; v0.5.0 itself was not run on this vault
(BELUM).

## 5. Custom token (Blind Vault)

Underlying asset: the project's own token, 7 decimals, `decimals_offset = 3`.

| Case | Before | After | Source |
|---|---|---|---|
| Accounts hold enough of the token | 10 PASS, 1 FAIL (`donation_attack`), exit 1 | the same, with the new fields and the reworded texts | [before](../regress-v050/blind.before.json), [after](../regress-v050/blind.after.json). **TERBUKTI** |
| Accounts hold none of it | 5 rows INCONCLUSIVE `unclassified_error`, exit 3 | the same 5 rows INCONCLUSIVE `insufficient_token_balance`, with "holds X, needs Y", exit 3 | [`custom-token-results.md`](../../custom-token-results.md), section 2, 16 Nov 2026, `dev-sow2` builds. **TERBUKTI** then, not repeated here |

Which check needs which balance: `custom-token-results.md`, section 3.

## Not shown

- On Mainnet, the labels of section 2 and `reason` are shown by the run on the demo
  vault, 31 Dec 2026: [`mainnet-demo/`](../mainnet-demo/README.md). Sections 1, 4 and 5
  on a Mainnet contract: not shown here (BELUM). Section 3 always runs on Testnet.
- A run of the current build by Lumbung, Feng, Celengan or StellarBin: BELUM.
