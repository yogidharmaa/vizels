// Attachment helpers: file-type badges, executable check, link detection.
import type { AttachKind, AttachmentDraft } from './types';

export interface Badge {
  tag: string;
  color: string;
}

const EXT_BADGES: [string[], Badge][] = [
  [['pdf'], { tag: 'PDF', color: '#DC2626' }],
  [['doc', 'docx', 'odt', 'rtf'], { tag: 'DOC', color: '#2563EB' }],
  [['xls', 'xlsx', 'csv', 'ods'], { tag: 'XLS', color: '#16A34A' }],
  [['ppt', 'pptx', 'odp', 'key'], { tag: 'PPT', color: '#EA580C' }],
  [['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'svg', 'heic'], { tag: 'IMG', color: '#9333EA' }],
  [['mp3', 'wav', 'flac', 'm4a', 'ogg', 'aac'], { tag: 'AUD', color: '#DB2777' }],
  [['mp4', 'mkv', 'mov', 'avi', 'webm'], { tag: 'VID', color: '#7C3AED' }],
  [['zip', 'rar', '7z', 'tar', 'gz'], { tag: 'ZIP', color: '#A16207' }],
  [['txt', 'md', 'log'], { tag: 'TXT', color: '#52525B' }],
  [['exe', 'msi', 'bat', 'cmd', 'ps1'], { tag: 'EXE', color: '#B91C1C' }],
  [['lnk', 'url'], { tag: 'LNK', color: '#0F766E' }],
];

/** Opening these runs code: the UI asks before opening (Rust enforces it too). */
const EXECUTABLE = new Set([
  'exe', 'bat', 'cmd', 'com', 'ps1', 'psm1', 'vbs', 'vbe', 'js', 'jse', 'wsf', 'wsh', 'msi',
  'msp', 'scr', 'pif', 'lnk', 'url', 'hta', 'cpl', 'jar', 'reg', 'msc', 'appref-ms',
]);

export function extOf(path: string): string {
  const name = path.split(/[\\/]/).pop() ?? path;
  const dot = name.lastIndexOf('.');
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : '';
}

export function isExecutable(path: string): boolean {
  return EXECUTABLE.has(extOf(path));
}

export function badgeOf(kind: AttachKind, target: string): Badge {
  if (kind === 'folder') return { tag: 'DIR', color: '#CA8A04' };
  if (kind === 'link') return { tag: 'URL', color: '#0284C7' };
  const ext = extOf(target);
  for (const [exts, b] of EXT_BADGES) if (exts.includes(ext)) return b;
  return { tag: (ext || 'FILE').slice(0, 4).toUpperCase(), color: '#3F3F46' };
}

const LINK_KINDS: [RegExp, string][] = [
  [/(^|\.)meet\.google\.com$/, 'Google Meet'],
  [/(^|\.)zoom\.us$|(^|\.)zoomgov\.com$/, 'Zoom'],
  [/(^|\.)teams\.(microsoft|live)\.com$/, 'Microsoft Teams'],
  [/(^|\.)webex\.com$/, 'Webex'],
  [/^docs\.google\.com$/, 'Google Docs'],
  [/^drive\.google\.com$/, 'Google Drive'],
  [/(^|\.)youtube\.com$|^youtu\.be$/, 'YouTube'],
  [/(^|\.)github\.com$/, 'GitHub'],
  [/(^|\.)figma\.com$/, 'Figma'],
  [/(^|\.)notion\.(so|site)$/, 'Notion'],
];

export function hostOf(url: string): string {
  const m = /^https?:\/\/([^/?#:@]+@)?([^/?#:]+)/i.exec(url.trim());
  return m ? m[2].toLowerCase().replace(/^www\./, '') : '';
}

/** "Google Meet", "Zoom"… or the host name. */
export function linkLabel(url: string): string {
  const host = hostOf(url);
  for (const [re, label] of LINK_KINDS) if (re.test(host)) return label;
  return host || url;
}

/** Accepts `meet.google.com/abc` too (adds https://). Returns null when it isn't a web link. */
export function normalizeUrl(input: string): string | null {
  let s = input.trim();
  if (!s || /\s/.test(s)) return null;
  if (!/^https?:\/\//i.test(s)) {
    if (!/^[a-z0-9-]+(\.[a-z0-9-]+)+(:\d+)?(\/.*)?$/i.test(s)) return null;
    s = `https://${s}`;
  }
  return hostOf(s) ? s : null;
}

/** `meet.google.com/abc-defg-hij` */
export function linkName(url: string): string {
  return url.replace(/^https?:\/\/(www\.)?/i, '').replace(/\/$/, '').slice(0, 80) || url;
}

/** `2,4 MB` · `186 KB` */
export function fmtSize(bytes: number | null | undefined, lang: 'id' | 'en'): string {
  if (bytes == null || !(bytes >= 0)) return '';
  const fmt = (v: number, d: number) => {
    const s = v.toFixed(d);
    return lang === 'id' ? s.replace('.', ',') : s;
  };
  if (bytes >= 1024 ** 3) return `${fmt(bytes / 1024 ** 3, 1)} GB`;
  if (bytes >= 1024 ** 2) return `${fmt(bytes / 1024 ** 2, 1)} MB`;
  if (bytes >= 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${bytes} B`;
}

/** Same attachment (path / URL), case-insensitive for Windows paths. */
export function sameTarget(a: AttachmentDraft, b: AttachmentDraft): boolean {
  return a.kind === b.kind && a.target.toLowerCase() === b.target.toLowerCase();
}
