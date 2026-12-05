//! Countdown timer & Pomodoro. Runs in Rust so it keeps time while the UI is
//! asleep; the notch shows the remaining time and pops up when it ends.

use std::time::Duration;

use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use crate::activity::{windows_notify, Activity};
use crate::state::AppState;
use crate::util;

pub const MODES: [&str; 2] = ["timer", "pomodoro"];

#[derive(Debug, Clone, Default)]
pub struct TimerState {
    /// `timer` | `pomodoro`
    pub mode: String,
    /// `timer` · pomodoro: `focus` | `break` | `long`
    pub phase: String,
    /// Started and not reset (running or paused).
    pub active: bool,
    pub running: bool,
    /// Wall-clock end while running.
    pub ends_at: Option<i64>,
    /// Time left while paused.
    pub remaining_ms: i64,
    pub duration_ms: i64,
    /// Focus rounds finished in the current Pomodoro set.
    pub round: u32,
    /// Bumped on every finish so each end pops up once.
    pub seq: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerView {
    pub mode: String,
    pub phase: String,
    pub active: bool,
    pub running: bool,
    pub ends_at: Option<i64>,
    pub remaining_ms: i64,
    pub duration_ms: i64,
    pub round: u32,
    pub rounds: u32,
}

fn view(app: &AppHandle) -> TimerView {
    let st = app.state::<AppState>();
    let rounds = st.settings().pomodoro_rounds;
    let now = util::now_ms();
    let t = st.timer.lock().map(|t| t.clone()).unwrap_or_default();
    TimerView {
        mode: if t.mode.is_empty() {
            "timer".into()
        } else {
            t.mode.clone()
        },
        phase: if t.phase.is_empty() {
            "timer".into()
        } else {
            t.phase.clone()
        },
        active: t.active,
        running: t.running,
        ends_at: t.ends_at,
        remaining_ms: match (t.running, t.ends_at) {
            (true, Some(end)) => (end - now).max(0),
            _ => t.remaining_ms,
        },
        duration_ms: t.duration_ms,
        round: t.round,
        rounds,
    }
}

pub fn get(app: &AppHandle) -> TimerView {
    view(app)
}

fn changed(app: &AppHandle) {
    let v = view(app);
    let _ = app.emit("timer:state", &v);
    app.state::<AppState>().timer_wake.notify_one();
}

fn phase_minutes(app: &AppHandle, phase: &str) -> f64 {
    let s = app.state::<AppState>().settings();
    f64::from(match phase {
        "break" => s.pomodoro_break,
        "long" => s.pomodoro_long_break,
        _ => s.pomodoro_focus,
    })
}

/// Starts a countdown (`timer`, `minutes`) or a fresh Pomodoro set (focus first).
pub fn start(app: &AppHandle, mode: &str, minutes: Option<f64>) -> Result<TimerView, String> {
    if !MODES.contains(&mode) {
        return Err("bad_mode".into());
    }
    let (phase, mins) = if mode == "pomodoro" {
        ("focus", phase_minutes(app, "focus"))
    } else {
        let m = minutes.unwrap_or(5.0);
        if !m.is_finite() || m <= 0.0 {
            return Err("bad_duration".into());
        }
        ("timer", m.clamp(1.0 / 60.0, 24.0 * 60.0))
    };
    let duration = (mins * 60_000.0).round() as i64;
    {
        let st = app.state::<AppState>();
        let mut t = st.timer.lock().map_err(util::err)?;
        t.mode = mode.to_string();
        t.phase = phase.to_string();
        t.active = true;
        t.running = true;
        t.duration_ms = duration;
        t.remaining_ms = duration;
        t.ends_at = Some(util::now_ms() + duration);
        t.round = 0;
    }
    app.state::<AppState>().bus.remove_prefix("timer:");
    changed(app);
    Ok(view(app))
}

/// Pause ⇄ resume.
pub fn toggle(app: &AppHandle) -> Result<TimerView, String> {
    {
        let st = app.state::<AppState>();
        let mut t = st.timer.lock().map_err(util::err)?;
        if !t.active {
            return Ok(view(app));
        }
        let now = util::now_ms();
        if t.running {
            t.remaining_ms = t.ends_at.map_or(t.remaining_ms, |e| (e - now).max(0));
            t.running = false;
            t.ends_at = None;
        } else {
            t.running = true;
            t.ends_at = Some(now + t.remaining_ms.max(1000));
        }
    }
    changed(app);
    Ok(view(app))
}

pub fn reset(app: &AppHandle) -> Result<TimerView, String> {
    {
        let st = app.state::<AppState>();
        let mut t = st.timer.lock().map_err(util::err)?;
        let mode = t.mode.clone();
        *t = TimerState {
            mode,
            seq: t.seq,
            ..TimerState::default()
        };
    }
    app.state::<AppState>().bus.remove_prefix("timer:");
    changed(app);
    Ok(view(app))
}

/// Adds (or removes, with a negative value) time to the running / paused timer.
pub fn add(app: &AppHandle, seconds: i64) -> Result<TimerView, String> {
    {
        let st = app.state::<AppState>();
        let mut t = st.timer.lock().map_err(util::err)?;
        if !t.active {
            return Ok(view(app));
        }
        let delta = seconds.clamp(-3600, 3600) * 1000;
        let now = util::now_ms();
        if t.running {
            if let Some(end) = t.ends_at {
                t.ends_at = Some((end + delta).max(now + 1000));
            }
        } else {
            t.remaining_ms = (t.remaining_ms + delta).max(1000);
        }
        t.duration_ms = (t.duration_ms + delta).max(1000);
    }
    changed(app);
    Ok(view(app))
}

fn next_phase(phase: &str, round: u32, rounds: u32) -> &'static str {
    match phase {
        "focus" if round > 0 && round % rounds.max(1) == 0 => "long",
        "focus" => "break",
        _ => "focus",
    }
}

/// Pomodoro: jump to the next phase and start it.
pub fn skip(app: &AppHandle) -> Result<TimerView, String> {
    let rounds = app.state::<AppState>().settings().pomodoro_rounds;
    let (mode, phase, round) = {
        let st = app.state::<AppState>();
        let t = st.timer.lock().map_err(util::err)?;
        (t.mode.clone(), t.phase.clone(), t.round)
    };
    if mode != "pomodoro" {
        return reset(app);
    }
    let round = if phase == "focus" { round + 1 } else { round };
    let next = next_phase(&phase, round, rounds);
    let duration = (phase_minutes(app, next) * 60_000.0).round() as i64;
    {
        let st = app.state::<AppState>();
        let mut t = st.timer.lock().map_err(util::err)?;
        t.phase = next.to_string();
        t.round = if next == "focus" && phase == "long" { 0 } else { round };
        t.active = true;
        t.running = true;
        t.duration_ms = duration;
        t.remaining_ms = duration;
        t.ends_at = Some(util::now_ms() + duration);
    }
    app.state::<AppState>().bus.remove_prefix("timer:");
    changed(app);
    Ok(view(app))
}

/// Called when the countdown reaches zero.
fn finish(app: &AppHandle) {
    let rounds = app.state::<AppState>().settings().pomodoro_rounds;
    let (mode, phase, seq, next) = {
        let st = app.state::<AppState>();
        let Ok(mut t) = st.timer.lock() else { return };
        t.seq += 1;
        t.running = false;
        t.ends_at = None;
        let (mode, phase, seq) = (t.mode.clone(), t.phase.clone(), t.seq);
        if mode == "pomodoro" {
            // The next phase waits, ready to start from the pop-up.
            if phase == "focus" {
                t.round += 1;
            }
            let next = next_phase(&phase, t.round, rounds);
            if phase == "long" {
                t.round = 0;
            }
            t.phase = next.to_string();
            t.remaining_ms = 0;
            t.duration_ms = 0;
            (mode, phase, seq, Some(next.to_string()))
        } else {
            t.active = false;
            t.remaining_ms = 0;
            (mode, phase, seq, None)
        }
    };
    if let Some(next) = &next {
        let ms = (phase_minutes(app, next) * 60_000.0).round() as i64;
        if let Ok(mut t) = app.state::<AppState>().timer.lock() {
            t.remaining_ms = ms;
            t.duration_ms = ms;
        };
    }

    let st = app.state::<AppState>();
    let mut a = Activity::new(&format!("timer:done:{seq}"), "timer", "done", "");
    a.priority = 95;
    a.popup = true;
    a.popup_key = seq.to_string();
    a.expires_at = Some(util::now_ms() + 120_000);
    a.actions = if next.is_some() {
        vec!["next".into(), "dismiss".into()]
    } else {
        vec!["restart".into(), "dismiss".into()]
    };
    a.data = json!({ "mode": mode, "phase": phase, "next": next });
    st.bus.upsert(a);

    let (notify, lang) = st
        .settings
        .read()
        .map(|s| (s.reminder_windows_notify, s.language.clone()))
        .unwrap_or((true, "id".into()));
    let quiet = st
        .notch
        .lock()
        .map(|n| !n.visible)
        .unwrap_or(false);
    if notify || quiet {
        let en = lang == "en";
        let title = match (phase.as_str(), en) {
            ("focus", false) => "Sesi fokus selesai",
            ("focus", true) => "Focus session done",
            ("break" | "long", false) => "Istirahat selesai",
            ("break" | "long", true) => "Break is over",
            (_, false) => "Waktu habis",
            (_, true) => "Time's up",
        };
        windows_notify(app, title, "Timer · Vizels");
    }
    let _ = app.emit("timer:state", &view(app));
}

/// Restarts the last plain timer with the same length (pop-up "Again").
pub fn restart(app: &AppHandle) -> Result<TimerView, String> {
    let (mode, duration) = {
        let st = app.state::<AppState>();
        let t = st.timer.lock().map_err(util::err)?;
        (t.mode.clone(), t.duration_ms)
    };
    if mode == "pomodoro" {
        // The next phase is already prepared (paused at full length): start it.
        return toggle(app);
    }
    start(app, "timer", Some((duration.max(1000) as f64) / 60_000.0))
}

/// Timer action from a pop-up (`timer:done:*`).
pub fn action(app: &AppHandle, id: &str, action: &str) -> Result<(), String> {
    app.state::<AppState>().bus.remove(id);
    match action {
        // After a Pomodoro phase ends the next one waits, prepared: start it.
        "next" => toggle(app).map(|_| ()),
        "restart" => restart(app).map(|_| ()),
        _ => Ok(()),
    }
}

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            let due = {
                let st = app.state::<AppState>();
                let now = util::now_ms();
                st.timer
                    .lock()
                    .map(|t| t.running && t.ends_at.map_or(false, |e| e <= now))
                    .unwrap_or(false)
            };
            if due {
                finish(&app);
            }
            let st = app.state::<AppState>();
            let _ = tokio::time::timeout(Duration::from_millis(500), st.timer_wake.notified()).await;
        }
    });
}
