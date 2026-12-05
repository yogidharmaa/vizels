// Event colours: the Google Calendar palette (24 swatches, two rows) that can be picked
// when an event is added, plus the tiny colour maths the UI needs. No DOM, no store:
// unit-tested in tests/run.ts.
//
// Google's API only stores 11 of these (`colorId`); the exact pick is kept by Vizels
// (see google.rs) and shows in every dot, list and pop-up.

export interface EventColor {
  /** `#RRGGBB`, upper case. */
  hex: string;
  name: string;
}

/** Row 1 (13) and row 2 (11), in the order Google Calendar draws them. */
export const EVENT_COLORS: EventColor[] = [
  { hex: '#AD1457', name: 'Amaranth' },
  { hex: '#D81B60', name: 'Flamingo' },
  { hex: '#E67C73', name: 'Tomato' },
  { hex: '#D50000', name: 'Cherry' },
  { hex: '#F4511E', name: 'Tangerine' },
  { hex: '#EF6C00', name: 'Pumpkin' },
  { hex: '#F09300', name: 'Mango' },
  { hex: '#F6BF26', name: 'Sunflower' },
  { hex: '#E4C441', name: 'Citrus' },
  { hex: '#C0CA33', name: 'Avocado' },
  { hex: '#7CB342', name: 'Pistachio' },
  { hex: '#0B8043', name: 'Basil' },
  { hex: '#33B679', name: 'Eucalyptus' },
  { hex: '#009688', name: 'Peacock' },
  { hex: '#039BE5', name: 'Cobalt' },
  { hex: '#4285F4', name: 'Cornflower' },
  { hex: '#7986CB', name: 'Lavender' },
  { hex: '#3F51B5', name: 'Blueberry' },
  { hex: '#B39DDB', name: 'Wisteria' },
  { hex: '#9E69AF', name: 'Amethyst' },
  { hex: '#8E24AA', name: 'Grape' },
  { hex: '#795548', name: 'Radicchio' },
  { hex: '#616161', name: 'Graphite' },
  { hex: '#A79B8E', name: 'Birch' },
];

/** Swatches in the first row of the picker; the rest sit in the second. */
export const EVENT_COLORS_ROW1 = 13;

/** `#RGB` / `#RRGGBB` (any case) → `#RRGGBB`, else null. */
export function normHex(c: string | null | undefined): string | null {
  if (!c) return null;
  const m = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(c.trim());
  if (!m) return null;
  const d = m[1].length === 3 ? [...m[1]].map((x) => x + x).join('') : m[1];
  return `#${d.toUpperCase()}`;
}

/** Name of a palette colour (null for a colour outside the palette, e.g. a calendar's own). */
export function colorName(hex: string | null | undefined): string | null {
  const h = normHex(hex);
  return (h && EVENT_COLORS.find((c) => c.hex === h)?.name) || null;
}

/** WCAG relative luminance, 0 (black) … 1 (white). */
export function luminance(hex: string): number {
  const h = normHex(hex);
  if (!h) return 0;
  const ch = (i: number) => {
    const v = parseInt(h.slice(1 + i * 2, 3 + i * 2), 16) / 255;
    return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * ch(0) + 0.7152 * ch(1) + 0.0722 * ch(2);
}

/** Text / icon colour that reads on top of `hex`: white on deep colours, near-black on light ones. */
export function inkOn(hex: string | null | undefined): string {
  const h = normHex(hex);
  if (!h) return '#fff';
  return luminance(h) > 0.35 ? '#15130a' : '#fff';
}

/**
 * Inline `style` that exposes an event colour to a whole subtree (pop-up, notch, list row):
 * `--ev` the colour, `--ev-ink` text on top of it, `--ev-halo` a dark tint for the disc behind
 * an icon, `--ev-fg` a lightened tone that stays readable on the black notch.
 * Empty for no colour, so CSS falls back to the default blue.
 */
export function evVars(hex: string | null | undefined): string {
  const h = normHex(hex);
  if (!h) return '';
  return (
    `--ev:${h};--ev-ink:${inkOn(h)};` +
    `--ev-halo:color-mix(in srgb, ${h} 28%, #000);` +
    `--ev-fg:color-mix(in srgb, ${h} 58%, #fff)`
  );
}
