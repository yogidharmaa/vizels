// GPU-friendly (opacity / transform / filter) transitions for notch content.
import { cubicOut } from 'svelte/easing';
import type { TransitionConfig } from 'svelte/transition';

const calm = () => typeof document !== 'undefined' && document.documentElement.classList.contains('calm');

/** New content fades in once the notch has (mostly) reached its new shape. */
export function contentIn(_node: Element, { delay = 120, duration = 240 } = {}): TransitionConfig {
  if (calm()) return { duration: 120, css: (t) => `opacity:${t}` };
  return {
    delay,
    duration,
    easing: cubicOut,
    css: (t) => `opacity:${t};transform:scale(${0.965 + 0.035 * t});filter:blur(${((1 - t) * 6).toFixed(2)}px)`,
  };
}

/** Old content gets out of the way quickly. */
export function contentOut(_node: Element, { duration = 90 } = {}): TransitionConfig {
  return {
    duration,
    css: (t) => `opacity:${t};transform:scale(${0.985 + 0.015 * t})`,
  };
}

/** Black backdrop of a card laid over live content: covers the page at once while the notch reshapes… */
export function veilIn(_node: Element, { duration = 90 } = {}): TransitionConfig {
  return { duration, css: (t) => `opacity:${t}` };
}

/** …and stays until the notch is almost back to size, then lets the page show through. */
export function veilOut(_node: Element, { delay = 140, duration = 160 } = {}): TransitionConfig {
  if (calm()) return { duration: 100, css: (t) => `opacity:${t}` };
  return { delay, duration, css: (t) => `opacity:${t}` };
}

/**
 * A cleared notification: it slides off to the right (speeding up, fading), then the gap it leaves
 * closes so the rows below glide up. `delay` staggers "Clear all" from the top row down.
 */
export function noticeOut(node: Element, { delay = 0, duration = 380, gap = 5 } = {}): TransitionConfig {
  if (calm()) return { delay, duration: 140, css: (t) => `opacity:${t}` };
  const h = node.getBoundingClientRect().height;
  const SLIDE = 0.62; // share of the time spent sliding; the rest closes the gap
  return {
    delay,
    duration,
    css: (t) => {
      const p = 1 - t; // 0 → 1 over the whole outro
      const s = Math.min(1, p / SLIDE);
      const slide = s * s; // eases in: starts gently, leaves fast
      const c = p <= SLIDE ? 1 : Math.max(0, 1 - (p - SLIDE) / (1 - SLIDE)); // 1 → 0 while closing
      const ease = c * c * (3 - 2 * c);
      return (
        `transform:translateX(${(slide * 112).toFixed(2)}%);opacity:${(1 - slide * slide).toFixed(3)};` +
        `height:${(h * ease).toFixed(2)}px;margin-bottom:${(-gap * (1 - ease)).toFixed(2)}px;overflow:hidden;`
      );
    },
  };
}

/**
 * Resting-notch widget swap: the old one fades out upward, the next rises in from below
 * (blur at the edges), like a slot machine reel.
 */
export function slotIn(_node: Element, { duration = 420, delay = 170 } = {}): TransitionConfig {
  if (calm()) return { duration: 140, css: (t) => `opacity:${t}` };
  return {
    delay,
    duration,
    easing: cubicOut,
    css: (t) => `opacity:${t};transform:translateY(${((1 - t) * 11).toFixed(2)}px);filter:blur(${((1 - t) * 3).toFixed(2)}px)`,
  };
}

export function slotOut(_node: Element, { duration = 240 } = {}): TransitionConfig {
  if (calm()) return { duration: 100, css: (t) => `opacity:${t}` };
  return {
    duration,
    css: (t) => `opacity:${t};transform:translateY(${((t - 1) * 11).toFixed(2)}px);filter:blur(${((1 - t) * 3).toFixed(2)}px)`,
  };
}

/** Dot scroll: the next page slides in from the side it comes from. */
export function pageIn(node: Element, { dir = 1, duration = 300 } = {}): TransitionConfig {
  // The page entering always holds the height (never left out of the flow).
  if (node instanceof HTMLElement) node.style.position = '';
  if (calm()) return { duration: 140, css: (t) => `opacity:${t}` };
  return {
    duration,
    easing: cubicOut,
    css: (t) => `opacity:${t};transform:translateX(${((1 - t) * 34 * dir).toFixed(2)}px)`,
  };
}

export function pageOut(node: Element, { dir = 1, duration = 200 } = {}): TransitionConfig {
  // Out of the flow right away: the incoming page decides the height.
  if (node instanceof HTMLElement) {
    node.style.position = 'absolute';
    node.style.left = '0';
    node.style.right = '0';
    node.style.top = '0';
  }
  if (calm()) return { duration: 100, css: (t) => `opacity:${t}` };
  return {
    duration,
    easing: cubicOut,
    css: (t) => `opacity:${t};transform:translateX(${((1 - t) * -34 * dir).toFixed(2)}px)`,
  };
}

/** A new lyric line rises into place. */
export function lineIn(_node: Element, { duration = 260 } = {}): TransitionConfig {
  return {
    duration,
    easing: cubicOut,
    css: (t) => `opacity:${t};transform:translateY(${((1 - t) * 8).toFixed(2)}px)`,
  };
}

/** Song change: the new title / cover rises in from below… */
export function trackIn(_node: Element, { duration = 320 } = {}): TransitionConfig {
  if (calm()) return { duration: 120, css: (t) => `opacity:${t}` };
  return {
    duration,
    easing: cubicOut,
    css: (t) => `opacity:${t};transform:translateY(${((1 - t) * 14).toFixed(2)}px)`,
  };
}

/** …while the previous one slides up and out. */
export function trackOut(_node: Element, { duration = 240 } = {}): TransitionConfig {
  if (calm()) return { duration: 80, css: (t) => `opacity:${t}` };
  return {
    duration,
    easing: cubicOut,
    css: (t) => `opacity:${t};transform:translateY(${((t - 1) * 14).toFixed(2)}px)`,
  };
}
