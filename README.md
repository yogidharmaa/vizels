# Vizels 1.1.0

**Tersembunyi di atas, siap saat dibutuhkan.**

Vizels (*Visor* + *Bezels*) adalah notch hitam kecil di tepi atas layar Windows. Saat diam ia
cuma menampilkan jam dan agenda berikutnya. Begitu ada yang penting (pengingat, rapat, notifikasi, lagu,
timer), notch memberi tahu sebentar, lalu kembali kecil. Dibangun dengan **Tauri 2 + Svelte 5 + Rust**,
penerus Island V.4.0 / NetSpeed Monitor.

**Pasang cepat:** unduh `Vizels_<versi>_x64-setup.exe` dari halaman
[Releases](https://github.com/yogidharmaa/vizels/releases/latest), atau lewat situs
https://yogidharmaa.github.io/vizels/. Windows 10/11 (64-bit), gratis, pembaruan otomatis dari dalam aplikasi.
Kalau muncul *"Windows protected your PC"*, klik **More info → Run anyway** (installer belum bertanda tangan
sertifikat berbayar).

## Isi Vizels

| Halaman | Isi |
| --- | --- |
| **Beranda** | Jam besar, cuaca (opsional), agenda berikutnya (dengan tombol **Gabung** rapat), pil notifikasi, timer, pemutar mini. Latarnya bisa diganti **foto atau GIF animasi** (lihat di bawah). |
| **Notifikasi** | Notifikasi Windows dari aplikasi lain (WhatsApp, Discord, browser, Outlook, dll.) dan riwayat notifikasi Vizels. Tandai ★ aplikasi yang penting supaya notifikasinya muncul sebagai pop-up di notch, dan **balas cepat** dari notch (WhatsApp, dll.). |
| **Pengingat** | Tulis bahasa sehari-hari (`besok jam 9 rapat`, `30 detik lagi cek oven`), atur tanggal/jam/detik manual, ulangi, tambahkan **pengingat awal** (mis. 10 menit dan 1 jam sebelumnya), dan **lampiran** (file, folder, link) yang tinggal diklik saat waktunya tiba. |
| **Kalender** | Google Calendar (baca + buat acara dengan warna dan pengingat sendiri), Google Tasks (baca, centang, tambah, ubah, hapus), dan **langganan iCal** (`.ics`, mis. LMS kampus). Agenda 7 hari ke depan, tombol **Gabung** untuk Meet / Zoom / Teams / Webex. |
| **Media** | Lagu yang sedang diputar (Spotify, browser, dll.): seek, acak, ulangi, volume per aplikasi, dan **lirik** sinkron (opsional, default mati). |
| **Timer** | Timer biasa dan Pomodoro (fokus, istirahat, istirahat panjang). |
| **Kecepatan** | Monitor internet dari NetSpeed Monitor: kecepatan live, total, laporan harian/mingguan/bulanan, ekspor PNG. |

Aplikasi tersedia dalam **Bahasa Indonesia** dan **English** (Pengaturan → Umum → Bahasa). Halaman yang tampil dan
urutannya bisa diatur di Pengaturan → Tampilan.

### Baru di 1.1.0

- **Tema Beranda (foto / GIF).** Pasang PNG, JPG, WebP, atau GIF animasi (maks. 10 MB) di Pengaturan → Tampilan →
  *Tema Beranda*. Pilih **Banner atas** (memudar halus ke hitam di atas agenda) atau **Penuh** (seluruh Beranda,
  kartu seperti kaca buram). Geser dan zoom untuk mengatur crop dengan pratinjau langsung, kontras teks diatur
  otomatis menurut terang-gelapnya gambar, dan GIF tetap bergerak (dijeda kalau *Kurangi animasi* aktif).
  Gambar disimpan lokal di `%APPDATA%\com.yogidharma.vizels` dan tidak pernah diunggah.
- **Perbaikan nama lokasi cuaca.** Di versi terpasang, nama kota sempat selalu tertulis "Lokasimu / Your area"
  (hanya jalan saat dijalankan dari kode sumber). Sekarang nama dicari lewat Rust, bukan lewat webview.
- **Notch lebih rapi.** Garis tipis 1 px di sambungan notch dan "bahu" melengkungnya hilang.

Sebelumnya (1.0.8–1.0.9): panel **Notifikasi Windows** (+ pemilih aplikasi dari Task Manager) dan balas cepat
WhatsApp, langganan **iCal**, **pengingat awal** kustom, lirik sinkron yang melebar sampai 488 px di notch kecil,
dan cuaca yang mencoba ulang mencari nama kota. Catatan lengkap tiap versi ada di halaman Releases.

---

## 1. Yang perlu dipasang (hanya kalau mau build sendiri)

| Kebutuhan | Catatan |
| --- | --- |
| **Node.js ≥ 22.12** | https://nodejs.org |
| **Rust (MSVC)** | https://rustup.rs → pilih *default* (stable-x86_64-pc-windows-msvc) |
| **Visual Studio Build Tools** | centang *Desktop development with C++* (MSVC + Windows SDK) |
| **WebView2 Runtime** | sudah ada di Windows 10/11 |

## 2. Build

```powershell
git clone https://github.com/yogidharmaa/vizels.git
cd vizels
npm install
npm run tauri dev      # mode pengembangan
npm run tauri build    # installer
```

Hasil: `src-tauri\target\release\bundle\nsis\Vizels_<versi>_x64-setup.exe`.
Build Rust pertama agak lama (±3–6 menit), berikutnya cepat.

Kalau npm menolak menjalankan skrip `esbuild`: `npm install-scripts approve esbuild` lalu `npm rebuild esbuild`.
Kalau muncul error *native binding* `rolldown`: hapus `node_modules` dan `package-lock.json`, lalu `npm install` lagi.

> Beberapa hal hanya jalan di build rilis, bukan `tauri dev`: cek pembaruan otomatis dan entri
> "Jalankan saat login" Windows.

## 3. Google Calendar & Tasks (opsional)

Izin yang diminta:

| Scope | Dipakai untuk |
| --- | --- |
| `calendar.events` | Membaca acara **dan membuat acara baru** (tidak pernah mengedit atau menghapus acara yang sudah ada) |
| `calendar.calendarlist.readonly` | Daftar kalender yang bisa dipilih |
| `tasks` | Membaca, mencentang, menambah, mengubah, dan menghapus tugas |
| `openid email` | Menampilkan akun yang terhubung |

*Refresh token* disimpan di **Windows Credential Manager** (`Vizels/google-refresh-token`), tidak pernah di
file atau database. **Putuskan** = token dicabut dan dihapus. Tombol masuk ada di Pengaturan → Umum, dan di
Beranda ada pil **Hubungkan Google** selama belum masuk. Pengguna lama dari versi yang izinnya masih
`.readonly` akan melihat "Hubungkan ulang".

**Client OAuth.** Ada dua cara, pilih salah satu:

- **Bawaan build (disarankan):** salin `.env.example` menjadi `.env`, isi `VIZELS_GOOGLE_CLIENT_ID` dan
  `VIZELS_GOOGLE_CLIENT_SECRET`, lalu build. Pengguna cukup klik **Lanjutkan dengan Google**.
  `.env` tidak ikut ke Git. Saat build, cari baris `Google: client bawaan AKTIF` (atau `TIDAK ADA`) di output
  untuk memastikan kuncinya terbaca. `.env` boleh UTF-8 (dengan/tanpa BOM) atau UTF-16.
- **Manual:** Pengaturan → Kalender → Lanjutan → tempel Client ID dan secret → Simpan.

Membuat client di Google Cloud:

1. https://console.cloud.google.com → pilih / buat project.
2. **APIs & Services → Library** → aktifkan **Google Calendar API** dan **Google Tasks API**.
3. **Google Auth Platform → Branding**: nama aplikasi **Vizels** + email. **Audience**: *External*, tambahkan
   akun Google-mu di **Test users**.
4. **Data Access**: tambahkan scope `calendar.events` (bukan `.readonly`), `calendar.calendarlist.readonly`,
   dan `tasks` (bukan `tasks.readonly`).
5. **Clients → Create client → Desktop app** → salin Client ID dan secret.

Selama status masih **Testing**, Google mengakhiri izin setiap 7 hari dan Vizels akan meminta
"Hubungkan ulang". **Production tanpa verifikasi** (cukup untuk pemakaian sendiri dan tester):

1. **Branding**: isi *Application home page* `https://yogidharmaa.github.io/vizels/` dan *Privacy policy*
   `https://yogidharmaa.github.io/vizels/privacy.html` (situs dari folder `site/`, lihat bagian 7). Kalau Google
   menolak domain `github.io` di *Authorized domains*, kosongkan dulu kedua link itu; publish tetap bisa.
2. **Audience → Publish app → Confirm.** Status jadi *In production*; izin tidak lagi berakhir tiap 7 hari.
3. Di Vizels: Putuskan → Hubungkan sekali lagi. Google menampilkan layar *"Google hasn't verified this app"*:
   klik **Advanced → Go to Vizels (unsafe)**. Batasnya 100 akun Google.

Tidak perlu build ulang selama client ID-nya sama. Verifikasi penuh (tanpa layar peringatan, tanpa batas 100)
butuh domain sendiri + video demo, nanti sebelum rilis umum.

## 4. Kalender iCal (tanpa Google)

Pengaturan → Kalender → **Kalender iCal (URL)** → *Tambah iCal*: tempel link `https://…` atau `webcal://…`
(LMS kampus seperti Moodle, jadwal kuliah, kalender publik). Bisa dipakai walau tidak masuk Google.

- Link lengkap (sering memuat token pribadi) disimpan di **Windows Credential Manager** (`Vizels/ical-<id>`),
  tidak pernah di database atau log. Yang masuk database hanya nama, host, warna, dan pengingat.
- Sinkron tiap 15 menit (dan saat Beranda/Kalender dibuka), hanya-baca, maksimal 12 langganan.
- Tiap langganan punya warna dan **pengingat khusus** (maks. 5) untuk pop-up dan hitung mundur di notch,
  termasuk feed tanpa alarm seperti Moodle.
- Acara iCal memakai tampilan dan peringatan yang sama dengan Google Calendar (termasuk tombol **Gabung**).

## 5. Notifikasi Windows & balas cepat

Pengaturan → Pengingat → **Notifikasi Windows (aplikasi lain)**. Vizels membaca notifikasi yang tampil di Windows
lewat API resmi `UserNotificationListener`. Windows akan meminta izin **akses notifikasi** sekali; tombolnya ada
di halaman Notifikasi.

- Notifikasi dari semua aplikasi tersimpan di halaman **Notifikasi** (tab *Masuk*).
- Tab **Aplikasi** menampilkan aplikasi yang sedang berjalan (dibaca dari Task Manager). Tandai ★ aplikasi
  penting: hanya itu yang membuka pop-up di notch (atau nyalakan *Pop-up untuk semua aplikasi*).
- **Balas cepat:** ketik balasan langsung di notch. Vizels mengisi kotak balasan pada notifikasi Windows lewat
  UI Automation. Kalau balasan inline tidak tersedia atau ada beberapa chat yang mirip, teks disalin ke clipboard
  supaya tidak salah kirim.
- Semuanya diproses di PC. Tidak ada isi notifikasi yang dikirim ke mana pun.

## 6. Pindah dari Island

Vizels adalah aplikasi baru dan **mulai bersih** (tidak membaca data Island).

1. Di Island: Settings → Google → **Putuskan** (supaya token lama dicabut).
2. Uninstall Island (Settings Windows → Apps). Opsional: hapus folder `%APPDATA%\com.yogidharma.island`.
3. Pasang Vizels, pilih kegunaan di layar sambutan, hubungkan Google lagi, buat ulang pengingat.
4. Riwayat NetSpeed Monitor V.3 tetap bisa diimpor: Pengaturan → Umum → **Impor riwayat V.3**.

## 7. Cara pakai

| Aksi | Hasil |
| --- | --- |
| Arahkan kursor ke notch | Langsung terbuka. Kursor yang sekadar lewat tetap bisa mengklik di belakangnya |
| Kursor pergi dari notch | Menutup sendiri, kecuali sedang mengisi form, ada pengaturan yang belum disimpan, atau sedang menggeser sesuatu |
| Scroll, **‹ ›** di samping titik, atau **← →** | Pindah halaman (satu gerakan = satu halaman; setelah halaman terakhir kembali ke yang pertama) |
| **Esc** / klik kanan | Kembali satu langkah / tutup |
| **Ctrl+Alt+R** | Pengingat baru dari mana saja (bisa diganti di Pengaturan → Umum) |
| Seret file / folder ke notch | Form pengingat terbuka dengan lampiran (file tidak disalin, hanya ditautkan). Tidak bisa kalau Vizels berjalan sebagai Administrator (dibatasi Windows) |
| Video / game layar penuh | Notch jadi garis tipis (jendela yang di-maximize tidak terpengaruh) |
| Browser di-maximize | Saat kursor lewat di atas notch kecil, notch jadi tembus pandang sebentar supaya tab di belakangnya terbaca dan bisa diklik (aplikasi lain tidak) |
| Musik tanpa lirik | Notch kecil bergantian menampilkan lagu, jam, agenda, cuaca, dll. (isi, urutan, dan lamanya diatur di Pengaturan → Tampilan) |
| Ikon tray | Tampil/sembunyi, pengingat baru, pengaturan, keluar |

Notch selalu berada di tengah atas layar. Garis tepi berwarna (teal → biru), versi ramping, isi notch kecil, tema
Beranda, dan urutan halaman diatur di Pengaturan → Tampilan. Setiap pilihan di Pengaturan punya penjelasan satu baris.
Tombol keluar merah selalu terlihat di Beranda.

### Contoh kalimat pengingat

| Ketik | Jadi |
| --- | --- |
| `besok jam 9 meeting tim` | Besok 09:00 |
| `10 menit lagi angkat jemuran` · `30 detik lagi cek oven` | Dari sekarang |
| `jam 09:30:15 absen` | Sampai detik |
| `3 hari lagi jam 8 bayar kos` | Hari ke-3, 08:00 |
| `jam 3 sore telpon ibu` · `nanti malam jam 8 nonton bola` | Hari ini |
| `tgl 25 jam 10 bayar listrik` · `25/12 08:00 natal` | Tanggal tertentu |
| `tiap hari jam 7 minum obat` · `tiap senin jam 9 standup` · `hari kerja jam 8 cek email` | Berulang |
| `tomorrow 9am standup` · `in 45 sec tea` · `every monday 9am gym` | Bahasa Inggris juga bisa |

Tanggal, jam (sampai detik), dan pengulangan juga bisa dipilih lewat tombol di form. Pengingat awal bawaan
(Pengaturan → Pengingat) terisi otomatis di pengingat baru dan bisa diubah per pengingat.

## 8. Privasi & data

- Semua data lokal: `%APPDATA%\com.yogidharma.vizels\vizels.db` (SQLite). Foto/GIF tema Beranda juga di folder itu.
- Lampiran hanya **referensi** (path / URL + ID file NTFS agar file yang dipindah tetap ketemu). File asli
  tidak pernah disalin atau dihapus. File yang bisa dieksekusi dibuka dengan konfirmasi.
- Langganan iCal dan token Google disimpan di **Windows Credential Manager**, bukan di file atau database.
- Notifikasi Windows dibaca dan ditampilkan lokal. Bisa dimatikan di Pengaturan → Pengingat.
- Lirik **mati** sampai diaktifkan. Kalau aktif: dicari di folder `.lrc` pilihanmu lalu di LRCLIB, dan disimpan di cache lokal.
- Media dibaca dari kontrol media Windows, tanpa login ke Spotify.
- Cuaca (Pengaturan → Umum, bisa dimatikan) memakai **lokasi otomatis**: lokasi Windows dulu (izinkan di Setelan Windows →
  Privasi & keamanan → Lokasi → "Izinkan aplikasi desktop mengakses lokasi"), kalau tidak diizinkan ditebak dari alamat IP
  (GeoJS). Koordinat dibulatkan ±1 km sebelum dikirim ke BigDataCloud (nama kota) dan Open-Meteo (prakiraan). Kota yang
  diketik menggantikan lokasi otomatis; dengan kota, hanya nama kota dan koordinatnya yang dikirim ke Open-Meteo.
- Pemeriksaan pembaruan hanya meminta `latest.json` dari GitHub (bisa dimatikan: Pengaturan → Umum → Periksa otomatis).
- Kebijakan privasi lengkap: `site/privacy.html` (terbit di https://yogidharmaa.github.io/vizels/privacy.html).

## 9. Pembaruan & rilis

Vizels memeriksa versi baru dari **GitHub Releases** (tiap 6 jam, atau Pengaturan → Umum → **Cek sekarang**).
Kalau ada, notch menawarkan **Pasang**: unduh, pasang (jendela kecil Windows), lalu Vizels terbuka lagi.

**Persiapan (sekali):**

1. `powershell -ExecutionPolicy Bypass -File scripts\setup-updater.ps1` → membuat kunci di
   `%USERPROFILE%\.tauri\vizels.key` (minta password), menulis kunci publik ke `src-tauri\tauri.conf.json`,
   dan menyalin kunci rahasia ke clipboard. **Cadangkan file kunci + password-nya.**
2. GitHub repo → Settings → Secrets and variables → Actions → *New repository secret*:
   `TAURI_SIGNING_PRIVATE_KEY` (tempel), `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, dan (opsional, login Google
   bawaan) `VIZELS_GOOGLE_CLIENT_ID`, `VIZELS_GOOGLE_CLIENT_SECRET` dari `.env`.
3. GitHub repo → Settings → Pages → Source: **GitHub Actions** (untuk situs `site/`).

**Merilis versi baru (satu perintah):**

```powershell
powershell -ExecutionPolicy Bypass -File scripts\release.ps1 1.1.0
```

Skrip itu menaikkan versi di `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, dan
`src-tauri/tauri.conf.json`, lalu commit, membuat tag `v<versi>`, dan push. Ganti dulu isi *"What's new"*
(`releaseBody`) di `.github/workflows/release.yml`, karena teksnya tertulis tetap per versi.

Workflow `release.yml` membangun installer di Windows milik GitHub (±10–15 menit), membuat rilis berisi
`Vizels_x.y.z_x64-setup.exe` + `latest.json`, dan semua Vizels yang terpasang akan menawarkan pembaruan.
Build lokal (`npm run tauri build`) tetap jalan tanpa kunci; kunci hanya dipakai di GitHub.

## 10. Struktur

```
vizels/
├─ src/                          UI: Svelte 5 + TypeScript
│  ├─ shell/Notch.svelte         bentuk notch / pil, spring, hit-test, seret
│  ├─ shell/Compact.svelte       notch kecil (jam, hitung mundur, timer, lagu, lirik, widget bergantian)
│  ├─ pages/                     Beranda, Notifikasi, Pengingat, Kalender, Media, Timer, Kecepatan
│  ├─ views/                     Pager, Settings, ReminderForm (+ form/*), Alert, Toast, Confirm, Drop, Welcome
│  ├─ modules/                   kalender (Composer, iCal), pengingat, kecepatan
│  ├─ ui/                        komponen kecil (Toggle, Segmented, LeadEditor, HomeBgSettings, …)
│  ├─ lib/state.svelte.ts        store + state machine tampilan
│  ├─ lib/activity.ts            Activity Manager (prioritas, "mengintip")
│  ├─ lib/quickadd.ts            parser bahasa alami ID/EN
│  ├─ lib/homebg.ts              crop, zoom, dan kontras otomatis tema Beranda
│  ├─ lib/weather.ts · wheel.ts · remind.ts · ambient.ts · i18n.ts
├─ src-tauri/src/                Backend: Rust
│  ├─ notch.rs                   posisi, tembus klik pintar, menyelinap saat layar penuh, shortcut
│  ├─ reminders.rs · attachments.rs · timer.rs · speed.rs
│  ├─ google.rs                  OAuth PKCE, sinkron Calendar/Tasks, alert acara, Gabung
│  ├─ ical.rs                    langganan iCal (.ics), pengulangan RRULE, link di Credential Manager
│  ├─ sysnotif.rs                notifikasi Windows, daftar aplikasi berjalan, balas cepat
│  ├─ media.rs · audio.rs · lyrics.rs
│  ├─ db.rs · win.rs · tray.rs · commands.rs
│  ├─ updater.rs                 cek & pasang pembaruan (GitHub Releases)
│  └─ oauth_page.html            halaman browser setelah login Google
├─ site/                         situs GitHub Pages: beranda + kebijakan privasi
├─ scripts/                      setup-updater.ps1 (kunci pembaruan), release.ps1 (rilis satu perintah)
├─ .github/workflows/            release.yml (installer + latest.json), pages.yml (situs)
├─ docs/                         VIZELS_BLUEPRINT.md (rancangan & keputusan), IDEAS.md (catatan internal)
└─ tests/run.ts                  220 unit test
```

## 11. Pengembangan

```powershell
npm test                 # unit test logika UI
npm run check            # svelte-check
cd src-tauri; cargo check
cd src-tauri; cargo clippy
.\perf.ps1 -Seconds 60   # CPU & RAM vizels.exe + WebView2
```

`docs/VIZELS_BLUEPRINT.md` adalah acuan rancangan dan riwayat bug (baca dulu sebelum mengubah perilaku notch,
scroll, Google, atau updater).

## 12. Catatan jujur

- Vizels khusus **Windows 10/11** (memakai API Windows: GSMTC, Core Audio, Geolocator, UserNotificationListener).
- Installer belum bertanda tangan sertifikat berbayar, jadi SmartScreen menampilkan peringatan. Login Google
  juga masih berstatus *In production* **tanpa verifikasi** (layar "Google hasn't verified this app", batas
  100 akun). Keduanya direncanakan sebelum rilis umum.
- Balas cepat notifikasi bergantung pada UI Automation terhadap kartu notifikasi Windows dan bisa berubah
  mengikuti pembaruan Windows atau aplikasi chat. Kalau tidak bisa, teks disalin ke clipboard.
- Proyek ini dibuat dan diuji di satu PC Windows milik pembuatnya. Kalau ada yang tidak jalan di PC-mu,
  buka *issue* di GitHub dengan versi Windows dan langkah yang kamu lakukan.
