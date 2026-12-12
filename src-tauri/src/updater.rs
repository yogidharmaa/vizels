//! In-app updates from GitHub Releases.
//!
//! Each release built by `.github/workflows/release.yml` carries a signed
//! installer and `latest.json`; `tauri-plugin-updater` reads that file from the
//! endpoint in `tauri.conf.json` and only installs what the public key there
//! verifies. On Windows the installer runs in passive mode: Vizels closes,
//! the new version is installed and opened again.
//!
//! Checks: 45 s after start, then every 6 hours (Settings → Umum can turn this
//! off), plus "Cek sekarang" in Settings. A newer version pops up once per
//! version as the `update` activity (Pasang / Nanti).

use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::activity::Activity;
use crate::state::AppState;

const FIRST_CHECK: Duration = Duration::from_secs(45);
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);
const TIMEOUT: Duration = Duration::from_secs(30);
pub const ACTIVITY_ID: &str = "update";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub current: String,
    /// Release notes (may be empty).
    pub notes: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressPayload {
    /// `download` | `install` | `error`
    phase: &'static str,
    /// 0–100, or -1 when the size is unknown.
    percent: i32,
    error: Option<String>,
}

/// The update found by the last check (kept so "Pasang" does not ask again).
#[derive(Default)]
pub struct Pending(pub Mutex<Option<Update>>);

pub fn current_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

fn info_of(u: &Update) -> UpdateInfo {
    UpdateInfo {
        version: u.version.trim_start_matches('v').to_string(),
        current: current_version(),
        notes: u.body.clone().unwrap_or_default().trim().to_string(),
    }
}

/// Asks GitHub for a newer version. `Ok(None)` = already up to date.
pub async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    let updater = app
        .updater_builder()
        .timeout(TIMEOUT)
        .build()
        .map_err(|e| e.to_string())?;
    let found = updater.check().await.map_err(|e| e.to_string())?;
    let info = found.as_ref().map(info_of);
    if let Ok(mut p) = app.state::<Pending>().0.lock() {
        *p = found;
    }
    Ok(info)
}

/// Downloads and installs the pending update (checking first if needed).
/// On Windows the app exits while the installer runs, then starts again.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let pending = app.state::<Pending>().0.lock().ok().and_then(|p| p.clone());
    let update = match pending {
        Some(u) => u,
        None => {
            check(app).await?;
            app.state::<Pending>()
                .0
                .lock()
                .ok()
                .and_then(|p| p.clone())
                .ok_or_else(|| "no_update".to_string())?
        }
    };
    app.state::<AppState>().bus.remove(ACTIVITY_ID);

    let emitter = app.clone();
    let mut got: u64 = 0;
    let mut last = -2;
    let finished = app.clone();
    let result = update
        .download_and_install(
            move |chunk, total| {
                got += chunk as u64;
                let percent = match total {
                    Some(t) if t > 0 => ((got.saturating_mul(100)) / t).min(100) as i32,
                    _ => -1,
                };
                if percent != last {
                    last = percent;
                    let _ = emitter.emit(
                        "update:progress",
                        ProgressPayload { phase: "download", percent, error: None },
                    );
                }
            },
            move || {
                // Record the version we are leaving so the first boot of the new version
                // can show a "Successfully updated" toast even if it shares a dev DB.
                if let Ok(conn) = finished.state::<AppState>().db.lock() {
                    let _ = crate::db::kv_set(&conn, "pending_update_from", &current_version());
                }
                let _ = finished.emit(
                    "update:progress",
                    ProgressPayload { phase: "install", percent: 100, error: None },
                );
            },
        )
        .await;
    if let Err(e) = result {
        if let Ok(conn) = app.state::<AppState>().db.lock() {
            let _ = crate::db::kv_set(&conn, "pending_update_from", "");
        }
        let msg = e.to_string();
        let _ = app.emit(
            "update:progress",
            ProgressPayload { phase: "error", percent: 0, error: Some(msg.clone()) },
        );
        return Err(msg);
    }
    // Windows exits during install; elsewhere start the new version now.
    app.restart();
}

fn announce(app: &AppHandle, info: &UpdateInfo) {
    let mut a = Activity::new(ACTIVITY_ID, "update", "available", &info.version);
    a.priority = 65;
    a.popup = true;
    // Pops once per version; "Nanti" keeps it quiet until the next version.
    a.popup_key = info.version.clone();
    a.actions = vec!["install".into(), "dismiss".into()];
    a.data = serde_json::json!({ "version": info.version, "current": info.current, "notes": info.notes });
    app.state::<AppState>().bus.upsert(a);
}

/// Background checks (release builds only: a dev build has nothing to update).
pub fn spawn(app: AppHandle) {
    if cfg!(debug_assertions) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        let mut announced = String::new();
        loop {
            if app.state::<AppState>().settings().update_auto {
                match check(&app).await {
                    Ok(Some(info)) if info.version != announced => {
                        announce(&app, &info);
                        announced = info.version;
                    }
                    Ok(_) => {}
                    // Offline, or no release published yet: try again later.
                    Err(e) => eprintln!("[update] {e}"),
                }
            }
            tokio::time::sleep(EVERY).await;
        }
    });
}
