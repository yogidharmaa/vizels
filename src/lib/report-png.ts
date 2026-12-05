// "Export" of the usage report: a crisp 1920×1080 PNG drawn on a canvas
// (port of V.3 `_export_image`, same layout at 2× supersampling).
import type { Lang, UsageReport } from './types';
import { fmtAxis, fmtTotal } from './format';
import { bucketLabel, reportSubtitle, translate } from './i18n';
import { reportMax, smoothPath, type Pt } from './chart';

const FAMILY = '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif';
const font = (px: number, weight = 400, italic = false) =>
  `${italic ? 'italic ' : ''}${weight} ${px}px ${FAMILY}`;

function rrect(ctx: CanvasRenderingContext2D, x0: number, y0: number, x1: number, y1: number, r: number) {
  const w = x1 - x0;
  const h = y1 - y0;
  const rr = Math.min(r, w / 2, h / 2);
  ctx.beginPath();
  ctx.moveTo(x0 + rr, y0);
  ctx.arcTo(x1, y0, x1, y1, rr);
  ctx.arcTo(x1, y1, x0, y1, rr);
  ctx.arcTo(x0, y1, x0, y0, rr);
  ctx.arcTo(x0, y0, x1, y0, rr);
  ctx.closePath();
}

export function renderReportPng(rep: UsageReport, lang: Lang): string {
  const SS = 2;
  const W = 960;
  const H = 540;
  const canvas = document.createElement('canvas');
  canvas.width = W * SS;
  canvas.height = H * SS;
  const ctx = canvas.getContext('2d');
  if (!ctx) throw new Error('canvas unavailable');
  ctx.scale(SS, SS);
  ctx.textBaseline = 'top';
  const t = (k: Parameters<typeof translate>[1], p?: Record<string, string | number>) => translate(lang, k, p);

  ctx.fillStyle = '#0a0a0c';
  ctx.fillRect(0, 0, W, H);

  // Notch card
  rrect(ctx, 24, 24, W - 24, H - 24, 44);
  ctx.fillStyle = '#000000';
  ctx.fill();
  ctx.lineWidth = 1.5;
  ctx.strokeStyle = '#26262b';
  ctx.stroke();

  // Top pill badge
  const badge = t('report.badge');
  ctx.font = font(12, 700);
  const bw = ctx.measureText(badge).width + 36;
  const bx = (W - bw) / 2;
  rrect(ctx, bx, 40, bx + bw, 66, 13);
  ctx.fillStyle = '#101012';
  ctx.fill();
  ctx.lineWidth = 1;
  ctx.strokeStyle = '#1f1f24';
  ctx.stroke();
  ctx.beginPath();
  ctx.arc(bx + 15, 53, 3, 0, Math.PI * 2);
  ctx.fillStyle = '#2dd4bf';
  ctx.fill();
  ctx.fillStyle = '#a1a1aa';
  ctx.fillText(badge, bx + 24, 46);

  // Title + subtitle
  ctx.textAlign = 'center';
  ctx.font = font(24, 700);
  ctx.fillStyle = '#f4f4f5';
  ctx.fillText(t('report.title'), W / 2, 80);
  ctx.font = font(14);
  ctx.fillStyle = '#71717a';
  ctx.fillText(reportSubtitle(lang, rep.mode, rep.today), W / 2, 114);

  // Chart card
  rrect(ctx, 56, 146, 684, 456, 26);
  ctx.fillStyle = '#101012';
  ctx.fill();
  ctx.strokeStyle = '#1f1f24';
  ctx.lineWidth = 1;
  ctx.stroke();

  const pl = 120;
  const pr = 660;
  const pt = 176;
  const pb = 412;
  const plotW = pr - pl;
  const plotH = pb - pt;
  const maxVal = reportMax(rep.buckets);

  ctx.textAlign = 'right';
  ctx.textBaseline = 'middle';
  ctx.font = font(12, 600);
  for (const frac of [0, 0.5, 1]) {
    const gy = Math.round(pb - plotH * frac) + 0.5;
    ctx.beginPath();
    ctx.setLineDash(frac === 0 ? [] : [3, 4]);
    ctx.moveTo(pl, gy);
    ctx.lineTo(pr, gy);
    ctx.strokeStyle = frac === 0 ? '#2a2a30' : '#1c1c21';
    ctx.stroke();
    ctx.fillStyle = '#71717a';
    ctx.fillText(fmtAxis(maxVal * frac), pl - 12, gy);
  }
  ctx.setLineDash([]);

  const n = rep.buckets.length;
  const step = plotW / Math.max(n - 1, 1);
  const down: Pt[] = [];
  const up: Pt[] = [];
  ctx.textAlign = 'center';
  ctx.textBaseline = 'top';
  ctx.font = font(12);
  rep.buckets.forEach((b, i) => {
    const x = pl + i * step;
    down.push({ x, y: pb - (b.recv / maxVal) * plotH });
    up.push({ x, y: pb - (b.sent / maxVal) * plotH });
    ctx.fillStyle = b.current ? '#f4f4f5' : '#71717a';
    ctx.font = font(12, b.current ? 700 : 400);
    ctx.fillText(bucketLabel(lang, rep.mode, b.key, b.current), x, pb + 12);
  });

  for (const [pts, col] of [
    [up, '#c084fc'],
    [down, '#2dd4bf'],
  ] as const) {
    if (pts.length >= 2) {
      ctx.lineWidth = 3;
      ctx.lineJoin = 'round';
      ctx.lineCap = 'round';
      ctx.strokeStyle = col;
      ctx.stroke(new Path2D(smoothPath(pts)));
    }
    for (const p of pts) {
      ctx.beginPath();
      ctx.arc(p.x, p.y, 4.5, 0, Math.PI * 2);
      ctx.fillStyle = col;
      ctx.fill();
      ctx.lineWidth = 1.5;
      ctx.strokeStyle = '#000000';
      ctx.stroke();
    }
  }

  // KPI column
  ctx.textAlign = 'left';
  const kx = 718;
  const rows: [string, string, number, number][] = [
    [t('report.download'), '#2dd4bf', rep.recv, 170],
    [t('report.upload'), '#c084fc', rep.sent, 262],
    [t('report.total'), '#a1a1aa', rep.recv + rep.sent, 354],
  ];
  for (const [label, col, val, yy] of rows) {
    ctx.beginPath();
    ctx.arc(kx + 4.5, yy + 9.5, 4.5, 0, Math.PI * 2);
    ctx.fillStyle = col;
    ctx.fill();
    ctx.font = font(15, 700);
    ctx.fillText(label, kx + 16, yy);
    ctx.font = font(32, 700);
    ctx.fillStyle = '#f4f4f5';
    ctx.fillText(fmtTotal(val), kx, yy + 24);
  }

  // Footer
  ctx.font = font(13, 700);
  ctx.fillStyle = '#a1a1aa';
  ctx.fillText(
    `${t('report.days7')}: ${fmtTotal(rep.sum7)}    •    ${t('report.month')}: ${fmtTotal(rep.month)}`,
    60,
    478,
  );
  ctx.textAlign = 'right';
  ctx.font = font(12, 400, true);
  ctx.fillStyle = '#71717a';
  ctx.fillText(`${t('report.exportWm')}  •  ${rep.today}`, W - 60, 479);

  return canvas.toDataURL('image/png');
}
