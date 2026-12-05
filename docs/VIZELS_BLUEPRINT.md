# Vizels 1.0.6 — Blueprint

**Vizels** (*Visor* + *Bezels*) — notch serbaguna untuk Windows: pengingat dengan lampiran, Google Calendar &
Tasks (baca + centang/tambah) dengan tombol Gabung rapat, media + lirik opsional, Timer/Pomodoro, dan monitor internet.
Penerus Island V.4.0 / NetSpeed Monitor V.3. Stack: **Tauri 2.13 + Svelte 5 (TypeScript) + Rust**.
Tagline: "Tersembunyi di atas, siap saat dibutuhkan." Identifier `com.yogidharma.vizels`, exe `vizels.exe`, versi 1.0.6.

Dokumen ini = acuan pengembangan berikutnya. Bagian 1–12 menggambarkan kode **seperti yang dibangun** (build ke-2,
4 Des 2026, plus perbaikan 1.0.1 dari uji pertama user, 5 Des 2026); bagian 13–16 berisi keputusan, penyimpangan dari
kanvas, daftar perbaikan 1.0.1, dan riwayat.

## 0. Status

- **1.0.0 (4 Des 2026):** dibangun di lingkungan tanpa Windows dan tanpa unduh paket, dari repo commit `b4d69fd`
  (Island V.4.0). User berhasil build + install di Windows hari yang sama; Island di-uninstall (data ikut dihapus).
  Tombol Google sempat abu-abu karena `.env` tidak terbaca saat build → isi client di Pengaturan → Kalender → Lanjutan.
- **1.0.1 (5 Des 2026):** perbaikan 27 poin dari uji pertama user (bagian 15).
- **1.0.2 (5 Des 2026):** maximize ≠ fullscreen (`IsZoomed`; taskbar user auto-hide), tombol keluar di Beranda, rim dua warna
  teal → biru, `.env` lebih tahan (BOM/UTF-16 + baris status di output build), diagnosa seret file (`drag.log` + peringatan
  saat berjalan sebagai Administrator).
- **1.0.3 (5 Des 2026):** seret file **berhasil** di PC user. Akar masalah: jendela dibuat `"visible": false` lalu `show()`
  → penerima drop wry tidak terpasang, file ditolak penerima bawaan WebView2 (🚫, tanpa `native enter` di `drag.log`).
  Perbaikan: `"visible": true` di `tauri.conf.json` (jendela transparan, langsung dipindah ke posisi notch).
  Plus: scroll touchpad, rim mengikuti lengkungan, notch tembus-pandang di atas tab, cuaca + riwayat notifikasi di Beranda,
  pintasan Google Calendar/Tasks, pemilih tanggal/jam tanpa tombol (bagian 15).
- **1.0.4 (5 Des 2026):** tembus-pandang hanya di atas **browser** yang di-maximize; cuaca dengan **lokasi otomatis**
  (lokasi Windows → tebakan IP), sakelar cuaca + lokasi otomatis, kota yang diketik menggantikan.
  Ditunda: notifikasi aplikasi lain (butuh MSIX bertanda tangan, rilis terpisah).
- **1.0.5 (5 Des 2026):** pembaruan dari dalam aplikasi (`tauri-plugin-updater` + GitHub Releases, workflow
  `release.yml`, kunci lewat `scripts/setup-updater.ps1`), halaman browser setelah login Google dirapikan
  (`oauth_page.html`), situs `site/` (beranda + kebijakan privasi, GitHub Pages) untuk Google **Production**,
  scroll/swipe pindah halaman ditulis ulang (`lib/wheel.ts`). Rencana tes terbuka ke beberapa orang sebelum rilis umum.
  Repo pindah ke `github.com/yogidharmaa/vizels`.
- **1.0.6 (5 Des 2026):** scroll sangat cepat merusak tata letak (titik halaman di atas, isi halaman terpotong di bawah).
  Penyebab: `{#key store.activePage}` di Pager; halaman yang sedang keluar ikut membaca `activePage` dan berganti isi.
  Perbaikan: `{#each [store.activePage] as page (page)}` (halaman keluar memegang isinya sendiri), `pageIn` menghapus
  `position` sisa `pageOut`, dan jeda minimum 140 ms antar-perpindahan (`minGapMs`). Rilis pertama lewat updater/GitHub.
- Verifikasi tiap rilis: `cargo check` terhadap stub API (cfg non-Windows + cfg Windows dipaksa) → 0 error; konverter
  `.svelte → .ts` + `tsc` → 0 error; props komponen, perintah/argumen/event IPC cocok (47 perintah, 19 event);
  lint pola Svelte 5; **135 unit test** lulus di 5 zona waktu.
- Titik rawan API yang hanya bisa dipastikan di Windows (lolos build 1.0.0 di PC user):
  - `windows` 0.62 Core Audio (`audio.rs`: `IMMDeviceEnumerator`, `IAudioSessionManager2`, `ISimpleAudioVolume`, `CoCreateInstance`);
  - `IReference<T>::Value()` untuk shuffle/repeat GSMTC (`media.rs`);
  - plugin dialog: `set_parent`, `blocking_pick_files`, `blocking_pick_folder`; plugin opener `open_path`;
  - global-shortcut `Shortcut::from_str` + `unregister_all`;
  - (1.0.4) `Geolocator::GetGeopositionAsyncWithAgeAndTimeout(TimeSpan, TimeSpan)` → `Geoposition.Coordinate().Point().Position()`
    (fitur Cargo `Devices_Geolocation`), dipanggil di `spawn_blocking`;
  - (1.0.5) `tauri-plugin-updater` 2.x: `app.updater_builder().timeout(..).build()?.check().await` →
    `Update::download_and_install(on_chunk, on_finish)`, `AppHandle::restart()`; config `plugins.updater`
    harus ada (pubkey kosong sampai skrip setup dijalankan). `Cargo.lock` belum memuat plugin: ter-update saat build.
- Uji setelah build: posisi notch (5 preset), buka cepat & tutup saat kursor pergi, layar penuh, seret file,
  form + popover, lampiran (buka, klik kanan, cari ulang), Google (hubungkan, pilih kalender, Gabung), media
  (seek, volume, shuffle/repeat Spotify), lirik (persetujuan, LRCLIB, `.lrc`), Timer/Pomodoro, rekam shortcut, `perf.ps1`.

## 1. Lapisan

| Lapisan | Lokasi | Tugas |
| --- | --- | --- |
| Notch Shell | `src/shell/Notch.svelte` | Bentuk notch (menempel tepi, sudut bawah bulat, "bahu" cekung) atau pil; lebar/tinggi/radius pakai `Spring`; konten cross-fade; view terukur (tinggi mengikuti isi, maks 420); hit-rect ke Rust; seret hanya di posisi Bebas. |
| Wajah kecil | `src/shell/Compact.svelte` | idle (jam + agenda), due, countdown (cincin + lonceng goyang di menit terakhir, tombol Gabung), timer, media (sampul, judul/lirik, equalizer), tucked. |
| Activity Manager | `src/lib/activity.ts`, `state.svelte.ts` | Pilih primary (prioritas, `Peeker` untuk hitung mundur), antrean pop-up per `id#popupKey`, halaman terkait (`pageOf`). |
| Halaman | `src/pages/*` lewat `views/Pager.svelte` | Dot scroll: Beranda, Pengingat, Kalender, Media, Timer, Kecepatan. |
| Backend | `src-tauri/src/*.rs` | Scheduler, SQLite, Win32, tray, shortcut, notifikasi, integrasi. |

## 2. Backend Rust (per file)

- `notch.rs` — `LABEL = "notch"`; preset posisi (`reposition`), anchor top/bottom, bentuk; poller kursor: dwell tetap
  `DWELL_MS = 120` (toleransi 6 px) sebelum notch kecil menangkap mouse, rect pasif, sensor seret file (LBUTTON ditekan
  di luar lalu masuk zona notch +28 px → interaktif); menyelinap dicek tiap 400 ms (hanya jendela **fullscreen** di
  monitor yang sama — maximize tidak); shortcut global (`apply_shortcuts`, `pause_shortcuts`, laporan gagal
  `notch:shortcuts`). Mode hantu **dihapus** di 1.0.1.
- `reminders.rs` — loop 1 dtk; due → `reminder:{id}` (data lampiran); ≤ 15 mnt → `reminder-next`; ulang
  daily/weekly/weekdays; basi > 12 jam digulir; notifikasi Windows "Pengingat · Vizels".
- `attachments.rs` — referensi saja (maks 20 per pengingat): `inspect`, `resolve` (cari ulang lewat ID file NTFS),
  `open` (konfirmasi untuk file eksekusi), `reveal` (`explorer /select`), `relink`, `remove`.
- `timer.rs` — Timer & Pomodoro di Rust (loop 500 ms); selesai → aktivitas `timer:done:{seq}` (95, pop-up) + notifikasi.
- `google.rs` — OAuth PKCE S256 + loopback; scope `openid email calendar.events
  calendar.calendarlist.readonly tasks`; token di Credential Manager `Vizels/google-refresh-token`;
  client bawaan dari `.env` saat build (`VIZELS_GOOGLE_CLIENT_ID/SECRET` via `build.rs` → `option_env!`), client manual
  di Pengaturan menimpanya; sinkron tiap 60 dtk + `google_sync_now(force)` (data > 30 dtk dianggap basi) + deteksi
  bangun dari sleep; backoff ≤ 300 dtk; kalender terpilih (kosong = primary), jendela hari ini 00:00 … +8 hari;
  pengingat popup per acara dari Google (cadangan: lead Pengaturan); tahap alert `rN` / `start` / `join`; `joinUrl`.
- `media.rs` — GSMTC: info lagu, posisi, shuffle/repeat/seek, kontrol; sampul dikirim terpisah (`media:art`) hanya saat
  lagu berganti; aktivitas media saat diputar atau dijeda < 30 dtk.
- `audio.rs` — volume per aplikasi lewat Core Audio (`ISimpleAudioVolume`, = Volume Mixer Windows).
- `lyrics.rs` — opsional: folder `.lrc` → LRCLIB `/api/get` → `/api/search`; cache `lyrics_cache` (negatif 3 hari);
  User-Agent `Vizels/<versi>`.
- `speed.rs` — sampling adaptor fisik 1 dtk, app per jam, alert (cooldown 45 dtk), laporan, impor V.3.
- `db.rs` — `vizels.db`: `kv`, `usage_hourly`, `usage_apps`, `reminders`, `reminder_attachments`, `lyrics_cache`.
- `win.rs` — FFI: kursor, LBUTTON, jendela depan (fullscreen / maximize / `pid`), monitor, `process_name(pid)`,
  `locate()` (lokasi Windows, WinRT `Geolocator`: umur maks 30 mnt, batas waktu 10 dtk), ID file NTFS (`GetFileInformationByHandle`,
  `OpenFileById`, `GetFinalPathNameByHandleW`), Credential Manager, `explorer /select`.
- `updater.rs` — cek pertama 45 dtk setelah start lalu tiap 6 jam (`updateAuto`, hanya build release), timeout 30 dtk;
  versi baru → aktivitas `update` (pop-up sekali per versi, Pasang / Nanti); `update_install` mengunduh dengan event
  `update:progress {phase: download|install|error, percent}`; Windows menutup Vizels saat installer (mode `passive`)
  berjalan lalu membukanya lagi. Endpoint `github.com/yogidharmaa/vizels/releases/latest/download/latest.json`.
- `oauth_page.html` — halaman hasil login di browser (berhasil / dibatalkan, ID/EN sesuai bahasa, logo, catatan
  privasi, tanpa sumber eksternal); diisi `google::oauth_page(ok, en)`.
- `settings.rs`, `state.rs`, `tray.rs`, `commands.rs`, `lib.rs` (single-instance, autostart, global-shortcut,
  notification, dialog, opener, updater). Dialog file dimiliki jendela notch (`set_parent`) agar tidak tertutup notch.

## 3. Kontrak IPC

**Perintah (47):** `notch_set_hit_rects(rects, passive)`, `notch_start_drag`, `notch_info`,
`shortcuts_pause(paused)`, `notch_focus`, `notch_hide`, `app_quit`, `open_url(url)`, `settings_get`,
`settings_save(settings)`, `speed_snapshot`, `speed_reset_session`, `usage_report(mode)`,
`export_report_png(data_url, file_name)`, `import_v3_history`, `activities_get`, `activity_action(id, action)`,
`reminders_list`, `reminder_add(title, due_at, repeat, attachments)`, `reminder_update(id, title, due_at, repeat, attachments)`,
`reminder_delete(id)`, `reminder_complete(id)`, `reminder_snooze(id, minutes)`, `attachment_inspect(paths)`,
`attachment_pick(kind)`, `attachment_open(id, confirmed)`, `attachment_open_target(kind, target, confirmed)`, `attachment_reveal(id)`, `attachment_relink(id, kind)`,
`attachment_remove(id)`, `google_status`, `google_data`, `google_connect`, `google_disconnect`, `google_sync_now(force)`,
`media_control(action, value)`, `media_art`, `lyrics_get`, `timer_get`, `timer_start(mode, minutes)`, `timer_toggle`,
`timer_reset`, `timer_add(seconds)`, `timer_skip`, `location_get` → `[lat, lon]` (error bila lokasi Windows mati),
`update_check` → `UpdateInfo | null`, `update_install`. `notch_info` kini juga berisi `version`.
`open_url` hanya menerima `http(s)://` + `ms-settings:privacy-location` (tombol "Buka Lokasi").

**Event (19):** `speed:tick`, `activity:upsert`, `activity:remove`, `settings:changed`, `reminders:changed`,
`google:status`, `google:data`, `timer:state`, `media:art`, `lyrics:data`, `notch:pointer`, `notch:anchor{anchor, shape}`,
`notch:tuck`, `notch:xray`, `notch:visible`, `notch:command`, `notch:notice`, `notch:shortcuts{failed}`,
`update:progress{phase, percent, error}`.

## 4. Aktivitas

| Sumber | id | Prioritas | Perilaku |
| --- | --- | --- | --- |
| Pengingat jatuh tempo | `reminder:{id}` | 100 | Pop-up "Waktunya!" + lampiran; tetap sampai Selesai/Tunda |
| Timer selesai | `timer:done:{seq}` | 95 | Pop-up 20 dtk (lanjut / ulang / tutup) |
| Acara kalender | `cal:{id}` | 90 | Mengintip per tahap; dengan Gabung hidup sampai acara selesai; pop-up 15 dtk (9 dtk tanpa Gabung) |
| Peringatan kecepatan | `speed-alert:{dir}` | 80 | Pop-up ramping 4,5 dtk |
| Google perlu login ulang | `google:reauth` | 70 | Pop-up |
| Versi baru tersedia | `update` | 65 | Pop-up 15 dtk sekali per versi (Pasang / Nanti) |
| Pengingat ≤ 15 mnt | `reminder-next` | 60 | Mengintip |
| Timer berjalan | (sintetis di UI) | 55 | Sisa waktu di notch kecil |
| Media | `media` | 40 (jeda 38) | Sampul + judul/lirik + equalizer; jeda > 30 dtk → kembali ke jam |

**Mengintip (`Peeker`):** hitung mundur tampil 8 dtk (`PEEK_MS`) di tiap tahap — pertama terlihat, 15 / 5 / 1 menit,
saat mulai — lalu notch kembali ke tampilan sebelumnya. Menit terakhir tetap tampil (cincin progres + lonceng goyang).
Tidak ada yang mengklaim → wajah default (kiri/kanan bisa diatur: jam + tanggal · agenda berikutnya).

## 5. Notch: posisi, ukuran, perilaku

- **Posisi:** tengah atas (notch), tengah atas melayang (pil), kanan atas (notch), tengah bawah (notch terbalik di atas
  taskbar), bebas (pil, bisa diseret).
- **Ukuran (prinsip O = batas atas):** compact 120–300 × 28 (ramping 24); halaman 440 (padding 16/22 px agar tidak
  terpotong sudut); form 500 (tinggi maks 470 agar pemilih tanggal muat); pengaturan 440; pop-up 420; konfirmasi 360;
  tinggi maks lain 420 lalu scroll; menyelinap 72×5 (isi disembunyikan, tanpa sisa garis).
- **Garis tepi berwarna** (default nyala, Pengaturan → Tampilan): rim 1,5 px teal → biru solid (#2DD4BF → #38BDF8) +
  bayangan teal; memudar di 6–22 px dekat tepi layar agar menyatu dengan "bahu" notch (mask `intersect, exclude`).
  Teal → ungu ditolak user (tengahnya jadi biru, seperti strip RGB); versi 0,55 tidak terlihat.
- **Tembus-pandang di atas tab (browser saja, 1.0.4):** jendela depan maximize di monitor yang sama
  (`Foreground.maximized`) **dan** prosesnya browser (`is_browser`: chrome, msedge, firefox, brave, opera, opera_gx,
  vivaldi, arc, zen, floorp, librewolf, waterfox, thorium; nama proses di-cache per `pid`) → dwell 450 ms (bukan 120)
  dan selama kursor di notch kecil yang belum terbuka, notch jadi transparan (event `notch:xray`) supaya judul tab
  terbaca dan bisa diklik tembus. Aplikasi lain yang di-maximize: notch solid, dwell 120 ms (permintaan user).
- **Tembus klik pintar** (selalu aktif, bukan pengaturan lagi): notch kecil tembus klik; menangkap mouse setelah kursor
  diam 120 ms lalu langsung terbuka. Notch kecil bertombol Gabung menunggu 700 ms sebelum membuka.
- **Menutup sendiri:** kursor keluar ≥ 450 ms (`LEAVE_MS`) → halaman / laporan / pengaturan terlipat, **kecuali** sibuk:
  form, konfirmasi, pengaturan yang belum disimpan, dialog file, kartu persetujuan lirik, atau `store.hold()` aktif
  (geser seek/volume, rekam shortcut). Klik latar halaman tidak lagi melipat (Esc / klik kanan / kursor pergi).
  **Draft Agenda (5 Des 2026):** form acara/tugas dan editor tugas yang sudah berisi perubahan memanggil `store.draft(true)`
  (bukan sekadar `hold`): notch tetap terbuka saat kursor pergi **dan saat jendela kehilangan fokus** (`onBlur` dulu
  melipat halaman walau `hold` aktif → draft hilang), dan popup/alert menunggu di antrean (`pumpPopups` ditahan) sampai
  draft disimpan/dibuang — sama seperti form Pengingat yang kotor. Form kosong tetap melipat seperti biasa.
  **Notif tidak boleh merusak draf (5 Des 2026):** (1) `hold/draft/setAsk` memakai `untrack` — dulu `$effect` form
  membaca penghitung yang ditulisnya sendiri, sehingga `drafts` berkedip lewat 0 dan alert yang antre lolos
  (`draft(false)` → `pumpPopups`) lalu membongkar form; (2) toast yang datang saat draf terbuka ditunda
  (`deferredToast`) dan tampil sekali ketika draf selesai; (3) jaring pengaman: isi form Agenda disalin ke variabel
  modul `resume` (Composer.svelte) selama kotor, dan `Calendar` membukanya lagi bila halaman sempat dibongkar
  (alert/toast/apa pun) — hanya `finish()` yang melupakannya. Alert sendiri tetap menunggu seperti form Pengingat.
  **Kartu buang-perubahan:** `src/ui/DiscardPrompt.svelte` memanggil `store.setAsk(true)` → `computeSize()` memakai ukuran
  `confirm`, jadi notch bermorf (pegas) seperti konfirmasi Pengingat. Kartu berukuran tetap (`VIEW_SIZES.confirm`) menempel
  di atas, di dalam latar hitam (`veilIn`: langsung menutup; `veilOut`: bertahan 140 ms sampai notch hampir kembali) —
  jadi notch menyusut mengelilingi kartu, bukan memencetnya; kartu sendiri `contentIn/contentOut` (delay 120 ms).
  `setAsk(false)` dipanggil di `onoutrostart` supaya notch langsung membesar, bukan menunggu fade-out. Esc = tetap
  mengedit, Enter = buang. Fokus dikembalikan ke elemen sebelumnya saat kartu ditutup (kalau tidak, Esc berikutnya
  jatuh ke handler window → `back()` → ke Beranda). `back()` juga mengabaikan Esc selama `navLocked` (form/draft terbuka).
- **Hapus notifikasi (5 Des 2026):** baris di Beranda keluar lewat `noticeOut` (transitions.ts, `|global` supaya tetap
  jalan saat seluruh blok hilang): geser ke kanan + pudar (62% waktu), lalu tinggi barisnya menutup supaya baris di
  bawah naik. "Hapus semua" menumpuk jeda 55 ms per baris dari atas; judul bagian memudar paling akhir. `.mid`
  `overflow-x: hidden` agar baris yang bergeser tidak memunculkan scrollbar samping.
- **Login Google (5 Des 2026):** tombolnya ada di Pengaturan → **Umum** → "Akun Google" (bukan tab Kalender; tab
  Kalender hanya menunjuk ke sana bila belum masuk) dan di Beranda sebagai pil biru **Hubungkan Google** (logo G
  empat warna `GoogleG.svelte` di atas pelat putih) selama belum terhubung. Menunggu browser bisa dibatalkan: tombol
  **Batal** → `google_connect_cancel` → `CONNECT_CANCEL` (AtomicBool, dicek tiap 100 ms oleh `wait_for_code`) →
  `Err("cancelled")` yang tidak dianggap galat (tanpa pesan merah). Menutup tab browser tidak terdeteksi, jadi
  Batal-lah jalan keluarnya (batas waktu tetap 4 menit).
- **Notch kecil saat musik tanpa lirik (5 Des 2026):** `ambientSlot` (state.svelte.ts, `ambientAt` di lib/ambient.ts)
  memutar lagu → widget lain: lagu tampil `mediaRotateSec` (default 30 dtk), tiap widget lain `mediaRotateHoldSec`
  (default 6 dtk, bisa diatur di Tampilan), urutan = `mediaRotateItems` (song, clock, agenda, weather, speed, today; `song` selalu ada).
  Agenda/cuaca dilewati bila kosong. Rotasi mulai dari lagu saat notch kembali melipat (`rotEpoch`); lagu baru TIDAK mereset rotasi:
  info lagu baru menunggu gilirannya supaya widget yang sedang tampil tidak tertimpa mendadak.
  Tidak berputar bila ada baris lirik di notch. Ganti widget = keluar ke atas, masuk dari bawah (`slotIn/slotOut`),
  equalizer tetap; lebar notch ikut isi (`compactWidth('media')`). Pengaturan: Tampilan → "Notch saat musik diputar".
- **Warna acara (5 Des 2026):** palet 24 warna Google Calendar di `src/lib/evcolor.ts` (hex diambil dari tangkapan
  layar pemilih Google; nama dari daftar user, "Cherry" dan "Cornflower" ditambah karena tidak ada di daftar).
  Google API hanya menerima 11 `colorId` → warna terdekat dikirim sebagai `colorId` (`nearest_color_id`, jarak redmean),
  warna persis disimpan di SQLite tabel `event_colors` (id acara → `#RRGGBB`, dibuang setelah 2 tahun) dan dimuat ke
  `GoogleState.event_colors`. Warna efektif `CalEvent.color` = pilihan lokal → `colorId` Google (hex modern) → warna
  kalender. Dipakai di titik hari, baris acara, kartu "Up next", Beranda, notch kecil, popup, daftar notifikasi, toast.
  Komponen mewarisi lewat `evVars()` (`--ev`, `--ev-ink`, `--ev-halo`, `--ev-fg`).
- **Pengingat acara (5 Des 2026):** form acara punya daftar pengingat (jumlah + menit/jam/hari/minggu, maks 5 dan 4 minggu
  = batas Google) yang dikirim sebagai `reminders.overrides` (popup). Awalnya diisi `defaultReminders` kalender (atau
  `calendarLeadMinutes`); tidak disentuh → dikirim `null` (default Google). Alert notch sudah mengikuti pengingat tiap acara
  (`follow_google_reminders`); acara seharian tidak punya pengingat (notch tidak mengingatkan acara seharian).
- **Shortcut:** Ctrl+Alt+R pengingat baru; bisa direkam ulang di Pengaturan (shortcut global dilepas selama merekam;
  gagal daftar → peringatan di baris itu, bukan toast).
- **Navigasi:** scroll / ‹ › / ←→ pindah halaman; setelah halaman terakhir kembali ke yang pertama (dan sebaliknya).
  Musik diputar → buka Beranda. Logika roda/touchpad di `lib/wheel.ts` (`WheelPager`, 12 unit test): satu *burst*
  (event tanpa jeda 140 ms) = satu gerakan; sumbu dikunci di awal burst; satu gerakan = satu halaman (ambang 24 px,
  satuan baris/halaman dinormalkan). Setelah berpindah, sisa burst diabaikan **kecuali** arah berbalik (≥ 4 px),
  kecepatan naik lagi setelah sempat turun (swipe baru di atas inersia: > titik terendah × 1,6 + 6, ≥ 60 ms), atau roda
  terus berputar stabil (≥ 50 px/event, tiap 450 ms). Roda mouse (event pertama ≥ 50 px, dx 0, atau mode baris) tidak
  memakai aturan "naik lagi", jadi putaran cepat tidak melompati halaman. Daftar yang masih bisa di-scroll ke arah itu
  memegang burst vertikal; di ujung daftar, roda pindah halaman (dulu daftar memegangnya selamanya → panel "diam").

## 6. Halaman & view

- **Beranda:** jam besar + tanggal + cuaca (Open-Meteo, refresh 30 mnt; baris "Cerah · Bogor · otomatis", tooltip
  maks/min, peluang hujan, sumber lokasi). Pengaturan → Umum: `weatherEnabled` (default nyala), `weatherAuto` (default
  nyala), `weatherCity` (opsional, menggantikan otomatis). Urutan tempat (`weather.ts`): kota → geocode Open-Meteo
  (cache `vizels.geo.<kota>`); otomatis → `location_get` (Windows) → kalau gagal GeoJS `get.geojs.io/v1/ip/geo.json`
  (lat/lon berupa string, cache 6 jam `vizels.geo.auto`); koordinat dibulatkan 2 desimal (±1,1 km); nama dari BigDataCloud
  `reverse-geocode-client` (`city || locality || principalSubdivision`, cache per sel `vizels.geo.name.<lang>.<lat>,<lon>`).
  Sumber `windows` / `ip` / `city`; IP → Pengaturan menampilkan saran + tombol "Buka Lokasi". `refreshWeather` memakai
  nomor urut agar hasil lama tidak menimpa yang baru. Di bawahnya: 2 agenda berikutnya (Gabung), **Notifikasi** (riwayat pop-up Vizels, 30 terakhir di
  `localStorage` `vizels.notices`, 3 tampil; klik = buka link acara / halaman terkait), timer mini, pemutar mini. Header: ikon gir + tombol keluar (merah) — user minta tombol keluar terlihat, jangan hanya di Pengaturan.
- **Pengingat:** tombol hijau "+ Tambah", daftar (klik = edit, badge 📎 n, aksi saat hover), CTA di keadaan kosong.
- **Kalender:** dikelompokkan per tanggal, acara lewat (opsional, redup), tugas, tombol Google resmi saat belum terhubung;
  header punya pintasan **Calendar ↗** (calendar.google.com) dan **Tasks ↗** (tasks.google.com), ikon generik bukan logo Google.
- **Media:** sampul 64 px, seek tipis di bawah "Artis · App", kontrol rapat di tengah, volume mini kanan, chip Lirik,
  kartu persetujuan, 3 baris lirik + offset + kredit.
- **Timer:** mode Timer/Pomodoro, cincin, preset, mulai/jeda/lewati/+1/reset.
- **Kecepatan:** kartu ↓/↑ + sparkline, statistik sesi/hari ini, laporan penuh (view `full`) + ekspor PNG.
- **View lain:** `welcome` (pilih kegunaan → halaman aktif), `settings` (6 tab: Umum, Tampilan, Pengingat, Kalender,
  Media, Speed), `form`, `drop`, `alert`, `toast` (punya halaman → chevron, hover membuka halaman itu), `confirm`
  (varian keycap Esc/Enter), `splash`.

## 7. Pengingat & lampiran

- Form: kolom keterangan (bahasa alami tetap bekerja; teks waktu yang terbaca dibuang dari judul), chip **tanggal** ·
  **jam:menit:detik** · **ulangi**, info "Berbunyi dalam …", pil `+5m | +1j | +1h`, lampiran sebagai mini slider
  (kartu 182 px, ‹ ›, wheel, fade kanan, titik), area unggah ringkas (Pilih file / Folder / Link), footer keycap.
- Popover dirender di dalam alur (di bawah chip) dan menyembunyikan lampiran/area unggah/footer selama terbuka:
  tanggal (hanya kalender bulan; klik tanggal = langsung dipakai & tertutup), jam (kolom jam : menit : detik diketik;
  indikator kursor; 2 digit → pindah otomatis ke bagian berikut; ↑↓/scroll/←→; Enter), ulangi (4 opsi + keterangan),
  link (deteksi Meet/Zoom/Teams/Docs/…). Tanpa tombol Pakai: klik area mana saja di notch di luar popover = tutup.
- Validasi: keterangan kosong → merah + getar + pesan. Batal dengan isian → konfirmasi "Buang pengingat ini?".
- Seret file ke notch: view `drop` → form dengan lampiran. Pop-up "Waktunya!": klik = buka, klik kanan = tampilkan di
  folder, file hilang → "Cari ulang".
- Parser: detik (`30 detik lagi`, `in 45 sec`, `09:30:15`), hari (`3 hari lagi`, `in 2 days`, `3 hari lagi jam 8`).

## 8. Google

- Kuota: Calendar 600 permintaan/menit/pengguna, Tasks 50.000/hari → sinkron tiap 60 dtk aman.
- **Production tanpa verifikasi** (1.0.5, untuk user + tester): Branding → homepage `yogidharmaa.github.io/vizels/`
  + privacy `…/privacy.html` (situs `site/`, workflow `pages.yml`); Audience → Publish app. Akibatnya: siapa pun bisa
  login, layar "Google hasn't verified this app" (Advanced → Go to Vizels), batas 100 pengguna, token tidak lagi
  berakhir 7 hari. Subdomain `github.io` bisa ditolak sebagai *Authorized domain* (laporan forum Google, Okt 2026):
  kosongkan link-nya kalau begitu. Verifikasi penuh (brand + scope sensitif: domain sendiri terverifikasi Search
  Console, video demo) sebelum rilis umum. Tanpa rebuild selama client ID sama; setelah publish: Putuskan → Hubungkan.
- Halaman browser setelah login: `oauth_page.html` (bagian 2).
- Tombol "Lanjutkan dengan Google" mengikuti pedoman resmi (pil putih, garis #747775, G 4 warna); setelah terhubung
  diganti baris akun + Sinkronkan + Putuskan.
- Gabung rapat: URL diambil dari hangoutLink → conferenceData video → URL di location/description yang cocok
  allowlist (https: meet.google.com, zoom.us/*.zoom.us, zoomgov.com, teams.microsoft.com, teams.live.com, *.webex.com).
  Hanya URL yang disimpan; description tidak dikirim ke UI. Muncul `joinLeadMinutes` (1/2/5/10, default 5) sebelum mulai
  sampai selesai; setelah Gabung diklik aktivitas disembunyikan.

## 9. Media & lirik

- Lagu dijeda tetap tampil 30 dtk, lalu jam + agenda. Judul panjang dipotong "…", bergulir hanya saat hover.
  Saat musik diputar notch kecil fokus ke lagu (tanpa jam). Ganti lagu → judul & sampul lama naik keluar, yang baru
  naik masuk (`trackIn` / `trackOut`).
- Tombol terasa langsung: play/pause berubah seketika (optimistis 2,5 dtk), lalu loop GSMTC poll cepat 150 ms × 10
  setelah tiap aksi. Seek: tekan-geser-lepas dengan pointer capture (`data-nodrag`). Volume: dikirim tiap ≤ 50 ms
  saat digeser (volume aplikasi itu saja via Core Audio, bukan volume utama Windows); nilai dari app diabaikan 1,5 dtk
  setelah dilepas agar slider tidak melompat balik.
- Lirik default mati; aktif lewat chip Lirik (kartu persetujuan) atau Pengaturan → Media (catatan LRCLIB tampil di bawah
  sakelar). Sumber: keduanya / LRCLIB / file `.lrc`; tampil di notch kecil (opsional); geser waktu ±10 dtk (langkah 0,25 dtk).
  Jam halus 5 Hz hanya saat lirik terlihat.

## 10. Timer / Pomodoro

Fokus 25 · istirahat 5 · panjang 15 · 4 ronde (diatur di Pengaturan → Pengingat). Fase berikutnya disiapkan,
"lanjut" = mulai fase itu. Notifikasi Windows saat selesai. Halaman ringkas (cincin 60 px). Pindah tab Timer ↔ Pomodoro
**tidak** menghentikan yang berjalan: tab lain menampilkan pengaturan + chip "sedang berjalan" untuk kembali; Mulai di
tab lain menggantikannya (dengan catatan).

## 11. Kecepatan

Port V.3: adaptor fisik saja, ambang ↓/↑ dengan satuan KB/s · MB/s · Kbps · Mbps, denyut kuning, pop-up, laporan
harian/mingguan/bulanan dengan daftar aplikasi, ekspor PNG 1920×1080, impor riwayat V.3 (idempoten).

## 12. Data & privasi

- `%APPDATA%\com.yogidharma.vizels\vizels.db`; cache WebView2 di `%LOCALAPPDATA%\com.yogidharma.vizels`.
- Token Google hanya di Credential Manager. Integrasi opt-in. Lampiran = referensi. Lirik opt-in.
- Kebijakan privasi publik: `site/privacy.html` (ID + EN, scope Google + Limited Use, layanan pihak ketiga, cara hapus).
- Pembaruan: hanya permintaan `latest.json` + installer ke GitHub; kunci rahasia updater di `%USERPROFILE%\.tauri\vizels.key`
  (di-ignore `*.key`) dan GitHub Secrets; kunci publik di `tauri.conf.json`.
- Cuaca (bisa dimatikan): lokasi Windows tidak keluar dari PC kecuali koordinat yang dibulatkan ±1 km (ke BigDataCloud
  untuk nama kota dan Open-Meteo untuk prakiraan); tanpa izin lokasi, alamat IP terlihat oleh GeoJS.
- Repo publik: `.env`, `*.db`, `*.pem`, `*.key`, `netspeed_stats.json`, `perf*.csv` di-ignore; dokumen di repo tanpa data pribadi.
- **Mulai bersih:** tidak ada kode yang membaca data Island (`com.yogidharma.island`, `Island/google-refresh-token`).

## 13. Keputusan user (4 Des 2026)

- Nama **Vizels**, versi 1.0.0, logo konsep B "V-Visor", rename menyeluruh, mulai bersih.
- Shortcut pengingat **Ctrl+Alt+R** (Ctrl+Alt+Space bentrok dengan Claude desktop).
- Lagu dijeda **30 dtk**; judul **"…" + marquee saat hover**; **tanpa jam** saat musik diputar.
- Fitur baru dari brainstorming: hanya **Gabung rapat** (mic/kamera, baterai, clipboard, cuaca, jadwal sholat, dll. tidak diambil). Cuaca kemudian diminta user (5 Des) untuk Beranda.
- Halaman Pengingat tanpa kartu contoh; Media ringkas dan kontrol di tengah, volume mini.
- Prinsip O: minimalis, hemat ruang; ukuran kanvas = batas atas.
- Speed bukan primadona: wajah default jam + agenda; speed jadi salah satu halaman.

## 14. Penyimpangan dari kanvas (catatan rilis)

- ‹ › diletakkan di samping titik di bawah (hemat lebar), bukan di sisi halaman.
- Header Beranda: gir + tombol keluar; keluar juga ada di Pengaturan → Umum dan tray.
- Popover form tampil di dalam alur, bukan melayang; area unggah lebih ringkas.
- Layar sambutan (welcome) saat pertama jalan.
- Chip Lirik di sel kiri grid kontrol Media; gelembung musik terpisah ditiadakan.
- Hover pada notch kecil bertombol Gabung menunggu 700 ms.
- Pengaturan berbentuk 6 tab; tinggi mengikuti isi tab.

## 15. Perbaikan 1.0.1 (uji pertama user, 5 Des 2026)

| Keluhan | Perbaikan |
| --- | --- |
| Timer/Pomodoro terlalu besar; pindah tab menghentikan timer | Halaman ringkas; tab hanya mengganti tampilan (bagian 10) |
| Scroll cepat loncat 2 halaman; mentok di ujung | Satu gerakan = satu halaman; berputar dari akhir ke awal |
| Lagu diputar membuka halaman Media | Membuka Beranda (pemutar mini → Media) |
| Notch hanya menutup kalau diklik | Menutup sendiri saat kursor pergi, kecuali sedang mengisi/menggeser (bagian 5) |
| Seek bar "nempel", klik kedua melipat notch; tombol telat | Pointer capture + `data-nodrag`; play/pause optimistis; poll cepat |
| Mode hantu tidak berguna, equalizer beku | Mode hantu dihapus (shortcut, tray, pengaturan, event) |
| Notch muncul-hilang tak konsisten (Alt+Tab), garis kecil saat tersembunyi | Menyelinap hanya saat fullscreen; isi disembunyikan saat menyelinap |
| Seret file di halaman Pengingat tidak terdeteksi | Zona drop tidak pernah mengecil di bawah kursor (`dropSize` ≥ view sebelumnya) |
| Cincin menit terakhir patah-patah | Transisi `stroke-dashoffset` 1 dtk linear |
| Dua tombol Tambah di Pengingat kosong | Tombol header hanya saat daftar berisi |
| Margin terlalu mepet | Padding halaman 16/22 px, lebar 440, baris titik lebih lega |
| Ganti lagu tanpa animasi | Judul & sampul slide naik |
| Volume tidak sinkron | Kirim realtime + tahan nilai lokal 1,5 dtk + baca ulang volume setelah diubah |
| Pemilih tanggal terpotong | Dua kolom (pilihan cepat + bulan), form maks 470, popover menggulir sendiri ke pandangan |
| Lampiran di form tidak bisa dibuka | Kartu bisa diklik (perintah `attachment_open_target`, konfirmasi untuk file eksekusi) |
| Pengaturan membingungkan | Mode hantu, tembus klik, jeda dwell dihapus; tiap sakelar punya penjelasan satu baris |
| Dua pengingat bersamaan, satu saja yang tampil | Badge "+n" di notch kecil; pop-up menampilkan "n sekaligus" + chip pengingat lain (klik = tampilkan) |
| Notch tak terlihat di aplikasi gelap | Garis tepi berwarna (bagian 5) |
| Jeda dwell terasa lambat | Tetap 120 ms, tanpa pengaturan |
| Halaman login Google kurang bagus | **Nanti** (permintaan user) |
| (1.0.2) Notch jadi garis tipis di browser maximize | Taskbar user auto-hide → maximize menyentuh semua tepi; jendela `IsZoomed` tidak dihitung fullscreen |
| (1.0.2) Tombol keluar tersembunyi di Pengaturan | Tombol power merah di header Beranda (dengan konfirmasi) |
| (1.0.2) Rim terlihat seperti RGB | Dua warna teal → biru |
| (1.0.2) Login Google masih minta kunci | `.env` tidak terbaca saat build; `build.rs` kini membaca BOM/UTF-16 dan mencetak `Google: client bawaan AKTIF/TIDAK ADA` |
| (1.0.3) Seret file ditolak (🚫) | **Beres:** `"visible": true` (lihat bagian 0) |
| (1.0.3) Sudut rim kotak di atas | Rim memudar dekat tepi layar |
| (1.0.3) Scroll touchpad kurang responsif | Kunci gesture lepas saat swipe baru (delta membesar lagi) atau roda diam 140 ms; ambang 24 px |
| (1.0.3) Notch menutupi tab browser | Tembus-pandang + dwell 450 ms di atas jendela maximize |
| (1.0.3) Notch musik terlalu mepet | Padding 18 px, lebar dihitung ulang |
| (1.0.3) UI drop kurang pas | Kotak garis putus lengkap, isi di tengah, jauh dari tepi |
| (1.0.3) Tanggal/jam terlalu ramai | Tanpa pilihan cepat, preset, dan tombol Pakai |
| (1.0.3) Tombol keluar kurang terlihat | Merah permanen |
| (1.0.3) Beranda sepi | Cuaca + riwayat notifikasi |
| (1.0.3) Notifikasi aplikasi lain di notch | **Belum bisa:** butuh `UserNotificationListener` Windows yang mensyaratkan identitas paket (MSIX bertanda tangan). Notifikasi Vizels sendiri kini tersimpan di Beranda |
| (1.0.4) Tembus-pandang juga di aplikasi lain | Hanya browser (daftar nama proses) |
| (1.0.4) Cuaca tidak tampil (kota kosong) | Lokasi otomatis default nyala: lokasi Windows → tebakan IP; kota yang diketik menggantikan |
| (1.0.5) Scroll/swipe cepat sering tidak pindah panel | `lib/wheel.ts`: daftar di ujung → pindah halaman; swipe baru di atas inersia & balik arah langsung dikenali |
| (1.0.6) Scroll terlalu cepat → notch rusak (titik di atas, isi terpotong) | Keyed each + reset posisi + jeda 140 ms antar-perpindahan |
| (1.0.5) Update harus build + install manual | Updater dalam aplikasi + rilis GitHub otomatis |
| (1.0.5) Halaman login Google kurang bagus | **Beres:** `oauth_page.html` |
| (1.0.5) Token Google berakhir tiap 7 hari | Publish ke Production (tanpa verifikasi dulu) + situs privasi |
| (1.0.2) Seret file ditolak (🚫) | Belum pasti. Ditambah: `win::is_elevated()` + toast bila Administrator (Windows/UIPI memblokir drag dari Explorer), `drag.log` di `%APPDATA%\com.yogidharma.vizels\` mencatat `sense dragging_in`, `ignore_cursor`, `native enter/drop/leave` |

Pertanyaan user yang dijawab (tanpa perubahan kode): isi notch saat diam mengikuti prioritas (bagian 4) — musik (40)
menguasai notch selama diputar; pengingat/acara hanya mengintip 8 dtk di tahap 15/5/1 mnt; jam + agenda hanya saat tidak
ada musik. Usulan berikutnya: selingan agenda saat musik diputar, notch "bernapas" saat pengingat, ringkasan pagi.

## 16. Riwayat & berikutnya

- **Island V.4.0 build 1 (3 Des 2026):** build release di Windows berhasil (PowerShell 5.1, Node 26, Rust 1.100 MSVC,
  VS Build Tools 2022). Perbaikan: `npm install-scripts approve esbuild`; `rolldown` → install ulang; `windows` 0.62 →
  crate `windows-future` 0.3 + `.join()`. Performa (60 dtk, 7 proses): diam 1,19% CPU / ±268 MB, aktif 1,76% / maks 367 MB;
  lonjakan berkala dari sampul media yang dikirim ulang → diperbaiki di Vizels (`media:art` terpisah).
- **Berikutnya:** buka tes ke beberapa orang (installer dari GitHub Releases, SmartScreen "Run anyway"); sebelum rilis
  umum: sertifikat code signing resmi, verifikasi Google (domain sendiri), lalu notifikasi aplikasi lain lewat
  `UserNotificationListener` dengan *sparse package* (identitas paket untuk exe NSIS; MSIX penuh tidak dipakai karena
  mengubah data, autostart, dan updater). User menolak tombol "Kirim masukan" dan info versi + log.
  Lainnya: centang Google Tasks (butuh scope tulis); tema terang; uji per-monitor DPI; ringkasan pemakaian mingguan.
- **Ikon:** `src-tauri/icons/*` dari konsep B. Sumber SVG (1024; varian kecil ≤ 48 px memakai V lebih tebal):

```svg
<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 120 120">
  <defs>
    <linearGradient id="v" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#2DD4BF"/>
      <stop offset="1" stop-color="#8B5CF6"/>
    </linearGradient>
  </defs>
  <rect x="0" y="0" width="120" height="120" rx="28" fill="#09090B"/>
  <rect x="0.75" y="0.75" width="118.5" height="118.5" rx="27.25" fill="none" stroke="#27272A" stroke-width="1.5"/>
  <path d="M36 0 H84 V8 A10 10 0 0 1 74 18 H46 A10 10 0 0 1 36 8 Z" fill="#000" stroke="#3F3F46" stroke-width="1.5"/>
  <path d="M33 42 L60 88 L87 42" fill="none" stroke="url(#v)" stroke-width="15" stroke-linecap="round" stroke-linejoin="round"/>
</svg>
```
