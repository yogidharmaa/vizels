// LRC parsing for the optional synced lyrics ("[01:23.45] line").

export interface LrcLine {
  /** Start time in ms. */
  t: number;
  /** Line text; empty = instrumental gap (shown as "♪ · · ·"). */
  text: string;
}

const TAG = /\[(\d{1,3}):(\d{1,2})(?:[.:](\d{1,3}))?\]/g;

/** Parses LRC text into time-sorted lines (supports several tags per line and `[offset:±ms]`). */
export function parseLrc(text: string | null | undefined): LrcLine[] {
  if (!text) return [];
  let offset = 0;
  const out: LrcLine[] = [];
  for (const raw of text.split(/\r?\n/)) {
    const off = /^\[offset:\s*([+-]?\d+)\s*\]/i.exec(raw.trim());
    if (off) {
      offset = Number(off[1]) || 0;
      continue;
    }
    TAG.lastIndex = 0;
    const times: number[] = [];
    let m: RegExpExecArray | null;
    let end = 0;
    while ((m = TAG.exec(raw))) {
      if (m.index !== end && raw.slice(end, m.index).trim()) break;
      const frac = m[3] ? Number(m[3].padEnd(3, '0').slice(0, 3)) : 0;
      times.push(Number(m[1]) * 60_000 + Number(m[2]) * 1000 + frac);
      end = m.index + m[0].length;
    }
    if (!times.length) continue;
    // Enhanced LRC word timings (<00:12.34>) are dropped.
    const line = raw.slice(end).replace(/<\d{1,3}:\d{1,2}(?:[.:]\d{1,3})?>/g, '').trim();
    for (const t of times) out.push({ t: Math.max(0, t - offset), text: line });
  }
  out.sort((a, b) => a.t - b.t);
  return out;
}

/** Index of the line playing at `posMs` (-1 before the first one). */
export function lineAt(lines: LrcLine[], posMs: number): number {
  let lo = 0;
  let hi = lines.length - 1;
  let ans = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (lines[mid].t <= posMs) {
      ans = mid;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  return ans;
}
