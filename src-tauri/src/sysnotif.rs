//! Windows system notification listener (`UserNotificationListener`) + live
//! Task Manager running-apps scanner.
//!
//! Captures live Windows toast notifications (WhatsApp, Discord, Chrome,
//! ChatGPT, Outlook, etc.) via the official WinRT `UserNotificationListener`
//! API. Users pick "Important" apps from currently running Task Manager apps
//! (or directly from incoming notifications) to decide which apps pop the
//! notch open. Non-important apps remain visible inside the Notification panel.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;
use crate::{media, util, win};

/// 100-ns ticks between 1601-01-01 (WinRT DateTime epoch) and 1970-01-01 (Unix epoch).
const EPOCH_DIFF_100NS: i64 = 116_444_736_000_000_000;
const MAX_ITEMS: usize = 60;
const MAX_LOGO_CACHE: usize = 48;
const MAX_LOGO_BYTES: u64 = 128 * 1024;
/// Ignore freshly discovered notifications older than this for notch pop-ups.
const POPUP_FRESH_MS: i64 = 5 * 60_000;

/// Common tray/chat/productivity apps shown under "Running" even when minimized without a visible window.
const TRAY_APPS: &[&str] = &[
    "whatsapp",
    "telegram",
    "discord",
    "slack",
    "teams",
    "outlook",
    "thunderbird",
    "signal",
    "line",
    "wechat",
    "messenger",
    "spotify",
    "chrome",
    "msedge",
    "firefox",
    "brave",
    "opera",
    "vivaldi",
    "arc",
    "zen",
    "vscode",
    "chatgpt",
    "claude",
    "zoom",
    "notion",
    "obsidian",
    "steam",
    "onedrive",
    "githubdesktop",
    "figma",
    "postman",
    "mail",
];

/// Low-level Windows processes excluded from the user-facing process list.
const NOISE_PROCESSES: &[&str] = &[
    "system",
    "registry",
    "smss",
    "csrss",
    "wininit",
    "services",
    "lsass",
    "svchost",
    "fontdrvhost",
    "dwm",
    "conhost",
    "sihost",
    "taskhostw",
    "ctfmon",
    "runtimebroker",
    "searchhost",
    "searchindexer",
    "startmenuexperiencehost",
    "shellexperiencehost",
    "shellhost",
    "textinputhost",
    "lockapp",
    "dllhost",
    "wmiprvse",
    "audiodg",
    "spoolsv",
    "msmpeng",
    "securityhealthservice",
    "memory compression",
    "idle",
    "system idle process",
    "applicationframehost",
    "widgetservice",
    "widgets",
    "smartscreen",
    "vizels",
    "msedgewebview2",
    "backgroundtaskhost",
    "aggregatorhost",
    "crashpad_handler",
    "phoneexperiencehost",
];

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SysNotifItem {
    pub id: u32,
    pub app_key: String,
    pub app_id: String,
    pub app_name: String,
    pub title: String,
    pub body: String,
    pub created_at: i64,
    pub icon: Option<String>,
    pub important: bool,
    pub running: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SysNotifSnapshot {
    /// `allowed` | `denied` | `unspecified` | `unsupported` | `error`
    pub access: String,
    pub items: Vec<SysNotifItem>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningApp {
    pub key: String,
    pub name: String,
    pub exe: String,
    pub has_window: bool,
    pub running: bool,
    pub notif_count: usize,
    pub important: bool,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReplyResult {
    pub ok: bool,
    /// `"toast"` | `"action_center"` | `"fallback"`
    pub method: String,
    pub copied: bool,
    pub reason: Option<String>,
}

pub struct SysNotifState {
    pub access: String,
    pub error: Option<String>,
    pub items: Vec<SysNotifItem>,
    pub seen_ids: HashSet<u32>,
    pub seeded: bool,
    pub logos: HashMap<String, Option<String>>,
    /// Best known display name per normalized `app_key`.
    pub names: HashMap<String, String>,
}

impl Default for SysNotifState {
    fn default() -> Self {
        Self {
            access: "unspecified".into(),
            error: None,
            items: Vec::new(),
            seen_ids: HashSet::new(),
            seeded: false,
            logos: HashMap::new(),
            names: HashMap::new(),
        }
    }
}

static WAKE_FLAG: AtomicBool = AtomicBool::new(false);

pub fn wake() {
    WAKE_FLAG.store(true, Ordering::Release);
}

/// Converts a WinRT `DateTime.UniversalTime` (100-ns ticks since 1601-01-01 UTC) to Unix ms.
pub fn filetime_to_unix_ms(universal_time: i64) -> i64 {
    if universal_time <= EPOCH_DIFF_100NS {
        return 0;
    }
    (universal_time - EPOCH_DIFF_100NS) / 10_000
}

/// Normalises an executable name, AppUserModelId, or display name to a stable lowercase key
/// so Task Manager processes (`WhatsApp.Root`, `chrome`, `Code`) match toast AUMIDs/names.
pub fn app_key(raw: &str) -> String {
    let low = raw.trim().to_ascii_lowercase();
    if low.is_empty() {
        return String::new();
    }
    // Check well-known multi-variant desktop apps first.
    if low.contains("whatsapp") {
        return "whatsapp".into();
    }
    if low.contains("telegram") || low.contains("unigram") {
        return "telegram".into();
    }
    if low.contains("discord") {
        return "discord".into();
    }
    if low.contains("ms-teams") || low.contains("msteams") || low.contains("microsoft teams") || low == "teams" {
        return "teams".into();
    }
    if low == "olk" || low.contains("outlook") {
        return "outlook".into();
    }
    if low == "chrome" || low.contains("google chrome") || low.ends_with("\\chrome.exe") {
        return "chrome".into();
    }
    if low == "msedge" || low.contains("microsoft edge") || low.ends_with("\\msedge.exe") {
        return "msedge".into();
    }
    if low.contains("firefox") {
        return "firefox".into();
    }
    if low.contains("brave") {
        return "brave".into();
    }
    if low.contains("opera") {
        return "opera".into();
    }
    if low == "code" || low == "code - insiders" || low.contains("visual studio code") || low == "vscode" {
        return "vscode".into();
    }
    if low.contains("openai.codex") || low.contains("chatgpt") {
        return "chatgpt".into();
    }
    if low.starts_with("claude") || low.contains("!claude") {
        return "claude".into();
    }
    if low.contains("spotify") {
        return "spotify".into();
    }
    if low.contains("slack") {
        return "slack".into();
    }
    if low.contains("signal") {
        return "signal".into();
    }
    if low.contains("thunderbird") {
        return "thunderbird".into();
    }
    if low.contains("notion") {
        return "notion".into();
    }
    if low.contains("obsidian") {
        return "obsidian".into();
    }
    if low.contains("zoom") && !low.contains("zoomit") {
        return "zoom".into();
    }
    if low.contains("steam") {
        return "steam".into();
    }
    if low.contains("onedrive") {
        return "onedrive".into();
    }
    if low.contains("powershell") || low == "pwsh" {
        return "powershell".into();
    }
    if low.contains("windowsterminal") || low == "wt" {
        return "terminal".into();
    }
    if low.contains("windowscamera") || low.contains("cameratroubleshooter") || low == "camera" {
        return "camera".into();
    }
    if low.contains("vizels") {
        return "vizels".into();
    }

    // Generic normalisation: strip path, `!App`, package hash `_...`, `.exe`, reverse-DNS.
    let s = low.rsplit(['\\', '/']).next().unwrap_or(&low);
    let s = s.split('!').next().unwrap_or(s);
    let s = s.split('_').next().unwrap_or(s);
    let s = s.strip_suffix(".exe").unwrap_or(s);
    let s = s.rsplit('.').next().unwrap_or(s);
    let clean: String = s.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if clean.is_empty() {
        low.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
    } else {
        clean
    }
}

/// Human-friendly display name for a known `app_key` or exe fallback.
pub fn pretty_label(key: &str, fallback: &str) -> String {
    match key {
        "whatsapp" => "WhatsApp".into(),
        "telegram" => "Telegram".into(),
        "discord" => "Discord".into(),
        "teams" => "Microsoft Teams".into(),
        "outlook" => "Outlook".into(),
        "chrome" => "Google Chrome".into(),
        "msedge" => "Microsoft Edge".into(),
        "firefox" => "Firefox".into(),
        "brave" => "Brave".into(),
        "opera" => "Opera".into(),
        "vscode" => "VS Code".into(),
        "chatgpt" => "ChatGPT".into(),
        "claude" => "Claude".into(),
        "spotify" => "Spotify".into(),
        "slack" => "Slack".into(),
        "signal" => "Signal".into(),
        "thunderbird" => "Thunderbird".into(),
        "notion" => "Notion".into(),
        "obsidian" => "Obsidian".into(),
        "zoom" => "Zoom".into(),
        "steam" => "Steam".into(),
        "onedrive" => "OneDrive".into(),
        "powershell" => "PowerShell".into(),
        "terminal" => "Windows Terminal".into(),
        "camera" => "Camera".into(),
        _ => {
            let trimmed = fallback.trim();
            if !trimmed.is_empty() {
                trimmed.to_string()
            } else {
                media::pretty_app_name(key)
            }
        }
    }
}

pub fn is_important_key(key: &str, important_apps: &[String]) -> bool {
    if key.is_empty() {
        return false;
    }
    important_apps.iter().any(|k| k == key)
}

fn running_key_sets() -> (HashSet<String>, HashMap<String, (String, String, bool)>) {
    let mut keys: HashSet<String> = HashSet::new();
    // key -> (display_name, exe, has_window)
    let mut map: HashMap<String, (String, String, bool)> = HashMap::new();

    for (exe, title) in win::visible_window_apps() {
        let exe_low = exe.to_ascii_lowercase();
        if exe_low == "vizels" {
            continue;
        }
        // UWP apps wrapped in ApplicationFrameHost expose their real app name via window title.
        let (k, raw_name) = if exe_low == "applicationframehost" {
            let k = app_key(&title);
            (k, title.clone())
        } else {
            if NOISE_PROCESSES.contains(&exe_low.as_str()) {
                continue;
            }
            let k = app_key(&exe);
            (k, exe.clone())
        };
        if k.is_empty() || k == "vizels" {
            continue;
        }
        keys.insert(k.clone());
        let label = pretty_label(&k, &raw_name);
        map.entry(k).or_insert((label, exe, true));
    }

    for exe in win::running_process_names() {
        let low = exe.to_ascii_lowercase();
        if NOISE_PROCESSES.contains(&low.as_str()) {
            continue;
        }
        let k = app_key(&exe);
        if k.is_empty() || k == "vizels" {
            continue;
        }
        keys.insert(k.clone());
        let label = pretty_label(&k, &exe);
        map.entry(k).or_insert((label, exe, false));
    }
    (keys, map)
}

/// Snapshot sent to the UI (`sysnotif_get` and `sysnotif:data`).
pub fn snapshot(app: &AppHandle) -> SysNotifSnapshot {
    let st = app.state::<AppState>();
    let settings = st.settings();
    let Ok(sn) = st.sysnotif.lock() else {
        return SysNotifSnapshot {
            access: "error".into(),
            items: Vec::new(),
            error: Some("state".into()),
        };
    };
    let items: Vec<SysNotifItem> = sn
        .items
        .iter()
        .cloned()
        .map(|mut it| {
            it.important = is_important_key(&it.app_key, &settings.sys_notif_apps);
            it
        })
        .collect();
    SysNotifSnapshot {
        access: sn.access.clone(),
        items,
        error: sn.error.clone(),
    }
}

pub fn emit_snapshot(app: &AppHandle) {
    let snap = snapshot(app);
    let _ = app.emit("sysnotif:data", &snap);
}

/// Live Task Manager apps + apps seen in notifications + pinned important apps.
pub fn running_apps(app: &AppHandle, include_background: bool) -> Vec<RunningApp> {
    let st = app.state::<AppState>();
    let important_list = st.settings().sys_notif_apps;
    let (running_keys, proc_map) = running_key_sets();

    let (counts, icons, known_names): (
        HashMap<String, usize>,
        HashMap<String, String>,
        HashMap<String, String>,
    ) = match st.sysnotif.lock() {
        Ok(sn) => {
            let mut c: HashMap<String, usize> = HashMap::new();
            let mut ic: HashMap<String, String> = HashMap::new();
            for it in &sn.items {
                if !it.app_key.is_empty() {
                    *c.entry(it.app_key.clone()).or_insert(0) += 1;
                    if let Some(ref logo) = it.icon {
                        ic.entry(it.app_key.clone()).or_insert_with(|| logo.clone());
                    }
                }
            }
            (c, ic, sn.names.clone())
        }
        Err(_) => (HashMap::new(), HashMap::new(), HashMap::new()),
    };

    let mut all_keys: HashSet<String> = HashSet::new();
    for (k, (_, _, has_win)) in &proc_map {
        if *has_win || include_background || TRAY_APPS.contains(&k.as_str()) {
            all_keys.insert(k.clone());
        }
    }
    for k in counts.keys() {
        all_keys.insert(k.clone());
    }
    for k in &important_list {
        if !k.is_empty() && k != "vizels" {
            all_keys.insert(k.clone());
        }
    }

    let mut out: Vec<RunningApp> = all_keys
        .into_iter()
        .map(|k| {
            let running = running_keys.contains(&k);
            let (proc_name, exe, has_window) = proc_map
                .get(&k)
                .cloned()
                .unwrap_or_else(|| (String::new(), String::new(), false));
            let fallback = known_names
                .get(&k)
                .cloned()
                .filter(|s| !s.is_empty())
                .unwrap_or(proc_name);
            let name = pretty_label(&k, &fallback);
            RunningApp {
                important: is_important_key(&k, &important_list),
                notif_count: counts.get(&k).copied().unwrap_or(0),
                icon: icons.get(&k).cloned(),
                key: k,
                name,
                exe,
                has_window,
                running,
            }
        })
        .collect();

    out.sort_by(|a, b| {
        b.important
            .cmp(&a.important)
            .then_with(|| b.has_window.cmp(&a.has_window))
            .then_with(|| b.running.cmp(&a.running))
            .then_with(|| b.notif_count.cmp(&a.notif_count))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out
}

/// Focuses the running app window that matches a notification's `app_key` or `app_name`.
pub fn focus_app(key: &str, name: &str) -> bool {
    let target_key = if key.is_empty() {
        app_key(name)
    } else {
        key.to_ascii_lowercase()
    };
    let name_low = name.trim().to_ascii_lowercase();
    win::focus_window(|exe, title| {
        let ek = app_key(exe);
        if !target_key.is_empty() && ek == target_key {
            return true;
        }
        let tl = title.to_ascii_lowercase();
        if exe.eq_ignore_ascii_case("ApplicationFrameHost") && !target_key.is_empty() {
            if app_key(title) == target_key {
                return true;
            }
        }
        !name_low.is_empty() && name_low.len() >= 3 && tl.contains(&name_low)
    })
}

pub fn spawn(app: AppHandle) {
    #[cfg(windows)]
    {
        let _ = std::thread::Builder::new()
            .name("vizels-sysnotif".into())
            .spawn(move || imp::run(app));
    }
    #[cfg(not(windows))]
    {
        if let Ok(mut sn) = app.state::<AppState>().sysnotif.lock() {
            sn.access = "unsupported".into();
        };
    }
}

pub fn request_access(app: &AppHandle) -> Result<SysNotifSnapshot, String> {
    #[cfg(windows)]
    {
        imp::request_access(app)?;
        Ok(snapshot(app))
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        Err("unsupported".into())
    }
}

pub fn dismiss(app: &AppHandle, id: u32) -> Result<(), String> {
    #[cfg(windows)]
    imp::remove_one(id);
    let st = app.state::<AppState>();
    if let Ok(mut sn) = st.sysnotif.lock() {
        sn.items.retain(|it| it.id != id);
    };
    st.bus.remove(&format!("sysnotif:{id}"));
    emit_snapshot(app);
    Ok(())
}

pub fn clear_all(app: &AppHandle) -> Result<(), String> {
    let st = app.state::<AppState>();
    let ids: Vec<u32> = st
        .sysnotif
        .lock()
        .map(|sn| sn.items.iter().map(|it| it.id).collect())
        .unwrap_or_default();
    #[cfg(windows)]
    for id in &ids {
        imp::remove_one(*id);
    }
    if let Ok(mut sn) = st.sysnotif.lock() {
        sn.items.clear();
    };
    st.bus.remove_prefix("sysnotif:");
    emit_snapshot(app);
    Ok(())
}

pub fn refresh_now(app: &AppHandle) {
    #[cfg(windows)]
    {
        let _ = app;
        wake();
    }
    #[cfg(not(windows))]
    {
        emit_snapshot(app);
    }
}

pub fn act(app: &AppHandle, id_str: &str, action: &str) -> Result<(), String> {
    let st = app.state::<AppState>();
    if action == "focus" {
        if let Some(a) = st.bus.get(id_str) {
            let key = a
                .data
                .get("appKey")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let name = a
                .data
                .get("appName")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            let _ = focus_app(key, name);
        }
    }
    st.bus.remove(id_str);
    Ok(())
}

/// Ensures our static cache stays cleanly bounded across long uptimes.
fn prune_logos(logos: &mut HashMap<String, Option<String>>) {
    if logos.len() > MAX_LOGO_CACHE {
        logos.clear();
    }
}

/// Re-computes `important` flag on cached items right after settings change.
pub fn retag(app: &AppHandle) {
    let st = app.state::<AppState>();
    let s = st.settings();
    if !s.sys_notif_enabled {
        st.bus.remove_prefix("sysnotif:");
    }
    if let Ok(mut sn) = st.sysnotif.lock() {
        for it in &mut sn.items {
            it.important = is_important_key(&it.app_key, &s.sys_notif_apps);
        }
    };
    emit_snapshot(app);
    wake();
}

/// Normalises text for case- and whitespace-insensitive UI Automation matching.
fn norm_match(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = true;
    for ch in s.chars() {
        if ch.is_whitespace() || ch == '\u{00A0}' {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            prev_space = false;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

fn is_shell_notif_host(exe: &str) -> bool {
    let low = exe.trim().to_ascii_lowercase();
    low == "shellexperiencehost" || low == "shellhost"
}

fn is_notif_center_window_name(name: &str) -> bool {
    let low = norm_match(name);
    [
        "notification center",
        "pusat pemberitahuan",
        "pusat notifikasi",
        "action center",
        "pusat tindakan",
        "benachrichtigungscenter",
        "centre de notifications",
        "centro de notificaciones",
    ]
    .iter()
    .any(|k| low.contains(k))
}

fn is_toast_window_name(name: &str) -> bool {
    let low = norm_match(name);
    [
        "new notification",
        "notifikasi baru",
        "pemberitahuan baru",
        "neue benachrichtigung",
        "nouvelle notification",
        "nueva notificación",
    ]
    .iter()
    .any(|k| low.contains(k))
}

/// Scores a button inside a toast card that already owns an inline-reply `Edit` box.
/// `2` = explicit Send/Kirim, `1` = Reply/Balas, `0` = not a send button.
fn send_button_score(name: &str, auto_id: &str) -> i32 {
    let n = norm_match(name);
    let a = auto_id.trim().to_ascii_lowercase();
    if n.is_empty() && a.is_empty() {
        return 0;
    }
    const REJECT: &[&str] = &[
        "dismiss",
        "close",
        "tutup",
        "hapus",
        "clear",
        "delete",
        "mark as read",
        "tandai",
        "mute",
        "bisu",
        "settings",
        "pengaturan",
        "more options",
        "opsi lainnya",
        "expand",
        "collapse",
        "call",
        "panggil",
        "video",
        "snooze",
        "tunda",
        "like",
        "suka",
    ];
    if REJECT.iter().any(|bad| n.contains(bad)) {
        return 0;
    }
    if matches!(
        n.as_str(),
        "send" | "kirim" | "send reply" | "kirim balasan" | "send message" | "kirim pesan"
    ) {
        return 2;
    }
    if n.split(|c: char| !c.is_alphanumeric())
        .any(|w| w == "send" || w == "kirim")
    {
        return 2;
    }
    if a.contains("send") {
        return 2;
    }
    if matches!(n.as_str(), "reply" | "balas" | "quick reply" | "balas cepat") {
        return 1;
    }
    0
}

/// True when the notification card's visible labels unambiguously match `sender`.
fn matches_sender_card(card_texts: &[String], sender: &str) -> (bool, bool) {
    let s = norm_match(sender);
    if s.is_empty() {
        return (false, false);
    }
    let short = s.chars().count() < 3;
    let mut matched = false;
    let mut exact = false;
    for raw in card_texts {
        let tn = norm_match(raw);
        if tn.is_empty() {
            continue;
        }
        if tn == s {
            return (true, true);
        }
        if short {
            let boundary = tn.starts_with(&format!("{s},"))
                || tn.starts_with(&format!("{s}:"))
                || tn.starts_with(&format!("{s} ·"))
                || tn.starts_with(&format!("{s} -"))
                || tn.contains(&format!(", {s},"))
                || tn.contains(&format!(", {s}:"))
                || tn.ends_with(&format!(", {s}"));
            if boundary {
                matched = true;
            }
        } else if tn.contains(&s) {
            matched = true;
            if tn.starts_with(&format!("{s},")) || tn.starts_with(&format!("{s}:")) {
                exact = true;
            }
        }
    }
    (matched, exact)
}

/// True for a Windows 11 notification card's chevron button (`17:40 ⌄`) that reveals
/// inline actions (reply box, Mark as read) without activating/opening the app itself.
fn is_expand_button(name: &str, auto_id: &str) -> bool {
    let n = norm_match(name);
    let a = auto_id.trim().to_ascii_lowercase();
    const REJECT: &[&str] = &[
        "collapse",
        "ciutkan",
        "ringkas",
        "dismiss",
        "close",
        "tutup",
        "clear",
        "hapus",
        "delete",
        "settings",
        "pengaturan",
        "more options",
        "opsi lainnya",
        "manage",
        "kelola",
        "mark as read",
        "tandai",
        "mute",
        "bisu",
        "send",
        "kirim",
        "call",
        "panggil",
    ];
    if REJECT.iter().any(|bad| n.contains(bad)) {
        return false;
    }
    if [
        "expand",
        "perluas",
        "show more",
        "tampilkan lebih",
        "see more",
        "lihat selengkapnya",
        "erweitern",
        "développer",
        "expandir",
    ]
    .iter()
    .any(|ok| n.contains(ok))
    {
        return true;
    }
    a.contains("expand")
}

/// True for Windows 11's stacked-notifications pill button (e.g. `+1 notifications`, `+3 pemberitahuan`).
fn is_stack_expand_button(name: &str, auto_id: &str) -> bool {
    let n = norm_match(name);
    let a = auto_id.trim().to_ascii_lowercase();
    if n.contains("clear") || n.contains("hapus") || n.contains("dismiss") || n.contains("close") {
        return false;
    }
    if let Some(rest) = n.strip_prefix('+') {
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            return true;
        }
    }
    a.contains("seeall") || a.contains("stackexpand") || a.contains("groupexpand")
}

/// Guards against sending a reply inside a different messaging app's group card.
fn other_app_group(group_label: &str, target_key: &str) -> bool {
    let g = norm_match(group_label);
    if g.is_empty() || target_key.is_empty() {
        return false;
    }
    if target_key == "whatsapp" {
        if g.contains("whatsapp") {
            return false;
        }
        const OTHERS: &[&str] = &[
            "telegram",
            "discord",
            "slack",
            "microsoft teams",
            "outlook",
            "instagram",
            "messenger",
            "signal",
            "google chrome",
            "microsoft edge",
            "firefox",
            "gmail",
            "phone link",
        ];
        return OTHERS.iter().any(|o| g.contains(o));
    }
    false
}

/// Attempts an inline reply on a live Windows toast or Notification Center card via
/// Microsoft UI Automation (`IUIAutomation`). Never reports fake success: when no
/// inline-reply control is available (or matching is ambiguous), copies `text` to the
/// Windows clipboard so the user can paste right into WhatsApp.
pub fn reply_notification(
    app: &AppHandle,
    notif_id: u32,
    app_key_raw: &str,
    sender: &str,
    body: &str,
    text: &str,
) -> Result<ReplyResult, String> {
    let clean_text: String = text.trim().chars().take(2000).collect();
    if clean_text.is_empty() {
        return Err("empty_reply".into());
    }
    let key = app_key_raw.trim().to_ascii_lowercase();
    if key != "whatsapp" {
        return Err("unsupported_app".into());
    }
    #[cfg(windows)]
    {
        Ok(imp::reply_notification(app, notif_id, &key, sender.trim(), body.trim(), &clean_text))
    }
    #[cfg(not(windows))]
    {
        let _ = (app, notif_id, sender, body);
        Ok(ReplyResult {
            ok: false,
            method: "fallback".into(),
            copied: false,
            reason: Some("unsupported".into()),
        })
    }
}

#[cfg(windows)]
mod imp {
    use std::collections::HashSet;
    use std::time::{Duration, Instant};

    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;
    use serde_json::json;
    use tauri::{AppHandle, Manager};
    use windows::core::Interface;
    use windows::Foundation::Size;
    use windows::Storage::Streams::DataReader;
    use windows::UI::Notifications::Management::{
        UserNotificationListener, UserNotificationListenerAccessStatus as AccessStatus,
    };
    use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};
    use windows_future::IAsyncOperation;

    use super::*;
    use crate::activity::Activity;

    fn status_str(s: AccessStatus) -> &'static str {
        if s == AccessStatus::Allowed {
            "allowed"
        } else if s == AccessStatus::Denied {
            "denied"
        } else {
            "unspecified"
        }
    }

    pub fn request_access(app: &AppHandle) -> Result<(), String> {
        let listener = UserNotificationListener::Current().map_err(|e| e.to_string())?;
        let st_code = listener
            .RequestAccessAsync()
            .map_err(|e| e.to_string())?
            .join()
            .map_err(|e| e.to_string())?;
        let label = status_str(st_code);
        if let Ok(mut sn) = app.state::<AppState>().sysnotif.lock() {
            sn.access = label.to_string();
            sn.error = None;
        };
        if label == "allowed" {
            let _ = poll_once(app, &listener);
        } else {
            emit_snapshot(app);
        }
        Ok(())
    }

    pub fn remove_one(id: u32) {
        if let Ok(listener) = UserNotificationListener::Current() {
            let _ = listener.RemoveNotification(id);
        }
    }

    fn read_logo(notif: &UserNotification) -> Option<String> {
        let info = notif.AppInfo().ok()?;
        let disp = info.DisplayInfo().ok()?;
        let logo = disp
            .GetLogo(Size {
                Width: 32.0,
                Height: 32.0,
            })
            .ok()?;
        let stream = logo.OpenReadAsync().ok()?.join().ok()?;
        let size = stream.Size().ok()?;
        if size == 0 || size > MAX_LOGO_BYTES {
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
        Some(format!("data:{content_type};base64,{}", STANDARD.encode(&buf)))
    }

    fn extract_texts(notif: &UserNotification) -> (String, String) {
        let Ok(inner) = notif.Notification() else {
            return (String::new(), String::new());
        };
        let Ok(visual) = inner.Visual() else {
            return (String::new(), String::new());
        };
        let Ok(generic) = KnownNotificationBindings::ToastGeneric() else {
            return (String::new(), String::new());
        };
        let Ok(binding) = visual.GetBinding(&generic) else {
            return (String::new(), String::new());
        };
        let Ok(elems) = binding.GetTextElements() else {
            return (String::new(), String::new());
        };
        let mut lines: Vec<String> = Vec::new();
        for i in 0..elems.Size().unwrap_or(0) {
            if let Ok(el) = elems.GetAt(i) {
                if let Ok(txt) = el.Text() {
                    let s = txt.to_string_lossy().trim().to_string();
                    if !s.is_empty() {
                        lines.push(s);
                    }
                }
            }
        }
        if lines.is_empty() {
            return (String::new(), String::new());
        }
        let title: String = lines.remove(0).chars().take(160).collect();
        let body: String = lines.join(" · ").chars().take(400).collect();
        (title, body)
    }

    fn poll_once(app: &AppHandle, listener: &UserNotificationListener) -> Result<(), String> {
        let st = app.state::<AppState>();
        let settings = st.settings();
        if !settings.sys_notif_enabled {
            return Ok(());
        }
        let access = status_str(listener.GetAccessStatus().map_err(|e| e.to_string())?);
        if access != "allowed" {
            let changed = st
                .sysnotif
                .lock()
                .map(|mut sn| {
                    let diff = sn.access != access || !sn.items.is_empty();
                    sn.access = access.to_string();
                    sn.items.clear();
                    sn.error = None;
                    diff
                })
                .unwrap_or(false);
            if changed {
                emit_snapshot(app);
            }
            return Ok(());
        }

        let view = listener
            .GetNotificationsAsync(NotificationKinds::Toast)
            .map_err(|e| e.to_string())?
            .join()
            .map_err(|e| e.to_string())?;

        // Snapshot running app keys once per poll (cheap Win32 handle scan).
        let (running_keys, _) = running_key_sets();
        let mut items: Vec<SysNotifItem> = Vec::new();
        let mut logo_misses: Vec<(String, Option<String>)> = Vec::new();
        let cached_logos: HashMap<String, Option<String>> = st
            .sysnotif
            .lock()
            .map(|sn| sn.logos.clone())
            .unwrap_or_default();

        let count = view.Size().unwrap_or(0);
        for i in 0..count {
            let Ok(un) = view.GetAt(i) else { continue };
            let id = un.Id().unwrap_or(0);
            if id == 0 {
                continue;
            }
            let (app_id, disp_name) = match un.AppInfo() {
                Ok(info) => {
                    let aumid = info
                        .AppUserModelId()
                        .map(|h| h.to_string_lossy())
                        .unwrap_or_default();
                    let name = info
                        .DisplayInfo()
                        .and_then(|d| d.DisplayName())
                        .map(|h| h.to_string_lossy())
                        .unwrap_or_default();
                    (aumid, name)
                }
                Err(_) => (String::new(), String::new()),
            };
            // Never mirror Vizels' own toast notifications back into the notch.
            if app_id.eq_ignore_ascii_case("com.yogidharma.vizels")
                || disp_name.eq_ignore_ascii_case("vizels")
            {
                continue;
            }
            let (title, body) = extract_texts(&un);
            if title.is_empty() && body.is_empty() {
                continue;
            }
            let raw_key_src = if !disp_name.is_empty() {
                disp_name.as_str()
            } else {
                app_id.as_str()
            };
            let key = app_key(raw_key_src);
            if key == "vizels" {
                continue;
            }
            let app_name = if !disp_name.trim().is_empty() {
                disp_name.trim().to_string()
            } else if !app_id.is_empty() {
                pretty_label(&key, &media::pretty_app_name(&app_id))
            } else {
                "Windows".to_string()
            };
            let created_at = un
                .CreationTime()
                .map(|dt| filetime_to_unix_ms(dt.UniversalTime))
                .unwrap_or(0);

            let icon = if !app_id.is_empty() {
                if let Some(found) = cached_logos.get(&app_id) {
                    found.clone()
                } else if let Some((_, found)) = logo_misses.iter().find(|(k, _)| k == &app_id) {
                    found.clone()
                } else {
                    let loaded = read_logo(&un);
                    logo_misses.push((app_id.clone(), loaded.clone()));
                    loaded
                }
            } else {
                None
            };

            let important = is_important_key(&key, &settings.sys_notif_apps);
            let running = !key.is_empty() && running_keys.contains(&key);
            items.push(SysNotifItem {
                id,
                app_key: key,
                app_id,
                app_name,
                title,
                body,
                created_at,
                icon,
                important,
                running,
            });
        }

        items.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| b.id.cmp(&a.id)));
        items.truncate(MAX_ITEMS);

        let now = util::now_ms();
        let mut to_popup: Vec<SysNotifItem> = Vec::new();
        let changed = {
            let Ok(mut sn) = st.sysnotif.lock() else {
                return Ok(());
            };
            if !logo_misses.is_empty() {
                prune_logos(&mut sn.logos);
                for (aid, logo) in logo_misses {
                    sn.logos.insert(aid, logo);
                }
            }
            for it in &items {
                if !it.app_key.is_empty() && !it.app_name.is_empty() {
                    sn.names
                        .entry(it.app_key.clone())
                        .or_insert_with(|| it.app_name.clone());
                }
            }
            if !sn.seeded {
                sn.seeded = true;
                for it in &items {
                    sn.seen_ids.insert(it.id);
                }
            } else {
                for it in &items {
                    if sn.seen_ids.insert(it.id) {
                        let fresh = it.created_at == 0 || now - it.created_at <= POPUP_FRESH_MS;
                        if fresh
                            && settings.sys_notif_popup
                            && (settings.sys_notif_all_popup || it.important)
                        {
                            to_popup.push(it.clone());
                        }
                    }
                }
                if sn.seen_ids.len() > 2000 {
                    let keep: HashSet<u32> = items.iter().map(|i| i.id).collect();
                    sn.seen_ids = keep;
                }
            }
            let diff = sn.access != access || sn.error.is_some() || sn.items != items;
            sn.access = access.to_string();
            sn.error = None;
            sn.items = items;
            diff
        };

        if changed {
            emit_snapshot(app);
        }

        // Oldest new item first so the newest wins / sits at the end cleanly.
        for it in to_popup.into_iter().rev().take(3) {
            let act_id = format!("sysnotif:{}", it.id);
            let headline = if it.title.is_empty() {
                it.app_name.clone()
            } else {
                it.title.clone()
            };
            let mut a = Activity::new(&act_id, "sysnotif", "toast", &headline);
            a.priority = 75;
            a.slot = "none".into();
            a.popup = true;
            a.popup_key = it.id.to_string();
            a.starts_at = if it.created_at > 0 {
                Some(it.created_at)
            } else {
                Some(now)
            };
            a.subtitle = if it.body.is_empty() {
                None
            } else {
                Some(it.body.clone())
            };
            a.expires_at = Some(now + 12_000);
            a.artwork = it.icon.clone();
            a.actions = vec!["focus".into(), "dismiss".into()];
            a.data = json!({
                "notifId": it.id,
                "appKey": it.app_key,
                "appId": it.app_id,
                "appName": it.app_name,
                "body": it.body,
                "important": it.important,
                "running": it.running,
            });
            st.bus.upsert(a);
        }

        Ok(())
    }

    pub fn run(app: AppHandle) {
        std::thread::sleep(Duration::from_secs(2));
        let listener = match UserNotificationListener::Current() {
            Ok(l) => l,
            Err(e) => {
                if let Ok(mut sn) = app.state::<AppState>().sysnotif.lock() {
                    sn.access = "error".into();
                    sn.error = Some(e.to_string());
                };
                emit_snapshot(&app);
                return;
            }
        };
        let mut last_err = Instant::now() - Duration::from_secs(60);
        loop {
            if let Err(e) = poll_once(&app, &listener) {
                if last_err.elapsed() > Duration::from_secs(30) {
                    eprintln!("[sysnotif] {e}");
                    last_err = Instant::now();
                }
                if let Ok(mut sn) = app.state::<AppState>().sysnotif.lock() {
                    sn.error = Some(e);
                };
            }
            // Wait ~2 s between polls, waking promptly on manual refresh / settings change.
            for _ in 0..20 {
                if WAKE_FLAG.swap(false, Ordering::AcqRel) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }

    // --------------------------------------------------- UI Automation inline reply

    struct ComGuard(bool);
    impl ComGuard {
        fn init() -> Self {
            use windows::Win32::Foundation::{S_FALSE, S_OK};
            use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
            let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            Self(hr == S_OK || hr == S_FALSE)
        }
    }
    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe { windows::Win32::System::Com::CoUninitialize() };
            }
        }
    }

    enum WindowTry {
        Sent,
        NoInlineReply,
        Ambiguous,
        Failed(&'static str),
    }

    struct ShellWin {
        el: windows::Win32::UI::Accessibility::IUIAutomationElement,
        is_center: bool,
        is_toast: bool,
        hwnd_key: isize,
        exe: String,
        name: String,
    }

    fn fallback_reply(text: &str, reason: &str) -> ReplyResult {
        let copied = win::clipboard_set_text(text).is_ok();
        ReplyResult {
            ok: false,
            method: "fallback".into(),
            copied,
            reason: Some(reason.to_string()),
        }
    }

    fn elem_name(el: &windows::Win32::UI::Accessibility::IUIAutomationElement) -> String {
        unsafe { el.CurrentName() }
            .map(|b| b.to_string())
            .unwrap_or_default()
    }

    fn elem_auto_id(el: &windows::Win32::UI::Accessibility::IUIAutomationElement) -> String {
        unsafe { el.CurrentAutomationId() }
            .map(|b| b.to_string())
            .unwrap_or_default()
    }

    fn elem_rect_visible(el: &windows::Win32::UI::Accessibility::IUIAutomationElement) -> bool {
        if unsafe { el.CurrentIsOffscreen() }
            .map(|b| b.as_bool())
            .unwrap_or(false)
        {
            return false;
        }
        match unsafe { el.CurrentBoundingRectangle() } {
            Ok(r) => (r.right - r.left) > 40 && (r.bottom - r.top) > 30,
            Err(_) => false,
        }
    }

    fn shell_notif_windows(
        walker: &windows::Win32::UI::Accessibility::IUIAutomationTreeWalker,
        root: &windows::Win32::UI::Accessibility::IUIAutomationElement,
    ) -> Vec<ShellWin> {
        let mut out = Vec::new();
        let mut cur = unsafe { walker.GetFirstChildElement(root) }.ok();
        let mut steps = 0usize;
        while let Some(el) = cur {
            steps += 1;
            if steps > 160 {
                break;
            }
            let next = unsafe { walker.GetNextSiblingElement(&el) }.ok();
            let pid = unsafe { el.CurrentProcessId() }.unwrap_or(0);
            if pid > 0 {
                let exe = win::process_name(pid as u32).unwrap_or_default();
                let name = elem_name(&el);
                let is_center = is_notif_center_window_name(&name);
                let is_toast = is_toast_window_name(&name);
                if is_shell_notif_host(&exe) || is_center || is_toast {
                    let hwnd_key = unsafe { el.CurrentNativeWindowHandle() }
                        .map(|h| h.0 as isize)
                        .unwrap_or(0);
                    let visible = win::is_window_visible_hwnd(hwnd_key)
                        && !win::is_window_cloaked(hwnd_key)
                        && elem_rect_visible(&el);
                    if visible {
                        out.push(ShellWin {
                            el,
                            is_center,
                            is_toast,
                            hwnd_key,
                            exe,
                            name,
                        });
                    }
                }
            }
            cur = next;
        }
        out
    }

    fn count_edits(
        el: &windows::Win32::UI::Accessibility::IUIAutomationElement,
        edit_cond: &windows::Win32::UI::Accessibility::IUIAutomationCondition,
    ) -> i32 {
        use windows::Win32::UI::Accessibility::TreeScope_Subtree;
        unsafe { el.FindAll(TreeScope_Subtree, edit_cond) }
            .and_then(|arr| unsafe { arr.Length() })
            .unwrap_or(0)
    }

    fn card_group_labels(
        walker: &windows::Win32::UI::Accessibility::IUIAutomationTreeWalker,
        el: &windows::Win32::UI::Accessibility::IUIAutomationElement,
    ) -> String {
        use windows::Win32::UI::Accessibility::{
            UIA_GroupControlTypeId, UIA_ListControlTypeId, UIA_WindowControlTypeId,
        };
        let mut group_labels = String::new();
        let mut gcur = el.clone();
        for _ in 0..4 {
            let Ok(parent) = (unsafe { walker.GetParentElement(&gcur) }) else {
                break;
            };
            let ct = unsafe { parent.CurrentControlType() }.unwrap_or_default();
            if ct == UIA_WindowControlTypeId {
                break;
            }
            if ct == UIA_GroupControlTypeId || ct == UIA_ListControlTypeId {
                let gn = elem_name(&parent);
                if !gn.is_empty() {
                    group_labels.push(' ');
                    group_labels.push_str(&gn);
                }
            }
            gcur = parent;
        }
        group_labels
    }

    fn collect_card_texts(
        card: &windows::Win32::UI::Accessibility::IUIAutomationElement,
        text_cond: &windows::Win32::UI::Accessibility::IUIAutomationCondition,
    ) -> (Vec<String>, String) {
        use windows::Win32::UI::Accessibility::TreeScope_Subtree;
        let mut texts: Vec<String> = Vec::new();
        let card_name = elem_name(card);
        if !card_name.is_empty() {
            texts.push(card_name);
        }
        let mut primary_title = String::new();
        if let Ok(tarr) = unsafe { card.FindAll(TreeScope_Subtree, text_cond) } {
            let tlen = unsafe { tarr.Length() }.unwrap_or(0);
            for ti in 0..tlen.min(30) {
                if let Ok(tel) = unsafe { tarr.GetElement(ti) } {
                    let tn = elem_name(&tel);
                    if !tn.is_empty() {
                        if primary_title.is_empty() {
                            primary_title = norm_match(&tn);
                        }
                        texts.push(tn);
                    }
                }
            }
        }
        (texts, primary_title)
    }

    fn activate_expand(el: &windows::Win32::UI::Accessibility::IUIAutomationElement) -> bool {
        use windows::Win32::UI::Accessibility::{
            ExpandCollapseState_Collapsed, ExpandCollapseState_Expanded,
            IUIAutomationExpandCollapsePattern, IUIAutomationInvokePattern,
            IUIAutomationTogglePattern, ToggleState_Off, UIA_ExpandCollapsePatternId,
            UIA_InvokePatternId, UIA_TogglePatternId,
        };
        if let Ok(ec) = unsafe {
            el.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(
                UIA_ExpandCollapsePatternId,
            )
        } {
            if let Ok(st) = unsafe { ec.CurrentExpandCollapseState() } {
                if st == ExpandCollapseState_Expanded {
                    return false;
                }
                if st == ExpandCollapseState_Collapsed && unsafe { ec.Expand() }.is_ok() {
                    return true;
                }
            }
        }
        if let Ok(tp) =
            unsafe { el.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) }
        {
            if unsafe { tp.CurrentToggleState() }.ok() == Some(ToggleState_Off)
                && unsafe { tp.Toggle() }.is_ok()
            {
                return true;
            }
            return false;
        }
        if let Ok(ip) =
            unsafe { el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) }
        {
            return unsafe { ip.Invoke() }.is_ok();
        }
        false
    }

    fn find_sender_card(
        uia: &windows::Win32::UI::Accessibility::IUIAutomation,
        walker: &windows::Win32::UI::Accessibility::IUIAutomationTreeWalker,
        sw: &ShellWin,
        target_key: &str,
        sender: &str,
        body: &str,
    ) -> Option<windows::Win32::UI::Accessibility::IUIAutomationElement> {
        use windows::Win32::System::Variant::VARIANT;
        use windows::Win32::UI::Accessibility::{
            TreeScope_Subtree, UIA_ControlTypePropertyId, UIA_GroupControlTypeId,
            UIA_ListItemControlTypeId, UIA_TextControlTypeId,
        };
        let text_cond = unsafe {
            uia.CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_TextControlTypeId.0),
            )
        }
        .ok()?;
        let body_snip: String = norm_match(body).chars().take(32).collect();

        // Try ListItem cards first (standard Win11 Notification Center), then Group fallback.
        for ct in [UIA_ListItemControlTypeId, UIA_GroupControlTypeId] {
            let Ok(item_cond) = (unsafe {
                uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(ct.0))
            }) else {
                continue;
            };
            let Ok(items) = (unsafe { sw.el.FindAll(TreeScope_Subtree, &item_cond) }) else {
                continue;
            };
            let len = unsafe { items.Length() }.unwrap_or(0);
            let mut best: Option<(windows::Win32::UI::Accessibility::IUIAutomationElement, i32)> =
                None;
            for i in 0..len.min(60) {
                let Ok(it) = (unsafe { items.GetElement(i) }) else {
                    continue;
                };
                let group_labels = card_group_labels(walker, &it);
                if other_app_group(&group_labels, target_key) {
                    continue;
                }
                let (texts, _) = collect_card_texts(&it, &text_cond);
                let (matched, exact) = matches_sender_card(&texts, sender);
                if !matched {
                    continue;
                }
                let all_low = norm_match(&format!("{} {}", group_labels, texts.join(" ")));
                let mut score = 1;
                if target_key == "whatsapp" && all_low.contains("whatsapp") {
                    score += 10;
                }
                if exact {
                    score += 5;
                }
                if body_snip.len() >= 4 && all_low.contains(&body_snip) {
                    score += 4;
                }
                if score > best.as_ref().map(|(_, s)| *s).unwrap_or(0) {
                    best = Some((it, score));
                }
            }
            if let Some((el, _)) = best {
                return Some(el);
            }
        }
        None
    }

    fn try_expand_whatsapp_stack(
        uia: &windows::Win32::UI::Accessibility::IUIAutomation,
        walker: &windows::Win32::UI::Accessibility::IUIAutomationTreeWalker,
        sw: &ShellWin,
        target_key: &str,
    ) -> bool {
        use windows::Win32::System::Variant::VARIANT;
        use windows::Win32::UI::Accessibility::{
            IUIAutomationInvokePattern, TreeScope_Subtree, UIA_ButtonControlTypeId,
            UIA_ControlTypePropertyId, UIA_InvokePatternId,
        };
        let Ok(btn_cond) = (unsafe {
            uia.CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_ButtonControlTypeId.0),
            )
        }) else {
            return false;
        };
        let Ok(btns) = (unsafe { sw.el.FindAll(TreeScope_Subtree, &btn_cond) }) else {
            return false;
        };
        let len = unsafe { btns.Length() }.unwrap_or(0);
        for i in 0..len.min(80) {
            let Ok(b) = (unsafe { btns.GetElement(i) }) else {
                continue;
            };
            let name = elem_name(&b);
            let aid = elem_auto_id(&b);
            if !is_stack_expand_button(&name, &aid) {
                continue;
            }
            let gl = card_group_labels(walker, &b);
            if other_app_group(&gl, target_key) {
                continue;
            }
            if let Ok(ip) =
                unsafe { b.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) }
            {
                if unsafe { ip.Invoke() }.is_ok() {
                    eprintln!("[sysnotif-reply] expanded stack button name='{name}' aid='{aid}'");
                    return true;
                }
            }
        }
        false
    }

    fn try_expand_card(
        uia: &windows::Win32::UI::Accessibility::IUIAutomation,
        card: &windows::Win32::UI::Accessibility::IUIAutomationElement,
    ) -> bool {
        use windows::Win32::System::Variant::VARIANT;
        use windows::Win32::UI::Accessibility::{
            ExpandCollapseState_Collapsed, IUIAutomationExpandCollapsePattern, TreeScope_Subtree,
            UIA_ButtonControlTypeId, UIA_ControlTypePropertyId, UIA_ExpandCollapsePatternId,
        };
        if let Ok(ec) = unsafe {
            card.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(
                UIA_ExpandCollapsePatternId,
            )
        } {
            if unsafe { ec.CurrentExpandCollapseState() }.ok()
                == Some(ExpandCollapseState_Collapsed)
                && unsafe { ec.Expand() }.is_ok()
            {
                eprintln!("[sysnotif-reply] expanded card via ExpandCollapsePattern");
                return true;
            }
        }
        let Ok(btn_cond) = (unsafe {
            uia.CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_ButtonControlTypeId.0),
            )
        }) else {
            return false;
        };
        let Ok(btns) = (unsafe { card.FindAll(TreeScope_Subtree, &btn_cond) }) else {
            return false;
        };
        let len = unsafe { btns.Length() }.unwrap_or(0);
        for i in 0..len.min(20) {
            let Ok(b) = (unsafe { btns.GetElement(i) }) else {
                continue;
            };
            let name = elem_name(&b);
            let aid = elem_auto_id(&b);
            if is_expand_button(&name, &aid) && activate_expand(&b) {
                eprintln!("[sysnotif-reply] expanded card chevron name='{name}' aid='{aid}'");
                return true;
            }
        }
        false
    }

    fn log_card_buttons(
        uia: &windows::Win32::UI::Accessibility::IUIAutomation,
        card: &windows::Win32::UI::Accessibility::IUIAutomationElement,
        tag: &str,
    ) {
        use windows::Win32::System::Variant::VARIANT;
        use windows::Win32::UI::Accessibility::{
            TreeScope_Subtree, UIA_ButtonControlTypeId, UIA_ControlTypePropertyId,
            UIA_EditControlTypeId,
        };
        let edits = unsafe {
            uia.CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_EditControlTypeId.0),
            )
            .ok()
            .and_then(|c| card.FindAll(TreeScope_Subtree, &c).ok())
            .and_then(|a| a.Length().ok())
            .unwrap_or(0)
        };
        let mut labels: Vec<String> = Vec::new();
        if let Ok(btn_cond) = unsafe {
            uia.CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_ButtonControlTypeId.0),
            )
        } {
            if let Ok(btns) = unsafe { card.FindAll(TreeScope_Subtree, &btn_cond) } {
                let len = unsafe { btns.Length() }.unwrap_or(0);
                for i in 0..len.min(16) {
                    if let Ok(b) = unsafe { btns.GetElement(i) } {
                        let nm: String = elem_name(&b).chars().take(36).collect();
                        let aid: String = elem_auto_id(&b).chars().take(32).collect();
                        let en = unsafe { b.CurrentIsEnabled() }
                            .map(|v| v.as_bool())
                            .unwrap_or(false);
                        labels.push(format!("'{nm}'(aid='{aid}',en={en})"));
                    }
                }
            }
        }
        eprintln!(
            "[sysnotif-reply] {tag}: card_edits={edits} buttons=[{}]",
            labels.join(", ")
        );
    }

    struct ExpandState {
        stack_expanded: bool,
        card_expanded: bool,
        logged_card: bool,
    }

    fn try_reply_in_window(
        uia: &windows::Win32::UI::Accessibility::IUIAutomation,
        walker: &windows::Win32::UI::Accessibility::IUIAutomationTreeWalker,
        sw: &ShellWin,
        target_key: &str,
        sender: &str,
        body: &str,
        text: &str,
        exp: &mut ExpandState,
    ) -> WindowTry {
        match try_reply_edits(uia, walker, sw, target_key, sender, body, text) {
            WindowTry::NoInlineReply => {}
            other => return other,
        }

        // Windows 11 Notification Center collapses inline-reply rows behind `17:40 ⌄`
        // (and stacks multiple notifications under `+N notifications`). Expand safely once.
        let mut card = find_sender_card(uia, walker, sw, target_key, sender, body);
        if card.is_none() && !exp.stack_expanded {
            if try_expand_whatsapp_stack(uia, walker, sw, target_key) {
                exp.stack_expanded = true;
                std::thread::sleep(Duration::from_millis(220));
                match try_reply_edits(uia, walker, sw, target_key, sender, body, text) {
                    WindowTry::NoInlineReply => {}
                    other => return other,
                }
                card = find_sender_card(uia, walker, sw, target_key, sender, body);
            }
        }

        if let Some(ref c) = card {
            if !exp.card_expanded {
                if try_expand_card(uia, c) {
                    exp.card_expanded = true;
                    std::thread::sleep(Duration::from_millis(240));
                    match try_reply_edits(uia, walker, sw, target_key, sender, body, text) {
                        WindowTry::NoInlineReply => {}
                        other => return other,
                    }
                    // Give WinUI one extra beat if the reply TextBox mounts asynchronously.
                    std::thread::sleep(Duration::from_millis(160));
                    match try_reply_edits(uia, walker, sw, target_key, sender, body, text) {
                        WindowTry::NoInlineReply => {}
                        other => return other,
                    }
                    if !exp.logged_card {
                        exp.logged_card = true;
                        // Re-query the card after expand in case WinUI replaced its UIA node.
                        let fresh =
                            find_sender_card(uia, walker, sw, target_key, sender, body);
                        log_card_buttons(uia, fresh.as_ref().unwrap_or(c), "after-expand");
                    }
                } else if !exp.logged_card {
                    exp.logged_card = true;
                    log_card_buttons(uia, c, "no-expand-btn");
                }
            }
        } else if !exp.logged_card {
            eprintln!("[sysnotif-reply] sender card not found in '{}' yet", sw.name);
        }

        WindowTry::NoInlineReply
    }

    fn try_reply_edits(
        uia: &windows::Win32::UI::Accessibility::IUIAutomation,
        walker: &windows::Win32::UI::Accessibility::IUIAutomationTreeWalker,
        sw: &ShellWin,
        target_key: &str,
        sender: &str,
        body: &str,
        text: &str,
    ) -> WindowTry {
        use windows::core::BSTR;
        use windows::Win32::System::Variant::VARIANT;
        use windows::Win32::UI::Accessibility::{
            IUIAutomationElement, IUIAutomationInvokePattern, IUIAutomationValuePattern,
            TreeScope_Subtree, UIA_ButtonControlTypeId, UIA_ControlTypePropertyId,
            UIA_EditControlTypeId, UIA_InvokePatternId, UIA_ListControlTypeId,
            UIA_ListItemControlTypeId, UIA_PaneControlTypeId, UIA_TextControlTypeId,
            UIA_ValuePatternId, UIA_WindowControlTypeId,
        };

        let Ok(edit_cond) =
            (unsafe { uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_EditControlTypeId.0)) })
        else {
            return WindowTry::Failed("uia_condition");
        };
        let Ok(edits) = (unsafe { sw.el.FindAll(TreeScope_Subtree, &edit_cond) }) else {
            return WindowTry::NoInlineReply;
        };
        let edit_len = unsafe { edits.Length() }.unwrap_or(0);
        if edit_len <= 0 {
            eprintln!(
                "[sysnotif-reply] win exe='{}' name='{}' center={} toast={} edits=0",
                sw.exe, sw.name, sw.is_center, sw.is_toast
            );
            return WindowTry::NoInlineReply;
        }
        eprintln!(
            "[sysnotif-reply] win exe='{}' name='{}' center={} toast={} edits={}",
            sw.exe, sw.name, sw.is_center, sw.is_toast, edit_len
        );

        let Ok(text_cond) =
            (unsafe { uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_TextControlTypeId.0)) })
        else {
            return WindowTry::Failed("uia_condition");
        };
        let Ok(btn_cond) =
            (unsafe { uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0)) })
        else {
            return WindowTry::Failed("uia_condition");
        };

        let body_snip: String = norm_match(body).chars().take(32).collect();

        struct Candidate {
            edit: IUIAutomationElement,
            send: IUIAutomationElement,
            score: i32,
            primary_title: String,
        }
        let mut cands: Vec<Candidate> = Vec::new();

        for i in 0..edit_len.min(32) {
            let Ok(edit) = (unsafe { edits.GetElement(i) }) else {
                continue;
            };
            let enabled = unsafe { edit.CurrentIsEnabled() }
                .map(|b| b.as_bool())
                .unwrap_or(false);
            let offscreen = unsafe { edit.CurrentIsOffscreen() }
                .map(|b| b.as_bool())
                .unwrap_or(false);
            if !enabled || offscreen {
                continue;
            }

            // Locate the enclosing notification card (never crossing into a multi-edit container).
            let card: IUIAutomationElement = if sw.is_toast && edit_len == 1 {
                sw.el.clone()
            } else {
                let mut best = edit.clone();
                let mut cur = edit.clone();
                for _ in 0..8 {
                    let Ok(parent) = (unsafe { walker.GetParentElement(&cur) }) else {
                        break;
                    };
                    let ct = unsafe { parent.CurrentControlType() }.unwrap_or_default();
                    if ct == UIA_WindowControlTypeId || ct == UIA_ListControlTypeId {
                        break;
                    }
                    if ct == UIA_PaneControlTypeId && count_edits(&parent, &edit_cond) > 1 {
                        break;
                    }
                    if count_edits(&parent, &edit_cond) > 1 {
                        break;
                    }
                    best = parent.clone();
                    if ct == UIA_ListItemControlTypeId {
                        break;
                    }
                    cur = parent;
                }
                best
            };

            // Peek at enclosing Group headers solely to detect app group identity.
            let group_labels = card_group_labels(walker, &card);
            if other_app_group(&group_labels, target_key) {
                continue;
            }

            // Gather visible text labels from this notification card only.
            let (texts, primary_title) = collect_card_texts(&card, &text_cond);
            let (matched, exact) = matches_sender_card(&texts, sender);
            if !matched {
                continue;
            }

            // Pick the strongest Send/Kirim button inside the same card.
            let mut best_btn: Option<(IUIAutomationElement, i32)> = None;
            if let Ok(barr) = unsafe { card.FindAll(TreeScope_Subtree, &btn_cond) } {
                let blen = unsafe { barr.Length() }.unwrap_or(0);
                for bi in 0..blen.min(20) {
                    if let Ok(bel) = unsafe { barr.GetElement(bi) } {
                        let sc = send_button_score(&elem_name(&bel), &elem_auto_id(&bel));
                        if sc > best_btn.as_ref().map(|(_, s)| *s).unwrap_or(0) {
                            best_btn = Some((bel, sc));
                        }
                    }
                }
            }
            let Some((send_btn, btn_score)) = best_btn else {
                eprintln!("[sysnotif-reply] matched sender but no Send button in card");
                continue;
            };

            let mut score = btn_score;
            let all_low = norm_match(&format!("{} {}", group_labels, texts.join(" ")));
            if target_key == "whatsapp" && all_low.contains("whatsapp") {
                score += 10;
            }
            if exact {
                score += 5;
            }
            if body_snip.len() >= 4 && all_low.contains(&body_snip) {
                score += 4;
            }
            cands.push(Candidate {
                edit,
                send: send_btn,
                score,
                primary_title,
            });
        }

        if cands.is_empty() {
            return WindowTry::NoInlineReply;
        }
        cands.sort_by(|a, b| b.score.cmp(&a.score));
        if cands.len() > 1
            && cands[0].score == cands[1].score
            && !cands[0].primary_title.is_empty()
            && !cands[1].primary_title.is_empty()
            && cands[0].primary_title != cands[1].primary_title
        {
            return WindowTry::Ambiguous;
        }

        let win_cand = cands.remove(0);
        let Ok(val_pat) = (unsafe {
            win_cand
                .edit
                .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
        }) else {
            return WindowTry::Failed("set_value_unsupported");
        };
        if unsafe { val_pat.SetValue(&BSTR::from(text)) }.is_err() {
            return WindowTry::Failed("set_value_failed");
        }
        // Let WinUI propagate TextChanged and enable the Send button.
        std::thread::sleep(Duration::from_millis(70));
        let mut send_enabled = unsafe { win_cand.send.CurrentIsEnabled() }
            .map(|b| b.as_bool())
            .unwrap_or(false);
        if !send_enabled {
            std::thread::sleep(Duration::from_millis(90));
            send_enabled = unsafe { win_cand.send.CurrentIsEnabled() }
                .map(|b| b.as_bool())
                .unwrap_or(false);
        }
        if !send_enabled {
            let _ = unsafe { val_pat.SetValue(&BSTR::from("")) };
            return WindowTry::Failed("send_disabled");
        }
        let Ok(inv_pat) = (unsafe {
            win_cand
                .send
                .GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
        }) else {
            let _ = unsafe { val_pat.SetValue(&BSTR::from("")) };
            return WindowTry::Failed("invoke_unsupported");
        };
        if unsafe { inv_pat.Invoke() }.is_err() {
            return WindowTry::Failed("invoke_failed");
        }
        std::thread::sleep(Duration::from_millis(120));
        WindowTry::Sent
    }

    pub fn reply_notification(
        app: &AppHandle,
        notif_id: u32,
        target_key: &str,
        sender: &str,
        body: &str,
        text: &str,
    ) -> ReplyResult {
        use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
        use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};

        if sender.is_empty() {
            return fallback_reply(text, "missing_sender");
        }
        let _com = ComGuard::init();
        let Ok(uia) = (unsafe { CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }) else {
            return fallback_reply(text, "uia_unavailable");
        };
        let Ok(root) = (unsafe { uia.GetRootElement() }) else {
            return fallback_reply(text, "uia_unavailable");
        };
        let Ok(walker) = (unsafe { uia.ControlViewWalker() }) else {
            return fallback_reply(text, "uia_unavailable");
        };

        // Attempt 1: active live toast banner (or already-open Notification Center) — zero flash.
        let initial = shell_notif_windows(&walker, &root);
        let initial_hwnds: HashSet<isize> = initial.iter().map(|w| w.hwnd_key).filter(|&h| h != 0).collect();
        let mut center_already_open = false;
        let mut last_reason = "no_inline_reply";
        let mut exp_init = ExpandState {
            stack_expanded: false,
            card_expanded: false,
            logged_card: false,
        };
        for sw in &initial {
            if sw.is_center {
                center_already_open = true;
            }
            match try_reply_in_window(&uia, &walker, sw, target_key, sender, body, text, &mut exp_init) {
                WindowTry::Sent => {
                    if notif_id > 0 {
                        app.state::<AppState>().bus.remove(&format!("sysnotif:{notif_id}"));
                    }
                    wake();
                    return ReplyResult {
                        ok: true,
                        method: if sw.is_center { "action_center" } else { "toast" }.into(),
                        copied: false,
                        reason: None,
                    };
                }
                WindowTry::Ambiguous => return fallback_reply(text, "ambiguous_chat"),
                WindowTry::Failed(r) => last_reason = r,
                WindowTry::NoInlineReply => {}
            }
        }

        if center_already_open {
            eprintln!("[sysnotif-reply] fallback (center already open): {last_reason}");
            return fallback_reply(text, last_reason);
        }

        // Attempt 2: briefly open Windows 11 Notification Center (Win+N), reply, then close via Esc.
        if !win::send_win_n() {
            eprintln!("[sysnotif-reply] fallback: send_win_n failed");
            return fallback_reply(text, "open_center_failed");
        }
        let mut sent = false;
        let mut saw_center_ticks = 0u32;
        let mut exp_center = ExpandState {
            stack_expanded: false,
            card_expanded: false,
            logged_card: false,
        };
        for _ in 0..14 {
            std::thread::sleep(Duration::from_millis(90));
            let wins = shell_notif_windows(&walker, &root);
            let mut found_center = false;
            for sw in &wins {
                let is_new = sw.hwnd_key != 0 && !initial_hwnds.contains(&sw.hwnd_key);
                if !sw.is_center && !is_new {
                    continue;
                }
                found_center = true;
                match try_reply_in_window(&uia, &walker, sw, target_key, sender, body, text, &mut exp_center) {
                    WindowTry::Sent => {
                        sent = true;
                        break;
                    }
                    WindowTry::Ambiguous => {
                        last_reason = "ambiguous_chat";
                        saw_center_ticks = 99;
                        break;
                    }
                    WindowTry::Failed(r) => {
                        last_reason = r;
                        saw_center_ticks = 99;
                        break;
                    }
                    WindowTry::NoInlineReply => {}
                }
            }
            if sent || saw_center_ticks >= 99 {
                break;
            }
            if found_center {
                saw_center_ticks += 1;
                // Wait ~360 ms after Notification Center renders so virtualized XAML items settle.
                if saw_center_ticks >= 4 {
                    break;
                }
            }
        }
        if !sent && saw_center_ticks == 0 {
            last_reason = "center_not_found";
        }
        if !sent {
            eprintln!("[sysnotif-reply] fallback: {last_reason} (ticks={saw_center_ticks})");
        }

        // Close Notification Center cleanly only if it is still visible.
        std::thread::sleep(Duration::from_millis(35));
        let still_open = shell_notif_windows(&walker, &root)
            .iter()
            .any(|w| w.is_center || (w.hwnd_key != 0 && !initial_hwnds.contains(&w.hwnd_key)));
        if still_open {
            let _ = win::send_escape();
        }

        if sent {
            if notif_id > 0 {
                app.state::<AppState>().bus.remove(&format!("sysnotif:{notif_id}"));
            }
            wake();
            ReplyResult {
                ok: true,
                method: "action_center".into(),
                copied: false,
                reason: None,
            }
        } else {
            fallback_reply(text, last_reason)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalises_desktop_and_uwp_app_identifiers() {
        assert_eq!(app_key("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"), "whatsapp");
        assert_eq!(app_key("WhatsApp.Root"), "whatsapp");
        assert_eq!(app_key("WhatsApp"), "whatsapp");
        assert_eq!(app_key("Google Chrome"), "chrome");
        assert_eq!(app_key("chrome"), "chrome");
        assert_eq!(app_key("OpenAI.Codex_2p2nqsd0c76g0!App"), "chatgpt");
        assert_eq!(app_key("Claude_pzs8sxrjxfjjc!Claude"), "claude");
        assert_eq!(app_key("com.squirrel.Discord.Discord"), "discord");
        assert_eq!(app_key("Code"), "vscode");
        assert_eq!(app_key("Visual Studio Code"), "vscode");
        assert_eq!(app_key("olk"), "outlook");
        assert_eq!(app_key("com.yogidharma.vizels"), "vizels");
    }

    #[test]
    fn converts_winrt_filetime_to_unix_ms() {
        // 1970-01-01T00:00:00Z -> 0
        assert_eq!(filetime_to_unix_ms(EPOCH_DIFF_100NS), 0);
        // +1234 ms -> 1234
        assert_eq!(filetime_to_unix_ms(EPOCH_DIFF_100NS + 12_340_000), 1234);
        // Before epoch -> clamped to 0
        assert_eq!(filetime_to_unix_ms(0), 0);
    }

    #[test]
    fn matches_important_keys() {
        let list = vec!["whatsapp".to_string(), "discord".to_string()];
        assert!(is_important_key(&app_key("WhatsApp.Root"), &list));
        assert!(is_important_key(&app_key("Discord"), &list));
        assert!(!is_important_key(&app_key("Google Chrome"), &list));
        assert!(!is_important_key("", &list));
    }

    #[test]
    fn scores_send_buttons_strictly() {
        assert_eq!(send_button_score("Send", ""), 2);
        assert_eq!(send_button_score("Kirim", ""), 2);
        assert_eq!(send_button_score("Send reply", ""), 2);
        assert_eq!(send_button_score("Kirim balasan", ""), 2);
        assert_eq!(send_button_score("", "QuickReplySendButton"), 2);
        assert_eq!(send_button_score("Reply", ""), 1);
        assert_eq!(send_button_score("Balas", ""), 1);
        assert_eq!(send_button_score("Mark as read", ""), 0);
        assert_eq!(send_button_score("Tandai sudah dibaca", ""), 0);
        assert_eq!(send_button_score("Dismiss", ""), 0);
        assert_eq!(send_button_score("Close", ""), 0);
        assert_eq!(send_button_score("Video call", ""), 0);
    }

    #[test]
    fn matches_sender_cards_safely() {
        let card = vec![
            "WhatsApp, Budi Santoso, halo bro".to_string(),
            "Budi Santoso".to_string(),
            "halo bro".to_string(),
        ];
        assert_eq!(matches_sender_card(&card, "Budi Santoso"), (true, true));
        assert_eq!(matches_sender_card(&card, "  budi   santoso "), (true, true));
        assert_eq!(matches_sender_card(&card, "Siti"), (false, false));

        // Short 2-char names must not false-match inside unrelated words ("Al" in "All").
        let unrelated = vec!["All notifications from Windows".to_string()];
        assert_eq!(matches_sender_card(&unrelated, "Al"), (false, false));
        let short_exact = vec!["Al, sudah sampai?".to_string()];
        assert_eq!(matches_sender_card(&short_exact, "Al"), (true, false));
    }

    #[test]
    fn rejects_other_app_groups_for_whatsapp() {
        assert!(!other_app_group("WhatsApp, 3 notifications", "whatsapp"));
        assert!(!other_app_group("", "whatsapp"));
        assert!(other_app_group("Telegram Desktop", "whatsapp"));
        assert!(other_app_group("Discord", "whatsapp"));
    }

    #[test]
    fn matches_expand_and_stack_buttons_safely() {
        assert!(is_expand_button("Expand notification", ""));
        assert!(is_expand_button("Perluas pemberitahuan", ""));
        assert!(is_expand_button("", "ExpandCollapseButton"));
        assert!(!is_expand_button("Collapse notification", "ExpandCollapseButton"));
        assert!(!is_expand_button("Dismiss notification", ""));
        assert!(!is_expand_button("Mark as read", ""));
        assert!(!is_expand_button("More options", ""));
        assert!(!is_expand_button("Settings", ""));

        assert!(is_stack_expand_button("+1 notifications", ""));
        assert!(is_stack_expand_button("+3 pemberitahuan", ""));
        assert!(!is_stack_expand_button("Clear all", ""));
        assert!(!is_stack_expand_button("Send", ""));
    }
}
