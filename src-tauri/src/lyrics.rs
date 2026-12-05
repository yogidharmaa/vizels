//! Optional synced lyrics (off by default). Sources, in order: the user's own
//! `.lrc` folder, then LRCLIB (community database, no API key). Every result —
//! "not found" included — is cached in the local database, so each song is
//! looked up once. Nothing is fetched while the feature is off.

use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;
use crate::{db, util};

const LRCLIB_GET: &str = "https://lrclib.net/api/get";
const LRCLIB_SEARCH: &str = "https://lrclib.net/api/search";
/// "Not found" is retried after this long (new lyrics get added over time).
const NEGATIVE_TTL_MS: i64 = 3 * 24 * 3_600_000;

#[derive(Debug, Clone)]
pub struct TrackInfo {
    pub key: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: i64,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsPayload {
    /// Track key (`app|title|artist`) the lyrics belong to.
    pub key: String,
    /// `off` | `loading` | `found` | `none` | `error`
    pub status: String,
    /// LRC text with `[mm:ss.xx]` time tags.
    pub synced: Option<String>,
    pub plain: Option<String>,
    /// `local` | `lrclib`
    pub source: Option<String>,
    pub instrumental: bool,
}

#[derive(Default)]
pub struct LyricsState {
    pub track: Option<TrackInfo>,
    pub current: LyricsPayload,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrcLibRecord {
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    instrumental: Option<bool>,
    #[serde(default)]
    plain_lyrics: Option<String>,
    #[serde(default)]
    synced_lyrics: Option<String>,
}

fn http() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        Client::builder()
            .timeout(Duration::from_secs(12))
            .user_agent(concat!(
                "Vizels/",
                env!("CARGO_PKG_VERSION"),
                " (https://github.com/yogidharmaa/vizels)"
            ))
            .build()
            .unwrap_or_default()
    })
}

fn publish(app: &AppHandle, payload: LyricsPayload) {
    if let Ok(mut l) = app.state::<AppState>().lyrics.lock() {
        l.current = payload.clone();
    }
    let _ = app.emit("lyrics:data", &payload);
}

pub fn current(app: &AppHandle) -> LyricsPayload {
    app.state::<AppState>()
        .lyrics
        .lock()
        .map(|l| l.current.clone())
        .unwrap_or_default()
}

fn enabled(app: &AppHandle) -> bool {
    let s = app.state::<AppState>().settings();
    s.media_enabled && s.lyrics_enabled && s.lyrics_consent
}

/// Called by the media thread when the track changes (`None` = nothing playing).
pub fn on_track(app: &AppHandle, track: Option<TrackInfo>) {
    if let Ok(mut l) = app.state::<AppState>().lyrics.lock() {
        l.track = track.clone();
    }
    match track {
        Some(t) if enabled(app) => {
            let handle = app.clone();
            tauri::async_runtime::spawn(async move { lookup(handle, t).await });
        }
        Some(t) => publish(
            app,
            LyricsPayload {
                key: t.key,
                status: "off".into(),
                ..LyricsPayload::default()
            },
        ),
        None => publish(
            app,
            LyricsPayload {
                status: "off".into(),
                ..LyricsPayload::default()
            },
        ),
    }
}

/// Settings changed (feature switched on / source / folder): look up again.
pub fn refresh(app: &AppHandle) {
    let track = app
        .state::<AppState>()
        .lyrics
        .lock()
        .ok()
        .and_then(|l| l.track.clone());
    on_track(app, track);
}

fn still_current(app: &AppHandle, key: &str) -> bool {
    app.state::<AppState>()
        .lyrics
        .lock()
        .map(|l| l.track.as_ref().map_or(false, |t| t.key == key))
        .unwrap_or(false)
}

fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}

/// `Artist - Title.lrc` or `Title.lrc` in the user's folder (case-insensitive).
fn local_lrc(folder: &str, t: &TrackInfo) -> Option<String> {
    if folder.is_empty() {
        return None;
    }
    let dir = Path::new(folder);
    let wanted = [
        format!("{} - {}.lrc", sanitize(&t.artist), sanitize(&t.title)).to_lowercase(),
        format!("{}.lrc", sanitize(&t.title)).to_lowercase(),
    ];
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if wanted.contains(&name) {
            if let Ok(text) = std::fs::read_to_string(entry.path()) {
                if !text.trim().is_empty() {
                    return Some(text);
                }
            }
        }
    }
    None
}

fn pick(records: Vec<LrcLibRecord>, duration_s: f64) -> Option<LrcLibRecord> {
    let close = |r: &LrcLibRecord| {
        duration_s <= 0.0 || r.duration.map_or(true, |d| (d - duration_s).abs() <= 3.0)
    };
    let mut best: Option<LrcLibRecord> = None;
    for r in records {
        let synced = r.synced_lyrics.as_deref().map_or(false, |s| !s.trim().is_empty());
        let plain = r.plain_lyrics.as_deref().map_or(false, |s| !s.trim().is_empty());
        if synced && close(&r) {
            return Some(r);
        }
        if best.is_none() && (synced || plain) {
            best = Some(r);
        }
    }
    best
}

async fn lrclib(t: &TrackInfo) -> Result<Option<LrcLibRecord>, String> {
    let duration_s = (t.duration_ms as f64 / 1000.0).round();
    let dur = format!("{}", duration_s as i64);
    let mut query: Vec<(&str, &str)> = vec![
        ("track_name", t.title.as_str()),
        ("artist_name", t.artist.as_str()),
    ];
    if !t.album.is_empty() {
        query.push(("album_name", t.album.as_str()));
    }
    if duration_s > 0.0 {
        query.push(("duration", dur.as_str()));
    }
    let resp = http()
        .get(LRCLIB_GET)
        .query(&query)
        .send()
        .await
        .map_err(util::err)?;
    if resp.status().is_success() {
        let rec: LrcLibRecord = resp.json().await.map_err(util::err)?;
        return Ok(Some(rec));
    }
    if resp.status() != StatusCode::NOT_FOUND {
        return Err(format!("lrclib_{}", resp.status().as_u16()));
    }
    let resp = http()
        .get(LRCLIB_SEARCH)
        .query(&[
            ("track_name", t.title.as_str()),
            ("artist_name", t.artist.as_str()),
        ])
        .send()
        .await
        .map_err(util::err)?;
    if !resp.status().is_success() {
        return Err(format!("lrclib_{}", resp.status().as_u16()));
    }
    let list: Vec<LrcLibRecord> = resp.json().await.map_err(util::err)?;
    Ok(pick(list, duration_s))
}

fn found(key: &str, row: &db::LyricsRow) -> LyricsPayload {
    let has = row.synced.is_some() || row.plain.is_some() || row.instrumental;
    LyricsPayload {
        key: key.to_string(),
        status: if has { "found" } else { "none" }.into(),
        synced: row.synced.clone(),
        plain: row.plain.clone(),
        source: if has { Some(row.source.clone()) } else { None },
        instrumental: row.instrumental,
    }
}

async fn lookup(app: AppHandle, t: TrackInfo) {
    let key = t.key.clone();
    publish(
        &app,
        LyricsPayload {
            key: key.clone(),
            status: "loading".into(),
            ..LyricsPayload::default()
        },
    );
    let settings = app.state::<AppState>().settings();

    // 1. cache
    let cached = app
        .state::<AppState>()
        .db
        .lock()
        .ok()
        .and_then(|c| db::lyrics_get(&c, &key));
    if let Some(row) = cached {
        let negative = row.synced.is_none() && row.plain.is_none() && !row.instrumental;
        if !negative || util::now_ms() - row.fetched_at < NEGATIVE_TTL_MS {
            if still_current(&app, &key) {
                publish(&app, found(&key, &row));
            }
            return;
        }
    }

    // 2. the user's .lrc folder
    let mut row: Option<db::LyricsRow> = None;
    if settings.lyrics_source != "lrclib" {
        if let Some(text) = local_lrc(&settings.lyrics_folder, &t) {
            let synced = text.contains('[') && text.contains(':');
            row = Some(db::LyricsRow {
                synced: if synced { Some(text.clone()) } else { None },
                plain: if synced { None } else { Some(text) },
                source: "local".into(),
                instrumental: false,
                fetched_at: util::now_ms(),
            });
        }
    }

    // 3. LRCLIB
    if row.is_none() && settings.lyrics_source != "local" {
        match lrclib(&t).await {
            Ok(rec) => {
                let rec = rec.unwrap_or(LrcLibRecord {
                    duration: None,
                    instrumental: None,
                    plain_lyrics: None,
                    synced_lyrics: None,
                });
                let clean = |s: Option<String>| s.filter(|v| !v.trim().is_empty());
                row = Some(db::LyricsRow {
                    synced: clean(rec.synced_lyrics),
                    plain: clean(rec.plain_lyrics),
                    source: "lrclib".into(),
                    instrumental: rec.instrumental.unwrap_or(false),
                    fetched_at: util::now_ms(),
                });
            }
            Err(e) => {
                eprintln!("[lyrics] {e}");
                if still_current(&app, &key) {
                    publish(
                        &app,
                        LyricsPayload {
                            key,
                            status: "error".into(),
                            ..LyricsPayload::default()
                        },
                    );
                }
                return;
            }
        }
    }

    let row = row.unwrap_or(db::LyricsRow {
        synced: None,
        plain: None,
        source: "none".into(),
        instrumental: false,
        fetched_at: util::now_ms(),
    });
    if let Ok(conn) = app.state::<AppState>().db.lock() {
        let _ = db::lyrics_put(&conn, &key, &row);
    }
    if still_current(&app, &key) {
        publish(&app, found(&key, &row));
    }
}
