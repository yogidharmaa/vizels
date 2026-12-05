// Natural-language quick-add parser (Bahasa Indonesia + English).
//
//   "besok jam 9 rapat tim"          → tomorrow 09:00
//   "10 menit lagi angkat jemuran"    → in 10 minutes
//   "30 detik lagi cek oven"          → in 30 seconds
//   "jam 09:30:15 absen"              → 09:30:15
//   "tiap hari jam 7 minum obat"      → daily 07:00
//   "tomorrow 9am standup", "in 15 min stretch", "in 45 sec tea", "every monday 9am gym"

import type { Repeat } from './types';

export interface ParsedReminder {
  title: string;
  dueAt: number;
  repeat: Repeat;
  /** A time or a duration was recognised. */
  hasTime: boolean;
  /** A day / date was recognised. */
  hasDate: boolean;
  /** Nothing recognised → in one hour. */
  fallback: boolean;
}

type Period = 'pagi' | 'siang' | 'sore' | 'malam' | 'am' | 'pm';

const WEEKDAYS: Record<string, number> = {
  minggu: 0, ahad: 0, senin: 1, selasa: 2, rabu: 3, kamis: 4, jumat: 5, "jum'at": 5, sabtu: 6,
  sunday: 0, sun: 0, monday: 1, mon: 1, tuesday: 2, tue: 2, tues: 2, wednesday: 3, wed: 3,
  thursday: 4, thu: 4, thur: 4, thurs: 4, friday: 5, fri: 5, saturday: 6, sat: 6,
};

const MONTHS: Record<string, number> = {
  jan: 0, januari: 0, january: 0, feb: 1, februari: 1, february: 1, mar: 2, maret: 2, march: 2,
  apr: 3, april: 3, mei: 4, may: 4, jun: 5, juni: 5, june: 5, jul: 6, juli: 6, july: 6,
  agu: 7, agt: 7, agus: 7, agustus: 7, aug: 7, august: 7, sep: 8, sept: 8, september: 8,
  okt: 9, oktober: 9, oct: 9, october: 9, nov: 10, november: 10, des: 11, desember: 11,
  dec: 11, december: 11,
};

const WD_ID = 'senin|selasa|rabu|kamis|jumat|jum\'at|sabtu|minggu|ahad';
const WD_EN = 'monday|tuesday|wednesday|thursday|friday|saturday|sunday|mon|tues|tue|wed|thurs|thur|thu|fri|sat|sun';
const MONTH_RE = Object.keys(MONTHS).sort((a, b) => b.length - a.length).join('|');
const PERIOD_RE = 'am|pm|a\\.m\\.|p\\.m\\.|pagi|siang|sore|malam';

const FILLERS = [
  /^(?:tolong\s+)?(?:ingatkan|ingetin|ingatin|ingatkan)\s+(?:aku|saya|gue|gw)?\s*(?:untuk|buat|utk|kalau|kalo)?\s*/i,
  /^(?:remind\s+me\s+(?:to\s+)?|reminder\s*:?\s*|todo\s*:?\s*)/i,
  /^(?:untuk|buat|utk|to)\s+/i,
];

class Scanner {
  readonly lower: string;
  private readonly orig: string;
  private mask: string;

  constructor(input: string) {
    this.lower = input.toLowerCase();
    // toLowerCase can change length for a few exotic characters; then use lowercase for the title.
    this.orig = this.lower.length === input.length ? input : this.lower;
    this.mask = this.lower;
  }

  /** Finds `re` in the not-yet-consumed text and consumes the match. */
  take(re: RegExp): RegExpExecArray | null {
    const m = re.exec(this.mask);
    if (!m) return null;
    const start = m.index;
    const end = start + m[0].length;
    this.mask = this.mask.slice(0, start) + ' '.repeat(end - start) + this.mask.slice(end);
    return m;
  }

  /** Looks for `re` without consuming. */
  has(re: RegExp): boolean {
    return re.test(this.mask);
  }

  rest(): string {
    let out = '';
    for (let i = 0; i < this.orig.length; i++) {
      const consumed = this.mask[i] === ' ' && this.lower[i] !== ' ';
      out += consumed ? ' ' : this.orig[i];
    }
    return out;
  }
}

function toHour24(h: number, period: Period | null): number {
  switch (period) {
    case 'am':
    case 'pagi':
      return h === 12 ? 0 : h;
    case 'pm':
      return h === 12 ? 12 : h + 12;
    case 'siang':
      return h >= 1 && h <= 5 ? h + 12 : h;
    case 'sore':
      return h < 12 ? h + 12 : h;
    case 'malam':
      if (h === 12) return 0;
      return h >= 6 && h < 12 ? h + 12 : h;
    default:
      return h;
  }
}

function normPeriod(p: string | undefined): Period | null {
  if (!p) return null;
  const s = p.replace(/\./g, '');
  if (s === 'am' || s === 'pm' || s === 'pagi' || s === 'siang' || s === 'sore' || s === 'malam') return s;
  return null;
}

function roundUp5(ms: number): number {
  const step = 5 * 60_000;
  return Math.ceil(ms / step) * step;
}

function cleanTitle(s: string): string {
  let t = s.replace(/\s+/g, ' ').trim();
  for (const re of FILLERS) t = t.replace(re, '');
  t = t
    .replace(/^[\s,.;:!-]+|[\s,;:-]+$/g, '')
    .replace(/^(?:di|pada|on|at|jam|pukul)\s+/i, '')
    .replace(/\s+(?:di|pada|on|at|jam|pukul|ya|yaa|dong)$/i, '')
    .trim();
  return t ? t.charAt(0).toUpperCase() + t.slice(1) : '';
}

export function parseQuickAdd(input: string, now: Date = new Date()): ParsedReminder {
  const sc = new Scanner(input);
  const nowMs = now.getTime();

  let repeat: Repeat = 'none';
  let weekday: number | null = null;
  let dayOffset: number | null = null;
  let date: { y: number; m: number; d: number } | null = null;
  let hour: number | null = null;
  let minute = 0;
  let second = 0;
  let period: Period | null = null;
  let hint: Period | null = null; // "nanti malam", "lari pagi"
  let durationMs: number | null = null;
  let defaultHour: number | null = null;

  // ---- repeat ---------------------------------------------------------------
  if (sc.take(/\b(?:(?:setiap|tiap)\s+hari\s+kerja|hari\s+kerja|weekdays?|every\s+weekday)\b/)) {
    repeat = 'weekdays';
  } else {
    const wdRepeat =
      sc.take(new RegExp(`\\b(?:setiap|tiap)\\s+(?:hari\\s+)?(senin|selasa|rabu|kamis|jumat|jum'at|sabtu)\\b`)) ??
      sc.take(/\b(?:setiap|tiap)\s+hari\s+(minggu|ahad)\b/) ??
      sc.take(new RegExp(`\\bevery\\s+(${WD_EN})\\b`));
    if (wdRepeat) {
      repeat = 'weekly';
      weekday = WEEKDAYS[wdRepeat[1]] ?? null;
    } else if (sc.take(/\b(?:(?:setiap|tiap)\s+hari|every\s*day|daily|harian)\b/)) {
      repeat = 'daily';
    } else if (sc.take(/\b(?:(?:setiap|tiap)\s+minggu|every\s+week|weekly|mingguan)\b/)) {
      repeat = 'weekly';
    }
  }

  // ---- relative duration ------------------------------------------------------
  const unitMs = (u: string): number => {
    if (/^(?:jam|j|hours?|hrs?|h)$/.test(u)) return 3_600_000;
    if (/^(?:detik|dtk|seconds?|secs?|s)$/.test(u)) return 1_000;
    if (/^(?:hari|days?|d)$/.test(u)) return 86_400_000;
    return 60_000;
  };
  let m =
    sc.take(/\b(?:dalam|in)\s+(\d+(?:[.,]\d+)?)\s*(menit|mnt|minutes?|mins?|m|jam|j|hours?|hrs?|h|detik|dtk|seconds?|secs?|s|hari|days?|d)\b(?:\s*(?:lagi|from\s+now))?/) ??
    sc.take(/\b(\d+(?:[.,]\d+)?)\s*(menit|mnt|minutes?|mins?|jam|j|hours?|hrs?|detik|dtk|seconds?|secs?|hari|days?)\s*(?:lagi|from\s+now|later)\b/) ??
    sc.take(/\b(\d+(?:[.,]\d+)?)\s*(menit|mnt|minutes?|mins?)\b/) ??
    sc.take(/\b(\d+)(m|h)\b/);
  let durationDays: number | null = null;
  if (m) {
    const n = parseFloat(m[1].replace(',', '.'));
    const unit = unitMs(m[2]);
    if (unit === 86_400_000 && Number.isInteger(n)) durationDays = n;
    durationMs = n * unit;
  } else if ((m = sc.take(/\b(?:setengah\s+jam|half\s+an?\s+hour)\b(?:\s*(?:lagi|from\s+now))?/))) {
    durationMs = 30 * 60_000;
  } else if ((m = sc.take(/\b(?:sejam|an\s+hour|satu\s+jam)\s*(?:lagi|from\s+now)\b|\bin\s+an\s+hour\b/))) {
    durationMs = 3_600_000;
  }

  // ---- day words ----------------------------------------------------------------
  if (sc.take(/\b(?:nanti\s+malam|malam\s+ini|tonight)\b/)) {
    dayOffset = 0;
    hint = 'malam';
    defaultHour = 20;
  } else if (sc.take(/\b(?:nanti\s+sore|sore\s+ini|this\s+afternoon)\b/)) {
    dayOffset = 0;
    hint = 'sore';
    defaultHour = 16;
  } else if (sc.take(/\b(?:nanti\s+siang|siang\s+ini)\b/)) {
    dayOffset = 0;
    hint = 'siang';
    defaultHour = 13;
  } else if (sc.take(/\b(?:pagi\s+ini|this\s+morning)\b/)) {
    dayOffset = 0;
    hint = 'pagi';
    defaultHour = 9;
  }
  if (sc.take(/\b(?:lusa|day\s+after\s+tomorrow)\b/)) dayOffset = 2;
  else if (sc.take(/\b(?:besok|besuk|bsk|tomorrow|tmrw|tmr)\b/)) dayOffset = 1;
  else if (sc.take(/\b(?:hari\s+ini|today|tdy)\b/)) dayOffset = 0;
  else if (sc.take(/\b(?:minggu\s+depan|next\s+week)\b/)) dayOffset = 7;

  if (weekday === null) {
    const wd =
      sc.take(new RegExp(`\\b(?:hari\\s+)?(${WD_ID})(?:\\s+(?:depan|ini|nanti))?\\b`)) ??
      sc.take(new RegExp(`\\b(?:next\\s+|this\\s+|on\\s+)?(${WD_EN})\\b`));
    if (wd) weekday = WEEKDAYS[wd[1]] ?? null;
  }

  // ---- explicit dates ----------------------------------------------------------
  const y0 = now.getFullYear();
  let dm = sc.take(/\b(\d{1,2})[/-](\d{1,2})(?:[/-](\d{2,4}))?\b/);
  if (dm) {
    const y = dm[3] ? (dm[3].length === 2 ? 2000 + Number(dm[3]) : Number(dm[3])) : y0;
    date = { y, m: Number(dm[2]) - 1, d: Number(dm[1]) };
  } else if ((dm = sc.take(new RegExp(`\\b(\\d{1,2})\\s+(${MONTH_RE})\\b(?:\\s+(\\d{4}))?`)))) {
    date = { y: dm[3] ? Number(dm[3]) : y0, m: MONTHS[dm[2]], d: Number(dm[1]) };
  } else if ((dm = sc.take(new RegExp(`\\b(${MONTH_RE})\\s+(\\d{1,2})\\b(?:,?\\s+(\\d{4}))?`)))) {
    date = { y: dm[3] ? Number(dm[3]) : y0, m: MONTHS[dm[1]], d: Number(dm[2]) };
  } else if ((dm = sc.take(/\b(?:tgl|tanggal|tg)\.?\s*(\d{1,2})\b/))) {
    date = { y: y0, m: now.getMonth(), d: Number(dm[1]) };
    if (new Date(date.y, date.m, date.d, 23, 59).getTime() < nowMs) date.m += 1;
  }
  if (date && !dm?.[3] && dm && !/tgl|tanggal|tg/.test(dm[0])) {
    // dd/mm without a year that already passed → next year
    if (new Date(date.y, date.m, date.d, 23, 59).getTime() < nowMs) date.y += 1;
  }

  // ---- time -------------------------------------------------------------------
  const tm =
    sc.take(new RegExp(`\\b(?:jam|pukul|pkl\\.?|at|@)\\s*(?<h>\\d{1,2})(?:[:.](?<m>\\d{2})(?:[:.](?<s>\\d{2}))?)?\\s*(?<p>${PERIOD_RE})?(?=\\s|$|[,.!?])`)) ??
    sc.take(new RegExp(`\\b(?<h>\\d{1,2})[:.](?<m>\\d{2})(?:[:.](?<s>\\d{2}))?\\s*(?<p>${PERIOD_RE})?(?=\\s|$|[,.!?])`)) ??
    sc.take(new RegExp(`\\b(?<h>\\d{1,2})\\s*(?<p>${PERIOD_RE})(?=\\s|$|[,.!?])`));
  if (tm) {
    const g = tm.groups ?? {};
    hour = Number(g.h);
    minute = g.m ? Number(g.m) : 0;
    second = g.s ? Number(g.s) : 0;
    period = normPeriod(g.p);
    if (hour > 23 || minute > 59 || second > 59) {
      hour = null;
      minute = 0;
      second = 0;
    }
  } else if (sc.take(/\b(?:tengah\s+malam|midnight)\b/)) {
    hour = 0;
    dayOffset = dayOffset ?? 1;
  } else if (sc.take(/\b(?:tengah\s+hari|noon)\b/)) {
    hour = 12;
  }
  if (hour !== null && !period) {
    const h = new RegExp(`\\b(pagi|siang|sore|malam)\\b`).exec(sc.lower);
    if (h) hint = h[1] as Period;
  }

  // "3 hari lagi jam 8" → that day at 08:00 (a whole-day duration plus a clock time).
  if (durationDays !== null && hour !== null && dayOffset === null && date === null && weekday === null) {
    dayOffset = durationDays;
    durationMs = null;
  }

  // ---- compute -----------------------------------------------------------------
  const hasTime = durationMs !== null || hour !== null;
  const hasDate = dayOffset !== null || date !== null || weekday !== null;

  if (durationMs !== null) {
    return {
      title: cleanTitle(sc.rest()),
      dueAt: nowMs + Math.round(durationMs),
      repeat,
      hasTime: true,
      hasDate,
      fallback: false,
    };
  }

  let h24: number;
  if (hour !== null) {
    if (period) h24 = toHour24(hour, period);
    else if (hint) h24 = toHour24(hour, hint);
    else if (repeat === 'none' && hour >= 1 && hour <= 6) h24 = hour + 12; // "jam 3" → 15:00
    else h24 = hour;
  } else if (hasDate || repeat !== 'none') {
    h24 = defaultHour ?? 9;
  } else {
    // Nothing recognised: in one hour.
    return {
      title: cleanTitle(sc.rest()),
      dueAt: roundUp5(nowMs + 3_600_000),
      repeat,
      hasTime: false,
      hasDate: false,
      fallback: true,
    };
  }
  const min = hour !== null ? minute : 0;
  const sec = hour !== null ? second : 0;

  let due: Date;
  if (date) {
    due = new Date(date.y, date.m, date.d, h24, min, sec, 0);
  } else if (weekday !== null && dayOffset === null) {
    due = new Date(now.getFullYear(), now.getMonth(), now.getDate(), h24, min, sec, 0);
    let add = (weekday - now.getDay() + 7) % 7;
    if (add === 0 && due.getTime() <= nowMs) add = 7;
    due.setDate(due.getDate() + add);
  } else if (dayOffset !== null) {
    due = new Date(now.getFullYear(), now.getMonth(), now.getDate() + dayOffset, h24, min, sec, 0);
    if (dayOffset === 0 && hour === null && defaultHour === null) {
      due = new Date(roundUp5(nowMs + 3_600_000)); // "hari ini …" without a time
    }
  } else {
    due = new Date(now.getFullYear(), now.getMonth(), now.getDate(), h24, min, sec, 0);
    // "tiap minggu …" keeps today's weekday as its anchor (next week if today's time passed).
    if (due.getTime() <= nowMs && repeat !== 'weekly') due.setDate(due.getDate() + 1);
  }

  if (repeat === 'weekdays') {
    while (due.getTime() <= nowMs || due.getDay() === 0 || due.getDay() === 6) due.setDate(due.getDate() + 1);
  } else if (repeat === 'daily') {
    while (due.getTime() <= nowMs) due.setDate(due.getDate() + 1);
  } else if (repeat === 'weekly') {
    while (due.getTime() <= nowMs) due.setDate(due.getDate() + 7);
  }

  return { title: cleanTitle(sc.rest()), dueAt: due.getTime(), repeat, hasTime, hasDate, fallback: false };
}

// ------------------------------------------------------------------ edit

const DAY_ID = ['hari minggu', 'senin', 'selasa', 'rabu', 'kamis', 'jumat', 'sabtu'];
const DAY_EN = ['sunday', 'monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday'];
const p2 = (n: number) => String(n).padStart(2, '0');

/**
 * Text that parses back to the same reminder, used to prefill the quick-add
 * field when editing ("Meeting tim tiap senin 09:00", "Bayar listrik 25/12 10:00").
 * Past one-off reminders keep only their title so the time is chosen afresh.
 */
export function reminderToText(
  r: { title: string; dueAt: number; repeat: Repeat },
  lang: 'id' | 'en',
  now: number = Date.now(),
): string {
  if (r.repeat === 'none' && r.dueAt <= now) return r.title;
  const d = new Date(r.dueAt);
  const hm = `${p2(d.getHours())}:${p2(d.getMinutes())}${d.getSeconds() ? `:${p2(d.getSeconds())}` : ''}`;
  const id = lang === 'id';
  switch (r.repeat) {
    case 'daily':
      return `${r.title} ${id ? 'tiap hari' : 'every day'} ${hm}`;
    case 'weekdays':
      return `${r.title} ${id ? 'hari kerja' : 'every weekday'} ${hm}`;
    case 'weekly':
      return `${r.title} ${id ? `tiap ${DAY_ID[d.getDay()]}` : `every ${DAY_EN[d.getDay()]}`} ${hm}`;
    default:
      return `${r.title} ${p2(d.getDate())}/${p2(d.getMonth() + 1)} ${hm}`;
  }
}
