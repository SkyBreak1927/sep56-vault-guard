# Release 0.6.0 and the live site

What was seen on 1 January 2027 when 0.6.0 was released. Times are UTC (WIB is 7
hours later). Everything here is public and can be opened again.

## 1. Release

| Item | Value |
|---|---|
| Pull request to `main` | [#101](https://github.com/SkyBreak1927/sep56-vault-guard/pull/101), merge commit `f147125da8647bda475ec8241f2d73b3d8d07666`, 03:24:15 |
| Tag | `v0.6.0` on that commit, 03:29:09 |
| Build | [Workflow run](https://github.com/SkyBreak1927/sep56-vault-guard/actions/runs/53082358783): Windows, Linux and macOS passed at the first attempt |
| Release | [v0.6.0](https://github.com/SkyBreak1927/sep56-vault-guard/releases/tag/v0.6.0), published 03:37:37, marked Latest |

SHA-256 of the archives, equal in the `.sha256` files, in GitHub's own digests and in a
download without a login:

| Archive | SHA-256 |
|---|---|
| `sep56-vault-guard-windows-x86_64.zip` | `8784efabdcfb35f48018d1ee7cab0518469edd337512710c6fe9c9fa3b60fdd3` |
| `sep56-vault-guard-linux-x86_64.tar.gz` | `c8caffac09b74300f884234c61b4ff90b91c7771f5e8dbb8d7736d6c80ebfc14` |
| `sep56-vault-guard-macos-universal.tar.gz` | `fefbb1772555e551f73681850985bb0e7f33b77a8cb313831003a48ae41ba50f` |

The Windows binary from the archive printed `0.6.0`. Its read-only run on the Mainnet
demo vault with `--skip-security-copy` gave 7 PASS and 4 NOT_APPLICABLE, exit code 0,
and 31 of 31 `invoke` carried `--send=no`. The Linux and macOS binaries ran on GitHub's
machines only.

## 2. Live backend

`https://aegis-vault-backend.onrender.com`, seen from 03:27:13. Each result carried
`cli_version` 0.6.0 and `cli_commit` `f147125`.

| Run | Result | Time |
|---|---|---|
| Testnet, Reference Vault | 10 PASS, 1 FAIL (`donation_attack`, known finding), with a vault summary | 62 s |
| Mainnet, demo vault of the project | 7 PASS, 4 NOT_APPLICABLE (`skipped_by_user`), with a vault summary | 21 s |

## 3. Live web UI

`https://aegisvault.site`, on the build of `f147125` since 03:38:12.

| What | Result |
|---|---|
| Testnet run through the page, Demo Vault | 10 PASS, 1 FAIL (`donation_attack`), 67 s, vault summary shown ([picture](live-testnet.jpg)) |
| Mainnet run through the page, demo vault, phone size | 7 PASS, 4 NOT_APPLICABLE, 21 s, vault summary shown, label "Mainnet · Read-only" ([picture](live-mainnet-phone.jpg)) |
| Read-only notice | "Mainnet runs are read-only", in the form when Mainnet is chosen |
| `/docs/coverage` | Opens, 11 rows |
| `/docs/getting-started` | Names v0.6.0 as the latest release |
| Desktop and phone width | No sideways scrolling on the home page and `/docs/coverage`; no console errors |

The Mainnet runs used the public addresses in
[`mainnet-demo/`](../mainnet-demo/README.md), section 1. The web checker leaves the four
security checks out for a Mainnet vault.

## 4. BELUM

- The download buttons on the site appear after signing in and were not pressed. The
  addresses they use were opened without a login and gave the files of section 1.
- RPC failures, timeouts and rate limits on the live backend: tests only.
- A Testnet and a Mainnet run at the same time on the live backend.
- The macOS binary on Testnet, and its x86_64 half at all.
