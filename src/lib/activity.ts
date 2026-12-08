// Activity Manager: decides what owns the resting notch.
//
// Priorities (from the providers): reminder due 100 · timer done 95 (pop-up) ·
// calendar 90 · speed alert 80 (pop-up) · Google re-auth 70 (pop-up) ·
// upcoming reminder 60 · running timer 55 · media 40 (paused 38).
// Nothing claiming the notch → the default face (clock + what's next).
//
// Countdowns (upcoming reminder, calendar event) only "peek": they show for
// PEEK_MS at each milestone (first seen, 15 / 5 / 1 min left, start), and stay
// for the whole last minute (progress ring) — then the notch goes back to
// whatever it showed before.

import type { Activity, PageId } from './types';

export const PEEK_MS = 8000;

export function alive(a: Activity, now: number): boolean {
  return a.expiresAt == null || a.expiresAt > now;
}

export function byPriority(a: Activity, b: Activity): number {
  return (
    b.priority - a.priority ||
    (a.startsAt ?? Number.MAX_SAFE_INTEGER) - (b.startsAt ?? Number.MAX_SAFE_INTEGER) ||
    a.id.localeCompare(b.id)
  );
}

/** Upcoming reminders and calendar events count down instead of staying. */
export function isCountdown(a: Activity): boolean {
  return (a.source === 'reminder' && (a.kind === 'upcoming' || a.kind === 'soon')) || a.source === 'calendar';
}

export type PeekStage = 'far' | '15m' | '5m' | '1m' | 'now';

export function peekStage(left: number): PeekStage {
  if (left <= 0) return 'now';
  if (left <= 60_000) return '1m';
  if (left <= 5 * 60_000) return '5m';
  if (left <= 15 * 60_000) return '15m';
  return 'far';
}

/** Remembers when each countdown peek ends (`id|startsAt|stage` → until). */
export class Peeker {
  private until = new Map<string, number>();

  peeking(a: Activity, now: number): boolean {
    if (!isCountdown(a)) return true;
    const at = a.startsAt ?? now;
    const left = at - now;
    // The whole last minute stays visible (J1: ring + wiggling bell).
    if (left > 0 && left <= 60_000) return true;
    const key = `${a.id}|${at}|${peekStage(left)}`;
    let until = this.until.get(key);
    if (until === undefined) {
      until = now + PEEK_MS;
      this.until.set(key, until);
      if (this.until.size > 200) {
        for (const [k, v] of this.until) if (v < now - 3_600_000) this.until.delete(k);
      }
    }
    return now < until;
  }
}

export function pickPrimary(list: Activity[], now: number, peeking: (a: Activity) => boolean): Activity | null {
  return (
    list
      .filter((a) => a.slot === 'primary' && alive(a, now) && peeking(a))
      .sort(byPriority)[0] ?? null
  );
}

/** Key that makes an activity pop the notch open once per stage. */
export function popupKeyOf(a: Activity): string {
  return `${a.id}#${a.popupKey}`;
}

export function pageOf(a: Activity | null | undefined): PageId {
  switch (a?.source) {
    case 'reminder':
    case 'tasks':
      return 'reminders';
    case 'calendar':
      return 'calendar';
    case 'media':
      return 'media';
    case 'timer':
      return 'timer';
    case 'speed':
      return 'speed';
    case 'sysnotif':
      return 'notifications';
    default:
      return 'home';
  }
}

/** How long a popped-open alert stays before the notch settles again. */
export function alertDurationMs(a: Activity): number {
  switch (a.source) {
    case 'speed':
      return 4500;
    case 'calendar':
      return a.actions.includes('join') ? 15000 : 9000;
    case 'reminder':
      return a.kind === 'soon' ? 12000 : 30000;
    case 'timer':
      return 20000;
    case 'update':
      return 15000;
    case 'sysnotif':
      return 6500;
    default:
      return 8000;
  }
}
