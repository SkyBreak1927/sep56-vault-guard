# Security

This document records the results of Aegis Vault's security/adversarial checks
run against our bundled reference SEP-56 vault (`contracts/reference-vault`).
It exists to give an honest, primary-source account of what each check actually
found — and, just as importantly, what a PASS result does and does not prove.

## Summary

| Check | Result | Severity |
|---|---|---|
| `donation_attack` | ❌ FAIL** | Critical |
| `overflow_protection` | ✅ PASS* | — |
| `rounding_direction` | ✅ PASS*** | — |
| `access_control_probing` | ✅ PASS | — |

\* Which layer actually rejects `i128::MAX` depends on `decimals_offset` — see §2. At the reference vault's `decimals_offset=0`, this result does not confirm the vault's own overflow-protection logic.
\*\* Still FAILs even at `decimals_offset=6` (Vault A, §1a) or with a real, code-level "dead shares" mitigation (Hardened Vault, §1b) — see those sections below.
\*\*\* Confirmed to actually detect a real violation, not just pass vacuously — see the Vault B self-validation note in §3.

## 1. Donation / Inflation Attack — VULNERABLE

**Status:** FAIL
**Severity:** Critical

On a fresh vault, an attacker can front-run the first depositor:

1. Attacker deposits 1 stroop via `deposit()`, receiving the first share.
2. Attacker then donates 100,000,000 stroops directly to the vault, bypassing `deposit()`.
3. Victim deposits 5,000,000 stroops and receives **0 shares** — instead of the ~5,000,000 shares expected at a proportional 1:1 ratio.

Result: the victim's deposit is absorbed into the vault with no shares minted. In
this test run the attacker still ended with a net loss of 47,500,000 stroops
(spent 100,000,001, redeemed 52,500,001) — but that loss shrinks or reverses as
more victims deposit, since each subsequent victim's assets flow proportionally
to the attacker's single existing share.

**Confirmed on:** fresh vault `CAYTWFAAJREXQ2TEOO4L7ZG6733PIJUOO6KLF2JZN6ZCIA62OX7GCOJP`, `decimals_offset=0`.

**Recommendation:** adopt a mitigation — e.g. a `decimals_offset`/virtual
shares approach (the one SEP-56 proposes), or burning a minimum initial deposit
as dead shares (our own addition, tested in §1b) — so a fresh vault can't be
manipulated before any real depositor arrives.

### 1a. Follow-up: raising `decimals_offset` did NOT fix it

We deployed a second vault (**Vault A**, `CAWUBSRHD4DUDWAJENO7XHI3QVEXKIU3ZZ4HRM3RFZ4PNBSCCYXH4VTA`) —
identical code, `decimals_offset=6` instead of `0` — specifically to test
whether raising the offset, the mitigation SEP-56 proposes, actually
neutralizes this attack. It did not: re-running the exact same attack
(1-stroop dust deposit, 100,000,000-stroop donation, 5,000,000-stroop victim
deposit) still left the victim with only **99,999 shares out of the
5,000,000,000,000 they were fairly owed at this offset (~0%)**.

Why: `decimals_offset` scales the attacker's own dust deposit and the "fair"
share baseline together, but it does **not** scale the raw donation amount —
that's a plain asset transfer, unaffected by the offset. Our fixed donation
(100,000,000 stroops) is ~20x the victim's deposit (5,000,000 stroops)
regardless of offset, and that ratio is what actually drives the dilution.

**Revised recommendation:** `decimals_offset` raises the *cost* of this
attack for the attacker (see the P&L analysis above) but is not on its own
enough to protect a victim against a well-funded attacker. Pair it with a
deployment-time safeguard — e.g. the deployer seeding a non-trivial initial
deposit themselves — rather than relying on offset alone.

### 1b. Follow-up: a real "dead shares" mitigation helps, but doesn't fix it either

`decimals_offset` is a *virtual* mitigation — it scales share arithmetic but
never actually locks up any real shares. SEP-56 (v0.1.2, Draft) proposes only
this virtual decimals offset (`## Notes On Decimals Offset`); it does not
recommend dead shares. To test a second, different approach, burning a minimum
initial deposit as dead shares — a mitigation we chose ourselves, not one the
SEP suggests — we implemented it for real: **Hardened Vault**
(`CCVC5VLAH2RNCPWLR76P3IP6PCLOGG4AIOXXIQ5RNNG3DCKJ3ULBJUVG`, source in
`contracts/hardened-vault`) burns 1,000 vault shares to the vault's own
contract address — which can never authorize spending them — at construction
time, before any deposit is possible. This isn't a parameter tweak like
Vault A; it's actual contract logic, verified on-chain (`total_supply() =
1000` immediately after deployment, before any deposit).

Re-running the exact same attack (1-stroop dust deposit, 100,000,000-stroop
donation, 5,000,000-stroop victim deposit): the victim received **100 shares
instead of 0** — a real, measurable improvement — but still **far below** the
4,500,000 shares (90% of the 5,000,000 expected) this check requires to PASS.
`donation_attack` still FAILs.

Why: the same limitation as §1a, just for an additive constant instead of a
multiplicative offset. 1,000 dead shares only meaningfully protects against a
donation on roughly the same order of magnitude as itself. Our fixed
donation (100,000,000 stroops) is five orders of magnitude larger. Scaling
`DEAD_SHARES` up to the ~10⁹ range needed to neutralize this specific test
would stop being "a small amount of dead shares" by any reasonable
definition — we deliberately did not do this, since the goal was an honest
evaluation of a realistic mitigation, not a value reverse-engineered to pass
one fixed test.

**Side finding:** testing Hardened Vault also exposed that the CLI's own
`convert_to_shares`/`convert_to_assets` checks had an exact-equality
round-trip assertion that only ever held by coincidence, at share:asset
ratios that divide evenly — every vault tested before this one happened to
stay at such a ratio. Hardened Vault's dead-shares-influenced ratio doesn't,
and two floor-rounded conversions there legitimately lose a few units on
round-trip (a true mathematical property, not a defect: composing two floor
divisions can only ever lose precision, never gain it). The checks were
fixed to assert the provably correct bound instead of exact equality — see
[VAULT_CHECKS.md](./VAULT_CHECKS.md#6-convert_to_shares) for the full
before/after and the regression testing done against every other vault in
this document to confirm nothing else changed.

**Combined recommendation (§1a + §1b):** neither `decimals_offset` nor a
fixed dead-shares constant, alone or combined, is enough to protect against a
sufficiently well-funded attacker — both are fixed-size defenses against a
donation size the attacker chooses. Real protection for a given deployment
still requires sizing a mitigation (or a deployer-seeded initial deposit) to
the donation size actually worth defending against, not a one-size-fits-all
constant.

**Positive control:** a variant of Hardened Vault with `DEAD_SHARES = 100_000_000`, calibrated after the `donation_attack` parameters were known, passes all 11 checks. It shows the check can PASS; it is not a recommended design (see [VAULT_CHECKS.md](./VAULT_CHECKS.md#positive-control-vault--calibrated-so-donation_attack-can-pass-decimals_offset--0)).

## 2. Overflow Protection — PASS, with an important caveat (at `decimals_offset=0`)

**Status:** PASS (clean failure, not a silent wrong result)

Depositing `i128::MAX` assets into a fresh vault failed cleanly — the `stellar`
CLI call returned a non-zero exit with no output, and `total_assets` remained
unchanged at 0. No silently-wrong result was observed.

**Caveat:** for a native XLM underlying asset, this failure is triggered by the
Stellar Asset Contract's own `i64` amount ceiling ("spent amount is too large
for an i64") — a limit outside the vault's control — reached *after* the
vault's own share-conversion math had already run successfully (confirmed via
an internal `total_assets()` call inside `preview_deposit` executing without
error).

In other words: this check confirms failure is clean, not silent — it does
**not** confirm the vault's own overflow-protection arithmetic at this
`decimals_offset`, since that math was never actually pushed to its overflow
point in this scenario.

### 2a. Follow-up: at `decimals_offset >= 1`, this check DOES confirm the vault's own overflow protection

We initially assumed a "more conclusive test would need an underlying asset
without Stellar's native `i64` ceiling" (i.e. a non-SAC custom token) — but
testing **Blind Vault** (`CCW5GTIFMGRPURESMVVFDFRQHX5ZBW3BTDKVPFNV2KFWY6Q7MVZLHGV7`,
an unmodified reference-vault clone, `decimals_offset=3`, underlying asset a
custom non-SAC token from `contracts/blind-asset`) revealed the real
distinguishing factor is `decimals_offset`, not the asset type. At
`decimals_offset >= 1`, `preview_deposit()` computes `assets *
10^decimals_offset` — for `assets = i128::MAX` this overflows `i128` and
panics from `stellar-tokens`' own checked arithmetic
(`mul_div_with_rounding`, `SorobanFixedPointError::Overflow`) *before any
asset transfer is attempted*, regardless of what the underlying asset is.

This means **Vault A** (`decimals_offset=6`, deployed back in §1a) had
*already* been exercising the vault's own overflow protection this whole
time — its `overflow_protection` PASS was never actually examined closely
enough to notice, since its detail text (before this fix) unconditionally
printed the same SAC/native-XLM explanation regardless of `decimals_offset`.
The verdict was always correct; the explanation attached to it was not,
for any vault with `decimals_offset >= 1`.

**Revised conclusion:** the reference vault's own `overflow_protection`
result (`decimals_offset=0`, above) genuinely does not exercise the vault's
own arithmetic — that caveat stands. But the earlier claim that a
*different asset* was needed to get a more conclusive test was wrong; a
non-zero `decimals_offset` is what's actually required, and we already had
one deployed. `cli/src/checks/mod.rs`'s check now identifies which of the
two failure layers actually applies and says so explicitly, instead of
guessing. Full detail strings for both cases are in
[VAULT_CHECKS.md](./VAULT_CHECKS.md#9-overflow_protection).

## 3. Rounding Direction — PASS

Tested on a fresh vault at a fractional share ratio (seed 1000 + donation 500):

- `deposit(100)` minted 66 shares, matching `preview_deposit()` — rounds down (favors the vault).
- `mint(100 shares)` pulled 151 assets, matching `preview_mint()` — rounds up, and strictly greater than the idealized `convert_to_assets()` value of 150.

Rounding direction consistently favors the vault over the user in both
directions, as SEP-56 requires.

**Confirmed on:** fresh vault `CDPGF4E6UQUPZKG4YMWXN2WGSOAR2QZJD6ZVB65XFTSSFL6D7OAMOBIM`.

**Self-validation (does this check actually catch a real bug?):** we deployed
a second contract, **Vault B** (`CAZBXMYP5TQWEHCFMUD6ZEON7DUWAC2BCKNCKKVBIRX7GZN7M6I2P6HV`,
source in `contracts/rounding-bug-vault`), with `convert_to_shares`/
`convert_to_assets` deliberately overridden to round **up** instead of down —
the opposite of what SEP-56 requires. This check correctly failed against
it: `mint()` pulled 151 assets, no longer strictly greater than the (now
also rounded-up) `convert_to_assets()` value of 151. Confirms the check
detects a genuine violation rather than passing vacuously.

## 4. Access Control Probing — PASS

Tested allowance-gated withdrawals on a fresh vault:

- An unauthorized withdrawal (no approval) was correctly rejected.
- After the owner approved an operator for 1,000,000 shares, the operator withdrew 500,000 shares — allowance decremented exactly to 500,000.
- The operator's attempt to withdraw beyond the remaining allowance (600,000 > 500,000 remaining) was correctly rejected, with the allowance left untouched at 500,000.

**Confirmed on:** fresh vault `CBU4U3WPV3ONGXGO3UGIAWT3QF3VLNJST27JTIZJJVCNJKQDBK72IRB5`.

## Scope

These findings apply to the bundled reference vault implementation
(`contracts/reference-vault`) only. They are not a statement about the
security of any third-party SEP-56 vault — running Aegis Vault against your
own contract produces an equivalent report for it.

Vault A, Vault B, Hardened Vault, and Blind Vault (referenced above) are
additional testnet deployments used only to validate that the checker's
findings generalize correctly — Vault A confirms the `decimals_offset`
follow-up finding isn't specific to offset `0`, Vault B is a deliberately
buggy negative control confirming `rounding_direction` detects a real
violation, Hardened Vault is a real (not vacuous) attempt at fixing the
donation attack evaluated honestly rather than tuned to pass, and Blind
Vault is an unmodified reference-vault clone deployed with a non-native
custom asset and `decimals_offset=3` — parameters fixed before seeing any
result — specifically to stress-test the checker itself, which is how §2a
was found. None represents a third-party vault under review. See
[VAULT_CHECKS.md](./VAULT_CHECKS.md) for full per-check results on all of
them.

## Mainnet read-only mode

`--network mainnet` reads and simulates only. This part describes version
0.6.0; the v0.5.0 binaries have no Mainnet mode.

**No signing, no sending.** Every `stellar` command passes one gate before a
process starts (`cli/src/net.rs`). For Mainnet it lets through reads of contract
and network data, local address lookups, and simulations that carry `--send=no`
and a public key as their source. Deploys, uploads, transactions, identity names
and secret keys are refused. No option turns the gate off.

**No Mainnet secret key.** The CLI takes public keys only, and refuses the address
of an identity stored on the machine. The hosted service holds the seven funded
**Testnet** identities and no Mainnet key. The web form and the server refuse an
input that looks like a secret key or a recovery phrase, and the server does not
log it. A key that was pasted anywhere by mistake should still be replaced.

**The security checks send on Testnet only.** They run on a copy of the vault's
code, deployed on Testnet. The web app leaves them out for Mainnet.

Automated tests that show this. They use a recorded stand-in for the `stellar`
program, or a local server:

| Test | What it shows |
|---|---|
| `mainnet_read_only_checks_never_sign_or_submit` (`cli/src/main.rs`) | The Mainnet checks make only calls the gate allows |
| `mainnet_path_never_signs_or_submits_a_transaction` (`cli/src/preflight.rs`) | The same for the Mainnet preflight |
| `pointed_at_mainnet_the_gate_refuses_every_invoke_and_deploy_the_checks_make` (`cli/src/net.rs`) | The calls of a normal Testnet run are refused when pointed at Mainnet |
| `refused_invoke_from_a_secret_key` (`cli/src/net.rs`) | A secret key is not accepted as a source |
| `no_process_is_started_outside_run_stellar` (`cli/src/net.rs`) | No code path starts a process without the gate |
| `upload_and_deploy_always_go_to_testnet_and_mainnet_is_only_read` (`cli/src/mainnet_copy.rs`) | Making the copy sends on Testnet only |
| `a secret key or recovery phrase is refused in any field, and is not logged or repeated` (`server/test/server.test.js`) | The server refuses secrets without logging them |

**Limits of this mode**

- **A simulation does not check signatures.** One that works does not show that
  the signed call would be accepted. It also writes nothing, so the changes of
  `total_assets` and `total_supply` are not compared.
- **The copy is not the Mainnet instance.** It has the same code and
  `decimals_offset`. It has another state, and Testnet XLM as its asset. A result of
  the four security checks says nothing about the vault's current state, its
  administrators or its asset.
- **Events are not checked**, as in every mode.
- **Run to the end on one Mainnet vault only.** That is the project's own demo vault,
  on 31 December 2026: 10 PASS, 1 FAIL (`donation_attack`), and no transaction from the
  demo accounts during the run ([evidence](docs/sow2/evidence/mainnet-demo/README.md)).
  No Mainnet vault of another team has been checked yet.

What each check covers: [coverage matrix](docs/sow2/coverage-matrix.md).

## Fixed after v0.5.0: a Testnet run could be sent to another network

**Affected:** v0.5.0. The fix is in version 0.6.0 and newer.

The tool asks for `--network testnet`, but Stellar CLI lets two other inputs
replace that network:

- the variables `STELLAR_RPC_URL` and `STELLAR_NETWORK_PASSPHRASE` together;
- a local network entry named `testnet` that points to another network.

Either could send the transactions of a run to another network, Mainnet included,
if the test identity's account exists and is funded there. There is no record that
this happened. Since the fix, the `STELLAR_*` network variables are removed from
every `stellar` process, and a `testnet` entry with another passphrase stops the
run with `network_mismatch` before any check. Tests:
`network_variables_pointing_at_mainnet_cannot_redirect_a_testnet_run` and
`a_local_testnet_entry_pointing_at_another_network_is_network_mismatch`
(`cli/tests/mainnet_cli.rs`).

**With v0.5.0:** unset both variables, make sure `stellar network ls` shows no
`testnet` entry of your own that points elsewhere, and never fund the seven test
identities on Mainnet.

## Known limitations

- **Events are not checked.** The checker never reads or verifies the events a vault emits, including the SEP-56 `Deposit` and `Withdraw` events. A vault that emits wrong events, or none, can still PASS every check.
- **Observed on the Positive Control Vault run** (CLI 0.4.0, see [VAULT_CHECKS.md](./VAULT_CHECKS.md#positive-control-vault--calibrated-so-donation_attack-can-pass-decimals_offset--0)): a check can PASS with a value of zero. At that vault's near-zero share price, `redeem` returned 0 assets for 1,000,000 shares and `convert_to_assets(4000000)` returned 0. Both PASSed because their assertions held (`preview_redeem` also returned 0, and `0 <= 4000000`), but they carry almost no information at that ratio.
- **Observed on the Positive Control Vault run**: the baseline `donation_attack` expects ignores the share price already present in the vault. The CLI computes it as the victim's deposit times `10^decimals_offset`, i.e. what an undisturbed, empty vault would mint for a first deposit (`cli/src/checks/mod.rs`). On a vault that already holds shares, the reported percentage (199% on that run) is therefore not a measure of how well off the victim is compared with an undisturbed depositor.

## Reporting a Vulnerability

If you find a security issue in the Aegis Vault **checker itself** (not in a
vault you tested with it), please open a private security advisory on GitHub
rather than a public issue.
