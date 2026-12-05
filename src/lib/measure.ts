// Text measurement for content-sized notch states (toast, compact title…).

export const FONT_BODY_B = '600 13px "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif';
export const FONT_SMALL = '400 12px "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif';
export const FONT_COMPACT = '600 12.5px "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif';
export const FONT_MONO = '600 13px "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif';

let ctx: CanvasRenderingContext2D | null = null;

export function textWidth(text: string, font: string): number {
  if (typeof document === 'undefined') return text.length * 7;
  if (!ctx) ctx = document.createElement('canvas').getContext('2d');
  if (!ctx) return text.length * 7;
  ctx.font = font;
  return ctx.measureText(text).width;
}
