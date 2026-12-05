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
