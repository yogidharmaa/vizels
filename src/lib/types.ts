// Shapes shared with the Rust backend (serde camelCase).

export type Lang = 'id' | 'en';
export type SpeedUnit = 'KB/s' | 'MB/s' | 'Kbps' | 'Mbps';
export type Repeat = 'none' | 'daily' | 'weekly' | 'weekdays';
export type Anchor = 'top' | 'bottom';
export type Shape = 'notch' | 'pill';
export type ReportMode = 'daily' | 'weekly' | 'monthly';
/** Dot-scroll pages of the expanded notch. */
export type PageId = 'home' | 'reminders' | 'calendar' | 'media' | 'timer' | 'speed';
export type Position = 'top' | 'top-float' | 'top-right' | 'bottom' | 'free';
export type FaceLeft = 'clockDate' | 'clock' | 'speed' | 'today';
export type FaceRight = 'next' | 'speed' | 'today' | 'none';
export type LyricsSource = 'both' | 'lrclib' | 'local';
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
  edgeGlow: boolean;
  updateAuto: boolean;
  weatherEnabled: boolean;
  weatherAuto: boolean;
  weatherCity: string;
  faceLeft: FaceLeft;
  faceRight: FaceRight;
  pages: PageId[];
  reduceMotion: boolean;

  alertPulse: boolean;
  alertPopup: boolean;
  downWarnVal: number;
  downWarnUnit: SpeedUnit;
  upWarnVal: number;
  upWarnUnit: SpeedUnit;

  reminderWindowsNotify: boolean;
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
  joinButton: boolean;
  joinLeadMinutes: number;

  mediaEnabled: boolean;
  lyricsEnabled: boolean;
  lyricsConsent: boolean;
  lyricsSource: LyricsSource;
  lyricsInNotch: boolean;
  lyricsFolder: string;
  lyricsOffsetMs: number;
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
  source: 'speed' | 'reminder' | 'calendar' | 'tasks' | 'media' | 'timer' | 'system' | 'update';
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
  link: string | null;
  joinUrl: string | null;
  joinKind: string | null;
  calendarId: string;
  color: string | null;
}

export interface CalendarInfo {
  id: string;
  title: string;
  color: string | null;
  primary: boolean;
}

export interface TaskItem {
  id: string;
  title: string;
  due: string | null;
  list: string;
  overdue: boolean;
}

export interface GoogleData {
  events: CalEvent[];
  tasks: TaskItem[];
  calendars: CalendarInfo[];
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
