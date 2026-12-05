# Vizels 1.0.6

**Tersembunyi di atas, siap saat dibutuhkan.**

Vizels (*Visor* + *Bezels*) adalah notch hitam kecil di tepi atas layar Windows. Saat diam ia
cuma menampilkan jam dan agenda berikutnya. Begitu ada yang penting (pengingat, rapat, lagu,
timer), notch memberi tahu sebentar, lalu kembali kecil. Dibangun dengan **Tauri 2 + Svelte 5 + Rust**,
penerus Island V.4.0 / NetSpeed Monitor.

| Halaman | Isi |
| --- | --- |
| **Beranda** | Jam besar, cuaca (opsional), dua agenda berikutnya (dengan tombol **Gabung** rapat), riwayat notifikasi Vizels, timer, pemutar mini. |
| **Pengingat** | Tulis bahasa sehari-hari (`besok jam 9 rapat`, `30 detik lagi cek oven`), atur tanggal/jam/detik manual, ulangi, dan **lampiran** (file, folder, link) yang tinggal diklik saat waktunya tiba. |
| **Kalender** | Google Calendar (baca + buat acara dengan warna dan pengingat sendiri) & Tasks (baca, centang, tambah, ubah, hapus) (opsional), 7 hari ke depan, pilih kalender, tombol **Gabung** untuk Meet / Zoom / Teams / Webex. |
| **Media** | Lagu yang sedang diputar (Spotify, browser, dll.): seek, acak, ulangi, volume per aplikasi, dan **lirik** sinkron (opsional, default mati). |
| **Timer** | Timer biasa dan Pomodoro (fokus, istirahat, istirahat panjang). |
| **Kecepatan** | Monitor internet dari NetSpeed Monitor: kecepatan live, total, laporan harian/mingguan/bulanan, ekspor PNG. |

---

## 1. Yang perlu dipasang (sekali saja)

| Kebutuhan | Catatan |
| --- | --- |
| **Node.js ≥ 22.12** | https://nodejs.org |
| **Rust (MSVC)** | https://rustup.rs → pilih *default* (stable-x86_64-pc-windows-msvc) |
| **Visual Studio Build Tools** | centang *Desktop development with C++* (MSVC + Windows SDK) |
| **WebView2 Runtime** | sudah ada di Windows 10/11 |

## 2. Build

```powershell
cd vizels
npm install
npm run tauri dev      # mode pengembangan
npm run tauri build    # installer
```

Hasil: `src-tauri\target\release\bundle\nsis\Vizels_1.0.6_x64-setup.exe`.
Build Rust pertama agak lama (±3–6 menit), berikutnya cepat.

Kalau npm menolak menjalankan skrip `esbuild`: `npm install-scripts approve esbuild` lalu `npm rebuild esbuild`.
Kalau muncul error *native binding* `rolldown`: hapus `node_modules` dan `package-lock.json`, lalu `npm install` lagi.

## 3. Google Calendar & Tasks (opsional)

Izin yang diminta hanya **baca**: acara kalender, daftar kalender, dan tugas (+ email untuk menampilkan akun).
*Refresh token* disimpan di **Windows Credential Manager** (`Vizels/google-refresh-token`), tidak pernah di
file atau database. **Putuskan** = token dicabut dan dihapus.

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
4. **Data Access**: tambahkan scope `calendar.events`, `calendar.calendarlist.readonly`, `tasks`.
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

## 4. Pindah dari Island

Vizels adalah aplikasi baru dan **mulai bersih** (tidak membaca data Island).

1. Di Island: Settings → Google → **Putuskan** (supaya token lama dicabut).
2. Uninstall Island (Settings Windows → Apps). Opsional: hapus folder `%APPDATA%\com.yogidharma.island`.
3. Pasang Vizels, pilih kegunaan di layar sambutan, hubungkan Google lagi, buat ulang pengingat.
4. Riwayat NetSpeed Monitor V.3 tetap bisa diimpor: Pengaturan → Umum → **Impor riwayat V.3**.

## 5. Cara pakai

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
| Ikon tray | Tampil/sembunyi, pengingat baru, pengaturan, keluar |

Posisi notch (tengah atas, melayang, kanan atas, bawah, bebas), garis tepi berwarna, versi ramping, isi notch kecil,
dan urutan halaman diatur di Pengaturan → Tampilan. Setiap pilihan di Pengaturan punya penjelasan satu baris.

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

Tanggal, jam (sampai detik), dan pengulangan juga bisa dipilih lewat tombol di form.

## 6. Privasi & data

- Semua data lokal: `%APPDATA%\com.yogidharma.vizels\vizels.db` (SQLite).
- Lampiran hanya **referensi** (path / URL + ID file NTFS agar file yang dipindah tetap ketemu). File asli
  tidak pernah disalin atau dihapus. File yang bisa dieksekusi dibuka dengan konfirmasi.
- Lirik **mati** sampai diaktifkan. Kalau aktif: dicari di folder `.lrc` pilihanmu lalu di LRCLIB, dan disimpan di cache lokal.
- Media dibaca dari kontrol media Windows, tanpa login ke Spotify.
- Cuaca (Pengaturan → Umum, bisa dimatikan) memakai **lokasi otomatis**: lokasi Windows dulu (izinkan di Setelan Windows →
  Privasi & keamanan → Lokasi → "Izinkan aplikasi desktop mengakses lokasi"), kalau tidak diizinkan ditebak dari alamat IP
  (GeoJS). Koordinat dibulatkan ±1 km sebelum dikirim ke BigDataCloud (nama kota) dan Open-Meteo (prakiraan). Kota yang
  diketik menggantikan lokasi otomatis; dengan kota, hanya nama kota dan koordinatnya yang dikirim ke Open-Meteo.
- Pemeriksaan pembaruan hanya meminta `latest.json` dari GitHub (bisa dimatikan: Pengaturan → Umum → Periksa otomatis).
- Kebijakan privasi lengkap: `site/privacy.html` (terbit di https://yogidharmaa.github.io/vizels/privacy.html).

## 7. Pembaruan & rilis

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

**Merilis versi baru (satu perintah):** `powershell -ExecutionPolicy Bypass -File scripts\release.ps1 1.0.7`
(naikkan versi di 4 file, commit, tag, push). Manualnya: naikkan versi di `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`,
commit + push, lalu:

```powershell
git tag v1.0.6
git push origin v1.0.6
```

Workflow `.github/workflows/release.yml` membangun installer di Windows milik GitHub (±10–15 menit), membuat
rilis berisi `Vizels_x.y.z_x64-setup.exe` + `latest.json`, dan semua Vizels yang terpasang akan menawarkan
pembaruan. Build lokal (`npm run tauri build`) tetap jalan tanpa kunci; kunci hanya dipakai di GitHub.

## 8. Struktur

```
vizels/
├─ src/                          UI: Svelte 5 + TypeScript
│  ├─ shell/Notch.svelte         bentuk notch / pil, spring, hit-test, seret
│  ├─ shell/Compact.svelte       notch kecil (jam, hitung mundur, timer, lagu, lirik)
│  ├─ pages/                     Beranda, Pengingat, Kalender, Media, Timer, Kecepatan
│  ├─ views/                     Pager, Settings, ReminderForm (+ form/*), Alert, Toast, Confirm, Drop, Welcome
│  ├─ lib/state.svelte.ts        store + state machine tampilan
│  ├─ lib/activity.ts            Activity Manager (prioritas, "mengintip")
│  └─ lib/quickadd.ts            parser bahasa alami ID/EN
├─ src-tauri/src/                Backend: Rust
│  ├─ notch.rs                   posisi, tembus klik pintar, menyelinap saat layar penuh, shortcut
│  ├─ reminders.rs · attachments.rs · timer.rs · speed.rs
│  ├─ google.rs                  OAuth PKCE, sinkron Calendar/Tasks, alert acara, Gabung
│  ├─ media.rs · audio.rs · lyrics.rs
│  ├─ db.rs · win.rs · tray.rs · commands.rs
│  ├─ updater.rs                 cek & pasang pembaruan (GitHub Releases)
│  └─ oauth_page.html            halaman browser setelah login Google
├─ site/                         situs GitHub Pages: beranda + kebijakan privasi
├─ scripts/setup-updater.ps1     kunci tanda tangan pembaruan (sekali)
├─ .github/workflows/            release.yml (installer + latest.json), pages.yml (situs)
├─ docs/VIZELS_BLUEPRINT.md      rancangan & keputusan
└─ tests/run.ts                  135 unit test
```

## 9. Pengembangan

```powershell
npm test                 # unit test logika UI
npm run check            # svelte-check
cd src-tauri; cargo clippy
.\perf.ps1 -Seconds 60   # CPU & RAM vizels.exe + WebView2
```

## 10. Catatan jujur

Kode ini disusun di lingkungan tanpa Windows dan tanpa unduh paket. Yang sudah dicek: Rust lolos
`cargo check` terhadap tiruan API (konfigurasi Windows & non-Windows, 0 error), semua skrip dan ekspresi
template lolos `tsc`, nama perintah/argumen/event IPC cocok dengan Rust, dan 135 unit test lulus di 5 zona waktu.
Build pertama di Windows masih mungkin memunculkan error kecil (tanda tangan fungsi crate). Kalau muncul,
salin pesan error-nya untuk diperbaiki.
