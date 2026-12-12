// Central reactive store. Mirrors the Rust backend (events + snapshots) and
// runs the notch's view state machine:
//   compact ⇄ expanded (dot-scroll pages; hover = peek, click = pin) → full / settings,
//   reminder form (+ drag & drop onto the notch), transient toast / alert with
//   return view, confirm, welcome, splash, exit.
import { untrack } from 'svelte';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { api, on, type MediaAction } from './ipc';
import type {
  Activity,
  AmbientId,
  Anchor,
  Attachment,
  AttachmentDraft,
  FullscreenMode,
  GoogleData,
  HomeBgPayload,
  HomeBgScope,
  IcalData,
  IcalFeed,
  TaskItem,
  GoogleStatus,
  Lang,
  LyricsData,
  MediaArt,
  MediaData,
  NotchInfo,
  PageId,
  Reminder,
  Repeat,
  ReplyResult,
  ReportMode,
  Settings,
  Shape,
  Size,
  SpeedTick,
  SysNotifSnapshot,
  TimerMode,
  TimerView,
  UpdateInfo,
  UpdateStatus,
  UsageReport,
  ViewName,
} from './types';
import {
  fmtCountdown,
  fmtDue,
  fmtDateTiny,
  fmtWhen,
  googleErrorText,
  translate,
  type I18nKey,
  type Params,
} from './i18n';
import { Peeker, alertDurationMs, alive, byPriority, isCountdown, pageOf, pickPrimary, popupKeyOf } from './activity';
import {
  BROWSER_MIN,
  COMPACT_H,
  COMPACT_H_SLIM,
  COMPACT_IDLE_MAX,
  COMPACT_LYRIC_MAX,
  COMPACT_MAX,
  COMPACT_MIN,
  MEASURED,
  TUCKED,
  VIEW_SIZES,
  fitWidth,
  maxHeight,
} from './sizes';
import { FONT_BODY_B, FONT_COMPACT, FONT_MONO, FONT_SMALL, textWidth } from './measure';
import { ambientAt } from './ambient';
import { AGENDA_ROTATE_MS, dayUpcoming, eventEnd, mergeEvents, rotateIndex } from './agenda';
import { clamp, fmtClock, fmtSpeed, fmtTimer, fmtTotal, speedParts } from './format';
import { normHex } from './evcolor';
import { invalidLeads, maxLeadFor, normalizeLeads } from './remind';
import { parseQuickAdd } from './quickadd';
import { renderReportPng } from './report-png';
import { lineAt, parseLrc, type LrcLine } from './lyrics';
import { isExecutable, sameTarget } from './attach';
import { fetchWeather, forgetAutoPlace, geocode, locateAuto, weatherLabel, type WeatherNow } from './weather';

export const DEFAULT_SETTINGS: Settings = {
  language: 'id',
  splashEnabled: true,
  launchAtLogin: false,
  onboarded: false,
  shortcutQuick: 'Ctrl+Alt+R',
  position: 'top',
  slim: false,
  hoverExpand: true,
  tuck: true,
  fullscreenMode: 'indicator',
  edgeGlow: true,
  updateAuto: true,
  weatherEnabled: true,
  weatherAuto: true,
  weatherCity: '',
  faceLeft: 'clockDate',
  faceRight: 'next',
  pages: ['home', 'notifications', 'reminders', 'calendar', 'media', 'timer', 'speed'],
  reduceMotion: false,
  homeBgScope: 'header',
  homeBgX: 50,
  homeBgY: 50,
  homeBgZoom: 1,
  alertPulse: true,
  alertPopup: true,
  downWarnVal: 5,
  downWarnUnit: 'MB/s',
  upWarnVal: 2,
  upWarnUnit: 'MB/s',
  reminderWindowsNotify: true,
  reminderLeads: [],
  reminderLeadPopup: true,
  snoozeMinutes: 10,
  pomodoroFocus: 25,
  pomodoroBreak: 5,
  pomodoroLongBreak: 15,
  pomodoroRounds: 4,
  googleClientId: '',
  googleClientSecret: '',
  calendarEnabled: true,
  tasksEnabled: true,
  calendarLeadMinutes: 10,
  calendarIds: [],
  followGoogleReminders: true,
  showPastEvents: false,
  showHolidays: true,
  joinButton: true,
  joinLeadMinutes: 5,
  mediaEnabled: true,
  lyricsEnabled: false,
  lyricsConsent: false,
  lyricsSource: 'both',
  lyricsInNotch: true,
  lyricsFolder: '',
  lyricsOffsetMs: 0,
  mediaRotate: true,
  mediaRotateSec: 30,
  mediaRotateHoldSec: 6,
  mediaRotateItems: ['song', 'clock', 'agenda', 'weather'],
  sysNotifEnabled: true,
  sysNotifPopup: true,
  sysNotifAllPopup: false,
  sysNotifApps: [],
};

const EMPTY_TICK: SpeedTick = {
  down: 0,
  up: 0,
  sessionRecv: 0,
  sessionSent: 0,
  todayRecv: 0,
  todaySent: 0,
  downHigh: false,
  upHigh: false,
};

const EMPTY_TIMER: TimerView = {
  mode: 'timer',
  phase: 'timer',
  active: false,
  running: false,
  endsAt: null,
  remainingMs: 0,
  durationMs: 0,
  round: 0,
  rounds: 4,
};

const HIST = 40;
const SPLASH_MS = 2600;
/** Views a transient (toast / alert / confirm) returns to. */
const RETURNABLE: ViewName[] = ['compact', 'expanded', 'full', 'settings', 'form'];
/** Popups wait while the user is typing, deciding or the app is starting / quitting. */
const HOLD_POPUPS: ViewName[] = ['splash', 'welcome', 'form', 'drop', 'confirm', 'exit'];
/** One line in the notification history on Home. */
export interface NoticeItem {
  id: string;
  /** Popup key: the same alert is logged once. */
  key: string;
  source: Activity['source'];
  title: string;
  at: number;
  /** Meeting / event link (calendar), opened on click. */
  link: string | null;
  page: PageId;
  /** The event's colour (calendar notices); entries logged by older versions have none. */
  color?: string | null;
}

const NOTICE_MAX = 30;
const NOTICE_STORE = 'vizels.notices';

function loadNotices(): NoticeItem[] {
  try {
    const raw = localStorage.getItem(NOTICE_STORE);
    const list = raw ? (JSON.parse(raw) as NoticeItem[]) : [];
    // Speed warnings are notch pop-ups only; older versions also logged them here.
    return Array.isArray(list) ? list.filter((n) => n.source !== 'speed').slice(0, NOTICE_MAX) : [];
  } catch {
    return [];
  }
}

function saveNotices(list: NoticeItem[]) {
  try {
    localStorage.setItem(NOTICE_STORE, JSON.stringify(list));
  } catch {
    /* storage unavailable: history lives for this session only */
  }
}

const str = (v: unknown): string | null => (typeof v === 'string' && v ? v : null);

/** Delay before an open notch folds away once the cursor has left it. */
const LEAVE_MS = 450;

export type ToastKind = 'success' | 'info' | 'warning';

export interface ToastData {
  title: string;
  sub: string;
  kind: ToastKind;
  /** Hovering the toast opens this page (J2). */
  page: PageId | null;
  /** Tints the check disc (an event shows the colour it was given). */
  color?: string | null;
}

export interface ConfirmData {
  title: string;
  msg: string;
  primary: string;
  secondary: string;
  danger: boolean;
  /** `keys`: shows Esc / Enter keycaps on the buttons (discard a reminder). */
  keys?: boolean;
  onPrimary?: () => void;
  onSecondary?: () => void;
}

export interface SpeedAlertText {
  dir: 'down' | 'up';
  title: string;
  sub: string;
  value: string;
}

/** An attachment in the reminder form. */
export interface FormFile extends AttachmentDraft {
  key: string;
  missing?: boolean;
}

export type FormPop = 'date' | 'time' | 'repeat' | 'leads' | 'link';

export interface ReminderForm {
  editingId: number | null;
  /** Description; may contain "besok 09:30" (parsed while no chip was touched). */
  text: string;
  dueAt: number;
  repeat: Repeat;
  /** Advance reminders (minutes before `dueAt`), sorted unique, max 5. */
  leads: number[];
  /** Date / time / repeat were set by hand: the text no longer drives them. */
  manual: boolean;
  files: FormFile[];
  invalid: boolean;
  shake: number;
  pop: FormPop | null;
  /** Shown under the attachments (duplicate, too many…). */
  note: string;
  /** Also send this reminder to Google Tasks (date only; time + links go in the notes). */
  google: boolean;
}

/** What the resting notch shows. */
export type CompactKind = 'idle' | 'due' | 'countdown' | 'timer' | 'media' | 'tucked';

/** One entry of "what's next" (home page, resting notch). */
export interface NextItem {
  key: string;
  kind: 'reminder' | 'event';
  title: string;
  at: number;
  end: number | null;
  files: number;
  joinUrl: string | null;
  color: string | null;
}

const clip = (s: string, n: number) => (s.length > n ? `${s.slice(0, n - 1)}…` : s);

export function errText(e: unknown): string {
  if (typeof e === 'string') return e;
  if (e instanceof Error) return e.message;
  try {
    return JSON.stringify(e);
  } catch {
    return String(e);
  }
}

const basename = (p: string) => p.split(/[\\/]/).pop() ?? p;

function pushHist(hist: number[], v: number): number[] {
  const next = hist.length >= HIST ? hist.slice(hist.length - HIST + 1) : hist.slice();
  next.push(v);
  return next;
}

function cleanSettings(s: Settings): Settings {
  const num = (v: unknown, d: number) => (typeof v === 'number' && Number.isFinite(v) ? v : d);
  const fullscreenMode: FullscreenMode =
    s.fullscreenMode === 'indicator' || s.fullscreenMode === 'hide' || s.fullscreenMode === 'keep'
      ? s.fullscreenMode
      : s.tuck
        ? 'indicator'
        : 'keep';
  return {
    ...s,
    fullscreenMode,
    tuck: fullscreenMode !== 'keep',
    downWarnVal: num(s.downWarnVal, DEFAULT_SETTINGS.downWarnVal),
    upWarnVal: num(s.upWarnVal, DEFAULT_SETTINGS.upWarnVal),
    homeBgScope: s.homeBgScope === 'full' ? 'full' : 'header',
    homeBgX: clamp(num(s.homeBgX, 50), 0, 100),
    homeBgY: clamp(num(s.homeBgY, 50), 0, 100),
    homeBgZoom: clamp(num(s.homeBgZoom, 1), 1, 2.5),
    snoozeMinutes: num(s.snoozeMinutes, DEFAULT_SETTINGS.snoozeMinutes),
    reminderLeads: normalizeLeads(Array.isArray(s.reminderLeads) ? s.reminderLeads : []),
    calendarLeadMinutes: num(s.calendarLeadMinutes, DEFAULT_SETTINGS.calendarLeadMinutes),
    googleClientId: (s.googleClientId ?? '').trim(),
    googleClientSecret: (s.googleClientSecret ?? '').trim(),
    lyricsFolder: (s.lyricsFolder ?? '').trim(),
  };
}

let fileSeq = 0;
const fileKey = () => `f${++fileSeq}`;

function emptyForm(now: number, defaultLeads: readonly number[] = []): ReminderForm {
  return {
    editingId: null,
    text: '',
    dueAt: Math.ceil((now + 3_600_000) / 300_000) * 300_000,
    repeat: 'none',
    leads: normalizeLeads(defaultLeads),
    manual: false,
    files: [],
    invalid: false,
    shake: 0,
    pop: null,
    note: '',
    google: false,
  };
}

type DragDrop =
  | { type: 'enter'; paths: string[] }
  | { type: 'over' }
  | { type: 'drop'; paths: string[] }
  | { type: 'leave' };

class Store {
  // ------------------------------------------------------ backend mirrors
  settings = $state.raw<Settings>(DEFAULT_SETTINGS);
  info = $state.raw<NotchInfo>({
    anchor: 'top',
    shape: 'notch',
    tucked: false,
    elevated: false,
    visible: true,
    autostart: false,
    firstRun: false,
    shortcutErrors: [],
    version: '',
    updatedFrom: null,
  });
  anchor = $state<Anchor>('top');
  shape = $state<Shape>('notch');
  tucked = $state(false);
  tick = $state.raw<SpeedTick>(EMPTY_TICK);
  downHist = $state.raw<number[]>(new Array(HIST).fill(0));
  upHist = $state.raw<number[]>(new Array(HIST).fill(0));
  activities = $state.raw<Record<string, Activity>>({});
  reminders = $state.raw<Reminder[]>([]);
  google = $state.raw<GoogleStatus>({
    configured: false,
    embedded: false,
    connected: false,
    connecting: false,
    email: null,
    lastSync: null,
    error: null,
  });
  gdata = $state.raw<GoogleData>({ events: [], tasks: [], calendars: [], taskLists: [] });
  ical = $state.raw<IcalData>({ feeds: [], events: [], lastSync: null });
  sysnotif = $state.raw<SysNotifSnapshot>({ access: 'unspecified', items: [], error: null });
  homeBg = $state.raw<HomeBgPayload | null>(null);
  report = $state.raw<UsageReport | null>(null);
  timer = $state.raw<TimerView>(EMPTY_TIMER);
  art = $state.raw<MediaArt>({ key: '', url: null });
  lyrics = $state.raw<LyricsData>({ key: '', status: 'off', synced: null, plain: null, source: null, instrumental: false });
  now = $state(Date.now());
  /** Fine clock (≈5 Hz) while synced lyrics are on screen. */
  fine = $state(Date.now());

  // ------------------------------------------------------ ui state
  view = $state<ViewName>('compact');
  peek = $state(false);
  page = $state<PageId>('home');
  /** Slide direction of the last page change (1 = forward). */
  pageDir = $state(1);
  pointerInside = $state(false);
  reportMode = $state<ReportMode>('daily');
  toastData = $state.raw<ToastData>({ title: '', sub: '', kind: 'success', page: null });
  toastSeq = $state(0);
  confirmData = $state.raw<ConfirmData | null>(null);
  alertId = $state<string | null>(null);
  /** Last shown popup (kept after removal so the closing animation has content). */
  alertAct = $state.raw<Activity | null>(null);
  alertSeq = $state(0);
  /** Settings being edited (copy of `settings`). */
  sform = $state<Settings>({ ...DEFAULT_SETTINGS, pages: [...DEFAULT_SETTINGS.pages] });
  settingsTab = $state<'general' | 'look' | 'reminders' | 'calendar' | 'media' | 'speed'>('general');
  saveState = $state<'idle' | 'saving' | 'saved'>('idle');
  /** Reminder form. */
  rf = $state<ReminderForm>(emptyForm(Date.now()));
  /** Files are being dragged over the window. */
  dropping = $state(false);
  bounceSeq = $state(0);
  syncing = $state(false);
  ready = $state(false);
  /** Natural content height per measured view. */
  measured = $state<Record<string, number>>({});
  /** Lyrics consent card is showing on the media page. */
  lyricsAsk = $state(false);
  /** Maximized browser is active under the notch: click to open (no hover-expand). */
  browserOver = $state(false);
  /** Cursor moved onto the resting notch over a maximized browser: minimized into a top-center pill. */
  browserMin = $state(false);
  /** Weather on Home (null = off, not loaded yet or failed). */
  weather = $state.raw<WeatherNow | null>(null);
  private wxNameRetries = 0;
  weatherError = $state(false);
  /** In-app update (Settings → Umum → Pembaruan, and the `update` pop-up). */
  update = $state<{ status: UpdateStatus; info: UpdateInfo | null; percent: number; error: string }>({
    status: 'idle',
    info: null,
    percent: -1,
    error: '',
  });
  /** Notification history on Home (newest first, kept on this PC). */
  notices = $state.raw<NoticeItem[]>(loadNotices());
  /** Drop zone size: at least the view it replaces. */
  dropSize = $state.raw<Size>(VIEW_SIZES.drop);
  /** Timer page: which tab is shown and the chosen minutes (kept while paging). */
  timerTab = $state<TimerMode>('timer');
  timerMinutes = $state(25);
  /** Play / pause shown right away, before the app confirms it. */
  private playOverride = $state.raw<{ playing: boolean; until: number; key: string } | null>(null);

  // ------------------------------------------------------ internals
  private booted = false;
  private exiting = false;
  private returnView: ViewName = 'compact';
  private formReturn: ViewName = 'compact';
  private dropReturn: ViewName = 'compact';
  private seen = new Set<string>();
  private queue: string[] = [];
  private transientTok = 0;
  private transientTimer: ReturnType<typeof setTimeout> | undefined;
  private hoverTimer: ReturnType<typeof setTimeout> | undefined;
  private leaveTimer: ReturnType<typeof setTimeout> | undefined;
  private blurTimer: ReturnType<typeof setTimeout> | undefined;
  private hoverSuppressed = false;
  private holds = $state(0);
  /** Unsaved input (a half-filled event, an edited task): outlives the cursor leaving, the window losing focus and pop-ups. */
  private drafts = $state(0);
  /** "Discard changes?" cards of the Agenda that are up: the notch takes the shape of a confirm card. */
  private asks = $state(0);
  private dialogOpen = false;
  private peeker = new Peeker();
  private fineUsers = 0;
  private fineTimer: ReturnType<typeof setInterval> | undefined;
  private volumeTimer: ReturnType<typeof setTimeout> | undefined;
  private volumeSentAt = 0;

  // ------------------------------------------------------ derived
  lang = $derived<Lang>(this.settings.language === 'en' ? 'en' : 'id');

  /** The running timer takes part in the notch like any activity. */
  timerAct = $derived.by((): Activity | null => {
    const t = this.timer;
    if (!t.running || !t.endsAt) return null;
    return {
      id: 'timer',
      source: 'timer',
      kind: t.phase,
      title: '',
      subtitle: null,
      startsAt: t.endsAt,
      endsAt: t.endsAt,
      priority: 55,
      slot: 'primary',
      popup: false,
      popupKey: '',
      expiresAt: null,
      artwork: null,
      actions: [],
      data: { mode: t.mode, phase: t.phase, durationMs: t.durationMs },
      updatedAt: 0,
    };
  });
  list = $derived.by(() => {
    const all = Object.values(this.activities);
    return this.timerAct ? [...all, this.timerAct] : all;
  });
  primary = $derived(
    pickPrimary(
      this.list.filter((a) => a.source !== 'media' || this.settings.mediaEnabled),
      this.now,
      (a) => this.peeker.peeking(a, this.now),
    ),
  );
  media = $derived(this.settings.mediaEnabled ? (this.activities['media'] ?? null) : null);
  mediaData = $derived.by((): MediaData | null => {
    const d = (this.media?.data ?? null) as MediaData | null;
    const o = this.playOverride;
    if (!d || !o || o.key !== d.trackKey || this.now > o.until || o.playing === d.playing) return d;
    const at = Date.now();
    return { ...d, playing: o.playing, positionMs: this.mediaPosRaw(d, at), positionAt: at };
  });
  mediaArtUrl = $derived(this.art.key && this.art.key === this.mediaData?.trackKey ? this.art.url : null);

  compactKind = $derived.by((): CompactKind => {
    const p = this.primary;
    const kind: CompactKind = !p
      ? 'idle'
      : p.source === 'reminder' && p.kind === 'due'
        ? 'due'
        : isCountdown(p)
          ? 'countdown'
          : p.source === 'timer'
            ? 'timer'
            : p.source === 'media'
              ? 'media'
              : 'idle';
    if (this.tucked && this.settings.fullscreenMode !== 'keep' && kind !== 'due' && kind !== 'countdown') return 'tucked';
    return kind;
  });
  // ---- resting notch while a song plays without a lyric line: the song, then other widgets in turn
  /** Start of the current rotation (fold back to the resting notch). A new song does NOT restart it:
   *  the new title waits for the song's turn instead of cutting in on the widget being shown. */
  rotEpoch = $state(Date.now());
  /** Widgets that have something to show right now, in the user's order (`song` always). */
  ambientSlots = $derived.by((): AmbientId[] => {
    const s = this.settings;
    if (!s.mediaRotate) return ['song'];
    const out = s.mediaRotateItems.filter((id) => {
      if (id === 'agenda') return !!this.faceNext;
      if (id === 'weather') return s.weatherEnabled && !!this.weather;
      return true;
    });
    if (!out.includes('song')) out.unshift('song');
    return out;
  });
  /** Which widget the resting notch shows now (always `song` unless a song plays with no lyric line). */
  ambientSlot = $derived.by((): AmbientId => {
    if (this.compactKind !== 'media' || this.compactLyric() !== null) return 'song';
    return ambientAt(this.ambientSlots, this.settings.mediaRotateSec * 1000, this.settings.mediaRotateHoldSec * 1000, this.now - this.rotEpoch);
  });

  /** The text a widget shows in the resting notch (also what its width is measured from). */
  ambientText(id: AmbientId): string {
    switch (id) {
      case 'clock':
        return `${fmtClock(this.now)} · ${fmtDateTiny(this.lang, this.now)}`;
      case 'weather': {
        const w = this.weather;
        return w ? `${w.temp}° ${weatherLabel(w.code, this.lang)} · ${clip(w.place || this.t('wx.here'), 18)}` : '';
      }
      case 'agenda': {
        const n = this.faceNext;
        return n ? `${clip(n.title, 22)} ${fmtWhen(this.lang, n.at, this.now)}` : '';
      }
      case 'speed': {
        const d = speedParts(this.tick.down);
        const u = speedParts(this.tick.up);
        return `↓ ${d[0]} ${d[1]}  ↑ ${u[0]} ${u[1]}`;
      }
      case 'today':
        return this.t('face.today', { v: fmtTotal(this.tick.todayRecv + this.tick.todaySent) });
      default:
        return this.media?.title ?? '';
    }
  }

  /** The resting notch shows a button (Join) and must take clicks right away. */
  compactAction = $derived(this.compactKind === 'countdown' && !!this.primary?.actions.includes('join'));
  /** Resting notch minimized out of the way of browser tabs (click pill to open). */
  browserDodged = $derived(
    this.view === 'compact' && this.browserMin && this.compactKind !== 'tucked' && !this.compactAction,
  );
  /** Completely hidden during fullscreen (`fullscreenMode === 'hide'`; urgent alerts still appear). */
  fsHidden = $derived(
    this.view === 'compact' && this.compactKind === 'tucked' && this.settings.fullscreenMode === 'hide',
  );

  pages = $derived.by((): PageId[] =>
    this.settings.pages.filter((p) => {
      if (p === 'notifications') return this.settings.sysNotifEnabled;
      if (p === 'calendar') return this.settings.calendarEnabled || this.settings.tasksEnabled;
      if (p === 'media') return this.settings.mediaEnabled;
      return true;
    }),
  );
  activePage = $derived<PageId>(this.pages.includes(this.page) ? this.page : (this.pages[0] ?? 'home'));
  dirty = $derived(JSON.stringify(this.sform) !== JSON.stringify(this.settings));
  pulsing = $derived(this.settings.alertPulse && (this.tick.downHigh || this.tick.upHigh));
  /** Key for the content cross-fade: a new toast / alert replaces the old one smoothly. */
  contentKey = $derived(
    this.view === 'alert' ? `alert:${this.alertSeq}` : this.view === 'toast' ? `toast:${this.toastSeq}` : this.view,
  );
  /** Click-through until the cursor rests on it (resting notch, toast). */
  passive = $derived((this.view === 'compact' && !this.compactAction) || this.view === 'toast');

  /** Reminders ringing right now (several can be due at the same time). */
  dueList = $derived(
    this.list.filter((a) => a.source === 'reminder' && a.kind === 'due' && alive(a, this.now)).sort(byPriority),
  );

  /** True when at least one iCal subscription is turned on. */
  hasIcal = $derived(this.ical.feeds.some((f) => f.enabled));

  /** Combined Google Calendar + iCal events when calendar display is enabled. */
  allEvents = $derived.by(() =>
    this.settings.calendarEnabled
      ? mergeEvents(this.gdata.events, this.ical.events).sort((a, b) => a.start - b.start)
      : [],
  );

  /** Most recent sync time across active agenda sources (Google and/or iCal). */
  calLastSync = $derived.by((): number | null => {
    const a = this.google.connected ? this.google.lastSync : null;
    const b = this.hasIcal ? this.ical.lastSync : null;
    if (a == null) return b;
    if (b == null) return a;
    return Math.max(a, b);
  });

  /** Reminders + timed events coming up (home page, resting notch). */
  nextItems = $derived.by((): NextItem[] => {
    const now = this.now;
    const out: NextItem[] = [];
    for (const r of this.reminders) {
      const at = r.snoozedUntil ?? r.dueAt;
      if (at < now - 60_000) continue;
      out.push({
        key: `r${r.id}`,
        kind: 'reminder',
        title: r.title,
        at,
        end: null,
        files: r.attachments.length,
        joinUrl: null,
        color: null,
      });
    }
    if (this.settings.calendarEnabled) {
      for (const e of this.allEvents) {
        if (e.allDay || e.holiday || eventEnd(e) <= now) continue;
        out.push({
          key: `e${e.id}@${e.start}`,
          kind: 'event',
          title: e.title,
          at: e.start,
          end: e.end,
          files: 0,
          joinUrl: this.settings.joinButton ? e.joinUrl : null,
          color: e.color,
        });
      }
    }
    return out.sort((a, b) => a.at - b.at).slice(0, 30);
  });

  /** Upcoming reminders + events on the same day as the soonest item within 24 h (resting notch rotation). */
  faceNextDay = $derived(dayUpcoming(this.nextItems, this.now));
  faceNextIdx = $derived(rotateIndex(this.faceNextDay.length, AGENDA_ROTATE_MS, this.now - this.rotEpoch));
  /** Currently displayed upcoming reminder / event in the resting notch. */
  faceNext = $derived<NextItem | null>(this.faceNextDay[this.faceNextIdx] ?? null);

  lyricLines = $derived.by((): LrcLine[] =>
    this.lyrics.status === 'found' && this.lyrics.key === this.mediaData?.trackKey ? parseLrc(this.lyrics.synced) : [],
  );
  size = $derived.by((): Size => this.computeSize());

  t = (key: I18nKey, params?: Params) => translate(this.lang, key, params);

  // ====================================================== boot

  async boot(): Promise<void> {
    if (this.booted) return;
    this.booted = true;
    await this.listen();

    const [settings, info, snap, acts, rems, gs, gd, ic, sn, timer, art, lyrics, hbg] = await Promise.allSettled([
      api.settingsGet(),
      api.notchInfo(),
      api.speedSnapshot(),
      api.activitiesGet(),
      api.remindersList(),
      api.googleStatus(),
      api.googleData(),
      api.icalGet(),
      api.sysnotifGet(),
      api.timerGet(),
      api.mediaArt(),
      api.lyricsGet(),
      api.homeBgGet(),
    ]);
    if (settings.status === 'fulfilled') {
      this.settings = settings.value;
      this.sform = structuredClone(settings.value);
    }
    if (info.status === 'fulfilled') {
      this.info = info.value;
      this.anchor = info.value.anchor;
      this.shape = info.value.shape;
      this.tucked = info.value.tucked;
    }
    if (snap.status === 'fulfilled') {
      this.tick = snap.value.tick;
      this.downHist = snap.value.downHist.slice(-HIST);
      this.upHist = snap.value.upHist.slice(-HIST);
    }
    if (rems.status === 'fulfilled') this.reminders = rems.value;
    if (gs.status === 'fulfilled') this.google = gs.value;
    if (gd.status === 'fulfilled') this.gdata = gd.value;
    if (ic.status === 'fulfilled') this.ical = ic.value;
    if (sn.status === 'fulfilled') this.sysnotif = sn.value;
    if (timer.status === 'fulfilled') this.timer = timer.value;
    if (art.status === 'fulfilled') this.art = art.value;
    if (lyrics.status === 'fulfilled') this.lyrics = lyrics.value;
    if (hbg.status === 'fulfilled') this.homeBg = hbg.value;
    if (acts.status === 'fulfilled') for (const a of acts.value) this.onUpsert(a);

    this.startClock();
    if (this.settings.splashEnabled && !this.info.autostart) {
      this.view = 'splash';
      setTimeout(() => this.finishBoot(), SPLASH_MS + 350);
    } else {
      this.finishBoot();
    }
  }

  private finishBoot() {
    this.ready = true;
    void this.refreshWeather();
    setInterval(() => void this.refreshWeather(), 30 * 60_000);
    const updatedFrom = this.info.updatedFrom;
    if (this.info.elevated) {
      // Windows blocks drag & drop from Explorer into an Administrator window.
      setTimeout(
        () => this.toast(this.t('toast.elevated'), this.t('toast.elevatedSub'), 'warning', 9000),
        updatedFrom !== null ? 5800 : 2500,
      );
    }
    if (!this.settings.onboarded) {
      this.view = 'welcome';
      api.notchFocus().catch(() => {});
      return;
    }
    if (this.view === 'splash') this.setView('compact');
    if (updatedFrom !== null && this.info.version) {
      const sub = updatedFrom
        ? this.t('upd.doneFrom', { from: updatedFrom, v: this.info.version })
        : this.t('upd.doneSub', { v: this.info.version });
      setTimeout(() => this.toast(this.t('upd.doneTitle'), sub, 'success', 4800), 450);
    }
    this.warnShortcuts(this.info.shortcutErrors, updatedFrom !== null ? 5500 : 600);
    this.pumpPopups();
  }

  private startClock() {
    const tickNow = () => {
      this.now = Date.now();
      setTimeout(tickNow, 1000 - (Date.now() % 1000) + 5);
    };
    tickNow();
  }

  private async listen() {
    await Promise.all([
      on<SpeedTick>('speed:tick', (p) => this.onTick(p)),
      on<Activity>('activity:upsert', (a) => this.onUpsert(a)),
      on<{ id: string }>('activity:remove', (p) => this.onRemove(p.id)),
      on<Settings>('settings:changed', (s) => this.onSettings(s)),
      on<null>('reminders:changed', () => void this.refreshReminders()),
      on<GoogleStatus>('google:status', (s) => (this.google = s)),
      on<GoogleData>('google:data', (d) => (this.gdata = d)),
      on<IcalData>('ical:data', (d) => (this.ical = d)),
      on<SysNotifSnapshot>('sysnotif:data', (d) => (this.sysnotif = d)),
      on<TimerView>('timer:state', (t) => (this.timer = t)),
      on<MediaArt>('media:art', (a) => (this.art = a)),
      on<LyricsData>('lyrics:data', (l) => (this.lyrics = l)),
      on<{ inside: boolean }>('notch:pointer', (p) => this.onPointer(p.inside)),
      on<{ anchor: Anchor; shape: Shape }>('notch:anchor', (p) => {
        this.anchor = p.anchor;
        this.shape = p.shape;
      }),
      on<{ on: boolean }>('notch:tuck', (p) => (this.tucked = p.on)),
      on<{ on: boolean }>('notch:visible', (p) => this.onVisible(p.on)),
      on<{ cmd: string }>('notch:command', (p) => this.onCommand(p.cmd)),
      on<{ key: string; count: number }>('notch:notice', (p) => this.onNotice(p)),
      on<{ over: boolean; min: boolean }>('notch:browser', (p) => {
        this.browserOver = p.over;
        this.browserMin = p.min;
      }),
      on<{ phase: 'download' | 'install' | 'error'; percent: number; error: string | null }>('update:progress', (p) =>
        this.onUpdateProgress(p),
      ),
      on<{ failed: string[] }>('notch:shortcuts', (p) => {
        this.info = { ...this.info, shortcutErrors: p.failed };
        // Settings shows the problem under the shortcut row instead of a toast.
        if (this.ready && this.view !== 'settings') this.warnShortcuts(p.failed);
      }),
    ]);
    try {
      await getCurrentWebview().onDragDropEvent((e) => this.onDragDrop(e.payload as DragDrop));
    } catch (e) {
      console.warn('drag-drop', e);
    }
  }

  // ====================================================== backend events

  private onTick(p: SpeedTick) {
    this.tick = p;
    this.downHist = pushHist(this.downHist, p.down);
    this.upHist = pushHist(this.upHist, p.up);
  }

  private onUpsert(a: Activity) {
    this.activities = { ...this.activities, [a.id]: a };
    if (a.source === 'update' && this.update.status !== 'download' && this.update.status !== 'install') {
      const d = (a.data ?? {}) as Partial<UpdateInfo>;
      this.update = {
        status: 'available',
        info: { version: String(d.version ?? a.title), current: String(d.current ?? ''), notes: String(d.notes ?? '') },
        percent: -1,
        error: '',
      };
    }
    if (this.alertAct?.id === a.id) this.alertAct = a;
    if (a.popup) this.consider(a);
  }

  private onRemove(id: string) {
    if (!(id in this.activities)) return;
    const next = { ...this.activities };
    delete next[id];
    this.activities = next;
    this.queue = this.queue.filter((q) => q !== id);
    if (this.view === 'alert' && this.alertId === id && this.drafts === 0) this.dismissTransient();
  }

  private onSettings(s: Settings) {
    const clean = !this.dirty;
    const old = this.settings;
    const wxChanged =
      s.weatherCity !== old.weatherCity || s.weatherEnabled !== old.weatherEnabled || s.weatherAuto !== old.weatherAuto;
    if (s.weatherAuto && !old.weatherAuto) forgetAutoPlace();
    this.settings = s;
    if (wxChanged && this.ready) void this.refreshWeather();
    if (clean) this.sform = structuredClone(s);
  }

  private onPointer(inside: boolean) {
    this.pointerInside = inside;
    clearTimeout(this.hoverTimer);
    clearTimeout(this.leaveTimer);
    if (!inside) this.hoverSuppressed = false;
    if (!this.ready) return;
    if (inside) {
      if (this.view === 'toast' && this.toastData.page) {
        // J2: resting on a toast opens its page straight away.
        this.transientTok++;
        clearTimeout(this.transientTimer);
        this.openExpanded(this.toastData.page, true);
        return;
      }
      if (this.view === 'compact' && this.settings.hoverExpand && !this.hoverSuppressed && !this.browserOver && !this.browserMin) {
        // Rust already waited for a short rest. A Join button in the notch
        // gets a moment so it can be clicked directly.
        const delay = this.compactAction ? 700 : 0;
        this.hoverTimer = setTimeout(() => {
          if (this.pointerInside && this.view === 'compact') this.openExpanded(undefined, true);
        }, delay);
      }
      return;
    }
    this.armLeave();
  }

  /** The cursor left: fold away, unless something is being edited or decided. */
  private armLeave() {
    clearTimeout(this.leaveTimer);
    this.leaveTimer = setTimeout(() => {
      if (this.pointerInside || this.busy()) return;
      if (this.view === 'expanded' || this.view === 'full' || this.view === 'settings') this.collapse(false);
    }, LEAVE_MS);
  }

  /** Work in progress keeps the notch open (forms, unsaved settings, dialogs, drags). */
  private busy(): boolean {
    return this.dialogOpen || this.holds > 0 || this.drafts > 0 || this.lyricsAsk || (this.view === 'settings' && this.dirty);
  }

  /** A component keeps the notch open while the user drags (seek bar, volume, shortcut recorder). */
  hold(on: boolean) {
    // Called from component effects: reading the counter must not make the effect depend on it
    // (it would re-run on its own write and flicker the count through 0).
    untrack(() => {
      this.holds = Math.max(0, this.holds + (on ? 1 : -1));
      if (!on && !this.pointerInside) this.armLeave();
    });
  }

  /**
   * A form, an editor or a drag is open: pages cannot be turned (arrows, dots, wheel, ← →) until
   * it is closed, so the work in front of the user can never slip away.
   */
  setAsk(on: boolean) {
    untrack(() => (this.asks = Math.max(0, this.asks + (on ? 1 : -1))));
  }

  get navLocked(): boolean {
    return this.holds > 0 || this.drafts > 0;
  }

  /**
   * Unsaved input in the Agenda (like a dirty Reminders form): the notch stays open even when
   * the cursor leaves or another window takes focus, and alerts wait in line instead of
   * replacing the page — the draft would be lost.
   */
  draft(on: boolean) {
    // Runs inside component effects: untracked, or the effect would depend on the counter it
    // writes, re-run itself and flicker it through 0 (which let a queued alert through).
    untrack(() => {
      this.drafts = Math.max(0, this.drafts + (on ? 1 : -1));
      if (on) return;
      if (!this.drafts) {
        // What arrived while the draft was open is shown now, once, and the notch returns to the page.
        const held = this.deferredToast;
        this.deferredToast = null;
        if (held) this.toast(...held);
        else this.pumpPopups();
      }
      if (!this.pointerInside) this.armLeave();
    });
  }

  private onVisible(onNow: boolean) {
    this.info = { ...this.info, visible: onNow };
    if (!onNow && !['settings', 'form', 'confirm', 'exit', 'welcome'].includes(this.view)) {
      this.view = 'compact';
      this.peek = false;
    }
  }

  private onCommand(cmd: string) {
    if (!this.ready || this.view === 'welcome') return;
    if (cmd === 'quickadd') this.openForm();
    else if (cmd === 'settings') this.enterSettings();
    else if (cmd === 'expand') this.openExpanded();
  }

  private onNotice(p: { key: string; count: number }) {
    if (p.key === 'importedV3') {
      this.toast(this.t('toast.imported'), this.t('toast.importedSub', { n: p.count }), 'success', 3600, 'speed');
      if (this.view === 'full') void this.loadReport();
    }
  }

  private warnShortcuts(failed: string[], delayMs = 600) {
    if (!failed.length) return;
    const key = this.settings.shortcutQuick;
    setTimeout(
      () => this.toast(this.t('toast.shortcutFailed', { key }), this.t('toast.shortcutFailedSub'), 'warning', 5200),
      delayMs,
    );
  }

  /** Reminder shortcut as shown in hints (`Ctrl+Alt+R`). */
  get quickKey(): string {
    return this.settings.shortcutQuick || '—';
  }

  // ====================================================== navigation

  setView(v: ViewName, peek = false) {
    if (this.exiting && v !== 'exit') return;
    this.peek = peek && v === 'expanded';
    if (v === this.view) return;
    // Folded away: nothing can still be holding the notch open.
    if (v === 'compact') {
      this.holds = 0;
      this.drafts = 0;
      this.rotEpoch = Date.now(); // the resting notch starts a rotation with the song
    }
    this.view = v;
  }

  private rememberReturn() {
    if (RETURNABLE.includes(this.view)) this.returnView = this.view;
  }

  openExpanded(page?: PageId, peek = false) {
    clearTimeout(this.hoverTimer);
    let target = page;
    if (!target && this.view === 'compact') {
      // Music opens Home (its mini player leads to the Media page).
      const p = this.primary;
      target = p && p.source !== 'media' ? pageOf(p) : 'home';
    }
    if (target) this.goPage(target, true);
    this.setView('expanded', peek);
    this.staleSync();
  }

  goPage(p: PageId, silent = false) {
    const list = this.pages;
    if (!list.includes(p)) p = list[0] ?? 'home';
    const from = list.indexOf(this.activePage);
    const to = list.indexOf(p);
    this.pageDir = to >= from ? 1 : -1;
    this.page = p;
    if (!silent) this.staleSync();
  }

  /** Dot scroll: previous / next page; past the last page comes the first again. */
  stepPage(dir: 1 | -1): boolean {
    const list = this.pages;
    if (list.length < 2 || this.navLocked) return false;
    const i = Math.max(0, list.indexOf(this.activePage));
    this.goPage(list[(i + dir + list.length) % list.length]);
    this.pageDir = dir;
    if (this.view === 'expanded' && this.peek) {
      // Browsing pages pins the notch open.
      this.peek = false;
    }
    return true;
  }

  private staleSync() {
    const p = this.activePage;
    if (p === 'home' || p === 'calendar') {
      if (this.google.connected) api.googleSyncNow(false).catch(() => {});
      if (this.hasIcal) api.icalSyncNow(false).catch(() => {});
    }
  }

  openFull() {
    this.setView('full');
    void this.loadReport();
  }

  collapse(suppressHover = true) {
    if (suppressHover && this.pointerInside) this.hoverSuppressed = true;
    this.setView('compact');
  }

  bounce() {
    this.bounceSeq++;
  }

  /** Click on the notch's background (not on a button). */
  tapNotch() {
    switch (this.view) {
      case 'compact':
        clearTimeout(this.hoverTimer);
        this.openExpanded();
        break;
      case 'expanded':
        // A stray click on the background no longer folds the notch: moving
        // away, Esc or a right click does.
        if (this.peek) {
          this.peek = false;
          this.bounce();
        }
        break;
      case 'toast':
        if (this.toastData.page) this.openExpanded(this.toastData.page);
        else this.dismissTransient();
        break;
      case 'alert':
        if (this.drafts > 0) break;
        this.dismissTransient();
        break;
    }
  }

  /** Esc / right click: one step back. */
  back() {
    switch (this.view) {
      case 'settings':
        this.settingsBack();
        break;
      case 'full':
        this.setView('expanded');
        break;
      case 'expanded':
        // A form / editor is open (it handles Esc itself): never fold the notch under it.
        if (this.navLocked) break;
        this.collapse();
        break;
      case 'form':
        this.formCancel();
        break;
      case 'drop':
        this.setView(this.dropReturn);
        break;
      case 'toast':
        this.dismissTransient();
        break;
      case 'alert':
        if (this.drafts > 0) break;
        this.dismissTransient();
        break;
      case 'confirm':
        this.confirmChoose('secondary');
        break;
    }
  }

  /** The window lost focus (click elsewhere): fold away. */
  onBlur() {
    clearTimeout(this.blurTimer);
    if (this.dialogOpen) return;
    this.blurTimer = setTimeout(() => {
      if (this.dialogOpen || document.hasFocus()) return;
      // Unsaved input: stay (the Reminders form does the same while it is dirty).
      if (this.view === 'expanded' && this.drafts > 0) return;
      if ((this.view === 'expanded' && !this.peek) || this.view === 'full') this.collapse(false);
      else if (this.view === 'settings' && !this.dirty && this.drafts === 0) this.collapse(false);
      else if (this.view === 'form' && !this.formDirty()) this.closeForm();
    }, 140);
  }

  // ====================================================== transients

  /** The latest toast that came while an Agenda draft was open (showing it would unmount the draft). */
  private deferredToast: [string, string, ToastKind, number, PageId | null, string | null] | null = null;

  toast(
    title: string,
    sub = '',
    kind: ToastKind = 'success',
    ms = 2600,
    page: PageId | null = null,
    color: string | null = null,
  ) {
    if (!this.ready || HOLD_POPUPS.includes(this.view) || this.view === 'alert') return;
    if (this.drafts > 0 && this.view === 'expanded') {
      this.deferredToast = [title, sub, kind, ms, page, color];
      return;
    }
    this.rememberReturn();
    this.toastData = { title: clip(title, 44), sub: clip(sub, 52), kind, page, color: normHex(color) };
    this.toastSeq++;
    this.setView('toast');
    this.armTransient(ms);
  }

  private armTransient(ms: number) {
    clearTimeout(this.transientTimer);
    const tok = ++this.transientTok;
    this.transientTimer = setTimeout(() => this.dismissTransient(tok), ms);
  }

  /** Pauses the auto-dismiss timer while the user types an inline reply inside an alert. */
  pauseTransient() {
    this.transientTok++;
    clearTimeout(this.transientTimer);
  }

  /** Restarts the auto-dismiss timer for the open alert after an inline reply closes. */
  resumeTransient(ms?: number) {
    if (this.view !== 'alert' || !this.alertAct) return;
    this.armTransient(ms ?? alertDurationMs(this.alertAct));
  }

  dismissTransient(tok?: number) {
    if (tok !== undefined && tok !== this.transientTok) return;
    if (this.view !== 'toast' && this.view !== 'alert') return;
    this.transientTok++;
    clearTimeout(this.transientTimer);
    this.setView(this.returnView);
    this.pumpPopups();
  }

  fail(e: unknown) {
    console.error(e);
    this.toast(this.t('toast.error'), errText(e), 'warning', 3600);
  }

  confirm(cfg: ConfirmData) {
    if (this.view === 'confirm' || this.exiting) return;
    this.rememberReturn();
    this.confirmData = cfg;
    this.setView('confirm');
  }

  confirmChoose(which: 'primary' | 'secondary') {
    const cfg = this.confirmData;
    if (this.view !== 'confirm' || !cfg) return;
    this.setView(this.returnView);
    const cb = which === 'primary' ? cfg.onPrimary : cfg.onSecondary;
    cb?.();
    this.pumpPopups();
  }

  // ====================================================== popups (activity alerts)

  private consider(a: Activity) {
    const key = popupKeyOf(a);
    if (this.seen.has(key)) return;
    this.seen.add(key);
    if (this.seen.size > 400) this.seen = new Set([...this.seen].slice(-200));
    this.logNotice(a, key);
    if (!this.info.visible) return; // Windows notifications cover a hidden notch
    if (a.source === 'speed' && !this.settings.alertPopup) return;
    if (!this.queue.includes(a.id)) this.queue.push(a.id);
    this.pumpPopups();
  }

  pumpPopups() {
    if (!this.ready || HOLD_POPUPS.includes(this.view)) return;
    // Unsaved input in the Agenda or an active inline reply: alerts wait in line.
    if (this.drafts > 0 && (this.view === 'expanded' || this.view === 'alert')) return;
    const now = Date.now();
    this.queue = this.queue.filter((id) => {
      const a = this.activities[id];
      return !!a && alive(a, now);
    });
    if (!this.queue.length) return;
    this.queue.sort((x, y) => byPriority(this.activities[x], this.activities[y]));
    const next = this.activities[this.queue[0]];
    if (this.view === 'alert' && this.alertAct && next.priority <= this.alertAct.priority) return;
    this.queue.shift();
    this.rememberReturn();
    this.alertId = next.id;
    this.alertAct = next;
    this.alertSeq++;
    this.setView('alert');
    this.armTransient(alertDurationMs(next));
  }

  /** Runs an activity button (snooze / done / join / open / dismiss / next…). */
  async act(a: Activity, action: string) {
    if (a.source === 'update' && action === 'install') {
      if (this.view === 'alert' && this.alertId === a.id) this.dismissTransient();
      void this.installUpdate();
      return;
    }
    if (action === 'settings') {
      api.activityAction(a.id, 'dismiss').catch(() => {});
      this.enterSettings('general');
      return;
    }
    if (this.view === 'alert' && this.alertId === a.id) this.dismissTransient();
    try {
      await api.activityAction(a.id, action);
      if (a.source === 'reminder' && action === 'snooze') {
        this.toast(this.t('rem.snoozed', { n: this.settings.snoozeMinutes }), a.title, 'info', 2600, 'reminders');
      } else if (a.source === 'reminder' && action === 'done') {
        this.toast(this.t('rem.completed'), a.title, 'success', 2600, 'reminders');
      }
    } catch (e) {
      this.fail(e);
    }
  }

  speedAlertText(a: Activity): SpeedAlertText {
    const dir: 'down' | 'up' = a.data?.dir === 'up' ? 'up' : 'down';
    const thr = `${Number(a.data?.thresholdVal ?? 0)} ${a.data?.thresholdUnit ?? ''}`.trim();
    return {
      dir,
      title: this.t(dir === 'down' ? 'alert.downTitle' : 'alert.upTitle'),
      sub: this.t('alert.above', { v: thr }),
      value: fmtSpeed(Number(a.data?.value ?? 0)),
    };
  }

  /** Time left label of a countdown in the resting notch: `12m`, `0:45`, `Sekarang`. */
  compactLabel(a: Activity): string {
    const at = a.startsAt ?? this.now;
    const left = at - this.now;
    if (a.source === 'timer') return fmtTimer(left);
    if (a.source === 'reminder' && a.kind === 'due') return this.t('rem.now');
    if (left > 0 && left <= 60_000) return fmtTimer(left);
    if (a.source === 'calendar' && left <= 0) return this.t('cal.now');
    return fmtCountdown(this.lang, at, this.now) ?? this.t('rem.now');
  }

  /** Left / right text of the idle resting notch. */
  faceText(side: 'left' | 'right'): string {
    const s = this.settings;
    const slot = side === 'left' ? s.faceLeft : s.faceRight;
    switch (slot) {
      case 'clockDate':
        return `${fmtClock(this.now)} · ${fmtDateTiny(this.lang, this.now)}`;
      case 'clock':
        return fmtClock(this.now);
      case 'speed': {
        const d = speedParts(this.tick.down);
        const u = speedParts(this.tick.up);
        return `↓ ${d[0]} ${d[1]}  ↑ ${u[0]} ${u[1]}`;
      }
      case 'today':
        return this.t('face.today', { v: fmtTotal(this.tick.todayRecv + this.tick.todaySent) });
      case 'next': {
        const n = this.faceNext;
        return n ? `${clip(n.title, 22)} ${fmtWhen(this.lang, n.at, this.now)}` : '';
      }
      default:
        return '';
    }
  }

  // ====================================================== sizes

  /** Natural height reported by a measured view (only for the current content). */
  setMeasured(key: string, h: number) {
    if (key !== this.contentKey) return;
    const view = key.split(':')[0];
    const v = Math.ceil(h);
    if (this.measured[view] !== v) this.measured = { ...this.measured, [view]: v };
  }

  private compactWidth(kind: CompactKind): number {
    const p = this.primary;
    const label = (txt: string) => textWidth(txt, FONT_MONO);
    switch (kind) {
      case 'idle': {
        const s = this.settings;
        const l = this.faceText('left');
        // clockDate adds a 5 px gap between the clock and "· Thu Dec 10".
        const lw = textWidth(l, FONT_COMPACT) + (s.faceLeft === 'clockDate' ? 5 : 0);
        let rw = 0;
        if (s.faceRight === 'next') {
          const n = this.faceNext;
          if (n) {
            const titleW = Math.min(textWidth(n.title, FONT_COMPACT), 150);
            const whenW = textWidth(fmtWhen(this.lang, n.at, this.now), FONT_COMPACT);
            const total = this.faceNextDay.length;
            const cntW = total > 1 ? textWidth(`${this.faceNextIdx + 1}/${total}`, FONT_SMALL) + 12 : 0;
            // dot (6) + gap (6) + title + gap (6) + when + optional (gap 5 + counter pill)
            rw = 12 + titleW + 6 + whenW + (cntW ? 5 + cntW : 0);
          }
        } else {
          const r = this.faceText('right');
          if (r) rw = textWidth(r, FONT_COMPACT);
        }
        return fitWidth(14 + lw + (rw ? 14 + rw : 0) + 14, COMPACT_MIN, COMPACT_IDLE_MAX);
      }
      case 'due':
      case 'countdown': {
        if (!p) return COMPACT_MIN;
        const join = p.actions.includes('join') ? 8 + 50 : 0;
        return fitWidth(6 + 22 + 8 + textWidth(p.title, FONT_COMPACT) + 12 + label(this.compactLabel(p)) + join + 14, 180, COMPACT_MAX);
      }
      case 'timer': {
        if (!p) return COMPACT_MIN;
        return fitWidth(6 + 22 + 8 + textWidth(this.timerLabel(), FONT_COMPACT) + 12 + label(this.compactLabel(p)) + 14, 160, 240);
      }
      case 'media': {
        const slot = this.ambientSlot;
        const lyric = slot === 'song' ? this.compactLyric() : null;
        const isLyric = lyric !== null;
        const text = slot !== 'song' ? this.ambientText(slot) : (lyric ?? this.media?.title ?? '');
        const agendaExtra = slot === 'agenda' && this.faceNextDay.length > 1 ? 34 : 0;
        // padding 14 + 16 · gap 8 · equalizer 14, then the pane: a lead (cover / icon / dot, + its gap) and the text.
        // The clock has no lead but its bigger time, divider and caps weekday need a little extra.
        const lead = slot === 'clock' ? 8 : slot === 'speed' ? 0 : slot === 'agenda' ? 14 : 26;
        const pad = isLyric ? 12 : 6;
        const max = isLyric ? COMPACT_LYRIC_MAX : slot === 'agenda' ? COMPACT_IDLE_MAX : COMPACT_MAX;
        return fitWidth(52 + lead + textWidth(text, FONT_COMPACT) + agendaExtra + pad, 190, max);
      }
      default:
        return COMPACT_MIN;
    }
  }

  timerLabel(): string {
    const ph = this.timer.phase;
    if (ph === 'focus') return this.t('timer.focus');
    if (ph === 'break') return this.t('timer.break');
    if (ph === 'long') return this.t('timer.long');
    return this.t('timer.title');
  }

  private computeSize(): Size {
    const v = this.view;
    const base = VIEW_SIZES[v];
    if (v === 'compact') {
      const kind = this.compactKind;
      if (kind === 'tucked') return TUCKED;
      if (this.browserDodged) return BROWSER_MIN;
      const h = this.settings.slim ? COMPACT_H_SLIM : COMPACT_H;
      return { w: this.compactWidth(kind), h, r: h / 2 };
    }
    if (v === 'toast') {
      const d = this.toastData;
      const tw = Math.max(textWidth(d.title, FONT_BODY_B), textWidth(d.sub, FONT_SMALL));
      return { ...base, w: fitWidth(54 + tw + 26, 220, 400) };
    }
    if (v === 'alert' && this.alertAct?.source === 'speed') {
      const s = this.speedAlertText(this.alertAct);
      const tw = Math.max(textWidth(s.title, FONT_BODY_B), textWidth(s.sub, FONT_SMALL));
      const vw = textWidth(`↓ ${s.value}`, FONT_MONO);
      return { w: fitWidth(54 + tw + 24 + vw + 22, 260, 420), h: 58, r: 26 };
    }
    if (v === 'drop') return this.dropSize;
    // The Agenda's discard card: the notch morphs into the same card the Reminders form uses.
    if (v === 'expanded' && this.asks > 0) return VIEW_SIZES.confirm;
    if (MEASURED.includes(v)) {
      const h = this.measured[v];
      return { ...base, h: h ? clamp(h, 40, maxHeight(v)) : base.h };
    }
    return base;
  }

  // ====================================================== settings

  enterSettings(tab?: Store['settingsTab']) {
    if (this.exiting) return;
    if (this.view !== 'settings') {
      this.sform = structuredClone($state.snapshot(this.settings) as Settings);
      this.saveState = 'idle';
    }
    if (tab) this.settingsTab = tab;
    this.setView('settings');
    api.notchFocus().catch(() => {});
  }

  settingsBack() {
    if (!this.dirty) {
      this.setView('expanded');
      return;
    }
    this.confirm({
      title: this.t('confirm.leaveTitle'),
      msg: this.t('confirm.leaveMsg'),
      primary: this.t('confirm.leave'),
      secondary: this.t('confirm.cancel'),
      danger: true,
      onPrimary: () => {
        this.sform = structuredClone($state.snapshot(this.settings) as Settings);
        this.setView('expanded');
      },
    });
  }

  discardSettings() {
    this.sform = structuredClone($state.snapshot(this.settings) as Settings);
  }

  async saveSettings() {
    if (this.saveState === 'saving') return;
    this.saveState = 'saving';
    const started = Date.now();
    try {
      const next = cleanSettings($state.snapshot(this.sform) as Settings);
      // Switching lyrics on here shows the LRCLIB note right under the switch.
      if (next.lyricsEnabled) next.lyricsConsent = true;
      const saved = await api.settingsSave(next);
      await new Promise((r) => setTimeout(r, Math.max(0, 380 - (Date.now() - started))));
      this.settings = saved;
      this.sform = structuredClone(saved);
      this.saveState = 'saved';
      setTimeout(() => {
        if (this.saveState === 'saved') this.saveState = 'idle';
      }, 1500);
    } catch (e) {
      this.saveState = 'idle';
      this.fail(e);
    }
  }

  /** Saves a few settings right away (outside the Settings screen). */
  async saveNow(patch: Partial<Settings>): Promise<boolean> {
    try {
      const wasClean = !this.dirty;
      const saved = await api.settingsSave(cleanSettings({ ...(this.settings as Settings), ...patch }));
      this.settings = saved;
      if (wasClean) this.sform = structuredClone(saved);
      return true;
    } catch (e) {
      this.fail(e);
      return false;
    }
  }

  // ====================================================== welcome

  async finishWelcome(use: { agenda: boolean; music: boolean; focus: boolean; speed: boolean }) {
    const pages: PageId[] = ['home', 'notifications'];
    if (use.agenda) pages.push('reminders', 'calendar');
    if (use.music) pages.push('media');
    if (use.focus) pages.push('timer');
    if (use.speed) pages.push('speed');
    if (pages.length === 1) pages.push('reminders');
    const onlySpeed = use.speed && !use.agenda && !use.music && !use.focus;
    const ok = await this.saveNow({
      onboarded: true,
      pages,
      mediaEnabled: use.music,
      faceLeft: onlySpeed ? 'speed' : 'clockDate',
      faceRight: onlySpeed ? 'today' : 'next',
    });
    if (!ok) return;
    this.view = 'compact';
    setTimeout(
      () => this.toast(this.t('toast.welcome'), this.t('toast.welcomeSub', { key: this.quickKey }), 'info', 4500),
      450,
    );
    this.warnShortcuts(this.info.shortcutErrors);
  }

  // ====================================================== speed

  askResetSession() {
    this.confirm({
      title: this.t('confirm.resetTitle'),
      msg: this.t('confirm.resetMsg'),
      primary: this.t('confirm.reset'),
      secondary: this.t('confirm.cancel'),
      danger: true,
      onPrimary: () => void this.resetSession(),
    });
  }

  private async resetSession() {
    try {
      await api.speedResetSession();
      this.tick = { ...this.tick, sessionRecv: 0, sessionSent: 0 };
      this.toast(this.t('toast.sessionReset'), this.t('toast.sessionResetSub'), 'success', 2600, 'speed');
    } catch (e) {
      this.fail(e);
    }
  }

  async loadReport(mode: ReportMode = this.reportMode) {
    try {
      const r = await api.usageReport(mode);
      if (mode === this.reportMode) this.report = r;
    } catch (e) {
      console.warn('usage_report', e);
    }
  }

  setReportMode(mode: ReportMode) {
    if (mode === this.reportMode) return;
    this.reportMode = mode;
    void this.loadReport(mode);
  }

  async exportReport() {
    const rep = this.report;
    if (!rep) return;
    this.dialogOpen = true;
    try {
      const url = renderReportPng(rep, this.lang);
      const path = await api.exportReportPng(url, `Vizels-${rep.mode}-${rep.today}.png`);
      if (path) this.toast(this.t('toast.exported'), basename(path), 'success', 3000);
    } catch (e) {
      this.toast(this.t('toast.exportFailed'), errText(e), 'warning', 3600);
    } finally {
      this.dialogOpen = false;
    }
  }

  /** Settings → Media: folder with `.lrc` files (goes into the edited copy). */
  async pickLyricsFolder() {
    this.dialogOpen = true;
    try {
      const [picked] = await api.attachmentPick('folder');
      if (picked) this.sform.lyricsFolder = picked.target;
    } catch (e) {
      this.fail(e);
    } finally {
      this.dialogOpen = false;
    }
  }

  /** Settings → Look: pick a PNG / JPG / WebP / GIF into staging for live crop preview before Apply. */
  async pickHomeBg(): Promise<HomeBgPayload | null> {
    this.dialogOpen = true;
    try {
      return await api.homeBgPick();
    } finally {
      this.dialogOpen = false;
      api.notchFocus().catch(() => {});
    }
  }

  /** Commits staged photo/GIF (when `commitFile`) and saves its non-destructive crop right away. */
  async applyHomeBg(
    crop: { scope: HomeBgScope; x: number; y: number; zoom: number },
    commitFile: boolean,
  ): Promise<boolean> {
    if (commitFile) {
      const saved = await api.homeBgCommit();
      if (saved) this.homeBg = saved;
    }
    const patch: Partial<Settings> = {
      homeBgScope: crop.scope,
      homeBgX: crop.x,
      homeBgY: crop.y,
      homeBgZoom: crop.zoom,
    };
    const ok = await this.saveNow(patch);
    if (ok) {
      this.sform.homeBgScope = crop.scope;
      this.sform.homeBgX = crop.x;
      this.sform.homeBgY = crop.y;
      this.sform.homeBgZoom = crop.zoom;
    }
    return ok;
  }

  discardHomeBgStaging() {
    api.homeBgDiscard().catch(() => {});
  }

  async clearHomeBg(): Promise<void> {
    try {
      await api.homeBgClear();
      this.homeBg = null;
      await this.saveNow({ homeBgX: 50, homeBgY: 50, homeBgZoom: 1 });
      this.sform.homeBgX = 50;
      this.sform.homeBgY = 50;
      this.sform.homeBgZoom = 1;
    } catch (e) {
      this.fail(e);
    }
  }

  /** The shortcut recorder releases the global shortcuts while it listens. */
  pauseShortcuts(paused: boolean) {
    api.shortcutsPause(paused).catch(() => {});
  }

  async importV3() {
    this.dialogOpen = true;
    try {
      const n = await api.importV3History();
      if (n == null) return;
      this.toast(this.t('toast.imported'), this.t('toast.importedSub', { n }), 'success', 3200);
      void this.loadReport();
    } catch (e) {
      this.fail(e);
    } finally {
      this.dialogOpen = false;
    }
  }

  // ====================================================== notch controls

  askQuit() {
    this.confirm({
      title: this.t('confirm.quitTitle'),
      msg: this.t('confirm.quitMsg'),
      primary: this.t('confirm.quit'),
      secondary: this.t('confirm.cancel'),
      danger: true,
      onPrimary: () => this.quit(),
    });
  }

  quit() {
    if (this.exiting) return;
    this.view = 'exit';
    this.exiting = true;
    setTimeout(() => void api.appQuit(), 480);
  }

  openUrl(url: string) {
    api.openUrl(url).catch((e) => this.fail(e));
  }

  // ====================================================== reminders

  async refreshReminders() {
    try {
      this.reminders = await api.remindersList();
    } catch (e) {
      console.warn('reminders_list', e);
    }
  }

  completeReminder(r: Reminder) {
    api.reminderComplete(r.id).catch((e) => this.fail(e));
  }

  snoozeReminder(r: Reminder) {
    api.reminderSnooze(r.id, null).catch((e) => this.fail(e));
  }

  askDeleteReminder(r: Reminder) {
    this.confirm({
      title: this.t('confirm.deleteTitle'),
      msg: this.t('confirm.deleteMsg', { title: clip(r.title, 32) }),
      primary: this.t('confirm.delete'),
      secondary: this.t('confirm.cancel'),
      danger: true,
      onPrimary: () => {
        api
          .reminderDelete(r.id)
          .then(() => this.toast(this.t('rem.deleted'), r.title, 'info', 2600, 'reminders'))
          .catch((e) => this.fail(e));
      },
    });
  }

  // ---------------------------------------------------- attachments (saved)

  openAttachment(a: Attachment) {
    if (a.missing) {
      void this.relinkAttachment(a);
      return;
    }
    if (a.kind === 'file' && isExecutable(a.target)) {
      this.confirm({
        title: this.t('att.execTitle'),
        msg: this.t('att.execMsg', { name: clip(a.name, 40) }),
        primary: this.t('att.open'),
        secondary: this.t('confirm.cancel'),
        danger: true,
        onPrimary: () => api.attachmentOpen(a.id, true).catch((e) => this.fail(e)),
      });
      return;
    }
    api.attachmentOpen(a.id, false).catch((e) => {
      if (errText(e) === 'missing') void this.refreshReminders();
      this.toast(this.t('att.openFailed'), a.name, 'warning', 3200);
    });
  }

  revealAttachment(a: Attachment) {
    if (a.kind === 'link' || a.missing) return;
    api.attachmentReveal(a.id).catch(() => this.toast(this.t('att.openFailed'), a.name, 'warning', 3200));
  }

  async relinkAttachment(a: Attachment) {
    this.dialogOpen = true;
    try {
      const fixed = await api.attachmentRelink(a.id, a.kind);
      if (fixed) {
        await this.refreshReminders();
        this.toast(this.t('att.relinked'), fixed.name, 'success', 2600, 'reminders');
      }
    } catch (e) {
      this.fail(e);
    } finally {
      this.dialogOpen = false;
    }
  }

  // ---------------------------------------------------- reminder form

  /** Opens the form for a new reminder, an existing one, or with dropped files. */
  openForm(edit: Reminder | null = null, files: AttachmentDraft[] = []) {
    if (this.exiting || this.view === 'confirm') return;
    if (this.view !== 'form') {
      this.formReturn = RETURNABLE.includes(this.view) ? this.view : this.returnView;
      if (this.view === 'drop') this.formReturn = this.dropReturn;
    }
    const f = emptyForm(Date.now(), edit ? (edit.leads ?? []) : this.settings.reminderLeads);
    if (edit) {
      f.editingId = edit.id;
      f.text = edit.title;
      f.dueAt = edit.snoozedUntil ?? edit.dueAt;
      f.repeat = edit.repeat;
      f.leads = normalizeLeads(edit.leads ?? []);
      f.manual = true;
      f.google = !!edit.gtaskId;
      f.files = edit.attachments.map((a) => ({
        key: fileKey(),
        id: a.id,
        kind: a.kind,
        target: a.target,
        name: a.name,
        size: a.size,
        missing: a.missing,
      }));
    }
    this.rf = f;
    this.formBase = JSON.stringify(this.formSnapshot());
    if (files.length) this.formAddFiles(files);
    this.setView('form');
    api.notchFocus().catch(() => {});
  }

  /** The form as saved data (dirty check). */
  private formBase = '';
  private formSnapshot() {
    return {
      text: this.rf.text,
      due: this.rf.manual ? this.rf.dueAt : null,
      repeat: this.rf.manual ? this.rf.repeat : null,
      leads: normalizeLeads(this.rf.leads),
      files: this.rf.files.map((f) => `${f.kind}:${f.target}`),
      google: this.rf.google,
    };
  }

  formDirty(): boolean {
    return JSON.stringify(this.formSnapshot()) !== this.formBase;
  }

  /** Parsed text (drives date / time / repeat until they are set by hand). */
  formParsed() {
    return parseQuickAdd(this.rf.text, new Date(this.now));
  }

  formDue(): number {
    return this.rf.manual ? this.rf.dueAt : this.formParsed().dueAt;
  }

  formRepeat(): Repeat {
    return this.rf.manual ? this.rf.repeat : this.formParsed().repeat;
  }

  formTitle(): string {
    const text = this.rf.text.trim();
    if (this.rf.manual) return text;
    return this.formParsed().title || text;
  }

  /** Freezes the parsed values so chips / popovers can change them. */
  private formTakeOver() {
    if (this.rf.manual) return;
    const p = this.formParsed();
    this.rf.dueAt = p.dueAt;
    this.rf.repeat = p.repeat;
    this.rf.manual = true;
    // The chips now hold the time: keep only the description in the field.
    if ((p.hasTime || p.hasDate || p.repeat !== 'none') && p.title) this.rf.text = p.title;
  }

  formSetDue(ms: number) {
    this.formTakeOver();
    this.rf.dueAt = Math.round(ms / 1000) * 1000;
  }

  formAdd(ms: number) {
    this.formTakeOver();
    const base = Math.max(this.rf.dueAt, Date.now());
    this.rf.dueAt = base + ms;
  }

  formSetRepeat(r: Repeat) {
    this.formTakeOver();
    this.rf.repeat = r;
  }

  formTogglePop(p: FormPop) {
    this.rf.pop = this.rf.pop === p ? null : p;
  }

  formAddFiles(list: AttachmentDraft[]) {
    for (const d of list) {
      if (this.rf.files.length >= 20) {
        this.rf.note = this.t('form.tooMany');
        return;
      }
      // The same file twice is simply ignored.
      if (this.rf.files.some((f) => sameTarget(f, d))) continue;
      this.rf.files.push({ ...d, key: fileKey() });
    }
    this.rf.note = '';
    if (this.rf.text.trim()) this.rf.invalid = false;
  }

  formRemoveFile(key: string) {
    this.rf.files = this.rf.files.filter((f) => f.key !== key);
    this.rf.note = '';
  }

  async formPick(kind: 'file' | 'folder') {
    this.dialogOpen = true;
    try {
      const picked = await api.attachmentPick(kind);
      if (picked.length) this.formAddFiles(picked);
    } catch (e) {
      this.fail(e);
    } finally {
      this.dialogOpen = false;
      api.notchFocus().catch(() => {});
    }
  }

  formAddLink(url: string, name: string) {
    this.formAddFiles([{ kind: 'link', target: url, name }]);
    this.rf.pop = null;
  }

  /** Batal / Esc: closes a popover first, asks before throwing away input. */
  formCancel() {
    if (this.rf.pop) {
      this.rf.pop = null;
      return;
    }
    if (!this.formDirty()) {
      this.closeForm();
      return;
    }
    const parts: string[] = [];
    if (this.rf.text.trim()) parts.push(this.t('discard.text'));
    if (this.rf.manual) parts.push(this.t('discard.time'));
    if (this.rf.files.length) parts.push(this.t('discard.files', { n: this.rf.files.length }));
    if (!parts.length) parts.push(this.t('discard.leads'));
    const what =
      parts.length > 1 ? `${parts.slice(0, -1).join(', ')} ${this.t('list.and')} ${parts[parts.length - 1]}` : parts[0] ?? '';
    const cap = what ? what.charAt(0).toUpperCase() + what.slice(1) : '';
    this.confirm({
      title: this.t('discard.title'),
      msg: this.t('discard.msg', { what: cap }),
      primary: this.t('discard.discard'),
      secondary: this.t('discard.keep'),
      danger: true,
      keys: true,
      onPrimary: () => this.closeForm(),
    });
  }

  closeForm() {
    if (this.view !== 'form' && this.view !== 'confirm') return;
    this.rf.pop = null;
    this.setView(this.formReturn === 'form' ? 'compact' : this.formReturn);
    this.pumpPopups();
  }

  async submitForm(): Promise<boolean> {
    const text = this.rf.text.trim();
    if (!text) {
      if (this.rf.files.length) {
        this.rf.invalid = true;
        this.rf.shake++;
      }
      return false;
    }
    const title = this.formTitle() || this.t('form.untitled');
    const due = this.formDue();
    const repeat = this.formRepeat();
    const leads = normalizeLeads(this.rf.leads);
    if (invalidLeads(leads, maxLeadFor(due, Date.now(), repeat)).length > 0) {
      this.rf.shake++;
      return false;
    }
    const files: AttachmentDraft[] = this.rf.files.map((f) => ({
      kind: f.kind,
      target: f.target,
      name: f.name ?? null,
      size: f.size ?? null,
      id: f.id ?? null,
    }));
    const editing = this.rf.editingId;
    const google = this.rf.google;
    const wasSynced = editing != null && !!this.reminders.find((r) => r.id === editing)?.gtaskId;
    let savedId = editing;
    try {
      if (editing != null) await api.reminderUpdate(editing, title, due, repeat, files, leads);
      else savedId = (await api.reminderAdd(title, due, repeat, files, leads)).id;
    } catch (e) {
      this.fail(e);
      return false;
    }
    this.closeForm();
    // Google Tasks copy: after the form is gone, so saving never waits on the network.
    if (savedId != null && (google || wasSynced)) void this.syncReminderToGoogle(savedId, google);
    this.toast(
      this.t(editing != null ? 'rem.updated' : 'rem.saved'),
      `${title} · ${fmtDue(this.lang, due, Date.now())}`,
      'success',
      2800,
      'reminders',
    );
    return true;
  }

  // ---------------------------------------------------- drag & drop onto the notch

  private onDragDrop(e: DragDrop) {
    if (!this.ready || this.exiting || this.view === 'welcome') return;
    switch (e.type) {
      case 'enter':
        if (!e.paths?.length) return;
        this.dropping = true;
        if (this.view !== 'form' && this.view !== 'confirm' && this.view !== 'drop') {
          this.dropReturn = RETURNABLE.includes(this.view) ? this.view : 'compact';
          // Never shrink under the cursor (a smaller drop zone would lose the drag).
          const cur = this.size;
          this.dropSize = {
            w: Math.max(VIEW_SIZES.drop.w, cur.w),
            h: Math.max(VIEW_SIZES.drop.h, cur.h),
            r: VIEW_SIZES.drop.r,
          };
          this.setView('drop');
        }
        break;
      case 'leave':
        this.dropping = false;
        if (this.view === 'drop') this.setView(this.dropReturn);
        break;
      case 'drop': {
        this.dropping = false;
        const paths = e.paths ?? [];
        if (!paths.length) {
          if (this.view === 'drop') this.setView(this.dropReturn);
          return;
        }
        api
          .attachmentInspect(paths)
          .then((files) => {
            if (this.view === 'form') this.formAddFiles(files);
            else this.openForm(null, files);
          })
          .catch((err) => this.fail(err));
        break;
      }
    }
  }

  // ====================================================== google

  async connectGoogle() {
    try {
      const s = await api.googleConnect();
      this.google = s;
      if (s.connected) this.toast(this.t('toast.googleConnected'), s.email ?? '', 'success', 3000, 'calendar');
    } catch (e) {
      const code = errText(e);
      if (code === 'cancelled') return; // the user stopped waiting: nothing to report
      this.toast(this.t('toast.error'), googleErrorText(this.lang, code), 'warning', 4200);
    }
  }

  /** "Batal" while waiting for the browser (closing its tab tells Vizels nothing). */
  cancelConnectGoogle() {
    api.googleConnectCancel().catch(() => {});
  }

  askDisconnectGoogle() {
    this.confirm({
      title: this.t('confirm.disconnectTitle'),
      msg: this.t('confirm.disconnectMsg'),
      primary: this.t('confirm.disconnect'),
      secondary: this.t('confirm.cancel'),
      danger: true,
      onPrimary: () => void this.disconnectGoogle(),
    });
  }

  private async disconnectGoogle() {
    try {
      this.google = await api.googleDisconnect();
      this.gdata = { events: [], tasks: [], calendars: [], taskLists: [] };
      this.toast(this.t('toast.googleDisconnected'), '', 'info');
    } catch (e) {
      this.fail(e);
    }
  }

  /** Beranda's refresh: Google (when connected), iCal (when enabled), reminders and weather. */
  refreshing = $state(false);
  refreshAll() {
    if (this.refreshing) return;
    this.refreshing = true;
    if (this.google.connected) api.googleSyncNow(true).catch((e) => this.fail(e));
    if (this.hasIcal) api.icalSyncNow(true).catch((e) => this.fail(e));
    if (this.settings.sysNotifEnabled) api.sysnotifRefresh().catch(() => {});
    void this.refreshReminders();
    void this.refreshWeather();
    setTimeout(() => (this.refreshing = false), 1400);
  }

  syncGoogle() {
    if (this.syncing) return;
    this.syncing = true;
    api.googleSyncNow(true).catch((e) => this.fail(e));
    setTimeout(() => (this.syncing = false), 1400);
  }

  /** Syncs whichever agenda sources are active (Google and/or iCal). */
  syncAgenda() {
    if (this.syncing) return;
    this.syncing = true;
    if (this.google.connected) api.googleSyncNow(true).catch((e) => this.fail(e));
    if (this.hasIcal) api.icalSyncNow(true).catch((e) => this.fail(e));
    setTimeout(() => (this.syncing = false), 1400);
  }

  syncIcal() {
    if (this.syncing) return;
    this.syncing = true;
    api.icalSyncNow(true).catch((e) => this.fail(e));
    setTimeout(() => (this.syncing = false), 1400);
  }

  async addIcalFeed(name: string, url: string, color: string | null, reminders: number[] | null): Promise<IcalFeed> {
    const feed = await api.icalAdd(name, url, color, reminders);
    return feed;
  }

  async updateIcalFeed(
    id: string,
    name: string,
    color: string,
    enabled: boolean,
    reminders: number[],
    url: string | null = null,
  ): Promise<IcalFeed> {
    return await api.icalUpdate(id, name, color, enabled, reminders, url);
  }

  async removeIcalFeed(id: string): Promise<void> {
    await api.icalRemove(id);
  }

  // ====================================================== system notifications

  async requestSysNotifAccess(): Promise<void> {
    try {
      this.sysnotif = await api.sysnotifRequestAccess();
    } catch (e) {
      this.fail(e);
    }
  }

  refreshSysNotif() {
    api.sysnotifRefresh().catch(() => {});
  }

  async dismissSysNotif(id: number): Promise<void> {
    try {
      await api.sysnotifDismiss(id);
    } catch (e) {
      this.fail(e);
    }
  }

  async clearSysNotif(): Promise<void> {
    try {
      await api.sysnotifClear();
    } catch (e) {
      this.fail(e);
    }
  }

  async toggleImportantApp(key: string): Promise<void> {
    const k = key.trim().toLowerCase();
    if (!k) return;
    const cur = this.settings.sysNotifApps;
    const next = cur.includes(k) ? cur.filter((x) => x !== k) : [...cur, k];
    await this.saveNow({ sysNotifApps: next });
  }

  focusSysNotifApp(appKey: string, appName: string) {
    api.sysnotifFocus(appKey, appName).catch(() => {});
  }

  async replySysNotif(
    id: number,
    appKey: string,
    sender: string,
    body: string,
    text: string,
  ): Promise<ReplyResult> {
    const res = await api.sysnotifReply(id, appKey, sender, body, text);
    if (!res.ok) api.notchFocus().catch(() => {});
    return res;
  }

  /** The stored Google sign-in predates the Tasks write permission. */
  taskScopeMissing = $state(false);

  /** Ticks a Google task off. Resolves false (and tells the user why) when Google says no. */
  async completeTask(task: TaskItem): Promise<boolean> {
    try {
      await api.googleTaskDone(task.listId, task.id, true);
      return true;
    } catch (e) {
      this.taskFailed(e);
      return false;
    }
  }

  /** Adds a Google task due on `due` (local `YYYY-MM-DD`), in `listId` (default list when null). */
  async addTask(title: string, due: string | null, listId: string | null = null, notes: string | null = null): Promise<boolean> {
    try {
      await api.googleTaskAdd(title, due, listId, notes);
      return true;
    } catch (e) {
      this.taskFailed(e);
      return false;
    }
  }

  /** Saves an edited task (`due` null = no date). */
  async updateTask(task: TaskItem, title: string, due: string | null, notes: string): Promise<boolean> {
    try {
      await api.googleTaskUpdate(task.listId, task.id, title, due, notes);
      this.toast(this.t('task.updated'), title, 'success', 2600, 'calendar');
      return true;
    } catch (e) {
      this.taskFailed(e);
      return false;
    }
  }

  async deleteTask(task: TaskItem): Promise<boolean> {
    try {
      await api.googleTaskDelete(task.listId, task.id);
      this.toast(this.t('task.deleted'), task.title, 'success', 2600, 'calendar');
      return true;
    } catch (e) {
      this.taskFailed(e);
      return false;
    }
  }

  /** Recently finished tasks (read when the "Done" section is opened). */
  async loadDoneTasks(): Promise<TaskItem[] | null> {
    try {
      return await api.googleTasksDone();
    } catch (e) {
      this.taskFailed(e);
      return null;
    }
  }

  /** Puts a finished task back on the list. */
  async undoTask(task: TaskItem): Promise<boolean> {
    try {
      await api.googleTaskDone(task.listId, task.id, false);
      api.googleSyncNow(true).catch(() => {});
      return true;
    } catch (e) {
      this.taskFailed(e);
      return false;
    }
  }

  /** Creates a Calendar event; the permission may be missing on an older sign-in. */
  async addEvent(
    calendarId: string | null,
    title: string,
    start: number,
    end: number,
    allDay: boolean,
    location: string | null,
    description: string | null,
    color: string | null = null,
    reminders: number[] | null = null,
  ): Promise<boolean> {
    try {
      await api.googleEventAdd(calendarId, title, start, end, allDay, location, description, color, reminders);
      return true;
    } catch (e) {
      this.taskFailed(e);
      return false;
    }
  }

  /** Creates / updates / removes the Google Tasks copy of a saved reminder. */
  private async syncReminderToGoogle(id: number, on: boolean) {
    try {
      await api.reminderGoogle(id, on);
    } catch (e) {
      const code = errText(e);
      if (code === 'scope') this.taskScopeMissing = true;
      this.toast(this.t('rem.googleFail'), googleErrorText(this.lang, code), 'warning', 4200);
    }
  }

  private taskFailed(e: unknown) {
    const code = errText(e);
    if (code === 'scope') this.taskScopeMissing = true;
    else this.toast(this.t('task.failed'), googleErrorText(this.lang, code), 'warning', 3600);
  }

  /** Disconnect + connect again, to grant the Tasks permission to an old sign-in. */
  async reconnectGoogle() {
    try {
      await api.googleDisconnect();
      await this.connectGoogle();
      if (this.google.connected) this.taskScopeMissing = false;
    } catch (e) {
      this.fail(e);
    }
  }

  joinMeeting(url: string) {
    if (!/^https:\/\//.test(url)) return;
    this.openUrl(url);
  }

  // ====================================================== media & lyrics

  mediaControl(action: MediaAction, value: number | null = null) {
    const d = this.mediaData;
    if (action === 'toggle' && d) {
      this.playOverride = { playing: !d.playing, until: Date.now() + 2500, key: d.trackKey };
    }
    api.mediaControl(action, value).catch((e) => {
      this.playOverride = null;
      if (errText(e) !== 'no_audio_session') this.fail(e);
    });
  }

  /** Volume slider: sent while dragging (at most every 50 ms, plus the last value). */
  setVolume(v: number) {
    const level = clamp(v, 0, 1);
    clearTimeout(this.volumeTimer);
    const wait = 50 - (Date.now() - this.volumeSentAt);
    if (wait <= 0) {
      this.volumeSentAt = Date.now();
      this.mediaControl('volume', level);
    } else {
      this.volumeTimer = setTimeout(() => {
        this.volumeSentAt = Date.now();
        this.mediaControl('volume', level);
      }, wait);
    }
  }

  /** Playback position now (interpolated between GSMTC updates). */
  mediaPos(at: number = this.now): number {
    const d = this.mediaData;
    return d ? this.mediaPosRaw(d, at) : 0;
  }

  private mediaPosRaw(d: MediaData, at: number): number {
    if (!d.durationMs) return 0;
    const live = d.playing && d.positionAt > 0 ? at - d.positionAt : 0;
    return clamp(d.positionMs + live, 0, d.durationMs);
  }

  // ====================================================== notification history

  private logNotice(a: Activity, key: string) {
    if (a.source === 'speed') return; // the notch warning is enough: no log entry
    if (this.notices.some((n) => n.key === key)) return;
    const link = a.source === 'calendar' ? (str(a.data?.joinUrl) ?? str(a.data?.link)) : null;
    const item: NoticeItem = {
      id: `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
      key,
      source: a.source,
      title: a.title,
      at: Date.now(),
      link,
      page: pageOf(a),
      color: a.source === 'calendar' ? normHex(str(a.data?.color)) : null,
    };
    this.notices = [item, ...this.notices].slice(0, NOTICE_MAX);
    saveNotices(this.notices);
  }

  /** Opens what a notification is about: the meeting / event, or its page. */
  openNotice(n: NoticeItem) {
    if (n.link) {
      this.openUrl(n.link);
      return;
    }
    this.goPage(n.page);
  }

  dismissNotice(id: string) {
    this.notices = this.notices.filter((n) => n.id !== id);
    saveNotices(this.notices);
  }

  clearNotices() {
    this.notices = [];
    saveNotices(this.notices);
  }

  // ====================================================== updates

  private updating() {
    return ['checking', 'download', 'install'].includes(this.update.status);
  }

  async checkUpdate() {
    if (this.updating()) return;
    this.update = { ...this.update, status: 'checking', error: '' };
    try {
      const info = await api.updateCheck();
      this.update = { status: info ? 'available' : 'latest', info, percent: -1, error: '' };
    } catch (e) {
      this.update = { status: 'error', info: null, percent: -1, error: errText(e) };
    }
  }

  async installUpdate() {
    if (this.updating()) return;
    this.update = { ...this.update, status: 'download', percent: -1, error: '' };
    this.toast(this.t('upd.downloading'), this.t('upd.restartNote'), 'info', 5000);
    try {
      // Windows closes Vizels while the installer runs; it opens again by itself.
      await api.updateInstall();
    } catch (e) {
      this.update = { ...this.update, status: 'error', percent: -1, error: errText(e) };
      this.fail(e);
    }
  }

  private onUpdateProgress(p: { phase: 'download' | 'install' | 'error'; percent: number; error: string | null }) {
    if (p.phase === 'error') {
      this.update = { ...this.update, status: 'error', percent: -1, error: p.error ?? '' };
      return;
    }
    this.update = { ...this.update, status: p.phase, percent: p.percent };
  }

  // ====================================================== weather

  private wxSeq = 0;

  async refreshWeather() {
    const seq = ++this.wxSeq;
    const s = this.settings;
    const city = s.weatherCity.trim();
    if (!s.weatherEnabled || (!city && !s.weatherAuto)) {
      this.weather = null;
      this.weatherError = false;
      return;
    }
    // A city typed after an automatic reading (or the reverse) must not
    // briefly show the old place's weather under the new label.
    const sameKind = this.weather && (this.weather.source === 'city') === !!city;
    if (!sameKind) this.weather = null;
    try {
      const place = city ? await geocode(city, this.lang) : await locateAuto(this.lang, () => api.locationGet(), api.placeName);
      if (seq !== this.wxSeq) return;
      if (!place) {
        this.weather = null;
        this.weatherError = true;
        return;
      }
      const now = await fetchWeather(place);
      if (seq !== this.wxSeq) return;
      this.weather = now;
      this.weatherError = false;
      // The place name couldn't be looked up (network hiccup): try again soon instead of waiting 30 min.
      if (!now.place && !city && this.wxNameRetries < 4) {
        this.wxNameRetries++;
        setTimeout(() => void this.refreshWeather(), 45_000);
      } else if (now.place) {
        this.wxNameRetries = 0;
      }
    } catch {
      // Offline: keep the last reading if there is one.
      if (seq === this.wxSeq) this.weatherError = !this.weather;
    }
  }


  /** Switches the open "Waktunya!" pop-up to another due reminder. */
  showAlert(a: Activity) {
    if (this.view !== 'alert') this.rememberReturn();
    this.queue = this.queue.filter((q) => q !== a.id);
    this.alertId = a.id;
    this.alertAct = a;
    this.alertSeq++;
    this.setView('alert');
    this.armTransient(alertDurationMs(a));
  }

  /** Opens a file / folder / link that is still in the form (not saved yet). */
  openDraft(f: FormFile, confirmed = false) {
    if (f.kind === 'file' && isExecutable(f.target) && !confirmed) {
      this.confirm({
        title: this.t('att.execTitle'),
        msg: this.t('att.execMsg', { name: clip(f.name ?? f.target, 40) }),
        primary: this.t('att.open'),
        secondary: this.t('confirm.cancel'),
        danger: true,
        onPrimary: () => this.openDraft(f, true),
      });
      return;
    }
    api.attachmentOpenTarget(f.kind, f.target, confirmed).catch(() => {
      if (this.view === 'form') this.rf.note = this.t('att.openFailed');
    });
  }

  /** Current synced lyric line (`null` when lyrics aren't available). */
  lyricAt(offsetLines = 0): string | null {
    const lines = this.lyricLines;
    if (!lines.length) return null;
    const pos = this.mediaPos(this.fine) + this.settings.lyricsOffsetMs;
    const i = lineAt(lines, pos) + offsetLines;
    if (i < 0) return offsetLines === 0 ? '♪ · · ·' : '';
    if (i >= lines.length) return '';
    return lines[i].text || '♪ · · ·';
  }

  lyricIndex(): number {
    const lines = this.lyricLines;
    if (!lines.length) return -1;
    return lineAt(lines, this.mediaPos(this.fine) + this.settings.lyricsOffsetMs);
  }

  /** Lyric line for the resting notch, when enabled there. */
  compactLyric(): string | null {
    const s = this.settings;
    if (!s.lyricsEnabled || !s.lyricsInNotch || !this.mediaData?.playing) return null;
    return this.lyricAt(0);
  }

  /** How long (ms) the active synced lyric line stays on screen, for pacing ultra-long marquee lines. */
  compactLyricDurationMs(): number {
    const lines = this.lyricLines;
    const i = this.lyricIndex();
    if (i < 0 || i >= lines.length) return 4500;
    const cur = lines[i];
    const next = lines[i + 1];
    if (next && next.t > cur.t) return clamp(next.t - cur.t, 1800, 12_000);
    const dur = this.mediaData?.durationMs ?? 0;
    if (dur > cur.t) return clamp(dur - cur.t, 1800, 12_000);
    return 4500;
  }

  /** Components showing synced lyrics keep a ≈5 Hz clock running. */
  useFineClock(): () => void {
    this.fineUsers++;
    if (!this.fineTimer) {
      this.fineTimer = setInterval(() => {
        if (this.mediaData?.playing) this.fine = Date.now();
      }, 200);
    }
    return () => {
      this.fineUsers = Math.max(0, this.fineUsers - 1);
      if (!this.fineUsers && this.fineTimer) {
        clearInterval(this.fineTimer);
        this.fineTimer = undefined;
      }
    };
  }

  /** "Lirik" button: first time asks for consent, then toggles. */
  toggleLyrics() {
    const s = this.settings;
    if (s.lyricsEnabled) {
      void this.saveNow({ lyricsEnabled: false });
      return;
    }
    if (!s.lyricsConsent) {
      this.lyricsAsk = true;
      return;
    }
    void this.saveNow({ lyricsEnabled: true });
  }

  async acceptLyrics(yes: boolean) {
    this.lyricsAsk = false;
    if (yes) await this.saveNow({ lyricsEnabled: true, lyricsConsent: true });
  }

  nudgeLyrics(deltaMs: number) {
    void this.saveNow({ lyricsOffsetMs: clamp(this.settings.lyricsOffsetMs + deltaMs, -10_000, 10_000) });
  }

  // ====================================================== timer

  private setTimer(p: Promise<TimerView>) {
    p.then((t) => (this.timer = t)).catch((e) => this.fail(e));
  }

  timerStart(mode: TimerMode, minutes: number | null) {
    this.setTimer(api.timerStart(mode, minutes));
  }

  timerToggle() {
    this.setTimer(api.timerToggle());
  }

  timerReset() {
    this.setTimer(api.timerReset());
  }

  timerAdd(seconds: number) {
    this.setTimer(api.timerAdd(seconds));
  }

  timerSkip() {
    this.setTimer(api.timerSkip());
  }

  /** Time left on the timer right now. */
  timerLeft(): number {
    const t = this.timer;
    if (t.running && t.endsAt) return Math.max(0, t.endsAt - this.now);
    return t.remainingMs;
  }
}

export const store = new Store();

/** Translate with the current language (reactive inside templates). */
export const t = (key: I18nKey, params?: Params) => translate(store.lang, key, params);
