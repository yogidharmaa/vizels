// Helpers for the optional Home background theme (PNG / JPG / WebP / animated GIF).
// Crop & zoom stay non-destructive (CSS object-position + scale) so GIF animations keep playing.

import { clamp } from './format';

export const HOME_BG_MAX_BYTES = 10 * 1024 * 1024;
/** Natural aspect ratios of the Home notch (440 px wide). */
export const HEADER_ASPECT = 440 / 172;
export const FULL_ASPECT = 440 / 370;

export interface AutoContrast {
  /** Middle scrim darkness (0..1). */
  dim: number;
  /** Top scrim darkness behind the "Home" title and action buttons (0..1). */
  top: number;
  /** Frosted card background alpha in Full mode (0..1). */
  card: number;
  /** Short category for preview feedback. */
  tone: 'dark' | 'mid' | 'bright';
}

export function clampPan(v: number): number {
  if (!Number.isFinite(v)) return 50;
  return Math.round(clamp(v, 0, 100) * 2) / 2;
}

export function clampZoom(v: number): number {
  if (!Number.isFinite(v)) return 1;
  return Math.round(clamp(v, 1, 2.5) * 50) / 50;
}

/**
 * Computes overlay darkness automatically from perceived luminance (`0` = pitch black, `1` = white)
 * so the clock, date, pills, weather and cards stay readable over any photo or GIF.
 */
export function autoContrast(luma: number): AutoContrast {
  const l = Number.isFinite(luma) ? clamp(luma, 0, 1) : 0.45;
  // Slightly curved so bright pastel / white skies darken promptly without muting moody art.
  const k = Math.pow(l, 0.85);
  const dim = Math.round((0.2 + k * 0.46) * 100) / 100; // 0.20 .. 0.66
  const top = Math.round((0.36 + k * 0.38) * 100) / 100; // 0.36 .. 0.74
  const card = Math.round((0.58 + k * 0.24) * 100) / 100; // 0.58 .. 0.82
  const tone: AutoContrast['tone'] = l < 0.28 ? 'dark' : l > 0.6 ? 'bright' : 'mid';
  return { dim, top, card, tone };
}

/**
 * Visible source rectangle `(sx, sy, sw, sh)` in natural image pixels for
 * `object-fit: cover; object-position: xPct% yPct%; transform: scale(zoom); transform-origin: xPct% yPct%`.
 */
export function visibleCropRect(
  imgW: number,
  imgH: number,
  boxW: number,
  boxH: number,
  xPct: number,
  yPct: number,
  zoom: number,
): { sx: number; sy: number; sw: number; sh: number } {
  if (imgW <= 0 || imgH <= 0 || boxW <= 0 || boxH <= 0) {
    return { sx: 0, sy: 0, sw: Math.max(1, imgW), sh: Math.max(1, imgH) };
  }
  const z = clampZoom(zoom);
  const fx = clampPan(xPct) / 100;
  const fy = clampPan(yPct) / 100;
  const cover = Math.max(boxW / imgW, boxH / imgH);
  const rw = imgW * cover;
  const rh = imgH * cover;
  const ox = (boxW - rw) * fx;
  const oy = (boxH - rh) * fy;
  const bx0 = boxW * fx * (1 - 1 / z);
  const by0 = boxH * fy * (1 - 1 / z);
  const sw = Math.min(imgW, boxW / (cover * z));
  const sh = Math.min(imgH, boxH / (cover * z));
  const sx = clamp((bx0 - ox) / cover, 0, Math.max(0, imgW - sw));
  const sy = clamp((by0 - oy) / cover, 0, Math.max(0, imgH - sh));
  return { sx, sy, sw, sh };
}

/**
 * Translates a pointer drag `(dx, dy)` in px inside the preview box into updated `0..100%`
 * `object-position` coordinates without ever exposing empty margins.
 */
export function dragToPan(
  startX: number,
  startY: number,
  dx: number,
  dy: number,
  boxW: number,
  boxH: number,
  imgW: number,
  imgH: number,
  zoom: number,
): { x: number; y: number } {
  if (boxW <= 0 || boxH <= 0 || imgW <= 0 || imgH <= 0) {
    return { x: clampPan(startX), y: clampPan(startY) };
  }
  const z = clampZoom(zoom);
  const cover = Math.max(boxW / imgW, boxH / imgH);
  const travelX = imgW * cover * z - boxW;
  const travelY = imgH * cover * z - boxH;
  const nextX = travelX > 1 ? clampPan(startX - (dx / travelX) * 100) : clampPan(startX);
  const nextY = travelY > 1 ? clampPan(startY - (dy / travelY) * 100) : clampPan(startY);
  return { x: nextX, y: nextY };
}

let sampleCanvas: HTMLCanvasElement | null = null;

/** Samples perceived relative luminance (`0..1`) over the visible cropped region (frame 1 for GIFs). */
export function sampleImageLuma(
  img: HTMLImageElement,
  xPct = 50,
  yPct = 50,
  zoom = 1,
  aspect = HEADER_ASPECT,
): number {
  if (typeof document === 'undefined' || !img.naturalWidth || !img.naturalHeight) return 0.45;
  try {
    const W = 24;
    const H = 16;
    if (!sampleCanvas) {
      sampleCanvas = document.createElement('canvas');
      sampleCanvas.width = W;
      sampleCanvas.height = H;
    }
    const ctx = sampleCanvas.getContext('2d', { willReadFrequently: true });
    if (!ctx) return 0.45;
    const { sx, sy, sw, sh } = visibleCropRect(
      img.naturalWidth,
      img.naturalHeight,
      aspect,
      1,
      xPct,
      yPct,
      zoom,
    );
    ctx.clearRect(0, 0, W, H);
    // Paint black underneath so transparent PNGs / stickers count as dark, not washed out.
    ctx.fillStyle = '#000';
    ctx.fillRect(0, 0, W, H);
    ctx.drawImage(img, sx, sy, sw, sh, 0, 0, W, H);
    const data = ctx.getImageData(0, 0, W, H).data;
    let sum = 0;
    let maxBand = 0;
    const n = W * H;
    for (let i = 0; i < data.length; i += 4) {
      const y = (0.2126 * data[i] + 0.7152 * data[i + 1] + 0.0722 * data[i + 2]) / 255;
      sum += y;
      if (y > maxBand) maxBand = y;
    }
    // Blend average with bright highlights slightly so high-contrast images keep crisp text.
    const avg = sum / n;
    return clamp(avg * 0.8 + maxBand * 0.2, 0, 1);
  } catch {
    return 0.45;
  }
}

/** Captures a static first-frame PNG data URL (used when `reduceMotion` is on with an animated GIF). */
export function freezeFirstFrame(img: HTMLImageElement): string | null {
  if (typeof document === 'undefined' || !img.naturalWidth || !img.naturalHeight) return null;
  try {
    const scale = Math.min(1, 880 / Math.max(img.naturalWidth, img.naturalHeight));
    const c = document.createElement('canvas');
    c.width = Math.max(1, Math.round(img.naturalWidth * scale));
    c.height = Math.max(1, Math.round(img.naturalHeight * scale));
    const ctx = c.getContext('2d');
    if (!ctx) return null;
    ctx.drawImage(img, 0, 0, c.width, c.height);
    return c.toDataURL('image/png');
  } catch {
    return null;
  }
}

export function fmtBgSize(bytes: number): string {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
