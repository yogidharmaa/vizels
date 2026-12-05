// Wheel / touchpad paging: one gesture = one page, but every new gesture
// counts, even one that starts while the last one's inertia is still running.
//
// A burst is a run of wheel events without a 140 ms pause. Inside a burst:
// - its axis is fixed by the first clear event (tail noise on the other axis
//   cannot look like a reversal);
// - a vertical burst that starts over a list which can still scroll that way
//   belongs to the list (it scrolls, no page turn); at the list's end it pages;
// - after a turn the rest of the burst (touchpad inertia, a fast mouse spin)
//   is ignored, unless
//     · the direction reverses (always a new intent), or
//     · the speed rises again after it had started to fade (a new touchpad
//       swipe that began on top of the inertia), or
//     · the wheel keeps going steadily (another page every `repeatMs`).
// Mouse wheels send whole notches (≥ 50 px, or lines): their uneven bursts
// never count as a "new swipe", so a fast spin cannot skip pages.

export interface WheelInput {
  dx: number;
  dy: number;
  /** WheelEvent.deltaMode: 0 pixels, 1 lines, 2 pages. */
  mode: number;
  /** Timestamp in ms. */
  t: number;
  shift: boolean;
}

export interface WheelOutcome {
  /** The event belongs to paging (call preventDefault). */
  consume: boolean;
  /** -1 previous page, 1 next page, 0 nothing. */
  turn: -1 | 0 | 1;
}

export interface WheelOptions {
  /** Distance (px) of one gesture before the page turns. */
  threshold: number;
  /** A pause this long ends the burst. */
  restMs: number;
  /** Steady mouse spin: another page after this long. */
  repeatMs: number;
  /** Speed (px per event) that counts as a steady mouse spin. */
  steadyMag: number;
  /** Shortest time between two page turns (lets the slide animation start). */
  minGapMs: number;
}

const DEFAULTS: WheelOptions = { threshold: 24, restMs: 140, repeatMs: 450, steadyMag: 50, minGapMs: 140 };
const LINE_PX = 33;
const PAGE_PX = 400;

type Sign = -1 | 1;

export class WheelPager {
  private readonly o: WheelOptions;
  private lastT = -Infinity;
  private axis: 'x' | 'y' | null = null;
  private owner: 'page' | 'list' | null = null;
  /** The burst comes from a notched mouse wheel. */
  private notched = false;
  private ownerDir: Sign = 1;
  private acc = 0;
  /** Direction of the last turn while its burst lasts (0 = free). */
  private locked: -1 | 0 | 1 = 0;
  private lockedAt = 0;
  private lastTurn = -Infinity;
  private peak = 0;
  private trough = Infinity;

  constructor(options: Partial<WheelOptions> = {}) {
    this.o = { ...DEFAULTS, ...options };
  }

  /** Ends the current burst (e.g. when the page view closes). */
  reset() {
    this.lastT = -Infinity;
    this.axis = null;
    this.owner = null;
    this.acc = 0;
    this.locked = 0;
    this.peak = 0;
    this.trough = Infinity;
  }

  /**
   * Feeds one wheel event. `listCanScroll(dir)` tells whether a list under the
   * pointer can still scroll vertically that way (1 = down, -1 = up).
   */
  feed(e: WheelInput, listCanScroll: (dir: Sign) => boolean): WheelOutcome {
    const scale = e.mode === 1 ? LINE_PX : e.mode === 2 ? PAGE_PX : 1;
    let dx = e.dx * scale;
    let dy = e.dy * scale;
    if (e.shift && dx === 0) {
      // Shift + wheel = sideways.
      dx = dy;
      dy = 0;
    }
    if (e.t - this.lastT > this.o.restMs) this.reset();
    this.lastT = e.t;

    if (!this.axis) {
      if (Math.max(Math.abs(dx), Math.abs(dy)) < 2) return { consume: this.owner !== 'list', turn: 0 };
      this.axis = Math.abs(dx) > Math.abs(dy) ? 'x' : 'y';
      // Touchpad swipes start small; a wheel notch arrives whole (≥ 50 px).
      this.notched = e.mode === 1 || (dx === 0 && Math.abs(dy) >= 50);
    }
    const delta = this.axis === 'x' ? dx : dy;
    const mag = Math.abs(delta);
    if (mag === 0) return { consume: this.owner !== 'list', turn: 0 };
    const dir: Sign = delta > 0 ? 1 : -1;

    // Whose burst is it?
    if (this.owner === null || (this.owner === 'list' && dir !== this.ownerDir)) {
      this.owner = this.axis === 'y' && listCanScroll(dir) ? 'list' : 'page';
      this.ownerDir = dir;
    }
    if (this.owner === 'list') return { consume: false, turn: 0 };

    if (this.locked !== 0) {
      const since = e.t - this.lockedAt;
      const reversed = dir !== this.locked && mag >= 4;
      const faded = this.trough < this.peak * 0.8;
      const rising = !this.notched && faded && since > 60 && mag > this.trough * 1.6 + 6;
      const steady = since > this.o.repeatMs && mag >= this.o.steadyMag && (this.notched || !faded);
      if (!reversed && !rising && !steady) {
        // Track the burst: its peak, then the lowest speed after that peak.
        if (!faded && mag >= this.peak) {
          this.peak = mag;
          this.trough = Infinity;
        } else if (mag < this.trough) this.trough = mag;
        return { consume: true, turn: 0 };
      }
      this.locked = 0;
      this.acc = 0;
    }

    if (this.acc !== 0 && Math.sign(this.acc) !== dir) this.acc = 0;
    this.acc += delta;
    if (Math.abs(this.acc) < this.o.threshold) return { consume: true, turn: 0 };
    if (e.t - this.lastTurn < this.o.minGapMs) return { consume: true, turn: 0 };
    this.lastTurn = e.t;
    this.acc = 0;
    this.locked = dir;
    this.lockedAt = e.t;
    this.peak = mag;
    this.trough = Infinity;
    return { consume: true, turn: dir };
  }
}
