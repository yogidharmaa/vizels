// Unit tests for the pure frontend logic. Run: npm test  (tsx tests/run.ts)
import { parseQuickAdd, reminderToText } from '../src/lib/quickadd';
import { pickPrimary, popupKeyOf, pageOf, Peeker, peekStage, isCountdown, alertDurationMs, PEEK_MS } from '../src/lib/activity';
import { parseLrc, lineAt } from '../src/lib/lyrics';
import { ambientAt } from '../src/lib/ambient';
import { badgeOf, extOf, isExecutable, linkLabel, normalizeUrl, linkName, fmtSize, sameTarget } from '../src/lib/attach';
import { smoothPath, sparkPoints, reportMax, nearestIndex } from '../src/lib/chart';
import { translate, fmtDue, fmtCountdown, fmtRingIn, googleErrorText, icalErrorText, bucketLabel, DICT } from '../src/lib/i18n';
import { speedParts, fmtTotal, fmtAxis, fmtTimer, fmtClockSec, fmtSpan } from '../src/lib/format';
import { WheelPager, type WheelInput } from '../src/lib/wheel';
import { locateAuto, roundCoord, weatherIcon, weatherLabel } from '../src/lib/weather';
import { AGENDA_ROTATE_MS, addDays, addMonths, dayKey, dayUpcoming, eventEnd, indexByDay, inSyncWindow, mergeEvents, monthGrid, nextEvent, rangeOf, rotateIndex, sameMonth, weekDays, weekStart } from '../src/lib/agenda';
import { EVENT_COLORS, EVENT_COLORS_ROW1, colorName, evVars, inkOn, luminance, normHex } from '../src/lib/evcolor';
import { MAX_LEAD_MIN, MAX_REMINDERS, addLead, invalidLeads, maxLeadFor, normalizeLeads, removeLead, shortLead, splitLead, toMinutes } from '../src/lib/remind';
import { autoContrast, clampPan, clampZoom, dragToPan, fmtBgSize, visibleCropRect } from '../src/lib/homebg';
import type { Activity, CalEvent, Repeat } from '../src/lib/types';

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
  const onTop = run([...flick(1).slice(0, 4), ...inertia, [45, 0, 340], [70, 0], [95, 0], [80, 0], [60, 0]]);
  check('wheel: new swipe after the slide, on top of inertia', onTop.turns.join() === '1,1', onTop.turns.join());
  const back = run([...flick(1).slice(0, 6), [-5, 0, 340], [-20, 0], [-40, 0]]);
  check('wheel: reversal after the slide', back.turns.join() === '1,-1', back.turns.join());
  const quick = run([...flick(1).slice(0, 6), [-5, 0, 120], [-20, 0], [-40, 0]]);
  check('wheel: a swipe during the slide is dropped, not queued', quick.turns.join() === '1', quick.turns.join());
  const lag = run([...flick(1), [30, 0, 60], [30, 0], [30, 0], ...Array.from({ length: 6 }, (_, i) => [3, 0, i ? 8 : 250] as Ev)]);
  check('wheel: distance during the slide is not carried over', lag.turns.join() === '1', lag.turns.join());
  const tail = run([...flick(1), [1, -2], [0, -3], [1, -2]]);
  check('wheel: tail noise on the other axis', tail.turns.join() === '1', tail.turns.join());
  const spin = run([[0, 100], [0, 300, 20], [0, 100, 20], [0, 200, 20], [0, 100, 20]]);
  check('wheel: fast mouse spin = one page', spin.turns.join() === '1', spin.turns.join());
  const steady = run(Array.from({ length: 25 }, () => [0, 100, 40] as Ev));
  check('wheel: steady spin keeps paging', steady.turns.join() === '1,1,1', steady.turns.join());
  const two = run([[0, 100], [0, 100, 400]]);
  check('wheel: two notches with a pause = two pages', two.turns.join() === '1,1', two.turns.join());
  const list = run([[0, 100], [0, 100, 20]], () => true);
  check('wheel: list that can scroll keeps the wheel', list.turns.length === 0 && list.passed === 2);
  const end = run([[0, 100]], () => false);
  check('wheel: list at its end pages', end.turns.join() === '1');
  const p = new WheelPager();
  const lines = p.feed({ dx: 0, dy: 3, mode: 1, t: 5, shift: false }, () => false);
  check('wheel: line mode', lines.turn === 1);
  // A list under the pointer: scrolls while it has room, then sits at its end.
  const listRun = (events: Ev[], room: (n: number) => boolean) => {
    const pg = new WheelPager();
    let t = 1000;
    let n = 0;
    const turns: number[] = [];
    for (const [dx, dy, gap = 8] of events) {
      t += gap;
      const out = pg.feed({ dx, dy, mode: 0, t, shift: false }, () => room(n), () => !room(n));
      if (out.turn) turns.push(out.turn);
      n++;
    }
    return turns;
  };
  const swipeDown = (peak: number): Ev[] => [10, 30, peak, peak, 60, 40, 25, 12, 5].map((m) => [0, m] as Ev);
  check('wheel: scrolling a list to its end does not page', listRun(swipeDown(120), (n) => n < 4).length === 0);
  check('wheel: a swipe right after the list ran out is still the list', listRun([...swipeDown(90), ...swipeDown(120).map((e, i) => (i === 0 ? ([0, e[1], 200] as Ev) : e))], (n) => n < 4).length === 0);
  check('wheel: a small nudge at the end of a quiet list does not page', listRun([[0, 30, 1500], [0, 20], [0, 15]], () => false).length === 0);
  check('wheel: a firm swipe at the end of a quiet list pages', listRun([[0, 30, 1500], [0, 60], [0, 90], [0, 70]], () => false).join() === '1');
  check('wheel: opposite twitch at the end of a list swipe is ignored', listRun([...swipeDown(120).slice(0, 5), [0, -3], [0, 40], [0, 20]], (n) => n < 3).length === 0);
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

  // The installed app looks the name up through Rust (BigDataCloud 503s the webview's tauri.localhost origin).
  mem.clear();
  calls.length = 0;
  const viaRust = await locateAuto('id', async () => [-7.2575, 112.7521], async () => 'Surabaya');
  check('auto: name from injected lookup, no webview fetch', viaRust?.name === 'Surabaya' && !calls.some((u) => u.includes('bigdatacloud')), calls.join(' '));
  const failing = await locateAuto('id', async () => [-1.2, 116.8], async () => {
    throw new Error('503');
  });
  check('auto: failed name lookup keeps weather alive, name empty', failing?.name === '' && failing.lat === -1.2, JSON.stringify(failing));

  check('round coord', roundCoord(-6.594449) === -6.59 && roundCoord(106.7892) === 106.79);
  check('weather icon/label', weatherIcon(0, false) === 'moon' && weatherLabel(61, 'id') === 'Hujan' && weatherLabel(2, 'en') === 'Partly cloudy');
}

// ------------------------------------------------------------ agenda
function agendaTests() {
  const ev = (over: Partial<CalEvent>): CalEvent => ({
    id: 'e',
    title: 'T',
    start: at(12, 7, 9),
    end: at(12, 7, 10),
    allDay: false,
    location: null,
    link: null,
    joinUrl: null,
    joinKind: null,
    calendarId: 'primary',
    color: null,
    holiday: false,
    ...over,
  });

  // 7 Dec 2026 is a Monday; 5 Dec a Saturday.
  check('weekStart: Saturday → Monday', fmt(weekStart(at(12, 5, 15))) === '2026-11-30 00:00', fmt(weekStart(at(12, 5, 15))));
  check('weekStart: Monday stays', fmt(weekStart(at(12, 7, 8))) === '2026-12-07 00:00');
  check('weekStart: Sunday → previous Monday', fmt(weekStart(at(12, 6, 23))) === '2026-11-30 00:00');
  const wk = weekDays(at(12, 5, 15));
  check('weekDays: 7 consecutive days', wk.length === 7 && fmt(wk[0]) === '2026-11-30 00:00' && fmt(wk[6]) === '2026-12-06 00:00');

  const g = monthGrid(at(12, 15, 12));
  check('monthGrid: 42 cells, Monday first', g.length === 42 && fmt(g[0]) === '2026-11-30 00:00', fmt(g[0]));
  check('monthGrid: covers the whole month', g.some((d) => fmt(d) === '2026-12-01 00:00') && g.some((d) => fmt(d) === '2026-12-31 00:00'));
  check('monthGrid: Feb 2026 starts on Monday 26 Jan', fmt(monthGrid(at(2, 10, 12))[0]) === '2026-01-26 00:00', fmt(monthGrid(at(2, 10, 12))[0]));
  check('addMonths: Dec → Jan next year', fmt(addMonths(at(12, 31, 12), 1)) === '2027-01-01 00:00');
  check('addMonths: Jan → Dec previous year', fmt(addMonths(at(1, 15, 12), -1)) === '2025-12-01 00:00');
  check('addDays: across month end', fmt(addDays(at(12, 31, 15), 1)) === '2027-01-01 00:00');
  check('addDays: never shifts the clock (DST-safe)', new Date(addDays(at(3, 28, 0), 2)).getHours() === 0);
  check('sameMonth', sameMonth(at(12, 1, 0), at(12, 31, 23)) && !sameMonth(at(11, 30, 12), at(12, 1, 12)));
  check('dayKey', dayKey(at(1, 5, 23, 59)) === '2026-01-05');

  const [from, to] = rangeOf(wk);
  check('rangeOf: [Mon, next Mon)', fmt(from) === '2026-11-30 00:00' && fmt(to) === '2026-12-07 00:00');
  check('inSyncWindow: today..+7 inside', inSyncWindow(at(12, 3, 0), at(12, 11, 0), at(12, 3, 10)));
  check('inSyncWindow: past days are outside', !inSyncWindow(at(11, 30, 0), at(12, 7, 0), at(12, 3, 10)));
  check('inSyncWindow: next week is outside', !inSyncWindow(at(12, 7, 0), at(12, 14, 0), at(12, 3, 10)));

  const timed = ev({ id: 'a', title: 'Rapat', start: at(12, 7, 9), end: at(12, 7, 10) });
  const allDay = ev({ id: 'b', title: 'Lomba', allDay: true, start: at(12, 7, 0), end: at(12, 8, 0) });
  const hol = ev({ id: 'h', title: 'Natal', allDay: true, holiday: true, start: at(12, 25, 0), end: at(12, 26, 0) });
  const multi = ev({ id: 'm', title: 'Kemah', allDay: true, start: at(12, 10, 0), end: at(12, 13, 0) });
  const idx = indexByDay([timed, allDay, hol, multi]);
  check('indexByDay: one-day all-day does not leak into the next day', !(idx.get('2026-12-08') ?? []).some((e) => e.id === 'b'));
  check('indexByDay: all-day sorts before timed', (idx.get('2026-12-07') ?? []).map((e) => e.id).join() === 'b,a', (idx.get('2026-12-07') ?? []).map((e) => e.id).join());
  check('indexByDay: multi-day on each day, end exclusive', ['10', '11', '12'].every((d) => (idx.get(`2026-12-${d}`) ?? []).some((e) => e.id === 'm')) && !(idx.get('2026-12-13') ?? []).length);
  check('indexByDay: holiday', (idx.get('2026-12-25') ?? [])[0]?.holiday === true);
  const sameDay = indexByDay([ev({ id: 'x', title: 'Late', start: at(12, 9, 18), end: at(12, 9, 19) }), ev({ id: 'y', title: 'H', holiday: true, allDay: true, start: at(12, 9, 0), end: at(12, 10, 0) }), ev({ id: 'z', title: 'Early', start: at(12, 9, 8), end: at(12, 9, 9) })]);
  check('indexByDay: holiday, then timed by start', (sameDay.get('2026-12-09') ?? []).map((e) => e.id).join() === 'y,z,x', (sameDay.get('2026-12-09') ?? []).map((e) => e.id).join());
  check('indexByDay: zero-length event still lands on its day', (indexByDay([ev({ id: 'z', start: at(12, 9, 8), end: at(12, 9, 8) })]).get('2026-12-09') ?? []).length === 1);

  const merged = mergeEvents([timed], [timed, allDay]);
  check('mergeEvents: dedupe by id+start', merged.length === 2 && merged[0] === timed);
  const inst1 = ev({ id: 'r', start: at(12, 7, 9) });
  const inst2 = ev({ id: 'r', start: at(12, 14, 9) });
  check('mergeEvents: same id on another date is kept', mergeEvents([inst1], [inst2]).length === 2);

  const nowMs = at(12, 7, 9, 30);
  check('nextEvent: running event wins', nextEvent([ev({ id: 'p', start: at(12, 7, 8), end: at(12, 7, 8, 30) }), timed, ev({ id: 'q', start: at(12, 7, 11), end: at(12, 7, 12) })], nowMs)?.id === 'a');
  check('nextEvent: skips all-day and holidays', nextEvent([allDay, hol], nowMs) === null);
  check('nextEvent: nothing left', nextEvent([ev({ start: at(12, 7, 8), end: at(12, 7, 9) })], nowMs) === null);
  const point = ev({ id: 'due', title: 'PR 4 is due', start: at(12, 8, 23, 59), end: at(12, 8, 23, 59) });
  check('eventEnd: point event gets 1 min grace', eventEnd(point) === point.start + 60_000);
  check('eventEnd: timed span & all-day unchanged', eventEnd(timed) === timed.end && eventEnd(allDay) === allDay.end);
  check('nextEvent: point event stays visible during its minute', nextEvent([point], point.start + 30_000)?.id === 'due');
  check('nextEvent: point event drops after its minute', nextEvent([point], point.start + 60_000) === null);
  check('fmtSpan: range vs single time', fmtSpan(at(12, 8, 9, 0), at(12, 8, 10, 30)) === '09:00–10:30' && fmtSpan(point.start, point.end) === '23:59');
  check('icalErrorText: known and HTTP codes', icalErrorText('id', 'http_404').includes('404') && icalErrorText('en', 'invalid_ics').includes('iCal') && icalErrorText('id', 'weird').includes('weird'));

  // Resting notch per-day agenda rotation
  const dec10 = at(12, 10, 14, 36);
  const items = [
    { key: 'past', at: at(12, 10, 14, 0) },
    { key: 'a', at: at(12, 11, 9, 30) },
    { key: 'b', at: at(12, 11, 13, 0) },
    { key: 'c', at: at(12, 11, 23, 59) }, // same day as `a` even though >24 h from `dec10`
    { key: 'later', at: at(12, 12, 9, 0) },
  ];
  const day = dayUpcoming(items, dec10);
  check('dayUpcoming: collects all upcoming events on the same day as the soonest within 24h', day.map((x) => x.key).join() === 'a,b,c', day.map((x) => x.key).join());
  check('dayUpcoming: empty when soonest item is >= 24h away', dayUpcoming([{ key: 'far', at: at(12, 11, 15, 0) }], dec10).length === 0);
  check('dayUpcoming: includes item within 1 min grace', dayUpcoming([{ key: 'now', at: dec10 - 30_000 }], dec10).length === 1);
  check(
    'rotateIndex: cycles cleanly and handles negative elapsed',
    rotateIndex(3, AGENDA_ROTATE_MS, 0) === 0 &&
      rotateIndex(3, AGENDA_ROTATE_MS, AGENDA_ROTATE_MS - 1) === 0 &&
      rotateIndex(3, AGENDA_ROTATE_MS, AGENDA_ROTATE_MS) === 1 &&
      rotateIndex(3, AGENDA_ROTATE_MS, AGENDA_ROTATE_MS * 2) === 2 &&
      rotateIndex(3, AGENDA_ROTATE_MS, AGENDA_ROTATE_MS * 3) === 0 &&
      rotateIndex(3, AGENDA_ROTATE_MS, -1) === 2 &&
      rotateIndex(1, AGENDA_ROTATE_MS, 99_999) === 0,
  );
}
agendaTests();

// ------------------------------------------------------------ event colours + reminders
function colorTests() {
  check('palette: 24 swatches, 13 on the first row', EVENT_COLORS.length === 24 && EVENT_COLORS_ROW1 === 13);
  check('palette: every hex is valid and unique', EVENT_COLORS.every((c) => normHex(c.hex) === c.hex) && new Set(EVENT_COLORS.map((c) => c.hex)).size === 24);
  check('palette: every swatch has a name', EVENT_COLORS.every((c) => c.name.length > 2) && new Set(EVENT_COLORS.map((c) => c.name)).size === 24);
  check('normHex: short form and case', normHex('#abc') === '#AABBCC' && normHex(' #f6bf26 ') === '#F6BF26');
  check('normHex: junk → null', normHex('red') === null && normHex('#12345') === null && normHex('') === null && normHex(null) === null && normHex(undefined) === null);
  check('colorName: known and unknown', colorName('#7986cb') === 'Lavender' && colorName('#123456') === null && colorName(null) === null);
  check('luminance: black 0, white 1', luminance('#000000') === 0 && Math.abs(luminance('#ffffff') - 1) < 1e-9);
  check('inkOn: white on deep colours', inkOn('#3F51B5') === '#fff' && inkOn('#0B8043') === '#fff' && inkOn('#D50000') === '#fff' && inkOn('#616161') === '#fff');
  check('inkOn: dark on light colours', inkOn('#F6BF26') !== '#fff' && inkOn('#E4C441') !== '#fff' && inkOn('#C0CA33') !== '#fff' && inkOn('#F09300') !== '#fff');
  check('inkOn: no colour → white', inkOn(null) === '#fff' && inkOn('nope') === '#fff');
  const vars = evVars('#039be5');
  check('evVars: exposes colour, ink, halo and fg', vars.includes('--ev:#039BE5') && vars.includes('--ev-ink:') && vars.includes('--ev-halo:') && vars.includes('--ev-fg:'));
  check('evVars: empty for no / bad colour', evVars(null) === '' && evVars('x') === '');
}
colorTests();

function remindTests() {
  check('toMinutes: units', toMinutes(10, 'min') === 10 && toMinutes(2, 'hour') === 120 && toMinutes(1, 'day') === 1440 && toMinutes(1, 'week') === 10080);
  check('toMinutes: 4 weeks is the limit', toMinutes(4, 'week') === MAX_LEAD_MIN && toMinutes(5, 'week') === 0 && toMinutes(29, 'day') === 0);
  check('toMinutes: junk → 0', toMinutes(0, 'min') === 0 && toMinutes(-5, 'hour') === 0 && toMinutes(NaN, 'day') === 0);
  const s = (m: number) => JSON.stringify(splitLead(m));
  check('splitLead: biggest even unit', s(90) === '{"n":90,"unit":"min"}' && s(120) === '{"n":2,"unit":"hour"}' && s(1440) === '{"n":1,"unit":"day"}' && s(10080) === '{"n":1,"unit":"week"}' && s(2880) === '{"n":2,"unit":"day"}');
  check('splitLead: 1500 min (25 h) stays hours', s(1500) === '{"n":25,"unit":"hour"}');
  check('normalizeLeads: sorted, unique, valid only', normalizeLeads([30, 10, 10, 0, -4, 5.5, 99999]).join() === '10,30');
  check('normalizeLeads: capped at 5', normalizeLeads([1, 2, 3, 4, 5, 6, 7]).length === MAX_REMINDERS);
  check('addLead: adds in order, ignores duplicates', addLead([30], 10).join() === '10,30' && addLead([10, 30], 10).join() === '10,30');
  check('addLead: invalid or full list is left alone', addLead([10], 0).join() === '10' && addLead([1, 2, 3, 4, 5], 6).join() === '1,2,3,4,5');
  check('removeLead', removeLead([10, 30, 60], 30).join() === '10,60' && removeLead([10], 99).join() === '10');
  check(
    'shortLead: id & en',
    shortLead(10, 'id') === '10m' &&
      shortLead(60, 'id') === '1j' &&
      shortLead(60, 'en') === '1h' &&
      shortLead(2880, 'id') === '2h' &&
      shortLead(2880, 'en') === '2d' &&
      shortLead(10080, 'id') === '1mg' &&
      shortLead(10080, 'en') === '1w',
  );
  const soonRem = act('reminder-lead:1', { source: 'reminder', kind: 'soon' });
  const dueRem = act('reminder:1', { source: 'reminder', kind: 'due' });
  check('reminder soon is countdown with 12s alert', isCountdown(soonRem) && !isCountdown(dueRem) && alertDurationMs(soonRem) === 12000 && alertDurationMs(dueRem) === 30000);
  const base = 1_700_000_000_000;
  check(
    'maxLeadFor: strictly shorter than remaining time for one-off',
    maxLeadFor(base + 5 * 60_000, base, 'none') === 4 &&
      maxLeadFor(base + 5 * 60_000 + 30_000, base, 'none') === 5 &&
      maxLeadFor(base + 60_000, base, 'none') === 0 &&
      maxLeadFor(base + 75_000, base, 'none') === 1 &&
      maxLeadFor(base - 10_000, base, 'none') === 0,
  );
  check(
    'maxLeadFor: repeating bounded by cycle',
    maxLeadFor(base + 5 * 60_000, base, 'daily') === 1439 &&
      maxLeadFor(base + 5 * 60_000, base, 'weekdays') === 1439 &&
      maxLeadFor(base + 5 * 60_000, base, 'weekly') === 10079,
  );
  check('invalidLeads: catches leads >= time remaining', invalidLeads([2, 4, 5, 10], 4).join() === '5,10');
  const snAct = act('sysnotif:99', { source: 'sysnotif', kind: 'toast' });
  check('sysnotif routes to notifications page with 6.5s alert', pageOf(snAct) === 'notifications' && alertDurationMs(snAct) === 6500);
}
remindTests();

// ----------------------------------------------------------------- resting notch rotation
function ambientTests() {
  const SONG = 30_000;
  const HOLD = 6_000;
  const slots = ['song', 'clock', 'weather'] as const;
  const at = (ms: number) => ambientAt([...slots], SONG, HOLD, ms);
  check('ambient: the song comes first and stays its full time', at(0) === 'song' && at(29_999) === 'song');
  check('ambient: then each widget for the hold time, in order', at(30_000) === 'clock' && at(35_999) === 'clock' && at(36_000) === 'weather' && at(41_999) === 'weather');
  check('ambient: the list repeats', at(42_000) === 'song' && at(42_000 + 30_000) === 'clock');
  check('ambient: song alone = always the song', ambientAt(['song'], SONG, HOLD, 123_456) === 'song' && ambientAt([], SONG, HOLD, 5) === 'song');
  check('ambient: order follows the list (song need not be first)', ambientAt(['clock', 'song'], SONG, HOLD, 0) === 'clock' && ambientAt(['clock', 'song'], SONG, HOLD, 6_000) === 'song');
  check('ambient: a clock set back (negative elapsed) still lands on a widget', ['song', 'clock', 'weather'].includes(at(-1_000)));
}
ambientTests();

// ----------------------------------------------------------------- Home background theme
function homeBgTests() {
  const dark = autoContrast(0.08);
  const mid = autoContrast(0.45);
  const bright = autoContrast(0.95);
  check('autoContrast: dark < mid < bright dim', dark.dim < mid.dim && mid.dim < bright.dim);
  check('autoContrast: tones classified accurately', dark.tone === 'dark' && mid.tone === 'mid' && bright.tone === 'bright');
  check('autoContrast: card alpha stays readable', dark.card >= 0.58 && bright.card <= 0.85 && bright.card > dark.card);
  check('clampPan & clampZoom: bounds + NaN defaults', clampPan(-10) === 0 && clampPan(140) === 100 && clampPan(NaN) === 50 && clampZoom(0.4) === 1 && clampZoom(4) === 2.5 && clampZoom(NaN) === 1);
  // Square 1000x1000 inside 2:1 banner (400x200) at zoom 1 -> covers full width, 500px tall slice.
  const top = visibleCropRect(1000, 1000, 400, 200, 50, 0, 1);
  const bot = visibleCropRect(1000, 1000, 400, 200, 50, 100, 1);
  check('visibleCropRect: top & bottom edges never exceed image', top.sy === 0 && Math.abs(top.sh - 500) < 0.01 && Math.abs(bot.sy - 500) < 0.01 && Math.abs(bot.sy + bot.sh - 1000) < 0.01);
  const z2 = visibleCropRect(1000, 1000, 400, 200, 100, 100, 2);
  check('visibleCropRect: zoom 2x at bottom-right stays clamped flush', Math.abs(z2.sx + z2.sw - 1000) < 0.01 && Math.abs(z2.sy + z2.sh - 1000) < 0.01);
  const panned = dragToPan(50, 50, 0, -100, 400, 200, 1000, 1000, 1);
  check('dragToPan: dragging up shifts vertical crop down (toward 100%)', panned.y === 100 && panned.x === 50);
  check('fmtBgSize: KB and MB formatting', fmtBgSize(512 * 1024) === '512 KB' && fmtBgSize(2.5 * 1024 * 1024) === '2.5 MB');
}
homeBgTests();

void weatherTests()
  .catch((e) => check('weather tests ran', false, String(e)))
  .finally(() => {
    console.log(`\n${pass} passed, ${fail} failed`);
    if (fail) process.exitCode = 1;
  });
