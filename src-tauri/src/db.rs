use crate::models::{Clip, ClipFilter, Notebook};
use anyhow::{Context, Result};
use chrono::Utc;
use rusqlite::{params, params_from_iter, types::Value, Connection, OptionalExtension};
use std::path::Path;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS notebooks (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT NOT NULL UNIQUE,
    color       TEXT,
    created_at  INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS clips (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    title         TEXT,
    content       TEXT NOT NULL,
    summary       TEXT,
    category      TEXT,
    notes         TEXT NOT NULL DEFAULT '',
    source_type   TEXT NOT NULL DEFAULT 'other',
    source_app    TEXT,
    source_url    TEXT,
    source_title  TEXT,
    notebook_id   INTEGER REFERENCES notebooks(id) ON DELETE SET NULL,
    created_at    INTEGER NOT NULL,
    updated_at    INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_clips_notebook ON clips(notebook_id);
CREATE INDEX IF NOT EXISTS idx_clips_source   ON clips(source_type);
CREATE INDEX IF NOT EXISTS idx_clips_created  ON clips(created_at DESC);

CREATE TABLE IF NOT EXISTS tags (
    id   INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE
);

CREATE TABLE IF NOT EXISTS clip_tags (
    clip_id INTEGER NOT NULL REFERENCES clips(id) ON DELETE CASCADE,
    tag_id  INTEGER NOT NULL REFERENCES tags(id)  ON DELETE CASCADE,
    PRIMARY KEY (clip_id, tag_id)
);

CREATE INDEX IF NOT EXISTS idx_clip_tags_tag ON clip_tags(tag_id);

CREATE TABLE IF NOT EXISTS ai_jobs (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    clip_id    INTEGER NOT NULL REFERENCES clips(id) ON DELETE CASCADE,
    status     TEXT NOT NULL DEFAULT 'pending',
    error      TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_ai_jobs_status ON ai_jobs(status);

-- Regular (NOT contentless) FTS5 index. Contentless tables (`content=''`)
-- forbid `DELETE` / `UPDATE`, which broke "delete clip" and the re-index
-- after content edits. Storing the indexed text here trades a bit of
-- disk for normal CRUD semantics.
CREATE VIRTUAL TABLE IF NOT EXISTS clips_fts USING fts5(
    content, notes, tags_text
);

CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT
);
"#;

pub fn open(path: &Path) -> Result<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    let conn = Connection::open(path).context("open sqlite")?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.execute_batch(SCHEMA)?;
    migrate_fts_if_contentless(&conn)?;
    migrate_add_title_column(&conn)?;
    seed_defaults(&conn)?;
    Ok(conn)
}

/// One-shot migration: earlier builds created `clips_fts` as a
/// contentless table (`content=''`), which silently breaks DELETE/UPDATE.
/// If we detect that flavour, drop & rebuild the FTS index from `clips`.
fn migrate_fts_if_contentless(conn: &Connection) -> Result<()> {
    let sql: Option<String> = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type='table' AND name='clips_fts'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    let needs_rebuild = sql
        .as_deref()
        .map(|s| s.contains("content=''") || s.contains("content=\"\""))
        .unwrap_or(false);
    if needs_rebuild {
        conn.execute_batch(
            "DROP TABLE IF EXISTS clips_fts;
             CREATE VIRTUAL TABLE clips_fts USING fts5(content, notes, tags_text);
             INSERT INTO clips_fts (rowid, content, notes, tags_text)
                SELECT c.id,
                       c.content,
                       c.notes,
                       COALESCE((SELECT GROUP_CONCAT(t.name, ' ')
                                   FROM tags t
                                   JOIN clip_tags ct ON ct.tag_id = t.id
                                   WHERE ct.clip_id = c.id), '')
                  FROM clips c;",
        )?;
        log::info!("rebuilt clips_fts from contentless legacy schema");
    }
    Ok(())
}

/// Add `title` column to clips for installations created before that
/// field existed. SQLite has no IF NOT EXISTS for ADD COLUMN so we
/// probe via PRAGMA.
fn migrate_add_title_column(conn: &Connection) -> Result<()> {
    let has_title: bool = conn
        .prepare("PRAGMA table_info(clips)")?
        .query_map([], |r| r.get::<_, String>(1))?
        .filter_map(|r| r.ok())
        .any(|name| name == "title");
    if !has_title {
        conn.execute("ALTER TABLE clips ADD COLUMN title TEXT", [])?;
        log::info!("added clips.title column");
    }
    Ok(())
}

fn seed_defaults(conn: &Connection) -> Result<()> {
    let count: i64 =
        conn.query_row("SELECT COUNT(*) FROM notebooks", [], |r| r.get(0))?;
    if count == 0 {
        let now = now_ts();
        for (name, color) in [
            ("Inbox", "#94a3b8"),
            ("Research", "#60a5fa"),
            ("Ideas", "#fbbf24"),
        ] {
            conn.execute(
                "INSERT INTO notebooks (name, color, created_at) VALUES (?1, ?2, ?3)",
                params![name, color, now],
            )?;
        }
    }
    Ok(())
}

pub fn now_ts() -> i64 {
    Utc::now().timestamp_millis()
}

// ───────────────────────────── Notebooks ─────────────────────────────

pub fn list_notebooks(conn: &Connection) -> Result<Vec<Notebook>> {
    let mut stmt = conn.prepare(
        "SELECT n.id, n.name, n.color, n.created_at,
                (SELECT COUNT(*) FROM clips c WHERE c.notebook_id = n.id) AS cnt
           FROM notebooks n
           ORDER BY n.id ASC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Notebook {
                id: r.get(0)?,
                name: r.get(1)?,
                color: r.get(2)?,
                created_at: r.get(3)?,
                clip_count: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

pub fn find_notebook_by_name(conn: &Connection, name: &str) -> Result<Option<i64>> {
    Ok(conn
        .query_row(
            "SELECT id FROM notebooks WHERE name = ?1 COLLATE NOCASE",
            params![name],
            |r| r.get::<_, i64>(0),
        )
        .optional()?)
}

pub fn create_notebook(conn: &Connection, name: &str, color: Option<&str>) -> Result<i64> {
    let now = now_ts();
    conn.execute(
        "INSERT OR IGNORE INTO notebooks (name, color, created_at) VALUES (?1, ?2, ?3)",
        params![name, color.unwrap_or("#94a3b8"), now],
    )?;
    let id: i64 = conn.query_row(
        "SELECT id FROM notebooks WHERE name = ?1 COLLATE NOCASE",
        params![name],
        |r| r.get(0),
    )?;
    Ok(id)
}

pub fn rename_notebook(conn: &Connection, id: i64, name: &str) -> Result<()> {
    conn.execute("UPDATE notebooks SET name = ?1 WHERE id = ?2", params![name, id])?;
    Ok(())
}

pub fn delete_notebook(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM notebooks WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn inbox_id(conn: &Connection) -> Result<i64> {
    if let Some(id) = find_notebook_by_name(conn, "Inbox")? {
        return Ok(id);
    }
    create_notebook(conn, "Inbox", Some("#94a3b8"))
}

// ───────────────────────────── Clips ─────────────────────────────

pub fn insert_clip(
    conn: &mut Connection,
    content: &str,
    source_type: &str,
    source_app: Option<&str>,
    source_url: Option<&str>,
    source_title: Option<&str>,
    notebook_id: Option<i64>,
) -> Result<i64> {
    let tx = conn.transaction()?;
    let now = now_ts();
    let nb_id = match notebook_id {
        Some(id) => id,
        None => inbox_id(&tx)?,
    };
    tx.execute(
        "INSERT INTO clips
           (content, source_type, source_app, source_url, source_title, notebook_id, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
        params![content, source_type, source_app, source_url, source_title, nb_id, now],
    )?;
    let id = tx.last_insert_rowid();
    refresh_fts(&tx, id)?;
    tx.execute(
        "INSERT INTO ai_jobs (clip_id, status, created_at, updated_at) VALUES (?1, 'pending', ?2, ?2)",
        params![id, now],
    )?;
    tx.commit()?;
    Ok(id)
}

pub fn get_clip(conn: &Connection, id: i64) -> Result<Option<Clip>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, c.title, c.content, c.summary, c.category, c.notes, c.source_type,
                c.source_app, c.source_url, c.source_title,
                c.notebook_id, n.name,
                c.created_at, c.updated_at
           FROM clips c
           LEFT JOIN notebooks n ON n.id = c.notebook_id
           WHERE c.id = ?1",
    )?;
    let clip = stmt
        .query_row(params![id], |r| {
            Ok(Clip {
                id: r.get(0)?,
                title: r.get(1)?,
                content: r.get(2)?,
                summary: r.get(3)?,
                category: r.get(4)?,
                notes: r.get(5)?,
                source_type: r.get(6)?,
                source_app: r.get(7)?,
                source_url: r.get(8)?,
                source_title: r.get(9)?,
                notebook_id: r.get(10)?,
                notebook_name: r.get(11)?,
                tags: vec![],
                created_at: r.get(12)?,
                updated_at: r.get(13)?,
            })
        })
        .optional()?;
    if let Some(mut c) = clip {
        c.tags = tags_for_clip(conn, c.id)?;
        Ok(Some(c))
    } else {
        Ok(None)
    }
}

pub fn list_clips(conn: &Connection, filter: &ClipFilter) -> Result<Vec<Clip>> {
    let mut where_parts: Vec<String> = Vec::new();
    let mut args: Vec<Value> = Vec::new();
    let mut use_fts = false;

    if let Some(nb) = filter.notebook_id {
        where_parts.push("c.notebook_id = ?".into());
        args.push(Value::Integer(nb));
    }
    if let Some(src) = &filter.source_type {
        where_parts.push("c.source_type = ?".into());
        args.push(Value::Text(src.clone()));
    }
    if let Some(tag) = &filter.tag {
        where_parts
            .push("EXISTS (SELECT 1 FROM clip_tags ct JOIN tags t ON t.id = ct.tag_id WHERE ct.clip_id = c.id AND t.name = ? COLLATE NOCASE)".into());
        args.push(Value::Text(tag.clone()));
    }
    if let Some(q) = filter.query.as_deref().filter(|s| !s.trim().is_empty()) {
        use_fts = true;
        where_parts.push(
            "c.id IN (SELECT rowid FROM clips_fts WHERE clips_fts MATCH ?)".into(),
        );
        args.push(Value::Text(fts_query(q)));
    }
    let where_clause = if where_parts.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", where_parts.join(" AND "))
    };
    let order = if use_fts {
        "ORDER BY c.created_at DESC"
    } else {
        "ORDER BY c.created_at DESC"
    };
    let limit = filter.limit.unwrap_or(200).min(1000);
    let offset = filter.offset.unwrap_or(0);

    let sql = format!(
        "SELECT c.id, c.title, c.content, c.summary, c.category, c.notes, c.source_type,
                c.source_app, c.source_url, c.source_title,
                c.notebook_id, n.name,
                c.created_at, c.updated_at
           FROM clips c
           LEFT JOIN notebooks n ON n.id = c.notebook_id
           {where_clause}
           {order}
           LIMIT {limit} OFFSET {offset}"
    );

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map(params_from_iter(args.iter()), |r| {
            Ok(Clip {
                id: r.get(0)?,
                title: r.get(1)?,
                content: r.get(2)?,
                summary: r.get(3)?,
                category: r.get(4)?,
                notes: r.get(5)?,
                source_type: r.get(6)?,
                source_app: r.get(7)?,
                source_url: r.get(8)?,
                source_title: r.get(9)?,
                notebook_id: r.get(10)?,
                notebook_name: r.get(11)?,
                tags: vec![],
                created_at: r.get(12)?,
                updated_at: r.get(13)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    // hydrate tags
    let mut out = Vec::with_capacity(rows.len());
    for mut c in rows {
        c.tags = tags_for_clip(conn, c.id)?;
        out.push(c);
    }
    Ok(out)
}

fn fts_query(q: &str) -> String {
    // sanitize: keep alphanumerics, split into tokens, wrap each as prefix
    let cleaned: Vec<String> = q
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|s| !s.is_empty())
        .map(|s| format!("\"{}\"*", s.replace('"', "")))
        .collect();
    if cleaned.is_empty() {
        return String::new();
    }
    cleaned.join(" ")
}

pub fn update_clip_content(conn: &mut Connection, id: i64, content: &str) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE clips SET content = ?1, updated_at = ?2 WHERE id = ?3",
        params![content, now_ts(), id],
    )?;
    refresh_fts(&tx, id)?;
    tx.commit()?;
    Ok(())
}

/// Find the most recent clip (other than `exclude_id`) whose AI-assigned
/// `category` matches `category` AND was created within `window_ms`
/// milliseconds. Used by the worker to merge same-topic captures.
pub fn find_recent_clip_by_category(
    conn: &Connection,
    category: &str,
    exclude_id: i64,
    window_ms: i64,
) -> Result<Option<i64>> {
    let cutoff = now_ts() - window_ms;
    Ok(conn
        .query_row(
            "SELECT id FROM clips
              WHERE id != ?1
                AND category = ?2 COLLATE NOCASE
                AND created_at >= ?3
              ORDER BY created_at DESC
              LIMIT 1",
            params![exclude_id, category, cutoff],
            |r| r.get::<_, i64>(0),
        )
        .optional()?)
}

/// Distinct non-empty categories from clips created within `window_ms`,
/// most-recent first. Used to anchor the LLM so it reuses topics that
/// just appeared instead of inventing near-duplicate ones.
pub fn recent_categories(conn: &Connection, window_ms: i64, limit: u32) -> Result<Vec<String>> {
    let cutoff = now_ts() - window_ms;
    let mut stmt = conn.prepare(
        "SELECT category FROM clips
          WHERE category IS NOT NULL AND TRIM(category) != ''
            AND created_at >= ?1
          GROUP BY category COLLATE NOCASE
          ORDER BY MAX(created_at) DESC
          LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![cutoff, limit], |r| r.get::<_, String>(0))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Append `addition` to clip `id`'s content, separated by a blank line.
/// Refreshes FTS index. Used when the AI decides two captures belong
/// to the same topic.
pub fn append_clip_content(conn: &mut Connection, id: i64, addition: &str) -> Result<()> {
    let tx = conn.transaction()?;
    let current: String = tx.query_row(
        "SELECT content FROM clips WHERE id = ?1",
        params![id],
        |r| r.get(0),
    )?;
    let merged = if current.trim().is_empty() {
        addition.to_string()
    } else {
        format!("{}\n\n{}", current.trim_end(), addition.trim())
    };
    tx.execute(
        "UPDATE clips SET content = ?1, updated_at = ?2 WHERE id = ?3",
        params![merged, now_ts(), id],
    )?;
    refresh_fts(&tx, id)?;
    tx.commit()?;
    Ok(())
}

/// Set the title. Pass `None` to clear, `Some("…")` to set. Empty
/// strings are treated as clear.
pub fn update_clip_title(conn: &Connection, id: i64, title: Option<&str>) -> Result<()> {
    let normalized = title.map(str::trim).filter(|s| !s.is_empty());
    conn.execute(
        "UPDATE clips SET title = ?1, updated_at = ?2 WHERE id = ?3",
        params![normalized, now_ts(), id],
    )?;
    Ok(())
}

/// Set the title ONLY if the clip currently has none. Used by the AI
/// worker so a user-edited title is never overwritten.
pub fn set_title_if_empty(conn: &Connection, id: i64, title: &str) -> Result<()> {
    let t = title.trim();
    if t.is_empty() {
        return Ok(());
    }
    conn.execute(
        "UPDATE clips
            SET title = ?1, updated_at = ?2
          WHERE id = ?3
            AND (title IS NULL OR TRIM(title) = '')",
        params![t, now_ts(), id],
    )?;
    Ok(())
}

pub fn update_clip_notes(conn: &mut Connection, id: i64, notes: &str) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE clips SET notes = ?1, updated_at = ?2 WHERE id = ?3",
        params![notes, now_ts(), id],
    )?;
    refresh_fts(&tx, id)?;
    tx.commit()?;
    Ok(())
}

pub fn update_clip_notebook(conn: &Connection, id: i64, notebook_id: Option<i64>) -> Result<()> {
    conn.execute(
        "UPDATE clips SET notebook_id = ?1, updated_at = ?2 WHERE id = ?3",
        params![notebook_id, now_ts(), id],
    )?;
    Ok(())
}

pub fn update_clip_ai(
    conn: &mut Connection,
    id: i64,
    summary: Option<&str>,
    category: Option<&str>,
) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE clips SET summary = COALESCE(?1, summary), category = COALESCE(?2, category), updated_at = ?3 WHERE id = ?4",
        params![summary, category, now_ts(), id],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn delete_clip(conn: &mut Connection, id: i64) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM clips_fts WHERE rowid = ?1", params![id])?;
    tx.execute("DELETE FROM clips WHERE id = ?1", params![id])?;
    tx.commit()?;
    Ok(())
}

// ───────────────────────────── Tags ─────────────────────────────

pub fn tags_for_clip(conn: &Connection, clip_id: i64) -> Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT t.name FROM tags t
           JOIN clip_tags ct ON ct.tag_id = t.id
           WHERE ct.clip_id = ?1
           ORDER BY t.name",
    )?;
    let rows = stmt
        .query_map(params![clip_id], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

pub fn set_clip_tags(conn: &mut Connection, clip_id: i64, tags: &[String]) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM clip_tags WHERE clip_id = ?1", params![clip_id])?;
    for raw in tags {
        let t = raw.trim();
        if t.is_empty() {
            continue;
        }
        tx.execute("INSERT OR IGNORE INTO tags (name) VALUES (?1)", params![t])?;
        let tag_id: i64 = tx.query_row(
            "SELECT id FROM tags WHERE name = ?1 COLLATE NOCASE",
            params![t],
            |r| r.get(0),
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO clip_tags (clip_id, tag_id) VALUES (?1, ?2)",
            params![clip_id, tag_id],
        )?;
    }
    tx.execute(
        "UPDATE clips SET updated_at = ?1 WHERE id = ?2",
        params![now_ts(), clip_id],
    )?;
    refresh_fts(&tx, clip_id)?;
    tx.commit()?;
    Ok(())
}

pub fn list_tags(conn: &Connection) -> Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT t.name FROM tags t
           JOIN clip_tags ct ON ct.tag_id = t.id
           GROUP BY t.name
           ORDER BY COUNT(*) DESC, t.name",
    )?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

// ───────────────────────────── FTS ─────────────────────────────

fn refresh_fts(conn: &Connection, clip_id: i64) -> Result<()> {
    conn.execute("DELETE FROM clips_fts WHERE rowid = ?1", params![clip_id])?;
    let row: Option<(String, String, String)> = conn
        .query_row(
            "SELECT
                c.content,
                c.notes,
                COALESCE((SELECT GROUP_CONCAT(t.name, ' ')
                            FROM tags t
                            JOIN clip_tags ct ON ct.tag_id = t.id
                            WHERE ct.clip_id = c.id), '') AS tags_text
              FROM clips c
              WHERE c.id = ?1",
            params![clip_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    if let Some((content, notes, tags_text)) = row {
        conn.execute(
            "INSERT INTO clips_fts (rowid, content, notes, tags_text) VALUES (?1, ?2, ?3, ?4)",
            params![clip_id, content, notes, tags_text],
        )?;
    }
    Ok(())
}

// ───────────────────────────── AI jobs ─────────────────────────────

pub fn pending_ai_jobs(conn: &Connection, limit: u32) -> Result<Vec<(i64, i64)>> {
    let mut stmt = conn.prepare(
        "SELECT id, clip_id FROM ai_jobs WHERE status = 'pending' ORDER BY id LIMIT ?1",
    )?;
    let rows = stmt
        .query_map(params![limit], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

pub fn mark_ai_job(conn: &Connection, job_id: i64, status: &str, error: Option<&str>) -> Result<()> {
    conn.execute(
        "UPDATE ai_jobs SET status = ?1, error = ?2, updated_at = ?3 WHERE id = ?4",
        params![status, error, now_ts(), job_id],
    )?;
    Ok(())
}

pub fn enqueue_ai_job(conn: &Connection, clip_id: i64) -> Result<()> {
    let now = now_ts();
    conn.execute(
        "INSERT INTO ai_jobs (clip_id, status, created_at, updated_at) VALUES (?1, 'pending', ?2, ?2)",
        params![clip_id, now],
    )?;
    Ok(())
}

// ───────────────────────────── Related ─────────────────────────────

pub fn related_clips(conn: &Connection, clip_id: i64, limit: u32) -> Result<Vec<Clip>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, c.title, c.content, c.summary, c.category, c.notes, c.source_type,
                c.source_app, c.source_url, c.source_title,
                c.notebook_id, n.name,
                c.created_at, c.updated_at,
                (SELECT COUNT(*) FROM clip_tags ct1
                   JOIN clip_tags ct2 ON ct1.tag_id = ct2.tag_id
                   WHERE ct1.clip_id = c.id AND ct2.clip_id = ?1) AS shared_tags
           FROM clips c
           LEFT JOIN notebooks n ON n.id = c.notebook_id
           WHERE c.id != ?1
           ORDER BY shared_tags DESC, c.created_at DESC
           LIMIT ?2",
    )?;
    let rows = stmt
        .query_map(params![clip_id, limit], |r| {
            let shared: i64 = r.get(14)?;
            Ok((
                Clip {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    content: r.get(2)?,
                    summary: r.get(3)?,
                    category: r.get(4)?,
                    notes: r.get(5)?,
                    source_type: r.get(6)?,
                    source_app: r.get(7)?,
                    source_url: r.get(8)?,
                    source_title: r.get(9)?,
                    notebook_id: r.get(10)?,
                    notebook_name: r.get(11)?,
                    tags: vec![],
                    created_at: r.get(12)?,
                    updated_at: r.get(13)?,
                },
                shared,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out = Vec::new();
    for (mut c, shared) in rows {
        if shared == 0 {
            continue;
        }
        c.tags = tags_for_clip(conn, c.id)?;
        out.push(c);
    }
    Ok(out)
}

// ───────────────────────────── Settings ─────────────────────────────

pub fn get_setting(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |r| r.get::<_, String>(0),
        )
        .optional()?)
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}
