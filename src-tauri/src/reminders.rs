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

/// An upcoming reminder (without custom advance leads) peeks into the resting notch from this long before due.
const NEXT_LEAD_MS: i64 = 15 * 60_000;
/// On startup, advance leads older than this are marked seen so restarting never replays old warnings.
const STARTUP_LEAD_GRACE_MS: i64 = 5 * 60_000;
/// One-time reminders overdue for longer than this stay in the list but leave the notch.
const STALE_MS: i64 = 12 * 3_600_000;

/// In-memory tracking for advance reminder milestones (`<id>#<eff>#r<min>`).
#[derive(Default)]
pub struct ReminderAlerts {
    pub initialized: bool,
    pub dismissed: HashSet<String>,
    pub notified: HashSet<String>,
}

impl ReminderAlerts {
    fn key(id: i64, eff: i64, lead_min: i64) -> String {
        format!("{id}#{eff}#r{lead_min}")
    }

    /// Marks every lead milestone already in the past at `now` as seen so setting a
    /// reminder whose due time is close never triggers an immediate stale pop-up.
    pub fn seed_past(&mut self, id: i64, eff: i64, leads: &[i64], now: i64) {
        for &m in leads {
            if m > 0 && now >= eff.saturating_sub(m * 60_000) {
                let k = Self::key(id, eff, m);
                self.dismissed.insert(k.clone());
                self.notified.insert(k);
            }
        }
    }

    pub fn clear_for(&mut self, id: i64) {
        let prefix = format!("{id}#");
        self.dismissed.retain(|k| !k.starts_with(&prefix));
        self.notified.retain(|k| !k.starts_with(&prefix));
    }
}

/// Returns the most recent lead (smallest minutes before `eff`) whose trigger time has passed.
pub fn active_lead(leads: &[i64], eff: i64, now: i64) -> Option<i64> {
    if now >= eff {
        return None;
    }
    leads
        .iter()
        .copied()
        .filter(|&m| m > 0 && now >= eff.saturating_sub(m * 60_000))
        .min()
}

fn lead_notify_body(en: bool, lead_min: i64, eff: i64) -> String {
    let at = util::local_from_ms(eff)
        .map(|d| d.format("%H:%M").to_string())
        .unwrap_or_default();
    let span = if lead_min >= 10_080 && lead_min % 10_080 == 0 {
        let n = lead_min / 10_080;
        if en { format!("{n} wk") } else { format!("{n} minggu") }
    } else if lead_min >= 1_440 && lead_min % 1_440 == 0 {
        let n = lead_min / 1_440;
        if en { format!("{n} d") } else { format!("{n} hari") }
    } else if lead_min >= 60 && lead_min % 60 == 0 {
        let n = lead_min / 60;
        if en { format!("{n} h") } else { format!("{n} jam") }
    } else if en {
        format!("{lead_min} min")
    } else {
        format!("{lead_min} menit")
    };
    match (en, at.is_empty()) {
        (true, false) => format!("In {span} · {at}"),
        (true, true) => format!("In {span}"),
        (false, false) => format!("{span} lagi · {at}"),
        (false, true) => format!("{span} lagi"),
    }
}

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
    /// Advance reminders (minutes before `due_at`), sorted unique, at most 5.
    #[serde(default)]
    pub leads: Vec<i64>,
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

fn lead_activity(r: &Reminder, eff: i64, lead_min: i64, popup: bool) -> Activity {
    let mut a = Activity::new(&format!("reminder-lead:{}", r.id), "reminder", "soon", &r.title);
    a.slot = "primary".into();
    a.priority = 85;
    a.popup = popup;
    a.popup_key = format!("{eff}#r{lead_min}");
    a.starts_at = Some(eff);
    a.actions = vec!["dismiss".into(), "done".into()];
    a.data = json!({
        "reminderId": r.id,
        "repeat": r.repeat,
        "lead": lead_min,
        "attachments": r.attachments,
    });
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

    let (notify_pref, lead_popup, lang) = st
        .settings
        .read()
        .map(|s| (s.reminder_windows_notify, s.reminder_lead_popup, s.language.clone()))
        .unwrap_or((true, true, "id".into()));

    let dismissed_leads: HashSet<String> = match st.reminder_alerts.lock() {
        Ok(mut ra) => {
            if !ra.initialized {
                ra.initialized = true;
                for r in &list {
                    let eff = r.effective_due();
                    if eff > now && !r.leads.is_empty() {
                        for &m in &r.leads {
                            let fire_at = eff.saturating_sub(m * 60_000);
                            if now - fire_at > STARTUP_LEAD_GRACE_MS {
                                let k = ReminderAlerts::key(r.id, eff, m);
                                ra.dismissed.insert(k.clone());
                                ra.notified.insert(k);
                            }
                        }
                    }
                }
            }
            ra.dismissed.clone()
        }
        Err(_) => HashSet::new(),
    };

    let mut showing: HashSet<String> = HashSet::new();
    let mut to_fire: Vec<Reminder> = Vec::new();
    let mut lead_to_notify: Vec<(String, String, i64, i64)> = Vec::new();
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
        } else if !r.leads.is_empty() {
            if let Some(m) = active_lead(&r.leads, eff, now) {
                let mkey = ReminderAlerts::key(r.id, eff, m);
                if !dismissed_leads.contains(&mkey) {
                    let id = format!("reminder-lead:{}", r.id);
                    let pkey = format!("{eff}#r{m}");
                    let known = st
                        .bus
                        .get(&id)
                        .map_or(false, |a| a.popup_key == pkey && a.popup == lead_popup);
                    if !known {
                        st.bus.upsert(lead_activity(&with_files(r), eff, m, lead_popup));
                    }
                    showing.insert(id);
                    lead_to_notify.push((mkey, r.title.clone(), m, eff));
                }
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

    let quiet = st.notch.lock().map(|i| !i.visible).unwrap_or(false);
    let en = lang == "en";
    if !to_fire.is_empty() && (notify_pref || quiet) {
        let body = if en {
            "Reminder · Vizels"
        } else {
            "Pengingat · Vizels"
        };
        for r in &to_fire {
            windows_notify(app, &r.title, body);
        }
    }
    if !lead_to_notify.is_empty() && (notify_pref || quiet) && (lead_popup || quiet) {
        let fresh: Vec<(String, i64, i64)> = match st.reminder_alerts.lock() {
            Ok(mut ra) => lead_to_notify
                .into_iter()
                .filter(|(k, _, _, _)| ra.notified.insert(k.clone()))
                .map(|(_, title, m, eff)| (title, m, eff))
                .collect(),
            Err(_) => Vec::new(),
        };
        for (title, m, eff) in fresh {
            windows_notify(app, &title, &lead_notify_body(en, m, eff));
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
        if (a.id.starts_with("reminder:") || a.id.starts_with("reminder-lead:"))
            && !showing.contains(&a.id)
        {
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

fn validate_leads(leads: &[i64], due_at: i64, repeat: &str, now: i64) -> Result<(), String> {
    if leads.is_empty() {
        return Ok(());
    }
    let max_min: i64 = match repeat {
        "daily" | "weekdays" => 1_439,
        "weekly" => 10_079,
        _ => {
            // Allow 15 s slack for UI submit latency on boundary values.
            let left = due_at.saturating_sub(now).saturating_add(15_000);
            if left <= 60_000 {
                0
            } else {
                (left + 59_999) / 60_000 - 1
            }
        }
    };
    if leads.iter().any(|&m| m > max_min) {
        return Err("lead_too_long".into());
    }
    Ok(())
}

pub fn add(
    app: &AppHandle,
    title: &str,
    due_at: i64,
    repeat: &str,
    files: &[AttachmentDraft],
    leads: &[i64],
) -> Result<Reminder, String> {
    let title = clean_title(title)?;
    check_repeat(repeat)?;
    let clean_leads = google::clean_reminders(leads);
    let now = util::now_ms();
    validate_leads(&clean_leads, due_at, repeat, now)?;
    let st = app.state::<AppState>();
    let created = {
        let conn = st.db.lock().map_err(util::err)?;
        let id = db::reminder_insert(&conn, &title, due_at, repeat, &clean_leads, now)
            .map_err(util::err)?;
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
    if let Ok(mut ra) = st.reminder_alerts.lock() {
        ra.seed_past(created.id, due_at, &clean_leads, now);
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
    leads: &[i64],
) -> Result<(), String> {
    let title = clean_title(title)?;
    check_repeat(repeat)?;
    let clean_leads = google::clean_reminders(leads);
    let now = util::now_ms();
    validate_leads(&clean_leads, due_at, repeat, now)?;
    let st = app.state::<AppState>();
    {
        let conn = st.db.lock().map_err(util::err)?;
        attachments::save_for(&conn, id, files)?;
        db::reminder_update(&conn, id, &title, due_at, repeat, &clean_leads).map_err(util::err)?;
    }
    if let Ok(mut ra) = st.reminder_alerts.lock() {
        ra.clear_for(id);
        ra.seed_past(id, due_at, &clean_leads, now);
    };
    st.bus.remove(&format!("reminder:{id}"));
    st.bus.remove(&format!("reminder-lead:{id}"));
    changed(app);
    Ok(())
}

/// Dismisses the currently firing advance reminder milestone without snoozing or completing.
pub fn dismiss_lead(app: &AppHandle, id: i64) {
    let st = app.state::<AppState>();
    let act_id = format!("reminder-lead:{id}");
    if let Some(a) = st.bus.get(&act_id) {
        if !a.popup_key.is_empty() {
            if let Ok(mut ra) = st.reminder_alerts.lock() {
                ra.dismissed.insert(format!("{id}#{}", a.popup_key));
            };
        }
    }
    st.bus.remove(&act_id);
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
    if let Ok(mut ra) = st.reminder_alerts.lock() {
        ra.clear_for(id);
    };
    st.bus.remove(&format!("reminder:{id}"));
    st.bus.remove(&format!("reminder-lead:{id}"));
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
    if let Ok(mut ra) = st.reminder_alerts.lock() {
        ra.clear_for(id);
    };
    st.bus.remove(&format!("reminder:{id}"));
    st.bus.remove(&format!("reminder-lead:{id}"));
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
    let now = util::now_ms();
    let until = now + i64::from(mins.clamp(1, 24 * 60)) * 60_000;
    let leads = {
        let conn = st.db.lock().map_err(util::err)?;
        let leads = db::reminder_get(&conn, id)
            .ok()
            .flatten()
            .map(|r| r.leads)
            .unwrap_or_default();
        db::reminder_snooze(&conn, id, until).map_err(util::err)?;
        leads
    };
    if let Ok(mut ra) = st.reminder_alerts.lock() {
        ra.clear_for(id);
        ra.seed_past(id, until, &leads, now);
    };
    st.bus.remove(&format!("reminder:{id}"));
    st.bus.remove(&format!("reminder-lead:{id}"));
    changed(app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_most_recent_active_lead() {
        let due = 10_000_000_000i64;
        let leads = vec![10, 60, 1440];
        assert_eq!(active_lead(&leads, due, due - 2000 * 60_000), None);
        assert_eq!(active_lead(&leads, due, due - 1440 * 60_000), Some(1440));
        assert_eq!(active_lead(&leads, due, due - 90 * 60_000), Some(1440));
        assert_eq!(active_lead(&leads, due, due - 45 * 60_000), Some(60));
        assert_eq!(active_lead(&leads, due, due - 10 * 60_000), Some(10));
        assert_eq!(active_lead(&leads, due, due), None);
    }

    #[test]
    fn seed_past_skips_already_elapsed_leads_only() {
        let due = 10_000_000_000i64;
        let now = due - 20 * 60_000; // 20 min left
        let mut ra = ReminderAlerts::default();
        ra.seed_past(7, due, &[10, 60, 1440], now);
        assert!(ra.dismissed.contains(&ReminderAlerts::key(7, due, 60)));
        assert!(ra.dismissed.contains(&ReminderAlerts::key(7, due, 1440)));
        assert!(!ra.dismissed.contains(&ReminderAlerts::key(7, due, 10)));
        ra.clear_for(7);
        assert!(ra.dismissed.is_empty());
    }

    #[test]
    fn validates_leads_against_remaining_time() {
        let now = 10_000_000_000i64;
        let in_5m = now + 5 * 60_000;
        assert!(validate_leads(&[4], in_5m, "none", now).is_ok());
        assert_eq!(validate_leads(&[10], in_5m, "none", now).unwrap_err(), "lead_too_long");
        assert_eq!(validate_leads(&[1], now + 30_000, "none", now).unwrap_err(), "lead_too_long");
        assert!(validate_leads(&[10, 60], in_5m, "daily", now).is_ok());
        assert_eq!(validate_leads(&[1440], in_5m, "daily", now).unwrap_err(), "lead_too_long");
    }
}
