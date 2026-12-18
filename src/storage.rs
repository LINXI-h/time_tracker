//! SQLite 持久化：项目、计时记录、设置、活动会话快照。

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use rusqlite::{params, Connection, OptionalExtension};

use crate::models::{ActiveSession, Mode, Project, RecordStatus, SessionState, Settings, TimeRecord};
use crate::Result;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS projects(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    color TEXT NOT NULL DEFAULT '',
    created_at REAL NOT NULL,
    deleted INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS records(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id INTEGER NOT NULL,
    mode TEXT NOT NULL,
    start_time REAL NOT NULL,
    end_time REAL NOT NULL,
    duration REAL NOT NULL,
    status TEXT NOT NULL,
    source TEXT NOT NULL,
    created_at REAL NOT NULL,
    confirmed_at REAL
);
CREATE INDEX IF NOT EXISTS idx_records_project ON records(project_id, status, start_time);
CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS active_session(
    id INTEGER PRIMARY KEY CHECK (id = 1),
    project_id INTEGER NOT NULL,
    mode TEXT NOT NULL,
    state TEXT NOT NULL,
    session_start REAL NOT NULL,
    segment_start REAL NOT NULL,
    seg_elapsed REAL NOT NULL,
    total_elapsed REAL NOT NULL,
    countdown_duration REAL NOT NULL,
    interval REAL NOT NULL,
    last_wall REAL NOT NULL
);
";

pub struct Storage {
    conn: Mutex<Connection>,
}

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn row_to_project(r: &rusqlite::Row<'_>) -> rusqlite::Result<Project> {
    Ok(Project {
        id: r.get(0)?,
        name: r.get(1)?,
        note: r.get(2)?,
        color: r.get(3)?,
        created_at: r.get(4)?,
        deleted: r.get::<_, i64>(5)? != 0,
    })
}

impl Storage {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path).map_err(err)?;
        conn.pragma_update(None, "journal_mode", "WAL").map_err(err)?;
        conn.execute_batch(SCHEMA).map_err(err)?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    fn lock(&self) -> Result<MutexGuard<'_, Connection>> {
        self.conn.lock().map_err(err)
    }

    // ---------- 项目 ----------

    pub fn add_project(&self, name: &str, note: &str, color: &str, now: f64) -> Result<Project> {
        let name = name.trim();
        if name.is_empty() {
            return Err("项目名不能为空".into());
        }
        let conn = self.lock()?;
        let exists: Option<i64> = conn
            .query_row(
                "SELECT id FROM projects WHERE name = ?1 AND deleted = 0",
                params![name],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        if exists.is_some() {
            return Err(format!("项目「{name}」已存在"));
        }
        conn.execute(
            "INSERT INTO projects(name, note, color, created_at) VALUES(?1, ?2, ?3, ?4)",
            params![name, note, color, now],
        )
        .map_err(err)?;
        let id = conn.last_insert_rowid();
        Ok(Project {
            id,
            name: name.to_string(),
            note: note.to_string(),
            color: color.to_string(),
            created_at: now,
            deleted: false,
        })
    }

    pub fn rename_project(&self, id: i64, new_name: &str) -> Result<()> {
        let new_name = new_name.trim();
        if new_name.is_empty() {
            return Err("项目名不能为空".into());
        }
        let conn = self.lock()?;
        let dup: Option<i64> = conn
            .query_row(
                "SELECT id FROM projects WHERE name = ?1 AND deleted = 0 AND id <> ?2",
                params![new_name, id],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        if dup.is_some() {
            return Err(format!("项目「{new_name}」已存在"));
        }
        let n = conn
            .execute(
                "UPDATE projects SET name = ?1 WHERE id = ?2 AND deleted = 0",
                params![new_name, id],
            )
            .map_err(err)?;
        if n == 0 {
            return Err("项目不存在".into());
        }
        Ok(())
    }

    /// 删除项目。
    /// - keep_records=true：软删除项目并归档其已确认记录（不再计入任何统计）；未确认记录直接丢弃。
    /// - keep_records=false：连同全部记录彻底删除。
    pub fn delete_project(&self, id: i64, keep_records: bool) -> Result<()> {
        let conn = self.lock()?;
        if keep_records {
            let n = conn
                .execute(
                    "UPDATE projects SET deleted = 1 WHERE id = ?1 AND deleted = 0",
                    params![id],
                )
                .map_err(err)?;
            if n == 0 {
                return Err("项目不存在".into());
            }
            conn.execute(
                "DELETE FROM records WHERE project_id = ?1 AND status = 'unconfirmed'",
                params![id],
            )
            .map_err(err)?;
        } else {
            conn.execute("DELETE FROM records WHERE project_id = ?1", params![id])
                .map_err(err)?;
            conn.execute("DELETE FROM projects WHERE id = ?1", params![id])
                .map_err(err)?;
        }
        Ok(())
    }

    pub fn list_projects(&self, include_deleted: bool) -> Result<Vec<Project>> {
        let conn = self.lock()?;
        let sql = if include_deleted {
            "SELECT id, name, note, color, created_at, deleted FROM projects ORDER BY created_at, id"
        } else {
            "SELECT id, name, note, color, created_at, deleted FROM projects WHERE deleted = 0 ORDER BY created_at, id"
        };
        let mut stmt = conn.prepare(sql).map_err(err)?;
        let rows = stmt.query_map([], row_to_project).map_err(err)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(err)?);
        }
        Ok(out)
    }

    pub fn get_project(&self, id: i64) -> Result<Option<Project>> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT id, name, note, color, created_at, deleted FROM projects WHERE id = ?1",
            params![id],
            row_to_project,
        )
        .optional()
        .map_err(err)
    }

    // ---------- 记录 ----------

    #[allow(clippy::too_many_arguments)]
    pub fn insert_record(
        &self,
        project_id: i64,
        mode: Mode,
        start_time: f64,
        end_time: f64,
        duration: f64,
        status: RecordStatus,
        source: &str,
        now: f64,
    ) -> Result<TimeRecord> {
        let conn = self.lock()?;
        let confirmed_at = if status == RecordStatus::Confirmed { Some(now) } else { None };
        conn.execute(
            "INSERT INTO records(project_id, mode, start_time, end_time, duration, status, source, created_at, confirmed_at)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![project_id, mode.as_str(), start_time, end_time, duration, status.as_str(), source, now, confirmed_at],
        )
        .map_err(err)?;
        let id = conn.last_insert_rowid();
        Ok(TimeRecord {
            id,
            project_id,
            mode,
            start_time,
            end_time,
            duration,
            status,
            source: source.to_string(),
            created_at: now,
            confirmed_at,
        })
    }

    /// 补确认：把未确认记录并入统计。
    pub fn confirm_record(&self, id: i64, now: f64) -> Result<()> {
        let conn = self.lock()?;
        let n = conn
            .execute(
                "UPDATE records SET status = 'confirmed', confirmed_at = ?1 WHERE id = ?2 AND status = 'unconfirmed'",
                params![now, id],
            )
            .map_err(err)?;
        if n == 0 {
            return Err("记录不存在或已确认".into());
        }
        Ok(())
    }

    /// 丢弃未确认记录。
    pub fn delete_record(&self, id: i64) -> Result<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM records WHERE id = ?1", params![id])
            .map_err(err)?;
        Ok(())
    }

    pub fn list_records(
        &self,
        project_id: Option<i64>,
        status: Option<RecordStatus>,
    ) -> Result<Vec<TimeRecord>> {
        let conn = self.lock()?;
        let mut sql = String::from(
            "SELECT id, project_id, mode, start_time, end_time, duration, status, source, created_at, confirmed_at FROM records WHERE 1=1",
        );
        if project_id.is_some() {
            sql.push_str(" AND project_id = ?1");
        }
        if status.is_some() {
            sql.push_str(if project_id.is_some() { " AND status = ?2" } else { " AND status = ?1" });
        }
        sql.push_str(" ORDER BY start_time DESC, id DESC");
        let mut stmt = conn.prepare(&sql).map_err(err)?;
        let map = |r: &rusqlite::Row<'_>| -> rusqlite::Result<TimeRecord> {
            Ok(TimeRecord {
                id: r.get(0)?,
                project_id: r.get(1)?,
                mode: Mode::parse(&r.get::<_, String>(2)?).unwrap_or(Mode::CountUp),
                start_time: r.get(3)?,
                end_time: r.get(4)?,
                duration: r.get(5)?,
                status: RecordStatus::parse(&r.get::<_, String>(6)?).unwrap_or(RecordStatus::Unconfirmed),
                source: r.get(7)?,
                created_at: r.get(8)?,
                confirmed_at: r.get(9)?,
            })
        };
        let rows = match (project_id, status) {
            (Some(p), Some(s)) => stmt.query_map(params![p, s.as_str()], map),
            (Some(p), None) => stmt.query_map(params![p], map),
            (None, Some(s)) => stmt.query_map(params![s.as_str()], map),
            (None, None) => stmt.query_map([], map),
        }
        .map_err(err)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(err)?);
        }
        Ok(out)
    }

    // ---------- 设置 ----------

    pub fn load_settings(&self) -> Result<Settings> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare("SELECT key, value FROM settings").map_err(err)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(err)?;
        let mut s = Settings::default();
        for row in rows {
            let (k, v) = row.map_err(err)?;
            match k.as_str() {
                "confirm_interval" => {
                    if let Ok(x) = v.parse() { s.confirm_interval = x; }
                }
                "confirm_timeout" => {
                    if let Ok(x) = v.parse() { s.confirm_timeout = x; }
                }
                "suspend_gap" => {
                    if let Ok(x) = v.parse() { s.suspend_gap = x; }
                }
                "sound_enabled" => s.sound_enabled = v == "1",
                "sound_file" => s.sound_file = v,
                "volume" => {
                    if let Ok(x) = v.parse() { s.volume = x; }
                }
                "auto_start" => s.auto_start = v == "1",
                "minimize_to_tray" => s.minimize_to_tray = v == "1",
                _ => {}
            }
        }
        Ok(s)
    }

    pub fn save_settings(&self, s: &Settings) -> Result<()> {
        let conn = self.lock()?;
        let pairs = [
            ("confirm_interval", s.confirm_interval.to_string()),
            ("confirm_timeout", s.confirm_timeout.to_string()),
            ("suspend_gap", s.suspend_gap.to_string()),
            ("sound_enabled", if s.sound_enabled { "1" } else { "0" }.to_string()),
            ("sound_file", s.sound_file.clone()),
            ("volume", s.volume.to_string()),
            ("auto_start", if s.auto_start { "1" } else { "0" }.to_string()),
            ("minimize_to_tray", if s.minimize_to_tray { "1" } else { "0" }.to_string()),
        ];
        for (k, v) in pairs {
            conn.execute(
                "INSERT INTO settings(key, value) VALUES(?1, ?2) ON CONFLICT(key) DO UPDATE SET value = ?2",
                params![k, v],
            )
            .map_err(err)?;
        }
        Ok(())
    }

    // ---------- 活动会话（崩溃恢复） ----------

    pub fn save_active(&self, a: &ActiveSession) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT OR REPLACE INTO active_session(id, project_id, mode, state, session_start, segment_start, seg_elapsed, total_elapsed, countdown_duration, interval, last_wall)
             VALUES(1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![a.project_id, a.mode.as_str(), a.state.as_str(), a.session_start, a.segment_start, a.seg_elapsed, a.total_elapsed, a.countdown_duration, a.interval, a.last_wall],
        )
        .map_err(err)?;
        Ok(())
    }

    pub fn load_active(&self) -> Result<Option<ActiveSession>> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT project_id, mode, state, session_start, segment_start, seg_elapsed, total_elapsed, countdown_duration, interval, last_wall FROM active_session WHERE id = 1",
            [],
            |r| {
                Ok(ActiveSession {
                    project_id: r.get(0)?,
                    mode: Mode::parse(&r.get::<_, String>(1)?).unwrap_or(Mode::CountUp),
                    state: SessionState::parse(&r.get::<_, String>(2)?).unwrap_or(SessionState::Running),
                    session_start: r.get(3)?,
                    segment_start: r.get(4)?,
                    seg_elapsed: r.get(5)?,
                    total_elapsed: r.get(6)?,
                    countdown_duration: r.get(7)?,
                    interval: r.get(8)?,
                    last_wall: r.get(9)?,
                })
            },
        )
        .optional()
        .map_err(err)
    }

    pub fn clear_active(&self) -> Result<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM active_session WHERE id = 1", [])
            .map_err(err)?;
        Ok(())
    }
}