//! Reminder attachments: references to files, folders and links — never
//! copies, so nothing is duplicated and deleting a reminder never touches the
//! original files. A file that was moved or renamed on the same NTFS volume is
//! found again through its file ID; otherwise it shows up as "missing" with a
//! "find again" action.

use std::path::Path;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

use crate::state::AppState;
use crate::{db, util, win};

pub const KINDS: [&str; 3] = ["file", "folder", "link"];
/// At most this many attachments per reminder.
pub const MAX_PER_REMINDER: usize = 20;

/// Opening these runs code, so the UI asks first (`confirmed = true`).
const EXECUTABLE_EXT: [&str; 24] = [
    "exe", "bat", "cmd", "com", "ps1", "psm1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "msi",
    "msp", "scr", "pif", "lnk", "url", "hta", "cpl", "jar", "reg", "msc", "appref-ms",
];

/// Database row (identity fields stay in Rust).
#[derive(Debug, Clone)]
pub struct AttachmentRow {
    pub id: i64,
    pub reminder_id: i64,
    pub kind: String,
    pub target: String,
    pub name: String,
    pub size: Option<i64>,
    pub mtime: Option<i64>,
    pub volume_serial: Option<i64>,
    pub file_index: Option<i64>,
}

/// What the UI sees.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: i64,
    pub reminder_id: i64,
    /// `file` | `folder` | `link`
    pub kind: String,
    /// Absolute path or URL.
    pub target: String,
    pub name: String,
    pub size: Option<i64>,
    /// The file / folder can't be found any more.
    pub missing: bool,
}

/// An attachment chosen in the reminder form (not saved yet).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentDraft {
    pub kind: String,
    pub target: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub size: Option<i64>,
    /// Id of an already saved attachment (kept as is when editing).
    #[serde(default)]
    pub id: Option<i64>,
}

pub fn is_executable(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| EXECUTABLE_EXT.contains(&e.to_lowercase().as_str()))
        .unwrap_or(false)
}

fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.to_string())
        .unwrap_or_else(|| path.to_string())
}

/// `meet.google.com/abc-defg-hij` from a URL.
pub fn link_name(url: &str) -> String {
    let rest = url
        .split_once("://")
        .map(|(_, r)| r)
        .unwrap_or(url)
        .trim_end_matches('/');
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    let short: String = rest.chars().take(80).collect();
    if short.is_empty() {
        url.to_string()
    } else {
        short
    }
}

fn valid_url(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://"))
        && url.len() > 10
        && url.len() <= 2048
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// File / folder metadata for the form preview (`attachment_inspect`).
pub fn inspect(paths: Vec<String>) -> Vec<AttachmentDraft> {
    let mut out = Vec::new();
    for p in paths.into_iter().take(MAX_PER_REMINDER) {
        let path = p.trim().to_string();
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        let kind = if meta.is_dir() { "folder" } else { "file" };
        out.push(AttachmentDraft {
            kind: kind.into(),
            name: Some(file_name(&path)),
            size: if meta.is_dir() {
                None
            } else {
                Some(meta.len() as i64)
            },
            target: path,
            id: None,
        });
    }
    out
}

/// Validates a draft and fills in name, size and the NTFS identity.
fn prepare(reminder_id: i64, d: &AttachmentDraft) -> Result<AttachmentRow, String> {
    if !KINDS.contains(&d.kind.as_str()) {
        return Err("bad_attachment_kind".into());
    }
    let target = d.target.trim().to_string();
    let given_name = d
        .name
        .as_deref()
        .map(|n| n.trim().chars().take(200).collect::<String>())
        .filter(|n| !n.is_empty());
    if d.kind == "link" {
        if !valid_url(&target) {
            return Err("bad_url".into());
        }
        return Ok(AttachmentRow {
            id: 0,
            reminder_id,
            kind: "link".into(),
            name: given_name.unwrap_or_else(|| link_name(&target)),
            target,
            size: None,
            mtime: None,
            volume_serial: None,
            file_index: None,
        });
    }
    if !Path::new(&target).is_absolute() {
        return Err("bad_path".into());
    }
    let meta = std::fs::metadata(&target).map_err(|_| "not_found".to_string())?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64);
    let ident = win::file_identity(&target);
    Ok(AttachmentRow {
        id: 0,
        reminder_id,
        kind: if meta.is_dir() { "folder" } else { "file" }.into(),
        name: file_name(&target),
        size: if meta.is_dir() {
            None
        } else {
            Some(meta.len() as i64)
        },
        mtime,
        volume_serial: ident.map(|i| i64::from(i.volume_serial)),
        file_index: ident.map(|i| i.file_index as i64),
        target,
    })
}

/// Checks that the file still exists; if not, tries to find it again by its
/// file ID and updates the row. Returns the public shape.
pub fn resolve(conn: &rusqlite::Connection, row: &AttachmentRow) -> Attachment {
    if row.kind == "link" || Path::new(&row.target).exists() {
        return db::attachment_public(row, false);
    }
    if let (Some(serial), Some(index)) = (row.volume_serial, row.file_index) {
        let id = win::FileIdentity {
            volume_serial: serial as u32,
            file_index: index as u64,
        };
        if let Some(found) = win::path_by_identity(&row.target, id) {
            if Path::new(&found).exists() {
                let name = file_name(&found);
                let size = std::fs::metadata(&found)
                    .ok()
                    .filter(|m| m.is_file())
                    .map(|m| m.len() as i64);
                let _ = db::attachment_relocate(
                    conn,
                    row.id,
                    &found,
                    &name,
                    size,
                    row.volume_serial,
                    row.file_index,
                );
                let mut moved = row.clone();
                moved.target = found;
                moved.name = name;
                moved.size = size;
                return db::attachment_public(&moved, false);
            }
        }
    }
    db::attachment_public(row, true)
}

/// Replaces the attachment set of a reminder: drafts with an `id` keep their
/// row, the rest are inserted; rows no longer listed are dropped (references
/// only — files are never touched).
pub fn save_for(
    conn: &rusqlite::Connection,
    reminder_id: i64,
    drafts: &[AttachmentDraft],
) -> Result<(), String> {
    if drafts.len() > MAX_PER_REMINDER {
        return Err("too_many_attachments".into());
    }
    let existing = db::attachments_for(conn, reminder_id).map_err(util::err)?;
    let keep: Vec<i64> = drafts.iter().filter_map(|d| d.id).collect();
    for row in &existing {
        if !keep.contains(&row.id) {
            db::attachment_delete(conn, row.id).map_err(util::err)?;
        }
    }
    let now = util::now_ms();
    for d in drafts {
        if let Some(id) = d.id {
            if existing.iter().any(|r| r.id == id) {
                continue;
            }
        }
        let row = prepare(reminder_id, d)?;
        db::attachment_insert(conn, &row, now).map_err(util::err)?;
    }
    Ok(())
}

fn row(app: &AppHandle, id: i64) -> Result<(AttachmentRow, Attachment), String> {
    let st = app.state::<AppState>();
    let conn = st.db.lock().map_err(util::err)?;
    let row = db::attachment_get(&conn, id)
        .map_err(util::err)?
        .ok_or_else(|| "not_found".to_string())?;
    let public = resolve(&conn, &row);
    Ok((row, public))
}

/// Opens a saved attachment (file, folder or link).
pub fn open(app: &AppHandle, id: i64, confirmed: bool) -> Result<(), String> {
    let (_, a) = row(app, id)?;
    if a.kind == "link" {
        if !valid_url(&a.target) {
            return Err("bad_url".into());
        }
        return app
            .opener()
            .open_url(a.target, None::<&str>)
            .map_err(util::err);
    }
    if a.missing {
        return Err("missing".into());
    }
    if a.kind == "file" && is_executable(&a.target) && !confirmed {
        return Err("needs_confirm".into());
    }
    app.opener()
        .open_path(a.target, None::<&str>)
        .map_err(util::err)
}

/// Opens a file / folder / link straight from the form (before it is saved).
pub fn open_target(app: &AppHandle, kind: &str, target: &str, confirmed: bool) -> Result<(), String> {
    match kind {
        "link" => {
            if !valid_url(target) {
                return Err("bad_url".into());
            }
            app.opener()
                .open_url(target, None::<&str>)
                .map_err(util::err)
        }
        "file" | "folder" => {
            if !std::path::Path::new(target).exists() {
                return Err("missing".into());
            }
            if kind == "file" && is_executable(target) && !confirmed {
                return Err("needs_confirm".into());
            }
            app.opener()
                .open_path(target, None::<&str>)
                .map_err(util::err)
        }
        _ => Err("bad_attachment_kind".into()),
    }
}

/// "Show in folder" (Explorer with the item selected).
pub fn reveal(app: &AppHandle, id: i64) -> Result<(), String> {
    let (_, a) = row(app, id)?;
    if a.kind == "link" || a.missing {
        return Err("missing".into());
    }
    win::reveal_in_explorer(&a.target)
}

/// Points a missing attachment at a new location (picked by the user).
pub fn relink(app: &AppHandle, id: i64, path: &str) -> Result<Attachment, String> {
    let (old, _) = row(app, id)?;
    if old.kind == "link" {
        return Err("bad_attachment_kind".into());
    }
    let draft = AttachmentDraft {
        kind: old.kind.clone(),
        target: path.to_string(),
        name: None,
        size: None,
        id: None,
    };
    let fresh = prepare(old.reminder_id, &draft)?;
    let st = app.state::<AppState>();
    let conn = st.db.lock().map_err(util::err)?;
    db::attachment_relocate(
        &conn,
        id,
        &fresh.target,
        &fresh.name,
        fresh.size,
        fresh.volume_serial,
        fresh.file_index,
    )
    .map_err(util::err)?;
    let updated = AttachmentRow {
        id,
        kind: fresh.kind.clone(),
        ..fresh
    };
    Ok(db::attachment_public(&updated, false))
}

/// Removes one reference (the file itself stays where it is).
pub fn remove(app: &AppHandle, id: i64) -> Result<(), String> {
    let st = app.state::<AppState>();
    let conn = st.db.lock().map_err(util::err)?;
    db::attachment_delete(&conn, id).map_err(util::err)
}
