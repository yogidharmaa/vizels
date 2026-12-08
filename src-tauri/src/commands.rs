//! Tauri commands called from the Svelte UI via `invoke()`.
//! JS uses camelCase argument names (e.g. `dueAt`); Tauri maps them to snake_case.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::activity::Activity;
use crate::attachments::{self, Attachment, AttachmentDraft};
use crate::google::{self, GoogleData, GoogleStatus};
use crate::ical::{self, IcalData, IcalFeed};
use crate::lyrics::{self, LyricsPayload};
use crate::media::{self, MediaArt};
use crate::notch::{self, HitRect, NotchInfo};
use crate::reminders::{self, Reminder};
use crate::settings::Settings;
use crate::speed::{self, SpeedSnapshot, UsageReport};
use crate::state::AppState;
use crate::sysnotif::{self, ReplyResult, RunningApp, SysNotifSnapshot};
use crate::timer::{self, TimerView};
use crate::{db, updater, util, win};

/// File dialogs are owned by the notch: it is always on top, so an unowned
/// dialog could open underneath it.
fn file_dialog(app: &AppHandle) -> tauri_plugin_dialog::FileDialogBuilder<tauri::Wry> {
    let builder = app.dialog().file();
    match app.get_webview_window(notch::LABEL) {
        Some(window) => builder.set_parent(&window),
        None => builder,
    }
}

// ------------------------------------------------------------------ notch

#[tauri::command]
pub fn notch_set_hit_rects(app: AppHandle, rects: Vec<HitRect>, passive: bool) {
    notch::set_hit_rects(&app, rects, passive);
}

#[tauri::command]
pub fn notch_start_drag(app: AppHandle) -> Result<(), String> {
    notch::start_drag(&app)
}

#[tauri::command]
pub fn notch_info(app: AppHandle) -> NotchInfo {
    notch::info(&app)
}

/// The Settings shortcut recorder releases the global shortcuts while it
/// listens, so the keys reach the window (and nothing fires meanwhile).
#[tauri::command]
pub fn shortcuts_pause(app: AppHandle, paused: bool) {
    notch::pause_shortcuts(&app, paused);
}

#[tauri::command]
pub fn notch_focus(app: AppHandle) {
    notch::focus(&app);
}

#[tauri::command]
pub fn notch_hide(app: AppHandle) {
    notch::hide(&app);
}

#[tauri::command]
pub fn app_quit(app: AppHandle) {
    crate::quit(&app);
}

#[tauri::command]
pub fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    /// Windows Settings pages the UI may open (nothing else outside the web).
    const SETTINGS_PAGES: [&str; 2] = [
        "ms-settings:privacy-location",
        "ms-settings:privacy-notifications",
    ];
    if !(url.starts_with("https://") || url.starts_with("http://") || SETTINGS_PAGES.contains(&url.as_str())) {
        return Err("bad_url".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(util::err)
}

// ------------------------------------------------------------------ settings

#[tauri::command]
pub fn settings_get(state: State<'_, AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
pub fn settings_save(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<Settings, String> {
    let new = settings.sanitize();
    let old = state.settings();
    {
        let json = serde_json::to_string(&new).map_err(util::err)?;
        let conn = state.db.lock().map_err(util::err)?;
        db::kv_set(&conn, "settings", &json).map_err(util::err)?;
    }
    if let Ok(mut s) = state.settings.write() {
        *s = new.clone();
    }

    if new.launch_at_login != old.launch_at_login {
        let manager = app.autolaunch();
        let result = if new.launch_at_login {
            manager.enable()
        } else {
            manager.disable()
        };
        if let Err(e) = result {
            eprintln!("[autostart] {e}");
        }
    }
    if new.position != old.position {
        if new.position == "free" {
            notch::remember_current_position(&app);
        }
        notch::reposition(&app);
    }
    if new.shortcut_quick != old.shortcut_quick {
        notch::apply_shortcuts(&app);
    }
    let google_changed = new.google_client_id != old.google_client_id
        || new.google_client_secret != old.google_client_secret
        || new.calendar_enabled != old.calendar_enabled
        || new.tasks_enabled != old.tasks_enabled
        || new.calendar_ids != old.calendar_ids
        || new.show_holidays != old.show_holidays
        || new.follow_google_reminders != old.follow_google_reminders
        || new.calendar_lead_minutes != old.calendar_lead_minutes;
    if google_changed {
        state.google_wake.notify_one();
    }
    if !new.calendar_enabled {
        state.bus.remove_prefix("cal:");
    }
    if new.calendar_enabled != old.calendar_enabled {
        ical::emit_data(&app);
        if new.calendar_enabled {
            state.ical_wake.notify_one();
            google::check_calendar_alerts(&app);
        }
    }
    if !new.media_enabled {
        state.bus.remove("media");
    }
    let lyrics_changed = new.lyrics_enabled != old.lyrics_enabled
        || new.lyrics_consent != old.lyrics_consent
        || new.lyrics_source != old.lyrics_source
        || new.lyrics_folder != old.lyrics_folder
        || new.media_enabled != old.media_enabled;
    if lyrics_changed {
        lyrics::refresh(&app);
    }
    if new.reminder_lead_popup != old.reminder_lead_popup {
        state.reminders_wake.notify_one();
    }
    let sysnotif_changed = new.sys_notif_enabled != old.sys_notif_enabled
        || new.sys_notif_popup != old.sys_notif_popup
        || new.sys_notif_all_popup != old.sys_notif_all_popup
        || new.sys_notif_apps != old.sys_notif_apps;
    if sysnotif_changed {
        sysnotif::retag(&app);
    }
    let _ = app.emit("settings:changed", &new);
    google::emit_status(&app);
    Ok(new)
}

// ------------------------------------------------------------------ speed

#[tauri::command]
pub fn speed_snapshot(app: AppHandle) -> Result<SpeedSnapshot, String> {
    speed::snapshot(&app).ok_or_else(|| "unavailable".to_string())
}

#[tauri::command]
pub fn speed_reset_session(app: AppHandle) {
    speed::reset_session(&app);
}

#[tauri::command]
pub async fn usage_report(app: AppHandle, mode: String) -> Result<UsageReport, String> {
    speed::report(&app, &mode)
}

/// Saves the PNG rendered by the UI (data URL) through a native "Save as" dialog.
#[tauri::command]
pub async fn export_report_png(
    app: AppHandle,
    data_url: String,
    file_name: String,
) -> Result<Option<String>, String> {
    let b64 = data_url
        .split_once(',')
        .map(|(_, b)| b.to_string())
        .ok_or_else(|| "bad_data".to_string())?;
    let bytes = STANDARD.decode(b64.as_bytes()).map_err(util::err)?;
    let picked = file_dialog(&app)
        .add_filter("PNG Image", &["png"])
        .set_file_name(file_name)
        .blocking_save_file();
    let Some(file) = picked else { return Ok(None) };
    let mut path = file.into_path().map_err(util::err)?;
    if path.extension().is_none() {
        path.set_extension("png");
    }
    std::fs::write(&path, &bytes).map_err(util::err)?;
    Ok(Some(path.display().to_string()))
}

/// Lets the user pick a `netspeed_stats.json` from NetSpeed Monitor V.2/V.3.
#[tauri::command]
pub async fn import_v3_history(app: AppHandle) -> Result<Option<u32>, String> {
    let picked = file_dialog(&app)
        .add_filter("NetSpeed Monitor JSON", &["json"])
        .blocking_pick_file();
    let Some(file) = picked else { return Ok(None) };
    let path = file.into_path().map_err(util::err)?;
    speed::import_v3(&app, &path).map(Some)
}

// ------------------------------------------------------------------ activities

#[tauri::command]
pub fn activities_get(state: State<'_, AppState>) -> Vec<Activity> {
    state.bus.snapshot()
}

#[tauri::command]
pub async fn activity_action(app: AppHandle, id: String, action: String) -> Result<(), String> {
    if let Some(rest) = id.strip_prefix("reminder-lead:") {
        let rid: i64 = rest.parse().map_err(util::err)?;
        return match action.as_str() {
            "done" => reminders::complete(&app, rid),
            _ => {
                reminders::dismiss_lead(&app, rid);
                Ok(())
            }
        };
    }
    if let Some(rest) = id.strip_prefix("reminder:") {
        let rid: i64 = rest.parse().map_err(util::err)?;
        return match action.as_str() {
            "done" => reminders::complete(&app, rid),
            "snooze" => reminders::snooze(&app, rid, None),
            _ => Ok(()),
        };
    }
    if id.starts_with("cal:") {
        return match action.as_str() {
            "join" => google::join(&app, &id),
            "open" => google::open_event(&app, &id),
            _ => {
                google::dismiss(&app, &id);
                Ok(())
            }
        };
    }
    if id.starts_with("timer:") {
        return timer::action(&app, &id, &action);
    }
    if id == "media" {
        let act = action.clone();
        let handle = app.clone();
        return tauri::async_runtime::spawn_blocking(move || media::control(&handle, &act, None))
            .await
            .map_err(util::err)?;
    }
    if id.starts_with("sysnotif:") {
        return sysnotif::act(&app, &id, &action);
    }
    // Speed alerts, Google re-auth notice, …: dismissing just removes them.
    app.state::<AppState>().bus.remove(&id);
    Ok(())
}

// ------------------------------------------------------------------ reminders

#[tauri::command]
pub fn reminders_list(app: AppHandle) -> Result<Vec<Reminder>, String> {
    reminders::list(&app)
}

#[tauri::command]
pub fn reminder_add(
    app: AppHandle,
    title: String,
    due_at: i64,
    repeat: String,
    attachments: Vec<AttachmentDraft>,
    leads: Option<Vec<i64>>,
) -> Result<Reminder, String> {
    reminders::add(
        &app,
        &title,
        due_at,
        &repeat,
        &attachments,
        leads.as_deref().unwrap_or(&[]),
    )
}

#[tauri::command]
pub fn reminder_update(
    app: AppHandle,
    id: i64,
    title: String,
    due_at: i64,
    repeat: String,
    attachments: Vec<AttachmentDraft>,
    leads: Option<Vec<i64>>,
) -> Result<(), String> {
    reminders::update(
        &app,
        id,
        &title,
        due_at,
        &repeat,
        &attachments,
        leads.as_deref().unwrap_or(&[]),
    )
}

/// Form: send the reminder to Google Tasks (`on`) or take it back out.
#[tauri::command]
pub async fn reminder_google(app: AppHandle, id: i64, on: bool) -> Result<(), String> {
    reminders::google_sync(&app, id, on).await
}

#[tauri::command]
pub fn reminder_delete(app: AppHandle, id: i64) -> Result<(), String> {
    reminders::delete(&app, id)
}

#[tauri::command]
pub fn reminder_complete(app: AppHandle, id: i64) -> Result<(), String> {
    reminders::complete(&app, id)
}

#[tauri::command]
pub fn reminder_snooze(app: AppHandle, id: i64, minutes: Option<u32>) -> Result<(), String> {
    reminders::snooze(&app, id, minutes)
}

// ------------------------------------------------------------------ attachments

/// Name / size / kind of dropped paths, for the form preview.
#[tauri::command]
pub fn attachment_inspect(paths: Vec<String>) -> Vec<AttachmentDraft> {
    attachments::inspect(paths)
}

/// Native picker: `file` (several) or `folder`.
#[tauri::command]
pub async fn attachment_pick(app: AppHandle, kind: String) -> Result<Vec<AttachmentDraft>, String> {
    let dialog = file_dialog(&app);
    let paths: Vec<String> = if kind == "folder" {
        match dialog.blocking_pick_folder() {
            Some(p) => vec![p.into_path().map_err(util::err)?.display().to_string()],
            None => Vec::new(),
        }
    } else {
        match dialog.blocking_pick_files() {
            Some(list) => {
                let mut out = Vec::new();
                for p in list {
                    out.push(p.into_path().map_err(util::err)?.display().to_string());
                }
                out
            }
            None => Vec::new(),
        }
    };
    Ok(attachments::inspect(paths))
}

#[tauri::command]
pub fn attachment_open(app: AppHandle, id: i64, confirmed: bool) -> Result<(), String> {
    attachments::open(&app, id, confirmed)
}

/// Looks for a newer Vizels on GitHub Releases (`None` = up to date).
#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<Option<updater::UpdateInfo>, String> {
    updater::check(&app).await
}

/// Downloads and installs the update; Vizels closes and reopens itself.
#[tauri::command]
pub async fn update_install(app: AppHandle) -> Result<(), String> {
    updater::install(&app).await
}

/// Windows location (for the weather), or an error so the UI falls back to
/// an IP-based guess.
#[tauri::command]
pub async fn location_get() -> Result<(f64, f64), String> {
    tauri::async_runtime::spawn_blocking(win::locate)
        .await
        .map_err(|e| e.to_string())?
}

/// Opens an attachment that is still in the reminder form (not saved yet).
#[tauri::command]
pub fn attachment_open_target(
    app: AppHandle,
    kind: String,
    target: String,
    confirmed: bool,
) -> Result<(), String> {
    attachments::open_target(&app, &kind, &target, confirmed)
}

#[tauri::command]
pub fn attachment_reveal(app: AppHandle, id: i64) -> Result<(), String> {
    attachments::reveal(&app, id)
}

/// "Find again": the user picks the new location of a missing file / folder.
#[tauri::command]
pub async fn attachment_relink(
    app: AppHandle,
    id: i64,
    kind: String,
) -> Result<Option<Attachment>, String> {
    let dialog = file_dialog(&app);
    let picked = if kind == "folder" {
        dialog.blocking_pick_folder()
    } else {
        dialog.blocking_pick_file()
    };
    let Some(file) = picked else { return Ok(None) };
    let path = file.into_path().map_err(util::err)?.display().to_string();
    let updated = attachments::relink(&app, id, &path)?;
    let _ = app.emit("reminders:changed", ());
    Ok(Some(updated))
}

#[tauri::command]
pub fn attachment_remove(app: AppHandle, id: i64) -> Result<(), String> {
    attachments::remove(&app, id)?;
    let _ = app.emit("reminders:changed", ());
    Ok(())
}

// ------------------------------------------------------------------ google

#[tauri::command]
pub fn google_status(app: AppHandle) -> GoogleStatus {
    google::status(&app)
}

#[tauri::command]
pub fn google_data(app: AppHandle) -> GoogleData {
    google::data(&app)
}

/// Agenda → another week / month: events of `[from, to)` (ms), read on demand.
#[tauri::command]
pub async fn google_events_range(
    app: AppHandle,
    from: i64,
    to: i64,
) -> Result<Vec<google::CalEvent>, String> {
    google::events_range(&app, from, to).await
}

/// Panel: tick a Google task off (`done`) or back on.
#[tauri::command]
pub async fn google_task_done(
    app: AppHandle,
    list_id: String,
    task_id: String,
    done: bool,
) -> Result<(), String> {
    google::task_set_done(&app, &list_id, &task_id, done).await
}

/// Panel: add a Google task (`due` = local day `YYYY-MM-DD`, optional).
#[tauri::command]
pub async fn google_task_add(
    app: AppHandle,
    title: String,
    due: Option<String>,
    list_id: Option<String>,
    notes: Option<String>,
) -> Result<google::TaskItem, String> {
    google::task_add(&app, &title, due.as_deref(), list_id.as_deref(), notes.as_deref()).await
}

/// Panel: edit a task (`due` None clears the date).
#[tauri::command]
pub async fn google_task_update(
    app: AppHandle,
    list_id: String,
    task_id: String,
    title: String,
    due: Option<String>,
    notes: String,
) -> Result<(), String> {
    google::task_update(&app, &list_id, &task_id, &title, due.as_deref(), &notes).await
}

/// Panel: delete a task.
#[tauri::command]
pub async fn google_task_delete(app: AppHandle, list_id: String, task_id: String) -> Result<(), String> {
    google::task_remove(&app, &list_id, &task_id).await
}

/// Panel: tasks finished in the last two weeks.
#[tauri::command]
pub async fn google_tasks_done(app: AppHandle) -> Result<Vec<google::TaskItem>, String> {
    google::tasks_done(&app).await
}

/// Panel: add a Calendar event (`calendar_id` None = primary).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn google_event_add(
    app: AppHandle,
    calendar_id: Option<String>,
    title: String,
    start: i64,
    end: i64,
    all_day: bool,
    location: Option<String>,
    description: Option<String>,
    color: Option<String>,
    reminders: Option<Vec<i64>>,
) -> Result<google::CalEvent, String> {
    google::event_add(
        &app,
        calendar_id.as_deref(),
        &title,
        start,
        end,
        all_day,
        location.as_deref(),
        description.as_deref(),
        color.as_deref(),
        reminders.as_deref(),
    )
    .await
}

#[tauri::command]
pub async fn google_connect(app: AppHandle) -> Result<GoogleStatus, String> {
    google::connect(app).await
}

/// "Batal" while the sign-in waits for the browser (tab closed, changed mind).
#[tauri::command]
pub fn google_connect_cancel(app: AppHandle) {
    google::cancel_connect(&app);
}

#[tauri::command]
pub async fn google_disconnect(app: AppHandle) -> Result<GoogleStatus, String> {
    google::disconnect(app).await
}

#[tauri::command]
pub fn google_sync_now(app: AppHandle, force: bool) {
    google::sync_now(&app, force);
}

// ------------------------------------------------------------------ ical

#[tauri::command]
pub fn ical_get(app: AppHandle) -> IcalData {
    ical::data(&app)
}

#[tauri::command]
pub async fn ical_add(
    app: AppHandle,
    name: String,
    url: String,
    color: Option<String>,
    reminders: Option<Vec<i64>>,
) -> Result<IcalFeed, String> {
    ical::add_feed(&app, &name, &url, color.as_deref(), reminders.as_deref()).await
}

#[tauri::command]
pub async fn ical_update(
    app: AppHandle,
    id: String,
    name: String,
    color: String,
    enabled: bool,
    reminders: Vec<i64>,
    url: Option<String>,
) -> Result<IcalFeed, String> {
    ical::update_feed(&app, &id, &name, &color, enabled, &reminders, url.as_deref()).await
}

#[tauri::command]
pub fn ical_remove(app: AppHandle, id: String) -> Result<(), String> {
    ical::remove_feed(&app, &id)
}

#[tauri::command]
pub fn ical_sync_now(app: AppHandle, force: bool) {
    ical::sync_now(&app, force);
}

// ------------------------------------------------------------------ media & lyrics

#[tauri::command]
pub async fn media_control(
    app: AppHandle,
    action: String,
    value: Option<f64>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || media::control(&app, &action, value))
        .await
        .map_err(util::err)?
}

#[tauri::command]
pub fn media_art(app: AppHandle) -> MediaArt {
    media::art(&app)
}

#[tauri::command]
pub fn lyrics_get(app: AppHandle) -> LyricsPayload {
    lyrics::current(&app)
}

// ------------------------------------------------------------------ timer

#[tauri::command]
pub fn timer_get(app: AppHandle) -> TimerView {
    timer::get(&app)
}

#[tauri::command]
pub fn timer_start(app: AppHandle, mode: String, minutes: Option<f64>) -> Result<TimerView, String> {
    timer::start(&app, &mode, minutes)
}

#[tauri::command]
pub fn timer_toggle(app: AppHandle) -> Result<TimerView, String> {
    timer::toggle(&app)
}

#[tauri::command]
pub fn timer_reset(app: AppHandle) -> Result<TimerView, String> {
    timer::reset(&app)
}

#[tauri::command]
pub fn timer_add(app: AppHandle, seconds: i64) -> Result<TimerView, String> {
    timer::add(&app, seconds)
}

#[tauri::command]
pub fn timer_skip(app: AppHandle) -> Result<TimerView, String> {
    timer::skip(&app)
}

// ------------------------------------------------------------------ system notifications

#[tauri::command]
pub fn sysnotif_get(app: AppHandle) -> SysNotifSnapshot {
    sysnotif::snapshot(&app)
}

#[tauri::command]
pub async fn sysnotif_request_access(app: AppHandle) -> Result<SysNotifSnapshot, String> {
    tauri::async_runtime::spawn_blocking(move || sysnotif::request_access(&app))
        .await
        .map_err(util::err)?
}

#[tauri::command]
pub fn sysnotif_refresh(app: AppHandle) {
    sysnotif::refresh_now(&app);
}

#[tauri::command]
pub async fn sysnotif_dismiss(app: AppHandle, id: u32) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || sysnotif::dismiss(&app, id))
        .await
        .map_err(util::err)?
}

#[tauri::command]
pub async fn sysnotif_clear(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || sysnotif::clear_all(&app))
        .await
        .map_err(util::err)?
}

#[tauri::command]
pub async fn sysnotif_apps(
    app: AppHandle,
    include_background: Option<bool>,
) -> Result<Vec<RunningApp>, String> {
    let bg = include_background.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || sysnotif::running_apps(&app, bg))
        .await
        .map_err(util::err)
}

#[tauri::command]
pub async fn sysnotif_focus(app_key: String, app_name: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || sysnotif::focus_app(&app_key, &app_name))
        .await
        .map_err(util::err)
}

#[tauri::command]
pub async fn sysnotif_reply(
    app: AppHandle,
    id: u32,
    app_key: String,
    sender: String,
    body: Option<String>,
    text: String,
) -> Result<ReplyResult, String> {
    let b = body.unwrap_or_default();
    tauri::async_runtime::spawn_blocking(move || {
        sysnotif::reply_notification(&app, id, &app_key, &sender, &b, &text)
    })
    .await
    .map_err(util::err)?
}
