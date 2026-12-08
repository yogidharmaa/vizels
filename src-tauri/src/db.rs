//! SQLite storage: key/value state, hourly usage, per-app activity, reminders
//! (+ attachment references) and the lyrics cache.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::attachments::{Attachment, AttachmentRow};
use crate::reminders::Reminder;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS kv (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS usage_hourly (
    day  TEXT    NOT NULL,
    hour INTEGER NOT NULL,
    recv INTEGER NOT NULL DEFAULT 0,
    sent INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (day, hour)
);
CREATE TABLE IF NOT EXISTS usage_apps (
    day     TEXT    NOT NULL,
    hour    INTEGER NOT NULL,
    app     TEXT    NOT NULL,
    seconds INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (day, hour, app)
);
CREATE TABLE IF NOT EXISTS reminders (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    title         TEXT    NOT NULL,
    due_at        INTEGER NOT NULL,
    repeat        TEXT    NOT NULL DEFAULT 'none',
    done          INTEGER NOT NULL DEFAULT 0,
    fired_at      INTEGER,
    snoozed_until INTEGER,
    created_at    INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_reminders_active ON reminders (done, due_at);
CREATE TABLE IF NOT EXISTS reminder_attachments (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    reminder_id   INTEGER NOT NULL,
    kind          TEXT    NOT NULL,
    target        TEXT    NOT NULL,
    name          TEXT    NOT NULL,
    size          INTEGER,
    mtime         INTEGER,
    volume_serial INTEGER,
    file_index    INTEGER,
    added_at      INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_attach_reminder ON reminder_attachments (reminder_id);
CREATE TABLE IF NOT EXISTS lyrics_cache (
    track_key    TEXT PRIMARY KEY,
    synced       TEXT,
    plain        TEXT,
    source       TEXT    NOT NULL,
    instrumental INTEGER NOT NULL DEFAULT 0,
    fetched_at   INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS event_colors (
    event_id   TEXT PRIMARY KEY,
    color      TEXT    NOT NULL,
    created_at INTEGER NOT NULL
);
"#;

pub type Usage = HashMap<(String, u32), (u64, u64)>;
pub type AppUsage = HashMap<(String, u32, String), u64>;

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(SCHEMA)?;
    // Reminders columns added after initial schema (older databases lack these).
    for col in ["gtask_id", "gtask_list", "leads"] {
        let has: bool = conn
            .prepare("SELECT 1 FROM pragma_table_info('reminders') WHERE name = ?1")?
            .exists(params![col])?;
        if !has {
            conn.execute(&format!("ALTER TABLE reminders ADD COLUMN {col} TEXT"), [])?;
        }
    }
    Ok(conn)
}

// ---------------------------------------------------------------- key/value

pub fn kv_get(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row("SELECT value FROM kv WHERE key = ?1", params![key], |r| {
        r.get::<_, String>(0)
    })
    .optional()
    .ok()
    .flatten()
}

pub fn kv_set(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO kv (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

pub fn kv_delete(conn: &Connection, key: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM kv WHERE key = ?1", params![key])?;
    Ok(())
}

// ---------------------------------------------------------------- event colors

/// Google only knows 11 event colours; the exact one picked in Vizels is kept here
/// (event id → `#RRGGBB`) so every list, dot and pop-up shows what the user chose.
pub fn event_color_set(conn: &Connection, event_id: &str, color: &str, now_ms: i64) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO event_colors (event_id, color, created_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(event_id) DO UPDATE SET color = excluded.color",
        params![event_id, color, now_ms],
    )?;
    Ok(())
}

/// All remembered colours; entries older than two years are dropped first.
pub fn event_colors_load(conn: &Connection, now_ms: i64) -> HashMap<String, String> {
    let cutoff = now_ms - 730 * 86_400_000;
    let _ = conn.execute("DELETE FROM event_colors WHERE created_at < ?1", params![cutoff]);
    let mut out = HashMap::new();
    if let Ok(mut stmt) = conn.prepare("SELECT event_id, color FROM event_colors") {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
            for (id, color) in rows.flatten() {
                out.insert(id, color);
            }
        }
    }
    out
}

// ---------------------------------------------------------------- usage

fn as_u64(v: i64) -> u64 {
    if v < 0 {
        0
    } else {
        v as u64
    }
}

/// Adds byte deltas (live sampling).
pub fn add_usage(conn: &Connection, rows: &Usage) -> rusqlite::Result<()> {
    if rows.is_empty() {
        return Ok(());
    }
    let tx = conn.unchecked_transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO usage_hourly (day, hour, recv, sent) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(day, hour) DO UPDATE SET
                recv = recv + excluded.recv,
                sent = sent + excluded.sent",
        )?;
        for ((day, hour), (recv, sent)) in rows {
            stmt.execute(params![day, *hour as i64, *recv as i64, *sent as i64])?;
        }
    }
    tx.commit()
}

/// Adds "seconds with an open connection" per app (live sampling).
pub fn add_app_usage(conn: &Connection, rows: &AppUsage) -> rusqlite::Result<()> {
    if rows.is_empty() {
        return Ok(());
    }
    let tx = conn.unchecked_transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO usage_apps (day, hour, app, seconds) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(day, hour, app) DO UPDATE SET seconds = seconds + excluded.seconds",
        )?;
        for ((day, hour, app), secs) in rows {
            stmt.execute(params![day, *hour as i64, app, *secs as i64])?;
        }
    }
    tx.commit()
}

/// Idempotent write used by the V.3 importer (keeps the larger value).
pub fn max_usage(
    conn: &Connection,
    day: &str,
    hour: u32,
    recv: u64,
    sent: u64,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO usage_hourly (day, hour, recv, sent) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(day, hour) DO UPDATE SET
            recv = max(recv, excluded.recv),
            sent = max(sent, excluded.sent)",
        params![day, hour as i64, recv as i64, sent as i64],
    )?;
    Ok(())
}

pub fn max_app_usage(
    conn: &Connection,
    day: &str,
    hour: u32,
    app: &str,
    secs: u64,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO usage_apps (day, hour, app, seconds) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(day, hour, app) DO UPDATE SET seconds = max(seconds, excluded.seconds)",
        params![day, hour as i64, app, secs as i64],
    )?;
    Ok(())
}

pub fn day_totals(conn: &Connection, day: &str) -> rusqlite::Result<(u64, u64)> {
    conn.query_row(
        "SELECT SUM(recv), SUM(sent) FROM usage_hourly WHERE day = ?1",
        params![day],
        |r| {
            Ok((
                as_u64(r.get::<_, Option<i64>>(0)?.unwrap_or(0)),
                as_u64(r.get::<_, Option<i64>>(1)?.unwrap_or(0)),
            ))
        },
    )
}

/// recv + sent of every day `>= since`.
pub fn sum_since(conn: &Connection, since: &str) -> rusqlite::Result<u64> {
    conn.query_row(
        "SELECT SUM(recv + sent) FROM usage_hourly WHERE day >= ?1",
        params![since],
        |r| Ok(as_u64(r.get::<_, Option<i64>>(0)?.unwrap_or(0))),
    )
}

/// 24 (recv, sent) pairs for one day.
pub fn hourly(conn: &Connection, day: &str) -> rusqlite::Result<[(u64, u64); 24]> {
    let mut out = [(0u64, 0u64); 24];
    let mut stmt = conn.prepare("SELECT hour, recv, sent FROM usage_hourly WHERE day = ?1")?;
    let rows = stmt.query_map(params![day], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, i64>(2)?,
        ))
    })?;
    for row in rows {
        let (h, recv, sent) = row?;
        if (0..24).contains(&h) {
            out[h as usize] = (as_u64(recv), as_u64(sent));
        }
    }
    Ok(out)
}

/// hour -> app -> seconds for one day.
pub fn apps_by_hour(
    conn: &Connection,
    day: &str,
) -> rusqlite::Result<HashMap<u32, HashMap<String, u64>>> {
    let mut out: HashMap<u32, HashMap<String, u64>> = HashMap::new();
    let mut stmt = conn.prepare("SELECT hour, app, seconds FROM usage_apps WHERE day = ?1")?;
    let rows = stmt.query_map(params![day], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
        ))
    })?;
    for row in rows {
        let (h, app, secs) = row?;
        if (0..24).contains(&h) {
            *out.entry(h as u32).or_default().entry(app).or_insert(0) += as_u64(secs);
        }
    }
    Ok(out)
}

/// `key_expr` groups rows: `day` for daily sums, `substr(day, 1, 7)` for months.
fn grouped_sums(
    conn: &Connection,
    key_expr: &str,
    since: &str,
) -> rusqlite::Result<HashMap<String, (u64, u64)>> {
    let sql = format!(
        "SELECT {key_expr} AS k, SUM(recv), SUM(sent) FROM usage_hourly WHERE day >= ?1 GROUP BY k"
    );
    let mut out = HashMap::new();
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![since], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<i64>>(1)?.unwrap_or(0),
            r.get::<_, Option<i64>>(2)?.unwrap_or(0),
        ))
    })?;
    for row in rows {
        let (k, recv, sent) = row?;
        out.insert(k, (as_u64(recv), as_u64(sent)));
    }
    Ok(out)
}

fn grouped_apps(
    conn: &Connection,
    key_expr: &str,
    since: &str,
) -> rusqlite::Result<HashMap<String, HashMap<String, u64>>> {
    let sql = format!(
        "SELECT {key_expr} AS k, app, SUM(seconds) FROM usage_apps WHERE day >= ?1 GROUP BY k, app"
    );
    let mut out: HashMap<String, HashMap<String, u64>> = HashMap::new();
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![since], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Option<i64>>(2)?.unwrap_or(0),
        ))
    })?;
    for row in rows {
        let (k, app, secs) = row?;
        *out.entry(k).or_default().entry(app).or_insert(0) += as_u64(secs);
    }
    Ok(out)
}

pub fn daily_sums_since(
    conn: &Connection,
    since: &str,
) -> rusqlite::Result<HashMap<String, (u64, u64)>> {
    grouped_sums(conn, "day", since)
}

pub fn apps_by_day_since(
    conn: &Connection,
    since: &str,
) -> rusqlite::Result<HashMap<String, HashMap<String, u64>>> {
    grouped_apps(conn, "day", since)
}

pub fn monthly_sums_since(
    conn: &Connection,
    since: &str,
) -> rusqlite::Result<HashMap<String, (u64, u64)>> {
    grouped_sums(conn, "substr(day, 1, 7)", since)
}

pub fn apps_by_month_since(
    conn: &Connection,
    since: &str,
) -> rusqlite::Result<HashMap<String, HashMap<String, u64>>> {
    grouped_apps(conn, "substr(day, 1, 7)", since)
}

/// Drops per-app rows older than `before` (keeps the database small).
pub fn prune_apps(conn: &Connection, before: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM usage_apps WHERE day < ?1", params![before])?;
    Ok(())
}

// ---------------------------------------------------------------- reminders

fn parse_leads_json(raw: Option<String>) -> Vec<i64> {
    let list = raw
        .and_then(|s| serde_json::from_str::<Vec<i64>>(&s).ok())
        .unwrap_or_default();
    crate::google::clean_reminders(&list)
}

fn format_leads_json(leads: &[i64]) -> Option<String> {
    let clean = crate::google::clean_reminders(leads);
    if clean.is_empty() {
        None
    } else {
        serde_json::to_string(&clean).ok()
    }
}

fn row_to_reminder(r: &Row<'_>) -> rusqlite::Result<Reminder> {
    Ok(Reminder {
        id: r.get(0)?,
        title: r.get(1)?,
        due_at: r.get(2)?,
        repeat: r.get(3)?,
        done: r.get::<_, i64>(4)? != 0,
        fired_at: r.get(5)?,
        snoozed_until: r.get(6)?,
        created_at: r.get(7)?,
        attachments: Vec::new(),
        gtask_id: r.get(8)?,
        gtask_list: r.get(9)?,
        leads: parse_leads_json(r.get(10)?),
    })
}

const REMINDER_COLS: &str =
    "id, title, due_at, repeat, done, fired_at, snoozed_until, created_at, gtask_id, gtask_list, leads";

/// Remembers (or forgets, with `None`) the Google task a reminder was sent to.
pub fn reminder_set_gtask(conn: &Connection, id: i64, task: Option<(&str, &str)>) -> rusqlite::Result<()> {
    let (list, tid) = match task {
        Some((l, t)) => (Some(l), Some(t)),
        None => (None, None),
    };
    conn.execute(
        "UPDATE reminders SET gtask_list = ?2, gtask_id = ?3 WHERE id = ?1",
        params![id, list, tid],
    )?;
    Ok(())
}

/// Every reminder that is not done, soonest first.
pub fn reminders_active(conn: &Connection) -> rusqlite::Result<Vec<Reminder>> {
    let sql = format!(
        "SELECT {REMINDER_COLS} FROM reminders WHERE done = 0
         ORDER BY COALESCE(snoozed_until, due_at) ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], row_to_reminder)?;
    rows.collect()
}

pub fn reminder_get(conn: &Connection, id: i64) -> rusqlite::Result<Option<Reminder>> {
    let sql = format!("SELECT {REMINDER_COLS} FROM reminders WHERE id = ?1");
    conn.query_row(&sql, params![id], row_to_reminder)
        .optional()
}

pub fn reminder_insert(
    conn: &Connection,
    title: &str,
    due_at: i64,
    repeat: &str,
    leads: &[i64],
    now: i64,
) -> rusqlite::Result<i64> {
    let leads_json = format_leads_json(leads);
    conn.execute(
        "INSERT INTO reminders (title, due_at, repeat, done, created_at, leads) VALUES (?1, ?2, ?3, 0, ?4, ?5)",
        params![title, due_at, repeat, now, leads_json],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn reminder_update(
    conn: &Connection,
    id: i64,
    title: &str,
    due_at: i64,
    repeat: &str,
    leads: &[i64],
) -> rusqlite::Result<()> {
    let leads_json = format_leads_json(leads);
    conn.execute(
        "UPDATE reminders SET title = ?2, due_at = ?3, repeat = ?4, leads = ?5, done = 0,
            fired_at = NULL, snoozed_until = NULL
         WHERE id = ?1",
        params![id, title, due_at, repeat, leads_json],
    )?;
    Ok(())
}

pub fn reminder_set_fired(conn: &Connection, id: i64, at: i64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE reminders SET fired_at = ?2 WHERE id = ?1",
        params![id, at],
    )?;
    Ok(())
}

/// Moves a repeating reminder to its next occurrence.
pub fn reminder_reschedule(conn: &Connection, id: i64, due_at: i64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE reminders SET due_at = ?2, fired_at = NULL, snoozed_until = NULL WHERE id = ?1",
        params![id, due_at],
    )?;
    Ok(())
}

pub fn reminder_set_done(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("UPDATE reminders SET done = 1 WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn reminder_snooze(conn: &Connection, id: i64, until: i64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE reminders SET snoozed_until = ?2 WHERE id = ?1",
        params![id, until],
    )?;
    Ok(())
}

pub fn reminder_delete(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM reminders WHERE id = ?1", params![id])?;
    conn.execute(
        "DELETE FROM reminder_attachments WHERE reminder_id = ?1",
        params![id],
    )?;
    Ok(())
}

// ---------------------------------------------------------------- attachments

const ATTACH_COLS: &str =
    "id, reminder_id, kind, target, name, size, mtime, volume_serial, file_index";

fn row_to_attachment(r: &Row<'_>) -> rusqlite::Result<AttachmentRow> {
    Ok(AttachmentRow {
        id: r.get(0)?,
        reminder_id: r.get(1)?,
        kind: r.get(2)?,
        target: r.get(3)?,
        name: r.get(4)?,
        size: r.get(5)?,
        mtime: r.get(6)?,
        volume_serial: r.get(7)?,
        file_index: r.get(8)?,
    })
}

/// Every attachment of the given reminders (in insertion order).
pub fn attachments_all(conn: &Connection) -> rusqlite::Result<Vec<AttachmentRow>> {
    let sql = format!("SELECT {ATTACH_COLS} FROM reminder_attachments ORDER BY id ASC");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], row_to_attachment)?;
    rows.collect()
}

pub fn attachments_for(conn: &Connection, reminder_id: i64) -> rusqlite::Result<Vec<AttachmentRow>> {
    let sql = format!(
        "SELECT {ATTACH_COLS} FROM reminder_attachments WHERE reminder_id = ?1 ORDER BY id ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![reminder_id], row_to_attachment)?;
    rows.collect()
}

pub fn attachment_get(conn: &Connection, id: i64) -> rusqlite::Result<Option<AttachmentRow>> {
    let sql = format!("SELECT {ATTACH_COLS} FROM reminder_attachments WHERE id = ?1");
    conn.query_row(&sql, params![id], row_to_attachment)
        .optional()
}

pub fn attachment_insert(
    conn: &Connection,
    row: &AttachmentRow,
    now: i64,
) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO reminder_attachments
            (reminder_id, kind, target, name, size, mtime, volume_serial, file_index, added_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            row.reminder_id,
            row.kind,
            row.target,
            row.name,
            row.size,
            row.mtime,
            row.volume_serial,
            row.file_index,
            now
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// A moved / renamed file was found again (or the user picked a new location).
pub fn attachment_relocate(
    conn: &Connection,
    id: i64,
    target: &str,
    name: &str,
    size: Option<i64>,
    volume_serial: Option<i64>,
    file_index: Option<i64>,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE reminder_attachments
            SET target = ?2, name = ?3, size = ?4, volume_serial = ?5, file_index = ?6
          WHERE id = ?1",
        params![id, target, name, size, volume_serial, file_index],
    )?;
    Ok(())
}

pub fn attachment_delete(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM reminder_attachments WHERE id = ?1", params![id])?;
    Ok(())
}

/// Public shape with the `missing` flag filled in by the caller.
pub fn attachment_public(row: &AttachmentRow, missing: bool) -> Attachment {
    Attachment {
        id: row.id,
        reminder_id: row.reminder_id,
        kind: row.kind.clone(),
        target: row.target.clone(),
        name: row.name.clone(),
        size: row.size,
        missing,
    }
}

// ---------------------------------------------------------------- lyrics cache

pub struct LyricsRow {
    pub synced: Option<String>,
    pub plain: Option<String>,
    pub source: String,
    pub instrumental: bool,
    pub fetched_at: i64,
}

pub fn lyrics_get(conn: &Connection, key: &str) -> Option<LyricsRow> {
    conn.query_row(
        "SELECT synced, plain, source, instrumental, fetched_at FROM lyrics_cache WHERE track_key = ?1",
        params![key],
        |r| {
            Ok(LyricsRow {
                synced: r.get(0)?,
                plain: r.get(1)?,
                source: r.get(2)?,
                instrumental: r.get::<_, i64>(3)? != 0,
                fetched_at: r.get(4)?,
            })
        },
    )
    .optional()
    .ok()
    .flatten()
}

pub fn lyrics_put(conn: &Connection, key: &str, row: &LyricsRow) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO lyrics_cache (track_key, synced, plain, source, instrumental, fetched_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(track_key) DO UPDATE SET
            synced = excluded.synced, plain = excluded.plain, source = excluded.source,
            instrumental = excluded.instrumental, fetched_at = excluded.fetched_at",
        params![
            key,
            row.synced,
            row.plain,
            row.source,
            i64::from(row.instrumental),
            row.fetched_at
        ],
    )?;
    Ok(())
}
