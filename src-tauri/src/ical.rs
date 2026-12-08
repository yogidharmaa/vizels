//! Read-only iCal (`.ics` / RFC 5545) calendar subscriptions.
//!
//! Feed metadata (id, name, host, colour, enabled flag, custom reminder minutes)
//! is stored as JSON in SQLite `kv["ical_feeds"]`. Full subscription URLs — which
//! often embed private auth tokens such as Moodle's `authtoken` — are stored only
//! in Windows Credential Manager (`Vizels/ical-<id>`), never in SQLite or logs.
//!
//! Parsed events use the same [`CalEvent`] shape as Google Calendar and feed into
//! `google::check_calendar_alerts` so notch countdowns, pop-ups, Windows toasts,
//! notification history, and meeting "Join" buttons work identically even without
//! a Google account connected.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use std::time::Duration;

use chrono::{Datelike, FixedOffset, Local, NaiveDate, NaiveDateTime, TimeZone, Utc, Weekday};
use rand::RngCore;
use reqwest::{header, Client, StatusCode, Url};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager};

use crate::google::{self, CalEvent};
use crate::state::AppState;
use crate::{db, util, win};

const KV_KEY: &str = "ical_feeds";
const CRED_PREFIX: &str = "Vizels/ical-";

/// Background poll interval (15 min — polite to campus LMS servers).
const SYNC_INTERVAL_SECS: u64 = 15 * 60;
/// Opening Home / Calendar refreshes feeds older than 2 min.
const STALE_MS: i64 = 120_000;
const MAX_BACKOFF_SECS: u64 = 900;
const MAX_FEEDS: usize = 12;
const MAX_ICS_BYTES: usize = 5 * 1024 * 1024;
const MAX_URL_BYTES: usize = 2500;
const MAX_EVENTS_PER_FEED: usize = 500;
const MAX_RRULE_INSTANCES: usize = 200;
const PAST_DAYS: i64 = 60;
const FUTURE_DAYS: i64 = 180;

pub const DEFAULT_COLOR: &str = "#D81B60";
pub const DEFAULT_REMINDERS: [i64; 2] = [10, 60];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IcalFeedStored {
    pub id: String,
    pub name: String,
    pub host: String,
    pub color: String,
    pub enabled: bool,
    #[serde(default = "default_reminders_vec")]
    pub reminders: Vec<i64>,
}

fn default_reminders_vec() -> Vec<i64> {
    DEFAULT_REMINDERS.to_vec()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IcalFeed {
    pub id: String,
    pub name: String,
    pub host: String,
    pub color: String,
    pub enabled: bool,
    pub reminders: Vec<i64>,
    pub last_sync: Option<i64>,
    pub event_count: usize,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IcalData {
    pub feeds: Vec<IcalFeed>,
    pub events: Vec<CalEvent>,
    pub last_sync: Option<i64>,
}

#[derive(Debug, Clone, Default)]
pub struct FeedCache {
    pub events: Vec<CalEvent>,
    pub last_sync: Option<i64>,
    pub error: Option<String>,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

#[derive(Default)]
pub struct IcalState {
    pub feeds: Vec<IcalFeedStored>,
    pub cache: HashMap<String, FeedCache>,
    pub backoff: u64,
    pub last_sync: Option<i64>,
}

impl IcalState {
    pub fn load(conn: &Connection) -> Self {
        let mut feeds: Vec<IcalFeedStored> = db::kv_get(conn, KV_KEY)
            .and_then(|raw| serde_json::from_str::<Vec<IcalFeedStored>>(&raw).ok())
            .unwrap_or_default();
        for f in &mut feeds {
            f.color = google::clean_hex(&f.color).unwrap_or_else(|| DEFAULT_COLOR.to_string());
            f.reminders = google::clean_reminders(&f.reminders);
            f.name = clean_name(&f.name, &f.host);
        }
        feeds.retain(|f| is_valid_id(&f.id));
        feeds.truncate(MAX_FEEDS);
        Self {
            feeds,
            ..Self::default()
        }
    }
}

fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn new_id() -> String {
    let mut buf = [0u8; 6];
    rand::thread_rng().fill_bytes(&mut buf);
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

fn cred_target(id: &str) -> String {
    format!("{CRED_PREFIX}{id}")
}

fn clean_name(raw: &str, fallback: &str) -> String {
    let s: String = raw.trim().chars().take(60).collect();
    if s.is_empty() {
        fallback.trim().chars().take(60).collect()
    } else {
        s
    }
}

fn http() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        Client::builder()
            .timeout(Duration::from_secs(20))
            .user_agent(format!("Vizels/{}", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_default()
    })
}

/// Normalises `webcal(s)://` to `https://` and verifies the URL is safe and fits
/// inside Windows Credential Manager. Never includes the query string in errors.
pub fn normalize_url(raw: &str) -> Result<(String, String), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("bad_url".into());
    }
    let rewritten = if let Some(rest) = strip_prefix_ci(trimmed, "webcals://") {
        format!("https://{rest}")
    } else if let Some(rest) = strip_prefix_ci(trimmed, "webcal://") {
        format!("https://{rest}")
    } else {
        trimmed.to_string()
    };
    if rewritten.len() > MAX_URL_BYTES {
        return Err("url_too_long".into());
    }
    let parsed = Url::parse(&rewritten).map_err(|_| "bad_url".to_string())?;
    let host = parsed
        .host_str()
        .filter(|h| !h.is_empty())
        .ok_or_else(|| "bad_url".to_string())?
        .to_lowercase();
    let allowed = parsed.scheme() == "https"
        || (parsed.scheme() == "http" && matches!(host.as_str(), "localhost" | "127.0.0.1"));
    if !allowed {
        return Err("bad_scheme".into());
    }
    Ok((parsed.into(), host))
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix) {
        Some(&s[prefix.len()..])
    } else {
        None
    }
}

fn persist_feeds(st: &AppState, feeds: &[IcalFeedStored]) -> Result<(), String> {
    let json = serde_json::to_string(feeds).map_err(util::err)?;
    let conn = st.db.lock().map_err(util::err)?;
    db::kv_set(&conn, KV_KEY, &json).map_err(util::err)
}

fn to_public_feed(f: &IcalFeedStored, cache: Option<&FeedCache>) -> IcalFeed {
    IcalFeed {
        id: f.id.clone(),
        name: f.name.clone(),
        host: f.host.clone(),
        color: f.color.clone(),
        enabled: f.enabled,
        reminders: f.reminders.clone(),
        last_sync: cache.and_then(|c| c.last_sync),
        event_count: cache.map_or(0, |c| c.events.len()),
        error: cache.and_then(|c| c.error.clone()),
    }
}

/// Snapshot sent to the UI (`ical_get` and `ical:data`).
pub fn data(app: &AppHandle) -> IcalData {
    let st = app.state::<AppState>();
    let cal_on = st.settings().calendar_enabled;
    let Ok(ic) = st.ical.lock() else {
        return IcalData {
            feeds: Vec::new(),
            events: Vec::new(),
            last_sync: None,
        };
    };
    let feeds: Vec<IcalFeed> = ic
        .feeds
        .iter()
        .map(|f| to_public_feed(f, ic.cache.get(&f.id)))
        .collect();
    let events = if cal_on {
        collect_enabled_events(&ic)
    } else {
        Vec::new()
    };
    IcalData {
        feeds,
        events,
        last_sync: ic.last_sync,
    }
}

/// Active iCal events (with `reminders` intact) for `google::check_calendar_alerts`.
pub fn active_events(app: &AppHandle) -> Vec<CalEvent> {
    let st = app.state::<AppState>();
    let Ok(ic) = st.ical.lock() else {
        return Vec::new();
    };
    collect_enabled_events(&ic)
}

fn collect_enabled_events(ic: &IcalState) -> Vec<CalEvent> {
    let mut out: Vec<CalEvent> = Vec::new();
    for f in &ic.feeds {
        if !f.enabled {
            continue;
        }
        if let Some(c) = ic.cache.get(&f.id) {
            out.extend(c.events.iter().cloned());
        }
    }
    out.sort_by(|a, b| a.start.cmp(&b.start).then_with(|| a.title.cmp(&b.title)));
    out
}

pub fn emit_data(app: &AppHandle) {
    let payload = data(app);
    let _ = app.emit("ical:data", &payload);
}

fn sync_window() -> (i64, i64) {
    let today = util::today();
    let from = util::day_start_ms(today - chrono::Duration::days(PAST_DAYS));
    let to = util::day_start_ms(today + chrono::Duration::days(FUTURE_DAYS));
    (from, to)
}

// ------------------------------------------------------------------ HTTP fetch

enum FetchOutcome {
    NotModified,
    Body {
        text: String,
        etag: Option<String>,
        last_modified: Option<String>,
    },
}

async fn fetch_ics(
    url: &str,
    etag: Option<&str>,
    last_modified: Option<&str>,
) -> Result<FetchOutcome, String> {
    let mut req = http()
        .get(url)
        .header(header::ACCEPT, "text/calendar, text/plain;q=0.8, */*;q=0.5");
    if let Some(tag) = etag.filter(|s| !s.is_empty()) {
        req = req.header(header::IF_NONE_MATCH, tag);
    }
    if let Some(lm) = last_modified.filter(|s| !s.is_empty()) {
        req = req.header(header::IF_MODIFIED_SINCE, lm);
    }
    let mut resp = req.send().await.map_err(|e| {
        if e.is_timeout() || e.is_connect() {
            "network".to_string()
        } else {
            "fetch_failed".to_string()
        }
    })?;
    let status = resp.status();
    if status == StatusCode::NOT_MODIFIED {
        return Ok(FetchOutcome::NotModified);
    }
    if !status.is_success() {
        return Err(format!("http_{}", status.as_u16()));
    }
    if resp.content_length().map_or(false, |n| n > MAX_ICS_BYTES as u64) {
        return Err("too_large".into());
    }
    let new_etag = resp
        .headers()
        .get(header::ETAG)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let new_lm = resp
        .headers()
        .get(header::LAST_MODIFIED)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);

    let mut bytes: Vec<u8> = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(|_| "network".to_string())? {
        if bytes.len().saturating_add(chunk.len()) > MAX_ICS_BYTES {
            return Err("too_large".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Ok(FetchOutcome::Body {
        text,
        etag: new_etag,
        last_modified: new_lm,
    })
}

// ------------------------------------------------------------------ commands

/// Adds a new iCal subscription, fetching and validating it immediately before saving.
pub async fn add_feed(
    app: &AppHandle,
    name: &str,
    url: &str,
    color: Option<&str>,
    reminders: Option<&[i64]>,
) -> Result<IcalFeed, String> {
    let (norm_url, host) = normalize_url(url)?;
    {
        let st = app.state::<AppState>();
        let count = st.ical.lock().map(|ic| ic.feeds.len()).unwrap_or(0);
        if count >= MAX_FEEDS {
            return Err("too_many".into());
        }
    }
    let id = new_id();
    let picked_color = color
        .and_then(google::clean_hex)
        .unwrap_or_else(|| DEFAULT_COLOR.to_string());
    let rems = match reminders {
        Some(list) => google::clean_reminders(list),
        None => DEFAULT_REMINDERS.to_vec(),
    };
    let fetched = fetch_ics(&norm_url, None, None).await?;
    let (text, etag, last_modified) = match fetched {
        FetchOutcome::Body {
            text,
            etag,
            last_modified,
        } => (text, etag, last_modified),
        FetchOutcome::NotModified => return Err("invalid_ics".into()),
    };

    let mut stored = IcalFeedStored {
        id: id.clone(),
        name: clean_name(name, &host),
        host: host.clone(),
        color: picked_color,
        enabled: true,
        reminders: rems,
    };
    let (from, to) = sync_window();
    let parsed = parse_ics(&text, &stored, from, to)?;
    if name.trim().is_empty() {
        if let Some(cal_name) = parsed.cal_name.as_deref() {
            stored.name = clean_name(cal_name, &host);
        }
    }

    win::cred_write(&cred_target(&id), &norm_url)?;
    let now = util::now_ms();
    let cache_entry = FeedCache {
        events: parsed.events,
        last_sync: Some(now),
        error: None,
        etag,
        last_modified,
    };
    let pub_feed = to_public_feed(&stored, Some(&cache_entry));

    let st = app.state::<AppState>();
    let snapshot_feeds = {
        let mut ic = st.ical.lock().map_err(util::err)?;
        ic.feeds.push(stored);
        ic.cache.insert(id.clone(), cache_entry);
        ic.last_sync = Some(now);
        ic.feeds.clone()
    };
    if let Err(e) = persist_feeds(&st, &snapshot_feeds) {
        win::cred_delete(&cred_target(&id));
        if let Ok(mut ic) = st.ical.lock() {
            ic.feeds.retain(|f| f.id != id);
            ic.cache.remove(&id);
        }
        return Err(e);
    }

    emit_data(app);
    google::check_calendar_alerts(app);
    Ok(pub_feed)
}

/// Edits a feed's label, colour, enabled toggle, custom reminder minutes, and optionally its URL.
pub async fn update_feed(
    app: &AppHandle,
    id: &str,
    name: &str,
    color: &str,
    enabled: bool,
    reminders: &[i64],
    new_url: Option<&str>,
) -> Result<IcalFeed, String> {
    if !is_valid_id(id) {
        return Err("not_found".into());
    }
    let st = app.state::<AppState>();
    let existing = st
        .ical
        .lock()
        .map_err(util::err)?
        .feeds
        .iter()
        .find(|f| f.id == id)
        .cloned()
        .ok_or_else(|| "not_found".to_string())?;

    let mut updated = existing.clone();
    updated.color = google::clean_hex(color).unwrap_or_else(|| existing.color.clone());
    updated.enabled = enabled;
    updated.reminders = google::clean_reminders(reminders);

    let url_change = new_url.map(str::trim).filter(|s| !s.is_empty());
    let mut replaced_cache: Option<FeedCache> = None;
    let mut normalized_new_url: Option<String> = None;
    if let Some(raw_url) = url_change {
        let (norm_url, host) = normalize_url(raw_url)?;
        updated.host = host.clone();
        updated.name = clean_name(name, &host);
        let fetched = fetch_ics(&norm_url, None, None).await?;
        let (text, etag, last_modified) = match fetched {
            FetchOutcome::Body {
                text,
                etag,
                last_modified,
            } => (text, etag, last_modified),
            FetchOutcome::NotModified => return Err("invalid_ics".into()),
        };
        let (from, to) = sync_window();
        let parsed = parse_ics(&text, &updated, from, to)?;
        if name.trim().is_empty() {
            if let Some(cal_name) = parsed.cal_name.as_deref() {
                updated.name = clean_name(cal_name, &host);
            }
        }
        replaced_cache = Some(FeedCache {
            events: parsed.events,
            last_sync: Some(util::now_ms()),
            error: None,
            etag,
            last_modified,
        });
        normalized_new_url = Some(norm_url);
    } else {
        updated.name = clean_name(name, &existing.host);
    }

    if let Some(u) = normalized_new_url {
        win::cred_write(&cred_target(id), &u)?;
    }

    let (snapshot_feeds, pub_feed) = {
        let mut ic = st.ical.lock().map_err(util::err)?;
        let slot = ic
            .feeds
            .iter_mut()
            .find(|f| f.id == id)
            .ok_or_else(|| "not_found".to_string())?;
        *slot = updated.clone();
        if let Some(c) = replaced_cache {
            ic.last_sync = c.last_sync;
            ic.cache.insert(id.to_string(), c);
        } else if let Some(c) = ic.cache.get_mut(id) {
            // Apply colour and reminder changes to already cached events right away.
            for ev in &mut c.events {
                ev.color = Some(updated.color.clone());
                ev.reminders = if ev.all_day {
                    Vec::new()
                } else {
                    updated.reminders.clone()
                };
            }
        }
        let pub_feed = to_public_feed(&updated, ic.cache.get(id));
        (ic.feeds.clone(), pub_feed)
    };
    persist_feeds(&st, &snapshot_feeds)?;

    if !enabled {
        st.bus.remove_prefix(&format!("cal:ical:{id}:"));
    } else if !existing.enabled && url_change.is_none() {
        st.ical_wake.notify_one();
    }

    emit_data(app);
    google::check_calendar_alerts(app);
    Ok(pub_feed)
}

/// Removes a subscription, deleting its URL from Windows Credential Manager.
pub fn remove_feed(app: &AppHandle, id: &str) -> Result<(), String> {
    if !is_valid_id(id) {
        return Err("not_found".into());
    }
    let st = app.state::<AppState>();
    let snapshot_feeds = {
        let mut ic = st.ical.lock().map_err(util::err)?;
        let before = ic.feeds.len();
        ic.feeds.retain(|f| f.id != id);
        if ic.feeds.len() == before {
            return Err("not_found".into());
        }
        ic.cache.remove(id);
        ic.last_sync = ic.cache.values().filter_map(|c| c.last_sync).max();
        ic.feeds.clone()
    };
    win::cred_delete(&cred_target(id));
    persist_feeds(&st, &snapshot_feeds)?;
    st.bus.remove_prefix(&format!("cal:ical:{id}:"));
    emit_data(app);
    google::check_calendar_alerts(app);
    Ok(())
}

/// Manual sync (`force`) or stale refresh when Home / Calendar opens.
pub fn sync_now(app: &AppHandle, force: bool) {
    let st = app.state::<AppState>();
    let (has_enabled, fresh) = match st.ical.lock() {
        Ok(ic) => {
            let has = ic.feeds.iter().any(|f| f.enabled);
            let fresh = ic
                .last_sync
                .map_or(false, |t| util::now_ms() - t < STALE_MS);
            (has, fresh)
        }
        Err(_) => (false, false),
    };
    if !has_enabled || (!force && fresh) {
        return;
    }
    st.ical_wake.notify_one();
}

// ------------------------------------------------------------------ background sync

async fn sync_all(app: &AppHandle) -> bool {
    let st = app.state::<AppState>();
    let jobs: Vec<(IcalFeedStored, Option<String>, Option<String>)> = match st.ical.lock() {
        Ok(ic) => ic
            .feeds
            .iter()
            .filter(|f| f.enabled)
            .map(|f| {
                let c = ic.cache.get(&f.id);
                (
                    f.clone(),
                    c.and_then(|x| x.etag.clone()),
                    c.and_then(|x| x.last_modified.clone()),
                )
            })
            .collect(),
        Err(_) => return true,
    };
    if jobs.is_empty() {
        return true;
    }

    let (from, to) = sync_window();
    let mut any_err = false;
    let now = util::now_ms();

    for (feed, etag, lm) in jobs {
        let Some(url) = win::cred_read(&cred_target(&feed.id)) else {
            any_err = true;
            if let Ok(mut ic) = st.ical.lock() {
                ic.cache.entry(feed.id.clone()).or_default().error = Some("missing_url".into());
            }
            continue;
        };
        match fetch_ics(&url, etag.as_deref(), lm.as_deref()).await {
            Ok(FetchOutcome::NotModified) => {
                if let Ok(mut ic) = st.ical.lock() {
                    let c = ic.cache.entry(feed.id.clone()).or_default();
                    c.last_sync = Some(now);
                    c.error = None;
                    ic.last_sync = Some(now);
                }
            }
            Ok(FetchOutcome::Body {
                text,
                etag: new_etag,
                last_modified: new_lm,
            }) => match parse_ics(&text, &feed, from, to) {
                Ok(parsed) => {
                    if let Ok(mut ic) = st.ical.lock() {
                        // Only write back if the feed still exists (wasn't removed mid-fetch).
                        if ic.feeds.iter().any(|f| f.id == feed.id) {
                            ic.cache.insert(
                                feed.id.clone(),
                                FeedCache {
                                    events: parsed.events,
                                    last_sync: Some(now),
                                    error: None,
                                    etag: new_etag,
                                    last_modified: new_lm,
                                },
                            );
                            ic.last_sync = Some(now);
                        }
                    }
                }
                Err(code) => {
                    any_err = true;
                    eprintln!("[ical] {}: {code}", feed.host);
                    if let Ok(mut ic) = st.ical.lock() {
                        ic.cache.entry(feed.id.clone()).or_default().error = Some(code);
                    }
                }
            },
            Err(code) => {
                any_err = true;
                eprintln!("[ical] {}: {code}", feed.host);
                if let Ok(mut ic) = st.ical.lock() {
                    ic.cache.entry(feed.id.clone()).or_default().error = Some(code);
                }
            }
        }
    }

    emit_data(app);
    google::check_calendar_alerts(app);
    !any_err
}

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(3)).await;
        loop {
            let (cal_on, has_feeds, backoff) = {
                let st = app.state::<AppState>();
                let cal_on = st.settings().calendar_enabled;
                let (has, backoff) = st
                    .ical
                    .lock()
                    .map(|ic| (ic.feeds.iter().any(|f| f.enabled), ic.backoff))
                    .unwrap_or((false, 0));
                (cal_on, has, backoff)
            };
            let mut wait = if backoff > 0 {
                backoff
            } else {
                SYNC_INTERVAL_SECS
            };
            if cal_on && has_feeds {
                let ok = sync_all(&app).await;
                let st = app.state::<AppState>();
                if let Ok(mut ic) = st.ical.lock() {
                    ic.backoff = if ok {
                        0
                    } else {
                        (ic.backoff.max(30) * 2).min(MAX_BACKOFF_SECS)
                    };
                    wait = if ic.backoff > 0 {
                        ic.backoff
                    } else {
                        SYNC_INTERVAL_SECS
                    };
                };
            }
            let notified = {
                let st = app.state::<AppState>();
                tokio::time::timeout(Duration::from_secs(wait), st.ical_wake.notified())
                    .await
                    .is_ok()
            };
            if notified {
                if let Ok(mut ic) = app.state::<AppState>().ical.lock() {
                    ic.backoff = 0;
                };
            }
        }
    });
}

// ------------------------------------------------------------------ RFC 5545 parser

pub struct ParsedCal {
    pub cal_name: Option<String>,
    pub events: Vec<CalEvent>,
}

#[derive(Default)]
struct RawEvent {
    uid: Option<String>,
    summary: Option<String>,
    description: Option<String>,
    location: Option<String>,
    categories: Vec<String>,
    url: Option<String>,
    status: Option<String>,
    dtstart: Option<IcsTime>,
    dtend: Option<IcsTime>,
    duration_ms: Option<i64>,
    rrule: Option<String>,
    exdates: Vec<i64>,
}

#[derive(Debug, Clone, Copy)]
struct IcsTime {
    ms: i64,
    all_day: bool,
    /// Naive date for all-day expansion (DST-safe).
    date: Option<NaiveDate>,
    /// Fixed offset if `TZID` or `Z` specified; `None` = floating local.
    fixed_tz: Option<FixedOffset>,
}

/// Unfolds RFC 5545 continuation lines (CRLF or LF followed by space or horizontal tab).
fn unfold(raw: &str) -> Vec<String> {
    let text = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let mut lines: Vec<String> = Vec::new();
    for piece in text.split('\n') {
        let line = piece.strip_suffix('\r').unwrap_or(piece);
        if let Some(rest) = line.strip_prefix(' ').or_else(|| line.strip_prefix('\t')) {
            if let Some(prev) = lines.last_mut() {
                prev.push_str(rest);
                continue;
            }
        }
        lines.push(line.to_string());
    }
    lines
}

/// Splits `NAME;P1=V1;P2="V:2":VALUE` into `(UPPER_NAME, params, value)`.
fn split_prop(line: &str) -> Option<(String, Vec<(String, String)>, &str)> {
    let mut in_quote = false;
    let mut colon = None;
    for (i, b) in line.bytes().enumerate() {
        match b {
            b'"' => in_quote = !in_quote,
            b':' if !in_quote => {
                colon = Some(i);
                break;
            }
            _ => {}
        }
    }
    let idx = colon?;
    let head = &line[..idx];
    let value = &line[idx + 1..];

    let mut parts: Vec<&str> = Vec::new();
    let mut start = 0usize;
    in_quote = false;
    for (i, b) in head.bytes().enumerate() {
        match b {
            b'"' => in_quote = !in_quote,
            b';' if !in_quote => {
                parts.push(&head[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&head[start..]);

    let name = parts.first()?.trim().to_ascii_uppercase();
    if name.is_empty() {
        return None;
    }
    let mut params = Vec::new();
    for p in parts.iter().skip(1) {
        if let Some((k, v)) = p.split_once('=') {
            let key = k.trim().to_ascii_uppercase();
            let val = v.trim().trim_matches('"').to_string();
            params.push((key, val));
        }
    }
    Some((name, params, value))
}

fn param<'a>(params: &'a [(String, String)], key: &str) -> Option<&'a str> {
    params
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.as_str())
}

/// RFC 5545 text unescaping (`\n`, `\N`, `\,`, `\;`, `\\`).
fn unescape_ics(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(',') => out.push(','),
                Some(';') => out.push(';'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Decodes HTML entities that LMS exports (notably Moodle) double-encode into SUMMARY/DESCRIPTION.
fn decode_html_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(rel) = s[i + 1..].find(';') {
                if rel > 0 && rel <= 10 {
                    let ent = &s[i + 1..i + 1 + rel];
                    let decoded = match ent {
                        "amp" => Some('&'),
                        "lt" => Some('<'),
                        "gt" => Some('>'),
                        "quot" => Some('"'),
                        "apos" => Some('\''),
                        "nbsp" => Some(' '),
                        _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                            u32::from_str_radix(&ent[2..], 16)
                                .ok()
                                .and_then(char::from_u32)
                        }
                        _ if ent.starts_with('#') => {
                            ent[1..].parse::<u32>().ok().and_then(char::from_u32)
                        }
                        _ => None,
                    };
                    if let Some(ch) = decoded {
                        out.push(if ch == '\u{00a0}' { ' ' } else { ch });
                        i += rel + 2;
                        continue;
                    }
                }
            }
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(if ch == '\u{00a0}' { ' ' } else { ch });
        i += ch.len_utf8();
    }
    out
}

fn clean_inline(s: &str) -> String {
    let decoded = decode_html_entities(&unescape_ics(s));
    let mut out = String::with_capacity(decoded.len());
    let mut prev_space = true;
    for ch in decoded.chars() {
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    out.trim_end().to_string()
}

fn clean_block(s: &str) -> String {
    decode_html_entities(&unescape_ics(s)).trim().to_string()
}

/// Maps common `TZID` labels (especially Indonesian & UTC zones) to fixed offsets.
/// Unknown zones fall back to the PC's local timezone.
fn tzid_offset(tzid: &str) -> Option<FixedOffset> {
    let clean = tzid.trim().trim_start_matches('/');
    let lower = clean.to_ascii_lowercase();
    let hours: Option<i32> = match lower.as_str() {
        "utc" | "etc/utc" | "etc/gmt" | "gmt" | "z" => Some(0),
        "asia/jakarta" | "asia/pontianak" | "asia/bangkok" | "asia/ho_chi_minh"
        | "se asia standard time" | "wib" => Some(7),
        "asia/makassar" | "asia/singapore" | "asia/kuala_lumpur" | "asia/hong_kong"
        | "asia/shanghai" | "asia/manila" | "singapore standard time" | "wita" => Some(8),
        "asia/jayapura" | "asia/tokyo" | "asia/seoul" | "tokyo standard time" | "wit" => Some(9),
        _ => {
            // POSIX sign inversion in Etc/GMT±N (`Etc/GMT-7` = UTC+7).
            if let Some(rest) = lower.strip_prefix("etc/gmt") {
                rest.parse::<i32>().ok().map(|n| -n)
            } else {
                None
            }
        }
    };
    hours.and_then(|h| FixedOffset::east_opt(h * 3600))
}

fn parse_ics_time(val: &str, params: &[(String, String)]) -> Option<IcsTime> {
    let v = val.trim();
    let is_date = param(params, "VALUE").map_or(false, |x| x.eq_ignore_ascii_case("DATE"));
    if is_date || (v.len() == 8 && v.bytes().all(|b| b.is_ascii_digit())) {
        let nd = NaiveDate::parse_from_str(v.get(..8)?, "%Y%m%d").ok()?;
        return Some(IcsTime {
            ms: util::day_start_ms(nd),
            all_day: true,
            date: Some(nd),
            fixed_tz: None,
        });
    }
    if let Some(core) = v.strip_suffix('Z').or_else(|| v.strip_suffix('z')) {
        let ndt = NaiveDateTime::parse_from_str(core, "%Y%m%dT%H%M%S").ok()?;
        let dt = Utc.from_utc_datetime(&ndt);
        return Some(IcsTime {
            ms: dt.timestamp_millis(),
            all_day: false,
            date: None,
            fixed_tz: FixedOffset::east_opt(0),
        });
    }
    let ndt = NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S").ok()?;
    if let Some(tz) = param(params, "TZID").and_then(tzid_offset) {
        if let Some(dt) = tz.from_local_datetime(&ndt).earliest() {
            return Some(IcsTime {
                ms: dt.timestamp_millis(),
                all_day: false,
                date: None,
                fixed_tz: Some(tz),
            });
        }
    }
    let dt = Local.from_local_datetime(&ndt).earliest()?;
    Some(IcsTime {
        ms: dt.timestamp_millis(),
        all_day: false,
        date: None,
        fixed_tz: None,
    })
}

/// Parses ISO 8601 duration `[+-]P[nW][nD][T[nH][nM][nS]]` into milliseconds.
fn parse_duration_ms(raw: &str) -> Option<i64> {
    let s = raw.trim();
    let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    let rest = rest.strip_prefix('P').or_else(|| rest.strip_prefix('p'))?;
    let mut in_time = false;
    let mut num: i64 = 0;
    let mut has_digit = false;
    let mut total_secs: i64 = 0;
    let mut any_unit = false;
    for ch in rest.chars() {
        if ch == 'T' || ch == 't' {
            in_time = true;
            continue;
        }
        if let Some(d) = ch.to_digit(10) {
            num = num.saturating_mul(10).saturating_add(i64::from(d));
            has_digit = true;
            continue;
        }
        if !has_digit {
            return None;
        }
        let mult: i64 = match (ch.to_ascii_uppercase(), in_time) {
            ('W', false) => 7 * 86_400,
            ('D', false) => 86_400,
            ('H', true) => 3_600,
            ('M', true) => 60,
            ('S', true) => 1,
            _ => return None,
        };
        total_secs = total_secs.saturating_add(num.saturating_mul(mult));
        num = 0;
        has_digit = false;
        any_unit = true;
    }
    if !any_unit || has_digit {
        return None;
    }
    let ms = total_secs.saturating_mul(1000);
    Some(if neg { -ms } else { ms })
}

fn parse_weekday(code: &str) -> Option<Weekday> {
    // Strip optional ordinal prefix like `1MO` or `-1FR`.
    let tail = code.trim_start_matches(|c: char| c.is_ascii_digit() || c == '+' || c == '-');
    match tail.to_ascii_uppercase().as_str() {
        "MO" => Some(Weekday::Mon),
        "TU" => Some(Weekday::Tue),
        "WE" => Some(Weekday::Wed),
        "TH" => Some(Weekday::Thu),
        "FR" => Some(Weekday::Fri),
        "SA" => Some(Weekday::Sat),
        "SU" => Some(Weekday::Sun),
        _ => None,
    }
}

fn shift_time_days(base: IcsTime, days: i64) -> Option<i64> {
    if base.all_day {
        let d = base.date? + chrono::Duration::days(days);
        return Some(util::day_start_ms(d));
    }
    if let Some(tz) = base.fixed_tz {
        let dt = tz.timestamp_millis_opt(base.ms).single()?;
        let ndt = dt.naive_local() + chrono::Duration::days(days);
        return tz.from_local_datetime(&ndt).earliest().map(|x| x.timestamp_millis());
    }
    let dt = Local.timestamp_millis_opt(base.ms).single()?;
    let ndt = dt.naive_local() + chrono::Duration::days(days);
    Local
        .from_local_datetime(&ndt)
        .earliest()
        .map(|x| x.timestamp_millis())
}

fn weekday_of(base: IcsTime) -> Option<Weekday> {
    if let Some(d) = base.date {
        return Some(d.weekday());
    }
    if let Some(tz) = base.fixed_tz {
        return tz.timestamp_millis_opt(base.ms).single().map(|d| d.weekday());
    }
    Local
        .timestamp_millis_opt(base.ms)
        .single()
        .map(|d| d.weekday())
}

/// Expands simple `DAILY` and `WEEKLY` recurrence rules inside `[win_from, win_to]`.
/// Returns `(occurrences, is_recurring)`.
fn expand_rrule(
    start: IcsTime,
    dur_ms: i64,
    rrule: Option<&str>,
    exdates: &[i64],
    win_from: i64,
    win_to: i64,
) -> (Vec<(i64, i64)>, bool) {
    let Some(rule) = rrule.filter(|s| !s.trim().is_empty()) else {
        return (vec![(start.ms, start.ms.saturating_add(dur_ms))], false);
    };
    let mut freq = "";
    let mut interval: i64 = 1;
    let mut count: Option<usize> = None;
    let mut until: Option<i64> = None;
    let mut byday: Vec<Weekday> = Vec::new();
    for part in rule.split(';') {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        match k.trim().to_ascii_uppercase().as_str() {
            "FREQ" => freq = v.trim(),
            "INTERVAL" => interval = v.trim().parse::<i64>().unwrap_or(1).clamp(1, 52),
            "COUNT" => count = v.trim().parse::<usize>().ok().map(|n| n.min(2000)),
            "UNTIL" => {
                if let Some(t) = parse_ics_time(v, &[]) {
                    until = Some(if t.all_day {
                        t.ms.saturating_add(86_400_000 - 1)
                    } else {
                        t.ms
                    });
                }
            }
            "BYDAY" => {
                for tok in v.split(',') {
                    if let Some(wd) = parse_weekday(tok.trim()) {
                        if !byday.contains(&wd) {
                            byday.push(wd);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    let excluded = |ms: i64| exdates.iter().any(|&x| (x - ms).abs() < 1000);
    let stop_at = until.map_or(win_to, |u| u.min(win_to));
    let mut out: Vec<(i64, i64)> = Vec::new();
    let mut seen_count = 0usize;

    let all_day_span = if start.all_day {
        (dur_ms / 86_400_000).max(1)
    } else {
        0
    };
    let make_end = |day_offset: i64, s_ms: i64| -> i64 {
        if start.all_day {
            shift_time_days(start, day_offset + all_day_span)
                .unwrap_or_else(|| s_ms.saturating_add(86_400_000))
        } else {
            s_ms.saturating_add(dur_ms)
        }
    };

    if freq.eq_ignore_ascii_case("DAILY") {
        let mut day_off = 0i64;
        for _ in 0..4000 {
            let Some(s_ms) = shift_time_days(start, day_off) else {
                break;
            };
            if s_ms > stop_at {
                break;
            }
            if count.map_or(false, |c| seen_count >= c) {
                break;
            }
            seen_count += 1;
            let e_ms = make_end(day_off, s_ms);
            if !excluded(s_ms) && e_ms.max(s_ms + 1) > win_from && s_ms < win_to {
                out.push((s_ms, e_ms));
                if out.len() >= MAX_RRULE_INSTANCES {
                    break;
                }
            }
            day_off += interval;
        }
        return (out, true);
    }

    if freq.eq_ignore_ascii_case("WEEKLY") {
        let Some(base_wd) = weekday_of(start) else {
            return (vec![(start.ms, start.ms.saturating_add(dur_ms))], false);
        };
        if byday.is_empty() {
            byday.push(base_wd);
        }
        let base_idx = base_wd.num_days_from_monday() as i64;
        let mut day_offsets: Vec<i64> = byday
            .iter()
            .map(|w| w.num_days_from_monday() as i64 - base_idx)
            .collect();
        day_offsets.sort_unstable();

        let mut week = 0i64;
        'outer: for _ in 0..1000 {
            for &rel in &day_offsets {
                let day_off = week * 7 + rel;
                if day_off < 0 {
                    continue;
                }
                let Some(s_ms) = shift_time_days(start, day_off) else {
                    break 'outer;
                };
                if s_ms > stop_at {
                    break 'outer;
                }
                if count.map_or(false, |c| seen_count >= c) {
                    break 'outer;
                }
                seen_count += 1;
                let e_ms = make_end(day_off, s_ms);
                if !excluded(s_ms) && e_ms.max(s_ms + 1) > win_from && s_ms < win_to {
                    out.push((s_ms, e_ms));
                    if out.len() >= MAX_RRULE_INSTANCES {
                        break 'outer;
                    }
                }
            }
            week += interval;
        }
        return (out, true);
    }

    // Unsupported FREQ (e.g. MONTHLY/YEARLY): keep the base occurrence safely.
    (vec![(start.ms, start.ms.saturating_add(dur_ms))], false)
}

fn clean_uid(raw: &str) -> String {
    let trimmed = raw.trim();
    let simple = !trimmed.is_empty()
        && trimmed.len() <= 64
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'@'));
    if simple {
        trimmed.to_string()
    } else {
        let digest = Sha256::digest(trimmed.as_bytes());
        digest[..12].iter().map(|b| format!("{b:02x}")).collect()
    }
}

fn find_join(raw: &RawEvent) -> Option<(String, &'static str)> {
    if let Some(u) = raw.url.as_deref() {
        if let Some(k) = google::join_kind(u) {
            return Some((u.to_string(), k));
        }
    }
    for text in [raw.location.as_deref(), raw.description.as_deref()]
        .into_iter()
        .flatten()
    {
        if let Some(u) = google::find_join_url(text) {
            if let Some(k) = google::join_kind(&u) {
                return Some((u, k));
            }
        }
    }
    None
}

fn event_link(raw: &RawEvent, host: &str, is_moodle: bool, start_ms: i64) -> Option<String> {
    if let Some(u) = raw.url.as_deref() {
        if u.starts_with("https://") || u.starts_with("http://") {
            return Some(u.to_string());
        }
    }
    if is_moodle && !host.is_empty() {
        let secs = start_ms / 1000;
        return Some(format!("https://{host}/calendar/view.php?view=day&time={secs}"));
    }
    None
}

/// Parses an RFC 5545 calendar document into [`CalEvent`]s inside `[win_from, win_to)`.
pub fn parse_ics(
    raw: &str,
    feed: &IcalFeedStored,
    win_from: i64,
    win_to: i64,
) -> Result<ParsedCal, String> {
    let lines = unfold(raw);
    let mut stack: Vec<String> = Vec::new();
    let mut saw_vcal = false;
    let mut is_moodle = false;
    let mut cal_name: Option<String> = None;
    let mut current: Option<RawEvent> = None;
    let mut out: Vec<CalEvent> = Vec::new();
    let mut seen: HashSet<(String, i64)> = HashSet::new();
    let mut seq = 0usize;

    for line in &lines {
        if line.trim().is_empty() {
            continue;
        }
        let Some((name, params, val)) = split_prop(line) else {
            continue;
        };
        if name == "BEGIN" {
            let comp = val.trim().to_ascii_uppercase();
            if comp == "VCALENDAR" {
                saw_vcal = true;
            } else if comp == "VEVENT" && stack.last().map(String::as_str) == Some("VCALENDAR") {
                current = Some(RawEvent::default());
            }
            stack.push(comp);
            continue;
        }
        if name == "END" {
            let comp = val.trim().to_ascii_uppercase();
            if comp == "VEVENT" && stack.last().map(String::as_str) == Some("VEVENT") {
                if let Some(ev) = current.take() {
                    seq += 1;
                    push_event(
                        ev,
                        seq,
                        feed,
                        is_moodle,
                        win_from,
                        win_to,
                        &mut seen,
                        &mut out,
                    );
                }
            }
            if let Some(pos) = stack.iter().rposition(|c| c == &comp) {
                stack.truncate(pos);
            }
            continue;
        }

        match stack.last().map(String::as_str) {
            Some("VCALENDAR") => match name.as_str() {
                "PRODID" => {
                    if val.to_ascii_lowercase().contains("moodle") {
                        is_moodle = true;
                    }
                }
                "X-WR-CALNAME" | "NAME" => {
                    let c = clean_inline(val);
                    if !c.is_empty() && cal_name.is_none() {
                        cal_name = Some(c);
                    }
                }
                _ => {}
            },
            Some("VEVENT") => {
                let Some(ev) = current.as_mut() else {
                    continue;
                };
                match name.as_str() {
                    "UID" => ev.uid = Some(clean_inline(val)),
                    "SUMMARY" => ev.summary = Some(clean_inline(val)),
                    "DESCRIPTION" => ev.description = Some(clean_block(val)),
                    "LOCATION" => {
                        let c = clean_inline(val);
                        if !c.is_empty() {
                            ev.location = Some(c);
                        }
                    }
                    "CATEGORIES" => {
                        for part in split_unescaped_commas(val) {
                            let c = clean_inline(&part);
                            if !c.is_empty() && !ev.categories.contains(&c) {
                                ev.categories.push(c);
                            }
                        }
                    }
                    "URL" => {
                        let u = val.trim().to_string();
                        if !u.is_empty() {
                            ev.url = Some(u);
                        }
                    }
                    "STATUS" => ev.status = Some(val.trim().to_ascii_uppercase()),
                    "DTSTART" => ev.dtstart = parse_ics_time(val, &params),
                    "DTEND" => ev.dtend = parse_ics_time(val, &params),
                    "DURATION" => ev.duration_ms = parse_duration_ms(val).filter(|d| *d >= 0),
                    "RRULE" => ev.rrule = Some(val.trim().to_string()),
                    "EXDATE" => {
                        for tok in val.split(',') {
                            if let Some(t) = parse_ics_time(tok, &params) {
                                ev.exdates.push(t.ms);
                            }
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    if !saw_vcal {
        return Err("invalid_ics".into());
    }

    out.sort_by(|a, b| a.start.cmp(&b.start).then_with(|| a.title.cmp(&b.title)));
    out.truncate(MAX_EVENTS_PER_FEED);
    Ok(ParsedCal {
        cal_name,
        events: out,
    })
}

fn split_unescaped_commas(s: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut escaped = false;
    for ch in s.chars() {
        if escaped {
            cur.push('\\');
            cur.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == ',' {
            parts.push(std::mem::take(&mut cur));
        } else {
            cur.push(ch);
        }
    }
    if escaped {
        cur.push('\\');
    }
    parts.push(cur);
    parts
}

#[allow(clippy::too_many_arguments)]
fn push_event(
    raw: RawEvent,
    seq: usize,
    feed: &IcalFeedStored,
    is_moodle: bool,
    win_from: i64,
    win_to: i64,
    seen: &mut HashSet<(String, i64)>,
    out: &mut Vec<CalEvent>,
) {
    if raw.status.as_deref() == Some("CANCELLED") {
        return;
    }
    let Some(start) = raw.dtstart else {
        return;
    };
    let end_ms = match raw.dtend {
        Some(e) => {
            if start.all_day && e.ms <= start.ms {
                shift_time_days(start, 1).unwrap_or_else(|| start.ms + 86_400_000)
            } else {
                e.ms.max(start.ms)
            }
        }
        None => match raw.duration_ms {
            Some(d) => start.ms.saturating_add(d),
            None if start.all_day => {
                shift_time_days(start, 1).unwrap_or_else(|| start.ms + 86_400_000)
            }
            None => start.ms,
        },
    };
    let dur_ms = (end_ms - start.ms).max(0);
    let title = raw
        .summary
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("(no title)")
        .to_string();
    let uid_key = match raw.uid.as_deref().filter(|s| !s.is_empty()) {
        Some(u) => clean_uid(u),
        None => clean_uid(&format!("{seq}:{title}:{}", start.ms)),
    };
    let category = if raw.categories.is_empty() {
        None
    } else {
        let joined = raw.categories.join(" · ");
        if raw.location.as_deref() == Some(joined.as_str()) {
            None
        } else {
            Some(joined)
        }
    };
    let join = find_join(&raw);
    let cal_id = format!("ical:{}", feed.id);
    let reminders = if start.all_day {
        Vec::new()
    } else {
        feed.reminders.clone()
    };

    let (instances, recurring) = expand_rrule(
        start,
        dur_ms,
        raw.rrule.as_deref(),
        &raw.exdates,
        win_from,
        win_to,
    );
    for (s_ms, e_ms) in instances {
        let overlap_end = if e_ms > s_ms { e_ms } else { s_ms + 1 };
        if overlap_end <= win_from || s_ms >= win_to {
            continue;
        }
        let id = if recurring {
            format!("ical:{}:{uid_key}@{s_ms}", feed.id)
        } else {
            format!("ical:{}:{uid_key}", feed.id)
        };
        if !seen.insert((id.clone(), s_ms)) {
            continue;
        }
        out.push(CalEvent {
            id,
            title: title.clone(),
            start: s_ms,
            end: e_ms,
            all_day: start.all_day,
            location: raw.location.clone(),
            category: category.clone(),
            link: event_link(&raw, &feed.host, is_moodle, s_ms),
            join_url: join.as_ref().map(|(u, _)| u.clone()),
            join_kind: join.as_ref().map(|(_, k)| (*k).to_string()),
            calendar_id: cal_id.clone(),
            color: Some(feed.color.clone()),
            holiday: false,
            reminders: reminders.clone(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_feed() -> IcalFeedStored {
        IcalFeedStored {
            id: "telkom".into(),
            name: "LMS Telkom".into(),
            host: "lms.telkomuniversity.ac.id".into(),
            color: "#D81B60".into(),
            enabled: true,
            reminders: vec![10, 60],
        }
    }

    #[test]
    fn normalizes_urls_safely() {
        let (u, h) = normalize_url("webcal://LMS.TelkomUniversity.ac.id/cal.ics?tok=abc").unwrap();
        assert_eq!(u, "https://lms.telkomuniversity.ac.id/cal.ics?tok=abc");
        assert_eq!(h, "lms.telkomuniversity.ac.id");

        let (u2, h2) = normalize_url("  webcals://example.edu/feed.ics ").unwrap();
        assert_eq!(u2, "https://example.edu/feed.ics");
        assert_eq!(h2, "example.edu");

        assert!(normalize_url("http://127.0.0.1:8080/test.ics").is_ok());
        assert_eq!(normalize_url("http://example.com/feed.ics").unwrap_err(), "bad_scheme");
        assert_eq!(normalize_url("ftp://example.com/feed.ics").unwrap_err(), "bad_scheme");
        assert_eq!(normalize_url("not a url").unwrap_err(), "bad_url");
    }

    #[test]
    fn parses_moodle_tab_folding_entities_and_point_events() {
        let ics = concat!(
            "\u{feff}BEGIN:VCALENDAR\r\n",
            "METHOD:PUBLISH\r\n",
            "PRODID:-//Moodle Pty Ltd//NONSGML Moodle Version 2024100712.01//EN\r\n",
            "VERSION:2.0\r\n",
            "BEGIN:VEVENT\r\n",
            "UID:281017@lms.telkomuniversity.ac.id\r\n",
            "SUMMARY:Tugas Praktikum - Backup &amp\\; Recovery\r\n",
            "\t is due\r\n",
            "DESCRIPTION:Join:\u{00a0}https://meet.google.com/abc-defg-hij\\nCatatan: a\\, b\\\\c\r\n",
            "DTSTART:20261208T165900Z\r\n",
            "DTEND:20261208T165900Z\r\n",
            "CATEGORIES:CAK2CAB3-SS1IF-05-REG-04\r\n",
            "END:VEVENT\r\n",
            "BEGIN:VEVENT\r\n",
            "UID:999@lms.telkomuniversity.ac.id\r\n",
            "SUMMARY:Cancelled class\r\n",
            "STATUS:CANCELLED\r\n",
            "DTSTART:20261209T020000Z\r\n",
            "DTEND:20261209T030000Z\r\n",
            "END:VEVENT\r\n",
            "END:VCALENDAR\r\n",
        );
        let from = Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap().timestamp_millis();
        let to = Utc.with_ymd_and_hms(2026, 12, 31, 23, 59, 59).unwrap().timestamp_millis();
        let parsed = parse_ics(ics, &sample_feed(), from, to).unwrap();
        assert_eq!(parsed.events.len(), 1);
        let ev = &parsed.events[0];
        assert_eq!(ev.id, "ical:telkom:281017@lms.telkomuniversity.ac.id");
        assert_eq!(ev.title, "Tugas Praktikum - Backup & Recovery is due");
        assert_eq!(ev.start, ev.end);
        assert!(!ev.all_day);
        assert_eq!(ev.category.as_deref(), Some("CAK2CAB3-SS1IF-05-REG-04"));
        assert_eq!(ev.location, None);
        assert_eq!(ev.join_url.as_deref(), Some("https://meet.google.com/abc-defg-hij"));
        assert_eq!(ev.join_kind.as_deref(), Some("meet"));
        assert!(ev.link.as_deref().unwrap().starts_with("https://lms.telkomuniversity.ac.id/calendar/view.php?view=day&time="));
        assert_eq!(ev.reminders, vec![10, 60]);
    }

    #[test]
    fn ignores_valarm_and_vtimezone_inner_fields() {
        let ics = concat!(
            "BEGIN:VCALENDAR\n",
            "X-WR-CALNAME:Jadwal Kuliah\n",
            "BEGIN:VTIMEZONE\n",
            "TZID:Asia/Jakarta\n",
            "BEGIN:STANDARD\n",
            "DTSTART:19700101T000000\n",
            "END:STANDARD\n",
            "END:VTIMEZONE\n",
            "BEGIN:VEVENT\n",
            "UID:cls-1\n",
            "SUMMARY:Kalkulus\n",
            "DTSTART;TZID=\"Asia/Jakarta\":20261210T080000\n",
            "DURATION:PT1H40M\n",
            "LOCATION:TULT 0601\n",
            "BEGIN:VALARM\n",
            "ACTION:DISPLAY\n",
            "SUMMARY:ALARM SUMMARY SHOULD NOT OVERWRITE\n",
            "TRIGGER:-PT15M\n",
            "END:VALARM\n",
            "END:VEVENT\n",
            "END:VCALENDAR\n",
        );
        let from = Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap().timestamp_millis();
        let to = Utc.with_ymd_and_hms(2026, 12, 31, 0, 0, 0).unwrap().timestamp_millis();
        let parsed = parse_ics(ics, &sample_feed(), from, to).unwrap();
        assert_eq!(parsed.cal_name.as_deref(), Some("Jadwal Kuliah"));
        assert_eq!(parsed.events.len(), 1);
        let ev = &parsed.events[0];
        assert_eq!(ev.title, "Kalkulus");
        assert_eq!(ev.location.as_deref(), Some("TULT 0601"));
        assert_eq!(
            ev.start,
            Utc.with_ymd_and_hms(2026, 12, 10, 1, 0, 0).unwrap().timestamp_millis()
        );
        assert_eq!(ev.end - ev.start, 100 * 60_000);
    }

    #[test]
    fn expands_weekly_rrule_with_exdate() {
        let ics = concat!(
            "BEGIN:VCALENDAR\n",
            "BEGIN:VEVENT\n",
            "UID:weekly-1\n",
            "SUMMARY:Struktur Data\n",
            "DTSTART:20261207T020000Z\n",
            "DTEND:20261207T040000Z\n",
            "RRULE:FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4\n",
            "EXDATE:20261209T020000Z\n",
            "END:VEVENT\n",
            "END:VCALENDAR\n",
        );
        let from = Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap().timestamp_millis();
        let to = Utc.with_ymd_and_hms(2026, 12, 31, 0, 0, 0).unwrap().timestamp_millis();
        let parsed = parse_ics(ics, &sample_feed(), from, to).unwrap();
        // 4 occurrences (Dec 7, Dec 9, Dec 14, Dec 16) minus Dec 9 EXDATE = 3.
        assert_eq!(parsed.events.len(), 3);
        assert_ne!(parsed.events[0].id, parsed.events[1].id);
    }

    #[test]
    fn rejects_html_login_pages() {
        let err = parse_ics("<!doctype html><html>Login</html>", &sample_feed(), 0, i64::MAX)
            .err()
            .unwrap();
        assert_eq!(err, "invalid_ics");
    }

    #[test]
    fn all_day_event_has_no_reminders_and_one_day_default_span() {
        let ics = concat!(
            "BEGIN:VCALENDAR\n",
            "BEGIN:VEVENT\n",
            "UID:uas\n",
            "SUMMARY:Minggu Tenang\n",
            "DTSTART;VALUE=DATE:20261221\n",
            "END:VEVENT\n",
            "END:VCALENDAR\n",
        );
        let from = util::day_start_ms(NaiveDate::from_ymd_opt(2026, 12, 1).unwrap());
        let to = util::day_start_ms(NaiveDate::from_ymd_opt(2026, 12, 31).unwrap());
        let parsed = parse_ics(ics, &sample_feed(), from, to).unwrap();
        assert_eq!(parsed.events.len(), 1);
        let ev = &parsed.events[0];
        assert!(ev.all_day);
        assert!(ev.reminders.is_empty());
        assert_eq!(
            ev.end,
            util::day_start_ms(NaiveDate::from_ymd_opt(2026, 12, 22).unwrap())
        );
    }
}
