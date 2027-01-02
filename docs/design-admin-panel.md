# Pencatatan data, privasi, dan panel admin

Tanggal: 2 Januari 2027. Branch `extra/admin-panel`, induk `dev-extramile`. Di luar SOW 2.
`cli/` tidak berubah. **Belum menyala di mana pun**: migrasi belum dijalankan di Supabase,
dan `RECORDING_ENABLED` belum diisi di Render.

**TERBUKTI** = dijalankan, atau dibaca di kode bila ditulis begitu. **BELUM** = tidak dibuktikan.

## 1. Keadaan sebelumnya (TERBUKTI, dibaca di kode pada `fb35818`)

| Hal | Keadaan |
|---|---|
| Login | Supabase Auth: email dan kata sandi, Google, GitHub. Sesi di cookie (`web/src/lib/supabase*.ts`, `proxy.ts`). Gunanya hanya membuka unduhan CLI |
| Tabel dan migrasi | Tidak ada satu pun di repo, dan web tidak membaca tabel apa pun. Isi project Supabase yang live tidak diperiksa |
| Job | Hanya di memori backend, hilang 10 menit sesudah mulai atau saat restart |
| Alamat IP | Hash dengan kunci acak, di memori saja, untuk batas laju |
| Janji soal data di web | `/docs/limits`: "How long a finished job is kept: 10 minutes … in memory" dan "Jobs are not kept across a backend restart". Tidak ada halaman privasi. Kedua kalimat itu tetap benar untuk API, dan kini ditambah keterangan tentang catatan |

## 2. Aliran data

```text
browser ──POST /api/check──▶ backend (Render) ──service key──▶ Supabase
        ──POST /api/visit──▶        │                             ▲
                                    └ antrean di memori           │ sesi admin + RLS
browser admin ──/admin──▶ web (Vercel, server component) ─────────┘
```

- **Hanya backend yang menulis**, lewat antrean di memori (`server/recorder.js`). Jawaban ke
  pengguna tidak pernah menunggu database. Tiap penulisan dibatasi 5 detik dan dicoba 3 kali;
  antrean paling banyak 500. Selebihnya dibuang dan dihitung di log.
- **Panel membaca sebagai admin yang login**, dengan kunci publik dan cookie sesinya. Jadi
  Row Level Security berlaku juga untuk panel. Service key tidak ada di Vercel.

## 3. Pemberitahuan dan pencatatan menyala bersamaan

Ini diikat di kode, bukan di urutan deploy:

1. Web bertanya `GET /api/recording`. Hanya bila jawabannya `enabled: true`, keterangan di
   dekat tombol periksa dan di bagian bawah halaman muncul.
2. Hanya bila keterangan itu tampil, permintaan membawa `recording_notice: true`.
3. Backend **tidak mencatat** permintaan tanpa tanda itu. Web lama, `curl`, dan halaman yang
   gagal memuat keterangan tidak pernah tercatat.

`RECORDING_ENABLED=true` tanpa `SUPABASE_URL` atau `SUPABASE_SECRET_KEY` dianggap mati, dan
log menyebut nama yang kurang.

## 4. Data yang dicatat

| Tabel | Isi |
|---|---|
| `checks` | Satu baris per run: waktu diminta, mulai, dan selesai; durasi; jaringan; vault; versi dan commit alat; status tiap pemeriksaan; laporan JSON; akhir (`completed`, `not_supported`, `failed`, `timeout`; kosong = masih berjalan atau hilang karena restart) |
| `check_requests` | Satu baris per permintaan: bergabung atau tidak, ditolak karena apa, `user_id` bila login, ID tab |
| `visits` | Satu baris per halaman yang dibuka: ID tab, waktu, path, lama aktif, jenis perangkat, negara, domain perujuk |
| `daily_totals` | Jumlah per hari tanpa identitas, ditulis sebelum baris aslinya dihapus |
| `admins`, `admin_log` | Siapa admin, dan laporan apa yang mereka buka |

- **Tidak disimpan:** alamat IP, user agent, query string, `depositor`/`holder` sebagai kolom,
  dan teks galat. User agent dibaca sekali untuk memilih `phone`, `tablet`, atau `desktop`.
  Laporan JSON sendiri bisa memuat alamat publik yang dicetak CLI.
- **ID tab** acak, di `sessionStorage`, hilang saat tab ditutup. "Visits" di panel berarti
  tab, bukan orang.
- **Do Not Track / Global Privacy Control:** kunjungan tidak dikirim, dan backend juga
  menolaknya lewat header. Pemeriksaan tetap dicatat (ada keterangannya), tetapi tanpa ID tab.
- **Negara** diambil dari header `CF-IPCountry`. Apakah Render meneruskannya: BELUM. Bila
  tidak ada, kolomnya kosong.
- **`user_id`** hanya dari token login yang diperiksa ke Supabase. Token tidak disimpan.
- **Input yang ditolak sebagai alamat salah atau rahasia tidak dicatat sama sekali.**

## 5. Keamanan

- **Peran admin** di tabel `admins`, yang hanya bisa diubah lewat SQL Editor. `user_metadata`
  tidak dipakai, karena pengguna bisa mengubahnya sendiri.
- **Dua langkah.** `is_admin()` mensyaratkan `aal2` di token. Tanpa itu, semua fungsi panel
  menolak dan RLS mengembalikan nol baris.
- **Dua lapis.** Server web memeriksa `admin_state()` sebelum merender; selain admin mendapat
  404. Database memeriksa lagi di setiap fungsi dan lewat RLS.
- **Laporan** hanya keluar lewat `admin_open_report`, yang menulis `admin_log` dalam transaksi
  yang sama. Kolom `report` tidak bisa dibaca langsung, oleh admin pun tidak. Ekspor CSV juga
  dicatat.
- **Backend** hanya boleh menambah dan memperbarui. Ia tidak bisa membaca laporan, daftar
  admin, atau log lewat haknya sendiri.
- **Isi laporan** ditampilkan sebagai teks oleh React. Sel CSV yang diawali `=`, `+`, `-`, `@`
  diberi tanda kutip tunggal.
- **Laju** `POST /api/visit`: 60 per menit per alamat, dikali `VISITORS_PER_ADDRESS`.

## 6. Masa simpan dan penghapusan

- `purge_expired()` berjalan tiap malam di dalam database (`pg_cron`), jadi tetap jalan saat
  pencatatan atau backend mati. Panel menampilkan catatan tertua, dan memperingatkan bila
  melewati 12 bulan.
- Pengguna yang login menghapus riwayatnya di `/privacy#your-data`. Kaitannya dihapus bersama
  kunjungan dari tab yang sama. Run yang tidak lagi dikaitkan dengan permintaan siapa pun ikut
  terhapus beserta laporannya; run yang juga diikuti orang lain tetap ada tanpa kaitan itu.
- Menghapus akun di Supabase menghapus hal yang sama, kecuali kunjungannya.
- Run yang dihapus saat masih berjalan tidak muncul lagi ketika selesai.

## 7. Batas

- Angka bisa kurang: DNT, pemblokir, dan baris yang dibuang saat database mati tidak terhitung.
- Siapa pun bisa mengirim kunjungan palsu dengan `curl`. Batas laju hanya memperkecilnya.
- "Active accounts" adalah pengguna login yang menjalankan pemeriksaan, karena kunjungan tidak
  membawa identitas.
- Admin yang belum memasang langkah kedua dapat memasangnya sendiri saat pertama masuk. Siapa
  pun yang lebih dulu punya kata sandinya juga bisa. Karena itu pasang segera (langkah 9.5).
- Bila database mati, admin juga mendapat 404, karena perannya tidak bisa diperiksa.
- Apakah `sessionStorage` untuk statistik butuh persetujuan di Uni Eropa adalah pertanyaan
  hukum yang tidak dijawab di sini.

## 8. Bukti

| Yang diuji | Di mana | Hasil |
|---|---|---|
| Hak akses: anonim, pengguna A dan B, admin tanpa dan dengan dua langkah, kunci backend, peran palsu di `user_metadata` | `supabase/tests/access.test.mjs`, Supabase sementara di GitHub Actions | TERBUKTI, 13 tes |
| Penghapusan 12 bulan, angka harian, jadwal `pg_cron`, hapus riwayat sendiri, hapus akun | berkas yang sama | TERBUKTI |
| `/admin` untuk tiap peran, log pembukaan laporan, CSV, isi laporan sebagai teks, run dari awal sampai tersimpan | `supabase/tests/panel.test.mjs`, web dan backend asli dengan CLI tiruan | TERBUKTI, 5 tes |
| `RECORDING_ENABLED` mati tidak menulis apa pun; database mati, diam, atau galat; tanpa keterangan tidak dicatat; DNT dan GPC; batas laju | `server/test/recording.test.js` | TERBUKTI, 23 tes |
| Keterangan dan kunjungan di browser | `web/src/lib/test/recording.test.tsx` | TERBUKTI, 11 tes |
| Tampilan di 1440, 768, dan 375 px, termasuk kosong, galat, kode salah, dan hapus data | browser, database contoh di PC | TERBUKTI |
| Supabase live, Render, dan negara dari `CF-IPCountry` | | BELUM |

Gambar dengan data contoh: `docs/admin-panel/`.

## 9. Langkah penyalaan

Urutannya penting. Sebelum langkah 6 tidak ada yang tercatat.

1. **Isi kontak.** Ganti `[KONTAK: diisi Pandebu]` di `web/src/app/privacy/page.tsx`.
2. **Tayangkan kode** dengan pencatatan mati: gabungkan ke `main`, tunggu Vercel dan Render.
   `https://<backend>/api/recording` harus menjawab `{"enabled":false}`.
3. **Supabase, tabel.** Dashboard project → **SQL Editor** → **New query** → tempel seluruh isi
   `supabase/migrations/20270102120000_admin_panel.sql` → **Run**. Harus "Success". Lalu jalankan
   `select jobname, schedule, active from cron.job;`, harus ada `aegis-purge-expired`.
4. **Supabase, akun admin.**
   1. Daftar di `/sign-up` dengan alamat yang dipakai hanya untuk admin, dan konfirmasi emailnya.
   2. **Authentication** → **Users** → buka akun itu → salin **User UID**.
   3. **SQL Editor** → `insert into public.admins (user_id) values ('<User UID>');` → **Run**.
   4. **Authentication** → bagian Multi-Factor: TOTP harus menyala, untuk mendaftar dan memeriksa.
5. **Pasang langkah kedua.** Masuk di web, buka `/admin`, pindai kode QR, dan masukkan enam
   angka. Overview yang kosong berarti berhasil. Dari jendela tanpa login, `/admin` harus 404.
6. **Render, nyalakan.** Service `aegis-vault-backend` → **Environment** → **Add Environment
   Variable**:
   - `SUPABASE_URL`: alamat project, sama dengan `NEXT_PUBLIC_SUPABASE_URL` di Vercel.
   - `SUPABASE_SECRET_KEY`: Supabase → **Project Settings** → **API Keys** → **Secret keys** →
     buat satu khusus backend ini. Hanya di Render, tidak di Vercel atau repo.
   - `RECORDING_ENABLED` = `true`.

   **Save Changes**; Render menjalankan ulang service.
7. **Periksa.** `/api/recording` menjawab `{"enabled":true}`, keterangan muncul di dekat tombol,
   satu run demo muncul di **Checks**, dan kolom `country` di `visits` terisi atau kosong.

**Mematikan:** `RECORDING_ENABLED` = `false` di Render. Keterangan dan pencatatan berhenti
bersama; data yang ada tetap di sana dan tetap dihapus sesudah 12 bulan.

**Mencabut admin:** `delete from public.admins where user_id = '<User UID>';`. Berlaku seketika.
