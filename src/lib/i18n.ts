// UI strings (Indonesian default, English) + language-aware date & duration helpers.
import type { Lang, ReportMode } from './types';
import { pad2, dayDiff, parseDayKey } from './format';

const id = {
  'app.name': 'Vizels',
  'app.tagline': 'Tersembunyi di atas, siap saat dibutuhkan.',
  wm: 'Vizels 1.0 by YogiDharma',

  'page.home': 'Beranda',
  'page.reminders': 'Pengingat',
  'page.calendar': 'Kalender',
  'page.media': 'Media',
  'page.timer': 'Timer',
  'page.speed': 'Kecepatan',
  'pager.prev': 'Halaman sebelumnya',
  'pager.next': 'Halaman berikutnya',

  'home.next': 'BERIKUTNYA',
  'home.nothing': 'Tidak ada agenda dekat',
  'home.reminder': 'Pengingat',
  'home.event': 'Kalender',
  'home.task': 'Tugas',

  'face.today': 'Hari ini {v}',

  'speed.title': 'Kecepatan internet',
  'speed.download': 'UNDUH',
  'speed.upload': 'UNGGAH',
  'speed.peak': 'Puncak {v}',
  'speed.session': 'SESI',
  'speed.today': 'HARI INI',
  'speed.report': 'Laporan pemakaian',
  'speed.reset': 'Reset sesi',

  'report.title': 'Pemakaian Data Internet',
  'report.sub.daily': 'Hari ini ({date}) • Linimasa 24 jam',
  'report.sub.weekly': '7 hari terakhir',
  'report.sub.monthly': '6 bulan terakhir',
  'report.daily': 'Harian',
  'report.weekly': 'Mingguan',
  'report.monthly': 'Bulanan',
  'report.export': 'Ekspor',
  'report.download': 'Unduh',
  'report.upload': 'Unggah',
  'report.total': 'Total',
  'report.days7': '7 Hari',
  'report.month': 'Bulan ini',
  'report.apps': 'Aplikasi: {apps}',
  'report.today': 'Hari ini',
  'report.badge': 'Vizels  •  Laporan Pemakaian',
  'report.exportWm': 'Vizels 1.0 by YogiDharma',

  'alert.downTitle': 'Unduhan tinggi',
  'alert.upTitle': 'Unggahan tinggi',
  'alert.above': 'Di atas batas {v}',

  'rem.due': 'Waktunya!',
  'rem.dueAt': 'Jatuh tempo {t}',
  'rem.snooze': 'Tunda {n} mnt',
  'rem.done': 'Selesai',
  'rem.empty': 'Belum ada pengingat',
  'rem.emptyHint': 'Tambah lewat tombol hijau atau {key}',
  'rem.active': '{n} aktif',
  'rem.edit': 'Ubah',
  'rem.delete': 'Hapus',
  'rem.deleted': 'Pengingat dihapus',
  'rem.saved': 'Pengingat disimpan',
  'rem.updated': 'Pengingat diubah',
  'rem.completed': 'Pengingat selesai',
  'rem.snoozed': 'Ditunda {n} menit',
  'rem.overdue': 'Terlambat {d}',
  'rem.in': 'dalam {d}',
  'rem.now': 'Sekarang',
  'rem.addBtn': 'Tambah',
  'rem.addTip': 'Pengingat baru ({key})',
  'rem.files': '{n} lampiran',
  'rep.none': 'Sekali',
  'rep.daily': 'Harian',
  'rep.weekly': 'Mingguan',
  'rep.weekdays': 'Hari kerja',

  'form.new': 'Pengingat baru',
  'form.edit': 'Ubah pengingat',
  'form.placeholder': 'Keterangan, mis. Rapat evaluasi besok 09:30',
  'form.ringsIn': 'Berbunyi dalam {d}',
  'form.ringsNow': 'Berbunyi sekarang',
  'form.inPast': 'Waktu ini sudah lewat',
  'form.attachments': 'LAMPIRAN · {n}',
  'form.dropHere': 'Letakkan file / folder di sini atau',
  'form.dropNow': 'Lepaskan untuk melampirkan',
  'form.pickFile': 'Pilih file',
  'form.folder': 'Folder',
  'form.link': 'Link',
  'form.save': 'Simpan',
  'form.cancel': 'Batal',
  'form.keySave': 'simpan',
  'form.keyCancel': 'batal',
  'form.invalid': 'Tulis keterangan dulu sebelum menyimpan.',
  'form.untitled': 'Pengingat',
  'form.removeFile': 'Hapus lampiran',
  'form.scrollLeft': 'Geser ke kiri',
  'form.scrollRight': 'Geser ke kanan',
  'form.missing': 'File tidak ditemukan',
  'form.tooMany': 'Maksimal 20 lampiran',
  'form.plus5m': '+5m',
  'form.plus1h': '+1j',
  'form.plus1d': '+1h',
  'form.plus5mTip': 'Tambah 5 menit',
  'form.plus1hTip': 'Tambah 1 jam',
  'form.plus1dTip': 'Tambah 1 hari',
  'form.dateTip': 'Pilih tanggal',
  'form.timeTip': 'Pilih jam',
  'form.repeatTip': 'Ulangi',

  'date.today': 'Hari ini',
  'date.tomorrow': 'Besok',
  'date.nextMonday': 'Senin depan',
  'date.prevMonth': 'Bulan sebelumnya',
  'date.nextMonth': 'Bulan berikutnya',
  'date.apply': 'Pakai',

  'time.morning': 'Pagi',
  'time.noon': 'Siang',
  'time.afternoon': 'Sore',
  'time.evening': 'Malam',
  'time.hour': 'JAM',
  'time.minute': 'MENIT',
  'time.second': 'DETIK',
  'time.hint': 'Scroll atau ketik angka',

  'repm.none': 'Sekali',
  'repm.daily': 'Setiap hari',
  'repm.weekdays': 'Hari kerja',
  'repm.weekly': 'Setiap minggu',
  'repm.noneSub': '{date} · {time}',
  'repm.dailySub': 'Tiap hari, {time}',
  'repm.weekdaysSub': 'Senin–Jumat, {time}',
  'repm.weeklySub': 'Tiap {day}, {time}',

  'link.title': 'Tambah link',
  'link.placeholder': 'https://…',
  'link.detected': 'Terdeteksi otomatis dari alamat',
  'link.invalid': 'Alamat link tidak valid',
  'link.add': 'Tambah link',

  'drop.title': 'Lepaskan untuk membuat pengingat',
  'drop.sub': 'File tidak disalin, hanya ditautkan',

  'att.hint': 'Klik untuk buka · klik kanan: tampilkan di folder',
  'att.missing': '{name} hilang · Cari ulang',
  'att.execTitle': 'Buka file program?',
  'att.execMsg': '“{name}” bisa menjalankan program. Buka hanya jika kamu percaya sumbernya.',
  'att.open': 'Buka',
  'att.relinked': 'Lampiran ditemukan',
  'att.openFailed': 'Lampiran tidak bisa dibuka',

  'discard.title': 'Buang pengingat ini?',
  'discard.msg': '{what} belum disimpan.',
  'discard.text': 'Keterangan',
  'discard.time': 'waktu',
  'discard.files': '{n} lampiran',
  'discard.keep': 'Lanjut mengisi',
  'discard.discard': 'Buang',
  'list.and': 'dan',

  'cal.title': 'Agenda',
  'cal.today': 'Hari ini',
  'cal.tomorrow': 'Besok',
  'cal.allDay': 'Sepanjang hari',
  'cal.now': 'Berlangsung',
  'cal.startsIn': 'Mulai {d} lagi',
  'cal.startsNow': 'Dimulai sekarang',
  'cal.ended': 'Selesai',
  'cal.open': 'Buka',
  'cal.join': 'Gabung',
  'cal.dismiss': 'Tutup',
  'cal.noEvents': 'Tidak ada acara lagi',
  'cal.tasks': 'Tugas',
  'cal.noTasks': 'Tidak ada tugas jatuh tempo',
  'cal.overdue': 'Lewat',
  'cal.sync': 'Sinkronkan',
  'cal.synced': 'Sinkron {t}',
  'cal.never': 'Belum sinkron',
  'cal.notConnected': 'Google belum terhubung',
  'cal.connectHint': 'Hubungkan untuk melihat agenda & tugas (hanya baca)',
  'cal.openSettings': 'Buka Pengaturan',
  'cal.disabled': 'Kalender & Tasks dimatikan',

  'media.nothing': 'Tidak ada yang diputar',
  'media.hint': 'Putar musik di Spotify, browser, dll.',
  'media.disabled': 'Media dimatikan',
  'media.prev': 'Sebelumnya',
  'media.toggle': 'Putar / jeda',
  'media.next': 'Berikutnya',
  'media.shuffle': 'Acak',
  'media.repeat': 'Ulangi',
  'media.repeatOne': 'Ulangi satu lagu',
  'media.volume': 'Volume',
  'media.seek': 'Geser posisi lagu',
  'media.lyrics': 'Lirik',

  'lyr.consentTitle': 'Aktifkan lirik?',
  'lyr.consentMsg': 'Lirik diambil dari LRCLIB (komunitas) dan disimpan lokal.',
  'lyr.enable': 'Aktifkan',
  'lyr.later': 'Nanti',
  'lyr.loading': 'Mencari lirik…',
  'lyr.none': 'Lirik tidak ditemukan',
  'lyr.error': 'Lirik tidak bisa dimuat',
  'lyr.instrumental': 'Instrumental',
  'lyr.credit': 'Lirik: {src}',
  'lyr.offset': 'Geser waktu lirik',
  'lyr.plain': 'Lirik tanpa waktu',

  'timer.title': 'Timer',
  'timer.modeTimer': 'Timer',
  'timer.modePomodoro': 'Pomodoro',
  'timer.focus': 'Fokus',
  'timer.break': 'Istirahat',
  'timer.long': 'Istirahat panjang',
  'timer.start': 'Mulai',
  'timer.pause': 'Jeda',
  'timer.resume': 'Lanjut',
  'timer.reset': 'Reset',
  'timer.skip': 'Lewati',
  'timer.plus1': '+1 mnt',
  'timer.minus1': '−1 mnt',
  'timer.round': 'Ronde {n}/{m}',
  'timer.doneTitle': 'Waktu habis',
  'timer.focusDone': 'Sesi fokus selesai',
  'timer.breakDone': 'Istirahat selesai',
  'timer.startBreak': 'Mulai istirahat',
  'timer.startFocus': 'Mulai fokus',
  'timer.again': 'Ulangi',
  'timer.kicker': 'TIMER',
  'timer.min': 'mnt',
  'timer.ready': 'Siap · {phase}',
  'timer.paused': 'Dijeda',

  'reauth.title': 'Hubungkan ulang Google',
  'reauth.sub': 'Izin akses kedaluwarsa atau dicabut',
  'reauth.later': 'Nanti',
  'reauth.settings': 'Pengaturan',
  'upd.kicker': 'Pembaruan',
  'upd.title': 'Vizels {v} tersedia',
  'upd.sub': 'Sekarang {v} · menutup & terbuka lagi sendiri',
  'upd.install': 'Pasang',
  'upd.installV': 'Pasang {v}',
  'upd.label': 'Pembaruan',
  'upd.check': 'Cek sekarang',
  'upd.checking': 'Memeriksa…',
  'upd.latest': 'Sudah versi terbaru ({v})',
  'upd.available': 'Versi {v} tersedia (sekarang {cur})',
  'upd.downloading': 'Mengunduh pembaruan…',
  'upd.downloadingP': 'Mengunduh pembaruan… {n}%',
  'upd.installing': 'Memasang… Vizels akan terbuka lagi',
  'upd.error': 'Gagal memeriksa. Offline, atau belum ada rilis.',
  'upd.failed': 'Pembaruan gagal. Coba lagi nanti.',
  'upd.idle': 'Vizels {v}',
  'upd.auto': 'Periksa otomatis',
  'upd.autoDesc': 'Tiap 6 jam. Kalau ada versi baru, notch menawarkan untuk memasangnya.',
  'upd.restartNote': 'Vizels menutup sebentar lalu terbuka lagi',

  'btn.settings': 'Pengaturan',
  'btn.back': 'Kembali',
  'btn.sync': 'Sinkronkan',

  'toast.sessionReset': 'Sesi direset',
  'toast.sessionResetSub': 'Penghitung kembali ke 0.0 MB',
  'toast.exported': 'Laporan diekspor',
  'toast.exportFailed': 'Ekspor gagal',
  'toast.imported': 'Riwayat V.3 diimpor',
  'toast.importedSub': '{n} hari data pemakaian',
  'toast.welcome': 'Vizels siap',
  'toast.welcomeSub': 'Diamkan kursor di notch • {key} pengingat',
  'toast.error': 'Terjadi kesalahan',
  'toast.googleConnected': 'Google terhubung',
  'toast.googleDisconnected': 'Google diputus',
  'toast.shortcutFailed': 'Shortcut {key} dipakai aplikasi lain',
  'toast.shortcutFailedSub': 'Ganti di Pengaturan → Umum',
  'toast.timerStarted': 'Timer berjalan',

  'confirm.resetTitle': 'Reset sesi?',
  'confirm.resetMsg': 'Penghitung sesi akan kembali ke 0.0 MB.',
  'confirm.reset': 'Reset',
  'confirm.cancel': 'Batal',
  'confirm.leaveTitle': 'Buang perubahan?',
  'confirm.leaveMsg': 'Ada perubahan yang belum disimpan. Keluar tanpa menyimpan?',
  'confirm.leave': 'Buang',
  'confirm.deleteTitle': 'Hapus pengingat?',
  'confirm.deleteMsg': '“{title}” akan dihapus. File lampiran tidak ikut terhapus.',
  'confirm.delete': 'Hapus',
  'confirm.disconnectTitle': 'Putuskan Google?',
  'confirm.disconnectMsg': 'Token dicabut dan dihapus dari Windows Credential Manager.',
  'confirm.disconnect': 'Putuskan',
  'confirm.quitTitle': 'Keluar dari Vizels?',
  'confirm.quitMsg': 'Pengingat dan timer tidak berbunyi selama Vizels tertutup.',
  'confirm.quit': 'Keluar',

  'set.title': 'Pengaturan',
  'set.discard': 'Buang',
  'set.save': 'Simpan',
  'set.saving': 'Menyimpan…',
  'set.saved': '✓ Tersimpan',
  'set.tab.general': 'Umum',
  'set.tab.look': 'Tampilan',
  'set.tab.reminders': 'Pengingat',
  'set.tab.calendar': 'Kalender',
  'set.tab.media': 'Media',
  'set.tab.speed': 'Speed',
  'set.language': 'Bahasa',
  'set.splash': 'Animasi pembuka',
  'set.login': 'Jalankan saat Windows menyala',
  'set.shortcutQuick': 'Shortcut pengingat baru',
  'set.record': 'Tekan kombinasi…',
  'set.none': 'Tidak ada',
  'set.change': 'Ubah',
  'set.clear': 'Hapus',
  'set.shortcutTaken': 'Dipakai aplikasi lain',
  'set.shortcutHint': 'Ctrl / Alt / Shift / Win + huruf, angka, F1–F24 atau Spasi',
  'set.quit': 'Keluar dari Vizels',
  'set.data': 'Data',
  'set.import': 'Impor riwayat V.3',
  'set.localNote': 'Semua data tersimpan lokal di komputer ini.',
  'set.position': 'Posisi',
  'pos.top': 'Tengah atas (notch)',
  'pos.top-float': 'Tengah atas, melayang',
  'pos.top-right': 'Kanan atas',
  'pos.bottom': 'Tengah bawah',
  'pos.free': 'Bebas (bisa digeser)',
  'set.slim': 'Notch lebih tipis',
  'set.hover': 'Buka saat kursor di atas notch',
  'set.tuck': 'Sembunyi saat layar penuh',
  'set.faceLeft': 'Notch kecil · kiri',
  'set.faceRight': 'Notch kecil · kanan',
  'face.clockDate': 'Jam + tanggal',
  'face.clock': 'Jam',
  'face.speed': 'Kecepatan',
  'face.todayData': 'Data hari ini',
  'face.next': 'Agenda berikutnya',
  'face.none': 'Kosong',
  'set.pages': 'Halaman (dot scroll)',
  'set.moveUp': 'Naikkan',
  'set.moveDown': 'Turunkan',
  'set.reduceMotion': 'Kurangi animasi',
  'set.winNotify': 'Notifikasi Windows',
  'set.winNotifyHint': 'Juga muncul di notifikasi Windows, termasuk saat Vizels disembunyikan.',
  'set.snooze': 'Durasi tunda',
  'set.pomodoro': 'Pomodoro',
  'set.pomoFocus': 'Fokus',
  'set.pomoBreak': 'Istirahat',
  'set.pomoLong': 'Istirahat panjang',
  'set.pomoRounds': 'Ronde per set',
  'set.min': '{n} mnt',
  'set.google': 'Akun Google',
  'set.connectedAs': 'Terhubung: {email}',
  'set.connecting': 'Menunggu login di browser…',
  'set.notConnected': 'Belum terhubung',
  'set.disconnect': 'Putuskan',
  'set.calendar': 'Acara kalender',
  'set.tasks': 'Google Tasks',
  'set.calendars': 'Kalender yang ditampilkan',
  'set.calendarsHint': 'Tidak dicentang semua = kalender utama.',
  'set.followReminders': 'Ikuti notifikasi Google',
  'set.followHint': 'Ingatkan sesuai waktu notifikasi yang diatur di tiap acara Google.',
  'set.lead': 'Ingatkan sebelum acara',
  'set.leadHint': '(acara tanpa notifikasi)',
  'set.pastEvents': 'Tampilkan acara yang sudah lewat hari ini',
  'set.join': 'Tombol Gabung rapat',
  'set.joinLead': 'Muncul sebelum mulai',
  'set.advanced': 'Lanjutan',
  'set.clientId': 'Client ID',
  'set.clientSecret': 'Client secret',
  'set.clientHint': 'Opsional: OAuth client tipe Desktop app milikmu sendiri.',
  'set.builtIn': 'Memakai client bawaan build ini.',
  'set.openConsole': 'Buka konsol',
  'set.scopeNote': 'Hanya baca: acara, daftar kalender, dan tugas.',
  'set.mediaToggle': 'Tampilkan yang sedang diputar',
  'set.mediaHint': 'Lagu dari Spotify, browser, dan pemutar lain.',
  'set.lyrics': 'Lirik lagu',
  'set.lyricsHint': 'Lirik yang sinkron dengan lagu. Mati sampai kamu aktifkan.',
  'set.lyricsSource': 'Sumber',
  'src.both': 'Keduanya',
  'src.lrclib': 'LRCLIB',
  'src.local': 'File .lrc',
  'set.lyricsNotch': 'Tampil di notch kecil',
  'set.lyricsFolder': 'Folder .lrc',
  'set.pick': 'Pilih',
  'set.lyricsOffset': 'Geser waktu',
  'set.speedAlerts': 'Peringatan kecepatan',
  'set.pulse': 'Denyut kuning',
  'set.popup': 'Pop-up di notch',
  'set.down': '↓ Unduh',
  'set.up': '↑ Unggah',
  'set.loginDesc': 'Vizels langsung siap setiap kali Windows menyala.',
  'set.splashDesc': 'Logo singkat saat Vizels mulai.',
  'set.shortcutDesc': 'Buka form pengingat dari aplikasi mana pun.',
  'set.hoverDesc': 'Kursor yang sekadar lewat tetap bisa mengklik di belakangnya. Kalau mati, klik notch untuk membuka.',
  'set.edgeGlow': 'Garis tepi berwarna',
  'set.edgeGlowDesc': 'Supaya notch tetap terlihat di atas aplikasi gelap.',
  'set.slimDesc': 'Notch kecil 24 px, bukan 28 px.',
  'set.tuckDesc': 'Jadi garis tipis saat menonton video atau bermain game layar penuh. Jendela yang di-maximize tidak terpengaruh.',
  'set.reduceMotionDesc': 'Animasi lebih sederhana dan cepat.',
  'set.calendarDesc': 'Acara Google Calendar di Beranda dan halaman Kalender.',
  'set.tasksDesc': 'Tugas Google Tasks yang punya tenggat.',
  'set.pastEventsDesc': 'Acara hari ini yang sudah selesai tetap tampil, redup.',
  'set.joinDesc': 'Untuk rapat Google Meet, Zoom, Teams, dan Webex.',
  'set.lyricsNotchDesc': 'Baris yang sedang dinyanyikan muncul di notch kecil.',
  'set.pulseDesc': 'Tepi notch berdenyut saat kecepatan melewati batas.',
  'set.popupDesc': 'Notch membuka pemberitahuan singkat.',
  'rem.moreDue': '{n} pengingat lain juga waktunya',
  'rem.alsoDue': 'Juga waktunya',
  'rem.dueCount': '{n} sekaligus',
  'notif.title': 'Notifikasi',
  'notif.clear': 'Hapus semua',
  'notif.dismiss': 'Tutup',
  'notif.justNow': 'baru saja',
  'notif.minAgo': '{n} mnt lalu',
  'notif.hourAgo': '{n} jam lalu',
  'wx.rain': 'peluang hujan hari ini {n}%',
  'set.weather': 'Cuaca di Beranda',
  'set.weatherDesc': 'Suhu dan peluang hujan hari ini. Data dari Open-Meteo.',
  'set.weatherAuto': 'Lokasi otomatis',
  'set.weatherAutoDesc': 'Pakai lokasi Windows; kalau tidak diizinkan, ditebak dari alamat IP.',
  'set.weatherCity': 'Kota',
  'set.weatherCityOver': 'Opsional. Kalau diisi, dipakai sebagai ganti lokasi otomatis.',
  'set.weatherCityDesc': 'Ketik nama kota.',
  'set.weatherPh': 'mis. Bogor',
  'set.weatherNotFound': 'Kota tidak ditemukan atau sedang offline.',
  'set.weatherNoPlace': 'Lokasi belum bisa ditentukan (offline?).',
  'set.weatherNow': 'Sekarang: {place}',
  'set.weatherIpHint': 'Perkiraan IP bisa meleset beberapa kota. Izinkan lokasi untuk aplikasi desktop di Windows agar lebih tepat.',
  'set.weatherOpenLoc': 'Buka Lokasi',
  'wx.auto': 'otomatis',
  'wx.here': 'Lokasimu',
  'wx.src.windows': 'lokasi Windows',
  'wx.src.ip': 'perkiraan dari IP',
  'wx.src.city': 'kota yang diketik',
  'cal.appCalendar': 'Calendar',
  'cal.appTasks': 'Tasks',
  'cal.openCalendar': 'Buka Google Calendar',
  'cal.openTasks': 'Buka Google Tasks',
  'toast.elevated': 'Vizels berjalan sebagai Administrator',
  'toast.elevatedSub': 'Seret file diblokir Windows. Buka ulang dari Start.',
  'rem.dropHint': 'Bisa juga: seret file ke notch.',
  'timer.replaceNote': 'Mulai di sini menggantikan yang sedang berjalan.',
  'set.saveFirst': 'Simpan Client ID-nya dulu',
  'set.shortcutNeedMod': 'Pakai Ctrl, Alt atau Win',
  'set.syncNow': 'Sinkronkan',
  'set.folderNone': 'Belum dipilih',
  'set.pagesHint': 'Urutan di sini = urutan dot. Minimal satu halaman.',
  'set.lyricsNote': 'Lirik dicari di LRCLIB (layanan komunitas) dan disimpan lokal.',
  'set.shortcuts': 'Shortcut',
  'set.lastSync': 'Sinkron terakhir {t}',

  'g.continue': 'Lanjutkan dengan Google',

  'wel.title': 'Selamat datang di Vizels',
  'wel.sub': 'Mau dipakai untuk apa? Bisa diubah kapan saja.',
  'wel.agenda': 'Pengingat & agenda',
  'wel.music': 'Musik',
  'wel.focus': 'Timer fokus',
  'wel.speed': 'Pantau internet',
  'wel.start': 'Mulai',

  'splash.s0': 'Membangunkan Vizels…',
  'splash.s1': 'Mendeteksi adaptor jaringan fisik…',
  'splash.s2': 'Memuat database…',
  'splash.s3': 'Menyiapkan pengingat & agenda…',
  'splash.s4': 'Siap!',

  'gerr.missing_client': 'Client Google belum diatur (Pengaturan → Kalender → Lanjutan)',
  'gerr.busy': 'Login sedang berjalan',
  'gerr.timeout': 'Login tidak selesai (batas 4 menit)',
  'gerr.denied': 'Akses ditolak',
  'gerr.state_mismatch': 'Respons login tidak valid',
  'gerr.no_code': 'Kode login tidak diterima',
  'gerr.token_http': 'Google menolak token ({n})',
  'gerr.no_refresh_token': 'Google tidak memberi refresh token, coba lagi',
  'gerr.network': 'Tidak bisa menjangkau Google',
  'gerr.reauth': 'Perlu login ulang',
  'gerr.api_http': 'API Google error ({n})',
  'gerr.not_connected': 'Belum terhubung',
  'gerr.unknown': 'Kesalahan: {e}',

  'dur.sec': '{n} dtk',
  'dur.min': '{n} mnt',
  'dur.hour': '{n} jam',
  'dur.hourMin': '{h} jam {m} mnt',
  'dur.day': '{n} hari',
  'dur.long': '{d} hari {h} jam {m} mnt',
} as const;

export type I18nKey = keyof typeof id;

const en: Record<I18nKey, string> = {
  'app.name': 'Vizels',
  'app.tagline': 'Hidden up top, ready when you need it.',
  wm: 'Vizels 1.0 by YogiDharma',

  'page.home': 'Home',
  'page.reminders': 'Reminders',
  'page.calendar': 'Calendar',
  'page.media': 'Media',
  'page.timer': 'Timer',
  'page.speed': 'Speed',
  'pager.prev': 'Previous page',
  'pager.next': 'Next page',

  'home.next': 'UP NEXT',
  'home.nothing': 'Nothing coming up',
  'home.reminder': 'Reminder',
  'home.event': 'Calendar',
  'home.task': 'Task',

  'face.today': 'Today {v}',

  'speed.title': 'Internet speed',
  'speed.download': 'DOWNLOAD',
  'speed.upload': 'UPLOAD',
  'speed.peak': 'Peak {v}',
  'speed.session': 'SESSION',
  'speed.today': 'TODAY',
  'speed.report': 'Usage report',
  'speed.reset': 'Reset session',

  'report.title': 'Internet Data Usage',
  'report.sub.daily': 'Today ({date}) • 24h Timeline',
  'report.sub.weekly': 'Last 7 Days',
  'report.sub.monthly': 'Last 6 Months',
  'report.daily': 'Daily',
  'report.weekly': 'Weekly',
  'report.monthly': 'Monthly',
  'report.export': 'Export',
  'report.download': 'Download',
  'report.upload': 'Upload',
  'report.total': 'Total',
  'report.days7': '7 Days',
  'report.month': 'This Month',
  'report.apps': 'Apps: {apps}',
  'report.today': 'Today',
  'report.badge': 'Vizels  •  Usage Report',
  'report.exportWm': 'Vizels 1.0 by YogiDharma',

  'alert.downTitle': 'High download speed',
  'alert.upTitle': 'High upload speed',
  'alert.above': 'Above your {v} limit',

  'rem.due': 'It\'s time!',
  'rem.dueAt': 'Due {t}',
  'rem.snooze': 'Snooze {n} min',
  'rem.done': 'Done',
  'rem.empty': 'No reminders yet',
  'rem.emptyHint': 'Use the green button or {key}',
  'rem.active': '{n} active',
  'rem.edit': 'Edit',
  'rem.delete': 'Delete',
  'rem.deleted': 'Reminder deleted',
  'rem.saved': 'Reminder saved',
  'rem.updated': 'Reminder updated',
  'rem.completed': 'Reminder done',
  'rem.snoozed': 'Snoozed for {n} min',
  'rem.overdue': '{d} overdue',
  'rem.in': 'in {d}',
  'rem.now': 'Now',
  'rem.addBtn': 'Add',
  'rem.addTip': 'New reminder ({key})',
  'rem.files': '{n} attachments',
  'rep.none': 'Once',
  'rep.daily': 'Daily',
  'rep.weekly': 'Weekly',
  'rep.weekdays': 'Weekdays',

  'form.new': 'New reminder',
  'form.edit': 'Edit reminder',
  'form.placeholder': 'Description, e.g. Team meeting tomorrow 9:30',
  'form.ringsIn': 'Rings in {d}',
  'form.ringsNow': 'Rings now',
  'form.inPast': 'That time has passed',
  'form.attachments': 'ATTACHMENTS · {n}',
  'form.dropHere': 'Drop files / folders here or',
  'form.dropNow': 'Drop to attach',
  'form.pickFile': 'Choose files',
  'form.folder': 'Folder',
  'form.link': 'Link',
  'form.save': 'Save',
  'form.cancel': 'Cancel',
  'form.keySave': 'save',
  'form.keyCancel': 'cancel',
  'form.invalid': 'Add a description before saving.',
  'form.untitled': 'Reminder',
  'form.removeFile': 'Remove attachment',
  'form.scrollLeft': 'Scroll left',
  'form.scrollRight': 'Scroll right',
  'form.missing': 'File not found',
  'form.tooMany': 'Up to 20 attachments',
  'form.plus5m': '+5m',
  'form.plus1h': '+1h',
  'form.plus1d': '+1d',
  'form.plus5mTip': 'Add 5 minutes',
  'form.plus1hTip': 'Add 1 hour',
  'form.plus1dTip': 'Add 1 day',
  'form.dateTip': 'Pick a date',
  'form.timeTip': 'Pick a time',
  'form.repeatTip': 'Repeat',

  'date.today': 'Today',
  'date.tomorrow': 'Tomorrow',
  'date.nextMonday': 'Next Monday',
  'date.prevMonth': 'Previous month',
  'date.nextMonth': 'Next month',
  'date.apply': 'Apply',

  'time.morning': 'Morning',
  'time.noon': 'Noon',
  'time.afternoon': 'Afternoon',
  'time.evening': 'Evening',
  'time.hour': 'HOUR',
  'time.minute': 'MIN',
  'time.second': 'SEC',
  'time.hint': 'Scroll or type',

  'repm.none': 'Once',
  'repm.daily': 'Every day',
  'repm.weekdays': 'Weekdays',
  'repm.weekly': 'Every week',
  'repm.noneSub': '{date} · {time}',
  'repm.dailySub': 'Every day at {time}',
  'repm.weekdaysSub': 'Mon–Fri at {time}',
  'repm.weeklySub': 'Every {day} at {time}',

  'link.title': 'Add link',
  'link.placeholder': 'https://…',
  'link.detected': 'Detected from the address',
  'link.invalid': 'Not a valid link',
  'link.add': 'Add link',

  'drop.title': 'Drop to create a reminder',
  'drop.sub': 'Files are linked, not copied',

  'att.hint': 'Click to open · right-click: show in folder',
  'att.missing': '{name} missing · Find it',
  'att.execTitle': 'Open a program file?',
  'att.execMsg': '“{name}” can run code. Only open it if you trust its source.',
  'att.open': 'Open',
  'att.relinked': 'Attachment found',
  'att.openFailed': 'Couldn\'t open the attachment',

  'discard.title': 'Discard this reminder?',
  'discard.msg': '{what} not saved yet.',
  'discard.text': 'Description',
  'discard.time': 'time',
  'discard.files': '{n} attachments',
  'discard.keep': 'Keep editing',
  'discard.discard': 'Discard',
  'list.and': 'and',

  'cal.title': 'Agenda',
  'cal.today': 'Today',
  'cal.tomorrow': 'Tomorrow',
  'cal.allDay': 'All day',
  'cal.now': 'Now',
  'cal.startsIn': 'Starts in {d}',
  'cal.startsNow': 'Starting now',
  'cal.ended': 'Ended',
  'cal.open': 'Open',
  'cal.join': 'Join',
  'cal.dismiss': 'Dismiss',
  'cal.noEvents': 'No more events',
  'cal.tasks': 'Tasks',
  'cal.noTasks': 'No tasks due',
  'cal.overdue': 'Overdue',
  'cal.sync': 'Sync now',
  'cal.synced': 'Synced {t}',
  'cal.never': 'Not synced yet',
  'cal.notConnected': 'Google isn\'t connected',
  'cal.connectHint': 'Connect to see your agenda & tasks (read-only)',
  'cal.openSettings': 'Open Settings',
  'cal.disabled': 'Calendar & Tasks are off',

  'media.nothing': 'Nothing playing',
  'media.hint': 'Play something in Spotify, a browser, etc.',
  'media.disabled': 'Media is off',
  'media.prev': 'Previous',
  'media.toggle': 'Play / pause',
  'media.next': 'Next',
  'media.shuffle': 'Shuffle',
  'media.repeat': 'Repeat',
  'media.repeatOne': 'Repeat one',
  'media.volume': 'Volume',
  'media.seek': 'Seek',
  'media.lyrics': 'Lyrics',

  'lyr.consentTitle': 'Turn on lyrics?',
  'lyr.consentMsg': 'Lyrics come from LRCLIB (community) and are stored locally.',
  'lyr.enable': 'Turn on',
  'lyr.later': 'Later',
  'lyr.loading': 'Finding lyrics…',
  'lyr.none': 'No lyrics found',
  'lyr.error': 'Couldn\'t load lyrics',
  'lyr.instrumental': 'Instrumental',
  'lyr.credit': 'Lyrics: {src}',
  'lyr.offset': 'Lyrics timing',
  'lyr.plain': 'Unsynced lyrics',

  'timer.title': 'Timer',
  'timer.modeTimer': 'Timer',
  'timer.modePomodoro': 'Pomodoro',
  'timer.focus': 'Focus',
  'timer.break': 'Break',
  'timer.long': 'Long break',
  'timer.start': 'Start',
  'timer.pause': 'Pause',
  'timer.resume': 'Resume',
  'timer.reset': 'Reset',
  'timer.skip': 'Skip',
  'timer.plus1': '+1 min',
  'timer.minus1': '−1 min',
  'timer.round': 'Round {n}/{m}',
  'timer.doneTitle': 'Time\'s up',
  'timer.focusDone': 'Focus session done',
  'timer.breakDone': 'Break is over',
  'timer.startBreak': 'Start break',
  'timer.startFocus': 'Start focus',
  'timer.again': 'Again',
  'timer.kicker': 'TIMER',
  'timer.min': 'min',
  'timer.ready': 'Ready · {phase}',
  'timer.paused': 'Paused',

  'reauth.title': 'Reconnect Google',
  'reauth.sub': 'Access expired or was revoked',
  'reauth.later': 'Later',
  'reauth.settings': 'Settings',
  'upd.kicker': 'Update',
  'upd.title': 'Vizels {v} is available',
  'upd.sub': 'You have {v} · closes and reopens itself',
  'upd.install': 'Install',
  'upd.installV': 'Install {v}',
  'upd.label': 'Updates',
  'upd.check': 'Check now',
  'upd.checking': 'Checking…',
  'upd.latest': 'Up to date ({v})',
  'upd.available': 'Version {v} is available (you have {cur})',
  'upd.downloading': 'Downloading update…',
  'upd.downloadingP': 'Downloading update… {n}%',
  'upd.installing': 'Installing… Vizels will reopen',
  'upd.error': "Couldn't check. Offline, or no release yet.",
  'upd.failed': 'Update failed. Try again later.',
  'upd.idle': 'Vizels {v}',
  'upd.auto': 'Check automatically',
  'upd.autoDesc': 'Every 6 hours. When a new version is out, the notch offers to install it.',
  'upd.restartNote': 'Vizels closes for a moment, then reopens',

  'btn.settings': 'Settings',
  'btn.back': 'Back',
  'btn.sync': 'Sync now',

  'toast.sessionReset': 'Session reset',
  'toast.sessionResetSub': 'Counter is back to 0.0 MB',
  'toast.exported': 'Report exported',
  'toast.exportFailed': 'Export failed',
  'toast.imported': 'V.3 history imported',
  'toast.importedSub': '{n} days of usage data',
  'toast.welcome': 'Vizels is ready',
  'toast.welcomeSub': 'Rest the cursor on the notch • {key} for reminders',
  'toast.error': 'Something went wrong',
  'toast.googleConnected': 'Google connected',
  'toast.googleDisconnected': 'Google disconnected',
  'toast.shortcutFailed': '{key} is taken by another app',
  'toast.shortcutFailedSub': 'Change it in Settings → General',
  'toast.timerStarted': 'Timer started',

  'confirm.resetTitle': 'Reset session?',
  'confirm.resetMsg': 'Your session counter will go back to 0.0 MB.',
  'confirm.reset': 'Reset',
  'confirm.cancel': 'Cancel',
  'confirm.leaveTitle': 'Discard changes?',
  'confirm.leaveMsg': 'You have unsaved changes. Leave without saving?',
  'confirm.leave': 'Discard',
  'confirm.deleteTitle': 'Delete reminder?',
  'confirm.deleteMsg': '“{title}” will be deleted. Attached files stay where they are.',
  'confirm.delete': 'Delete',
  'confirm.disconnectTitle': 'Disconnect Google?',
  'confirm.disconnectMsg': 'The token is revoked and removed from Windows Credential Manager.',
  'confirm.disconnect': 'Disconnect',
  'confirm.quitTitle': 'Quit Vizels?',
  'confirm.quitMsg': 'Reminders and timers won\'t ring while Vizels is closed.',
  'confirm.quit': 'Quit',

  'set.title': 'Settings',
  'set.discard': 'Discard',
  'set.save': 'Save',
  'set.saving': 'Saving…',
  'set.saved': '✓ Saved',
  'set.tab.general': 'General',
  'set.tab.look': 'Look',
  'set.tab.reminders': 'Reminders',
  'set.tab.calendar': 'Calendar',
  'set.tab.media': 'Media',
  'set.tab.speed': 'Speed',
  'set.language': 'Language',
  'set.splash': 'Startup animation',
  'set.login': 'Launch at login',
  'set.shortcutQuick': 'New reminder shortcut',
  'set.record': 'Press keys…',
  'set.none': 'None',
  'set.change': 'Change',
  'set.clear': 'Clear',
  'set.shortcutTaken': 'Taken by another app',
  'set.shortcutHint': 'Ctrl / Alt / Shift / Win + letter, digit, F1–F24 or Space',
  'set.quit': 'Quit Vizels',
  'set.data': 'Data',
  'set.import': 'Import V.3 history',
  'set.localNote': 'All data stays on this computer.',
  'set.position': 'Position',
  'pos.top': 'Top center (notch)',
  'pos.top-float': 'Top center, floating',
  'pos.top-right': 'Top right',
  'pos.bottom': 'Bottom center',
  'pos.free': 'Free (draggable)',
  'set.slim': 'Thinner notch',
  'set.hover': 'Open when the cursor is on the notch',
  'set.tuck': 'Hide during fullscreen',
  'set.faceLeft': 'Resting notch · left',
  'set.faceRight': 'Resting notch · right',
  'face.clockDate': 'Clock + date',
  'face.clock': 'Clock',
  'face.speed': 'Speed',
  'face.todayData': 'Today\'s data',
  'face.next': 'Up next',
  'face.none': 'Empty',
  'set.pages': 'Pages (dot scroll)',
  'set.moveUp': 'Move up',
  'set.moveDown': 'Move down',
  'set.reduceMotion': 'Reduce motion',
  'set.winNotify': 'Windows notifications',
  'set.winNotifyHint': 'Also show in Windows notifications, even while Vizels is hidden.',
  'set.snooze': 'Snooze length',
  'set.pomodoro': 'Pomodoro',
  'set.pomoFocus': 'Focus',
  'set.pomoBreak': 'Break',
  'set.pomoLong': 'Long break',
  'set.pomoRounds': 'Rounds per set',
  'set.min': '{n} min',
  'set.google': 'Google account',
  'set.connectedAs': 'Connected: {email}',
  'set.connecting': 'Waiting for browser sign-in…',
  'set.notConnected': 'Not connected',
  'set.disconnect': 'Disconnect',
  'set.calendar': 'Calendar events',
  'set.tasks': 'Google Tasks',
  'set.calendars': 'Calendars to show',
  'set.calendarsHint': 'None ticked = primary calendar.',
  'set.followReminders': 'Follow Google notifications',
  'set.followHint': 'Remind at the notification times set on each Google event.',
  'set.lead': 'Alert before events',
  'set.leadHint': '(events without notifications)',
  'set.pastEvents': 'Show today\'s past events',
  'set.join': 'Meeting Join button',
  'set.joinLead': 'Shows up before start',
  'set.advanced': 'Advanced',
  'set.clientId': 'Client ID',
  'set.clientSecret': 'Client secret',
  'set.clientHint': 'Optional: your own OAuth client (Desktop app).',
  'set.builtIn': 'Using this build\'s built-in client.',
  'set.openConsole': 'Open console',
  'set.scopeNote': 'Read-only: events, calendar list and tasks.',
  'set.mediaToggle': 'Show what\'s playing',
  'set.mediaHint': 'Songs from Spotify, browsers and other players.',
  'set.lyrics': 'Song lyrics',
  'set.lyricsHint': 'Lyrics in sync with the song. Off until you turn it on.',
  'set.lyricsSource': 'Source',
  'src.both': 'Both',
  'src.lrclib': 'LRCLIB',
  'src.local': '.lrc files',
  'set.lyricsNotch': 'Show in the resting notch',
  'set.lyricsFolder': '.lrc folder',
  'set.pick': 'Choose',
  'set.lyricsOffset': 'Timing offset',
  'set.speedAlerts': 'Speed alerts',
  'set.pulse': 'Yellow pulse warning',
  'set.popup': 'Pop-up in the notch',
  'set.down': '↓ Download',
  'set.up': '↑ Upload',
  'set.loginDesc': 'Vizels is ready whenever Windows starts.',
  'set.splashDesc': 'A short logo while Vizels starts.',
  'set.shortcutDesc': 'Opens the reminder form from any app.',
  'set.hoverDesc': 'A cursor just passing by can still click what is behind it. When off, click the notch to open it.',
  'set.edgeGlow': 'Coloured edge',
  'set.edgeGlowDesc': 'Keeps the notch visible over dark apps.',
  'set.slimDesc': 'A 24 px resting notch instead of 28 px.',
  'set.tuckDesc': 'Becomes a thin line while you watch a video or play a game in fullscreen. Maximized windows are not affected.',
  'set.reduceMotionDesc': 'Simpler, quicker animations.',
  'set.calendarDesc': 'Google Calendar events on Home and the Calendar page.',
  'set.tasksDesc': 'Google Tasks that have a due date.',
  'set.pastEventsDesc': 'Today’s finished events stay visible, dimmed.',
  'set.joinDesc': 'For Google Meet, Zoom, Teams and Webex meetings.',
  'set.lyricsNotchDesc': 'The line being sung shows in the resting notch.',
  'set.pulseDesc': 'The notch edge pulses when the speed crosses a limit.',
  'set.popupDesc': 'The notch opens a short notice.',
  'rem.moreDue': '{n} more reminders are due too',
  'rem.alsoDue': 'Also due',
  'rem.dueCount': '{n} at once',
  'notif.title': 'Notifications',
  'notif.clear': 'Clear all',
  'notif.dismiss': 'Dismiss',
  'notif.justNow': 'just now',
  'notif.minAgo': '{n} min ago',
  'notif.hourAgo': '{n} h ago',
  'wx.rain': '{n}% chance of rain today',
  'set.weather': 'Weather on Home',
  'set.weatherDesc': "Temperature and today's chance of rain. Data from Open-Meteo.",
  'set.weatherAuto': 'Automatic location',
  'set.weatherAutoDesc': 'Uses Windows location; if not allowed, a guess from your IP address.',
  'set.weatherCity': 'City',
  'set.weatherCityOver': 'Optional. When filled in, it is used instead of the automatic location.',
  'set.weatherCityDesc': 'Type a city name.',
  'set.weatherPh': 'e.g. Bogor',
  'set.weatherNotFound': 'City not found, or offline.',
  'set.weatherNoPlace': "Couldn't find your location yet (offline?).",
  'set.weatherNow': 'Now: {place}',
  'set.weatherIpHint': 'An IP guess can be a few towns off. Allow location for desktop apps in Windows for a precise one.',
  'set.weatherOpenLoc': 'Open Location',
  'wx.auto': 'automatic',
  'wx.here': 'Your area',
  'wx.src.windows': 'Windows location',
  'wx.src.ip': 'guessed from IP',
  'wx.src.city': 'typed city',
  'cal.appCalendar': 'Calendar',
  'cal.appTasks': 'Tasks',
  'cal.openCalendar': 'Open Google Calendar',
  'cal.openTasks': 'Open Google Tasks',
  'toast.elevated': 'Vizels is running as Administrator',
  'toast.elevatedSub': 'Windows blocks file drags. Reopen from Start menu.',
  'rem.dropHint': 'Or drag files onto the notch.',
  'timer.replaceNote': 'Starting here replaces the one that is running.',
  'set.saveFirst': 'Save the client ID first',
  'set.shortcutNeedMod': 'Use Ctrl, Alt or Win',
  'set.syncNow': 'Sync now',
  'set.folderNone': 'Not chosen',
  'set.pagesHint': 'This order = the dot order. At least one page.',
  'set.lyricsNote': 'Lyrics are looked up on LRCLIB (a community service) and kept locally.',
  'set.shortcuts': 'Shortcuts',
  'set.lastSync': 'Last sync {t}',

  'g.continue': 'Continue with Google',

  'wel.title': 'Welcome to Vizels',
  'wel.sub': 'What will you use it for? Change it anytime.',
  'wel.agenda': 'Reminders & agenda',
  'wel.music': 'Music',
  'wel.focus': 'Focus timer',
  'wel.speed': 'Internet monitor',
  'wel.start': 'Start',

  'splash.s0': 'Waking up Vizels...',
  'splash.s1': 'Detecting physical network adapters...',
  'splash.s2': 'Loading the database...',
  'splash.s3': 'Preparing reminders & agenda...',
  'splash.s4': 'Ready!',

  'gerr.missing_client': 'No Google client set (Settings → Calendar → Advanced)',
  'gerr.busy': 'A sign-in is already running',
  'gerr.timeout': 'Sign-in timed out (4 min)',
  'gerr.denied': 'Access was denied',
  'gerr.state_mismatch': 'Invalid sign-in response',
  'gerr.no_code': 'No sign-in code received',
  'gerr.token_http': 'Google rejected the token ({n})',
  'gerr.no_refresh_token': 'No refresh token returned, try again',
  'gerr.network': 'Can\'t reach Google',
  'gerr.reauth': 'Sign-in needed again',
  'gerr.api_http': 'Google API error ({n})',
  'gerr.not_connected': 'Not connected',
  'gerr.unknown': 'Error: {e}',

  'dur.sec': '{n} s',
  'dur.min': '{n} min',
  'dur.hour': '{n} h',
  'dur.hourMin': '{h} h {m} min',
  'dur.day': '{n} d',
  'dur.long': '{d} d {h} h {m} min',
};

export const DICT: Record<Lang, Record<I18nKey, string>> = { id, en };

export type Params = Record<string, string | number>;

export function translate(lang: Lang, key: I18nKey, params?: Params): string {
  const raw = (DICT[lang] ?? DICT.id)[key] ?? DICT.id[key] ?? key;
  if (!params) return raw;
  return raw.replace(/\{(\w+)\}/g, (m, k: string) => (k in params ? String(params[k]) : m));
}

// ----------------------------------------------------------------- dates

const MONTHS: Record<Lang, string[]> = {
  id: ['Jan', 'Feb', 'Mar', 'Apr', 'Mei', 'Jun', 'Jul', 'Agu', 'Sep', 'Okt', 'Nov', 'Des'],
  en: ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'],
};
const WEEKDAYS: Record<Lang, string[]> = {
  id: ['Min', 'Sen', 'Sel', 'Rab', 'Kam', 'Jum', 'Sab'],
  en: ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'],
};

const MONTHS_LONG: Record<Lang, string[]> = {
  id: ['Januari', 'Februari', 'Maret', 'April', 'Mei', 'Juni', 'Juli', 'Agustus', 'September', 'Oktober', 'November', 'Desember'],
  en: ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'],
};
const WEEKDAYS_LONG: Record<Lang, string[]> = {
  id: ['Minggu', 'Senin', 'Selasa', 'Rabu', 'Kamis', 'Jumat', 'Sabtu'],
  en: ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'],
};

export const monthShort = (lang: Lang, m0: number) => MONTHS[lang][((m0 % 12) + 12) % 12];
export const weekdayShort = (lang: Lang, d: number) => WEEKDAYS[lang][((d % 7) + 7) % 7];
export const monthLong = (lang: Lang, m0: number) => MONTHS_LONG[lang][((m0 % 12) + 12) % 12];
export const weekdayLong = (lang: Lang, d: number) => WEEKDAYS_LONG[lang][((d % 7) + 7) % 7];

/** `Jumat` + `4 Desember 2026` (big clock on the home page). */
export function fmtLongDate(lang: Lang, ms: number): { weekday: string; date: string } {
  const d = new Date(ms);
  const date =
    lang === 'id'
      ? `${d.getDate()} ${monthLong(lang, d.getMonth())} ${d.getFullYear()}`
      : `${monthLong(lang, d.getMonth())} ${d.getDate()}, ${d.getFullYear()}`;
  return { weekday: weekdayLong(lang, d.getDay()), date };
}

/** `Jum 4 Des` (resting notch). */
export function fmtDateTiny(lang: Lang, ms: number): string {
  const d = new Date(ms);
  return lang === 'id'
    ? `${weekdayShort(lang, d.getDay())} ${d.getDate()} ${monthShort(lang, d.getMonth())}`
    : `${weekdayShort(lang, d.getDay())} ${monthShort(lang, d.getMonth())} ${d.getDate()}`;
}

/** `Kam, 10 Des` / `Thu, 10 Dec` */
export function fmtDate(lang: Lang, ms: number): string {
  const d = new Date(ms);
  return `${weekdayShort(lang, d.getDay())}, ${pad2(d.getDate())} ${monthShort(lang, d.getMonth())}`;
}

/** `Hari ini` / `Besok` / `Kam, 10 Des` */
export function fmtDayLabel(lang: Lang, ms: number, now: number): string {
  const dd = dayDiff(ms, now);
  if (dd === 0) return translate(lang, 'cal.today');
  if (dd === 1) return translate(lang, 'cal.tomorrow');
  return fmtDate(lang, ms);
}

/** `12 mnt` · `2 jam 5 mnt` · `3 hari` (rounded up to the minute). */
export function fmtDuration(lang: Lang, ms: number): string {
  const mins = Math.max(1, Math.ceil(Math.abs(ms) / 60_000));
  if (mins < 60) return translate(lang, 'dur.min', { n: mins });
  if (mins < 24 * 60) {
    const h = Math.floor(mins / 60);
    const m = mins % 60;
    return m ? translate(lang, 'dur.hourMin', { h, m }) : translate(lang, 'dur.hour', { n: h });
  }
  return translate(lang, 'dur.day', { n: Math.round(mins / 1440) });
}

const clock = (ms: number) => {
  const d = new Date(ms);
  return `${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
};

/** Reminder due label: `Sekarang`, `dalam 12 mnt`, `09:00`, `Besok 09:00`, `Terlambat 5 mnt`. */
export function fmtDue(lang: Lang, ms: number, now: number): string {
  const diff = ms - now;
  if (Math.abs(diff) < 60_000) return translate(lang, 'rem.now');
  if (diff < 0) return translate(lang, 'rem.overdue', { d: fmtDuration(lang, diff) });
  if (diff < 60 * 60_000) return translate(lang, 'rem.in', { d: fmtDuration(lang, diff) });
  const dd = dayDiff(ms, now);
  if (dd === 0) return clock(ms);
  if (dd === 1) return `${translate(lang, 'cal.tomorrow')} ${clock(ms)}`;
  return `${fmtDate(lang, ms)} ${clock(ms)}`;
}

/** `15:30` today, `Besok 09:00`, `Sen 09:00` (what's next in the resting notch). */
export function fmtWhen(lang: Lang, ms: number, now: number): string {
  const dd = dayDiff(ms, now);
  if (dd === 0) return clock(ms);
  if (dd === 1) return `${translate(lang, 'cal.tomorrow')} ${clock(ms)}`;
  return `${weekdayShort(lang, new Date(ms).getDay())} ${clock(ms)}`;
}

/** "Rings in …": `1 hari 0 jam 38 mnt` · `2 jam 5 mnt` · `12 mnt` · `45 dtk`. */
export function fmtRingIn(lang: Lang, ms: number): string {
  if (ms < 60_000) return translate(lang, 'dur.sec', { n: Math.max(1, Math.ceil(ms / 1000)) });
  const mins = Math.ceil(ms / 60_000);
  if (mins < 60) return translate(lang, 'dur.min', { n: mins });
  if (mins < 24 * 60) {
    const h = Math.floor(mins / 60);
    const m = mins % 60;
    return m ? translate(lang, 'dur.hourMin', { h, m }) : translate(lang, 'dur.hour', { n: h });
  }
  const d = Math.floor(mins / 1440);
  const rest = mins % 1440;
  return translate(lang, 'dur.long', { d, h: Math.floor(rest / 60), m: rest % 60 });
}

/** Short countdown for the resting notch: `12m`, `1j 5m` / `1h 5m`; `null` once it's (about) time. */
export function fmtCountdown(lang: Lang, ms: number, now: number): string | null {
  const diff = ms - now;
  if (diff <= 30_000) return null;
  const mins = Math.ceil(diff / 60_000);
  if (mins < 60) return `${mins}m`;
  const h = Math.floor(mins / 60);
  const m = mins % 60;
  const hu = lang === 'id' ? 'j' : 'h';
  return m ? `${h}${hu} ${m}m` : `${h}${hu}`;
}

// ----------------------------------------------------------------- report

export function bucketLabel(lang: Lang, mode: ReportMode, key: string, current: boolean): string {
  if (mode === 'daily') return `${key}:00`;
  if (mode === 'weekly') {
    if (current) return translate(lang, 'report.today');
    const d = parseDayKey(key);
    return `${pad2(d.getDate())}/${pad2(d.getMonth() + 1)}`;
  }
  const m = Number(key.slice(5, 7));
  return monthShort(lang, m - 1);
}

export function bucketTip(lang: Lang, mode: ReportMode, key: string, current: boolean): string {
  if (mode === 'daily') {
    const h = Number(key);
    return `${key}:00–${pad2(h + 2)}:59`;
  }
  if (mode === 'weekly') {
    return current ? `${translate(lang, 'report.today')} (${key})` : fmtDate(lang, parseDayKey(key).getTime());
  }
  const m = Number(key.slice(5, 7));
  return `${monthShort(lang, m - 1)} ${key.slice(0, 4)}`;
}

export function reportSubtitle(lang: Lang, mode: ReportMode, today: string): string {
  if (mode === 'daily') return translate(lang, 'report.sub.daily', { date: today });
  return translate(lang, mode === 'weekly' ? 'report.sub.weekly' : 'report.sub.monthly');
}

// ----------------------------------------------------------------- google

/** Maps backend error codes (`token_http_400`, `denied:access_denied`, …) to text. */
export function googleErrorText(lang: Lang, code: string | null): string {
  if (!code) return '';
  const http = /^(token_http|api_http)_(\d+)$/.exec(code);
  if (http) return translate(lang, `gerr.${http[1]}` as I18nKey, { n: http[2] });
  const base = code.split(':')[0];
  const key = `gerr.${base}` as I18nKey;
  if (key in DICT.id) return translate(lang, key);
  return translate(lang, 'gerr.unknown', { e: code });
}
