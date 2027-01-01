# What the Testnet copy of a vault costs

Checks 8 to 11 of a Mainnet run upload the vault's code to **Testnet** and deploy
four copies. This page records what that costs and why. All amounts are Testnet
XLM, which has no monetary value. Measured on 22 Dec 2026 (UTC).
**TERBUKTI** = run or read; **BELUM** = inferred or not run.

## Result

- New code of 40 kB: **7,702 XLM** charged, with a fee limit of 8,857 XLM that
  the account must hold. The four deploys added 51 XLM. TERBUKTI
- Code already on Testnet: 0.011 XLM for the upload (simulated). TERBUKTI
- 99.998% of the upload fee is **rent** for storing the code. The rent rate on
  Testnet was about 356 times its normal value, because Testnet's contract state
  was 2.6% above its target size. TERBUKTI (computed from the network settings)
- The price moves: the limit for the same 40 kB rose from 7,711.7 to 8,857.5 XLM
  (15%) in about an hour. TERBUKTI

The earlier note "about 5,800 XLM for 40 kB" was a correct reading of one
transaction (the Extra Argument Vault), but it is not a fixed price. The earlier
note that Friendbot does not refill an existing account was **wrong**:
`stellar keys fund aegis-copy --network testnet` added 10,000 XLM to the account
when it held 2,247. TERBUKTI

## Breakdown of real transactions

From `stellar tx fetch fee`, in XLM. Refundable is rent (an upload has no events
of its own; its return value is part of the same line).

| Upload | Wasm | Fee limit | Charged | Inclusion | Non-refundable | Refundable (rent) |
|---|---|---|---|---|---|---|
| Extra Argument Vault, 14:53 | 40,149 bytes | 6,648.20 | 5,781.05 | 0.00002 | 0.0117506 | 5,781.03 |
| Small contract, 15:56 | 7,921 bytes | 1,633.11 | 1,420.10 | 0.00002 | 0.0025378 | 1,420.10 |
| Blind Vault code with a marker, 16:59, paid by `aegis-copy` | 40,116 bytes | 8,857.49 | 7,702.16 | 0.00002 | 0.0117404 | 7,702.15 |

| Hash | |
|---|---|
| Extra Argument Vault | `69e3e13b63bcb602673f41a05a7cd8f140db9206d84efb17f80e53eb5dea3aa9` |
| Small contract | `e5bf03fe98c456557a46286cb668fa8dc97745236d6ce6e6ac641fc8fc6ff35f` |
| Blind Vault code | `2f240bf70e6e5f415f0e1bd9607fbb0df02f429d8147fbad5087ffe07baaea36` |

The fee limit is 1.15 times the charge in all three. The account must hold the
limit, and the difference comes back.

## The non-refundable part

From simulations of new code, with the rates of `stellar network settings`:

| Part | Rate (stroops) | 7,920 bytes | 40,116 bytes |
|---|---|---|---|
| Instructions | 3 per 10,000 | 7,764,995 → 2,330 | 34,831,403 → 10,450 |
| Ledger entry written | 1,250 each | 1,250 | 1,250 |
| Bytes written | 437 per kB | 8,020 → 3,423 | 40,216 → 17,163 |
| Transaction size | 203 per kB | about 1,650 | about 8,000 |
| History | 2,029 per kB | about 16,500 | about 80,300 |
| Sum | | about 0.0025 XLM | about 0.0117 XLM |
| Simulated fee limit | | 1,875.70 XLM | 8,857.49 XLM |

The sums agree with the non-refundable amounts that were charged. The size of the
transaction is an estimate, so its two rows are rounded.

## Why the rent is in the thousands

The rent rate per kB follows the average size of all contract state
(`compute_rent_write_fee_per_1kb` in `soroban-env-host` 26.1.4, read):

- below the target of 7,000,000,000 bytes: from -17,000 up to 10,000 stroops, and
  at least 1,000;
- above it: `10,000 + 27,000 × 5,000 × (size − target) / target`.

The average was 7,183,980,126 bytes, 2.63% above the target, which gives
3,558,189 stroops per kB instead of 10,000. New code pays for its first 120,960
ledgers (about 7 days), and the size that counts is the memory of the parsed
module, not the file. With the rate at the target, the same upload would have cost
about 22 XLM (computed, not run).

The network reported protocol 30 while the source read here is version 26, so the
formula is confirmed only as far as its result explains the measured rise.
BELUM: how the price develops, and what the same upload would cost on Mainnet.
The tool never uploads there.

## What the tool does

1. It simulates the upload on Testnet (`--build-only`, unsigned, then
   `simulateTransaction`) and so knows the fee limit first. The limit it read is
   the one the CLI then used, 8,857.49 XLM. TERBUKTI
2. When the optional identity `aegis-copy` holds that and 200 XLM more, it pays
   for the upload and for the four deploys, one after the other.
3. Otherwise the test account with the most XLM uploads and each check deploys its
   own copy, as before.
4. When nobody holds the fee limit, nothing is uploaded and the four rows are
   INCONCLUSIVE `copy_not_reproducible`, with the amount and how to fund it.

`aegis-copy` is not needed by preflight or by a normal Testnet run:

```bash
stellar keys generate aegis-copy --network testnet --fund   # create, 10,000 XLM
stellar keys fund aegis-copy --network testnet              # refill
```

## Consequence for repeated runs

- One run on code that is new to Testnet: about 7,750 XLM on 22 Dec 2026. That is
  above the 5,000 XLM taken as the limit for repeated use, so every such run needs
  a refill.
- Another run on the same code while it is live on Testnet: about 51 XLM for the
  four deploys.
- After about 7 days without an extension the code is archived. What a run then
  costs is BELUM.
- If the limit rises above 10,000 XLM, one Friendbot grant is not enough.

Files of the real run: `sep56-binaries/copy-funding-20261222/` (outside the repo).
