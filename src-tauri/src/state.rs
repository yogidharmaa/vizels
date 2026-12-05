//! Global application state managed by Tauri (`app.state::<AppState>()`).

use std::sync::{Mutex, RwLock};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tokio::sync::Notify;

use crate::activity::ActivityBus;
use crate::google::GoogleState;
use crate::lyrics::LyricsState;
use crate::media::MediaArt;
use crate::notch::NotchState;
use crate::settings::Settings;
use crate::speed::SpeedShared;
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
    pub bus: ActivityBus,
    pub speed: Mutex<SpeedShared>,
    pub notch: Mutex<NotchState>,
    pub google: Mutex<GoogleState>,
    pub google_wake: Notify,
    pub reminders_wake: Notify,
    pub timer: Mutex<TimerState>,
    pub timer_wake: Notify,
    pub media_art: Mutex<MediaArt>,
    pub lyrics: Mutex<LyricsState>,
    pub persisted: Mutex<Persisted>,
}

impl AppState {
    pub fn init(app: &AppHandle) -> Result<Self, String> {
        let dir = app.path().app_data_dir().map_err(util::err)?;
        std::fs::create_dir_all(&dir).map_err(util::err)?;
        let conn = db::open(&dir.join("vizels.db")).map_err(util::err)?;

        let stored = db::kv_get(&conn, "settings");
        let first_run = stored.is_none();
        let settings = stored
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .unwrap_or_default()
            .sanitize();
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
        let autostart = std::env::args().any(|a| a == "--autostart");

        Ok(Self {
            db: Mutex::new(conn),
            settings: RwLock::new(settings),
            first_run,
            autostart,
            bus: ActivityBus::new(app.clone()),
            speed: Mutex::new(speed),
            notch: Mutex::new(NotchState::default()),
            google: Mutex::new(google),
            google_wake: Notify::new(),
            reminders_wake: Notify::new(),
            timer: Mutex::new(TimerState::default()),
            timer_wake: Notify::new(),
            media_art: Mutex::new(MediaArt::default()),
            lyrics: Mutex::new(LyricsState::default()),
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
