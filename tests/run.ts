// Unit tests for the pure frontend logic. Run: npm test  (tsx tests/run.ts)
import { parseQuickAdd, reminderToText } from '../src/lib/quickadd';
import { pickPrimary, popupKeyOf, pageOf, Peeker, peekStage, isCountdown, alertDurationMs, PEEK_MS } from '../src/lib/activity';
import { parseLrc, lineAt } from '../src/lib/lyrics';
import { badgeOf, extOf, isExecutable, linkLabel, normalizeUrl, linkName, fmtSize, sameTarget } from '../src/lib/attach';
import { smoothPath, sparkPoints, reportMax, nearestIndex } from '../src/lib/chart';
import { translate, fmtDue, fmtCountdown, fmtRingIn, googleErrorText, bucketLabel, DICT } from '../src/lib/i18n';
import { speedParts, fmtTotal, fmtAxis, fmtTimer, fmtClockSec } from '../src/lib/format';
import { WheelPager, type WheelInput } from '../src/lib/wheel';
import { locateAuto, roundCoord, weatherIcon, weatherLabel } from '../src/lib/weather';
import type { Activity, Repeat } from '../src/lib/types';

declare const process: { exitCode?: number };

let pass = 0;
let fail = 0;
function check(name: string, ok: boolean, detail = '') {
  if (ok) pass++;
  else {
    fail++;
    console.log(`  ✗ ${name}${detail ? ` — ${detail}` : ''}`);
  }
}

const NOW = new Date(2026, 11, 3, 10, 0, 0, 0); // Thu 3 Dec 2026, 10:00 local
const at = (mo: number, d: number, h: number, mi = 0) => new Date(2026, mo - 1, d, h, mi).getTime();
const fmt = (ms: number) => {
  const d = new Date(ms);
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`;
};

// ------------------------------------------------------------ quick add
type Case = [string, number, Repeat, string?];
const plus = (min: number) => NOW.getTime() + min * 60_000;
const cases: Case[] = [
  ['besok jam 9 meeting tim', at(12, 4, 9), 'none', 'Meeting tim'],
  ['jam 3 sore telpon ibu', at(12, 3, 15), 'none', 'Telpon ibu'],
  ['10 menit lagi angkat jemuran', plus(10), 'none', 'Angkat jemuran'],
  ['2 jam lagi jemput adik', plus(120), 'none', 'Jemput adik'],
  ['nanti malam jam 8 nonton bola', at(12, 3, 20), 'none', 'Nonton bola'],
  ['lusa 14:30 dokter gigi', at(12, 5, 14, 30), 'none', 'Dokter gigi'],
  ['senin jam 10 rapat', at(12, 7, 10), 'none', 'Rapat'],
  ['tiap hari jam 7 minum obat', at(12, 4, 7), 'daily', 'Minum obat'],
  ['tiap senin jam 9 standup', at(12, 7, 9), 'weekly', 'Standup'],
  ['hari kerja jam 8 cek email', at(12, 4, 8), 'weekdays', 'Cek email'],
  ['tgl 25 jam 10 bayar listrik', at(12, 25, 10), 'none', 'Bayar listrik'],
  ['25/12 08:00 natal', at(12, 25, 8), 'none', 'Natal'],
  ['tomorrow 9am standup', at(12, 4, 9), 'none', 'Standup'],
  ['in 15 min stretch', plus(15), 'none', 'Stretch'],
  ['at 3pm call mom', at(12, 3, 15), 'none', 'Call mom'],
  ['ingatkan aku untuk minum air 30 menit lagi', plus(30), 'none', 'Minum air'],
  ['rapat', at(12, 3, 11), 'none', 'Rapat'],
  ['jam 9.30 kelas', at(12, 4, 9, 30), 'none', 'Kelas'],
  ['Bayar listrik tgl 25', at(12, 25, 9), 'none', 'Bayar listrik'],
  ['meeting jam 14', at(12, 3, 14), 'none', 'Meeting'],
  ['jam 12 siang makan', at(12, 3, 12), 'none', 'Makan'],
  ['nanti sore beli galon', at(12, 3, 16), 'none', 'Beli galon'],
  ['minggu depan servis motor', at(12, 10, 9), 'none', 'Servis motor'],
  ['tiap minggu bersih-bersih', at(12, 10, 9), 'weekly', 'Bersih-bersih'],
  ['every monday 9am gym', at(12, 7, 9), 'weekly', 'Gym'],
  ['besok jam 5 lari pagi', at(12, 4, 5), 'none', 'Lari pagi'],
  ['remind me to stretch in 20 minutes', plus(20), 'none', 'Stretch'],
  ['tiap hari minggu jam 8 gereja', at(12, 6, 8), 'weekly', 'Gereja'],
  ['30 detik lagi cek oven', NOW.getTime() + 30_000, 'none', 'Cek oven'],
  ['in 45 sec tea', NOW.getTime() + 45_000, 'none', 'Tea'],
  ['dalam 20 detik minum', NOW.getTime() + 20_000, 'none', 'Minum'],
  ['jam 09:30:15 absen', at(12, 4, 9, 30) + 15_000, 'none', 'Absen'],
  ['besok 07:15:30 lari', at(12, 4, 7, 15) + 30_000, 'none', 'Lari'],
  ['3 hari lagi bayar kos', at(12, 6, 10), 'none', 'Bayar kos'],
  ['in 2 days call bank', at(12, 5, 10), 'none', 'Call bank'],
  ['1 hari lagi jam 8 rapat', at(12, 4, 8), 'none', 'Rapat'],
];
for (const [input, due, rep, title] of cases) {
  const r = parseQuickAdd(input, NOW);
  check(
    `parse "${input}"`,
    r.dueAt === due && r.repeat === rep && (title === undefined || r.title === title),
    `got ${fmt(r.dueAt)} ${r.repeat} "${r.title}", want ${fmt(due)} ${rep} "${title}"`,
  );
}
check('fallback flag', parseQuickAdd('rapat', NOW).fallback === true);
check('no fallback with time', parseQuickAdd('jam 9 rapat', NOW).fallback === false);

// Edit round-trip: the prefilled text parses back to the same reminder.
const trips: { title: string; dueAt: number; repeat: Repeat }[] = [
  { title: 'Meeting tim', dueAt: at(12, 4, 9), repeat: 'none' },
  { title: 'Minum obat', dueAt: at(12, 4, 7), repeat: 'daily' },
  { title: 'Standup', dueAt: at(12, 7, 9, 15), repeat: 'weekly' },
  { title: 'Gereja', dueAt: at(12, 6, 8), repeat: 'weekly' },
  { title: 'Cek email', dueAt: at(12, 4, 8), repeat: 'weekdays' },
  { title: 'Bayar listrik', dueAt: at(12, 25, 10), repeat: 'none' },
  { title: 'Absen', dueAt: at(12, 4, 9, 30) + 15_000, repeat: 'none' },
];
for (const lang of ['id', 'en'] as const) {
  for (const r of trips) {
    const text = reminderToText(r, lang, NOW.getTime());
    const back = parseQuickAdd(text, NOW);
    check(
      `round-trip [${lang}] "${text}"`,
      back.dueAt === r.dueAt && back.repeat === r.repeat && back.title === r.title,
      `got ${fmt(back.dueAt)} ${back.repeat} "${back.title}"`,
    );
  }
}
check('past one-off edit keeps title only', reminderToText({ title: 'X', dueAt: at(12, 1, 9), repeat: 'none' }, 'id', NOW.getTime()) === 'X');

// ------------------------------------------------------------ activities
const act = (id: string, over: Partial<Activity>): Activity => ({
  id,
  source: 'reminder',
  kind: 'due',
  title: id,
  subtitle: null,
  startsAt: null,
  endsAt: null,
  priority: 0,
  slot: 'none',
  popup: false,
  popupKey: '',
  expiresAt: null,
  artwork: null,
  actions: [],
  data: null,
  updatedAt: 0,
  ...over,
});
const n = NOW.getTime();
const all = () => true;
const list = [
  act('reminder:1', { slot: 'primary', priority: 100 }),
  act('cal:x', { source: 'calendar', slot: 'primary', priority: 90, startsAt: n + 30 * 60_000 }),
  act('media', { source: 'media', slot: 'primary', priority: 40 }),
  act('hidden', { slot: 'none', priority: 300 }),
  act('old', { slot: 'primary', priority: 200, expiresAt: n - 1 }),
];
check('primary = highest live priority', pickPrimary(list, n, all)?.id === 'reminder:1');
check('slot none never owns the notch', pickPrimary([list[3]], n, all) === null);
check('expired ignored', pickPrimary([list[4]], n, all) === null);
check('media owns an idle notch', pickPrimary([list[2], list[3]], n, all)?.id === 'media');
check('hidden countdown falls through', pickPrimary([list[1], list[2]], n, (a) => a.id !== 'cal:x')?.id === 'media');
check('popup key', popupKeyOf(act('a', { popupKey: '5' })) === 'a#5');
check(
  'page of',
  pageOf(list[1]) === 'calendar' &&
    pageOf(act('t', { source: 'timer' })) === 'timer' &&
    pageOf(act('t', { source: 'tasks' })) === 'reminders' &&
    pageOf(act('s', { source: 'speed' })) === 'speed' &&
    pageOf(null) === 'home',
);
check(
  'alert durations',
  alertDurationMs(act('c', { source: 'calendar', actions: ['join', 'dismiss'] })) === 15000 &&
    alertDurationMs(act('c', { source: 'calendar', actions: ['open'] })) === 9000 &&
    alertDurationMs(act('s', { source: 'speed' })) === 4500 &&
    alertDurationMs(act('t', { source: 'timer' })) === 20000,
);

// Countdown peeks: 8 s per stage, the whole last minute stays.
const cd = act('reminder-next:7', { kind: 'upcoming', slot: 'primary', priority: 60, startsAt: n + 40 * 60_000 });
const start = cd.startsAt as number;
const pk = new Peeker();
check('peek stages', ['far', '15m', '5m', '1m', 'now'].join() === [20, 15, 5, 1, 0].map((m) => peekStage(m * 60_000)).join());
check('countdown kinds', isCountdown(cd) && isCountdown(list[1]) && !isCountdown(list[0]) && !isCountdown(list[2]));
check('peek: first seen shows', pk.peeking(cd, n));
check('peek: hides after PEEK_MS', !pk.peeking(cd, n + PEEK_MS + 1));
check('peek: 15 min milestone', pk.peeking(cd, start - 15 * 60_000 + 1000));
check('peek: milestone ends', !pk.peeking(cd, start - 15 * 60_000 + 1000 + PEEK_MS + 1));
check('peek: 5 min milestone', pk.peeking(cd, start - 5 * 60_000 + 500));
check('peek: last minute stays', pk.peeking(cd, start - 59_000) && pk.peeking(cd, start - 30_000) && pk.peeking(cd, start - 1000));
check('peek: start shows', pk.peeking(cd, start + 1000) && !pk.peeking(cd, start + 1000 + PEEK_MS + 1));
check('peek: non-countdowns always', pk.peeking(list[2], n) && pk.peeking(list[0], n + 3_600_000));

// ------------------------------------------------------------ lyrics
const lrc = parseLrc('[ti:Song]\n[offset:+500]\n[00:12.30]Hello\n[00:05.00][00:20.5]Echo\n[00:15.00]\n[01:02.345]<01:02.345>Word <01:03.000>timed\nno tag here');
check('lrc: lines sorted', lrc.map((l) => l.t).join() === '4500,11800,14500,20000,61845', lrc.map((l) => l.t).join());
check('lrc: repeated tags', lrc.filter((l) => l.text === 'Echo').length === 2);
check('lrc: empty line = gap', lrc[2].text === '');
check('lrc: word timings dropped', lrc[4].text === 'Word timed', lrc[4].text);
check('lrc: empty input', parseLrc('').length === 0 && parseLrc(null).length === 0);
check('lrc: line at', lineAt(lrc, 0) === -1 && lineAt(lrc, 4500) === 0 && lineAt(lrc, 12_000) === 1 && lineAt(lrc, 99_999) === 4);

// ------------------------------------------------------------ attachments
check('ext', extOf('C:\\Docs\\Laporan Q4.PDF') === 'pdf' && extOf('C:\\x\\.env') === '' && extOf('/a/b/c') === '');
check('executables', isExecutable('setup.exe') && isExecutable('C:\\a\\run.BAT') && isExecutable('x.ps1') && !isExecutable('notes.txt'));
check('badges', badgeOf('folder', 'C:\\a').tag === 'DIR' && badgeOf('link', 'https://x.y').tag === 'URL');
check('badge fallback', badgeOf('file', 'C:\\a\\archive.xyz').tag === 'XYZ' && badgeOf('file', 'C:\\a\\README').tag === 'FILE');
check('meet link', linkLabel('https://meet.google.com/abc-defg-hij') === 'Google Meet');
check('zoom link', linkLabel('https://us02web.zoom.us/j/123') === 'Zoom');
check('teams link', linkLabel('https://teams.microsoft.com/l/meetup-join/x') === 'Microsoft Teams');
check('fake host is not meet', linkLabel('https://meet.google.com.evil.io/x') === 'meet.google.com.evil.io');
check('normalize bare host', normalizeUrl('meet.google.com/abc') === 'https://meet.google.com/abc');
check('normalize rejects', normalizeUrl('javascript:alert(1)') === null && normalizeUrl('hello world') === null && normalizeUrl('file:///C:/x') === null);
check('normalize keeps http', normalizeUrl(' http://example.com/a ') === 'http://example.com/a');
check('link name', linkName('https://www.figma.com/file/abc/') === 'figma.com/file/abc');
check('sizes', fmtSize(2.4 * 1024 ** 2, 'id') === '2,4 MB' && fmtSize(186 * 1024, 'en') === '186 KB' && fmtSize(null, 'en') === '');
check(
  'same target ignores case',
  sameTarget({ kind: 'file', target: 'C:\\A\\b.txt' }, { kind: 'file', target: 'c:\\a\\B.TXT' }) &&
    !sameTarget({ kind: 'file', target: 'C:\\a' }, { kind: 'folder', target: 'C:\\a' }),
);

// ------------------------------------------------------------ chart
const pts = sparkPoints([0, 5000, 20000, 20000, 0, 100000], 160, 34);
const path = smoothPath(pts);
check('smooth path has no NaN', !/NaN|Infinity/.test(path), path);
check('sparkline points inside box', pts.every((p) => p.y >= 0 && p.y <= 34 && p.x >= 0 && p.x <= 160));
check('smoothPath empty', smoothPath([]) === '');
check('report max floor', reportMax([]) === 1048576 && reportMax([{ recv: 10, sent: 3 }]) === 1024);
check('nearest index', nearestIndex(55, 0, 100, 3) === 1 && nearestIndex(-20, 0, 100, 3) === 0 && nearestIndex(999, 0, 100, 3) === 2);
// Monotone: a flat run stays flat (no overshoot above the plateau).
const flat = smoothPath([{ x: 0, y: 10 }, { x: 10, y: 0 }, { x: 20, y: 0 }, { x: 30, y: 10 }]);
const ys = [...flat.matchAll(/,(-?[\d.]+)/g)].map((m) => Number(m[1]));
check('monotone curve does not overshoot', Math.min(...ys) >= 0, flat);

// ------------------------------------------------------------ i18n + format
check('every EN key exists in ID', Object.keys(DICT.en).every((k) => k in DICT.id));
check('every ID key exists in EN', Object.keys(DICT.id).every((k) => k in DICT.en));
check('params', translate('id', 'rem.snooze', { n: 10 }) === 'Tunda 10 mnt');
check('fmtDue in 12 min', fmtDue('id', n + 12 * 60_000, n) === 'dalam 12 mnt', fmtDue('id', n + 12 * 60_000, n));
check('fmtDue tomorrow', fmtDue('en', at(12, 4, 9), n) === 'Tomorrow 09:00', fmtDue('en', at(12, 4, 9), n));
check('fmtDue overdue', fmtDue('id', n - 5 * 60_000, n) === 'Terlambat 5 mnt', fmtDue('id', n - 5 * 60_000, n));
check('countdown', fmtCountdown('id', n + 65 * 60_000, n) === '1j 5m' && fmtCountdown('en', n + 10_000, n) === null);
check('google http error', googleErrorText('id', 'token_http_400') === 'Google menolak token (400)');
check('google denied', googleErrorText('en', 'denied:access_denied') === 'Access was denied');
check('google unknown', googleErrorText('en', 'weird') === 'Error: weird');
check('bucket weekly label', bucketLabel('id', 'weekly', '2026-12-01', false) === '01/12');
check('bucket monthly label', bucketLabel('id', 'monthly', '2026-08', false) === 'Agu');
check('speed parts', speedParts(1.84 * 1048576).join(' ') === '1.84 MB/s' && speedParts(212 * 1024).join(' ') === '212.0 KB/s');
check('totals', fmtTotal(0) === '0.0 MB' && fmtTotal(3 * 1024 ** 3) === '3.00 GB');
check('timer format', fmtTimer(25 * 60_000) === '25:00' && fmtTimer(3_661_000) === '1:01:01' && fmtTimer(9_000) === '0:09', fmtTimer(9_000));
check('clock with seconds', fmtClockSec(at(12, 3, 9, 5) + 7_000) === '09:05:07');
check('rings in', fmtRingIn('id', 90 * 60_000).length > 0 && fmtRingIn('en', 30_000).length > 0);
check('axis', fmtAxis(0) === '0' && fmtAxis(512 * 1024) === '512K' && fmtAxis(4.2 * 1024 ** 2) === '4.2M');

// ------------------------------------------------------------ wheel paging
{
  type Ev = [number, number, number?]; // [dx, dy, gap ms before]
  const run = (events: Ev[], canScroll: (dir: 1 | -1) => boolean = () => false) => {
    const p = new WheelPager();
    let t = 1000;
    const turns: number[] = [];
    let passed = 0;
    for (const [dx, dy, gap = 8] of events) {
      t += gap;
      const e: WheelInput = { dx, dy, mode: 0, t, shift: false };
      const out = p.feed(e, canScroll);
      if (out.turn) turns.push(out.turn);
      if (!out.consume) passed++;
    }
    return { turns, passed };
  };
  const flick = (dir: number, peak = 90): Ev[] =>
    [8, 25, 60, peak, 70, 50, 35, 25, 18, 12, 8, 5, 3, 2, 1].map((m) => [dir * Math.min(m, peak), 0] as Ev);
  const inertia: Ev[] = [70, 55, 42, 33, 28].map((m) => [m, 0] as Ev);

  check('wheel: one flick = one page', run(flick(1)).turns.join() === '1');
  check('wheel: slow swipe turns', run([[3, 0], [6, 0], [9, 0], [10, 0]]).turns.join() === '1');
  const onTop = run([...flick(1).slice(0, 4), ...inertia, [45, 0, 60], [70, 0], [95, 0], [80, 0], [60, 0]]);
  check('wheel: new swipe on top of inertia', onTop.turns.join() === '1,1', onTop.turns.join());
  const back = run([...flick(1).slice(0, 6), [-5, 0, 120], [-20, 0], [-40, 0]]);
  check('wheel: quick reversal', back.turns.join() === '1,-1', back.turns.join());
  const tail = run([...flick(1), [1, -2], [0, -3], [1, -2]]);
  check('wheel: tail noise on the other axis', tail.turns.join() === '1', tail.turns.join());
  const spin = run([[0, 100], [0, 300, 20], [0, 100, 20], [0, 200, 20], [0, 100, 20]]);
  check('wheel: fast mouse spin = one page', spin.turns.join() === '1', spin.turns.join());
  const steady = run(Array.from({ length: 25 }, () => [0, 100, 40] as Ev));
  check('wheel: steady spin keeps paging', steady.turns.join() === '1,1,1', steady.turns.join());
  const two = run([[0, 100], [0, 100, 300]]);
  check('wheel: two notches with a pause = two pages', two.turns.join() === '1,1', two.turns.join());
  const list = run([[0, 100], [0, 100, 20]], () => true);
  check('wheel: list that can scroll keeps the wheel', list.turns.length === 0 && list.passed === 2);
  const end = run([[0, 100]], () => false);
  check('wheel: list at its end pages', end.turns.join() === '1');
  const p = new WheelPager();
  const lines = p.feed({ dx: 0, dy: 3, mode: 1, t: 5, shift: false }, () => false);
  check('wheel: line mode', lines.turn === 1);
  const frantic = run(Array.from({ length: 30 }, (_, i) => [i % 2 ? -60 : 60, 0, 10] as Ev));
  check('wheel: frantic back-and-forth is rate limited', frantic.turns.length <= 3, String(frantic.turns.length));
}

// ------------------------------------------------------------ weather (automatic place)
async function weatherTests() {
  const mem = new Map<string, string>();
  const g = globalThis as unknown as { localStorage: unknown; fetch: unknown };
  g.localStorage = {
    getItem: (k: string) => mem.get(k) ?? null,
    setItem: (k: string, v: string) => void mem.set(k, v),
    removeItem: (k: string) => void mem.delete(k),
  };
  const calls: string[] = [];
  g.fetch = async (url: string) => {
    calls.push(url);
    const json = url.includes('geojs')
      ? { latitude: '-6.5944', longitude: '106.7892', country: 'Indonesia' }
      : { city: 'Bogor', locality: 'Bogor Tengah', principalSubdivision: 'Jawa Barat' };
    return { ok: true, json: async () => json };
  };
  const off = () => Promise.reject(new Error('denied'));

  const win = await locateAuto('id', async () => [-6.59712, 106.80634]);
  check('auto: windows first', win?.source === 'windows' && win.name === 'Bogor' && win.lat === -6.6 && win.lon === 106.81, JSON.stringify(win));
  check('auto: no IP lookup when Windows answers', !calls.some((u) => u.includes('geojs')));
  check('auto: rounded before sending', calls.every((u) => !u.includes('6.59712')), calls.join(' '));

  calls.length = 0;
  const ip = await locateAuto('id', off);
  check('auto: IP fallback', ip?.source === 'ip' && ip.lat === -6.59 && ip.lon === 106.79 && ip.name === 'Bogor', JSON.stringify(ip));
  check('auto: IP strings parsed', calls.some((u) => u.includes('geojs')));

  calls.length = 0;
  const again = await locateAuto('id', off);
  check('auto: IP guess cached', again?.source === 'ip' && calls.length === 0, calls.join(' '));

  check('round coord', roundCoord(-6.594449) === -6.59 && roundCoord(106.7892) === 106.79);
  check('weather icon/label', weatherIcon(0, false) === 'moon' && weatherLabel(61, 'id') === 'Hujan' && weatherLabel(2, 'en') === 'Partly cloudy');
}

void weatherTests()
  .catch((e) => check('weather tests ran', false, String(e)))
  .finally(() => {
    console.log(`\n${pass} passed, ${fail} failed`);
    if (fail) process.exitCode = 1;
  });
