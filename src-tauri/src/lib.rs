//! Vizels (Visor + Bezels) — a multi-purpose notch on the top edge of the
//! Windows screen (Tauri 2): reminders with attachments, Google agenda,
//! music + lyrics, a focus timer and internet speed.
//!
//! Architecture (see README): providers (reminders, Google Calendar / Tasks,
//! media, timer, speed) publish `Activity` items to the event bus; the Svelte
//! UI's Activity Manager decides what the notch shows.

mod activity;
mod attachments;
mod audio;
mod commands;
mod db;
mod google;
mod ical;
mod lyrics;
mod media;
mod notch;
mod reminders;
mod settings;
mod speed;
mod state;
mod sysnotif;
mod timer;
mod tray;
mod updater;
mod util;
mod win;

use std::path::PathBuf;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;

/// Saves everything and exits (tray "Quit", Settings → Quit).
pub(crate) fn quit(app: &AppHandle) {
    speed::flush(app);
    app.state::<AppState>().save_persisted();
    app.exit(0);
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct NoticePayload {
    key: String,
    count: u32,
}

/// One-time import of NetSpeed Monitor V.2/V.3 history (`netspeed_stats.json`).
fn auto_import_v3(app: AppHandle) {
    let _ = std::thread::Builder::new()
        .name("vizels-v3-import".into())
        .spawn(move || {
            std::thread::sleep(Duration::from_secs(5));
            let st = app.state::<AppState>();
            let already = st
                .db
                .lock()
                .ok()
                .and_then(|c| db::kv_get(&c, "v3_imported"))
                .is_some();
            if already {
                return;
            }
            let mut candidates: Vec<PathBuf> = Vec::new();
            if let Some(dir) = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            {
                candidates.push(dir.join("netspeed_stats.json"));
            }
            for p in [
                r"D:\Apps\NetSpeedMonitor\netspeed_stats.json",
                r"D:\vscode\netspeed_stats.json",
                r"D:\vscode\dist\netspeed_stats.json",
            ] {
                candidates.push(PathBuf::from(p));
            }
            let Some(path) = candidates.into_iter().find(|p| p.is_file()) else {
                return;
            };

            if st.first_run {
                if let Some(s) = speed::import_v3_settings(&path, &st.settings()) {
                    if let (Ok(json), Ok(conn)) = (serde_json::to_string(&s), st.db.lock()) {
                        let _ = db::kv_set(&conn, "settings", &json);
                    }
                    if let Ok(mut cur) = st.settings.write() {
                        *cur = s.clone();
                    }
                    let _ = app.emit("settings:changed", &s);
                    notch::reposition(&app);
                }
            }
            match speed::import_v3(&app, &path) {
                Ok(count) => {
                    let _ = app.emit(
                        "notch:notice",
                        NoticePayload {
                            key: "importedV3".into(),
                            count,
                        },
                    );
                }
                Err(e) => eprintln!("[import] {}: {e}", path.display()),
            }
        });
}

/// Keeps the Windows "run at login" entry in line with the setting. It is only written when the toggle
/// changes, so a reinstall / update (or a registration made by another build) could leave it missing or
/// pointing at an old path; writing it again at startup is cheap and repairs that. Dev builds are skipped
/// so `tauri dev` never registers its debug executable.
fn sync_autostart(app: &tauri::AppHandle) {
    use tauri_plugin_autostart::ManagerExt;
    if cfg!(debug_assertions) {
        return;
    }
    if app.state::<AppState>().settings().launch_at_login {
        if let Err(e) = app.autolaunch().enable() {
            eprintln!("[autostart] {e}");
        }
    }
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            notch::show(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
            let state = AppState::init(&handle)?;
            app.manage(state);
            app.manage(updater::Pending::default());
            sync_autostart(&handle);

            notch::init_shortcuts(&handle);
            tray::create(&handle)?;
            notch::setup(&handle)?;
            notch::spawn_pointer_poller(handle.clone());

            speed::spawn(handle.clone());
            reminders::spawn(handle.clone());
            timer::spawn(handle.clone());
            google::spawn(handle.clone());
            ical::spawn(handle.clone());
            media::spawn(handle.clone());
            sysnotif::spawn(handle.clone());
            updater::spawn(handle.clone());
            auto_import_v3(handle);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::notch_set_hit_rects,
            commands::notch_start_drag,
            commands::notch_info,
            commands::shortcuts_pause,
            commands::notch_focus,
            commands::notch_hide,
            commands::app_quit,
            commands::open_url,
            commands::settings_get,
            commands::settings_save,
            commands::speed_snapshot,
            commands::speed_reset_session,
            commands::usage_report,
            commands::export_report_png,
            commands::import_v3_history,
            commands::activities_get,
            commands::activity_action,
            commands::reminders_list,
            commands::reminder_add,
            commands::reminder_update,
            commands::reminder_google,
            commands::reminder_delete,
            commands::reminder_complete,
            commands::reminder_snooze,
            commands::attachment_inspect,
            commands::attachment_pick,
            commands::attachment_open,
            commands::attachment_open_target,
            commands::location_get,
            commands::update_check,
            commands::update_install,
            commands::attachment_reveal,
            commands::attachment_relink,
            commands::attachment_remove,
            commands::google_status,
            commands::google_data,
            commands::google_events_range,
            commands::google_task_done,
            commands::google_task_add,
            commands::google_task_update,
            commands::google_task_delete,
            commands::google_tasks_done,
            commands::google_event_add,
            commands::google_connect,
            commands::google_connect_cancel,
            commands::google_disconnect,
            commands::google_sync_now,
            commands::ical_get,
            commands::ical_add,
            commands::ical_update,
            commands::ical_remove,
            commands::ical_sync_now,
            commands::media_control,
            commands::media_art,
            commands::lyrics_get,
            commands::timer_get,
            commands::timer_start,
            commands::timer_toggle,
            commands::timer_reset,
            commands::timer_add,
            commands::timer_skip,
            commands::sysnotif_get,
            commands::sysnotif_request_access,
            commands::sysnotif_refresh,
            commands::sysnotif_dismiss,
            commands::sysnotif_clear,
            commands::sysnotif_apps,
            commands::sysnotif_focus,
            commands::sysnotif_reply,
            commands::place_name,
            commands::home_bg_get,
            commands::home_bg_pick,
            commands::home_bg_commit,
            commands::home_bg_discard,
            commands::home_bg_clear,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Vizels")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                speed::flush(app);
                app.state::<AppState>().save_persisted();
            }
        });
}
