# Runbook: demo vault Mainnet

Untuk **Pandebu**, dijalankan sendiri di Windows `cmd`. Bagian A sampai E
membuat transaksi Mainnet dengan XLM sungguhan; Claude Code tidak menjalankannya.
Bagian F dan G (Aegis) hanya membaca dan mensimulasikan, tanpa transaksi Mainnet;
pada 31 Des 2026 keduanya dijalankan lewat Claude Code atas permintaan Pandebu.

**TERBUKTI** = perintah dengan bentuk yang sama sudah dijalankan di Testnet pada 23
Des 2026 dengan Stellar CLI 28.0.0. **BELUM** = belum pernah dijalankan.

Gladi di Testnet, 23 Des 2026 (TERBUKTI): bagian B sampai G dijalankan di `cmd` pada
vault `CAAA4CN5E67TYHQPJUICPO2OFJRQF6XHYJZYB65UY4VP6AQQZ5W7J7NW`, dengan satu akun
uji sebagai deployer, holder, dan depositor, dan dengan `--read-only` sebagai ganti
`--network mainnet`. Hasil: 10 PASS, 1 FAIL (`donation_attack`), exit code 1, dan
`sequence` akun itu sama sebelum dan sesudah run. Upload dilewati CLI karena kodenya
sudah ada di Testnet. Filter log di bagian G juga diuji
pada log dengan pelanggaran buatan, dan menemukannya.

## Pelaksanaan di Mainnet, 31 Des 2026

Vault sudah di-deploy dan run Aegis sudah selesai: 10 PASS, 1 FAIL
(`donation_attack`), exit code 1, tanpa transaksi dari ketiga akun demo selama run.
TERBUKTI. Bukti dan alamatnya: [`evidence/mainnet-demo/`](evidence/mainnet-demo/README.md).
Rekaman video: **BELUM**.

Yang berbeda dari runbook ini:

- **Satu PC, bukan dua.** Kunci demo ada di PC yang sama dengan Aegis, di penyimpanan
  kunci terpisah yang tidak diberikan kepada Aegis. Karena itu Aegis tidak mengenali
  alamat demo sebagai identitas lokal dan tidak menolaknya. Pemisahan ini lebih lemah
  daripada dua PC; dua PC tetap yang dianjurkan.
- Bagian A sampai E dijalankan Pandebu dengan skrip di luar repo, bukan dengan
  perintah yang tertulis di sini.
- Aegis dijalankan dua kali (JSON, lalu Markdown), dan riwayat `demo-deployer` juga
  dibandingkan.

## Aturan

- **Dua PC.** PC-A menjalankan Aegis. PC-B menyimpan kunci demo dan mengirim
  transaksi. Aegis menolak alamat milik identitas lokal
  (`mainnet_address_refused`), jadi kunci demo tidak boleh ada di PC-A.
- **Jangan catat atau kirim** kunci rahasia atau frasa pemulihan ke repo, chat,
  tangkapan layar, atau log. Yang dicatat hanya alamat publik (`G…`, `C…`) dan
  hash transaksi.
- **Awas address poisoning.** Pada 31 Des 2026, tidak sampai satu menit setelah
  `demo-holder` dan `demo-depositor` dibuat, tiga akun luar mengirim 0,0001 XLM ke akun demo. Awalan dan akhiran
  alamat pengirimnya meniru alamat demo. Jangan pernah menyalin alamat dari riwayat
  transaksi atau penjelajah blok. Ambil dari catatan alamat Anda sendiri, dan cocokkan
  seluruh hurufnya, bukan hanya awal dan akhirnya. Jangan membalas kiriman itu.
- **Jangan isi** tujuh akun uji (`alice` … `grace`) atau `aegis-copy` di Mainnet.
- Isi XLM secukupnya. Vault ini kode referensi: `donation_attack` FAIL pada kode
  yang sama di Testnet. Jangan simpan dana lain di dalamnya dan jangan ajak orang
  lain menyetor.
- Berhenti bila satu langkah memberi hasil yang berbeda dari yang tertulis.

## Akun

| Nama di PC-B | Peran | Kebutuhan | Transaksi |
|---|---|---|---|
| `demo-deployer` | Upload dan deploy | Biaya di bagian C, ditambah cadangan minimum akun | Ya, bagian C dan D |
| `demo-holder` | Memegang share | Setoran 1 XLM, biaya, cadangan minimum | Satu `deposit`, bagian E |
| `demo-depositor` | Memegang aset (XLM) | Minimal 5.000.000 unit (0,5 XLM) di atas cadangan minimum | Tidak ada |

Aset vault adalah XLM native, 1 XLM = 10.000.000 unit.

**Jumlah share pemegang.** `redeem` mensimulasikan 1.000.000 share, tetapi
`withdraw` mensimulasikan 2.000.000 unit aset. Dengan `decimals_offset` 0 dan rasio
1:1 itu berarti 2.000.000 share, jadi 1.000.000 share saja membuat `withdraw`
INCONCLUSIVE `insufficient_shares`. Setoran 10.000.000 unit di bagian E memberi
10.000.000 share dan mencukupi keduanya.

## A. Siapkan PC-B

1. Pasang Stellar CLI 28.0.0 atau lebih baru, lalu periksa:

   ```bat
   stellar --version
   ```

2. Buat tiga identitas di penyimpanan aman Windows. Jangan pakai `--fund`; itu
   hanya untuk jaringan uji.

   ```bat
   stellar keys generate demo-deployer --secure-store
   stellar keys generate demo-holder --secure-store
   stellar keys generate demo-depositor --secure-store
   ```

   BELUM: `--secure-store` hanya dibaca di bantuan CLI, belum dicoba di sini.

3. Catat alamat publiknya:

   ```bat
   stellar keys address demo-deployer
   stellar keys address demo-holder
   stellar keys address demo-depositor
   ```

4. Kirim XLM ke tiga alamat itu dari dompet Anda. Periksa alamat dua kali.

## B. Siapkan jendela cmd dan Wasm di PC-B

Pakai satu jendela `cmd` untuk bagian B sampai E. Isi nilai di dalam tanda kurung
siku, tanpa kurungnya. Bila URL RPC memuat kunci API, jangan tampilkan jendela ini
di rekaman.

```bat
set RPC=[URL RPC Mainnet Anda]
set HOLDER=[alamat publik demo-holder]
set DEPOSITOR=[alamat publik demo-depositor]
set NET=--rpc-url %RPC% --network-passphrase "Public Global Stellar Network ; September 2015"
```

Ambil Wasm vault referensi dari **Testnet** dan periksa hash-nya (TERBUKTI):

```bat
stellar contract fetch --id CAMDXP2QABDOUMU6F6WPQ5HVKVXCD4MOWPLBZF4KHIBXAD7NT3AGYTNF --network testnet --out-file reference_vault.wasm
certutil -hashfile reference_vault.wasm SHA256
```

Harus tepat:
`8e9f12ca88aa575eaa28fd959f124eeceb636a3bf28d053254ae1a3ed3f60b3d`. Kode sumbernya
`contracts/reference-vault`.

Alamat kontrak XLM native di Mainnet. Perintah ini menghitungnya dari passphrase:

```bat
stellar contract id asset --asset native %NET%
```

Harus tepat `CAS3J7GYLGXMF6TDJBBYYSE3HQ6BBSMLNUQ34T6TZMYMW2EVH34XOWMA` (TERBUKTI,
dihitung tanpa menghubungi Mainnet). Lalu:

```bat
set ASSET=CAS3J7GYLGXMF6TDJBBYYSE3HQ6BBSMLNUQ34T6TZMYMW2EVH34XOWMA
```

## C. Perkiraan biaya, lalu upload

Biaya Mainnet di tabel ini dibayar pada 31 Des 2026 dan cocok dengan Horizon
(TERBUKTI). Biaya lain kali bisa berbeda, karena sewa penyimpanan mengikuti ukuran
state jaringan.

| Langkah | Terukur di Testnet | Mainnet |
|---|---|---|
| Upload Wasm 40 kB | 7.702 XLM Testnet pada 22 Des 2026, saat tarif sewa Testnet sekitar 356 kali normal. Pada tarif di ukuran target: sekitar 22 XLM (dihitung, tidak dijalankan). Lihat [`copy-upload-cost.md`](copy-upload-cost.md) | 37,1033805 XLM |
| Deploy dari hash | 0,0041 XLM pada 23 Des 2026 | 0,0612154 XLM |
| `deposit` pertama | 0,0126 XLM pada 23 Des 2026 | 0,0720201 XLM |

Karena itu, simulasikan upload dulu. Ini tidak mengirim apa pun:

```bat
stellar contract upload --wasm reference_vault.wasm --optimize=false --source-account demo-deployer %NET% --build-only > upload.xdr
stellar tx simulate --source-account demo-deployer %NET% < upload.xdr > upload-sim.xdr
stellar tx decode < upload-sim.xdr > upload-sim.json
powershell -NoProfile -Command "'Batas biaya (XLM): ' + ((Get-Content upload-sim.json | ConvertFrom-Json).tx.tx.fee / 10000000)"
```

`demo-deployer` harus memegang batas biaya itu ditambah cadangan minimum dan
sedikit untuk deploy. **Berhenti di sini** bila angkanya lebih besar dari yang mau
Anda bayar. Bila setuju, kirim:

```bat
stellar contract upload --wasm reference_vault.wasm --optimize=false --source-account demo-deployer %NET%
```

Keluarannya harus hash yang sama seperti di bagian B. `--optimize=false` menjaga
byte Wasm tetap sama. Bila transaksi ditolak karena biaya inklusi terlalu rendah,
tambahkan `--inclusion-fee 10000` (0,001 XLM). "Skipping install because wasm already installed" berarti
kode itu sudah ada di jaringan; lanjutkan.

## D. Deploy

```bat
stellar contract deploy --wasm-hash 8e9f12ca88aa575eaa28fd959f124eeceb636a3bf28d053254ae1a3ed3f60b3d --source-account demo-deployer %NET% -- --name "Aegis Demo Vault" --symbol AEGISDEMO --asset %ASSET% --decimals_offset 0 > vault.txt
set /p VAULT=<vault.txt
echo %VAULT%
```

Catat alamat `C…` itu dan hash transaksi yang tampil. Constructor hanya berjalan
sekali; nama, simbol, aset, dan `decimals_offset` tidak bisa diubah sesudahnya.

## E. Setoran pertama dan pemeriksaan baca

`demo-holder` menyetor 10.000.000 unit (1 XLM). Ini transaksi Mainnet terakhir:

```bat
stellar contract invoke --id %VAULT% --source-account demo-holder %NET% -- deposit --assets 10000000 --receiver %HOLDER% --from %HOLDER% --operator %HOLDER%
```

Hasilnya harus `"10000000"`. Lalu baca kembali. Semua perintah ini memakai
`--send=no`:

```bat
stellar contract info hash --contract-id %VAULT% %NET%
stellar contract invoke --id %VAULT% --source-account %HOLDER% --send=no %NET% -- query_asset
stellar contract invoke --id %VAULT% --source-account %HOLDER% --send=no %NET% -- decimals
stellar contract invoke --id %VAULT% --source-account %HOLDER% --send=no %NET% -- total_assets
stellar contract invoke --id %VAULT% --source-account %HOLDER% --send=no %NET% -- total_supply
stellar contract invoke --id %VAULT% --source-account %HOLDER% --send=no %NET% -- balance --account %HOLDER%
stellar contract invoke --id %ASSET% --source-account %HOLDER% --send=no %NET% -- balance --id %DEPOSITOR%
```

| Baca | Diharapkan |
|---|---|
| hash | `8e9f12ca…0b3d` |
| `query_asset` | alamat `%ASSET%` |
| `decimals` | `7` |
| `total_assets`, `total_supply`, `balance` pemegang | `"10000000"` |
| `balance` XLM `demo-depositor` | minimal `"5000000"` di atas cadangan minimum akun |

Sejak titik ini, jangan kirim transaksi apa pun dari ketiga akun sampai bagian G
selesai.

## F. Run baca-saja Aegis di PC-A

Pada 31 Des 2026 PC-A memakai build `dev-sow2`. Sejak 1 Jan 2027 binary rilis v0.6.0
juga bisa dipakai; binary v0.5.0 tidak punya mode Mainnet.

```bat
cd /d [folder repo sep56-vault-guard]
cargo build --release -p sep56-vault-guard
mkdir demo-run
set AEGIS_MAINNET_RPC_URL=[URL RPC Mainnet Anda]
set VAULT=[alamat C… dari bagian D]
set HOLDER=[alamat publik demo-holder]
set DEPOSITOR=[alamat publik demo-depositor]
```

Alamat publik `demo-depositor` juga dipakai sebagai `--source-address`. Alamat itu
hanya disebut di simulasi; tidak ada yang diambil darinya.

**1. Riwayat sebelum run:**

```bat
curl -s "https://horizon.stellar.org/accounts/%HOLDER%" -o demo-run\holder-account-before.json
curl -s "https://horizon.stellar.org/accounts/%HOLDER%/transactions?order=desc&limit=5" -o demo-run\holder-tx-before.json
curl -s "https://horizon.stellar.org/accounts/%DEPOSITOR%" -o demo-run\depositor-account-before.json
curl -s "https://horizon.stellar.org/accounts/%DEPOSITOR%/transactions?order=desc&limit=5" -o demo-run\depositor-tx-before.json
```

**2. Run:**

```bat
target\release\sep56-vault-guard.exe --network mainnet --vault %VAULT% --source-address %DEPOSITOR% --depositor %DEPOSITOR% --holder %HOLDER% --output json --command-log demo-run\commands.jsonl --summary-file demo-run\summary.json > demo-run\report.json
echo exit code %errorlevel%
```

Ulangi dengan `--output markdown`, `--command-log demo-run\commands-md.jsonl`, dan
`> demo-run\report.md` untuk laporan Markdown.

Empat pemeriksaan keamanan berjalan pada salinan **Testnet** dan memakai akun uji
Testnet di PC-A. Kode vault ini sudah ada di Testnet, jadi upload salinannya murah
selama kode itu belum diarsipkan. Untuk melewatinya, tambahkan
`--skip-security-copy`.

Yang diharapkan. Baris pertama TERBUKTI di Mainnet pada 31 Des 2026; baris kedua
dari hasil Testnet dengan kode yang sama (di Mainnet BELUM):

| Cara | Hasil | Exit code |
|---|---|---|
| Dengan salinan Testnet | 10 PASS, 1 FAIL (`donation_attack`) | 1 |
| Dengan `--skip-security-copy` | 7 PASS, 4 NOT_APPLICABLE (`skipped_by_user`) | 0 |

FAIL pada `donation_attack` adalah temuan yang sudah dikenal pada kode referensi,
bukan kegagalan run.

**3. Riwayat sesudah run:** jalankan lagi empat perintah `curl` di langkah 1 dengan
`before` diganti `after`.

## G. Bukti tidak ada transaksi

**1. Log perintah.** Setiap perintah Mainnet memuat passphrase-nya. Perintah ini
mencari `invoke` Mainnet tanpa `--send=no`, lalu upload dan deploy ke Mainnet:

```bat
findstr /c:"Public Global" demo-run\commands.jsonl | findstr /c:"\"invoke\"" | findstr /v /c:"--send=no"
findstr /c:"Public Global" demo-run\commands.jsonl | findstr /c:"\"upload\"" /c:"\"deploy\""
```

Keduanya harus **kosong**. Pembandingnya, perintah ini harus menampilkan
simulasi-simulasinya:

```bat
findstr /c:"Public Global" demo-run\commands.jsonl | findstr /c:"--send=no"
```

Transaksi ke Testnet (`"--network","testnet"`) boleh ada; itu salinan sementaranya.

**2. Nomor urut akun.** Setiap transaksi dari sebuah akun menaikkan `sequence`-nya:

```bat
powershell -NoProfile -Command "foreach ($a in 'holder','depositor') { foreach ($t in 'before','after') { $j = Get-Content demo-run\$a-account-$t.json -Raw | ConvertFrom-Json; $a + ' ' + $t + ' sequence ' + $j.sequence } }"
```

**3. Transaksi terakhir:**

```bat
powershell -NoProfile -Command "foreach ($a in 'holder','depositor') { foreach ($t in 'before','after') { $r = @((Get-Content demo-run\$a-tx-$t.json -Raw | ConvertFrom-Json)._embedded.records)[0]; $a + ' ' + $t + ' ' + $r.created_at + ' ' + $r.hash } }"
```

Untuk kedua akun, baris `before` dan `after` harus sama. Bila hash berubah tetapi
`sequence` tetap, ada pihak lain yang mengirim sesuatu ke akun itu; catat apa
adanya dan ulangi run.

**4. Vault.** `total_assets` dan `total_supply` (bagian E) harus sama sebelum dan
sesudah run, selama tidak ada orang lain yang memakai vault.

Batas bukti ini: ia menunjukkan bahwa akun-akun itu tidak mengirim transaksi selama
run. Bukti bahwa alatnya memang tidak bisa mengirim ada di tes otomatis
([`coverage-matrix.md`](coverage-matrix.md)).

## H. Yang dicatat

| Isi | Nilai |
|---|---|
| Tanggal dan jam run (UTC) | 31 Des 2026, 14:49:57 sampai 14:52:57 |
| Alamat vault (`C…`) | `CA43MY6NHRSBVIDGXA3SAHJB5AZXVE5WUT5LAFTIIFEXZDAAGRD4QLUB` |
| Alamat publik deployer, holder, depositor (`G…`) | [`evidence/mainnet-demo/`](evidence/mainnet-demo/README.md), bagian 1 |
| Hash transaksi upload, deploy, deposit | Sama, bagian 1 |
| Biaya upload, deploy, deposit (XLM) | 37,1033805; 0,0612154; 0,0720201 |
| Commit dan SHA-256 binary Aegis | `3716e5d`; `306b3a513607ed97beffd078fb55074824c595c7b51aaab6a9ee776252be67f4` |
| Exit code dan jumlah PASS / FAIL / INCONCLUSIVE / NOT_APPLICABLE | 1; 10 / 1 / 0 / 0 |
| Rekaman video (tautan, tanggal) | BELUM |

Biaya sebenarnya bisa dibaca dari PC-B:

```bat
stellar tx fetch fee --hash [hash transaksi] %NET% --output json
```

Jangan commit folder `demo-run\`; git menampilkannya sebagai berkas baru. Sebelum membagikannya, pastikan
tidak ada URL RPC dengan kunci API di dalamnya; log perintah memendekkan URL, tetapi
teks error perlu dibaca. Rekaman layar hanya untuk bagian F dan G, tanpa langkah
`set AEGIS_MAINNET_RPC_URL`.
