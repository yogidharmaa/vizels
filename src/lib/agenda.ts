// Pure helpers for the Agenda page: week strip, month grid, per-day grouping,
// merging events read on demand. No DOM, no store: unit-tested in tests/run.ts.
import type { CalEvent } from './types';
import { startOfDay } from './format';

export const DAY_MS = 86_400_000;
/** The background sync covers today + 7 more days (see google.rs). */
export const SYNC_DAYS = 8;
/** Longest span of one event drawn on the grid (guards a runaway multi-month event). */
const MAX_SPAN_DAYS = 42;

/** Local midnight `n` days after `ms` (DST-safe, unlike adding 24 h). */
export function addDays(ms: number, n: number): number {
  const d = new Date(ms);
  return new Date(d.getFullYear(), d.getMonth(), d.getDate() + n).getTime();
}

/** First day of the month `n` months after the one holding `ms`. */
export function addMonths(ms: number, n: number): number {
  const d = new Date(ms);
  return new Date(d.getFullYear(), d.getMonth() + n, 1).getTime();
}

/** Monday 00:00 of the week holding `ms` (the week starts on Monday). */
export function weekStart(ms: number): number {
  const d = new Date(startOfDay(ms));
  return addDays(d.getTime(), -((d.getDay() + 6) % 7));
}

/** The 7 days (Mon…Sun) of the week holding `anchor`. */
export function weekDays(anchor: number): number[] {
  const s = weekStart(anchor);
  return Array.from({ length: 7 }, (_, i) => addDays(s, i));
}

/** 6 rows × 7 days (Monday first) that cover the month holding `anchor`. */
export function monthGrid(anchor: number): number[] {
  const d = new Date(anchor);
  const s = weekStart(new Date(d.getFullYear(), d.getMonth(), 1).getTime());
  return Array.from({ length: 42 }, (_, i) => addDays(s, i));
}

export function sameMonth(a: number, b: number): boolean {
  const x = new Date(a);
  const y = new Date(b);
  return x.getFullYear() === y.getFullYear() && x.getMonth() === y.getMonth();
}

/** `YYYY-MM-DD` of a local day. */
export function dayKey(ms: number): string {
  const d = new Date(ms);
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

/** `[from, to)` (ms) that a list of consecutive days covers. */
export function rangeOf(days: number[]): [number, number] {
  return [days[0], addDays(days[days.length - 1], 1)];
}

/** True when `[from, to)` lies inside what the background sync already holds. */
export function inSyncWindow(from: number, to: number, now: number): boolean {
  const lo = startOfDay(now);
  return from >= lo && to <= addDays(lo, SYNC_DAYS);
}

/** Holidays first, then all-day, then by start time. */
export function compareEvents(a: CalEvent, b: CalEvent): number {
  if (a.holiday !== b.holiday) return a.holiday ? -1 : 1;
  if (a.allDay !== b.allDay) return a.allDay ? -1 : 1;
  return a.start - b.start || a.title.localeCompare(b.title);
}

/**
 * Events bucketed by every local day they touch (multi-day and all-day events
 * appear on each of their days; Google's all-day `end` is exclusive).
 */
export function indexByDay(events: CalEvent[]): Map<string, CalEvent[]> {
  const map = new Map<string, CalEvent[]>();
  for (const e of events) {
    const last = e.end > e.start ? e.end : e.start + 1;
    let d = startOfDay(e.start);
    for (let n = 0; d < last && n < MAX_SPAN_DAYS; n++) {
      const k = dayKey(d);
      const list = map.get(k);
      if (list) list.push(e);
      else map.set(k, [e]);
      d = addDays(d, 1);
    }
  }
  for (const list of map.values()) list.sort(compareEvents);
  return map;
}

/** Same event twice (synced + fetched on demand) is kept once; `base` wins. */
export function mergeEvents(base: CalEvent[], extra: CalEvent[]): CalEvent[] {
  const seen = new Set<string>();
  const out: CalEvent[] = [];
  for (const e of [...base, ...extra]) {
    const k = `${e.id}@${e.start}`;
    if (seen.has(k)) continue;
    seen.add(k);
    out.push(e);
  }
  return out;
}

/** Effective end timestamp: point events (`end <= start`, e.g. Moodle deadlines) stay active for 1 min. */
export function eventEnd(ev: Pick<CalEvent, 'start' | 'end' | 'allDay'>): number {
  return !ev.allDay && ev.end <= ev.start ? ev.start + 60_000 : ev.end;
}

/** The next event worth a hero card: running now, else the soonest timed one still to come. */
export function nextEvent(events: CalEvent[], now: number): CalEvent | null {
  let best: CalEvent | null = null;
  for (const e of events) {
    if (e.allDay || e.holiday || eventEnd(e) <= now) continue;
    if (!best || e.start < best.start) best = e;
  }
  return best;
}

/** How long each event stays on the resting notch when rotating through a day's agendas. */
export const AGENDA_ROTATE_MS = 6_000;

/**
 * Upcoming items on the same local day as the soonest upcoming item within 24 hours.
 * Lets the resting notch rotate cleanly through every agenda scheduled for that day.
 */
export function dayUpcoming<T extends { at: number }>(items: readonly T[], now: number): T[] {
  const first = items.find((i) => i.at >= now - 60_000);
  if (!first || first.at - now >= 24 * 3_600_000) return [];
  const k = dayKey(first.at);
  return items.filter((i) => i.at >= now - 60_000 && dayKey(i.at) === k);
}

/** Index (`0..count-1`) shown after `elapsedMs`, advancing every `holdMs`. */
export function rotateIndex(count: number, holdMs: number, elapsedMs: number): number {
  if (count <= 1 || holdMs <= 0) return 0;
  const cycle = count * holdMs;
  const t = ((elapsedMs % cycle) + cycle) % cycle;
  return Math.floor(t / holdMs);
}
