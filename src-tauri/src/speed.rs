//! Speed Monitor provider: physical-NIC throughput (no admin rights), session /
//! today counters, hourly usage history, per-app activity and speed alerts.

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use chrono::Datelike;
use serde::Serialize;
use serde_json::json;
use sysinfo::Networks;
use tauri::{AppHandle, Emitter, Manager};

use crate::activity::Activity;
use crate::settings::Settings;
use crate::state::AppState;
use crate::{db, util, win};

const HIST: usize = 40;
const POP_COOLDOWN: Duration = Duration::from_secs(45);

/// Virtual adapters (WSL/Hyper-V/VPN/loopback) are skipped so traffic is not double counted.
const VIRTUAL_KEYWORDS: &[&str] = &[
    "loopback",
    "vethernet",
    "vmware",
    "virtualbox",
    "vbox",
    "zerotier",
    "tailscale",
    "wireguard",
    "wintun",
    "tap-",
    "tun",
    "bluetooth",
    "isatap",
    "teredo",
    "pseudo",
];

const IGNORED_PROCESSES: &[&str] = &[
    "system",
    "idle",
    "svchost",
    "registry",
    "memory compression",
    "lsass",
    "services",
    "csrss",
    "wininit",
    "vizels",
];

pub struct SpeedShared {
    pub session_recv: u64,
    pub session_sent: u64,
    pub today_key: String,
    pub today_recv: u64,
    pub today_sent: u64,
    pub down: f64,
    pub up: f64,
    pub down_high: bool,
    pub up_high: bool,
    pub down_hist: VecDeque<f64>,
    pub up_hist: VecDeque<f64>,
    pub pending: db::Usage,
    pub pending_apps: db::AppUsage,
    pub last_pop_down: Option<Instant>,
    pub last_pop_up: Option<Instant>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedTick {
    pub down: f64,
    pub up: f64,
    pub session_recv: u64,
    pub session_sent: u64,
    pub today_recv: u64,
    pub today_sent: u64,
    pub down_high: bool,
    pub up_high: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedSnapshot {
    pub tick: SpeedTick,
    pub down_hist: Vec<f64>,
    pub up_hist: Vec<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bucket {
    /// `00`..`21` (daily, 3-hour blocks), `YYYY-MM-DD` (weekly) or `YYYY-MM` (monthly).
    pub key: String,
    pub recv: u64,
    pub sent: u64,
    pub current: bool,
    pub apps: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageReport {
    pub mode: String,
    pub today: String,
    pub buckets: Vec<Bucket>,
    pub recv: u64,
    pub sent: u64,
    pub sum7: u64,
    pub month: u64,
}

impl SpeedShared {
    pub fn new(
        day: String,
        today_recv: u64,
        today_sent: u64,
        session_recv: u64,
        session_sent: u64,
    ) -> Self {
        Self {
            session_recv,
            session_sent,
            today_key: day,
            today_recv,
            today_sent,
            down: 0.0,
            up: 0.0,
            down_high: false,
            up_high: false,
            down_hist: VecDeque::from(vec![0.0; HIST]),
            up_hist: VecDeque::from(vec![0.0; HIST]),
            pending: HashMap::new(),
            pending_apps: HashMap::new(),
            last_pop_down: None,
            last_pop_up: None,
        }
    }

    pub fn tick(&self) -> SpeedTick {
        SpeedTick {
            down: self.down,
            up: self.up,
            session_recv: self.session_recv,
            session_sent: self.session_sent,
            today_recv: self.today_recv,
            today_sent: self.today_sent,
            down_high: self.down_high,
            up_high: self.up_high,
        }
    }
}

fn push_hist(h: &mut VecDeque<f64>, v: f64) {
    h.push_back(v);
    while h.len() > HIST {
        h.pop_front();
    }
}

fn is_virtual(name: &str) -> bool {
    let n = name.to_lowercase();
    VIRTUAL_KEYWORDS.iter().any(|k| n.contains(k))
}

/// Bytes received / sent on physical adapters since the previous refresh.
fn physical_delta(networks: &Networks) -> (u64, u64) {
    let (mut rx, mut tx, mut all_rx, mut all_tx) = (0u64, 0u64, 0u64, 0u64);
    let mut matched = false;
    for (name, data) in networks {
        all_rx += data.received();
        all_tx += data.transmitted();
        if is_virtual(&name.to_string_lossy()) {
            continue;
        }
        rx += data.received();
        tx += data.transmitted();
        matched = true;
    }
    if matched {
        (rx, tx)
    } else {
        (all_rx, all_tx)
    }
}

pub fn spawn(app: AppHandle) {
    let _ = std::thread::Builder::new()
        .name("vizels-speed".into())
        .spawn(move || run(app));
}

fn run(app: AppHandle) {
    let mut networks = match Networks::new_with_refreshed_list() {
        Ok(n) => n,
        Err(e) => {
            eprintln!("[speed] cannot read network interfaces: {e:?}");
            return;
        }
    };
    let mut last = Instant::now();
    let mut ticks: u64 = 0;
    let mut names = ProcNames::default();
    loop {
        let target = last + Duration::from_secs(1);
        let now = Instant::now();
        if target > now {
            std::thread::sleep(target - now);
        }
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f64().clamp(0.25, 10.0);
        last = now;

        networks.refresh(true);
        let (rx, tx) = physical_delta(&networks);
        step(&app, rx, tx, dt, now);

        ticks += 1;
        if ticks % 5 == 0 {
            sample_apps(&app, &mut names);
        }
        if ticks % 10 == 0 {
            flush(&app);
        }
        if ticks % 3600 == 0 {
            prune(&app);
        }
    }
}

fn step(app: &AppHandle, rx: u64, tx: u64, dt: f64, now: Instant) {
    let st = app.state::<AppState>();
    let (day, hour) = util::day_hour_now();
    let settings = st.settings.read().map(|s| s.clone()).unwrap_or_default();
    let mut pops: Vec<(&'static str, f64)> = Vec::new();

    let tick = {
        let Ok(mut s) = st.speed.lock() else { return };
        if s.today_key != day {
            s.today_key = day.clone();
            s.today_recv = 0;
            s.today_sent = 0;
        }
        s.session_recv += rx;
        s.session_sent += tx;
        s.today_recv += rx;
        s.today_sent += tx;
        {
            let e = s.pending.entry((day, hour)).or_insert((0, 0));
            e.0 += rx;
            e.1 += tx;
        }

        let down = rx as f64 / dt;
        let up = tx as f64 / dt;
        s.down = down;
        s.up = up;
        push_hist(&mut s.down_hist, down);
        push_hist(&mut s.up_hist, up);

        let was_down = s.down_high;
        let was_up = s.up_high;
        s.down_high = down >= settings.down_threshold();
        s.up_high = up >= settings.up_threshold();

        if settings.alert_popup {
            let cooled =
                |t: Option<Instant>| t.map_or(true, |t| now.duration_since(t) > POP_COOLDOWN);
            if s.down_high && !was_down && cooled(s.last_pop_down) {
                s.last_pop_down = Some(now);
                pops.push(("down", down));
            } else if s.up_high && !was_up && cooled(s.last_pop_up) {
                s.last_pop_up = Some(now);
                pops.push(("up", up));
            }
        }
        s.tick()
    };

    let _ = app.emit("speed:tick", &tick);
    for (dir, value) in pops {
        st.bus.upsert(alert_activity(dir, value, &settings));
    }
}

fn alert_activity(dir: &str, value: f64, s: &Settings) -> Activity {
    let now = util::now_ms();
    let (val, unit) = if dir == "down" {
        (s.down_warn_val, s.down_warn_unit.clone())
    } else {
        (s.up_warn_val, s.up_warn_unit.clone())
    };
    let mut a = Activity::new(&format!("speed-alert:{dir}"), "speed", "alert", "");
    a.priority = 80;
    a.slot = "none".into();
    a.popup = true;
    a.popup_key = now.to_string();
    a.expires_at = Some(now + 6_000);
    a.data = json!({ "dir": dir, "value": value, "thresholdVal": val, "thresholdUnit": unit });
    a
}

// ------------------------------------------------------------- app sampling

#[derive(Default)]
struct ProcNames {
    map: HashMap<u32, Option<String>>,
    born: Option<Instant>,
}

fn sample_apps(app: &AppHandle, names: &mut ProcNames) {
    if names
        .born
        .map_or(true, |b| b.elapsed() > Duration::from_secs(300))
    {
        names.map.clear();
        names.born = Some(Instant::now());
    }
    let mut active: HashSet<String> = HashSet::new();
    for pid in win::established_pids() {
        if pid <= 4 {
            continue;
        }
        let name = names
            .map
            .entry(pid)
            .or_insert_with(|| win::process_name(pid))
            .clone();
        if let Some(n) = name {
            if !IGNORED_PROCESSES.contains(&n.to_lowercase().as_str()) {
                active.insert(n);
            }
        }
    }
    if active.is_empty() {
        return;
    }
    let (day, hour) = util::day_hour_now();
    let st = app.state::<AppState>();
    if let Ok(mut s) = st.speed.lock() {
        for n in active {
            *s.pending_apps.entry((day.clone(), hour, n)).or_insert(0) += 5;
        }
    };
}

// ------------------------------------------------------------- persistence

/// Writes pending usage + session counters to SQLite.
pub fn flush(app: &AppHandle) {
    let st = app.state::<AppState>();
    let (pending, pending_apps, sr, ss) = match st.speed.lock() {
        Ok(mut s) => (
            std::mem::take(&mut s.pending),
            std::mem::take(&mut s.pending_apps),
            s.session_recv,
            s.session_sent,
        ),
        Err(_) => return,
    };
    let persisted = match st.persisted.lock() {
        Ok(mut p) => {
            p.session_recv = sr;
            p.session_sent = ss;
            p.clone()
        }
        Err(_) => return,
    };
    if let Ok(conn) = st.db.lock() {
        if let Err(e) = db::add_usage(&conn, &pending) {
            eprintln!("[speed] usage write failed: {e}");
        }
        if let Err(e) = db::add_app_usage(&conn, &pending_apps) {
            eprintln!("[speed] app usage write failed: {e}");
        }
        if let Ok(json) = serde_json::to_string(&persisted) {
            let _ = db::kv_set(&conn, "state", &json);
        }
    };
}

fn prune(app: &AppHandle) {
    let cutoff = util::day_key(util::today() - chrono::Duration::days(400));
    let st = app.state::<AppState>();
    if let Ok(conn) = st.db.lock() {
        let _ = db::prune_apps(&conn, &cutoff);
    };
}

pub fn snapshot(app: &AppHandle) -> Option<SpeedSnapshot> {
    let st = app.state::<AppState>();
    let s = st.speed.lock().ok()?;
    Some(SpeedSnapshot {
        tick: s.tick(),
        down_hist: s.down_hist.iter().copied().collect(),
        up_hist: s.up_hist.iter().copied().collect(),
    })
}

pub fn reset_session(app: &AppHandle) {
    let st = app.state::<AppState>();
    let tick = match st.speed.lock() {
        Ok(mut s) => {
            s.session_recv = 0;
            s.session_sent = 0;
            Some(s.tick())
        }
        Err(_) => None,
    };
    flush(app);
    if let Some(t) = tick {
        let _ = app.emit("speed:tick", &t);
    }
}

// ------------------------------------------------------------- report

fn month_shift(y: i32, m: u32, delta: i32) -> (i32, u32) {
    let total = y * 12 + (m as i32 - 1) + delta;
    (total.div_euclid(12), (total.rem_euclid(12) + 1) as u32)
}

fn top_apps(m: Option<&HashMap<String, u64>>) -> Vec<String> {
    let Some(m) = m else { return Vec::new() };
    let mut v: Vec<(&String, &u64)> = m.iter().collect();
    v.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    v.into_iter().take(3).map(|(k, _)| k.clone()).collect()
}

/// `mode`: `daily` (today in 3-hour blocks), `weekly` (7 days) or `monthly` (6 months).
pub fn report(app: &AppHandle, mode: &str) -> Result<UsageReport, String> {
    flush(app);
    let st = app.state::<AppState>();
    let conn = st.db.lock().map_err(util::err)?;
    let today = util::today();
    let today_key = util::day_key(today);
    let mut buckets: Vec<Bucket> = Vec::new();

    match mode {
        "weekly" => {
            let since = util::day_key(today - chrono::Duration::days(6));
            let sums = db::daily_sums_since(&conn, &since).map_err(util::err)?;
            let apps = db::apps_by_day_since(&conn, &since).map_err(util::err)?;
            for i in (0..7i64).rev() {
                let key = util::day_key(today - chrono::Duration::days(i));
                let (recv, sent) = sums.get(&key).copied().unwrap_or((0, 0));
                let top = top_apps(apps.get(&key));
                buckets.push(Bucket {
                    key,
                    recv,
                    sent,
                    current: i == 0,
                    apps: top,
                });
            }
        }
        "monthly" => {
            let (y, m) = (today.year(), today.month());
            let (fy, fm) = month_shift(y, m, -5);
            let since = format!("{fy:04}-{fm:02}-01");
            let sums = db::monthly_sums_since(&conn, &since).map_err(util::err)?;
            let apps = db::apps_by_month_since(&conn, &since).map_err(util::err)?;
            for back in (0..6i32).rev() {
                let (yy, mm) = month_shift(y, m, -back);
                let key = format!("{yy:04}-{mm:02}");
                let (recv, sent) = sums.get(&key).copied().unwrap_or((0, 0));
                let top = top_apps(apps.get(&key));
                buckets.push(Bucket {
                    key,
                    recv,
                    sent,
                    current: back == 0,
                    apps: top,
                });
            }
        }
        _ => {
            let hours = db::hourly(&conn, &today_key).map_err(util::err)?;
            let apps = db::apps_by_hour(&conn, &today_key).map_err(util::err)?;
            let current_block = util::day_hour_now().1 / 3;
            for b in 0..8u32 {
                let (mut recv, mut sent) = (0u64, 0u64);
                let mut agg: HashMap<String, u64> = HashMap::new();
                for h in (b * 3)..(b * 3 + 3) {
                    recv += hours[h as usize].0;
                    sent += hours[h as usize].1;
                    if let Some(m) = apps.get(&h) {
                        for (k, v) in m {
                            *agg.entry(k.clone()).or_insert(0) += *v;
                        }
                    }
                }
                buckets.push(Bucket {
                    key: format!("{:02}", b * 3),
                    recv,
                    sent,
                    current: b == current_block,
                    apps: top_apps(Some(&agg)),
                });
            }
        }
    }

    let sum7 = db::sum_since(&conn, &util::day_key(today - chrono::Duration::days(6)))
        .map_err(util::err)?;
    let month_first = util::day_key(today.with_day(1).unwrap_or(today));
    let month = db::sum_since(&conn, &month_first).map_err(util::err)?;
    let recv = buckets.iter().map(|b| b.recv).sum();
    let sent = buckets.iter().map(|b| b.sent).sum();
    let mode = match mode {
        "weekly" | "monthly" => mode.to_string(),
        _ => "daily".to_string(),
    };
    Ok(UsageReport {
        mode,
        today: today_key,
        buckets,
        recv,
        sent,
        sum7,
        month,
    })
}

// ------------------------------------------------------------- V.3 import

/// Imports `netspeed_stats.json` from NetSpeed Monitor V.2/V.3. Safe to run twice.
pub fn import_v3(app: &AppHandle, path: &std::path::Path) -> Result<u32, String> {
    let text = std::fs::read_to_string(path).map_err(util::err)?;
    let root: serde_json::Value = serde_json::from_str(&text).map_err(util::err)?;
    let days = root
        .get("days")
        .and_then(|v| v.as_object())
        .ok_or_else(|| "no_days".to_string())?;

    let st = app.state::<AppState>();
    let mut count = 0u32;
    {
        let conn = st.db.lock().map_err(util::err)?;
        for (day, info) in days {
            if day.len() != 10 {
                continue;
            }
            let total_r = info.get("recv").and_then(|v| v.as_u64()).unwrap_or(0);
            let total_s = info.get("sent").and_then(|v| v.as_u64()).unwrap_or(0);
            let (mut hours_r, mut hours_s) = (0u64, 0u64);
            let (mut h0_r, mut h0_s) = (0u64, 0u64);

            if let Some(hours) = info.get("hours").and_then(|v| v.as_object()) {
                for (hk, hv) in hours {
                    let Ok(h) = hk.parse::<u32>() else { continue };
                    if h > 23 {
                        continue;
                    }
                    let r = hv.get("recv").and_then(|v| v.as_u64()).unwrap_or(0);
                    let s = hv.get("sent").and_then(|v| v.as_u64()).unwrap_or(0);
                    hours_r += r;
                    hours_s += s;
                    if h == 0 {
                        h0_r = r;
                        h0_s = s;
                    }
                    db::max_usage(&conn, day, h, r, s).map_err(util::err)?;
                    if let Some(apps) = hv.get("apps").and_then(|v| v.as_object()) {
                        for (name, secs) in apps {
                            db::max_app_usage(&conn, day, h, name, secs.as_u64().unwrap_or(0))
                                .map_err(util::err)?;
                        }
                    }
                }
            } else if let Some(apps) = info.get("apps").and_then(|v| v.as_object()) {
                for (name, secs) in apps {
                    db::max_app_usage(&conn, day, 0, name, secs.as_u64().unwrap_or(0))
                        .map_err(util::err)?;
                }
            }

            // Days without hourly detail (or a partial breakdown) keep their total in hour 0.
            let rest_r = total_r.saturating_sub(hours_r);
            let rest_s = total_s.saturating_sub(hours_s);
            if rest_r > 0 || rest_s > 0 {
                db::max_usage(&conn, day, 0, h0_r + rest_r, h0_s + rest_s).map_err(util::err)?;
            }
            count += 1;
        }
        db::kv_set(&conn, "v3_imported", &path.display().to_string()).map_err(util::err)?;
    }

    // Refresh today's counter in case today's history was imported.
    let (day, _) = util::day_hour_now();
    let totals = st
        .db
        .lock()
        .ok()
        .and_then(|conn| db::day_totals(&conn, &day).ok());
    if let (Some((r, s)), Ok(mut sp)) = (totals, st.speed.lock()) {
        if sp.today_key == day {
            let pending_today: (u64, u64) = sp
                .pending
                .iter()
                .filter(|((d, _), _)| *d == day)
                .fold((0, 0), |acc, (_, v)| (acc.0 + v.0, acc.1 + v.1));
            sp.today_recv = r + pending_today.0;
            sp.today_sent = s + pending_today.1;
        }
    }
    Ok(count)
}

/// Copies the V.3 alert / placement preferences on the very first run.
pub fn import_v3_settings(path: &std::path::Path, base: &Settings) -> Option<Settings> {
    let text = std::fs::read_to_string(path).ok()?;
    let root: serde_json::Value = serde_json::from_str(&text).ok()?;
    let s = root.get("settings")?.as_object()?;
    let mut out = base.clone();
    let flag = |k: &str, d: bool| s.get(k).and_then(|v| v.as_bool()).unwrap_or(d);
    out.alert_pulse = flag("alert_enabled", out.alert_pulse);
    out.alert_popup = flag("alert_pop", out.alert_popup);
    out.hover_expand = flag("hover_expand", out.hover_expand);
    if !flag("dock_top", true) {
        out.position = "free".into();
    }
    out.splash_enabled = flag("splash_enabled", out.splash_enabled);
    if let Some(v) = s.get("down_warn_val").and_then(|v| v.as_f64()) {
        out.down_warn_val = v;
    }
    if let Some(v) = s.get("down_warn_unit").and_then(|v| v.as_str()) {
        out.down_warn_unit = v.to_string();
    }
    if let Some(v) = s.get("up_warn_val").and_then(|v| v.as_f64()) {
        out.up_warn_val = v;
    }
    if let Some(v) = s.get("up_warn_unit").and_then(|v| v.as_str()) {
        out.up_warn_unit = v.to_string();
    }
    Some(out.sanitize())
}
