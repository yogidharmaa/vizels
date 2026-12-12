//! Global application state managed by Tauri (`app.state::<AppState>()`).

use std::sync::{Mutex, RwLock};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tokio::sync::Notify;

use crate::activity::ActivityBus;
use crate::google::GoogleState;
use crate::ical::IcalState;
use crate::lyrics::LyricsState;
use crate::media::MediaArt;
use crate::notch::NotchState;
use crate::reminders::ReminderAlerts;
use crate::settings::Settings;
use crate::speed::SpeedShared;
use crate::sysnotif::SysNotifState;
use crate::timer::TimerState;
use crate::{db, util};

/// Small bits of state that survive restarts (stored as JSON under `kv.state`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Persisted {
    pub session_recv: u64,
    pub session_sent: u64,
    /// Window position (physical px) for the `free` placement.
    pub home_x: Option<i32>,
    pub home_y: Option<i32>,
}

pub struct AppState {
    pub db: Mutex<Connection>,
    pub settings: RwLock<Settings>,
    /// `true` when no settings were stored yet (first start).
    pub first_run: bool,
    /// Started with `--autostart` (Windows login): skip the splash.
    pub autostart: bool,
    /// Previous version when this startup is the first run after an update (`Some("")` if upgraded from a build before version tracking).
    pub updated_from: Option<String>,
    pub bus: ActivityBus,
    pub speed: Mutex<SpeedShared>,
    pub notch: Mutex<NotchState>,
    pub google: Mutex<GoogleState>,
    pub google_wake: Notify,
    pub ical: Mutex<IcalState>,
    pub ical_wake: Notify,
    pub reminder_alerts: Mutex<ReminderAlerts>,
    pub reminders_wake: Notify,
    pub timer: Mutex<TimerState>,
    pub timer_wake: Notify,
    pub media_art: Mutex<MediaArt>,
    pub lyrics: Mutex<LyricsState>,
    pub sysnotif: Mutex<SysNotifState>,
    pub persisted: Mutex<Persisted>,
}

impl AppState {
    pub fn init(app: &AppHandle) -> Result<Self, String> {
        let dir = app.path().app_data_dir().map_err(util::err)?;
        std::fs::create_dir_all(&dir).map_err(util::err)?;
        let conn = db::open(&dir.join("vizels.db")).map_err(util::err)?;

        let stored = db::kv_get(&conn, "settings");
        let first_run = stored.is_none();
        let current_ver = env!("CARGO_PKG_VERSION");
        let last_ver = db::kv_get(&conn, "last_version");
        let pending_from = db::kv_get(&conn, "pending_update_from");
        let updated_from = detect_updated_from(
            first_run,
            last_ver.as_deref(),
            pending_from.as_deref(),
            current_ver,
        );
        let _ = db::kv_set(&conn, "last_version", current_ver);
        if pending_from.as_deref().map_or(false, |s| !s.is_empty()) {
            let _ = db::kv_set(&conn, "pending_update_from", "");
        }
        let mut settings = stored
            .as_deref()
            .and_then(|s| serde_json::from_str::<Settings>(s).ok())
            .unwrap_or_default()
            .sanitize();
        // One-time addition of the Notifications page for existing installations (user may hide it later).
        if stored.is_some() && db::kv_get(&conn, "notif_page_added").is_none() {
            if !settings.pages.iter().any(|p| p == "notifications") {
                let pos = settings
                    .pages
                    .iter()
                    .position(|p| p == "home")
                    .map(|i| i + 1)
                    .unwrap_or(0);
                settings.pages.insert(pos, "notifications".into());
                if let Ok(json) = serde_json::to_string(&settings) {
                    let _ = db::kv_set(&conn, "settings", &json);
                }
            }
            let _ = db::kv_set(&conn, "notif_page_added", "1");
        } else if first_run {
            let _ = db::kv_set(&conn, "notif_page_added", "1");
        }
        let persisted = db::kv_get(&conn, "state")
            .and_then(|s| serde_json::from_str::<Persisted>(&s).ok())
            .unwrap_or_default();

        let (day, _) = util::day_hour_now();
        let (today_recv, today_sent) = db::day_totals(&conn, &day).unwrap_or((0, 0));
        let speed = SpeedShared::new(
            day,
            today_recv,
            today_sent,
            persisted.session_recv,
            persisted.session_sent,
        );
        let google = GoogleState::load(&conn);
        let ical = IcalState::load(&conn);
        let autostart = std::env::args().any(|a| a == "--autostart");

        Ok(Self {
            db: Mutex::new(conn),
            settings: RwLock::new(settings),
            first_run,
            autostart,
            updated_from,
            bus: ActivityBus::new(app.clone()),
            speed: Mutex::new(speed),
            notch: Mutex::new(NotchState::default()),
            google: Mutex::new(google),
            google_wake: Notify::new(),
            ical: Mutex::new(ical),
            ical_wake: Notify::new(),
            reminder_alerts: Mutex::new(ReminderAlerts::default()),
            reminders_wake: Notify::new(),
            timer: Mutex::new(TimerState::default()),
            timer_wake: Notify::new(),
            media_art: Mutex::new(MediaArt::default()),
            lyrics: Mutex::new(LyricsState::default()),
            sysnotif: Mutex::new(SysNotifState::default()),
            persisted: Mutex::new(persisted),
        })
    }

    pub fn settings(&self) -> Settings {
        self.settings.read().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn save_persisted(&self) {
        let Ok(p) = self.persisted.lock().map(|p| p.clone()) else {
            return;
        };
        if let (Ok(json), Ok(conn)) = (serde_json::to_string(&p), self.db.lock()) {
            let _ = db::kv_set(&conn, "state", &json);
        }
    }
}

fn parse_semver(v: &str) -> Option<(u32, u32, u32)> {
    let clean = v.trim().trim_start_matches('v');
    let mut parts = clean.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.split('-').next()?.parse().ok()?;
    Some((major, minor, patch))
}

/// Decides whether this launch is the first startup after upgrading to `current`.
/// Returns `Some(previous_version)` (empty when upgrading from an older build that
/// didn't store `last_version` yet), or `None` on fresh installs and normal restarts.
fn detect_updated_from(
    first_run: bool,
    last_version: Option<&str>,
    pending_from: Option<&str>,
    current: &str,
) -> Option<String> {
    if first_run {
        return None;
    }
    let cur = current.trim().trim_start_matches('v');
    if let Some(p) = pending_from.map(str::trim).filter(|s| !s.is_empty()) {
        let p = p.trim_start_matches('v');
        if p != cur {
            return Some(p.to_string());
        }
    }
    match last_version.map(str::trim).filter(|s| !s.is_empty()) {
        None => Some(String::new()),
        Some(prev) => {
            let prev = prev.trim_start_matches('v');
            if prev == cur {
                return None;
            }
            match (parse_semver(prev), parse_semver(cur)) {
                (Some(a), Some(b)) if b > a => Some(prev.to_string()),
                (Some(_), Some(_)) => None,
                _ => Some(prev.to_string()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::detect_updated_from;

    #[test]
    fn detects_updates_cleanly() {
        assert_eq!(detect_updated_from(true, None, None, "1.1.1"), None);
        assert_eq!(detect_updated_from(false, None, None, "1.1.1"), Some(String::new()));
        assert_eq!(detect_updated_from(false, Some("1.1.0"), None, "1.1.1"), Some("1.1.0".into()));
        assert_eq!(detect_updated_from(false, Some("1.1.1"), None, "1.1.1"), None);
        assert_eq!(detect_updated_from(false, Some("1.2.0"), None, "1.1.1"), None);
        assert_eq!(detect_updated_from(false, Some("1.1.1"), Some("1.1.0"), "1.1.1"), Some("1.1.0".into()));
    }
}
