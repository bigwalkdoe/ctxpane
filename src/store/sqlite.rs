use crate::model::{
    ClearScope, ClipboardItem, Scratchpad, SearchHit, SourceType, StoreStats, WindowEvent,
};
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;
use std::sync::Mutex;

pub struct SqliteStore {
    conn: Mutex<Connection>,
}

impl SqliteStore {
    pub fn open_memory() -> Result<Self> {
        let conn = Connection::open_in_memory().context("open in-memory sqlite")?;
        let store = Self {
            conn: Mutex::new(conn),
        };
        store.init()?;
        Ok(store)
    }

    pub fn open_path(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create db dir {}", parent.display()))?;
        }
        let conn =
            Connection::open(path).with_context(|| format!("open sqlite {}", path.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
        conn.pragma_update(None, "journal_mode", "WAL").ok();
        let store = Self {
            conn: Mutex::new(conn),
        };
        store.init()?;
        Ok(store)
    }

    fn init(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS clipboard_items (
                id TEXT PRIMARY KEY,
                timestamp TEXT NOT NULL,
                source_app TEXT NOT NULL,
                window_title TEXT NOT NULL,
                mime_type TEXT NOT NULL,
                content TEXT,
                char_count INTEGER NOT NULL,
                sha256 TEXT NOT NULL,
                byte_size INTEGER,
                dimensions TEXT,
                thumbnail_hash TEXT,
                session_id TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_clipboard_ts ON clipboard_items(timestamp DESC);

            CREATE TABLE IF NOT EXISTS window_events (
                id TEXT PRIMARY KEY,
                focused_at TEXT NOT NULL,
                duration_sec INTEGER NOT NULL,
                app_name TEXT NOT NULL,
                app_id TEXT NOT NULL,
                window_title TEXT NOT NULL,
                session_id TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_window_ts ON window_events(focused_at DESC);

            CREATE TABLE IF NOT EXISTS scratchpads (
                name TEXT PRIMARY KEY,
                path TEXT NOT NULL,
                content TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE VIRTUAL TABLE IF NOT EXISTS clipboard_fts USING fts5(
                id UNINDEXED, content, window_title, source_app
            );
            CREATE VIRTUAL TABLE IF NOT EXISTS window_fts USING fts5(
                id UNINDEXED, window_title, app_name, app_id
            );
            CREATE VIRTUAL TABLE IF NOT EXISTS scratchpad_fts USING fts5(
                name UNINDEXED, content
            );
            "#,
        )
        .context("init schema")?;
        Ok(())
    }

    pub fn insert_clipboard(&self, item: &ClipboardItem) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            r#"INSERT OR REPLACE INTO clipboard_items
               (id, timestamp, source_app, window_title, mime_type, content, char_count, sha256, byte_size, dimensions, thumbnail_hash, session_id)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)"#,
            params![
                item.id,
                item.timestamp.to_rfc3339(),
                item.source_app,
                item.window_title,
                item.mime_type,
                item.content,
                item.char_count as i64,
                item.sha256,
                item.byte_size.map(|v| v as i64),
                item.dimensions,
                item.thumbnail_hash,
                item.session_id,
            ],
        ).context("insert clipboard item")?;
        conn.execute("DELETE FROM clipboard_fts WHERE id = ?1", params![item.id])
            .ok();
        let content = item.content.clone().unwrap_or_default();
        conn.execute(
            "INSERT INTO clipboard_fts (id, content, window_title, source_app) VALUES (?1, ?2, ?3, ?4)",
            params![item.id, content, item.window_title, item.source_app],
        ).context("insert clipboard fts")?;
        Ok(())
    }

    pub fn get_clipboard(&self, id: &str) -> Result<Option<ClipboardItem>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            r#"SELECT id, timestamp, source_app, window_title, mime_type, content, char_count, sha256, byte_size, dimensions, thumbnail_hash, session_id
               FROM clipboard_items WHERE id = ?1"#,
        )?;
        let row = stmt
            .query_row(params![id], |row| {
                let ts: String = row.get(1)?;
                Ok(ClipboardItem {
                    id: row.get(0)?,
                    timestamp: parse_ts(&ts),
                    source_app: row.get(2)?,
                    window_title: row.get(3)?,
                    mime_type: row.get(4)?,
                    content: row.get(5)?,
                    char_count: row.get::<_, i64>(6)? as usize,
                    sha256: row.get(7)?,
                    byte_size: row.get::<_, Option<i64>>(8)?.map(|v| v as usize),
                    dimensions: row.get(9)?,
                    thumbnail_hash: row.get(10)?,
                    content_type: None,
                    session_id: row.get(11).ok(),
                })
            })
            .optional()?;
        Ok(row)
    }

    pub fn latest_clipboard(&self) -> Result<Option<ClipboardItem>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            r#"SELECT id, timestamp, source_app, window_title, mime_type, content, char_count, sha256, byte_size, dimensions, thumbnail_hash, session_id
               FROM clipboard_items ORDER BY timestamp DESC LIMIT 1"#,
        )?;
        let row = stmt
            .query_row([], |row| {
                let ts: String = row.get(1)?;
                Ok(ClipboardItem {
                    id: row.get(0)?,
                    timestamp: parse_ts(&ts),
                    source_app: row.get(2)?,
                    window_title: row.get(3)?,
                    mime_type: row.get(4)?,
                    content: row.get(5)?,
                    char_count: row.get::<_, i64>(6)? as usize,
                    sha256: row.get(7)?,
                    byte_size: row.get::<_, Option<i64>>(8)?.map(|v| v as usize),
                    dimensions: row.get(9)?,
                    thumbnail_hash: row.get(10)?,
                    content_type: None,
                    session_id: row.get(11).ok(),
                })
            })
            .optional()?;
        Ok(row)
    }

    pub fn recent_clipboard(&self, limit: usize) -> Result<Vec<ClipboardItem>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            r#"SELECT id, timestamp, source_app, window_title, mime_type, content, char_count, sha256, byte_size, dimensions, thumbnail_hash, session_id
               FROM clipboard_items ORDER BY timestamp DESC LIMIT ?1"#,
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            let ts: String = row.get(1)?;
            Ok(ClipboardItem {
                id: row.get(0)?,
                timestamp: parse_ts(&ts),
                source_app: row.get(2)?,
                window_title: row.get(3)?,
                mime_type: row.get(4)?,
                content: row.get(5)?,
                char_count: row.get::<_, i64>(6)? as usize,
                sha256: row.get(7)?,
                byte_size: row.get::<_, Option<i64>>(8)?.map(|v| v as usize),
                dimensions: row.get(9)?,
                thumbnail_hash: row.get(10)?,
                content_type: None,
                session_id: row.get(11).ok(),
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(Into::into)
    }

    pub fn insert_window_event(&self, event: &WindowEvent) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            r#"INSERT OR REPLACE INTO window_events (id, focused_at, duration_sec, app_name, app_id, window_title, session_id)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"#,
            params![
                event.id,
                event.focused_at.to_rfc3339(),
                event.duration_sec,
                event.app_name,
                event.app_id,
                event.window_title,
                event.session_id,
            ],
        )?;
        conn.execute("DELETE FROM window_fts WHERE id = ?1", params![event.id])
            .ok();
        conn.execute(
            "INSERT INTO window_fts (id, window_title, app_name, app_id) VALUES (?1, ?2, ?3, ?4)",
            params![event.id, event.window_title, event.app_name, event.app_id],
        )?;
        Ok(())
    }

    pub fn recent_windows(&self, limit: usize) -> Result<Vec<WindowEvent>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            r#"SELECT id, focused_at, duration_sec, app_name, app_id, window_title, session_id
               FROM window_events ORDER BY focused_at DESC LIMIT ?1"#,
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            let ts: String = row.get(1)?;
            Ok(WindowEvent {
                id: row.get(0)?,
                focused_at: parse_ts(&ts),
                duration_sec: row.get(2)?,
                app_name: row.get(3)?,
                app_id: row.get(4)?,
                window_title: row.get(5)?,
                session_id: row.get(6).ok(),
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(Into::into)
    }

    pub fn current_window(&self) -> Result<Option<WindowEvent>> {
        Ok(self.recent_windows(1)?.into_iter().next())
    }

    pub fn update_window_duration(&self, id: &str, duration_sec: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE window_events SET duration_sec = ?1 WHERE id = ?2",
            params![duration_sec, id],
        )?;
        Ok(())
    }

    pub fn upsert_scratchpad(&self, pad: &Scratchpad) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            r#"INSERT OR REPLACE INTO scratchpads (name, path, content, updated_at)
               VALUES (?1, ?2, ?3, ?4)"#,
            params![pad.name, pad.path, pad.content, pad.updated_at.to_rfc3339()],
        )?;
        conn.execute(
            "DELETE FROM scratchpad_fts WHERE name = ?1",
            params![pad.name],
        )
        .ok();
        conn.execute(
            "INSERT INTO scratchpad_fts (name, content) VALUES (?1, ?2)",
            params![pad.name, pad.content],
        )?;
        Ok(())
    }

    pub fn get_scratchpad(&self, name: &str) -> Result<Option<Scratchpad>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT name, path, content, updated_at FROM scratchpads WHERE name = ?1")?;
        let row = stmt
            .query_row(params![name], |row| {
                let ts: String = row.get(3)?;
                Ok(Scratchpad {
                    name: row.get(0)?,
                    path: row.get(1)?,
                    content: row.get(2)?,
                    updated_at: parse_ts(&ts),
                })
            })
            .optional()?;
        Ok(row)
    }

    pub fn list_scratchpads(&self) -> Result<Vec<Scratchpad>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT name, path, content, updated_at FROM scratchpads ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            let ts: String = row.get(3)?;
            Ok(Scratchpad {
                name: row.get(0)?,
                path: row.get(1)?,
                content: row.get(2)?,
                updated_at: parse_ts(&ts),
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(Into::into)
    }

    pub fn delete_scratchpad(&self, name: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM scratchpads WHERE name = ?1", params![name])?;
        conn.execute("DELETE FROM scratchpad_fts WHERE name = ?1", params![name])?;
        Ok(())
    }

    pub fn search(
        &self,
        query: &str,
        source_type: SourceType,
        since_minutes: u64,
    ) -> Result<Vec<SearchHit>> {
        let cutoff: Option<DateTime<Utc>> =
            if since_minutes > i64::MAX as u64 {
                None
            } else {
                Some(Utc::now() - chrono::Duration::minutes(since_minutes as i64))
            };
        let mut hits = Vec::new();
        let conn = self.conn.lock().unwrap();
        let q = format!("\"{}\"", query.replace('"', " "));
        if matches!(source_type, SourceType::All | SourceType::Clipboard) {
            let mut stmt = conn.prepare(
                r#"SELECT c.id, c.timestamp, snippet(clipboard_fts, 1, '[', ']', '...', 20), c.source_app, c.window_title
                   FROM clipboard_fts f JOIN clipboard_items c ON c.id = f.id
                   WHERE clipboard_fts MATCH ?1 ORDER BY c.timestamp DESC LIMIT 50"#,
            )?;
            let rows = stmt.query_map(params![q], |row| {
                let ts: String = row.get(1)?;
                Ok(SearchHit {
                    source_type: SourceType::Clipboard,
                    id: row.get(0)?,
                    timestamp: parse_ts(&ts),
                    snippet: row.get(2)?,
                    source_app: row.get(3)?,
                    window_title: row.get(4)?,
                })
            })?;
            for r in rows {
                hits.push(r?);
            }
        }
        if matches!(source_type, SourceType::All | SourceType::Window) {
            let mut stmt = conn.prepare(
                r#"SELECT w.id, w.focused_at, snippet(window_fts, 1, '[', ']', '...', 20), w.app_id, w.window_title
                   FROM window_fts f JOIN window_events w ON w.id = f.id
                   WHERE window_fts MATCH ?1 ORDER BY w.focused_at DESC LIMIT 50"#,
            )?;
            let rows = stmt.query_map(params![q], |row| {
                let ts: String = row.get(1)?;
                Ok(SearchHit {
                    source_type: SourceType::Window,
                    id: row.get(0)?,
                    timestamp: parse_ts(&ts),
                    snippet: row.get(2)?,
                    source_app: row.get(3)?,
                    window_title: row.get(4)?,
                })
            })?;
            for r in rows {
                hits.push(r?);
            }
        }
        if matches!(source_type, SourceType::All | SourceType::Scratchpad) {
            let mut stmt = conn.prepare(
                r#"SELECT s.name, s.updated_at, snippet(scratchpad_fts, 1, '[', ']', '...', 20), s.name, s.path
                   FROM scratchpad_fts f JOIN scratchpads s ON s.name = f.name
                   WHERE scratchpad_fts MATCH ?1 ORDER BY s.updated_at DESC LIMIT 50"#,
            )?;
            let rows = stmt.query_map(params![q], |row| {
                let ts: String = row.get(1)?;
                Ok(SearchHit {
                    source_type: SourceType::Scratchpad,
                    id: row.get(0)?,
                    timestamp: parse_ts(&ts),
                    snippet: row.get(2)?,
                    source_app: row.get(3)?,
                    window_title: row.get(4)?,
                })
            })?;
            for r in rows {
                hits.push(r?);
            }
        }
        Ok(hits
            .into_iter()
            .filter(|h| cutoff.map_or(true, |c| h.timestamp >= c))
            .collect())
    }

    pub fn clear(&self, scope: ClearScope) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        match scope {
            ClearScope::All => {
                conn.execute_batch(
                    "DELETE FROM clipboard_items; DELETE FROM clipboard_fts;
                     DELETE FROM window_events; DELETE FROM window_fts;
                     DELETE FROM scratchpads; DELETE FROM scratchpad_fts;",
                )?;
            }
            ClearScope::Clipboard => {
                conn.execute_batch("DELETE FROM clipboard_items; DELETE FROM clipboard_fts;")?;
            }
            ClearScope::Windows => {
                conn.execute_batch("DELETE FROM window_events; DELETE FROM window_fts;")?;
            }
            ClearScope::Scratchpads => {
                conn.execute_batch("DELETE FROM scratchpads; DELETE FROM scratchpad_fts;")?;
            }
        }
        Ok(())
    }

    pub fn stats(&self) -> Result<StoreStats> {
        let conn = self.conn.lock().unwrap();
        let clipboard_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM clipboard_items", [], |r| r.get(0))?;
        let window_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM window_events", [], |r| r.get(0))?;
        let scratchpad_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM scratchpads", [], |r| r.get(0))?;
        Ok(StoreStats {
            clipboard_count: clipboard_count as usize,
            window_count: window_count as usize,
            scratchpad_count: scratchpad_count as usize,
            memory_bytes: 0,
        })
    }

    pub fn enforce_clipboard_limit(&self, max_items: usize) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            r#"DELETE FROM clipboard_items WHERE id IN (
                SELECT id FROM clipboard_items ORDER BY timestamp DESC LIMIT -1 OFFSET ?1
            )"#,
            params![max_items as i64],
        )?;
        conn.execute(
            r#"DELETE FROM clipboard_fts WHERE id NOT IN (SELECT id FROM clipboard_items)"#,
            [],
        )?;
        Ok(())
    }

    pub fn enforce_retention(&self, now: DateTime<Utc>, cfg: &crate::config::Config) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let cutoff = (now - chrono::Duration::minutes(cfg.storage.ttl_minutes as i64)).to_rfc3339();
        conn.execute(
            "DELETE FROM clipboard_items WHERE timestamp < ?1",
            params![cutoff],
        )?;
        conn.execute(
            "DELETE FROM clipboard_fts WHERE id NOT IN (SELECT id FROM clipboard_items)",
            [],
        )?;
        conn.execute(
            "DELETE FROM window_events WHERE focused_at < ?1",
            params![cutoff],
        )?;
        conn.execute(
            "DELETE FROM window_fts WHERE id NOT IN (SELECT id FROM window_events)",
            [],
        )?;
        let scratch_cutoff =
            (now - chrono::Duration::hours(cfg.scratchpad.auto_expire_hours as i64)).to_rfc3339();
        conn.execute(
            "DELETE FROM scratchpads WHERE updated_at < ?1",
            params![scratch_cutoff],
        )?;
        conn.execute(
            "DELETE FROM scratchpad_fts WHERE name NOT IN (SELECT name FROM scratchpads)",
            [],
        )?;
        drop(conn);
        self.enforce_clipboard_limit(cfg.storage.max_clipboard_items)?;
        self.enforce_window_limit(cfg.window_tracker.max_trail_length)?;
        Ok(())
    }

    pub fn enforce_window_limit(&self, max_items: usize) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            r#"DELETE FROM window_events WHERE id IN (
                SELECT id FROM window_events ORDER BY focused_at DESC LIMIT -1 OFFSET ?1
            )"#,
            params![max_items as i64],
        )?;
        conn.execute(
            "DELETE FROM window_fts WHERE id NOT IN (SELECT id FROM window_events)",
            [],
        )?;
        Ok(())
    }
}

fn parse_ts(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}
