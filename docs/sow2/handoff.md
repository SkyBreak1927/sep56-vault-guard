# Handoff SOW 2: keadaan per 23 Desember 2026

Ditambah 31 Desember 2026: run demo vault Mainnet (bagian 2, 4, 5 dan 8).

**Ditambah 1 Januari 2027: 0.6.0 SUDAH RILIS dan live.** Catatan rilis, rencana
mundur dan sisa SOW 2 ada di bagian 12 dan 13.

Ringkasan untuk melanjutkan pekerjaan. Acuan janji: `docs/sow2/commitments.md`.
Setiap klaim ditandai **TERBUKTI** (dijalankan atau dibaca di kode) atau
**BELUM**. Rincian ada di `changelog.md` dan `design-*.md` di folder ini.

## 1. Keadaan git (TERBUKTI, dibaca 23 Des 2026 setelah `git fetch --prune`)

| Branch | SHA | Catatan |
|---|---|---|
| `main` | `f147125` | Merge commit PR #101, 1 Jan 2027. Ini patokan baru; sebelumnya `b843f86`. Tag `v0.6.0` ada di commit ini. |
| `dev-sow2` | `ee0dd6b` | Berisi PR #56–#102 (sebelum PR `sow2/release-docs-sync` yang memuat baris ini; dibaca 1 Jan 2027). Sampai #100 sudah di `main`; #102 dan sesudahnya hanya dokumen dan belum di `main`. Perubahan berikutnya ke `main` tetap butuh perintah eksplisit Pandebu. |

Branch lokal lama yang punya commit di luar remote:
`backup-before-rewrite` (25 commit) dan `p1-29-linux-compat` (2 commit);
keduanya dari sebelum SOW 2 dan dibiarkan.

## 2. PR yang sudah masuk ke `dev-sow2` (semuanya squash) (TERBUKTI)

| PR | Commit | Satu baris |
|---|---|---|
| #56 | `3f8c7d2` | Hasil uji kelayakan simulasi `--send=no` dan salinan WASM (`feasibility.md`). |
| #57 | `359ab50` | Antarmuka tidak didukung dideteksi di awal run (`unsupported_interface`, exit 2); field `raw_error`. |
| #58 | `2dc02d3` | `approve`/`allowance` memakai nama parameter dari spec kontrak; fixture SEP-41 Names Vault. |
| #59 | `c77badd` | `reason {code, message}`, `mode`, `spec`, `runs_on` per baris (JSON); kolom baru di Markdown. |
| #60 | `2f07b61` | Handoff 16 November. |
| #61 | `0029c43` | Desain vault token kustom. |
| #62 | `083a732` | Saldo token kurang jadi `insufficient_token_balance`; script regresi. |
| #63 | `2533410` | Dokumentasi parameter constructor untuk pemeriksaan keamanan. |
| #64 | `2657d97` | Wording pass teks laporan CLI. |
| #65 | `9a10671` | Wording pass teks laporan web. |
| #66 | `7de0ecb` | Desain mode baca-saja Mainnet (`design-mainnet-readonly.md`). |
| #67 | `60d924f` | D1 PR 1 dari 8: gerbang baca-saja di `run_stellar` dan tesnya. Belum ada flag Mainnet. |
| #68 | `5b8747e` | Komitmen SOW 2 (`commitments.md`) dan handoff ditulis ulang. |
| #70 | `1a98758` | Enam vault referensi dan sumbernya (bagian 9). |
| #71 | `2848af0` | D1 PR 2 dari 8: `--network mainnet` dengan preflight baca-saja, `--command-log`, dan perbaikan celah pembelokan Testnet (bagian 6 butir 4). |
| #72 | `15b8ffd` | Handoff dan `CLAUDE.md` setelah #71. |
| #73 | `1e93266` | Perbaikan handoff dan jadwal SOW 2 (bagian 11). |
| #74 | `2bd8fe5` | D2: bagian `## Reasons` di laporan Markdown CLI (kode, pesan, `raw_error` di blok terpisah). |
| #75 | `f6e0c4a` | D1 PR 3 dari 8: ringkasan vault (`## Vault summary`, `--summary-file`, blok teks). Koreksi: catatan sebelumnya menyebut branch `sow2/vault-summary` seolah PR belum bernomor; PR-nya #75. |
| #76 | `367a920` | D3: penguatan backend (kode HTTP, `error_kind`, `retryable`, `preflight`, `notice`; CLI `rpc_unavailable`, `rpc_timeout`, `rpc_rate_limited`, batas waktu per perintah). Catatan rilis: `release-notes-backend.md`. |
| #77 | `27c30cc` | D1 PR 4 dari 8: `--read-only` (Testnet opsional, Mainnet selalu), `--depositor`/`--holder`, pemeriksaan 2–5 disimulasikan, `missing_input`, `insufficient_shares`, `security_checks_pending`; run Mainnet kini menjalankan pemeriksaan baca-saja setelah preflight. |
| #78 | `5442eaf` | D1: `--compare-simulation` (tersembunyi, Testnet saja), `scripts/sim-vs-real-testnet.sh`, hasil enam vault di `sim-vs-real-testnet.md`; koreksi `CLAUDE.md` untuk Mainnet. |
| #79 | `da31d40` | D1/D3: matriks cakupan 11 pemeriksaan per mode (`coverage-matrix.md`). Dokumen saja. |
| #80 | `a37d906` | D3: `summary` di respons server, kartu "Vault summary", pesan per `error_kind`, `## Vault summary` dan `## Reasons` di ekspor web. Testnet saja. |
| #81 | `2487227` | D1 PR 5 dari 8 (F1 + F2): constructor target dibaca dari spec; yang tidak cocok jadi INCONCLUSIVE `constructor_mismatch` tanpa deploy, dengan daftar argumennya. Fixture Extra Argument Vault. |
| #82 | `fabe799` | D1 PR 6 dari 8 (F4): hash, `query_asset`, `decimals` target dibaca sekali untuk empat pemeriksaan keamanan, satu kali ulang bila jaringan gagal. |
| #83 | `c2875df` | D1 PR 7 dari 8: empat pemeriksaan keamanan run Mainnet pada salinan Testnet dari WASM-nya; `copy_not_reproducible`, `testnet_not_ready`, `--skip-security-copy`. |
| #84 | `77108c9` | D1 (`sow2/copy-funding`): biaya upload salinan diukur (`copy-upload-cost.md`); identitas opsional `aegis-copy` membayar upload dan deploy; biaya diketahui sebelum upload. |
| #85 | `9c776eb` | D3 (`sow2/web-mainnet`): opsi Mainnet di web dan server (`network`, `depositor`, `holder`), `mainnet_unavailable`, penolakan secret key, checksum alamat. CLI tidak berubah. |
| #86 | `39d1787` | D3 (`sow2/docs-mainnet`): README, SECURITY.md dan `release-notes-draft.md` untuk mode Mainnet. Dokumen saja. |
| #87 | `2a12378` | D1 (`sow2/read-retry`): panggilan baca yang gagal tanpa teks diulang sekali sebagai simulasi; gagal lagi → INCONCLUSIVE `read_failed`. Transaksi tidak pernah diulang. |
| #88 | `11753ce` | D3: mode Mainnet di halaman `/docs` web dan di `docs/INTEGRATE.md`. |
| #89 | `faa1132` | D3: halaman `/docs/coverage` dan perapian panel "No report yet". |
| #90 | `65c7ba2` | D3: bagian "Vault already on Mainnet?" di beranda (Opsi 1, pilihan Pandebu, 23 Des 2026). |
| #91 | `08b2a94` | D3: kode status di halaman Check API, tautan "View all 11 checks" ke `/docs/coverage`, kalimat Mainnet di kotak persetujuan Testnet, `.claude/launch.json`, handoff. |
| #92 | `9496ba8` | D1: regresi terhadap rilis v0.5.0 pada 9 fixture Testnet (`regression-v050.md`): tidak ada PASS↔FAIL; beda yang disengaja adalah nama SEP-41 dan teks `detail` (#64). |
| #93 | `2effeba` | D2: bukti sebelum dan sesudah (`evidence/d2/`) dan daftar bukti per komitmen (`evidence/README.md`). |
| #94 | `0e33935` | D3: draf Completion Report (`completion-report-draft.md`), belum dikirim. |
| #95 | `9be55f4` | D3: runbook demo vault Mainnet (`demo-vault-mainnet-runbook.md`), dilatih di Testnet. |
| #96 | `2134c07` | Versi CLI, web dan server 0.6.0; catatan rilis; `web/.vitest/` di `.gitignore`; handoff. Tanpa tag, tanpa rilis. |
| #97 | `0a0ed5c` | Server: antrian terpisah untuk Testnet dan Mainnet (masing-masing 1 run, 5 menunggu); perbaikan IP yang terkunci 429; run yang tidak melapor ditutup sebagai `timeout`; `render.yaml` `plan: starter`. |
| #98 | `3716e5d` | Dokumen dan halaman web "Limits and queue" untuk #97. |
| #99 | `ccf4ee0` | D1/D3: bukti run baca-saja pada demo vault Mainnet (`evidence/mainnet-demo/`), 31 Des 2026. Dokumen saja. |
| #100 | `bd9f9ca` | Koreksi klaim run Mainnet di dokumen dan web, teks halaman rilis (`release-notes-0.6.0.md`), Next.js 16.4.6, `body-parser` 1.20.9, runner macOS `macos-15`, dan bagian 12. |
| #102 | `ee0dd6b` | Catatan rilis 0.6.0, `evidence/release-0.6.0/`, daftar bukti dan draf Completion Report. Dokumen saja. |
| (PR ini) | `sow2/release-docs-sync` | Status lama di `docs/` disesuaikan dengan rilis 0.6.0; Auto-assign Vercel Enabled. Dokumen saja. |

PR #101 (`dev-sow2` ke `main`, merge commit `f147125`) adalah rilis 0.6.0.

## 3. Tes (TERBUKTI)

| Perintah | Hasil | Kapan |
|---|---|---|
| `cargo test` 273 lulus, 1 diabaikan; web 170, server 33, lint 0 error, build dari instalasi bersih lolos; web dan server lokal: run demo vault Mainnet 7 PASS, 4 NOT_APPLICABLE | `cli/` sama dengan `ccf4ee0` | 1 Jan 2027, branch `sow2/release-fixes` |
| Regresi 9 fixture, v0.5.0 terhadap build `ccf4ee0` | semua sesuai, tanpa PASS↔FAIL; dua pasangan diulang sekali karena INCONCLUSIVE sementara di run v0.5.0 | 31 Des 2026 |
| Workflow rilis tanpa tag ([run](https://github.com/SkyBreak1927/sep56-vault-guard/actions/runs/53005359950)) | Windows, Linux dan macOS lulus; job draf rilis dilewati | 1 Jan 2027, branch `sow2/release-fixes` |
| Server 33 lulus (8 baru), web 170 lulus, lint 0 error, build lolos; run Testnet (68 detik) dan Mainnet tiruan (30 detik) bersamaan di server lokal | CLI tidak berubah, jadi tanpa regresi | 23 Des 2026, branch `sow2/queue-mainnet-lane` |
| `cargo test` 273 lulus (261 unit, 12 tes proses), 1 diabaikan; web 170, server 25, lint 0 error (3 warning lama), build lolos; `--version` mencetak `sep56-vault-guard 0.6.0` | Di `cli/` hanya nomor versi yang berubah, jadi tanpa regresi | 23 Des 2026, branch `sow2/release-prep` |
| Web 170 lulus, lint 0 error (3 warning lama), build lolos | CLI dan server tidak berubah, jadi tanpa regresi | 23 Des 2026, branch `sow2/web-docs-fixes` |
| `cargo test` 273 lulus (261 unit, 12 tes proses), 1 diabaikan; web 163, server 25, lint 0 error, build lolos | clippy hanya warning lama | 23 Des 2026, branch `sow2/read-retry` |
| Regresi 9 fixture (JSON), before `9ea9c4e` (`cli/` sama dengan `39d1787`) | 8 identik; `demo` berbeda: `rounding_direction` INCONCLUSIVE di "after" karena transaksi `transfer` gagal tanpa teks. Tidak ada PASS↔FAIL. Ulangan 1 `demo` identik, dan run pembanding "before" juga identik (tabel di `changelog.md`): gangguan RPC Testnet | 23 Des 2026, branch `sow2/read-retry` |
| Server 25 lulus; web 163 lulus; lint 0 error; build lolos; `cargo test` 267 lulus | CLI tidak berubah, jadi tanpa regresi | 23 Des 2026, branch `sow2/web-mainnet` |
| Uji e2e server lokal, CLI asli | Testnet Reference 10 PASS 1 FAIL; Mainnet `CDXELK3C…O4IF` 200 `vault_not_supported`; tanpa env 503 `mainnet_unavailable`; input mirip secret 400 | 23 Des 2026, branch `sow2/web-mainnet` |
| `cargo test -p sep56-vault-guard` | 267 lulus (255 unit, 12 tes proses), 1 diabaikan (dijalankan manual); clippy hanya warning lama; web 127, server 16, lint 0 error | 23 Des 2026, branch `sow2/copy-funding` |
| Regresi 9 fixture (JSON), before `3ca12b6` segar (`cli/` sama dengan `c2875df`) | lolos dengan catatan gangguan RPC Testnet: 6 identik di run pertama; `blind` dan `positive-control` identik di ulangan 1, `vault-b` di ulangan 3; tidak pernah PASS↔FAIL (tabel semua run di `changelog.md` 23 Des) | 23 Des 2026, branch `sow2/copy-funding` |
| Kode baru 40 kB di-upload alat lewat `aegis-copy`, lalu empat pemeriksaan | 3 PASS, 1 FAIL (`donation_attack`); 7.702 XLM + 51 XLM | 22 Des 2026, branch `sow2/copy-funding` |
| `cargo test -p sep56-vault-guard` | 261 lulus (249 unit, 12 tes proses), 1 diabaikan (transaksi Testnet, dijalankan manual); clippy hanya warning lama; web 127, server 16, lint 0 error | 22 Des 2026, branch `sow2/mainnet-copy` |
| Regresi 9 fixture (JSON), before `e1627c6` segar (`cli/` sama dengan `fabe799`) | kesembilannya identik, jumlah dan exit code sesuai | 22 Des 2026, branch `sow2/mainnet-copy` |
| `cargo test -p sep56-vault-guard` | 244 lulus (232 unit, 12 tes proses); clippy hanya warning lama; web 127, server 16, lint 0 error | 22 Des 2026, branch `sow2/security-preread` |
| Regresi 9 fixture (JSON), before `cc3b437` segar (`cli/` sama dengan `2487227`) | kesembilannya identik, jumlah dan exit code sesuai | 22 Des 2026, branch `sow2/security-preread` |
| Panggilan `stellar` per run (Reference, `--command-log`) | 104 menjadi 92; tiap baca awal 4 menjadi 1 | 22 Des 2026, branch `sow2/security-preread` |
| `cargo test -p sep56-vault-guard` | 236 lulus (224 unit, 12 tes proses); clippy hanya warning lama; web 127, server 16, lint 0 error | 22 Des 2026, branch `sow2/constructor-args` |
| Regresi 9 fixture (JSON), before `a37d906` segar | kesembilannya identik, jumlah dan exit code sesuai | 22 Des 2026, branch `sow2/constructor-args` |
| Web 127 lulus, lint 0 error, `npm run build` lolos; server 16 lulus | kode server dan web berubah, CLI tidak | 22 Des 2026, branch `sow2/web-summary` |
| Uji e2e server + web lokal, CLI asli | Reference: `summary` tampil, 10 PASS 1 FAIL; Celengan: `vault_not_supported` (`changelog.md` 22 Des) | 22 Des 2026, branch `sow2/web-summary` |
| `cargo test -p sep56-vault-guard` | 226 lulus (214 unit, 12 tes proses: 9 `mainnet_cli.rs`, 3 `rpc_errors.rs`); clippy hanya warning lama | 22 Des 2026, branch `sow2/sim-vs-real` |
| Web 110 lulus, lint 0 error; server 13 lulus | tidak diubah | 22 Des 2026, branch `sow2/sim-vs-real` |
| Regresi 9 fixture (JSON), tanpa flag, before `27c30cc` segar | kesembilannya identik; Hardened berbeda sekali karena satu baca `preview_redeem` gagal di run "after", pasangan segar identik | 22 Des 2026, branch `sow2/sim-vs-real` |
| Simulasi vs transaksi nyata, 6 vault | 24 dari 24 `same` (`sim-vs-real-testnet.md`) | 22 Des 2026, branch `sow2/sim-vs-real` |
| `cargo test -p sep56-vault-guard` | 218 lulus (207 unit, 11 tes proses: 8 `mainnet_cli.rs`, 3 `rpc_errors.rs`); clippy hanya warning lama | 21 Des 2026, branch `sow2/read-only` |
| Web 110 lulus, lint 0 error; server 13 lulus | tidak diubah | 21 Des 2026, branch `sow2/read-only` |
| Regresi 9 fixture (JSON), tanpa flag, before `367a920` segar | kesembilannya identik, jumlah dan exit code sesuai | 21 Des 2026, branch `sow2/read-only` |
| `--read-only` pada 9 fixture dengan `--command-log` | total_assets dan total_supply sama sebelum/sesudah di kesembilannya; 0 invoke ke target tanpa `--send=no` (tabel di `changelog.md`) | 21 Des 2026, branch `sow2/read-only` |
| `cargo test -p sep56-vault-guard` | 202 lulus (192 unit, 10 tes proses: 7 `mainnet_cli.rs`, 3 `rpc_errors.rs`) | 21 Des 2026, branch `sow2/backend-errors` |
| `cargo clippy --all-targets` | hanya warning lama di `markdown.rs` | 21 Des 2026, branch `sow2/backend-errors` |
| `npm test` (server, `node:test`, CLI palsu) | 13 lulus | 21 Des 2026, branch `sow2/backend-errors` |
| `npm test` (web) | 110 lulus; lint 0 error, 3 warning lama | 21 Des 2026, branch `sow2/backend-errors` |
| Regresi 9 fixture (JSON), before `f6e0c4a` segar | kesembilannya identik, jumlah dan exit code sesuai | 21 Des 2026, branch `sow2/backend-errors` |
| Uji e2e server lokal | lulus per langkah (`changelog.md` 21 Des, "Backend error handling") | 21 Des 2026, branch `sow2/backend-errors` |
| `cargo test -p sep56-vault-guard` | 187 lulus, 0 gagal (180 unit, 7 tes proses di `cli/tests/mainnet_cli.rs`) | 21 Des 2026, branch `sow2/vault-summary` |
| `cargo clippy` | 1 warning, di kode tes lama (`markdown.rs`) | 21 Des 2026, branch `sow2/vault-summary` |
| `npm test` (web) | 103 lulus, 7 file | 21 Des 2026, branch `sow2/vault-summary` |
| `npm run lint` (web) | 0 error, 3 warning (`Integrate.tsx`, `vaultSphere.ts`, `AuthPage.tsx`) | 21 Des 2026, branch `sow2/vault-summary` |
| Regresi 9 fixture (JSON) | Kesembilannya identik dengan build `2bd8fe5`; jumlah dan exit code sesuai `CLAUDE.md`. Vault B berbeda sekali karena run "before" memberi `redeem` INCONCLUSIVE; pasangan segar identik | 21 Des 2026, branch `sow2/vault-summary` |
| Pasangan Markdown 9 fixture (#74) | Hanya bertambah bagian `## Reasons` (lihat `changelog.md` 21 Des) | 21 Des 2026, branch `sow2/md-reason` |

Tes proses butuh Stellar CLI di PATH. Tes itu memakai RPC palsu di localhost
dan config sementara, tetapi tidak dijalankan di CI: `release.yml` hanya
membangun binary.

Run Mainnet baca-saja untuk PR #71 (TERBUKTI, 20 Des 2026) memakai RPC publik
dan alamat publik acak yang bukan identitas lokal. Aset native memberi
`vault_not_a_contract` dan satu kontrak non-SEP-56 memberi
`unsupported_interface`, keduanya exit 2. Setiap run mengirim 15 perintah dan
semuanya lolos gerbang. Satu-satunya `invoke` memakai `--send=no`. Horizon
memberi 404 untuk akun itu sebelum dan sesudah run. Log ada di luar repo.

## 4. Yang BELUM terbukti

- Penyebab pasti satu `transfer` yang gagal tanpa teks di `demo` (regresi
  `sow2/read-retry`, sekali di "after", tidak terulang).
- Pengulangan baca belum terlihat di run nyata. Yang tidak dicakup: baca di
  preflight dan ringkasan vault, dan simulasi `deposit`/`mint`/`withdraw`/`redeem`.
- Selesai 31 Des 2026 (TERBUKTI): run Mainnet penuh pada demo vault, termasuk
  ringkasan vault, simulasi fungsi vault, dan jalur salinan Testnet dari vault
  SEP-56 Mainnet. 10 PASS, 1 FAIL (`donation_attack`), exit 1. Lihat
  `evidence/mainnet-demo/`. Rekaman video: BELUM.
- `missing_input` dan `testnet_not_ready` belum muncul di run nyata.
  `skipped_by_user` muncul sejak 1 Jan 2027 (TERBUKTI, situs live).
- Biaya upload kode baru bergerak: 40 kB butuh saldo 8.857 XLM Testnet pada 22
  Des, naik 15% dalam sekitar satu jam (`copy-upload-cost.md`). Arah
  selanjutnya BELUM. **Penting untuk demo vault Mainnet:** isi `aegis-copy`
  (`GCGHPXBYJVLZVL3V4XTJFBSQO6WMHS76CZKVPXPBAF2S7T6CZT2F5INR`, 12.247 XLM pada 23
  Des) tepat sebelum run; `stellar keys fund` bisa mengisi ulang.
- Biaya run bila kode salinan sudah diarsipkan Testnet (sekitar 7 hari).
- Selesai 1 Jan 2027 (TERBUKTI): hasil Mainnet lengkap, halaman `/docs/coverage`
  dan mode Mainnet di `/docs` tayang di situs live (`evidence/release-0.6.0/`).
- Alamat Reference Vault Testnet yang dikirim dengan `network: mainnet` ditolak
  CLI sebagai usage error, sehingga server menjawab `bad_output` (dibaca, belum
  dijalankan).
- Vault SEP-56 Mainnet milik pihak luar belum ditemukan (keputusan D10 masih terbuka).
- 404 dari Horizon untuk akun acak adalah bukti lemah bahwa tidak ada
  transaksi. Akun yang ada di ledger akan menjadi bukti yang lebih kuat.
- Apakah dashboard Render memakai `STELLAR_RPC_URL` atau variabel `STELLAR_*`
  lain. Sejak PR #71 CLI membuangnya, sehingga RPC Testnet pribadi tidak bisa
  dipilih lewat env lagi.
- Celah pembelokan Testnet sudah diperbaiki di `main` dan v0.6.0; v0.5.0 tetap
  memilikinya (bagian 6 butir 4).
- Ringkasan vault di status file; field desain lain (name, hash
  Wasm, `max_deposit`, jumlah fungsi SEP-56) belum ada di ringkasan.
- Pesan web untuk `network_unavailable`, `timeout`, `checker_unavailable` dan
  `bad_output`, dan kartu dengan field "Not available", hanya lewat unit test.
- `behavior_mismatch` dan `interface_missing` hanya lewat unit test.
- Uji end-to-end server lokal: TERBUKTI sejak `sow2/backend-errors` (21 Des
  2026). Antrean dengan dua klien berbeda (`queued`/`position`) diuji sejak #97,
  dengan CLI palsu (`server/test/queue.test.js`).
- Beban satu run Testnet dan satu run Mainnet bersamaan di Render (sejak #97).
- Run yang tidak pernah melapor dan ditutup sebagai `timeout`: dibaca di kode, tanpa
  tes sendiri.
- Selesai 1 Jan 2027 (TERBUKTI): web live di `main` dengan keluaran CLI baru.
- Tampilan `/docs/output` di browser.
- Constructor dengan argumen tambahan bertipe option, atau `decimals_offset`
  bertipe integer lain: aturan yang persis menolaknya (`constructor_mismatch`);
  apakah Stellar CLI sebenarnya bisa men-deploy salinannya belum dicoba.
- Aturan lama native XLM untuk saldo kurang belum pernah cocok di run nyata.
- `.claude/launch.json` menjalankan `npm run dev` di `web/` (port 3000) sejak
  `sow2/web-docs-fixes` (TERBUKTI, dijalankan).

- Baris 8–11 yang tidak dijalankan (`skipped_by_user`, `copy_not_reproducible`)
  tetap berlabel `runs_on: temporary_copy` (TERBUKTI, dibaca di `labels.rs`).
  Dibiarkan; dicatat saja.
- Bagian "What a run does to the vault" di README sudah menyebut mode Mainnet
  sejak `sow2/docs-mainnet`; lencana jaringannya masih "Stellar Testnet".
- Alasan selain `same` pada `--compare-simulation` hanya lewat unit test.
- Satu panggilan baca kadang gagal di Testnet dan berhasil saat diulang
  (terlihat 21 dan 22 Des 2026). Penyebabnya belum diketahui. Pembacaan awal
  untuk pemeriksaan 8–11 kini diulang sekali; pembacaan lain tetap
  INCONCLUSIVE. Pengulangan itu sendiri belum terlihat di run nyata.
- Aturan regresi sejak 23 Des 2026 (keputusan Pandebu): beda yang hanya berupa
  baris INCONCLUSIVE karena panggilan gagal sementara boleh diulang maksimal 3
  kali; lolos bila satu run "after" sama dengan acuan dan tidak pernah ada
  PASS↔FAIL. Berhenti bila ada PASS↔FAIL, baris yang sama INCONCLUSIVE di semua
  run "after", atau branch mengubah kode pemeriksaan yang barisnya berbeda.
  Akun uji di bawah 5.000 XLM diisi ulang dulu dengan `stellar keys fund`.

## 5. Sisa PR kode D1 (dari `design-mainnet-readonly.md` bagian 8)

PR 1 (#67), PR 2 (#71), PR 3 (#75), PR 4 (#77), PR 5 (#81) dan PR 6 (#82) sudah masuk `dev-sow2`.
Keputusan untuk PR 5–7 ada di `design-mainnet-readonly.md` bagian 11.
Sejak PR 4 run Mainnet menjalankan pemeriksaan
baca-saja setelah preflight; sejak PR 7 pemeriksaan 8–11 berjalan pada salinan
Testnet.

| PR | Isi |
|---|---|
| 4 | Selesai (#77). |
| 5 | Selesai (#81): argumen constructor dari spec, `constructor_mismatch` INCONCLUSIVE sebelum deploy. |
| 6 | Selesai (#82): F4, constructor, `query_asset`, `decimals` dicek sekali sebelum pemeriksaan keamanan. |
| 7 | Selesai di `sow2/mainnet-copy`: 4 pemeriksaan keamanan pada salinan Testnet dari WASM Mainnet, `copy_not_reproducible`. |
| 8 | Script regresi (#62), docs (#86, #88), matriks cakupan (#79) dan regresi terhadap v0.5.0 (#92) selesai. Bukti Mainnet: `evidence/mainnet-demo/` (31 Des 2026). Sisa: rekaman video. |

## 6. Sebelum `dev-sow2` masuk `main` (sudah masuk, 1 Jan 2027)

1. Selesai (#76):
   `unsupported_interface` kini HTTP 200 `vault_not_supported`, bukan 502.
   `render.yaml` disamakan dengan dashboard Render (hanya `ALLOWED_ORIGINS`).
2. Uji end-to-end server lokal: TERBUKTI di branch yang sama (21 Des 2026).
3. Sisa web (`design-wording.md` bagian 7; TERBUKTI, dicatat saat #65):
   - banner "All 11 checks passed" tanpa baris Scope;
   - `findings.ts` masih memakai "stroops" (salah untuk token kustom) dan teks
     lama "The victim still received a proportional share of the vault";
   - halaman hasil web belum menampilkan `reason`, `mode`, `spec`, `runs_on`
     per baris; ekspor web memuat `reason` dan `raw_error` sejak
     `sow2/web-summary`, tetapi belum `mode` dan `runs_on` per baris.
4. **Celah keamanan di v0.5.0 (diperbaiki di `main` dan v0.6.0 sejak 1 Jan 2027).**
   Perintah `--network testnet` bisa dibelokkan ke jaringan lain, termasuk
   Mainnet, lewat `STELLAR_RPC_URL` + `STELLAR_NETWORK_PASSPHRASE`, atau lewat
   entri jaringan lokal bernama `testnet` (TERBUKTI). Perbaikan ada di
   `dev-sow2` sejak PR 2 D1 (#71, `2848af0`; branch `sow2/mainnet-network`
   sudah dihapus setelah PR itu masuk); lihat
   `changelog.md` 20 Des 2026. Binary rilis v0.5.0 tetap memiliki celah itu;
   pengguna perlu memakai v0.6.0.

## 7. Selisih antara `commitments.md` dan repo

1. **`reason` di Markdown (selesai di CLI dan web).** Sejak `sow2/md-reason`,
   laporan Markdown CLI punya bagian `## Reasons`. Untuk preflight, reason-nya
   adalah `code` + `problem`, sama di JSON dan Markdown (keputusan Pandebu, 21
   Des 2026). Ekspor Markdown web (`report.ts`) memuatnya sejak
   `sow2/web-summary` (TERBUKTI).
2. **Passphrase Mainnet (selesai).** Komitmen: RPC URL dan passphrase adalah
   setelan. Sejak PR #71 ada `--network-passphrase`, yang hanya menerima
   passphrase Mainnet (TERBUKTI, dibaca di `preflight.rs`). Selisih dengan
   `commitments.md` dianggap selesai.
3. **`max_*`.** Komitmen: dibaca. Desain: tidak ada baris sendiri; hanya
   `max_deposit` di ringkasan, sisanya di dalam simulasi yang butuh
   `--depositor` / `--holder`.
4. **"Sama dengan v0.5.0".** SEP-41 Names Vault sengaja berbeda (v0.5.0:
   INCONCLUSIVE, sekarang PASS).
5. **"6 reference vaults"** tidak disebut namanya di `commitments.md`; daftarnya
   diputuskan di bagian 9.
6. **Tenggat 30 hari.** Tanggal mulai kini tercatat di bagian 11.

## 8. Janji yang belum punya rencana

| Item | Keadaan |
|---|---|
| Perbandingan simulasi vs transaksi Testnet nyata pada 6 vault referensi | Selesai (#78); hasil di `sim-vs-real-testnet.md`. 24 transaksi, 24 `same` (TERBUKTI, 22 Des 2026). |
| Penguatan backend: error RPC, timeout, rate limit, plus catatan rilis | Selesai (#76); `release-notes-backend.md`. Rate limit RPC asli dari penyedia: BELUM. UI web menampilkan `error_kind`, `retryable` dan `preflight` sejak `sow2/web-summary`; `notice` belum. |
| Demo vault Mainnet milik proyek | Selesai 31 Des 2026, di-deploy **Pandebu**: `CA43MY6NHRSBVIDGXA3SAHJB5AZXVE5WUT5LAFTIIFEXZDAAGRD4QLUB`. Hanya untuk demo, bukan untuk setoran umum. Bukti: `evidence/mainnet-demo/`. |
| Web UI: opsi Mainnet, pemberitahuan baca-saja | Selesai dan live sejak 1 Jan 2027, termasuk ringkasan vault untuk Testnet dan Mainnet (`evidence/release-0.6.0/`). `AEGIS_MAINNET_RPC_URL` diisi Pandebu di Render. |
| Matriks cakupan publik | Selesai (#79): `coverage-matrix.md`. README dan SECURITY.md menautkannya sejak `sow2/docs-mainnet`. Nomor baris di catatan kaki berlaku untuk `3ca12b6` (PR 7). |
| Run baca-saja pada vault builder luar (dengan izin) dan satu vault token kustom | Belum ada vault atau pemiliknya (D10). |
| SECURITY.md | Selesai di `sow2/docs-mainnet`, bersama README dan `release-notes-draft.md`. |
| Video demo | BELUM: demo vault sudah ada, tautan rekaman belum. |
| Completion Report | Draf ada sejak #94; bagian yang menunggu ditulis `[MENUNGGU: …]`. Belum dikirim. |
| Kapasitas server setelah rilis SOW 2 | Ukur di Render, lalu slot Testnet kedua dengan kunci per vault dan kumpulan akun (keputusan Pandebu, 23 Des 2026: jangan sebelum rilis). Kunci per vault wajib lebih dulu: tiga run bersamaan pada satu vault memberi FAIL palsu (TERBUKTI). Laporan: `sep56-binaries/queue-investigation-20261224/laporan.md`, di luar repo. |
| Rilis 0.6.0 | Selesai 1 Jan 2027 (bagian 12). |

## 9. "6 reference vaults"

**TERBUKTI.** Keputusan Pandebu (20 Des 2026): enam vault untuk perbandingan
simulasi vs transaksi Testnet nyata adalah:

| # | Vault | Alamat (Testnet) |
|---|---|---|
| 1 | Reference Vault | `CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF` |
| 2 | Demo Vault | `CAPH3KBZTQQCCP6QD5DRXFFFRAMTQVAGBTW5TLHEHLNJMXY7GKGIJBNQ` |
| 3 | Vault A | `CAWUBSRHD4DUDWAJENO7XHI3QVEXKIU3ZZ4HRM3RFZ4PNBSCCYXH4VTA` |
| 4 | Vault B | `CAZBXMYP5TQWEHCFMUD6ZEON7DUWAC2BCKNCKKVBIRX7GZN7M6I2P6HV` |
| 5 | Hardened Vault | `CCVC5VLAH2RNCPWLR76P3IP6PCLOGG4AIOXXIQ5RNNG3DCKJ3ULBJUVG` |
| 6 | Blind Vault | `CCW5GTIFMGRPURESMVVFDFRQHX5ZBW3BTDKVPFNV2KFWY6Q7MVZLHGV7` |

Sumber (TERBUKTI, dibaca 20 Des 2026):

- **Traction Report** (dokumen di Google Drive, di luar repo; versi 20 Nov 2026)
  menulis "6 reference vaults deployed on Testnet with recorded expected
  results" dan menautkan `VAULT_CHECKS.md`. Keenam namanya tidak disebut di
  sana.
- **`VAULT_CHECKS.md`** memuat alamat dan hasil yang diharapkan untuk vault 2–6.
  Alamat Reference Vault ada di `cli/src/main.rs` (vault default).

Daftar ini juga cocok dengan "six project test vaults that predate the Positive
Control Vault" di `web/src/docs/pages/conformance.ts`. Fixture regresi tetap 9
(enam itu ditambah Positive Control, Reverting Max, SEP-41 Names). Daftar vault
contoh di web juga berjumlah enam tetapi isinya lain (Positive Control masuk,
Reference tidak).

## 10. Catatan lain

- Fixture di luar set regresi: Extra Argument Vault
  `CA2C5X74JTABF5HD6F2SWHQYRFJIEJLV5CBELQYIH66DH5LG65LMSPZW` (Testnet,
  constructor juga butuh `admin`); diharapkan 7 PASS, 4 INCONCLUSIVE
  `constructor_mismatch`, exit 3 (TERBUKTI, 22 Des 2026).
- `docs/INTEGRATE.md` memuat mode Mainnet sejak #88 (TERBUKTI, dibaca).
- Fixture dan hasil yang diharapkan ada di tabel skenario `CLAUDE.md`. Celengan
  dan StellarBin dipakai untuk uji `unsupported_interface`; run ke keduanya
  berhenti di probe baca-saja.
- Semua pekerjaan Testnet saja, kecuali panggilan baca ke Mainnet yang
  diizinkan per tugas. Rilis SOW 2: v0.6.0 (bagian 12).

## 11. Jadwal

Sprint SOW 2 mulai Selasa, 15 Desember 2026, saat dana cair (keterangan
Pandebu, 21 Des 2026). Tenggatnya 13 Januari 2027.

| Minggu | Tanggal |
|---|---|
| 1 | 15–21 Des 2026 |
| 2 | 22–28 Des 2026 |
| 3 | 29 Des 2026 – 4 Jan 2027 |
| 4 | 5–13 Jan 2027 |

Pekerjaan pertama yang tercatat di repo untuk SOW 2 bertanggal 16 November 2026
(PR #56), sebelum sprint ini dimulai.

## 12. Rilis 0.6.0

**Status: SUDAH RILIS, 1 Januari 2027.** Dikerjakan Claude Code atas perintah
eksplisit Pandebu untuk seluruh urutan, termasuk merge, tag, penerbitan dan
Promote. Tidak ada yang dimundurkan. Rincian dan gambar:
`evidence/release-0.6.0/`.

### Catatan rilis (TERBUKTI)

| Hal | Hasil | Jam (WIB) |
|---|---|---|
| Merge PR #101 | Merge commit `f147125da8647bda475ec8241f2d73b3d8d07666`; isi `main` identik dengan `dev-sow2` (`bd9f9ca`) | 10:24 |
| Backend live | Render, `cli_version` 0.6.0, `cli_commit` `f147125`; `/health` 200 | 10:27 |
| Run di backend | Reference Vault Testnet 10 PASS, 1 FAIL (`donation_attack`); demo vault Mainnet 7 PASS, 4 NOT_APPLICABLE | 10:27–10:28 |
| Tag `v0.6.0` | Pada `f147125`; build Windows, Linux dan macOS lulus di percobaan pertama ([run](https://github.com/SkyBreak1927/sep56-vault-guard/actions/runs/53082358783)) | 10:29–10:36 |
| Rilis | [v0.6.0](https://github.com/SkyBreak1927/sep56-vault-guard/releases/tag/v0.6.0), Latest; checksum cocok, binary Windows dijalankan | 10:37 |
| Web live | `aegisvault.site` memakai build dari `f147125` | 10:38 |
| Run lewat situs | Demo Vault Testnet 10 PASS, 1 FAIL (`donation_attack`), 67 detik; demo vault Mainnet 7 PASS, 4 NOT_APPLICABLE, 21 detik | 10:40–10:41 |
| Auto-assign Custom Production Domains (Vercel) | Dinyalakan lagi lewat API pukul 10:38. **Enabled**, dilihat sendiri oleh Pandebu di Vercel | 10:44 |

Masih BELUM setelah rilis:

- Beban satu run Testnet dan satu run Mainnet bersamaan di Render.
- Tombol unduh di situs (muncul setelah login) belum ditekan; alamatnya terbukti.
- Binary macOS belum pernah dijalankan ke Testnet; bagian x86_64 belum pernah
  dijalankan. Binary Linux hanya dijalankan di CI.

### Urutan rilis yang dipakai

Baris bertanda (+) ditambahkan Claude Code dari hasil pemeriksaan.

1. **Pandebu:** Render, isi `AEGIS_MAINNET_RPC_URL` dengan "Save only".
   Pastikan deploy `b843f86` bisa di-rollback dan service tidak terhubung ke
   Blueprint.
2. **Pandebu:** Vercel, matikan "Auto-assign Custom Production Domains".
   (+) Alamat `*.vercel.app` bisa langsung menampilkan build baru setelah merge;
   yang ditahan hanya domain kustom `aegisvault.site`.
3. **Claude Code, atas perintah:** PR `dev-sow2` ke `main`.
4. **Pandebu:** merge dengan merge commit, bukan squash. (+) Catat SHA merge-nya
   untuk tag dan rencana mundur. Render langsung deploy dari `main`, dan run web
   yang sedang berjalan saat itu hilang.
5. **Claude Code:** tunggu Render, cek `/health`, satu run Testnet, satu run demo
   vault Mainnet, versi 0.6.0. (+) `/health` tidak memuat versi; versi dan commit
   dibaca dari `meta.cli_version` dan `meta.cli_commit` di hasil run. Hasil yang
   diharapkan: Reference Vault Testnet 10 PASS, 1 FAIL (`donation_attack`); demo
   vault Mainnet dengan `depositor` dan `holder` 7 PASS, 4 NOT_APPLICABLE
   (`skipped_by_user`), karena layanan tidak menjalankan empat pemeriksaan
   keamanan di Mainnet.
6. **Claude Code, atas perintah:** tag `v0.6.0`, (+) pada merge commit di `main`.
   Kalau job macOS batal karena antrean, ulang job itu saja; tag tidak dibuat
   ulang.
7. **Claude Code:** cek hash dan binary, isi catatan rilis. (+) Workflow mengisi
   draf dengan catatan otomatis; ganti dengan `release-notes-0.6.0.md`.
8. **Pandebu:** terbitkan rilis. (+) Harus sebelum langkah 9: tombol unduh di web
   memakai `releases/latest`, jadi sebelum ini isinya masih v0.5.0.
9. **Pandebu:** Vercel, Promote build baru, lalu nyalakan lagi Auto-assign.
10. **Claude Code:** cek situs live, Testnet dan Mainnet.

### Rencana mundur

(+) Kalau keduanya perlu mundur, web dulu, baru backend. Web lama jalan dengan
backend baru (dibaca di kode), tetapi web baru dengan backend lama gagal untuk
Mainnet (TERBUKTI, lokal).

- **Web:** Vercel Instant Rollback ke deployment commit `b843f86`. (+) Auto-assign
  ikut mati; Promote deployment lain menyalakannya lagi.
- **Backend:** Render Rollback ke `b843f86`, atau Manual Deploy commit itu.
  Auto-deploy jadi mati dan harus dinyalakan lagi nanti.
- **Git:** PR berisi `git revert -m 1 <SHA merge>`. Jangan force-push `main`.
  (+) Untuk merilis lagi sesudahnya, commit revert itu harus di-revert dulu; merge
  ulang `dev-sow2` saja tidak mengembalikan perubahannya.
- **Rilis (+):** kalau sudah terbit dan binary-nya bermasalah, utamakan 0.6.1.
  Menjadikan v0.5.0 "Latest" lagi hanya sementara, karena versi itu masih punya
  celah di bagian 6 butir 4. Jangan pindahkan atau pakai ulang tag `v0.6.0`.

## 13. Sisa SOW 2 (per 1 Januari 2027; tenggat 13 Januari 2027)

| Item | Keadaan | Siapa |
|---|---|---|
| Vault SEP-56 Mainnet milik pihak luar, dengan izin pemiliknya | BELUM; belum ada vault atau pemiliknya | Pandebu mencari; Claude Code menjalankan run baca-saja |
| Vault token kustom di Mainnet | BELUM; di Testnet sudah (Blind Vault). Komitmen tidak menyebut jaringannya | Bisa sekaligus dengan vault pihak luar bila asetnya token kustom |
| Rekaman run baca-saja pada demo vault (D1) dan video demo (D3) | BELUM | Pandebu |
| Completion Report | Draf diperbarui 1 Jan 2027; menunggu vault pihak luar dan video. Belum dikirim | Claude Code menulis, Pandebu mengirim |

Daftar per komitmen: `evidence/README.md`.
