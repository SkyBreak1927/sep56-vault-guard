# Sepuluh pengguna bersamaan: slot, bergabung, dan laju RPC

Tanggal: 1 Januari 2027. Branch `queue/concurrent-runs`, induk `dev-queue` (dari
`dev-sow2` di `22b2165`). Di luar SOW 2. `cli/` tidak berubah. Belum di `main` dan
belum menyala di Render.

Sasaran: sekitar 10 orang mencoba serentak saat pitch dan semuanya langsung mulai.
Antrean hanya jaring pengaman.

**TERBUKTI** = dijalankan, atau dibaca di kode bila ditulis begitu. **BELUM** = tidak
dibuktikan.

## 1. Keadaan sebelumnya (TERBUKTI, dibaca di `server/index.js` pada `22b2165`)

| Hal | Keadaan |
|---|---|
| Slot | 1 run per jaringan (sejak #97). Testnet dan Mainnet tidak saling menunggu |
| Set akun | Satu: 7 identitas dari `docker-entrypoint.sh`, dipakai semua run Testnet |
| Batas antrean | 5 menunggu per jaringan, lalu 503 |
| Per alamat IP | 1 pekerjaan aktif di kedua jaringan (429), dan 5 `POST` per menit |
| Timeout | 280 detik per run; pengaman 310 detik bila run tidak pernah melapor |
| Pembersihan | Hanya pekerjaan yang sudah selesai, 10 menit sejak run-nya mulai |
| Yang dilihat saat menunggu | "Running — 0 of 11 checks complete", dengan posisi di bawahnya, tanpa alasan |

Tiga hal yang menghalangi 10 orang sekaligus:

1. Dua run Testnet bersamaan pada satu vault memberi 4 FAIL palsu (TERBUKTI, 23 Des
   2026), karena pemeriksaan membandingkan total vault sebelum dan sesudah
   transaksinya sendiri.
2. RPC publik Mainnet menjawab 429 mulai dari **2** run bersamaan (bagian 3).
3. Satu ruangan di satu Wi-Fi terlihat sebagai satu IP, sehingga orang kedua ditolak
   berapa pun slotnya.

## 2. Rancangan

- **Slot** (`server/queue.js`). `TESTNET_SLOTS` dan `MAINNET_SLOTS`, default 1, tanpa
  batas atas. Urutan sesuai kedatangan. 5 menunggu per slot yang terbuka.
- **Bergabung** (`sameInputs` di `server/index.js`). Permintaan dengan jaringan, vault,
  `depositor`, dan `holder` yang sama dengan pekerjaan yang sedang berjalan atau
  menunggu mendapat pekerjaan itu: progres dan hasil yang sama. Run yang sudah selesai
  tidak pernah dipakai ulang. Di Testnet inputnya hanya vault, jadi aturan ini juga
  yang menjaga dua run tidak pernah memakai satu vault.
- **Set akun per slot** (`server/accounts.js`). Slot Testnet 1 memakai akun yang
  sekarang. Slot lain punya 7 akun di `<TESTNET_SLOTS_HOME>/testnet-slot-N`, dipilih
  lewat `XDG_CONFIG_HOME` dan `XDG_DATA_HOME` untuk proses CLI itu saja.
- **Penyiapan bertahap di latar belakang**, satu slot demi satu slot, setelah server
  menerima permintaan. Bila gagal, server tetap jalan dengan slot yang ada dan mencoba
  lagi setelah 1 menit, lalu dua kali lipat sampai 15 menit. Keluaran `stellar keys`
  tidak pernah dibaca atau ditulis ke log.
- **Laju RPC Mainnet** (`server/rpc.js`). Run Mainnet mendapat alamat lokal
  (`127.0.0.1`) sebagai `--rpc-url`. Di belakangnya, semua run bersama-sama mengirim
  paling banyak `MAINNET_RPC_PER_SECOND` panggilan per detik (default 4). Jawaban 429
  ditunggu sesuai `Retry-After` lalu diulang, paling lama 45 detik. Jawaban
  `getNetwork` dan `getLedgerEntries` disimpan 10 detik, karena `stellar` memintanya
  lagi di setiap perintah; simulasi selalu dikirim. `sendTransaction` ditolak. Alamat
  RPC yang asli tidak lagi ada di argumen proses.
- **Batas per alamat IP.** `VISITORS_PER_ADDRESS` (default 1) mengalikan kedua batas:
  jumlah run yang dimulai dan jumlah `POST` per menit. Bergabung tidak dihitung
  sebagai run, jadi dengan nilai 1 pun orang kedua di alamat yang sama bisa bergabung
  (TERBUKTI, tes dan image Linux). Batas 5 `POST` per menit tetap berlaku: orang keenam
  di alamat itu dalam satu menit mendapat 429.
- **Data pengunjung.** Yang disimpan hash alamat dengan kunci acak yang hilang saat
  proses berhenti, bukan alamatnya.
- **Run yang dihentikan** dihentikan bersama proses `stellar`-nya (bagian 5).

### API (hanya tambahan)

| Tempat | Tambahan |
|---|---|
| `POST`, bergabung | `joined: true`, dan `started_at` bila run-nya sudah mulai |
| `POST` dan `GET`, menunggu | `wait_reason: "slots_full"` |
| 503 antrean penuh | `error_kind: "queue_full"`, `retryable: true` |
| `GET /health` | `testnet_slots: {configured, ready}`, hanya bila lebih dari satu slot |

Web lama tetap jalan dengan backend baru: ia mendapat `jobId` seperti biasa dan
mengabaikan field tambahan. TERBUKTI (`f147125`, lokal) untuk posisi, hasil, pesan
penuh, dan bergabung; yang hilang di web lama hanya kalimat "Joined a check…".

### Semua env di nilai default

Satu run per jaringan, satu run per alamat, dan tidak ada akun tambahan, seperti
sebelumnya. Yang tetap berbeda: permintaan yang sama bergabung, run Mainnet lewat
alamat lokal, hash pengunjung, dan penghentian proses `stellar` saat timeout.

## 3. Memori, CPU, durasi, dan batas layanan publik

TERBUKTI, diukur di Windows 11. **Windows lokal bukan ukuran pasti untuk Render.**
Angka di Linux ada di bagian 5a dan jauh lebih kecil. Angka di Render: BELUM.

- **RSS** menjumlahkan memori tiap proses, sehingga halaman program yang dipakai
  bersama terhitung berkali-kali: batas atas.
- **Privat** hanya memori yang tidak dibagi: batas bawah.

### CLI saja, langsung ke RPC publik, tanpa batas CPU

| Run bersamaan | RSS puncak (MB) | Privat puncak (MB) | CPU (detik) | Durasi (detik) | Panggilan RPC | Puncak per detik | Jawaban 429 |
|---|---|---|---|---|---|---|---|
| 1 Testnet | 113 | 20 | 3,7 | 61 | 300 | 19 | 0 |
| 2 Testnet | 230 | 40 | 7,7 | 61 | 600 | 39 | 0 |
| 5 Testnet | 574 | 100 | 19,7 | 61 | 1.515 | 86 | 0 |
| 10 Testnet | 1.093 | 190 | 40,0 | 62–73 | 2.940 | 154 | 0 |
| 1 Mainnet | 36 | 6 | 1,9 | 18,5 | 69 | 5 | 0 |
| 2 Mainnet | 71 | 11 | 3,1 | 15 | 92 | 9 | **30** |
| 5 Mainnet | 177 | 27 | 7,5 | 13 | 190 | 35 | **125** |
| 10 Mainnet | 345 | 53 | 16,8 | 13 | 322 | 70 | **260** |

Semua run Testnet memberi hasil yang diharapkan. Run Mainnet yang terkena 429 menjadi
INCONCLUSIVE `rpc_rate_limited`, bukan FAIL, tetapi tidak berguna bagi pengguna; ia
juga selesai lebih cepat hanya karena gagal.

### Batas yang ditemukan

- **RPC publik Mainnet** (`mainnet.sorobanrpc.com`): dalam satu pengukuran, 67
  panggilan dalam 8,9 detik dijawab, lalu semuanya ditolak (`Retry-After` 10 detik).
  Satu run sendirian memakai sekitar 4 per detik dan lolos.
- **RPC publik Testnet**: tidak membatasi sampai 10 run (154 panggilan per detik).
  Karena itu run Testnet tidak lewat pengatur laju.
- **Friendbot**: tidak membatasi 56 pendanaan berturut-turut, satu per satu, sekitar 5
  detik per akun. Satu set siap dalam 35 detik. Batas atasnya tidak dicari.

### Lewat server, dengan pengatur laju

| Skenario | Batas CPU | RSS puncak (MB) | Privat puncak (MB) | CPU (detik) | Selesai semua (detik) | 429 |
|---|---|---|---|---|---|---|
| 1 Mainnet | bebas | 114 | 42 | 2 | 8–12 | 0 |
| 10 Mainnet, input berbeda | bebas | 347 | 95 | 19 | 70 | 0 |
| 5 Testnet | 0,5 | 752 | 166 | 38 | 92 | 0 |
| 5 Testnet + 5 Mainnet | 0,5 | 871 | 192 | 49 | 109 | 0 |
| 2 Testnet + 3 Mainnet | 0,5 | 425 | 105 | 20 | 71 | 0 |
| 5 Testnet + 5 Mainnet | 1 | 910 | 211 | 47 | 81 | 0 |

Satu run Mainnet kini memakai sekitar 31 panggilan, sebelumnya 69.

Semua hasil di tabel ini sama dengan run sendirian.

## 4. Skenario pitch dibanding run sendirian

TERBUKTI, server lokal dengan CLI asli, Testnet dan Mainnet asli. Semua permintaan dari
**satu** alamat IP (`VISITORS_PER_ADDRESS=10`), 5 slot Testnet, 5 slot Mainnet, 0,5 CPU.
Yang dibandingkan: status dan kode alasan dari ke-11 baris.

| Skenario | Langsung mulai | Run sebenarnya | Selesai (detik) | Sama dengan run sendirian |
|---|---|---|---|---|
| 1. Sepuluh orang, Demo Vault Testnet | 10 dari 10 | 1 (9 bergabung) | 66 | 10 dari 10 |
| 2. Sepuluh orang, demo vault Mainnet | 10 dari 10 | 1 (9 bergabung) | 12 | 10 dari 10 |
| 3. Lima vault Testnet berbeda | 5 dari 5 | 5 | 86–92 | 5 dari 5 |
| 4. Lima Testnet + lima Mainnet berbeda | 10 dari 10 | 10 | 37–109 | 10 dari 10 |
| Tambahan: sepuluh Mainnet dengan input berbeda, 10 slot | 10 dari 10 | 10 | 45–70 | 10 dari 10 |

Tidak ada gangguan RPC dan tidak ada run yang diulang. Skenario 4 dan tambahan memakai
satu vault Mainnet dengan pasangan `depositor` dan `holder` yang berbeda, karena hanya
satu vault demo yang tersedia; sebagian barisnya INCONCLUSIVE `missing_input`
atau `insufficient_shares`, sama seperti saat dijalankan sendirian.

## 5. Pelepasan slot

Slot, vault, dan pengunjung dipegang oleh satu hal yang sama: pekerjaan di dalam slot.
Jadi tidak ada catatan lain yang bisa tertinggal. TERBUKTI (tes): run yang timeout, mati,
mencetak keluaran rusak, gagal di preflight, tidak bisa dimulai, dan tidak pernah
melapor. Sesudah masing-masing, vault yang sama langsung bisa diperiksa lagi.

Uji nyata: satu run Testnet dihentikan di detik ke-25, di Windows. Nol proses `stellar`
tersisa saat slot dilepas, di kode baru maupun di kode lama (TERBUKTI): di Windows
keduanya menghentikan seluruh pohon proses. Kode lama di Linux hanya menghentikan
CLI-nya, sehingga `stellar` yang sedang berjalan bisa tertinggal (dibaca di kode).
Kode baru menghentikan satu grup proses di sana: TERBUKTI, lihat 5a.

## 5a. Bukti di Linux

TERBUKTI pada 2 Jan 2027, commit `69eefb6`, [run 53290767932](https://github.com/SkyBreak1927/sep56-vault-guard/actions/runs/53290767932).
`.github/workflows/tests.yml` menjalankan tes server, web, dan Rust di Ubuntu, lalu
membangun image dari `Dockerfile` dan mengujinya dengan `scripts/image-check.mjs`.
Tanpa secret. Akun Testnet dibuat di dalam kontainer dan ikut terhapus.

| Uji di dalam image | Hasil |
|---|---|
| Server hidup | `/health` menjawab `ok` |
| `TESTNET_SLOTS=2` sampai `"ready":2` | 35 detik sesudah server mulai menerima permintaan |
| Folder akun per slot | 14 alamat berbeda; 7 berkas di folder slot 2, 7 di folder bawaan |
| Dua run Testnet nyata bersamaan, satu per slot | Hasil sama dengan run sendirian: 11 PASS, dan 10 PASS + `donation_attack` FAIL |
| Memori dengan batas 512 MB dan 0,5 CPU | 65 MB untuk semua program, paling tinggi 72 MB dengan cache berkas; 6,2 detik CPU |
| Kontrol: hanya CLI yang dihentikan | 1 proses `stellar` masih hidup 2 detik kemudian |
| Timeout, RPC yang tidak pernah menjawab | Sebelum: 1 CLI dan 1 `stellar`. Sesudah: nol, tetap nol 3 detik kemudian |
| Timeout, run Testnet nyata | Sebelum: 1 CLI dan 4 `stellar`. Sesudah: nol, tetap nol 3 detik kemudian |

Kontrol itu menunjukkan bahwa masalahnya nyata di Linux bila hanya CLI yang dihentikan.
Di Linux memori bersama tidak dihitung berkali-kali, sehingga angkanya jauh di bawah RSS
Windows. Lebih dari 2 run bersamaan dan run Mainnet BELUM diukur di Linux.

## 6. Ukuran server dan nilai yang disarankan

Batas atas memori (RSS) kira-kira 85 MB untuk server, 110–135 MB per run Testnet, dan
35 MB per run Mainnet. Nilai di bawah dipilih supaya batas atas itu pun muat.
Baris 1 diukur penuh (425 MB). Baris 2 diukur dengan 5 Testnet + 5 Mainnet (910 MB);
dengan 10 Mainnet perkiraannya 1,1 GB. Baris 3 perkiraan (1,5 GB), BELUM diukur.
Angka Linux (5a) menunjukkan ukuran ini longgar; tunggu Metrics Render sebelum
menurunkannya.

| Ukuran | `TESTNET_SLOTS` | `MAINNET_SLOTS` | Cocok untuk |
|---|---|---|---|
| 512 MB, 0,5 CPU | 2 | 3 | Hari biasa. Sepuluh orang pada vault demo yang sama tetap langsung mulai |
| 2 GB, 1 CPU | 5 | 10 | **Pitch.** Sepuluh orang dengan vault yang berbeda-beda |
| 4 GB, 2 CPU | 10 | 10 | Sepuluh vault Testnet berbeda sekaligus |

- Halaman harga Render (dibaca 1 Jan 2027) tidak punya ukuran antara 512 MB dan 2 GB.
  Ukuran 2 GB, 1 CPU $25 per bulan dan ditagih per detik, jadi bisa dinaikkan hanya
  untuk hari pitch.
- **RPC sendiri: tidak wajib, tetapi disarankan untuk pitch.** Dengan RPC publik, 10
  pemeriksaan Mainnet yang berbeda selesai dalam 70 detik. Batas RPC publik tidak
  dijanjikan siapa pun, dan dari Render alamat IP-nya mungkin dipakai bersama layanan
  lain. Dengan RPC sendiri, naikkan `MAINNET_RPC_PER_SECOND` sesuai kuotanya.

## 7. Menyalakan dan mematikan di Render

Menyimpan perubahan env memulai deploy, dan run yang sedang berjalan hilang.

1. Deploy kode ini tanpa env baru. Jalankan satu run Testnet dan satu Mainnet, lalu
   catat memori puncak di Metrics.
2. Untuk pitch, naikkan instance ke 2 GB, 1 CPU.
3. Di Environment tambahkan, lalu simpan dengan deploy:

   ```text
   TESTNET_SLOTS=5
   MAINNET_SLOTS=10
   VISITORS_PER_ADDRESS=10
   ```

4. Tunggu `/health` berisi `"testnet_slots":{"configured":5,"ready":5}`. Perkiraan 3–5
   menit sesudah server hidup (35 detik per set di lokal; di Render BELUM). Lakukan ini
   paling lambat 30 menit sebelum pitch.
5. Coba beberapa vault bersamaan dan lihat Metrics. Turunkan slot bila memori melewati
   80% atau service restart sendiri.

**Mematikan:** hapus keempat env (`TESTNET_SLOTS`, `MAINNET_SLOTS`,
`VISITORS_PER_ADDRESS`, `MAINNET_RPC_PER_SECOND`), simpan dengan deploy, lalu kembalikan
ukuran instance. Tidak perlu ganti kode.

## 8. Risiko dan yang masih BELUM

- **Memori dan CPU di Render: BELUM.** Angkanya dari Windows, dan dari Linux di GitHub
  untuk 2 run Testnet.
- **Linux dengan lebih dari 2 run, atau dengan run Mainnet nyata: BELUM.**
- **Batas RPC publik dari alamat Render: BELUM.** Nilai 4 per detik diukur dari satu
  alamat rumah.
- `VISITORS_PER_ADDRESS=10` juga memberi satu orang iseng 10 run. Matikan setelah pitch.
- **Vault dengan token kustom.** Akun slot 2 dan seterusnya hanya punya XLM, sehingga
  baris yang butuh token menjadi INCONCLUSIVE `insufficient_token_balance`. Di Render
  semua set dibuat baru setiap kontainer mulai, jadi semua slot sama.
- **"Satu run per vault" hanya berlaku di dalam satu proses server.** Orang yang memakai
  CLI sendiri, atau dua kontainer yang hidup bersamaan saat deploy, masih bisa memeriksa
  vault yang sama pada waktu yang sama.
- **Transaksi yang sudah terkirim** saat run dihentikan masih bisa masuk ledger beberapa
  detik kemudian, ketika run berikutnya sudah mulai.
- Setiap deploy dengan 5 slot meminta 35 pendanaan Friendbot.
- Bila RPC Mainnet mati, preflight baru menyerah setelah 60 detik (sebelumnya segera),
  dengan `rpc_unavailable`. TERBUKTI dengan CLI asli; begitu juga RPC yang terus
  menjawab 429 (41 detik).
- Pekerjaan dan antrean tetap di memori: restart menghapus semuanya.

## 9. Tampilan

| Keadaan | Gambar |
|---|---|
| Bergabung, sedang berjalan | `concurrent-runs/joined-1440.png`, `concurrent-runs/joined-375.png` |
| Bergabung, selesai | `concurrent-runs/joined-done-1440.png` |
| Slot penuh | `concurrent-runs/waiting-slots-full-1440.png`, `concurrent-runs/waiting-slots-full-375.png` |
| Antrean penuh | `concurrent-runs/queue-full-1440.png` |

Gambar diambil dari web dan server lokal dengan CLI tiruan, tanpa jaringan.
