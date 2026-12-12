//! User preferences, persisted as JSON in the `kv` table.

use serde::{Deserialize, Serialize};

pub const SPEED_UNITS: [&str; 4] = ["KB/s", "MB/s", "Kbps", "Mbps"];
/// Dot-scroll pages, in their default order.
pub const PAGES: [&str; 7] = [
    "home",
    "notifications",
    "reminders",
    "calendar",
    "media",
    "timer",
    "speed",
];
const FACE_LEFT: [&str; 4] = ["clockDate", "clock", "speed", "today"];
const FACE_RIGHT: [&str; 4] = ["next", "speed", "today", "none"];
const LYRICS_SOURCES: [&str; 3] = ["both", "lrclib", "local"];
const HOME_BG_SCOPES: [&str; 2] = ["header", "full"];
const FULLSCREEN_MODES: [&str; 3] = ["indicator", "hide", "keep"];
/// What the resting notch can rotate through while a song plays without a lyric line.
pub const AMBIENT: [&str; 6] = ["song", "clock", "agenda", "weather", "speed", "today"];
const AMBIENT_DEFAULT: [&str; 4] = ["song", "clock", "agenda", "weather"];

pub const DEFAULT_SHORTCUT_QUICK: &str = "Ctrl+Alt+R";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    // General
    pub language: String,
    pub splash_enabled: bool,
    pub launch_at_login: bool,
    /// The first-run "what will you use Vizels for?" screen was answered.
    pub onboarded: bool,
    /// Global shortcut for a new reminder (empty = off).
    pub shortcut_quick: String,

    // Notch (Settings → Tampilan)
    /// `top` notch · `top-float` pill below the edge · `top-right` notch · `bottom` notch above the taskbar · `free` pill.
    pub position: String,
    /// Slim compact notch (24 px instead of 28 px).
    pub slim: bool,
    /// Open when the cursor rests on the resting notch (it is click-through until then).
    pub hover_expand: bool,
    /// Shrink to a thin line while a fullscreen window (video, game, F11) is active (kept for legacy saves).
    pub tuck: bool,
    /// Behaviour over fullscreen windows: `indicator` (small visible bar), `hide` (completely hidden), `keep` (stay normal).
    #[serde(default)]
    pub fullscreen_mode: String,
    /// Thin coloured rim so the notch stays visible over dark apps.
    pub edge_glow: bool,
    /// Weather on Home.
    /// Look for a new Vizels version in the background (every 6 hours).
    pub update_auto: bool,
    pub weather_enabled: bool,
    /// Find the place automatically (Windows location, else a guess from the IP).
    pub weather_auto: bool,
    /// City typed by the user; when set it wins over the automatic place.
    pub weather_city: String,
    pub face_left: String,
    pub face_right: String,
    /// Enabled dot-scroll pages in display order.
    pub pages: Vec<String>,
    pub reduce_motion: bool,
    /// Optional custom Home background photo/GIF layout (`header` = top banner fading to black, `full` = whole Home page).
    pub home_bg_scope: String,
    /// Non-destructive crop focal point X (`0..=100` %, preserves GIF animation).
    pub home_bg_x: f64,
    /// Non-destructive crop focal point Y (`0..=100` %, preserves GIF animation).
    pub home_bg_y: f64,
    /// Non-destructive crop zoom factor (`1.0..=2.5`).
    pub home_bg_zoom: f64,

    // Speed alerts
    pub alert_pulse: bool,
    pub alert_popup: bool,
    pub down_warn_val: f64,
    pub down_warn_unit: String,
    pub up_warn_val: f64,
    pub up_warn_unit: String,

    // Reminders & timer
    pub reminder_windows_notify: bool,
    /// Default advance reminders (minutes before due) prefilled on new local reminders.
    pub reminder_leads: Vec<i64>,
    /// Pop the notch open when an advance reminder fires (off = peek quietly in resting notch).
    pub reminder_lead_popup: bool,
    pub snooze_minutes: u32,
    pub pomodoro_focus: u32,
    pub pomodoro_break: u32,
    pub pomodoro_long_break: u32,
    pub pomodoro_rounds: u32,

    // Google integration (opt-in)
    /// Manual OAuth client (advanced). Empty → the client baked in at build time.
    pub google_client_id: String,
    pub google_client_secret: String,
    pub calendar_enabled: bool,
    pub tasks_enabled: bool,
    /// Alert lead when an event has no Google reminders (or they are ignored).
    pub calendar_lead_minutes: u32,
    /// Calendars to show (empty = primary only).
    pub calendar_ids: Vec<String>,
    pub follow_google_reminders: bool,
    pub show_past_events: bool,
    /// Google's holiday calendars appear in the Agenda (no alerts for them).
    pub show_holidays: bool,
    pub join_button: bool,
    pub join_lead_minutes: u32,

    // Media (local Windows GSMTC) & lyrics
    pub media_enabled: bool,
    pub lyrics_enabled: bool,
    /// The one-time "lyrics come from LRCLIB" card was accepted.
    pub lyrics_consent: bool,
    pub lyrics_source: String,
    pub lyrics_in_notch: bool,
    pub lyrics_folder: String,
    pub lyrics_offset_ms: i64,
    /// While a song plays without a lyric line, the resting notch also rotates through other widgets.
    pub media_rotate: bool,
    /// Seconds the song stays before the next widget takes over.
    pub media_rotate_sec: u32,
    /// Seconds each of the other widgets stays.
    pub media_rotate_hold_sec: u32,
    /// Widgets in rotation order (`song` is always in it).
    pub media_rotate_items: Vec<String>,

    // Windows system notifications (other apps via UserNotificationListener)
    pub sys_notif_enabled: bool,
    /// Pop the notch open when a matching Windows notification arrives.
    pub sys_notif_popup: bool,
    /// Pop up for every app instead of only those marked Important.
    pub sys_notif_all_popup: bool,
    /// Normalised app keys marked Important (e.g. `whatsapp`, `discord`, `chrome`).
    pub sys_notif_apps: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "id".into(),
            splash_enabled: true,
            launch_at_login: false,
            onboarded: false,
            shortcut_quick: DEFAULT_SHORTCUT_QUICK.into(),

            position: "top".into(),
            slim: false,
            hover_expand: true,
            tuck: true,
            fullscreen_mode: "indicator".into(),
            edge_glow: true,
            update_auto: true,
            weather_enabled: true,
            weather_auto: true,
            weather_city: String::new(),
            face_left: "clockDate".into(),
            face_right: "next".into(),
            pages: PAGES.iter().map(|p| p.to_string()).collect(),
            reduce_motion: false,
            home_bg_scope: "header".into(),
            home_bg_x: 50.0,
            home_bg_y: 50.0,
            home_bg_zoom: 1.0,

            alert_pulse: true,
            alert_popup: true,
            down_warn_val: 5.0,
            down_warn_unit: "MB/s".into(),
            up_warn_val: 2.0,
            up_warn_unit: "MB/s".into(),

            reminder_windows_notify: true,
            reminder_leads: Vec::new(),
            reminder_lead_popup: true,
            snooze_minutes: 10,
            pomodoro_focus: 25,
            pomodoro_break: 5,
            pomodoro_long_break: 15,
            pomodoro_rounds: 4,

            google_client_id: String::new(),
            google_client_secret: String::new(),
            calendar_enabled: true,
            tasks_enabled: true,
            calendar_lead_minutes: 10,
            calendar_ids: Vec::new(),
            follow_google_reminders: true,
            show_past_events: false,
            show_holidays: true,
            join_button: true,
            join_lead_minutes: 5,

            media_enabled: true,
            lyrics_enabled: false,
            lyrics_consent: false,
            lyrics_source: "both".into(),
            lyrics_in_notch: true,
            lyrics_folder: String::new(),
            lyrics_offset_ms: 0,
            media_rotate: true,
            media_rotate_sec: 30,
            media_rotate_hold_sec: 6,
            media_rotate_items: AMBIENT_DEFAULT.iter().map(|p| p.to_string()).collect(),

            sys_notif_enabled: true,
            sys_notif_popup: true,
            sys_notif_all_popup: false,
            sys_notif_apps: Vec::new(),
        }
    }
}

fn one_of(value: &mut String, allowed: &[&str], fallback: &str) {
    if !allowed.contains(&value.as_str()) {
        *value = fallback.to_string();
    }
}

impl Settings {
    /// Clamps and normalises values coming from disk or from the UI.
    pub fn sanitize(mut self) -> Self {
        if self.language != "en" {
            self.language = "id".into();
        }
        // The notch always lives top-center; placement is not a user option (old saves are reset).
        self.position = "top".into();
        if self.fullscreen_mode.is_empty() {
            self.fullscreen_mode = if self.tuck { "indicator" } else { "keep" }.into();
        }
        one_of(&mut self.fullscreen_mode, &FULLSCREEN_MODES, "indicator");
        self.tuck = self.fullscreen_mode != "keep";
        one_of(&mut self.face_left, &FACE_LEFT, "clockDate");
        one_of(&mut self.face_right, &FACE_RIGHT, "next");
        one_of(&mut self.lyrics_source, &LYRICS_SOURCES, "both");
        one_of(&mut self.home_bg_scope, &HOME_BG_SCOPES, "header");
        self.home_bg_x = if self.home_bg_x.is_finite() {
            self.home_bg_x.clamp(0.0, 100.0)
        } else {
            50.0
        };
        self.home_bg_y = if self.home_bg_y.is_finite() {
            self.home_bg_y.clamp(0.0, 100.0)
        } else {
            50.0
        };
        self.home_bg_zoom = if self.home_bg_zoom.is_finite() {
            self.home_bg_zoom.clamp(1.0, 2.5)
        } else {
            1.0
        };
        one_of(&mut self.down_warn_unit, &SPEED_UNITS, "MB/s");
        one_of(&mut self.up_warn_unit, &SPEED_UNITS, "MB/s");
        if !(self.down_warn_val.is_finite() && self.down_warn_val > 0.0) {
            self.down_warn_val = 5.0;
        }
        if !(self.up_warn_val.is_finite() && self.up_warn_val > 0.0) {
            self.up_warn_val = 2.0;
        }

        let mut pages: Vec<String> = Vec::new();
        for p in &self.pages {
            if PAGES.contains(&p.as_str()) && !pages.contains(p) {
                pages.push(p.clone());
            }
        }
        if pages.is_empty() {
            pages = PAGES.iter().map(|p| p.to_string()).collect();
        }
        self.pages = pages;

        let mut items: Vec<String> = Vec::new();
        for p in &self.media_rotate_items {
            if AMBIENT.contains(&p.as_str()) && !items.contains(p) {
                items.push(p.clone());
            }
        }
        if !items.iter().any(|p| p == "song") {
            items.insert(0, "song".into());
        }
        self.media_rotate_items = items;
        self.media_rotate_sec = self.media_rotate_sec.clamp(10, 600);
        self.media_rotate_hold_sec = self.media_rotate_hold_sec.clamp(3, 120);

        self.shortcut_quick = self.shortcut_quick.trim().chars().take(40).collect();
        self.weather_city = self.weather_city.trim().chars().take(60).collect();
        self.snooze_minutes = self.snooze_minutes.clamp(1, 240);
        self.reminder_leads.retain(|m| *m >= 1 && *m <= 40_320);
        self.reminder_leads.sort_unstable();
        self.reminder_leads.dedup();
        self.reminder_leads.truncate(5);
        self.pomodoro_focus = self.pomodoro_focus.clamp(5, 120);
        self.pomodoro_break = self.pomodoro_break.clamp(1, 60);
        self.pomodoro_long_break = self.pomodoro_long_break.clamp(1, 90);
        self.pomodoro_rounds = self.pomodoro_rounds.clamp(2, 8);
        self.calendar_lead_minutes = self.calendar_lead_minutes.clamp(1, 120);
        self.join_lead_minutes = self.join_lead_minutes.clamp(1, 30);
        self.lyrics_offset_ms = self.lyrics_offset_ms.clamp(-10_000, 10_000);
        self.google_client_id = self.google_client_id.trim().to_string();
        self.google_client_secret = self.google_client_secret.trim().to_string();
        self.lyrics_folder = self.lyrics_folder.trim().to_string();
        self.calendar_ids.retain(|c| !c.trim().is_empty());
        self.calendar_ids.dedup();
        let mut apps: Vec<String> = Vec::new();
        for raw in &self.sys_notif_apps {
            let k: String = raw
                .trim()
                .to_ascii_lowercase()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(48)
                .collect();
            if !k.is_empty() && k != "vizels" && !apps.contains(&k) {
                apps.push(k);
            }
        }
        apps.truncate(80);
        self.sys_notif_apps = apps;
        self
    }

    pub fn unit_bytes(unit: &str) -> f64 {
        match unit {
            "KB/s" => 1024.0,
            "Kbps" => 1000.0 / 8.0,
            "Mbps" => 1_000_000.0 / 8.0,
            _ => 1024.0 * 1024.0, // MB/s
        }
    }

    pub fn down_threshold(&self) -> f64 {
        self.down_warn_val * Self::unit_bytes(&self.down_warn_unit)
    }

    pub fn up_threshold(&self) -> f64 {
        self.up_warn_val * Self::unit_bytes(&self.up_warn_unit)
    }

    /// `notch` for the edge presets, `pill` for the floating ones.
    pub fn shape(&self) -> &'static str {
        match self.position.as_str() {
            "top-float" | "free" => "pill",
            _ => "notch",
        }
    }

    /// `top` (grows down) or `bottom` (grows up, above the taskbar). `free` is decided by position.
    pub fn fixed_anchor(&self) -> Option<&'static str> {
        match self.position.as_str() {
            "bottom" => Some("bottom"),
            "free" => None,
            _ => Some("top"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Settings;

    #[test]
    fn fullscreen_mode_migrates_from_legacy_tuck() {
        let off: Settings = serde_json::from_str(r#"{"tuck":false}"#).unwrap();
        let off = off.sanitize();
        assert_eq!(off.fullscreen_mode, "keep");
        assert!(!off.tuck);

        let on: Settings = serde_json::from_str(r#"{"tuck":true}"#).unwrap();
        let on = on.sanitize();
        assert_eq!(on.fullscreen_mode, "indicator");
        assert!(on.tuck);

        let hide: Settings = serde_json::from_str(r#"{"fullscreenMode":"hide","tuck":false}"#).unwrap();
        let hide = hide.sanitize();
        assert_eq!(hide.fullscreen_mode, "hide");
        assert!(hide.tuck);
    }
}
