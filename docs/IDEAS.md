# Vizels — ide & catatan internal

Catatan pribadi, **bukan fitur yang dibangun** dan tidak ikut build (hanya file Markdown di `docs/`).
Jangan taruh secret di sini (repo publik).

## Notif saat agenda / tugas ditambah atau dihapus dari luar (dicatat 6 Des 2026)

**Maunya:** kalau aku menambah acara atau tugas lewat Google Calendar (web) atau HP, notch menampilkan pop-up
notifikasi seperti pengingat lain ("Acara baru: …" / "Tugas baru: …"), karena Vizels sudah sinkron otomatis.
Tambahan (user, 6 Des 2026): kalau acara/tugas **dihapus** dari luar, muncul juga pemberitahuan ("Acara dihapus: …" /
"Tugas dihapus: …"). Pemicunya = hasil perbandingan saat sinkron (id yang tadinya ada lalu hilang). Berlaku hanya
untuk perubahan dari luar: apa pun yang ditambah/dihapus lewat Vizels sendiri TIDAK memunculkan notif.

**Bahan yang sudah ada di kode**
- `src-tauri/src/google.rs`: polling Calendar + Tasks tiap `SYNC_INTERVAL_SECS` (60 dtk) dan saat halaman dibuka.
  Jadi notif muncul paling lambat ±1 menit setelah acara dibuat di HP.
- Toast sudah ada (`store.toast()`, `pumpPopups`, riwayat notifikasi di Beranda); toast ditunda otomatis kalau ada draf
  form terbuka (`drafts`), jadi tidak mengganggu isian.
- Tidak perlu scope Google baru (cukup `calendar.events` + `tasks` yang sudah ada).

**Rancangan kasar**
1. Simpan daftar id acara/tugas dari sinkron sebelumnya. Setelah sinkron baru: id yang belum pernah ada = "baru",
   id yang tadinya ada tapi sekarang hilang = "dihapus" (simpan judulnya bersama id, karena datanya sudah tidak ada
   di Google saat hilang).
2. **Sinkron pertama** (setelah login / aplikasi baru dibuka) hanya mengisi daftar id, TIDAK memunculkan notif
   (kalau tidak, semua agenda lama dianggap baru).
3. Lewati perbuatan Vizels sendiri: id yang dibuat dari Vizels (hasil `events.insert`, `gtask_id`) tidak memicu notif
   "baru"; tugas yang dihapus dari Vizels (satu arah ke Google) dicatat dulu sebagai "dihapus sendiri" sebelum sinkron
   berikutnya, supaya tidak memicu notif "dihapus". (Acara tidak bisa dihapus dari Vizels, jadi tidak perlu.)
4. Batasi: hanya acara/tugas dalam horizon tampilan (7 hari), maksimal 1 toast gabungan ("3 item baru" / "3 item dihapus") kalau banyak
   sekaligus (impor kalender, undangan massal).
5. Pengaturan: saklar "Beritahu saat ada acara/tugas baru atau dihapus dari Google" (default hidup), mungkin
   terpisah untuk acara dan tugas, atau untuk baru vs dihapus.
6. Tampil juga di riwayat notifikasi Beranda; klik membuka Kalender di tanggal itu.

**Hal yang perlu diputuskan nanti**
- Acara yang DIUBAH (waktu pindah) ikut diberi tahu? Awalnya cukup "baru" dan "dihapus". Acara yang dibatalkan
  (`status: cancelled`) diperlakukan sama seperti dihapus.
- Item yang hilang hanya karena keluar dari horizon 7 hari / sudah lewat BUKAN "dihapus": bandingkan hanya item yang
  masih berada di dalam jendela waktu sinkron.
- Undangan dari orang lain (status "needsAction") dihitung sebagai baru? Kemungkinan ya, itu justru berguna.
- Tugas yang dicentang (selesai) di HP: bukan "dihapus"; tidak perlu notif, cukup hilang dari daftar.
- Bunyi/pulse notch: ikut aturan `alertPulse` / `alertPopup` yang sudah ada.

**Risiko:** id yang bergeser karena sinkron sebagian (error jaringan) bisa memicu notif ganda → hanya bandingkan
setelah sinkron *berhasil penuh*, dan simpan id secara lokal (SQLite) supaya restart tidak memicu ulang.

## Hemat kuota Google API saat beta (dicatat 6 Des 2026)

**Latar:** semua pengguna client ID bawaan berbagi kuota proyek yang sama. Dicek di Console (6 Des 2026):
- Tasks API: **50.000 permintaan/hari** (adjustable). Pemakaian dev 1 orang ≈ 3.000–3.400/hari.
- Calendar API: 10.000/menit, 600/menit/user, tanpa batas harian → bukan masalah.
- Alert kuota 80% sudah dibuat di Console untuk Tasks dan Calendar (email).

**Perkiraan:** ±3.000 permintaan Tasks/hari per pengguna yang menyala terus (polling 60 dtk, `SYNC_INTERVAL_SECS` di
`src-tauri/src/google.rs`) → 10 pengguna ≈ 60% kuota, ±15 pengguna ≈ batas.

**Rencana hemat (kerjakan kalau alert 80% berbunyi / pengguna mulai >10)**
1. Polling adaptif: 60 dtk saat notch dibuka / baru dipakai, ±5 menit saat idle (turun sampai ±80%).
   Catatan: ini menunda notif "agenda/tugas ditambah dari luar" sampai ±5 menit saat idle; samakan nilainya.
2. Hentikan polling saat PC terkunci / idle lama.
3. Minta hanya yang berubah (`updatedMin` / ETag) supaya respons kecil.
4. Kalau tetap kurang: ajukan kenaikan kuota lewat tombol Edit quota (setelah verifikasi Google).
Pengguna mahir bisa memakai client ID sendiri ("Atur Client ID") sehingga tidak berbagi kuota.

## Port ke Linux (dicatat 6 Des 2026, belum dikerjakan)

- UI Svelte, logika Google/cuaca/SQLite/timer/pengingat ikut jalan; updater Tauri mendukung AppImage/.deb.
- Perlu ditulis ulang: musik (SMTC → MPRIS/D-Bus), token Google (Credential Manager → Secret Service), monitor
  internet per aplikasi, buka file/folder (`explorer.exe` → `xdg-open`), jalan pintas, autostart, deteksi layar penuh.
- Tersulit: posisi notch. X11 mudah; Wayland melarang aplikasi biasa menentukan posisi/always-on-top (perlu
  `layer-shell`: ada di KDE/sway, TIDAK di GNOME).
- Kendala kerja: Claude tidak bisa membangun/menjalankan Linux di PC Windows ini → build lewat GitHub Actions (runner
  Ubuntu) + uji di VM/mesin Linux oleh user. Urutan aman: (1) job CI yang hanya mengompilasi, (2) UI tampil di VM,
  (3) Secret Service, musik, lalu posisi notch. Windows tetap dijaga lewat tes + `cargo check`.

## Catatan kuota (koreksi, 6 Des 2026)
Halaman Google (quota-pricing): Standard Tier gratis tanpa billing; kenaikan kuota di Standard Tier mungkin TIDAK bisa
(butuh Scaled Tier = billing, atau pengecualian "penggunaan internal"). Jadi jalan utama = hemat polling, bukan minta
kenaikan. Detail kuota Tasks ada di halaman kuota terpisah (belum dibaca).
