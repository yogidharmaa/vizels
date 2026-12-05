// Geometry for sparklines and the usage report (pure, testable).

export interface Pt {
  x: number;
  y: number;
}

const f = (n: number) => (Math.round(n * 100) / 100).toString();

/**
 * Monotone cubic (Fritsch–Carlson) curve through the points: smooth like the
 * notch, but never overshoots below the baseline or above a peak.
 */
export function smoothPath(pts: Pt[]): string {
  const n = pts.length;
  if (n === 0) return '';
  if (n === 1) return `M${f(pts[0].x)},${f(pts[0].y)}`;
  if (n === 2) return `M${f(pts[0].x)},${f(pts[0].y)}L${f(pts[1].x)},${f(pts[1].y)}`;

  const dx: number[] = [];
  const m: number[] = [];
  for (let i = 0; i < n - 1; i++) {
    dx[i] = pts[i + 1].x - pts[i].x || 1e-6;
    m[i] = (pts[i + 1].y - pts[i].y) / dx[i];
  }
  const t: number[] = new Array(n);
  t[0] = m[0];
  t[n - 1] = m[n - 2];
  for (let i = 1; i < n - 1; i++) t[i] = m[i - 1] * m[i] <= 0 ? 0 : (m[i - 1] + m[i]) / 2;
  for (let i = 0; i < n - 1; i++) {
    if (m[i] === 0) {
      t[i] = 0;
      t[i + 1] = 0;
      continue;
    }
    const a = t[i] / m[i];
    const b = t[i + 1] / m[i];
    const s = a * a + b * b;
    if (s > 9) {
      const k = 3 / Math.sqrt(s);
      t[i] = k * a * m[i];
      t[i + 1] = k * b * m[i];
    }
  }

  let d = `M${f(pts[0].x)},${f(pts[0].y)}`;
  for (let i = 0; i < n - 1; i++) {
    const h = dx[i] / 3;
    d +=
      `C${f(pts[i].x + h)},${f(pts[i].y + t[i] * h)} ` +
      `${f(pts[i + 1].x - h)},${f(pts[i + 1].y - t[i + 1] * h)} ` +
      `${f(pts[i + 1].x)},${f(pts[i + 1].y)}`;
  }
  return d;
}

/** Closed area under a smooth line, down to `baseY`. */
export function areaPath(pts: Pt[], baseY: number): string {
  if (pts.length < 2) return '';
  const first = pts[0];
  const last = pts[pts.length - 1];
  return `${smoothPath(pts)}L${f(last.x)},${f(baseY)}L${f(first.x)},${f(baseY)}Z`;
}

/** Points for a sparkline in a `w`×`h` box (peak never below 10 KB/s, like V.3). */
export function sparkPoints(values: number[], w: number, h: number, pad = 1.5): Pt[] {
  const n = values.length;
  if (n < 2) return [];
  const peak = Math.max(10240, ...values);
  return values.map((v, i) => ({
    x: (w * i) / (n - 1),
    y: h - pad - (Math.max(0, v) / peak) * (h - pad * 2),
  }));
}

/** Largest value of a report (never below 1 KB so an empty chart still has an axis). */
export function reportMax(buckets: { recv: number; sent: number }[]): number {
  const m = buckets.reduce((acc, b) => Math.max(acc, b.recv, b.sent), 0);
  return Math.max(m || 1048576, 1024);
}

/** Index of the bucket whose x is nearest to `x` (x positions evenly spread over [x0, x1]). */
export function nearestIndex(x: number, x0: number, x1: number, n: number): number {
  if (n <= 1) return 0;
  const step = (x1 - x0) / (n - 1);
  return Math.max(0, Math.min(n - 1, Math.round((x - x0) / step)));
}
