// Notch geometry (logical px). The window itself is 540×480 and transparent.
// Minimal by design: these are upper bounds, content decides the height.
import type { Size, ViewName } from './types';
import { clamp } from './format';

/** Gap above a floating pill (the notch shape sits on the screen edge). */
export const PILL_GAP = 10;
/** Tallest the notch gets; longer content scrolls inside. */
export const MAX_H = 420;
/** The reminder form may use almost the whole window (480) so pickers fit without scrolling. */
export const MAX_H_FORM = 470;

/** Height cap of a measured view. */
export function maxHeight(v: ViewName): number {
  return v === 'form' ? MAX_H_FORM : MAX_H;
}

export const COMPACT_H = 28;
export const COMPACT_H_SLIM = 24;
export const COMPACT_MIN = 120;
export const COMPACT_MAX = 300;
/** Wider cap for the idle resting notch (clock + date + upcoming agenda + event counter). */
export const COMPACT_IDLE_MAX = 430;
/** Extra width cap while synced lyrics are shown in the resting notch (fits inside the 540 px window). */
export const COMPACT_LYRIC_MAX = 488;
/** Hard visual cap inside the 540 px transparent window so 8 px shoulders never clip during spring overshoot. */
export const NOTCH_MAX_W = 518;
/** Small visible indicator pill used while a fullscreen app is active (`fullscreenMode = 'indicator'`). */
export const TUCKED: Size = { w: 76, h: 8, r: 4 };
/** Minimized top-center pill while dodging a maximized browser's tab strip (click to open). */
export const BROWSER_MIN: Size = { w: 78, h: 9, r: 5 };

/** Starting sizes; views marked `measured` take their height from the content. */
export const VIEW_SIZES: Record<ViewName, Size> = {
  splash: { w: 296, h: 56, r: 28 },
  welcome: { w: 420, h: 250, r: 26 },
  compact: { w: 200, h: COMPACT_H, r: 14 },
  expanded: { w: 440, h: 236, r: 28 },
  full: { w: 440, h: 396, r: 28 },
  settings: { w: 440, h: 400, r: 26 },
  form: { w: 500, h: 300, r: 26 },
  drop: { w: 420, h: 112, r: 26 },
  toast: { w: 300, h: 50, r: 25 },
  confirm: { w: 360, h: 176, r: 26 },
  alert: { w: 420, h: 132, r: 26 },
  exit: { w: 14, h: 14, r: 7 },
};

/** Views whose height follows their content (measured in the DOM). */
export const MEASURED: ViewName[] = ['welcome', 'expanded', 'settings', 'form', 'confirm', 'alert'];

/** Content-sized width, clamped. */
export function fitWidth(content: number, lo: number, hi: number): number {
  return Math.round(clamp(content, lo, hi));
}

// Spring tuning: slightly under-damped so the notch "breathes".
export const SPRING_W = { stiffness: 0.12, damping: 0.5 };
export const SPRING_H = { stiffness: 0.14, damping: 0.56 };
export const SPRING_R = { stiffness: 0.15, damping: 0.75 };
// Reduced motion: critically damped, no overshoot.
export const SPRING_CALM = { stiffness: 0.2, damping: 0.9 };
