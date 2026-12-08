// Typed wrappers around Tauri commands and events (names match src-tauri/src/commands.rs).
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  Activity,
  Attachment,
  AttachmentDraft,
  CalEvent,
  GoogleData,
  GoogleStatus,
  HitRect,
  HomeBgPayload,
  IcalData,
  IcalFeed,
  LyricsData,
  MediaArt,
  NotchInfo,
  Reminder,
  Repeat,
  ReplyResult,
  ReportMode,
  RunningApp,
  Settings,
  SpeedSnapshot,
  SysNotifSnapshot,
  TaskItem,
  TimerMode,
  TimerView,
  UpdateInfo,
  UsageReport,
} from './types';

export type MediaAction = 'toggle' | 'next' | 'prev' | 'shuffle' | 'repeat' | 'seek' | 'volume';

export const api = {
  notchSetHitRects: (rects: HitRect[], passive: boolean) =>
    invoke<void>('notch_set_hit_rects', { rects, passive }),
  notchStartDrag: () => invoke<void>('notch_start_drag'),
  notchInfo: () => invoke<NotchInfo>('notch_info'),
  shortcutsPause: (paused: boolean) => invoke<void>('shortcuts_pause', { paused }),
  notchFocus: () => invoke<void>('notch_focus'),
  notchHide: () => invoke<void>('notch_hide'),
  appQuit: () => invoke<void>('app_quit'),
  openUrl: (url: string) => invoke<void>('open_url', { url }),

  settingsGet: () => invoke<Settings>('settings_get'),
  settingsSave: (settings: Settings) => invoke<Settings>('settings_save', { settings }),

  speedSnapshot: () => invoke<SpeedSnapshot>('speed_snapshot'),
  speedResetSession: () => invoke<void>('speed_reset_session'),
  usageReport: (mode: ReportMode) => invoke<UsageReport>('usage_report', { mode }),
  exportReportPng: (dataUrl: string, fileName: string) =>
    invoke<string | null>('export_report_png', { dataUrl, fileName }),
  importV3History: () => invoke<number | null>('import_v3_history'),

  activitiesGet: () => invoke<Activity[]>('activities_get'),
  activityAction: (id: string, action: string) => invoke<void>('activity_action', { id, action }),

  remindersList: () => invoke<Reminder[]>('reminders_list'),
  reminderAdd: (title: string, dueAt: number, repeat: Repeat, attachments: AttachmentDraft[], leads: number[] = []) =>
    invoke<Reminder>('reminder_add', { title, dueAt, repeat, attachments, leads }),
  reminderUpdate: (
    id: number,
    title: string,
    dueAt: number,
    repeat: Repeat,
    attachments: AttachmentDraft[],
    leads: number[] = [],
  ) => invoke<void>('reminder_update', { id, title, dueAt, repeat, attachments, leads }),
  /** Send the reminder to Google Tasks (`on`) or remove its copy there. */
  reminderGoogle: (id: number, on: boolean) => invoke<void>('reminder_google', { id, on }),
  reminderDelete: (id: number) => invoke<void>('reminder_delete', { id }),
  reminderComplete: (id: number) => invoke<void>('reminder_complete', { id }),
  reminderSnooze: (id: number, minutes: number | null = null) => invoke<void>('reminder_snooze', { id, minutes }),

  attachmentInspect: (paths: string[]) => invoke<AttachmentDraft[]>('attachment_inspect', { paths }),
  attachmentPick: (kind: 'file' | 'folder') => invoke<AttachmentDraft[]>('attachment_pick', { kind }),
  attachmentOpen: (id: number, confirmed: boolean) => invoke<void>('attachment_open', { id, confirmed }),
  attachmentOpenTarget: (kind: string, target: string, confirmed: boolean) =>
    invoke<void>('attachment_open_target', { kind, target, confirmed }),
  updateCheck: () => invoke<UpdateInfo | null>('update_check'),
  updateInstall: () => invoke<void>('update_install'),
  /** Windows location as [lat, lon]; rejects when location is off. */
  locationGet: () => invoke<[number, number]>('location_get'),
  placeName: (lat: number, lon: number, lang: string) => invoke<string>('place_name', { lat, lon, lang }),
  attachmentReveal: (id: number) => invoke<void>('attachment_reveal', { id }),
  attachmentRelink: (id: number, kind: string) => invoke<Attachment | null>('attachment_relink', { id, kind }),
  attachmentRemove: (id: number) => invoke<void>('attachment_remove', { id }),

  googleStatus: () => invoke<GoogleStatus>('google_status'),
  googleData: () => invoke<GoogleData>('google_data'),
  /** Events of [from, to) in ms, read on demand (month grid / next weeks). */
  googleEventsRange: (from: number, to: number) => invoke<CalEvent[]>('google_events_range', { from, to }),
  /** Tick a Google task off (or back on). Rejects with `scope` until Google is reconnected. */
  googleTaskDone: (listId: string, taskId: string, done: boolean) =>
    invoke<void>('google_task_done', { listId, taskId, done }),
  /** Add a Google task; `due` = local day `YYYY-MM-DD`. */
  googleTaskAdd: (title: string, due: string | null, listId: string | null = null, notes: string | null = null) =>
    invoke<TaskItem>('google_task_add', { title, due, listId, notes }),
  /** Edit a task; `due` null clears the date. */
  googleTaskUpdate: (listId: string, taskId: string, title: string, due: string | null, notes: string) =>
    invoke<void>('google_task_update', { listId, taskId, title, due, notes }),
  googleTaskDelete: (listId: string, taskId: string) => invoke<void>('google_task_delete', { listId, taskId }),
  /** Tasks finished in the last two weeks. */
  googleTasksDone: () => invoke<TaskItem[]>('google_tasks_done'),
  /**
   * Add a Calendar event (`calendarId` null = primary). Times in ms; all-day `end` is exclusive.
   * `color` is `#RRGGBB` (null = the calendar's colour); `reminders` are pop-ups in minutes
   * before the start (null = the calendar's defaults, `[]` = none).
   */
  googleEventAdd: (
    calendarId: string | null,
    title: string,
    start: number,
    end: number,
    allDay: boolean,
    location: string | null,
    description: string | null,
    color: string | null,
    reminders: number[] | null,
  ) =>
    invoke<CalEvent>('google_event_add', {
      calendarId,
      title,
      start,
      end,
      allDay,
      location,
      description,
      color,
      reminders,
    }),
  googleConnect: () => invoke<GoogleStatus>('google_connect'),
  /** Stops waiting for the browser sign-in (tab closed / changed mind). */
  googleConnectCancel: () => invoke<void>('google_connect_cancel'),
  googleDisconnect: () => invoke<GoogleStatus>('google_disconnect'),
  googleSyncNow: (force: boolean) => invoke<void>('google_sync_now', { force }),

  icalGet: () => invoke<IcalData>('ical_get'),
  icalAdd: (name: string, url: string, color: string | null = null, reminders: number[] | null = null) =>
    invoke<IcalFeed>('ical_add', { name, url, color, reminders }),
  icalUpdate: (
    id: string,
    name: string,
    color: string,
    enabled: boolean,
    reminders: number[],
    url: string | null = null,
  ) => invoke<IcalFeed>('ical_update', { id, name, color, enabled, reminders, url }),
  icalRemove: (id: string) => invoke<void>('ical_remove', { id }),
  icalSyncNow: (force: boolean) => invoke<void>('ical_sync_now', { force }),

  mediaControl: (action: MediaAction, value: number | null = null) =>
    invoke<void>('media_control', { action, value }),
  mediaArt: () => invoke<MediaArt>('media_art'),
  lyricsGet: () => invoke<LyricsData>('lyrics_get'),

  timerGet: () => invoke<TimerView>('timer_get'),
  timerStart: (mode: TimerMode, minutes: number | null) => invoke<TimerView>('timer_start', { mode, minutes }),
  timerToggle: () => invoke<TimerView>('timer_toggle'),
  timerReset: () => invoke<TimerView>('timer_reset'),
  timerAdd: (seconds: number) => invoke<TimerView>('timer_add', { seconds }),
  timerSkip: () => invoke<TimerView>('timer_skip'),

  sysnotifGet: () => invoke<SysNotifSnapshot>('sysnotif_get'),
  sysnotifRequestAccess: () => invoke<SysNotifSnapshot>('sysnotif_request_access'),
  sysnotifRefresh: () => invoke<void>('sysnotif_refresh'),
  sysnotifDismiss: (id: number) => invoke<void>('sysnotif_dismiss', { id }),
  sysnotifClear: () => invoke<void>('sysnotif_clear'),
  sysnotifApps: (includeBackground = false) => invoke<RunningApp[]>('sysnotif_apps', { includeBackground }),
  sysnotifFocus: (appKey: string, appName: string) => invoke<boolean>('sysnotif_focus', { appKey, appName }),
  sysnotifReply: (id: number, appKey: string, sender: string, body: string, text: string) =>
    invoke<ReplyResult>('sysnotif_reply', { id, appKey, sender, body, text }),

  homeBgGet: () => invoke<HomeBgPayload | null>('home_bg_get'),
  homeBgPick: () => invoke<HomeBgPayload | null>('home_bg_pick'),
  homeBgCommit: () => invoke<HomeBgPayload | null>('home_bg_commit'),
  homeBgDiscard: () => invoke<void>('home_bg_discard'),
  homeBgClear: () => invoke<void>('home_bg_clear'),
};

/** Subscribes to a backend event and unwraps its payload. */
export function on<T>(event: string, cb: (payload: T) => void): Promise<UnlistenFn> {
  return listen<T>(event, (e) => cb(e.payload));
}
