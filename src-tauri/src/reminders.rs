//! Local reminders: storage helpers + a 1-second scheduler that turns due
//! reminders into notch activities (and Windows notifications). Attachments
//! are references kept in `reminder_attachments` (see attachments.rs).

use std::collections::HashSet;
use std::time::Duration;

use chrono::{Datelike, Local, Weekday};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use crate::activity::{windows_notify, Activity};
use crate::attachments::{self, Attachment, AttachmentDraft};
use crate::state::AppState;
use crate::{db, google, util};

pub const REPEATS: [&str; 4] = ["none", "daily", "weekly", "weekdays"];

/// An upcoming reminder peeks into the resting notch from this long before it is due.
const NEXT_LEAD_MS: i64 = 15 * 60_000;
/// One-time reminders overdue for longer than this stay in the list but leave the notch.
const STALE_MS: i64 = 12 * 3_600_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: i64,
    pub title: String,
    pub due_at: i64,
    pub repeat: String,
    pub done: bool,
    pub fired_at: Option<i64>,
    pub snoozed_until: Option<i64>,
    pub created_at: i64,
    pub attachments: Vec<Attachment>,
    /// Google Tasks copy of this reminder (set while "send to Google Tasks" is on).
    #[serde(default)]
    pub gtask_id: Option<String>,
    #[serde(default)]
    pub gtask_list: Option<String>,
}

impl Reminder {
    pub fn effective_due(&self) -> i64 {
        self.snoozed_until.unwrap_or(self.due_at)
    }
}

/// Next occurrence after `now` for repeating reminders (local wall-clock time is kept).
pub fn next_due(due_at: i64, repeat: &str, now: i64) -> Option<i64> {
    let start = util::local_from_ms(due_at)?;
    let mut naive = start.naive_local();
    for _ in 0..1000 {
        naive = match repeat {
            "daily" | "weekdays" => naive + chrono::Duration::days(1),
            "weekly" => naive + chrono::Duration::days(7),
            _ => return None,
        };
        if repeat == "weekdays" && matches!(naive.weekday(), Weekday::Sat | Weekday::Sun) {
            continue;
        }
        let ms = naive
            .and_local_timezone(Local)
            .earliest()?
            .timestamp_millis();
        if ms > now {
            return Some(ms);
        }
    }
    None
}

// ------------------------------------------------------------------ scheduler

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let st = app.state::<AppState>();
        loop {
            tick(&app);
            let _ =
                tokio::time::timeout(Duration::from_secs(1), st.reminders_wake.notified()).await;
        }
    });
}

fn due_activity(r: &Reminder, eff: i64) -> Activity {
    let mut a = Activity::new(&format!("reminder:{}", r.id), "reminder", "due", &r.title);
    a.slot = "primary".into();
    a.priority = 100;
    a.popup = true;
    a.popup_key = eff.to_string();
    a.starts_at = Some(eff);
    a.actions = vec!["snooze".into(), "done".into()];
    a.data = json!({ "reminderId": r.id, "repeat": r.repeat, "attachments": r.attachments });
    a
}

fn next_activity(r: &Reminder) -> Activity {
    let mut a = Activity::new("reminder-next", "reminder", "upcoming", &r.title);
    a.slot = "primary".into();
    a.priority = 60;
    a.starts_at = Some(r.effective_due());
    a.data = json!({ "reminderId": r.id, "repeat": r.repeat });
    a
}

/// Active reminders with their attachments (missing files re-found by ID when possible).
fn load_active(conn: &rusqlite::Connection) -> rusqlite::Result<Vec<Reminder>> {
    let mut list = db::reminders_active(conn)?;
    if list.is_empty() {
        return Ok(list);
    }
    let rows = db::attachments_all(conn)?;
    for r in &mut list {
        r.attachments = rows
            .iter()
            .filter(|a| a.reminder_id == r.id)
            .map(|a| attachments::resolve(conn, a))
            .collect();
    }
    Ok(list)
}

fn tick(app: &AppHandle) {
    let st = app.state::<AppState>();
    let now = util::now_ms();

    let list = match st.db.lock() {
        Ok(conn) => db::reminders_active(&conn).unwrap_or_default(),
        Err(_) => return,
    };
    // Attachments are only needed for reminders that are (about to be) shown.
    let with_files = |r: &Reminder| -> Reminder {
        let mut r = r.clone();
        if let Ok(conn) = st.db.lock() {
            r.attachments = db::attachments_for(&conn, r.id)
                .unwrap_or_default()
                .iter()
                .map(|a| attachments::resolve(&conn, a))
                .collect();
        }
        r
    };

    let mut showing: HashSet<String> = HashSet::new();
    let mut to_fire: Vec<Reminder> = Vec::new();
    let mut to_roll: Vec<(i64, i64)> = Vec::new();
    let mut next: Option<&Reminder> = None;

    for r in &list {
        let eff = r.effective_due();
        if eff <= now {
            if now - eff > STALE_MS {
                // Missed for a long time: repeating ones roll forward, one-time ones go quiet.
                if r.repeat != "none" {
                    if let Some(n) = next_due(r.due_at, &r.repeat, now) {
                        to_roll.push((r.id, n));
                    }
                }
                continue;
            }
            let id = format!("reminder:{}", r.id);
            let known = st.bus.get(&id).map_or(false, |a| a.popup_key == eff.to_string());
            if !known {
                st.bus.upsert(due_activity(&with_files(r), eff));
            }
            showing.insert(id);
            if r.fired_at.map_or(true, |f| f < eff) {
                to_fire.push(r.clone());
            }
        } else if eff - now <= NEXT_LEAD_MS && next.map_or(true, |n| eff < n.effective_due()) {
            next = Some(r);
        }
    }

    if !to_fire.is_empty() || !to_roll.is_empty() {
        if let Ok(conn) = st.db.lock() {
            for r in &to_fire {
                let _ = db::reminder_set_fired(&conn, r.id, now);
            }
            for (id, due) in &to_roll {
                let _ = db::reminder_reschedule(&conn, *id, *due);
            }
        }
    }

    if !to_fire.is_empty() {
        let (notify_pref, lang) = st
            .settings
            .read()
            .map(|s| (s.reminder_windows_notify, s.language.clone()))
            .unwrap_or((true, "id".into()));
        let quiet = st
            .notch
            .lock()
            .map(|i| !i.visible)
            .unwrap_or(false);
        if notify_pref || quiet {
            let body = if lang == "en" {
                "Reminder · Vizels"
            } else {
                "Pengingat · Vizels"
            };
            for r in &to_fire {
                windows_notify(app, &r.title, body);
            }
        }
    }
    if !to_roll.is_empty() {
        let _ = app.emit("reminders:changed", ());
    }

    match next {
        Some(r) => st.bus.upsert(next_activity(r)),
        None => st.bus.remove("reminder-next"),
    }

    for a in st.bus.snapshot() {
        if a.id.starts_with("reminder:") && !showing.contains(&a.id) {
            st.bus.remove(&a.id);
        }
    }
    st.bus.purge_expired(now);
}

// ------------------------------------------------------------------ actions

fn changed(app: &AppHandle) {
    let _ = app.emit("reminders:changed", ());
    app.state::<AppState>().reminders_wake.notify_one();
}

fn clean_title(title: &str) -> Result<String, String> {
    let t: String = title.trim().chars().take(200).collect();
    if t.is_empty() {
        return Err("empty_title".into());
    }
    Ok(t)
}

fn check_repeat(repeat: &str) -> Result<(), String> {
    if REPEATS.contains(&repeat) {
        Ok(())
    } else {
        Err("bad_repeat".into())
    }
}

pub fn list(app: &AppHandle) -> Result<Vec<Reminder>, String> {
    let st = app.state::<AppState>();
    let conn = st.db.lock().map_err(util::err)?;
    load_active(&conn).map_err(util::err)
}

pub fn add(
    app: &AppHandle,
    title: &str,
    due_at: i64,
    repeat: &str,
    files: &[AttachmentDraft],
) -> Result<Reminder, String> {
    let title = clean_title(title)?;
    check_repeat(repeat)?;
    let now = util::now_ms();
    let st = app.state::<AppState>();
    let created = {
        let conn = st.db.lock().map_err(util::err)?;
        let id = db::reminder_insert(&conn, &title, due_at, repeat, now).map_err(util::err)?;
        if let Err(e) = attachments::save_for(&conn, id, files) {
            let _ = db::reminder_delete(&conn, id);
            return Err(e);
        }
        let mut r = db::reminder_get(&conn, id)
            .map_err(util::err)?
            .ok_or_else(|| "insert_failed".to_string())?;
        r.attachments = db::attachments_for(&conn, id)
            .map_err(util::err)?
            .iter()
            .map(|a| attachments::resolve(&conn, a))
            .collect();
        r
    };
    changed(app);
    Ok(created)
}

pub fn update(
    app: &AppHandle,
    id: i64,
    title: &str,
    due_at: i64,
    repeat: &str,
    files: &[AttachmentDraft],
) -> Result<(), String> {
    let title = clean_title(title)?;
    check_repeat(repeat)?;
    let st = app.state::<AppState>();
    {
        let conn = st.db.lock().map_err(util::err)?;
        attachments::save_for(&conn, id, files)?;
        db::reminder_update(&conn, id, &title, due_at, repeat).map_err(util::err)?;
    }
    st.bus.remove(&format!("reminder:{id}"));
    changed(app);
    Ok(())
}

pub fn delete(app: &AppHandle, id: i64) -> Result<(), String> {
    let st = app.state::<AppState>();
    let gtask = {
        let conn = st.db.lock().map_err(util::err)?;
        let g = db::reminder_get(&conn, id)
            .map_err(util::err)?
            .and_then(|r| r.gtask_list.zip(r.gtask_id));
        db::reminder_delete(&conn, id).map_err(util::err)?;
        g
    };
    st.bus.remove(&format!("reminder:{id}"));
    changed(app);
    // The Google copy goes with it (best effort: offline just leaves it there).
    if let Some((list, task)) = gtask {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let _ = google::task_remove(&app, &list, &task).await;
        });
    }
    Ok(())
}

// ------------------------------------------------------------------ Google Tasks

/// What Google Tasks cannot store of a reminder, as plain text for the task's notes:
/// the time, the repeat rule, links and the names of local files.
fn google_notes(r: &Reminder, lang: &str) -> String {
    let en = lang == "en";
    let mut lines: Vec<String> = Vec::new();
    if let Some(dt) = util::local_from_ms(r.due_at) {
        let at = dt.format("%H:%M");
        lines.push(if en { format!("At {at}") } else { format!("Pukul {at}") });
    }
    let rep = match (r.repeat.as_str(), en) {
        ("daily", true) => Some("Repeats every day"),
        ("weekly", true) => Some("Repeats every week"),
        ("weekdays", true) => Some("Repeats on weekdays"),
        ("daily", false) => Some("Berulang setiap hari"),
        ("weekly", false) => Some("Berulang setiap minggu"),
        ("weekdays", false) => Some("Berulang di hari kerja"),
        _ => None,
    };
    if let Some(s) = rep {
        lines.push(s.to_string());
    }
    for a in r.attachments.iter().filter(|a| a.kind == "link") {
        lines.push(a.target.clone());
    }
    let local: Vec<&str> = r
        .attachments
        .iter()
        .filter(|a| a.kind != "link")
        .map(|a| a.name.as_str())
        .collect();
    if !local.is_empty() {
        let head = if en { "Files on the PC" } else { "File di PC" };
        lines.push(format!("{head}: {}", local.join(", ")));
    }
    lines.join("\n").chars().take(7000).collect()
}

/// Reminder + attachments, read in one go (no lock is held afterwards).
fn load_one(app: &AppHandle, id: i64) -> Result<Option<Reminder>, String> {
    let st = app.state::<AppState>();
    let conn = st.db.lock().map_err(util::err)?;
    let Some(mut r) = db::reminder_get(&conn, id).map_err(util::err)? else {
        return Ok(None);
    };
    r.attachments = db::attachments_for(&conn, id)
        .map_err(util::err)?
        .iter()
        .map(|a| attachments::resolve(&conn, a))
        .collect();
    Ok(Some(r))
}

/// Turns "send to Google Tasks" on (create / update the task) or off (delete it).
pub async fn google_sync(app: &AppHandle, id: i64, on: bool) -> Result<(), String> {
    let Some(r) = load_one(app, id)? else {
        return Ok(());
    };
    let st = app.state::<AppState>();
    let existing = r.gtask_list.clone().zip(r.gtask_id.clone());
    if on {
        let lang = st.settings().language;
        let day = util::local_from_ms(r.due_at)
            .map(|d| d.format("%Y-%m-%d").to_string())
            .ok_or_else(|| "bad_request".to_string())?;
        let ids = google::task_push(
            app,
            existing.as_ref().map(|(l, t)| (l.as_str(), t.as_str())),
            &r.title,
            &day,
            &google_notes(&r, &lang),
        )
        .await?;
        let conn = st.db.lock().map_err(util::err)?;
        db::reminder_set_gtask(&conn, id, Some((&ids.0, &ids.1))).map_err(util::err)?;
    } else if let Some((list, task)) = existing {
        google::task_remove(app, &list, &task).await?;
        let conn = st.db.lock().map_err(util::err)?;
        db::reminder_set_gtask(&conn, id, None).map_err(util::err)?;
    }
    let _ = app.emit("reminders:changed", ());
    Ok(())
}

/// Marks a reminder done; repeating reminders move to their next occurrence.
pub fn complete(app: &AppHandle, id: i64) -> Result<(), String> {
    let st = app.state::<AppState>();
    // (task done on Google?, the reminder's Google copy)
    let follow = {
        let conn = st.db.lock().map_err(util::err)?;
        let Some(r) = db::reminder_get(&conn, id).map_err(util::err)? else {
            return Ok(());
        };
        let finished = match next_due(r.due_at, &r.repeat, util::now_ms()) {
            Some(next) => {
                db::reminder_reschedule(&conn, id, next).map_err(util::err)?;
                false
            }
            None => {
                db::reminder_set_done(&conn, id).map_err(util::err)?;
                true
            }
        };
        r.gtask_list.zip(r.gtask_id).map(|g| (finished, g))
    };
    st.bus.remove(&format!("reminder:{id}"));
    changed(app);
    // Keep the Google copy in step (best effort): tick it off, or move it to the next date.
    if let Some((finished, (list, task))) = follow {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            if finished {
                let _ = google::task_set_done(&app, &list, &task, true).await;
            } else {
                let _ = google_sync(&app, id, true).await;
            }
        });
    }
    Ok(())
}

pub fn snooze(app: &AppHandle, id: i64, minutes: Option<u32>) -> Result<(), String> {
    let st = app.state::<AppState>();
    let mins =
        minutes.unwrap_or_else(|| st.settings.read().map(|s| s.snooze_minutes).unwrap_or(10));
    let until = util::now_ms() + i64::from(mins.clamp(1, 24 * 60)) * 60_000;
    {
        let conn = st.db.lock().map_err(util::err)?;
        db::reminder_snooze(&conn, id, until).map_err(util::err)?;
    }
    st.bus.remove(&format!("reminder:{id}"));
    changed(app);
    Ok(())
}
