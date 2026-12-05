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
