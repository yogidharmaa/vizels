//! Google integration (opt-in): OAuth 2.0 PKCE with a loopback redirect,
//! read-only Calendar + Tasks polling (every minute, right away when a page
//! opens or the PC wakes up), alerts that follow each event's own Google
//! reminders, and a one-click "Join" for online meetings.
//!
//! Keep reminders are read through Google Tasks — the consumer Keep API is
//! enterprise-only and Keep reminders now live in Tasks.

use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{DateTime, Local, NaiveDate};
use rand::RngCore;
use reqwest::{Client, StatusCode, Url};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_opener::OpenerExt;

use crate::activity::{windows_notify, Activity};
use crate::state::AppState;
use crate::{db, util, win};

const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";
const USERINFO_URL: &str = "https://openidconnect.googleapis.com/v1/userinfo";
const CALENDARS_URL: &str = "https://www.googleapis.com/calendar/v3/calendars";
const CALENDAR_LIST_URL: &str = "https://www.googleapis.com/calendar/v3/users/me/calendarList";
const TASKLISTS_URL: &str = "https://tasks.googleapis.com/tasks/v1/users/@me/lists";
const SCOPES: &str = "openid email https://www.googleapis.com/auth/calendar.events.readonly https://www.googleapis.com/auth/calendar.calendarlist.readonly https://www.googleapis.com/auth/tasks.readonly";
const CRED_TARGET: &str = "Vizels/google-refresh-token";

const SYNC_INTERVAL_SECS: u64 = 60;
/// Opening a page re-syncs when the data is older than this.
const STALE_MS: i64 = 30_000;
const MAX_BACKOFF_SECS: u64 = 300;

/// OAuth client baked in at build time (`.env`, see build.rs). Empty when absent.
const EMBEDDED_CLIENT_ID: Option<&str> = option_env!("VIZELS_GOOGLE_CLIENT_ID");
const EMBEDDED_CLIENT_SECRET: Option<&str> = option_env!("VIZELS_GOOGLE_CLIENT_SECRET");

/// Meeting hosts that get a "Join" button (https only).
const JOIN_HOSTS: [(&str, &str); 6] = [
    ("meet.google.com", "meet"),
    ("zoom.us", "zoom"),
    ("teams.microsoft.com", "teams"),
    ("teams.live.com", "teams"),
    ("webex.com", "webex"),
    ("zoomgov.com", "zoom"),
];

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalEvent {
    pub id: String,
    pub title: String,
    pub start: i64,
    pub end: i64,
    pub all_day: bool,
    pub location: Option<String>,
    /// Event page in Google Calendar.
    pub link: Option<String>,
    /// Online meeting (Meet / Zoom / Teams / Webex), https only.
    pub join_url: Option<String>,
    /// `meet` | `zoom` | `teams` | `webex`
    pub join_kind: Option<String>,
    pub calendar_id: String,
    pub color: Option<String>,
    /// Popup reminders in minutes before the start (Google settings of the event).
    #[serde(skip)]
    pub reminders: Vec<i64>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarInfo {
    pub id: String,
    pub title: String,
    pub color: Option<String>,
    pub primary: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskItem {
    pub id: String,
    pub title: String,
    /// `YYYY-MM-DD` (Google Tasks only stores the date).
    pub due: Option<String>,
    pub list: String,
    pub overdue: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleStatus {
    pub configured: bool,
    /// The OAuth client comes from the build (no setup needed).
    pub embedded: bool,
    pub connected: bool,
    pub connecting: bool,
    pub email: Option<String>,
    pub last_sync: Option<i64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleData {
    pub events: Vec<CalEvent>,
    pub tasks: Vec<TaskItem>,
    pub calendars: Vec<CalendarInfo>,
}

#[derive(Default)]
pub struct GoogleState {
    pub access_token: Option<String>,
    pub access_expires: i64,
    pub email: Option<String>,
    pub connected: bool,
    pub connecting: bool,
    pub last_sync: Option<i64>,
    pub error: Option<String>,
    pub events: Vec<CalEvent>,
    pub tasks: Vec<TaskItem>,
    pub calendars: Vec<CalendarInfo>,
    /// Calendar activities the user dismissed (`cal:<id>`).
    pub dismissed: HashSet<String>,
    /// `<id>#<stage>` already sent as a Windows notification.
    pub notified: HashSet<String>,
    pub backoff: u64,
}

impl GoogleState {
    pub fn load(conn: &Connection) -> Self {
        Self {
            connected: win::cred_read(CRED_TARGET).is_some(),
            email: db::kv_get(conn, "google_email"),
            ..Self::default()
        }
    }
}

// ------------------------------------------------------------------ JSON shapes

#[derive(Debug, Deserialize)]
struct TokenResp {
    access_token: String,
    #[serde(default)]
    expires_in: Option<i64>,
    #[serde(default)]
    refresh_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct UserInfo {
    #[serde(default)]
    email: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EventsResp {
    #[serde(default)]
    items: Vec<GEvent>,
    #[serde(default)]
    default_reminders: Vec<GReminder>,
}

#[derive(Debug, Clone, Deserialize)]
struct GReminder {
    #[serde(default)]
    method: Option<String>,
    #[serde(default)]
    minutes: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GReminders {
    #[serde(default)]
    use_default: bool,
    #[serde(default)]
    overrides: Vec<GReminder>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GEntryPoint {
    #[serde(default)]
    entry_point_type: Option<String>,
    #[serde(default)]
    uri: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GConference {
    #[serde(default)]
    entry_points: Vec<GEntryPoint>,
}

#[derive(Debug, Deserialize)]
struct CalendarListResp {
    #[serde(default)]
    items: Vec<GCalendar>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GCalendar {
    id: String,
    #[serde(default)]
    summary: Option<String>,
    #[serde(default)]
    summary_override: Option<String>,
    #[serde(default)]
    background_color: Option<String>,
    #[serde(default)]
    primary: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GEvent {
    id: String,
    #[serde(default)]
    summary: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    start: Option<GTime>,
    #[serde(default)]
    end: Option<GTime>,
    #[serde(default)]
    location: Option<String>,
    #[serde(default)]
    hangout_link: Option<String>,
    #[serde(default)]
    html_link: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    reminders: Option<GReminders>,
    #[serde(default)]
    conference_data: Option<GConference>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GTime {
    #[serde(default)]
    date_time: Option<String>,
    #[serde(default)]
    date: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TaskListsResp {
    #[serde(default)]
    items: Vec<GTaskList>,
}

#[derive(Debug, Deserialize)]
struct GTaskList {
    id: String,
    #[serde(default)]
    title: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TasksResp {
    #[serde(default)]
    items: Vec<GTask>,
}

#[derive(Debug, Deserialize)]
struct GTask {
    id: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    due: Option<String>,
    #[serde(default)]
    status: Option<String>,
}

// ------------------------------------------------------------------ helpers

fn http() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        Client::builder()
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap_or_default()
    })
}

fn random_b64(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    rand::thread_rng().fill_bytes(&mut buf);
    URL_SAFE_NO_PAD.encode(&buf)
}

fn net_err(e: reqwest::Error) -> String {
    if e.is_timeout() || e.is_connect() {
        "network".to_string()
    } else {
        format!("http:{e}")
    }
}

fn embedded_client() -> Option<(String, String)> {
    match (EMBEDDED_CLIENT_ID, EMBEDDED_CLIENT_SECRET) {
        (Some(id), Some(secret)) if !id.trim().is_empty() && !secret.trim().is_empty() => {
            Some((id.trim().to_string(), secret.trim().to_string()))
        }
        _ => None,
    }
}

/// Manual client from Settings (advanced) wins; otherwise the built-in one.
fn client_credentials(app: &AppHandle) -> Result<(String, String), String> {
    let s = app.state::<AppState>().settings();
    if !s.google_client_id.is_empty() && !s.google_client_secret.is_empty() {
        return Ok((s.google_client_id, s.google_client_secret));
    }
    embedded_client().ok_or_else(|| "missing_client".to_string())
}

pub fn status(app: &AppHandle) -> GoogleStatus {
    let st = app.state::<AppState>();
    let s = st.settings();
    let embedded = embedded_client().is_some();
    let configured =
        embedded || (!s.google_client_id.is_empty() && !s.google_client_secret.is_empty());
    let status = match st.google.lock() {
        Ok(g) => GoogleStatus {
            configured,
            embedded,
            connected: g.connected,
            connecting: g.connecting,
            email: g.email.clone(),
            last_sync: g.last_sync,
            error: g.error.clone(),
        },
        Err(_) => GoogleStatus {
            configured,
            embedded,
            connected: false,
            connecting: false,
            email: None,
            last_sync: None,
            error: Some("state".into()),
        },
    };
    status
}

pub fn emit_status(app: &AppHandle) {
    let s = status(app);
    let _ = app.emit("google:status", &s);
}

pub fn data(app: &AppHandle) -> GoogleData {
    let st = app.state::<AppState>();
    let settings = st.settings();
    let data = match st.google.lock() {
        Ok(g) => GoogleData {
            events: if settings.calendar_enabled {
                g.events.clone()
            } else {
                Vec::new()
            },
            tasks: if settings.tasks_enabled {
                g.tasks.clone()
            } else {
                Vec::new()
            },
            calendars: g.calendars.clone(),
        },
        Err(_) => GoogleData {
            events: Vec::new(),
            tasks: Vec::new(),
            calendars: Vec::new(),
        },
    };
    data
}

fn emit_data(app: &AppHandle) {
    let d = data(app);
    let _ = app.emit("google:data", &d);
}

// ------------------------------------------------------------------ OAuth

const OAUTH_PAGE: &str = include_str!("oauth_page.html");

/// The page the browser shows after Google sends it back to Vizels.
fn oauth_page(ok: bool, en: bool) -> String {
    let (title, text, note, close) = match (ok, en) {
        (true, false) => (
            "Login berhasil",
            "Kembali ke Vizels: agenda dan tugas Google-mu muncul dalam beberapa detik.",
            "Vizels hanya membaca kalender dan tugas. Kunci aksesnya disimpan di Windows Credential Manager di PC ini, tidak dikirim ke server mana pun.",
            "Tab ini boleh ditutup.",
        ),
        (true, true) => (
            "Signed in",
            "Head back to Vizels: your Google agenda and tasks show up in a few seconds.",
            "Vizels only reads your calendar and tasks. The access key stays in Windows Credential Manager on this PC and is never sent to any server.",
            "You can close this tab.",
        ),
        (false, false) => (
            "Login dibatalkan",
            "Izin tidak diberikan atau login terputus. Kembali ke Vizels lalu tekan Hubungkan untuk mencoba lagi.",
            "Tidak ada yang tersimpan. Kamu bisa menghubungkan Google kapan saja dari Pengaturan → Kalender.",
            "Tab ini boleh ditutup.",
        ),
        (false, true) => (
            "Sign-in cancelled",
            "Access wasn't granted or the sign-in was interrupted. Go back to Vizels and press Connect to try again.",
            "Nothing was saved. You can connect Google any time from Settings → Calendar.",
            "You can close this tab.",
        ),
    };
    let glyph = if ok { "M7.5 13.4l3.6 3.5 7.4-7.6" } else { "M9 9l8 8M17 9l-8 8" };
    OAUTH_PAGE
        .replace("{{lang}}", if en { "en" } else { "id" })
        .replace("{{state}}", if ok { "ok" } else { "fail" })
        .replace("{{glyph}}", glyph)
        .replace("{{title}}", title)
        .replace("{{text}}", text)
        .replace("{{note}}", note)
        .replace("{{close}}", close)
}

/// Waits for Google to redirect the browser to our loopback listener.
fn wait_for_code(listener: TcpListener, expected_state: &str, en: bool) -> Result<String, String> {
    listener.set_nonblocking(true).map_err(util::err)?;
    let deadline = Instant::now() + Duration::from_secs(240);
    loop {
        if Instant::now() > deadline {
            return Err("timeout".into());
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut buf = [0u8; 8192];
                let n = stream.read(&mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = request
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/")
                    .to_string();

                let (mut code, mut state, mut error) = (None, None, None);
                if let Ok(url) = Url::parse(&format!("http://127.0.0.1{path}")) {
                    for (k, v) in url.query_pairs() {
                        match k.as_ref() {
                            "code" => code = Some(v.into_owned()),
                            "state" => state = Some(v.into_owned()),
                            "error" => error = Some(v.into_owned()),
                            _ => {}
                        }
                    }
                }
                if code.is_none() && error.is_none() {
                    let _ = stream.write_all(
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                    continue;
                }
                let ok = error.is_none() && state.as_deref() == Some(expected_state);
                let body = oauth_page(ok, en);
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();

                if let Some(e) = error {
                    return Err(format!("denied:{e}"));
                }
                if !ok {
                    return Err("state_mismatch".into());
                }
                return code.ok_or_else(|| "no_code".to_string());
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => return Err(util::err(e)),
        }
    }
}

async fn connect_inner(
    app: &AppHandle,
    client_id: &str,
    client_secret: &str,
) -> Result<(), String> {
    let verifier = random_b64(48);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let state_token = random_b64(16);

    let listener = TcpListener::bind("127.0.0.1:0").map_err(util::err)?;
    let port = listener.local_addr().map_err(util::err)?.port();
    let redirect = format!("http://127.0.0.1:{port}");

    let url = Url::parse_with_params(
        AUTH_URL,
        &[
            ("client_id", client_id),
            ("redirect_uri", redirect.as_str()),
            ("response_type", "code"),
            ("scope", SCOPES),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
            ("state", state_token.as_str()),
            ("access_type", "offline"),
            ("prompt", "consent"),
        ],
    )
    .map_err(util::err)?;
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(util::err)?;

    let expected = state_token.clone();
    let en = app.state::<AppState>().settings().language == "en";
    let code = tauri::async_runtime::spawn_blocking(move || wait_for_code(listener, &expected, en))
        .await
        .map_err(util::err)??;

    let resp = http()
        .post(TOKEN_URL)
        .form(&[
            ("code", code.as_str()),
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("redirect_uri", redirect.as_str()),
            ("grant_type", "authorization_code"),
            ("code_verifier", verifier.as_str()),
        ])
        .send()
        .await
        .map_err(net_err)?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        eprintln!("[google] token exchange failed: {status} {body}");
        return Err(format!("token_http_{}", status.as_u16()));
    }
    let token: TokenResp = resp.json().await.map_err(util::err)?;
    let refresh = token
        .refresh_token
        .clone()
        .ok_or_else(|| "no_refresh_token".to_string())?;
    win::cred_write(CRED_TARGET, &refresh)?;

    let email = match http()
        .get(USERINFO_URL)
        .bearer_auth(&token.access_token)
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r.json::<UserInfo>().await.ok().and_then(|u| u.email),
        _ => None,
    };

    let st = app.state::<AppState>();
    if let Ok(mut g) = st.google.lock() {
        g.access_token = Some(token.access_token.clone());
        g.access_expires = util::now_ms() + token.expires_in.unwrap_or(3600) * 1000;
        g.connected = true;
        g.email = email.clone();
        g.error = None;
        g.backoff = 0;
    }
    if let Some(e) = &email {
        if let Ok(conn) = st.db.lock() {
            let _ = db::kv_set(&conn, "google_email", e);
        }
    }
    st.bus.remove("google:reauth");
    Ok(())
}

/// Opens the browser for consent and waits (up to 4 minutes) for the redirect.
pub async fn connect(app: AppHandle) -> Result<GoogleStatus, String> {
    let (client_id, client_secret) = client_credentials(&app)?;
    {
        let st = app.state::<AppState>();
        if let Ok(mut g) = st.google.lock() {
            if g.connecting {
                return Err("busy".into());
            }
            g.connecting = true;
            g.error = None;
        };
    }
    emit_status(&app);

    let result = connect_inner(&app, &client_id, &client_secret).await;

    {
        let st = app.state::<AppState>();
        if let Ok(mut g) = st.google.lock() {
            g.connecting = false;
            if let Err(e) = &result {
                g.error = Some(e.clone());
            }
        };
        if result.is_ok() {
            st.google_wake.notify_one();
        }
    }
    emit_status(&app);
    result.map(|_| status(&app))
}

/// Forgets the account: revokes the token, clears the Credential Manager entry and caches.
pub async fn disconnect(app: AppHandle) -> Result<GoogleStatus, String> {
    if let Some(refresh) = win::cred_read(CRED_TARGET) {
        let _ = http()
            .post(REVOKE_URL)
            .form(&[("token", refresh.as_str())])
            .send()
            .await;
    }
    win::cred_delete(CRED_TARGET);
    {
        let st = app.state::<AppState>();
        if let Ok(mut g) = st.google.lock() {
            let dismissed = std::mem::take(&mut g.dismissed);
            *g = GoogleState::default();
            g.dismissed = dismissed;
        };
        if let Ok(conn) = st.db.lock() {
            let _ = db::kv_delete(&conn, "google_email");
        }
        st.bus.remove_prefix("cal:");
        st.bus.remove("google:reauth");
    }
    emit_status(&app);
    emit_data(&app);
    Ok(status(&app))
}

fn mark_reauth_needed(app: &AppHandle) {
    let st = app.state::<AppState>();
    win::cred_delete(CRED_TARGET);
    if let Ok(mut g) = st.google.lock() {
        g.connected = false;
        g.access_token = None;
        g.error = Some("reauth".into());
    };
    let now = util::now_ms();
    let mut a = Activity::new("google:reauth", "system", "reauth", "Google");
    a.priority = 70;
    a.popup = true;
    a.popup_key = now.to_string();
    a.actions = vec!["settings".into(), "dismiss".into()];
    st.bus.upsert(a);
}

/// Returns a valid access token, refreshing it with the stored refresh token.
async fn access_token(app: &AppHandle) -> Result<String, String> {
    {
        let st = app.state::<AppState>();
        let cached = st.google.lock().ok().and_then(|g| {
            if g.access_expires > util::now_ms() + 60_000 {
                g.access_token.clone()
            } else {
                None
            }
        });
        if let Some(t) = cached {
            return Ok(t);
        }
    }
    let refresh = win::cred_read(CRED_TARGET).ok_or_else(|| "not_connected".to_string())?;
    let (client_id, client_secret) = client_credentials(app)?;
    let resp = http()
        .post(TOKEN_URL)
        .form(&[
            ("client_id", client_id.as_str()),
            ("client_secret", client_secret.as_str()),
            ("refresh_token", refresh.as_str()),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .await
        .map_err(net_err)?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        if body.contains("invalid_grant") {
            mark_reauth_needed(app);
            return Err("reauth".into());
        }
        return Err(format!("token_http_{}", status.as_u16()));
    }
    let token: TokenResp = resp.json().await.map_err(util::err)?;
    let st = app.state::<AppState>();
    if let Ok(mut g) = st.google.lock() {
        g.access_token = Some(token.access_token.clone());
        g.access_expires = util::now_ms() + token.expires_in.unwrap_or(3600) * 1000;
    };
    Ok(token.access_token)
}

fn forget_access_token(app: &AppHandle) {
    if let Ok(mut g) = app.state::<AppState>().google.lock() {
        g.access_token = None;
        g.access_expires = 0;
    };
}

async fn get_json<T: serde::de::DeserializeOwned>(
    app: &AppHandle,
    url: &str,
    query: &[(&str, &str)],
) -> Result<T, String> {
    for attempt in 0..2 {
        let token = access_token(app).await?;
        let resp = http()
            .get(url)
            .query(query)
            .bearer_auth(&token)
            .send()
            .await
            .map_err(net_err)?;
        let status = resp.status();
        if status == StatusCode::UNAUTHORIZED && attempt == 0 {
            forget_access_token(app);
            continue;
        }
        if !status.is_success() {
            return Err(format!("api_http_{}", status.as_u16()));
        }
        return resp.json::<T>().await.map_err(util::err);
    }
    Err("unauthorized".into())
}

// ------------------------------------------------------------------ sync

fn parse_gtime(t: &GTime) -> Option<(i64, bool)> {
    if let Some(dt) = &t.date_time {
        return DateTime::parse_from_rfc3339(dt)
            .ok()
            .map(|d| (d.timestamp_millis(), false));
    }
    if let Some(d) = &t.date {
        let nd = NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()?;
        return Some((util::day_start_ms(nd), true));
    }
    None
}

/// Percent-encodes one URL path segment (calendar ids contain `@` and `#`).
fn enc_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Popup reminders (minutes before), sorted, without duplicates.
fn popup_minutes(list: &[GReminder]) -> Vec<i64> {
    let mut v: Vec<i64> = list
        .iter()
        .filter(|r| r.method.as_deref().map_or(true, |m| m == "popup"))
        .filter_map(|r| r.minutes)
        .filter(|m| *m > 0 && *m <= 40_320)
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// Meeting kind when `url` is https on a known meeting host.
pub fn join_kind(url: &str) -> Option<&'static str> {
    let rest = url.strip_prefix("https://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority
        .rsplit('@')
        .next()
        .unwrap_or(authority)
        .split(':')
        .next()
        .unwrap_or("")
        .to_lowercase();
    JOIN_HOSTS
        .iter()
        .find(|(h, _)| host == *h || host.ends_with(&format!(".{h}")))
        .map(|(_, k)| *k)
}

/// First meeting link in free text (location / description).
fn find_join_url(text: &str) -> Option<String> {
    for (i, _) in text.match_indices("https://") {
        let tail = &text[i..];
        let end = tail
            .find(|c: char| {
                c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | ')' | ']' | '}' | '\\')
            })
            .unwrap_or(tail.len());
        let url = tail[..end].trim_end_matches(['.', ',', ';', ':', '!']);
        if join_kind(url).is_some() {
            return Some(url.to_string());
        }
    }
    None
}

fn event_join(ev: &GEvent) -> Option<(String, &'static str)> {
    let mut candidates: Vec<String> = Vec::new();
    if let Some(h) = &ev.hangout_link {
        candidates.push(h.clone());
    }
    if let Some(c) = &ev.conference_data {
        for e in &c.entry_points {
            if e.entry_point_type.as_deref() == Some("video") {
                if let Some(u) = &e.uri {
                    candidates.push(u.clone());
                }
            }
        }
    }
    for c in candidates {
        if let Some(k) = join_kind(&c) {
            return Some((c, k));
        }
    }
    for text in [ev.location.as_deref(), ev.description.as_deref()]
        .into_iter()
        .flatten()
    {
        if let Some(u) = find_join_url(text) {
            if let Some(k) = join_kind(&u) {
                return Some((u, k));
            }
        }
    }
    None
}

async fn fetch_calendars(app: &AppHandle) -> Result<Vec<CalendarInfo>, String> {
    let resp: CalendarListResp =
        get_json(app, CALENDAR_LIST_URL, &[("maxResults", "100")]).await?;
    let mut out: Vec<CalendarInfo> = resp
        .items
        .into_iter()
        .map(|c| CalendarInfo {
            title: c
                .summary_override
                .or(c.summary)
                .unwrap_or_else(|| c.id.clone()),
            color: c.background_color,
            primary: c.primary.unwrap_or(false),
            id: c.id,
        })
        .collect();
    out.sort_by(|a, b| {
        b.primary
            .cmp(&a.primary)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    Ok(out)
}

async fn fetch_events_of(
    app: &AppHandle,
    calendar_id: &str,
    color: Option<String>,
    window: (&str, &str),
) -> Result<Vec<CalEvent>, String> {
    let settings = app.state::<AppState>().settings();
    let lead = i64::from(settings.calendar_lead_minutes);
    let url = format!("{CALENDARS_URL}/{}/events", enc_segment(calendar_id));
    let resp: EventsResp = get_json(
        app,
        &url,
        &[
            ("timeMin", window.0),
            ("timeMax", window.1),
            ("singleEvents", "true"),
            ("orderBy", "startTime"),
            ("maxResults", "250"),
        ],
    )
    .await?;
    let defaults = popup_minutes(&resp.default_reminders);

    let mut out = Vec::new();
    for ev in resp.items {
        if ev.status.as_deref() == Some("cancelled") {
            continue;
        }
        let (Some(start), Some(end)) = (
            ev.start.as_ref().and_then(parse_gtime),
            ev.end.as_ref().and_then(parse_gtime),
        ) else {
            continue;
        };
        let reminders = if !settings.follow_google_reminders {
            vec![lead]
        } else {
            match &ev.reminders {
                // The event has its own notifications (possibly none at all).
                Some(r) if !r.use_default => popup_minutes(&r.overrides),
                // Calendar defaults; nothing set there → the lead from Settings.
                _ if !defaults.is_empty() => defaults.clone(),
                _ => vec![lead],
            }
        };
        let join = event_join(&ev);
        out.push(CalEvent {
            title: ev.summary.clone().unwrap_or_else(|| "(no title)".into()),
            start: start.0,
            end: end.0,
            all_day: start.1,
            location: ev.location.clone(),
            link: ev.html_link.clone(),
            join_url: join.as_ref().map(|(u, _)| u.clone()),
            join_kind: join.map(|(_, k)| k.to_string()),
            calendar_id: calendar_id.to_string(),
            color: color.clone(),
            reminders,
            id: ev.id,
        });
    }
    Ok(out)
}

/// Events of the selected calendars (primary when none is picked), from
/// today's midnight to the end of the 7th day ahead.
async fn fetch_events(app: &AppHandle, calendars: &[CalendarInfo]) -> Result<Vec<CalEvent>, String> {
    let settings = app.state::<AppState>().settings();
    let now = Local::now();
    let from = util::day_start_ms(util::today());
    let time_min = util::local_from_ms(from)
        .map(|d| d.to_rfc3339())
        .unwrap_or_else(|| (now - chrono::Duration::hours(12)).to_rfc3339());
    let to = util::day_start_ms(util::today() + chrono::Duration::days(8));
    let time_max = util::local_from_ms(to)
        .map(|d| d.to_rfc3339())
        .unwrap_or_else(|| (now + chrono::Duration::days(8)).to_rfc3339());

    let color_of = |id: &str| {
        calendars
            .iter()
            .find(|c| c.id == id || (id == "primary" && c.primary))
            .and_then(|c| c.color.clone())
    };
    let mut ids: Vec<String> = settings
        .calendar_ids
        .iter()
        .filter(|id| calendars.is_empty() || calendars.iter().any(|c| &c.id == *id))
        .cloned()
        .collect();
    if ids.is_empty() {
        ids.push("primary".into());
    }

    let mut out: Vec<CalEvent> = Vec::new();
    let mut first_err: Option<String> = None;
    let mut ok = 0usize;
    for id in &ids {
        match fetch_events_of(app, id, color_of(id), (&time_min, &time_max)).await {
            Ok(list) => {
                ok += 1;
                for e in list {
                    if !out.iter().any(|o| o.id == e.id) {
                        out.push(e);
                    }
                }
            }
            Err(e) => {
                eprintln!("[google] calendar {id}: {e}");
                if e == "reauth" || e == "not_connected" {
                    return Err(e);
                }
                first_err.get_or_insert(e);
            }
        }
    }
    if ok == 0 {
        if let Some(e) = first_err {
            return Err(e);
        }
    }
    out.sort_by_key(|e| e.start);
    Ok(out)
}

async fn fetch_tasks(app: &AppHandle) -> Result<Vec<TaskItem>, String> {
    let lists: TaskListsResp = get_json(app, TASKLISTS_URL, &[("maxResults", "20")]).await?;
    let today = util::today();
    let tomorrow_key = util::day_key(today + chrono::Duration::days(1));
    let today_key = util::day_key(today);
    let due_max = util::local_from_ms(util::day_start_ms(today + chrono::Duration::days(2)))
        .map(|d| d.to_rfc3339())
        .unwrap_or_default();

    let mut out = Vec::new();
    for list in lists.items {
        let url = format!(
            "https://tasks.googleapis.com/tasks/v1/lists/{}/tasks",
            enc_segment(&list.id)
        );
        let mut query: Vec<(&str, &str)> = vec![
            ("showCompleted", "false"),
            ("showHidden", "false"),
            ("maxResults", "250"),
        ];
        if !due_max.is_empty() {
            query.push(("dueMax", due_max.as_str()));
        }
        let tasks: TasksResp = get_json(app, &url, &query).await?;
        let list_name = list.title.clone().unwrap_or_default();
        for t in tasks.items {
            if t.status.as_deref() == Some("completed") {
                continue;
            }
            let Some(due) = t
                .due
                .as_ref()
                .map(|d| d.chars().take(10).collect::<String>())
            else {
                continue;
            };
            if due > tomorrow_key {
                continue;
            }
            let title = t.title.unwrap_or_default();
            if title.trim().is_empty() {
                continue;
            }
            out.push(TaskItem {
                id: t.id,
                title,
                overdue: due < today_key,
                due: Some(due),
                list: list_name.clone(),
            });
        }
    }
    out.sort_by(|a, b| a.due.cmp(&b.due).then_with(|| a.title.cmp(&b.title)));
    Ok(out)
}

async fn sync_once(app: &AppHandle) -> Result<(), String> {
    let settings = app.state::<AppState>().settings();
    let calendars = if settings.calendar_enabled {
        match fetch_calendars(app).await {
            Ok(c) => Some(c),
            Err(e) if e == "reauth" || e == "not_connected" => return Err(e),
            Err(e) => {
                // Older sign-ins lack the calendar-list scope: primary still works.
                eprintln!("[google] calendar list: {e}");
                None
            }
        }
    } else {
        None
    };
    let known = calendars.clone().unwrap_or_else(|| {
        app.state::<AppState>()
            .google
            .lock()
            .map(|g| g.calendars.clone())
            .unwrap_or_default()
    });
    let events = if settings.calendar_enabled {
        Some(fetch_events(app, &known).await?)
    } else {
        None
    };
    let tasks = if settings.tasks_enabled {
        Some(fetch_tasks(app).await?)
    } else {
        None
    };
    {
        let st = app.state::<AppState>();
        if let Ok(mut g) = st.google.lock() {
            g.events = events.unwrap_or_default();
            g.tasks = tasks.unwrap_or_default();
            if let Some(c) = calendars {
                g.calendars = c;
            }
            g.last_sync = Some(util::now_ms());
            g.error = None;
        };
    }
    emit_data(app);
    Ok(())
}

pub fn spawn(app: AppHandle) {
    let sync_app = app.clone();
    tauri::async_runtime::spawn(async move {
        let app = sync_app;
        tokio::time::sleep(Duration::from_secs(4)).await;
        loop {
            let (enabled, connected, backoff) = {
                let st = app.state::<AppState>();
                let s = st.settings();
                let (connected, backoff) = st
                    .google
                    .lock()
                    .map(|g| (g.connected, g.backoff))
                    .unwrap_or((false, 0));
                (s.calendar_enabled || s.tasks_enabled, connected, backoff)
            };
            let mut wait = if backoff > 0 {
                backoff
            } else {
                SYNC_INTERVAL_SECS
            };
            if enabled && connected {
                let result = sync_once(&app).await;
                {
                    let st = app.state::<AppState>();
                    if let Ok(mut g) = st.google.lock() {
                        match &result {
                            Ok(()) => g.backoff = 0,
                            Err(e) => {
                                g.backoff = (g.backoff.max(15) * 2).min(MAX_BACKOFF_SECS);
                                g.error = Some(e.clone());
                            }
                        }
                        wait = if g.backoff > 0 {
                            g.backoff
                        } else {
                            SYNC_INTERVAL_SECS
                        };
                    };
                }
                emit_status(&app);
            }
            let notified = {
                let st = app.state::<AppState>();
                tokio::time::timeout(Duration::from_secs(wait), st.google_wake.notified())
                    .await
                    .is_ok()
            };
            if notified {
                // Settings changed / manual sync / wake-up: start from a clean slate.
                if let Ok(mut g) = app.state::<AppState>().google.lock() {
                    g.backoff = 0;
                };
            }
        }
    });

    tauri::async_runtime::spawn(async move {
        let mut last = util::now_ms();
        loop {
            check_calendar_alerts(&app);
            tokio::time::sleep(Duration::from_secs(10)).await;
            let now = util::now_ms();
            if now - last > 45_000 {
                // The PC slept (or the clock jumped): refresh right away.
                app.state::<AppState>().google_wake.notify_one();
            }
            last = now;
        }
    });
}

/// Manual sync (`force`) or "refresh if older than 30 s" when a page opens.
pub fn sync_now(app: &AppHandle, force: bool) {
    let st = app.state::<AppState>();
    if !force {
        let fresh = st
            .google
            .lock()
            .ok()
            .and_then(|g| g.last_sync)
            .map_or(false, |t| util::now_ms() - t < STALE_MS);
        if fresh {
            return;
        }
    }
    st.google_wake.notify_one();
}

fn starts_in_text(en: bool, ms: i64) -> String {
    let mins = ((ms + 59_999) / 60_000).max(1);
    match (mins >= 60, en) {
        (true, true) => format!("Starts in {} h", (mins + 30) / 60),
        (true, false) => format!("Mulai {} jam lagi", (mins + 30) / 60),
        (false, true) => format!("Starts in {mins} min"),
        (false, false) => format!("Mulai {mins} menit lagi"),
    }
}

/// Turns cached events into notch activities. Each event pops up at its own
/// Google reminders (or the lead from Settings) and when it starts; events
/// with a meeting link offer "Join" from a few minutes before until they end.
fn check_calendar_alerts(app: &AppHandle) {
    let st = app.state::<AppState>();
    let s = st.settings();
    let now = util::now_ms();
    let join_lead = i64::from(s.join_lead_minutes) * 60_000;
    let (events, dismissed) = match st.google.lock() {
        Ok(g) if g.connected => (g.events.clone(), g.dismissed.clone()),
        _ => (Vec::new(), HashSet::new()),
    };
    let quiet = st
        .notch
        .lock()
        .map(|n| !n.visible)
        .unwrap_or(false);

    let mut active: HashSet<String> = HashSet::new();
    let mut to_notify: Vec<(String, String, i64)> = Vec::new();
    if s.calendar_enabled {
        for ev in events.iter().filter(|e| !e.all_day) {
            let id = format!("cal:{}", ev.id);
            if dismissed.contains(&id) {
                continue;
            }
            let max_lead = ev.reminders.iter().copied().max().unwrap_or(0) * 60_000;
            let join = s.join_button && ev.join_url.is_some();
            let mut from = ev.start - max_lead;
            if join {
                from = from.min(ev.start - join_lead);
            }
            let until = if join {
                ev.end.max(ev.start + 60_000)
            } else {
                (ev.start + 5 * 60_000).min(ev.end.max(ev.start + 60_000))
            };
            if now < from || now >= until {
                continue;
            }
            let started = now >= ev.start;
            // The latest reminder point that has passed (e.g. `r10`), or `start`.
            let stage = if started {
                "start".to_string()
            } else {
                ev.reminders
                    .iter()
                    .copied()
                    .filter(|m| now >= ev.start - m * 60_000)
                    .min()
                    .map(|m| format!("r{m}"))
                    .unwrap_or_else(|| "join".to_string())
            };
            let can_join = join && now >= ev.start - join_lead;
            let popup = stage != "join";

            let mut a = Activity::new(
                &id,
                "calendar",
                if started { "start" } else { "soon" },
                &ev.title,
            );
            a.slot = "primary".into();
            a.priority = 90;
            a.popup = popup;
            a.popup_key = stage.clone();
            a.starts_at = Some(ev.start);
            a.ends_at = Some(ev.end);
            a.subtitle = ev.location.clone();
            let mut actions: Vec<String> = Vec::new();
            if can_join {
                actions.push("join".into());
            }
            if ev.link.is_some() {
                actions.push("open".into());
            }
            actions.push("dismiss".into());
            a.actions = actions;
            a.data = json!({
                "eventId": ev.id,
                "link": ev.link,
                "location": ev.location,
                "joinUrl": if join { ev.join_url.clone() } else { None },
                "joinKind": ev.join_kind,
                "color": ev.color,
                "stage": stage,
            });
            st.bus.upsert(a);
            if quiet && popup {
                to_notify.push((format!("{}#{stage}", ev.id), ev.title.clone(), ev.start - now));
            }
            active.insert(id);
        }
    }

    if !to_notify.is_empty() {
        let fresh: Vec<(String, String, i64)> = match st.google.lock() {
            Ok(mut g) => to_notify
                .into_iter()
                .filter(|(key, _, _)| g.notified.insert(key.clone()))
                .collect(),
            Err(_) => Vec::new(),
        };
        let en = s.language == "en";
        for (_, title, left) in fresh {
            let body = if left <= 0 {
                if en {
                    "Starting now".to_string()
                } else {
                    "Dimulai sekarang".to_string()
                }
            } else {
                starts_in_text(en, left)
            };
            windows_notify(app, &title, &body);
        }
    }

    for a in st.bus.snapshot() {
        if a.id.starts_with("cal:") && !active.contains(&a.id) {
            st.bus.remove(&a.id);
        }
    }
}

/// "Dismiss" on a calendar activity: hide it until the event is over.
pub fn dismiss(app: &AppHandle, id: &str) {
    let st = app.state::<AppState>();
    if let Ok(mut g) = st.google.lock() {
        g.dismissed.insert(id.to_string());
    };
    st.bus.remove(id);
}

fn activity_str(app: &AppHandle, id: &str, key: &str) -> Option<String> {
    app.state::<AppState>().bus.get(id).and_then(|a| {
        a.data
            .get(key)
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
    })
}

/// Opens the event page in Google Calendar.
pub fn open_event(app: &AppHandle, id: &str) -> Result<(), String> {
    if let Some(link) = activity_str(app, id, "link") {
        if link.starts_with("https://") {
            app.opener()
                .open_url(link, None::<&str>)
                .map_err(util::err)?;
        }
    }
    Ok(())
}

/// "Join": opens the meeting and hides the activity (it won't nag again).
pub fn join(app: &AppHandle, id: &str) -> Result<(), String> {
    if let Some(url) = activity_str(app, id, "joinUrl") {
        if join_kind(&url).is_some() {
            app.opener()
                .open_url(url, None::<&str>)
                .map_err(util::err)?;
        }
    }
    dismiss(app, id);
    Ok(())
}
