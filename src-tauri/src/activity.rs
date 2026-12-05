//! The event bus that every provider publishes to.
//!
//! Providers (speed, reminders, calendar, tasks, media) describe what they
//! want to show as an [`Activity`]. The bus keeps a snapshot and forwards
//! changes to the UI (`activity:upsert` / `activity:remove`), where the
//! Activity Manager decides what the notch shows.

use std::collections::HashMap;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::util;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    /// Stable id, e.g. `reminder:12`, `cal:<eventId>`, `media`, `speed-alert:down`.
    pub id: String,
    /// `speed` | `reminder` | `calendar` | `tasks` | `media` | `timer` | `system` | `update`
    pub source: String,
    /// Provider-specific state: `due`, `upcoming`, `soon`, `start`, `playing`, `alert`…
    pub kind: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub starts_at: Option<i64>,
    pub ends_at: Option<i64>,
    /// Higher wins. Reminder due 100 · timer done 95 · calendar 90 · speed alert 80 ·
    /// Google re-auth 70 · update 65 · upcoming reminder 60 · media 40 (paused 38).
    pub priority: i32,
    /// `primary` (may own the resting notch) or `none` (pop-up / pages only).
    pub slot: String,
    /// Pop the notch open when first seen (per `popup_key`).
    pub popup: bool,
    pub popup_key: String,
    pub expires_at: Option<i64>,
    /// Image as a `data:` URL (unused for media: art travels as `media:art`).
    pub artwork: Option<String>,
    /// Action ids the UI renders as buttons (`done`, `snooze`, `open`, `dismiss`, `toggle`…).
    pub actions: Vec<String>,
    /// Free-form payload for the module UI.
    pub data: serde_json::Value,
    pub updated_at: i64,
}

impl Activity {
    pub fn new(id: &str, source: &str, kind: &str, title: &str) -> Self {
        Self {
            id: id.to_string(),
            source: source.to_string(),
            kind: kind.to_string(),
            title: title.to_string(),
            subtitle: None,
            starts_at: None,
            ends_at: None,
            priority: 0,
            slot: "none".to_string(),
            popup: false,
            popup_key: String::new(),
            expires_at: None,
            artwork: None,
            actions: Vec::new(),
            data: serde_json::Value::Null,
            updated_at: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
struct RemovePayload {
    id: String,
}

pub struct ActivityBus {
    app: AppHandle,
    map: Mutex<HashMap<String, Activity>>,
}

impl ActivityBus {
    pub fn new(app: AppHandle) -> Self {
        Self {
            app,
            map: Mutex::new(HashMap::new()),
        }
    }

    /// Inserts or replaces an activity. Emits only when something changed.
    pub fn upsert(&self, mut activity: Activity) {
        let changed = {
            let Ok(mut map) = self.map.lock() else { return };
            let same = match map.get(&activity.id) {
                Some(old) => {
                    let mut probe = activity.clone();
                    probe.updated_at = old.updated_at;
                    *old == probe
                }
                None => false,
            };
            if same {
                false
            } else {
                activity.updated_at = util::now_ms();
                map.insert(activity.id.clone(), activity.clone());
                true
            }
        };
        if changed {
            let _ = self.app.emit("activity:upsert", &activity);
        }
    }

    pub fn remove(&self, id: &str) {
        let existed = match self.map.lock() {
            Ok(mut map) => map.remove(id).is_some(),
            Err(_) => false,
        };
        if existed {
            let _ = self
                .app
                .emit("activity:remove", RemovePayload { id: id.to_string() });
        }
    }

    pub fn remove_prefix(&self, prefix: &str) {
        let ids: Vec<String> = match self.map.lock() {
            Ok(map) => map
                .keys()
                .filter(|k| k.starts_with(prefix))
                .cloned()
                .collect(),
            Err(_) => Vec::new(),
        };
        for id in ids {
            self.remove(&id);
        }
    }

    pub fn get(&self, id: &str) -> Option<Activity> {
        self.map.lock().ok().and_then(|m| m.get(id).cloned())
    }

    pub fn snapshot(&self) -> Vec<Activity> {
        self.map
            .lock()
            .map(|m| m.values().cloned().collect())
            .unwrap_or_default()
    }

    /// Removes transient activities whose `expires_at` has passed.
    pub fn purge_expired(&self, now: i64) {
        let ids: Vec<String> = match self.map.lock() {
            Ok(map) => map
                .values()
                .filter(|a| a.expires_at.map_or(false, |t| t <= now))
                .map(|a| a.id.clone())
                .collect(),
            Err(_) => Vec::new(),
        };
        for id in ids {
            self.remove(&id);
        }
    }
}

/// Windows toast notification (used when the notch is hidden, or when the
/// user opted in for reminders).
pub fn windows_notify(app: &AppHandle, title: &str, body: &str) {
    use tauri_plugin_notification::NotificationExt;
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        eprintln!("[notify] {e}");
    }
}
