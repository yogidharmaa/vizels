// Reminders of an event ("notify me N minutes before"): the limits Google puts on them
// and the unit maths of the composer. No DOM, no store: unit-tested in tests/run.ts.

/** Google keeps at most 5 reminders per event. */
export const MAX_REMINDERS = 5;
/** …and none further out than 4 weeks. */
export const MAX_LEAD_MIN = 40_320;

export type LeadUnit = 'min' | 'hour' | 'day' | 'week';
export const LEAD_UNITS: LeadUnit[] = ['min', 'hour', 'day', 'week'];

const UNIT_MIN: Record<LeadUnit, number> = { min: 1, hour: 60, day: 1_440, week: 10_080 };

/** `n` units → minutes, whole and inside 1 minute … 4 weeks (NaN / junk → 0, i.e. invalid). */
export function toMinutes(n: number, unit: LeadUnit): number {
  const v = Math.round(n * UNIT_MIN[unit]);
  return Number.isFinite(v) && v >= 1 && v <= MAX_LEAD_MIN ? v : 0;
}

/** Minutes → the biggest unit that divides them evenly (90 → 90 min, 120 → 2 hours, 1440 → 1 day). */
export function splitLead(min: number): { n: number; unit: LeadUnit } {
  for (const unit of ['week', 'day', 'hour'] as const) {
    if (min >= UNIT_MIN[unit] && min % UNIT_MIN[unit] === 0) return { n: min / UNIT_MIN[unit], unit };
  }
  return { n: min, unit: 'min' };
}

/** Valid, unique, soonest-first, at most 5. */
export function normalizeLeads(list: readonly number[]): number[] {
  const ok = [...new Set(list.filter((m) => Number.isInteger(m) && m >= 1 && m <= MAX_LEAD_MIN))];
  return ok.sort((a, b) => a - b).slice(0, MAX_REMINDERS);
}

/** Adds a reminder (ignored when it is invalid, already there or the list is full). */
export function addLead(list: readonly number[], min: number): number[] {
  if (!min || list.includes(min) || list.length >= MAX_REMINDERS) return normalizeLeads(list);
  return normalizeLeads([...list, min]);
}

export function removeLead(list: readonly number[], min: number): number[] {
  return list.filter((m) => m !== min);
}

/** Compact badge label: `10m`, `1j`/`1h`, `2h`/`2d`, `1mg`/`1w`. */
export function shortLead(min: number, lang: 'id' | 'en'): string {
  const { n, unit } = splitLead(min);
  const u =
    lang === 'id'
      ? { min: 'm', hour: 'j', day: 'h', week: 'mg' }[unit]
      : { min: 'm', hour: 'h', day: 'd', week: 'w' }[unit];
  return `${n}${u}`;
}

/**
 * Largest advance reminder (minutes) valid for a reminder due at `dueMs`.
 * - One-off (`none`): strictly shorter than time remaining (`dueMs - nowMs`),
 *   so due in 5m 00s → max 4 min; due in 5m 30s → max 5 min; <= 1m → 0 (none allowed).
 * - Repeating: bounded by one cycle minus 1 min (`daily`/`weekdays` → 1439, `weekly` → 10079).
 */
export function maxLeadFor(dueMs: number, nowMs: number, repeat: 'none' | 'daily' | 'weekly' | 'weekdays'): number {
  if (repeat === 'daily' || repeat === 'weekdays') return 1_439;
  if (repeat === 'weekly') return 10_079;
  const left = dueMs - nowMs;
  if (left <= 60_000) return 0;
  return Math.min(MAX_LEAD_MIN, Math.ceil(left / 60_000) - 1);
}

/** Leads that exceed `maxMin` (cannot fire before the reminder is due). */
export function invalidLeads(leads: readonly number[], maxMin: number): number[] {
  return leads.filter((m) => m > maxMin);
}
