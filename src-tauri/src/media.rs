//! Now-playing provider via Windows Global System Media Transport Controls
//! (GSMTC). Works locally for Spotify, browsers (YouTube), Media Player… —
//! no login, no API key. Publishes the `media` activity; album art is sent
//! separately (`media:art`) only when the track changes, to keep idle CPU low.

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::state::AppState;

/// Paused sessions keep their place in the notch this long (then: clock + agenda).
pub const PAUSED_KEEP_SECS: u64 = 30;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaArt {
    /// Track key the art belongs to.
    pub key: String,
    /// `data:` URL, or `None` when the app gives no artwork.
    pub url: Option<String>,
}

pub fn spawn(app: AppHandle) {
    #[cfg(windows)]
    {
        let _ = std::thread::Builder::new()
            .name("vizels-media".into())
            .spawn(move || imp::run(app));
    }
    #[cfg(not(windows))]
    {
        let _ = app;
    }
}

/// `toggle` | `next` | `prev` | `shuffle` | `repeat` | `seek` (ms) | `volume` (0–1).
pub fn control(app: &AppHandle, action: &str, value: Option<f64>) -> Result<(), String> {
    #[cfg(windows)]
    {
        imp::control(app, action, value)
    }
    #[cfg(not(windows))]
    {
        let _ = (app, action, value);
        Err("unsupported".into())
    }
}

/// Current album art (the UI asks once at start; later updates come as events).
pub fn art(app: &AppHandle) -> MediaArt {
    app.state::<AppState>()
        .media_art
        .lock()
        .map(|a| a.clone())
        .unwrap_or_default()
}

/// `Spotify.exe` → `Spotify`, `Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic` → `ZuneMusic`.
pub fn pretty_app_name(aumid: &str) -> String {
    let raw = aumid.rsplit(['\\', '/']).next().unwrap_or(aumid);
    let raw = raw.split('!').next().unwrap_or(raw);
    let raw = raw.split('_').next().unwrap_or(raw);
    let raw = raw
        .strip_suffix(".exe")
        .or_else(|| raw.strip_suffix(".EXE"))
        .unwrap_or(raw);
    let raw = raw.rsplit('.').next().unwrap_or(raw);
    match raw.to_lowercase().as_str() {
        "spotify" | "spotifymusic" => "Spotify".into(),
        "chrome" => "Chrome".into(),
        "msedge" => "Edge".into(),
        "firefox" => "Firefox".into(),
        "zunemusic" => "Media Player".into(),
        "vlc" => "VLC".into(),
        _ => {
            let mut c = raw.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::time::{Duration, Instant};

    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;
    use serde_json::json;
    use tauri::{AppHandle, Emitter, Manager};
    use windows::core::Interface;
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as SessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
    };
    use windows::Media::MediaPlaybackAutoRepeatMode as RepeatMode;
    use windows::Storage::Streams::DataReader;
    use windows_future::IAsyncOperation;

    use super::{MediaArt, PAUSED_KEEP_SECS};
    use crate::activity::Activity;
    use crate::state::AppState;
    use crate::{audio, lyrics};

    /// 100-ns ticks between 1601-01-01 and 1970-01-01.
    const EPOCH_DIFF_100NS: i64 = 116_444_736_000_000_000;

    /// After a button press the loop polls quickly for a moment, so the UI
    /// follows the app within ~150 ms instead of up to a second.
    static FAST_POLLS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    /// The volume was just changed: read it again on the next poll.
    static VOLUME_STALE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    fn poll_fast() {
        FAST_POLLS.store(10, std::sync::atomic::Ordering::Relaxed);
    }

    /// Waits ~1 s between polls, or 150 ms while fast polling.
    fn wait_next_poll() {
        use std::sync::atomic::Ordering;
        for _ in 0..20 {
            let fast = FAST_POLLS.load(Ordering::Relaxed);
            if fast > 0 {
                FAST_POLLS.store(fast - 1, Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(150));
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    struct Snapshot {
        title: String,
        artist: String,
        album: String,
        app: String,
        app_id: String,
        playing: bool,
        position_ms: i64,
        duration_ms: i64,
        position_at: i64,
        shuffle: Option<bool>,
        repeat: Option<&'static str>,
        can_shuffle: bool,
        can_repeat: bool,
        can_seek: bool,
    }

    fn manager() -> windows::core::Result<SessionManager> {
        SessionManager::RequestAsync()?.join()
    }

    fn repeat_name(m: RepeatMode) -> &'static str {
        if m == RepeatMode::Track {
            "track"
        } else if m == RepeatMode::List {
            "list"
        } else {
            "none"
        }
    }

    fn read(session: &Session) -> Option<Snapshot> {
        let props = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let title = props
            .Title()
            .map(|h| h.to_string_lossy())
            .unwrap_or_default();
        if title.trim().is_empty() {
            return None;
        }
        let artist = props
            .Artist()
            .map(|h| h.to_string_lossy())
            .unwrap_or_default();
        let album = props
            .AlbumTitle()
            .map(|h| h.to_string_lossy())
            .unwrap_or_default();
        let app_id = session
            .SourceAppUserModelId()
            .map(|h| h.to_string_lossy())
            .unwrap_or_default();
        let app = super::pretty_app_name(&app_id);
        let info = session.GetPlaybackInfo().ok();
        let playing = info
            .as_ref()
            .and_then(|p| p.PlaybackStatus().ok())
            .map(|s| s == PlaybackStatus::Playing)
            .unwrap_or(false);
        let shuffle = info
            .as_ref()
            .and_then(|p| p.IsShuffleActive().ok())
            .and_then(|r| r.Value().ok());
        let repeat = info
            .as_ref()
            .and_then(|p| p.AutoRepeatMode().ok())
            .and_then(|r| r.Value().ok())
            .map(repeat_name);
        let controls = info.as_ref().and_then(|p| p.Controls().ok());
        let can_shuffle = controls
            .as_ref()
            .and_then(|c| c.IsShuffleEnabled().ok())
            .unwrap_or(false);
        let can_repeat = controls
            .as_ref()
            .and_then(|c| c.IsRepeatEnabled().ok())
            .unwrap_or(false);
        let can_seek = controls
            .as_ref()
            .and_then(|c| c.IsPlaybackPositionEnabled().ok())
            .unwrap_or(false);
        let (position_ms, duration_ms, position_at) = match session.GetTimelineProperties() {
            Ok(t) => {
                let pos = t.Position().map(|p| p.Duration / 10_000).unwrap_or(0);
                let start = t.StartTime().map(|p| p.Duration / 10_000).unwrap_or(0);
                let end = t.EndTime().map(|p| p.Duration / 10_000).unwrap_or(0);
                let updated = t
                    .LastUpdatedTime()
                    .map(|d| (d.UniversalTime - EPOCH_DIFF_100NS) / 10_000)
                    .unwrap_or(0);
                ((pos - start).max(0), (end - start).max(0), updated)
            }
            Err(_) => (0, 0, 0),
        };
        Some(Snapshot {
            title,
            artist,
            album,
            app,
            app_id,
            playing,
            position_ms,
            duration_ms,
            position_at,
            shuffle,
            repeat,
            can_shuffle,
            can_repeat,
            can_seek,
        })
    }

    /// Album art as a `data:` URL (≤ 1.5 MB).
    fn thumbnail(session: &Session) -> Option<String> {
        let props = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let reference = props.Thumbnail().ok()?;
        let stream = reference.OpenReadAsync().ok()?.join().ok()?;
        let size = stream.Size().ok()?;
        if size == 0 || size > 1_500_000 {
            return None;
        }
        let content_type = stream
            .ContentType()
            .map(|h| h.to_string_lossy())
            .ok()
            .filter(|c| c.starts_with("image/"))
            .unwrap_or_else(|| "image/png".to_string());
        let input = stream.GetInputStreamAt(0).ok()?;
        let reader = DataReader::CreateDataReader(&input).ok()?;
        let loaded = reader
            .LoadAsync(size as u32)
            .ok()?
            .cast::<IAsyncOperation<u32>>()
            .ok()?
            .join()
            .ok()?;
        let mut buf = vec![0u8; loaded as usize];
        reader.ReadBytes(&mut buf).ok()?;
        Some(format!(
            "data:{content_type};base64,{}",
            STANDARD.encode(&buf)
        ))
    }

    fn publish_art(app: &AppHandle, art: MediaArt) {
        if let Ok(mut cur) = app.state::<AppState>().media_art.lock() {
            *cur = art.clone();
        }
        let _ = app.emit("media:art", &art);
    }

    pub fn run(app: AppHandle) {
        let mut mgr: Option<SessionManager> = None;
        let mut last_track = String::new();
        let mut paused_since: Option<Instant> = None;
        let mut failures = 0u32;
        let mut volume: Option<f32> = None;
        let mut volume_checked = Instant::now() - Duration::from_secs(10);

        loop {
            wait_next_poll();
            if VOLUME_STALE.swap(false, std::sync::atomic::Ordering::Relaxed) {
                volume_checked = Instant::now() - Duration::from_secs(10);
            }
            let st = app.state::<AppState>();
            if !st.settings().media_enabled {
                if !last_track.is_empty() {
                    st.bus.remove("media");
                    publish_art(&app, MediaArt::default());
                    lyrics::on_track(&app, None);
                    last_track.clear();
                }
                mgr = None;
                continue;
            }
            if mgr.is_none() {
                mgr = manager().ok();
            }
            let Some(m) = mgr.as_ref() else { continue };
            let session = m.GetCurrentSession().ok();

            match session.as_ref().and_then(read) {
                Some(snap) => {
                    failures = 0;
                    let key = format!("{}|{}|{}", snap.app, snap.title, snap.artist);
                    if key != last_track {
                        last_track = key.clone();
                        let url = session.as_ref().and_then(thumbnail);
                        publish_art(&app, MediaArt { key: key.clone(), url });
                        lyrics::on_track(
                            &app,
                            Some(lyrics::TrackInfo {
                                key: key.clone(),
                                title: snap.title.clone(),
                                artist: snap.artist.clone(),
                                album: snap.album.clone(),
                                duration_ms: snap.duration_ms,
                            }),
                        );
                        volume_checked = Instant::now() - Duration::from_secs(10);
                    }
                    if snap.playing {
                        paused_since = None;
                    } else if paused_since.is_none() {
                        paused_since = Some(Instant::now());
                    }
                    let shown = snap.playing
                        || paused_since.map_or(false, |t| {
                            t.elapsed() < Duration::from_secs(PAUSED_KEEP_SECS)
                        });
                    if volume_checked.elapsed() >= Duration::from_secs(2) {
                        volume_checked = Instant::now();
                        volume = audio::get_volume(&snap.app, &snap.app_id);
                    }

                    let mut a = Activity::new(
                        "media",
                        "media",
                        if snap.playing { "playing" } else { "paused" },
                        &snap.title,
                    );
                    a.subtitle = if snap.artist.is_empty() {
                        None
                    } else {
                        Some(snap.artist.clone())
                    };
                    a.slot = if shown { "primary".into() } else { "none".into() };
                    a.priority = if snap.playing { 40 } else { 38 };
                    a.actions = vec!["prev".into(), "toggle".into(), "next".into()];
                    a.data = json!({
                        "trackKey": key,
                        "artist": snap.artist,
                        "album": snap.album,
                        "app": snap.app,
                        "playing": snap.playing,
                        "positionMs": snap.position_ms,
                        "durationMs": snap.duration_ms,
                        "positionAt": snap.position_at,
                        "shuffle": snap.shuffle,
                        "repeat": snap.repeat,
                        "canShuffle": snap.can_shuffle,
                        "canRepeat": snap.can_repeat,
                        "canSeek": snap.can_seek,
                        "volume": volume,
                    });
                    st.bus.upsert(a);
                }
                None => {
                    failures += 1;
                    if !last_track.is_empty() {
                        st.bus.remove("media");
                        publish_art(&app, MediaArt::default());
                        lyrics::on_track(&app, None);
                        last_track.clear();
                    }
                    paused_since = None;
                    if failures > 30 {
                        // Re-acquire the manager now and then (e.g. after Explorer restarts).
                        mgr = None;
                        failures = 0;
                    }
                }
            }
        }
    }

    pub fn control(app: &AppHandle, action: &str, value: Option<f64>) -> Result<(), String> {
        let mgr = manager().map_err(|e| e.to_string())?;
        let session = mgr.GetCurrentSession().map_err(|e| e.to_string())?;
        let op = match action {
            "toggle" => session.TryTogglePlayPauseAsync(),
            "next" => session.TrySkipNextAsync(),
            "prev" => session.TrySkipPreviousAsync(),
            "shuffle" => {
                let on = session
                    .GetPlaybackInfo()
                    .and_then(|p| p.IsShuffleActive())
                    .and_then(|r| r.Value())
                    .unwrap_or(false);
                session.TryChangeShuffleActiveAsync(!on)
            }
            "repeat" => {
                let cur = session
                    .GetPlaybackInfo()
                    .and_then(|p| p.AutoRepeatMode())
                    .and_then(|r| r.Value())
                    .unwrap_or(RepeatMode::None);
                let next = if cur == RepeatMode::None {
                    RepeatMode::List
                } else if cur == RepeatMode::List {
                    RepeatMode::Track
                } else {
                    RepeatMode::None
                };
                session.TryChangeAutoRepeatModeAsync(next)
            }
            "seek" => {
                let ms = value.ok_or_else(|| "missing_value".to_string())?;
                let start = session
                    .GetTimelineProperties()
                    .and_then(|t| t.StartTime())
                    .map(|t| t.Duration)
                    .unwrap_or(0);
                let ticks = start + (ms.max(0.0) as i64) * 10_000;
                session.TryChangePlaybackPositionAsync(ticks)
            }
            "volume" => {
                let level = value.ok_or_else(|| "missing_value".to_string())?;
                let app_id = session
                    .SourceAppUserModelId()
                    .map(|h| h.to_string_lossy())
                    .unwrap_or_default();
                let name = super::pretty_app_name(&app_id);
                audio::set_volume(&name, &app_id, level as f32)?;
                VOLUME_STALE.store(true, std::sync::atomic::Ordering::Relaxed);
                poll_fast();
                return Ok(());
            }
            _ => return Err("unknown_action".into()),
        }
        .map_err(|e| e.to_string())?;
        let _ = app;
        let done = op.join().map(|_| ()).map_err(|e| e.to_string());
        poll_fast();
        done
    }
}
