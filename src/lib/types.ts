// Shapes shared with the Rust backend (serde camelCase).

export type Lang = 'id' | 'en';
export type SpeedUnit = 'KB/s' | 'MB/s' | 'Kbps' | 'Mbps';
export type Repeat = 'none' | 'daily' | 'weekly' | 'weekdays';
export type Anchor = 'top' | 'bottom';
export type Shape = 'notch' | 'pill';
export type ReportMode = 'daily' | 'weekly' | 'monthly';
/** Dot-scroll pages of the expanded notch. */
export type PageId = 'home' | 'notifications' | 'reminders' | 'calendar' | 'media' | 'timer' | 'speed';
/** What the resting notch rotates through while a song plays without a lyric line. */
export type AmbientId = 'song' | 'clock' | 'agenda' | 'weather' | 'speed' | 'today';
export type Position = 'top' | 'top-float' | 'top-right' | 'bottom' | 'free';
export type FaceLeft = 'clockDate' | 'clock' | 'speed' | 'today';
export type FaceRight = 'next' | 'speed' | 'today' | 'none';
export type LyricsSource = 'both' | 'lrclib' | 'local';
export type HomeBgScope = 'header' | 'full';
export type FullscreenMode = 'indicator' | 'hide' | 'keep';
export type ViewName =
  | 'splash'
  | 'welcome'
  | 'compact'
  | 'expanded'
  | 'full'
  | 'settings'
  | 'form'
  | 'drop'
  | 'toast'
  | 'confirm'
  | 'alert'
  | 'exit';

export interface Settings {
  language: Lang;
  splashEnabled: boolean;
  launchAtLogin: boolean;
  onboarded: boolean;
  shortcutQuick: string;

  position: Position;
  slim: boolean;
  hoverExpand: boolean;
  tuck: boolean;
  fullscreenMode: FullscreenMode;
  edgeGlow: boolean;
  updateAuto: boolean;
  weatherEnabled: boolean;
  weatherAuto: boolean;
  weatherCity: string;
  faceLeft: FaceLeft;
  faceRight: FaceRight;
  pages: PageId[];
  reduceMotion: boolean;
  homeBgScope: HomeBgScope;
  homeBgX: number;
  homeBgY: number;
  homeBgZoom: number;

  alertPulse: boolean;
  alertPopup: boolean;
  downWarnVal: number;
  downWarnUnit: SpeedUnit;
  upWarnVal: number;
  upWarnUnit: SpeedUnit;

  reminderWindowsNotify: boolean;
  reminderLeads: number[];
  reminderLeadPopup: boolean;
  snoozeMinutes: number;
  pomodoroFocus: number;
  pomodoroBreak: number;
  pomodoroLongBreak: number;
  pomodoroRounds: number;

  googleClientId: string;
  googleClientSecret: string;
  calendarEnabled: boolean;
  tasksEnabled: boolean;
  calendarLeadMinutes: number;
  calendarIds: string[];
  followGoogleReminders: boolean;
  showPastEvents: boolean;
  showHolidays: boolean;
  joinButton: boolean;
  joinLeadMinutes: number;

  mediaEnabled: boolean;
  lyricsEnabled: boolean;
  lyricsConsent: boolean;
  lyricsSource: LyricsSource;
  lyricsInNotch: boolean;
  lyricsFolder: string;
  lyricsOffsetMs: number;
  mediaRotate: boolean;
  mediaRotateSec: number;
  mediaRotateHoldSec: number;
  mediaRotateItems: AmbientId[];

  sysNotifEnabled: boolean;
  sysNotifPopup: boolean;
  sysNotifAllPopup: boolean;
  sysNotifApps: string[];
}

export interface SpeedTick {
  down: number;
  up: number;
  sessionRecv: number;
  sessionSent: number;
  todayRecv: number;
  todaySent: number;
  downHigh: boolean;
  upHigh: boolean;
}

export interface SpeedSnapshot {
  tick: SpeedTick;
  downHist: number[];
  upHist: number[];
}

export interface Bucket {
  /** `00`..`21` (daily), `YYYY-MM-DD` (weekly) or `YYYY-MM` (monthly) */
  key: string;
  recv: number;
  sent: number;
  current: boolean;
  apps: string[];
}

export interface UsageReport {
  mode: ReportMode;
  today: string;
  buckets: Bucket[];
  recv: number;
  sent: number;
  sum7: number;
  month: number;
}

export type ActivitySlot = 'primary' | 'none';

export interface Activity {
  id: string;
  source: 'speed' | 'reminder' | 'calendar' | 'tasks' | 'media' | 'timer' | 'system' | 'update' | 'sysnotif';
  kind: string;
  title: string;
  subtitle: string | null;
  startsAt: number | null;
  endsAt: number | null;
  priority: number;
  slot: ActivitySlot;
  popup: boolean;
  popupKey: string;
  expiresAt: number | null;
  artwork: string | null;
  actions: string[];
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  data: any;
  updatedAt: number;
}

export type AttachKind = 'file' | 'folder' | 'link';

export interface Attachment {
  id: number;
  reminderId: number;
  kind: AttachKind;
  /** Absolute path or URL. */
  target: string;
  name: string;
  size: number | null;
  missing: boolean;
}

/** An attachment in the reminder form (saved ones keep their `id`). */
export interface AttachmentDraft {
  kind: AttachKind;
  target: string;
  name?: string | null;
  size?: number | null;
  id?: number | null;
}

export interface Reminder {
  id: number;
  title: string;
  dueAt: number;
  repeat: Repeat;
  done: boolean;
  firedAt: number | null;
  snoozedUntil: number | null;
  createdAt: number;
  attachments: Attachment[];
  /** Google Tasks copy (set while "send to Google Tasks" is on). */
  gtaskId?: string | null;
  gtaskList?: string | null;
  /** Advance reminders (minutes before `dueAt`), sorted unique, at most 5. */
  leads?: number[];
}

export interface GoogleStatus {
  configured: boolean;
  embedded: boolean;
  connected: boolean;
  connecting: boolean;
  email: string | null;
  lastSync: number | null;
  error: string | null;
}

export interface CalEvent {
  id: string;
  title: string;
  start: number;
  end: number;
  allDay: boolean;
  location: string | null;
  /** Optional label such as a course code from iCal `CATEGORIES`. */
  category?: string | null;
  link: string | null;
  joinUrl: string | null;
  joinKind: string | null;
  calendarId: string;
  color: string | null;
  /** From a Google holiday calendar: Agenda only, never alerts. */
  holiday: boolean;
}

export interface CalendarInfo {
  id: string;
  title: string;
  color: string | null;
  primary: boolean;
  holiday: boolean;
  /** Events can be added here (owner / writer). */
  writable: boolean;
  /** Pop-up reminders (minutes before) a new event starts with. */
  defaultReminders: number[];
}

export interface TaskListInfo {
  id: string;
  title: string;
}

export interface TaskItem {
  id: string;
  title: string;
  due: string | null;
  list: string;
  /** Google Tasks list id (to tick it off). */
  listId: string;
  overdue: boolean;
  notes: string;
  /** Finished (only in the Done history). */
  done: boolean;
}

export interface GoogleData {
  events: CalEvent[];
  tasks: TaskItem[];
  calendars: CalendarInfo[];
  taskLists: TaskListInfo[];
}

export interface IcalFeed {
  id: string;
  name: string;
  host: string;
  color: string;
  enabled: boolean;
  /** Custom pop-up reminders in minutes before start (empty = silent unless Join applies). */
  reminders: number[];
  lastSync: number | null;
  eventCount: number;
  error: string | null;
}

export interface IcalData {
  feeds: IcalFeed[];
  events: CalEvent[];
  lastSync: number | null;
}

export interface SysNotifItem {
  id: number;
  appKey: string;
  appId: string;
  appName: string;
  title: string;
  body: string;
  createdAt: number;
  icon: string | null;
  important: boolean;
  running: boolean;
}

export interface SysNotifSnapshot {
  access: 'allowed' | 'denied' | 'unspecified' | 'unsupported' | 'error' | string;
  items: SysNotifItem[];
  error: string | null;
}

export interface RunningApp {
  key: string;
  name: string;
  exe: string;
  hasWindow: boolean;
  running: boolean;
  notifCount: number;
  important: boolean;
  icon: string | null;
}

export interface ReplyResult {
  ok: boolean;
  method: 'toast' | 'action_center' | 'fallback' | string;
  copied: boolean;
  reason: string | null;
}

export interface HomeBgPayload {
  dataUrl: string;
  fileName: string;
  mime: string;
  bytes: number;
}

export interface NotchInfo {
  anchor: Anchor;
  shape: Shape;
  tucked: boolean;
  visible: boolean;
  elevated: boolean;
  autostart: boolean;
  firstRun: boolean;
  shortcutErrors: string[];
  version: string;
  updatedFrom: string | null;
}

export interface HitRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export type RepeatMode = 'none' | 'track' | 'list';

export interface MediaData {
  trackKey: string;
  artist: string;
  album: string;
  app: string;
  playing: boolean;
  positionMs: number;
  durationMs: number;
  positionAt: number;
  shuffle: boolean | null;
  repeat: RepeatMode | null;
  canShuffle: boolean;
  canRepeat: boolean;
  canSeek: boolean;
  volume: number | null;
}

export interface MediaArt {
  key: string;
  url: string | null;
}

export interface LyricsData {
  key: string;
  status: 'off' | 'loading' | 'found' | 'none' | 'error';
  synced: string | null;
  plain: string | null;
  source: string | null;
  instrumental: boolean;
}

export type TimerMode = 'timer' | 'pomodoro';
export type TimerPhase = 'timer' | 'focus' | 'break' | 'long';

export interface TimerView {
  mode: TimerMode;
  phase: TimerPhase;
  active: boolean;
  running: boolean;
  endsAt: number | null;
  remainingMs: number;
  durationMs: number;
  round: number;
  rounds: number;
}

export interface UpdateInfo {
  version: string;
  current: string;
  notes: string;
}

/** Updater state shown in Settings → Umum → Pembaruan. */
export type UpdateStatus = 'idle' | 'checking' | 'latest' | 'available' | 'download' | 'install' | 'error';

export interface Size {
  w: number;
  h: number;
  r: number;
}
