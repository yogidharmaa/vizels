# Vizels — catatan untuk Claude Code

Vizels: notch serbaguna untuk Windows (Tauri 2.13 + Svelte 5 + TypeScript + Rust). Pemilik: YogiDharma.
Repo: https://github.com/yogidharmaa/vizels (PUBLIK). Rancangan lengkap, keputusan, dan riwayat bug:
`docs/VIZELS_BLUEPRINT.md` — baca dulu sebelum mengubah perilaku notch, scroll, Google, atau updater.

## Aturan kerja
- Balas dalam **bahasa Indonesia** santai; jelaskan langkah dengan perintah PowerShell yang bisa langsung disalin.
- Repo publik: **jangan pernah** commit `.env`, `*.key`, `*.db`, password, client secret, atau email pribadi.
  Jangan minta user menempelkan secret ke chat.
- Google: Calendar **baca + buat acara** (`calendar.events`, bukan `.readonly`; hanya membuat acara baru, tidak
  mengedit/menghapus) + `calendar.calendarlist.readonly`. Tasks **baca + tulis** (`tasks`: centang, tambah, ubah,
  hapus, lihat selesai). Keputusan user 5 Des 2026 — jangan tambah scope lain. Plus `openid email`. Refresh token
  hanya di Windows Credential Manager. Console → Data Access harus berisi `calendar.events` (bukan `.readonly`) dan
  `tasks` (bukan `tasks.readonly`); pengguna lama perlu Putuskan → Hubungkan (panel menampilkan "Hubungkan ulang").
- Jangan pakai logo produk Google, KECUALI logo Google Tasks dan Google Calendar yang user berikan sendiri (5 Des 2026, `src/assets/google-tasks.png` /
  `google-calendar.png`, dipakai lewat `src/ui/GTasks.svelte` / `GCal.svelte` sebagai penanda; tombol tugas biru `#2684fc` = `.btn-gt`).
- Acara baru punya warna (palet 24 Google, `src/lib/evcolor.ts`) dan daftar pengingat (maks 5): warna persis disimpan lokal
  (`event_colors`), Google dapat `colorId` terdekat; warna dipakai di semua dot/daftar/popup (`evVars`). Form acara/tugas
  yang berisi perubahan memakai `store.draft()` supaya notch tidak melipat (kursor pergi / fokus pindah) dan alert menunggu.
- Commit/push hanya kalau user minta.
- Setelah mengubah kode: `npm test` (unit test), `npm run check` (svelte-check), dan `cd src-tauri; cargo check`.
- Rilis versi baru: `powershell -ExecutionPolicy Bypass -File scripts\release.ps1 <versi>`
  (naikkan versi di package.json, package-lock.json, Cargo.toml, tauri.conf.json → commit → tag → push).
  GitHub Actions `release.yml` membangun installer + `latest.json`; Vizels terpasang menawarkan "Pasang".
  Jangan menimpa `src-tauri/tauri.conf.json` utuh: berisi `plugins.updater.pubkey` milik user.

## Lingkungan user
- Windows, PowerShell 5.1, Node 26, Rust 1.100 (MSVC), VS Build Tools 2022. Proyek di `D:\Project\vizels`.
- Taskbar auto-hide (karena itu maximize ≠ fullscreen pakai `IsZoomed`), Chrome, Spotify, touchpad + mouse.
- Build lokal: `npm run tauri build` → `src-tauri\target\release\bundle\nsis\Vizels_<versi>_x64-setup.exe`.

## Keputusan user yang harus dipertahankan
- Tombol keluar merah terlihat di Beranda; rim dua warna teal→biru (bukan RGB).
- Tembus-pandang notch hanya di atas **browser** yang di-maximize.
- Cuaca: lokasi otomatis (Windows → IP), kota manual menggantikan.
- Pemilih tanggal/jam tanpa preset dan tanpa tombol Pakai.
- TIDAK ada tombol "Kirim masukan" dan info versi + log.
- TIDAK ada pilihan Posisi notch (6 Des 2026): notch selalu tengah atas; `settings.position` dipaksa `"top"` di `sanitize`.
- Login Google: tombol di Pengaturan → Umum (bukan Kalender) + pil "Hubungkan Google" di Beranda saat belum masuk; menunggu browser bisa dibatalkan (6 Des 2026).
- Notch kecil saat musik tanpa lirik berganti-ganti widget (lagu → jam/agenda/cuaca…), bisa diatur di Tampilan.
- Tugas Google ditambah lewat form Pengingat (saklar "Kirim juga ke Google Tasks"), bukan panel Tugas baru (5 Des 2026).
  Google Tasks API hanya menyimpan tanggal (jam dibuang): jam, ulangi, link, dan nama file masuk ke `notes`.
  Id tugas disimpan di kolom `gtask_id`/`gtask_list` tabel `reminders`; selesai/hapus di Vizels ikut ke Google (satu arah).

## Status (6 Des 2026)
- 1.0.5: updater (`tauri-plugin-updater` + GitHub Releases), halaman login Google baru (`src-tauri/src/oauth_page.html`),
  situs `site/` (beranda + privasi) via GitHub Pages (`pages.yml`), scroll panel ditulis ulang (`src/lib/wheel.ts`).
- Kunci updater dibuat ulang (password lama tidak cocok); tag `v1.0.5` dibuat ulang → cek apakah "Rilis Vizels" hijau
  dan Releases berisi `latest.json`.
- Situs Pages sempat gagal ("Deployment failed"); repo sudah Public, environment `github-pages` mengizinkan `main`.
  Cek https://yogidharmaa.github.io/vizels/.
- 1.0.6: patch scroll sangat cepat (`{#each [store.activePage] as page (page)}` di Pager, jeda 140 ms `minGapMs`).
- 1.0.7 (6 Des 2026, sudah dirilis): draf Acara/Tugas terpisah + prompt "simpan juga yang lain", notifikasi tidak
  menghapus draf, animasi hapus notifikasi di Beranda, login Google di Pengaturan → Umum + pil di Beranda + Batal,
  rotasi widget notch saat musik tanpa lirik (`mediaRotate*`), widget jam baru, padding notch kecil + line-height
  judul (descender tidak terpotong), pilihan Posisi dihapus. Catatan rilis ada di `releaseBody` `release.yml`
  (tertulis tetap per versi → ganti isinya tiap rilis).
- Belum dirilis (calon 1.0.8): cuaca mencoba ulang nama kota tiap 45 dtk (maks 4×) bila kosong ("Your area"),
  `sync_autostart` di `lib.rs` menulis ulang entri "Jalankan saat login" tiap startup (build rilis saja), situs `site/`
  (tombol unduh langsung + teks beranda baru). Ide/backlog internal ada di `docs/IDEAS.md` (notif agenda/tugas dari luar,
  hemat kuota Google, port Linux). Ganti isi "What's new" di `release.yml` sebelum rilis.
- Sisa data uji di Google: acara "Rapat event" dan tugas "probe" (hapus manual kalau masih ada).

## Berikutnya
1. Google Production tanpa verifikasi: Branding (homepage `https://yogidharmaa.github.io/vizels/`, privacy
   `.../privacy.html`; kosongkan kalau domain github.io ditolak) → Audience → Publish app → di Vizels Putuskan → Hubungkan.
2. Buka tes ke beberapa orang (link Releases; SmartScreen "More info → Run anyway").
3. Sebelum rilis umum: sertifikat code signing, verifikasi Google dengan domain sendiri, notifikasi aplikasi lain lewat
   `UserNotificationListener` + sparse package (bukan MSIX penuh).
