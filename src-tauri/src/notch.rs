//! The notch window: placement presets per monitor (notch on the top edge,
//! floating pill, top right, above the taskbar, free), smart click-through
//! (only the notch catches the mouse, and the resting notch only after the
//! cursor rests on it briefly), accepting file drags, tucking into a thin line
//! over fullscreen windows, visibility and the global shortcut.

use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow, WindowEvent};

use crate::state::AppState;
use crate::util;
use crate::win;

pub const LABEL: &str = "notch";

/// How long the cursor rests on the resting notch before it takes the mouse
/// (short: opening feels instant, a cursor passing by still clicks through).
const DWELL_MS: u64 = 120;
/// Minimized pill footprint (logical px) when dodging over a maximized browser's
/// tab strip (matches `BROWSER_MIN` in `src/lib/sizes.ts`).
const BROWSER_MIN_W: f64 = 78.0;
const BROWSER_MIN_H: f64 = 9.0;

/// Area (logical px, relative to the window) that should receive the mouse.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct HitRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl HitRect {
    fn contains(&self, x: f64, y: f64, grow: f64) -> bool {
        x >= self.x - grow
            && x <= self.x + self.w + grow
            && y >= self.y - grow
            && y <= self.y + self.h + grow
    }
}

pub struct NotchState {
    pub rects: Vec<HitRect>,
    /// Resting notch / toast: clicks pass through until the cursor dwells on it.
    pub passive: bool,
    pub visible: bool,
    /// `top` (grows down) or `bottom` (grows up).
    pub anchor: String,
    /// `notch` (attached to the screen edge) or `pill` (floating).
    pub shape: String,
    pub tucked: bool,
    pub pos: (i32, i32),
    pub size: (u32, u32),
    pub scale: f64,
    pub suppress_moves_until: Option<Instant>,
    pub last_move: Option<Instant>,
    /// Shortcut actions (`quick`) that could not be registered.
    pub shortcut_errors: Vec<String>,
}

impl Default for NotchState {
    fn default() -> Self {
        Self {
            rects: Vec::new(),
            passive: true,
            visible: false,
            anchor: "top".into(),
            shape: "notch".into(),
            tucked: false,
            pos: (0, 0),
            size: (540, 480),
            scale: 1.0,
            suppress_moves_until: None,
            last_move: None,
            shortcut_errors: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotchInfo {
    pub anchor: String,
    pub shape: String,
    pub tucked: bool,
    pub visible: bool,
    pub autostart: bool,
    pub first_run: bool,
    pub shortcut_errors: Vec<String>,
    /// Running as Administrator (file drags from Explorer are then blocked).
    pub elevated: bool,
    /// Installed Vizels version (Settings → Pembaruan).
    pub version: String,
    /// Previous version when this launch is the first startup after an update (`Some("")` if unknown).
    pub updated_from: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
struct PointerPayload {
    inside: bool,
}

#[derive(Debug, Clone, Serialize)]
struct AnchorPayload {
    anchor: String,
    shape: String,
}

#[derive(Debug, Clone, Serialize)]
struct FlagPayload {
    on: bool,
}

#[derive(Debug, Clone, Serialize)]
struct BrowserPayload {
    over: bool,
    min: bool,
}

#[derive(Debug, Clone, Serialize)]
struct CommandPayload {
    cmd: String,
}

#[derive(Debug, Clone, Serialize)]
struct ShortcutsPayload {
    failed: Vec<String>,
}

static FINALIZER_RUNNING: AtomicBool = AtomicBool::new(false);

pub fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(LABEL)
}

#[cfg(windows)]
fn notch_hwnd(app: &AppHandle) -> Option<isize> {
    window(app)
        .and_then(|w| w.hwnd().ok())
        .map(|h| h.0 as isize)
}

#[cfg(not(windows))]
fn notch_hwnd(_app: &AppHandle) -> Option<isize> {
    None
}

pub fn info(app: &AppHandle) -> NotchInfo {
    let st = app.state::<AppState>();
    let fallback = NotchInfo {
        anchor: "top".into(),
        shape: "notch".into(),
        tucked: false,
        visible: true,
        autostart: st.autostart,
        first_run: st.first_run,
        shortcut_errors: Vec::new(),
        elevated: win::is_elevated(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        updated_from: st.updated_from.clone(),
    };
    let info = match st.notch.lock() {
        Ok(n) => NotchInfo {
            anchor: n.anchor.clone(),
            shape: n.shape.clone(),
            tucked: n.tucked,
            visible: n.visible,
            shortcut_errors: n.shortcut_errors.clone(),
            ..fallback
        },
        Err(_) => fallback,
    };
    info
}

/// Positions and shows the window, and wires window events.
pub fn setup(app: &AppHandle) -> Result<(), String> {
    let win = window(app).ok_or_else(|| "notch window missing".to_string())?;
    let scale = win.scale_factor().unwrap_or(1.0);
    let size = win
        .outer_size()
        .map(|s| (s.width, s.height))
        .unwrap_or((540, 480));
    let pos = win.outer_position().map(|p| (p.x, p.y)).unwrap_or((0, 0));
    {
        let st = app.state::<AppState>();
        if let Ok(mut n) = st.notch.lock() {
            n.scale = scale;
            n.size = size;
            n.pos = pos;
        };
    }
    reposition(app);

    let handle = app.clone();
    win.on_window_event(move |event| match event {
        WindowEvent::Moved(p) => {
            // Windows sends (-32000, -32000) if a window is ever minimized; ignore it.
            if p.x > -10_000 && p.y > -10_000 {
                on_moved(&handle, p.x, p.y);
            }
        }
        WindowEvent::Resized(s) => {
            if s.width > 0 && s.height > 0 {
                let st = handle.state::<AppState>();
                if let Ok(mut n) = st.notch.lock() {
                    n.size = (s.width, s.height);
                };
            }
        }
        WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
            let st = handle.state::<AppState>();
            if let Ok(mut n) = st.notch.lock() {
                n.scale = *scale_factor;
            };
        }
        // Windows delivered a file drag to the window (see drag_log).
        WindowEvent::DragDrop(d) => match d {
            tauri::DragDropEvent::Enter { paths, .. } => {
                drag_log(&handle, &format!("native enter files={}", paths.len()));
            }
            tauri::DragDropEvent::Drop { paths, .. } => {
                drag_log(&handle, &format!("native drop files={}", paths.len()));
            }
            tauri::DragDropEvent::Leave => drag_log(&handle, "native leave"),
            _ => {}
        },
        _ => {}
    });
    drag_log(
        app,
        &format!("start v{} elevated={}", env!("CARGO_PKG_VERSION"), win::is_elevated()),
    );

    let _ = win.set_ignore_cursor_events(true);
    win.show().map_err(util::err)?;
    {
        let st = app.state::<AppState>();
        if let Ok(mut n) = st.notch.lock() {
            n.visible = true;
        };
    }
    Ok(())
}

/// Browsers whose tab strip sits under a top notch when maximized.
fn is_browser(process: &str) -> bool {
    const NAMES: [&str; 14] = [
        "chrome", "chromium", "msedge", "firefox", "brave", "opera", "opera_gx", "vivaldi", "arc",
        "zen", "floorp", "librewolf", "waterfox", "thorium",
    ];
    let p = process.to_ascii_lowercase();
    NAMES.contains(&p.as_str())
}

/// Clickable top-center pill rect (logical px) while minimized over a browser.
fn browser_min_rect(win_w_logical: f64) -> HitRect {
    HitRect {
        x: (win_w_logical - BROWSER_MIN_W) / 2.0 - 4.0,
        y: 0.0,
        w: BROWSER_MIN_W + 8.0,
        h: BROWSER_MIN_H + 5.0,
    }
}

// ------------------------------------------------------------ drag diagnostics

/// Appends a line to `drag.log` in the app data folder (reset past 64 KB).
/// Written only around file drags: it shows whether a drag reached the notch
/// (cursor sensing) and whether Windows handed it to the window (native events).
pub fn drag_log(app: &AppHandle, line: &str) {
    use std::io::Write;
    let Ok(dir) = app.path().app_data_dir() else {
        return;
    };
    let path = dir.join("drag.log");
    if std::fs::metadata(&path).map_or(false, |m| m.len() > 64 * 1024) {
        let _ = std::fs::remove_file(&path);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{} {line}", chrono::Local::now().format("%H:%M:%S%.3f"));
    }
}

// ------------------------------------------------------------ positioning

struct Area {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

fn clamp_i(v: i32, lo: i32, hi: i32) -> i32 {
    if hi < lo {
        lo
    } else {
        v.clamp(lo, hi)
    }
}

/// Work area (taskbar excluded) of the monitor containing / nearest to `(x, y)`.
fn work_area_at(win: &WebviewWindow, x: i32, y: i32) -> Option<Area> {
    let monitors = win.available_monitors().ok()?;
    let mut best: Option<(i64, Area)> = None;
    for m in monitors {
        let wa = m.work_area();
        let area = Area {
            x: wa.position.x,
            y: wa.position.y,
            w: wa.size.width as i32,
            h: wa.size.height as i32,
        };
        let dx = if x < area.x {
            area.x - x
        } else if x > area.x + area.w {
            x - (area.x + area.w)
        } else {
            0
        };
        let dy = if y < area.y {
            area.y - y
        } else if y > area.y + area.h {
            y - (area.y + area.h)
        } else {
            0
        };
        let dist = i64::from(dx) * i64::from(dx) + i64::from(dy) * i64::from(dy);
        if best.as_ref().map_or(true, |(d, _)| dist < *d) {
            best = Some((dist, area));
        }
    }
    best.map(|(_, a)| a)
}

fn top_center(area: &Area, size: (u32, u32)) -> (i32, i32) {
    (area.x + (area.w - size.0 as i32) / 2, area.y)
}

/// Moves the window to its preset (or saved home for `free`), clamped to the
/// monitor work area, and tells the UI how the notch is attached.
pub fn reposition(app: &AppHandle) {
    let Some(win) = window(app) else { return };
    let st = app.state::<AppState>();
    let s = st.settings();
    let (size, cur) = st
        .notch
        .lock()
        .map(|n| (n.size, n.pos))
        .unwrap_or(((540, 480), (0, 0)));
    let home = st
        .persisted
        .lock()
        .ok()
        .and_then(|p| match (p.home_x, p.home_y) {
            (Some(x), Some(y)) => Some((x, y)),
            _ => None,
        });

    let (w, h) = (size.0 as i32, size.1 as i32);
    let free = s.position == "free";
    let reference = if free { home.unwrap_or(cur) } else { cur };
    let Some(area) = work_area_at(&win, reference.0 + w / 2, reference.1 + 20) else {
        return;
    };

    let (x, y) = match s.position.as_str() {
        "top-right" => (area.x + area.w - w, area.y),
        "bottom" => (area.x + (area.w - w) / 2, area.y + area.h - h),
        "free" => match home {
            Some((hx, hy)) => (
                clamp_i(hx, area.x, area.x + area.w - w),
                clamp_i(hy, area.y, area.y + area.h - h),
            ),
            None => top_center(&area, size),
        },
        _ => top_center(&area, size),
    };
    let anchor = match s.fixed_anchor() {
        Some(a) => a,
        None if y + h / 2 > area.y + area.h / 2 => "bottom",
        None => "top",
    };
    let shape = s.shape();

    if let Ok(mut n) = st.notch.lock() {
        n.suppress_moves_until = Some(Instant::now() + Duration::from_millis(500));
        n.pos = (x, y);
        n.anchor = anchor.to_string();
        n.shape = shape.to_string();
    }
    let _ = win.set_position(PhysicalPosition::new(x, y));
    let _ = app.emit(
        "notch:anchor",
        AnchorPayload {
            anchor: anchor.to_string(),
            shape: shape.to_string(),
        },
    );
}

fn on_moved(app: &AppHandle, x: i32, y: i32) {
    let st = app.state::<AppState>();
    let suppressed = match st.notch.lock() {
        Ok(mut n) => {
            n.pos = (x, y);
            let s = n.suppress_moves_until.map_or(false, |t| Instant::now() < t);
            if !s {
                n.last_move = Some(Instant::now());
            }
            s
        }
        Err(_) => true,
    };
    if suppressed || FINALIZER_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let handle = app.clone();
    let spawned = std::thread::Builder::new()
        .name("vizels-drag-end".into())
        .spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(120));
                let idle = {
                    let st = handle.state::<AppState>();
                    let last = st.notch.lock().ok().and_then(|n| n.last_move);
                    last.map_or(true, |t| t.elapsed() >= Duration::from_millis(350))
                };
                if idle {
                    break;
                }
            }
            FINALIZER_RUNNING.store(false, Ordering::SeqCst);
            finish_drag(&handle);
        });
    if spawned.is_err() {
        FINALIZER_RUNNING.store(false, Ordering::SeqCst);
    }
}

/// Called once a user drag has settled: magnetic snap to top-center, clamp, persist.
fn finish_drag(app: &AppHandle) {
    let st = app.state::<AppState>();
    if st.settings().position != "free" {
        reposition(app);
        return;
    }
    let Some(win) = window(app) else { return };
    let (pos, size, scale) = st
        .notch
        .lock()
        .map(|n| (n.pos, n.size, n.scale))
        .unwrap_or(((0, 0), (540, 480), 1.0));
    let mut home = pos;
    if let Some(area) = work_area_at(&win, pos.0 + size.0 as i32 / 2, pos.1 + 20) {
        let (dx, dy) = top_center(&area, size);
        let snap_x = (60.0 * scale) as i32;
        let snap_y = (48.0 * scale) as i32;
        if (pos.0 - dx).abs() < snap_x && (pos.1 - dy).abs() < snap_y {
            home = (dx, dy);
        }
    }
    if let Ok(mut p) = st.persisted.lock() {
        p.home_x = Some(home.0);
        p.home_y = Some(home.1);
    }
    st.save_persisted();
    reposition(app);
}

/// Saves the current position as home (used when switching to `free`).
pub fn remember_current_position(app: &AppHandle) {
    let st = app.state::<AppState>();
    let pos = st.notch.lock().map(|n| n.pos).unwrap_or((0, 0));
    if let Ok(mut p) = st.persisted.lock() {
        p.home_x = Some(pos.0);
        p.home_y = Some(pos.1);
    }
    st.save_persisted();
}

pub fn start_drag(app: &AppHandle) -> Result<(), String> {
    if app.state::<AppState>().settings().position != "free" {
        return Ok(());
    }
    let win = window(app).ok_or_else(|| "notch window missing".to_string())?;
    win.start_dragging().map_err(util::err)
}

// ------------------------------------------------------------ hit testing

pub fn set_hit_rects(app: &AppHandle, rects: Vec<HitRect>, passive: bool) {
    let st = app.state::<AppState>();
    if let Ok(mut n) = st.notch.lock() {
        n.rects = rects;
        n.passive = passive;
    };
}

/// Polls the cursor and toggles `set_ignore_cursor_events`, so only the notch
/// itself catches the mouse — the rest of the transparent window (and, until
/// the cursor rests on it, the resting notch) is click-through. Also accepts
/// file drags over the notch, minimizes over browser tab strips (click-to-open),
/// tucks/hides over fullscreen windows, and keeps the notch topmost after
/// fullscreen / Windows Photos transitions.
pub fn spawn_pointer_poller(app: AppHandle) {
    let _ = std::thread::Builder::new()
        .name("vizels-pointer".into())
        .spawn(move || {
            let mut last_ignore: Option<bool> = None;
            let mut last_report = false;
            // (since, x, y): where the cursor started resting on the notch.
            let mut dwell: Option<(Instant, i32, i32)> = None;
            let mut lb_was_down = false;
            let mut lb_started_outside = false;
            let mut was_dragging_in = false;
            let mut over_tabs = false;
            let mut browser_min = false;
            let mut dodge_zone: Vec<HitRect> = Vec::new();
            // (pid, is a browser) of the last foreground window.
            let mut fg_app: (u32, bool) = (0, false);
            let mut last_fg_hwnd: isize = 0;
            let mut heal_again_at: Option<Instant> = None;
            let mut last_browser_over = false;
            let mut last_browser_min = false;
            let mut last_tuck_check = Instant::now() - Duration::from_secs(5);
            loop {
                let (rects, passive, visible, pos, size, scale, tucked, anchor) = {
                    let st = app.state::<AppState>();
                    let guard = st.notch.lock();
                    match guard {
                        Ok(n) => (
                            n.rects.clone(),
                            n.passive,
                            n.visible,
                            n.pos,
                            n.size,
                            n.scale,
                            n.tucked,
                            n.anchor.clone(),
                        ),
                        Err(_) => {
                            std::thread::sleep(Duration::from_millis(200));
                            continue;
                        }
                    }
                };
                let (fs_mode, shape_notch) = {
                    let st = app.state::<AppState>();
                    let r = st.settings.read();
                    match r {
                        Ok(s) => (s.fullscreen_mode.clone(), s.shape() == "notch"),
                        Err(_) => ("indicator".to_string(), true),
                    }
                };
                let tuck_pref = fs_mode != "keep";

                let cursor = win::cursor_pos().or_else(|| {
                    app.cursor_position()
                        .ok()
                        .map(|p| (p.x.round() as i32, p.y.round() as i32))
                });
                let lb = win::lbutton_down();
                let win_w_logical = f64::from(size.0.max(1)) / scale.max(0.5);
                let pill_rect = browser_min_rect(win_w_logical);
                let (lx, ly, inside, in_drag_zone, near) = match cursor {
                    Some((cx, cy)) => {
                        let lx = f64::from(cx - pos.0) / scale;
                        let ly = f64::from(cy - pos.1) / scale;
                        let inside = rects.iter().any(|r| r.contains(lx, ly, 0.0));
                        let in_zone = rects.iter().any(|r| r.contains(lx, ly, 28.0));
                        let near = cx >= pos.0 - 80
                            && cx <= pos.0 + size.0 as i32 + 80
                            && cy >= pos.1 - 80
                            && cy <= pos.1 + size.1 as i32 + 80;
                        (lx, ly, inside, in_zone, near)
                    }
                    None => (0.0, 0.0, false, false, false),
                };

                // A press that started elsewhere and moved onto the notch is a drag
                // (files from Explorer): let it land on the window.
                if lb && !lb_was_down {
                    lb_started_outside = !in_drag_zone;
                }
                lb_was_down = lb;
                let dragging_in = lb && lb_started_outside && in_drag_zone;
                if dragging_in != was_dragging_in {
                    was_dragging_in = dragging_in;
                    drag_log(
                        &app,
                        &format!(
                            "sense dragging_in={dragging_in} cursor={cursor:?} pos={pos:?} scale={scale} rects={}",
                            rects.len()
                        ),
                    );
                }

                // Over a maximized browser: moving the cursor onto the resting notch
                // minimizes it into a tiny top-center pill so tabs underneath stay
                // clear and clickable; clicking that pill opens Vizels.
                // Restrict to the compact notch height (<= 38 px) so toasts don't dodge.
                let is_compact_rect = !rects.is_empty() && rects.iter().all(|r| r.h <= 38.0);
                let can_browser_min = visible
                    && passive
                    && over_tabs
                    && anchor != "bottom"
                    && !tucked
                    && !dragging_in
                    && (browser_min || is_compact_rect);
                if !can_browser_min {
                    browser_min = false;
                    dodge_zone.clear();
                } else if !browser_min {
                    if inside && !lb {
                        dodge_zone = rects.clone();
                        browser_min = true;
                    }
                } else {
                    let in_dodge = cursor.is_some()
                        && (dodge_zone.iter().any(|r| r.contains(lx, ly, 4.0))
                            || pill_rect.contains(lx, ly, 0.0));
                    if !in_dodge {
                        browser_min = false;
                        dodge_zone.clear();
                    }
                }

                let hovering = if browser_min {
                    dwell = None;
                    cursor.is_some() && pill_rect.contains(lx, ly, 0.0)
                } else {
                    // Dwell: the resting notch only reacts once the cursor stops on it.
                    let tolerance = (6.0 * scale) as i32;
                    match (inside, cursor) {
                        (true, Some((cx, cy))) => match dwell {
                            Some((_, ax, ay))
                                if (cx - ax).abs() <= tolerance && (cy - ay).abs() <= tolerance => {}
                            _ => dwell = Some((Instant::now(), cx, cy)),
                        },
                        _ => dwell = None,
                    }
                    let dwelled = dwell.map_or(false, |(t, _, _)| t.elapsed() >= Duration::from_millis(DWELL_MS));
                    inside && (!passive || dwelled)
                };

                let interactive = visible && (hovering || dragging_in);
                let ignore = !interactive;
                if last_ignore != Some(ignore) {
                    if let Some(w) = window(&app) {
                        match w.set_ignore_cursor_events(ignore) {
                            Ok(()) => last_ignore = Some(ignore),
                            Err(e) => drag_log(&app, &format!("set_ignore({ignore}) failed: {e}")),
                        }
                        if lb {
                            drag_log(&app, &format!("ignore_cursor={ignore} (button down)"));
                        }
                    }
                }

                if over_tabs != last_browser_over || browser_min != last_browser_min {
                    last_browser_over = over_tabs;
                    last_browser_min = browser_min;
                    let _ = app.emit(
                        "notch:browser",
                        BrowserPayload {
                            over: over_tabs,
                            min: browser_min,
                        },
                    );
                }

                let report = visible && hovering;
                if report != last_report {
                    last_report = report;
                    let _ = app.emit("notch:pointer", PointerPayload { inside: report });
                }

                // Check foreground app (browser / fullscreen) and heal Z-order / visibility.
                if last_tuck_check.elapsed() >= Duration::from_millis(200) {
                    last_tuck_check = Instant::now();
                    let cx = pos.0 + size.0 as i32 / 2;
                    let cy = if anchor == "bottom" {
                        pos.1 + size.1 as i32 - 4
                    } else {
                        pos.1 + 4
                    };
                    let ours = win::monitor_at(cx, cy);
                    let self_fg = win::foreground_is_self();
                    let fg = if self_fg {
                        None
                    } else {
                        win::foreground().filter(|f| ours.map_or(true, |m| m == f.monitor))
                    };
                    let fg_hwnd = fg.map_or(0, |f| f.hwnd);
                    let fg_changed = !self_fg && fg_hwnd != last_fg_hwnd;
                    if !self_fg {
                        last_fg_hwnd = fg_hwnd;
                        over_tabs = anchor != "bottom"
                            && fg.map_or(false, |f| {
                                if f.pid != fg_app.0 {
                                    fg_app = (
                                        f.pid,
                                        win::process_name(f.pid).map_or(false, |n| is_browser(&n)),
                                    );
                                }
                                f.maximized && fg_app.1
                            });
                    }
                    let fs_active = fg.map_or(false, |f| f.covers);
                    let want = visible && tuck_pref && shape_notch && fs_active;
                    if want != tucked {
                        set_tucked(&app, want);
                    }

                    // Keep the notch alive & topmost when the user hasn't hidden it
                    // (guards against Windows Photos / fullscreen Esc closing demoting
                    // or hiding the borderless topmost window).
                    let want_on_top = visible && (!fs_active || fs_mode != "hide");
                    if fg_changed && want_on_top {
                        // Also re-check once after WinUI/DWM close animations settle (~350 ms).
                        heal_again_at = Some(Instant::now() + Duration::from_millis(350));
                    }
                    let due_followup = heal_again_at.map_or(false, |t| Instant::now() >= t);
                    if due_followup {
                        heal_again_at = None;
                    }
                    if want_on_top {
                        if let Some(hwnd) = notch_hwnd(&app) {
                            let lost_state = !win::is_window_visible_hwnd(hwnd)
                                || win::is_window_iconic_hwnd(hwnd)
                                || !win::is_topmost_hwnd(hwnd)
                                || (fg_hwnd != 0 && win::is_covered_by_hwnd(hwnd, fg_hwnd));
                            if lost_state || fg_changed || due_followup {
                                if win::ensure_topmost(hwnd, true) {
                                    reposition(&app);
                                }
                            }
                        }
                    } else {
                        heal_again_at = None;
                    }
                }

                std::thread::sleep(Duration::from_millis(if near || lb { 16 } else { 60 }));
            }
        });
}

fn set_tucked(app: &AppHandle, on: bool) {
    let st = app.state::<AppState>();
    if let Ok(mut n) = st.notch.lock() {
        n.tucked = on;
    };
    let _ = app.emit("notch:tuck", FlagPayload { on });
}

// ------------------------------------------------------------ visibility

fn set_visible(app: &AppHandle, visible: bool) {
    let st = app.state::<AppState>();
    if let Ok(mut n) = st.notch.lock() {
        n.visible = visible;
    };
    let _ = app.emit("notch:visible", FlagPayload { on: visible });
}

pub fn show(app: &AppHandle) {
    if let Some(w) = window(app) {
        let _ = w.show();
        if let Some(hwnd) = notch_hwnd(app) {
            if win::ensure_topmost(hwnd, true) {
                reposition(app);
            }
        }
        set_visible(app, true);
    }
}

pub fn hide(app: &AppHandle) {
    if let Some(w) = window(app) {
        let _ = w.hide();
        set_visible(app, false);
    }
}

pub fn toggle(app: &AppHandle) {
    let visible = app
        .state::<AppState>()
        .notch
        .lock()
        .map(|n| n.visible)
        .unwrap_or(true);
    let lost_os_window = notch_hwnd(app).map_or(false, |h| {
        !win::is_window_visible_hwnd(h) || win::is_window_iconic_hwnd(h) || !win::is_topmost_hwnd(h)
    });
    if visible && !lost_os_window {
        hide(app);
    } else {
        show(app);
    }
}

pub fn focus(app: &AppHandle) {
    if let Some(w) = window(app) {
        let _ = w.set_focus();
    }
}

/// Opens the notch on a given screen (`quickadd`, `settings`, `expand`).
pub fn command(app: &AppHandle, cmd: &str) {
    show(app);
    if matches!(cmd, "quickadd" | "settings") {
        focus(app);
    }
    let _ = app.emit(
        "notch:command",
        CommandPayload {
            cmd: cmd.to_string(),
        },
    );
}

// ------------------------------------------------------------ global shortcuts

use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// Registered shortcuts and their action (`quick` → new reminder).
static ACTIVE_SHORTCUTS: Mutex<Vec<(String, Shortcut)>> = Mutex::new(Vec::new());

/// Installs the plugin once, then registers the shortcuts from Settings.
pub fn init_shortcuts(app: &AppHandle) {
    let plugin = tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if !matches!(event.state(), ShortcutState::Pressed) {
                return;
            }
            let action = ACTIVE_SHORTCUTS.lock().ok().and_then(|list| {
                list.iter()
                    .find(|(_, s)| s == shortcut)
                    .map(|(a, _)| a.clone())
            });
            match action.as_deref() {
                Some("quick") => command(app, "quickadd"),
                _ => {}
            }
        })
        .build();
    if let Err(e) = app.plugin(plugin) {
        eprintln!("[shortcut] plugin: {e}");
        return;
    }
    apply_shortcuts(app);
}

/// Releases every global shortcut (`paused`) or registers them again from the
/// saved settings.
pub fn pause_shortcuts(app: &AppHandle, paused: bool) {
    if !paused {
        apply_shortcuts(app);
        return;
    }
    let _ = app.global_shortcut().unregister_all();
    if let Ok(mut list) = ACTIVE_SHORTCUTS.lock() {
        list.clear();
    }
}

/// (Re-)registers the shortcuts from Settings. Returns the actions that
/// failed (combination already taken by another app, or invalid).
pub fn apply_shortcuts(app: &AppHandle) -> Vec<String> {
    let s = app.state::<AppState>().settings();
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let mut active: Vec<(String, Shortcut)> = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    for (action, accel) in [("quick", s.shortcut_quick)] {
        if accel.trim().is_empty() {
            continue;
        }
        match Shortcut::from_str(accel.trim()) {
            Ok(sc) => {
                if active.iter().any(|(_, other)| *other == sc) {
                    failed.push(action.to_string());
                    continue;
                }
                match gs.register(sc.clone()) {
                    Ok(()) => active.push((action.to_string(), sc)),
                    Err(e) => {
                        eprintln!("[shortcut] {accel}: {e}");
                        failed.push(action.to_string());
                    }
                }
            }
            Err(_) => failed.push(action.to_string()),
        }
    }
    if let Ok(mut list) = ACTIVE_SHORTCUTS.lock() {
        *list = active;
    }
    {
        let st = app.state::<AppState>();
        if let Ok(mut n) = st.notch.lock() {
            n.shortcut_errors = failed.clone();
        };
    }
    let _ = app.emit(
        "notch:shortcuts",
        ShortcutsPayload {
            failed: failed.clone(),
        },
    );
    failed
}
