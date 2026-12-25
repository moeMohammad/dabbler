use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{params, Connection, ErrorCode};

use crate::error::CoreError;
use crate::models::{DownloadTarget, HistoryEntry, JobState};

pub const HISTORY_SCHEMA_VERSION: i64 = 1;
pub const MAX_HISTORY_ENTRIES: usize = 500;

/// SQLite-backed download history repository (`history.db`).
/// Never stores cookie values, browser profiles, or raw activity logs.
pub struct HistoryStore {
    conn: Mutex<Connection>,
}

impl HistoryStore {
    pub fn open(path: &Path) -> Result<Self, CoreError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|err| {
                CoreError::Storage(format!(
                    "Could not create history directory {}: {err}",
                    parent.display()
                ))
            })?;
        }
        match Self::open_at(path) {
            Err(err) if is_corrupt(&err) => {
                // History is not worth refusing to start over. Keep the damaged file for recovery.
                set_aside(path)?;
                Self::open_at(path)
            }
            result => result,
        }
        .map_err(|err| {
            CoreError::Storage(format!(
                "Could not open history database {}: {err}",
                path.display()
            ))
        })
    }

    fn open_at(path: &Path) -> rusqlite::Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            ",
        )?;

        let current_version: i64 = conn.query_row("PRAGMA user_version;", [], |row| row.get(0))?;

        if current_version < HISTORY_SCHEMA_VERSION {
            conn.execute_batch(
                "
                BEGIN IMMEDIATE;
                CREATE TABLE IF NOT EXISTS download_history (
                    id              TEXT PRIMARY KEY,
                    target          TEXT NOT NULL,
                    url             TEXT NOT NULL,
                    title           TEXT,
                    format_summary  TEXT NOT NULL,
                    output_dir      TEXT NOT NULL,
                    output_files    TEXT NOT NULL DEFAULT '[]',
                    status          TEXT NOT NULL,
                    error_message   TEXT,
                    used_cookies    INTEGER NOT NULL DEFAULT 0,
                    created_at_ms   INTEGER NOT NULL,
                    finished_at_ms  INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_history_finished_at
                    ON download_history (finished_at_ms DESC);
                PRAGMA user_version = 1;
                COMMIT;
                ",
            )?;
        }

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn insert(&self, entry: &HistoryEntry) -> Result<(), CoreError> {
        let status = entry.state.as_history_status().ok_or_else(|| {
            CoreError::Storage(format!(
                "Cannot persist non-terminal job state {:?} to history",
                entry.state
            ))
        })?;
        let output_files_json = serde_json::to_string(&entry.output_files).map_err(|err| {
            CoreError::Storage(format!("Could not serialize output_files: {err}"))
        })?;

        let conn = self
            .conn
            .lock()
            .map_err(|_| CoreError::Storage("History DB lock poisoned".to_string()))?;

        conn.execute(
            "
            INSERT OR REPLACE INTO download_history (
                id, target, url, title, format_summary, output_dir,
                output_files, status, error_message, used_cookies,
                created_at_ms, finished_at_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            ",
            params![
                entry.id,
                entry.target.as_str(),
                entry.url,
                entry.title,
                entry.format_summary,
                entry.output_dir,
                output_files_json,
                status,
                entry.error_message,
                if entry.used_cookies { 1i64 } else { 0i64 },
                entry.created_at_ms,
                entry.finished_at_ms,
            ],
        )
        .map_err(|err| CoreError::Storage(format!("Could not insert history entry: {err}")))?;

        conn.execute(
            "
            DELETE FROM download_history
            WHERE id NOT IN (
                SELECT id FROM download_history
                ORDER BY finished_at_ms DESC, rowid DESC
                LIMIT ?1
            )
            ",
            params![MAX_HISTORY_ENTRIES as i64],
        )
        .map_err(|err| CoreError::Storage(format!("Could not prune history table: {err}")))?;

        Ok(())
    }

    pub fn list(&self, limit: u32) -> Result<Vec<HistoryEntry>, CoreError> {
        let capped = (limit as usize).min(MAX_HISTORY_ENTRIES) as i64;

        let conn = self
            .conn
            .lock()
            .map_err(|_| CoreError::Storage("History DB lock poisoned".to_string()))?;

        let mut stmt = conn
            .prepare(
                "
                SELECT
                    id, target, url, title, format_summary, output_dir,
                    output_files, status, error_message, used_cookies,
                    created_at_ms, finished_at_ms
                FROM download_history
                ORDER BY finished_at_ms DESC, rowid DESC
                LIMIT ?1
                ",
            )
            .map_err(|err| CoreError::Storage(format!("Could not prepare history query: {err}")))?;

        let rows = stmt
            .query_map(params![capped], |row| {
                let target_raw: String = row.get(1)?;
                let output_files_raw: String = row.get(6)?;
                let status_raw: String = row.get(7)?;
                let used_cookies_int: i64 = row.get(9)?;

                let target = DownloadTarget::from_storage_str(&target_raw)
                    .unwrap_or(DownloadTarget::YouTube);
                let output_files: Vec<String> =
                    serde_json::from_str(&output_files_raw).unwrap_or_default();
                let state =
                    JobState::from_history_status(&status_raw).unwrap_or(JobState::Completed);

                Ok(HistoryEntry {
                    id: row.get(0)?,
                    target,
                    url: row.get(2)?,
                    title: row.get(3)?,
                    format_summary: row.get(4)?,
                    output_dir: row.get(5)?,
                    output_files,
                    state,
                    error_message: row.get(8)?,
                    used_cookies: used_cookies_int != 0,
                    created_at_ms: row.get(10)?,
                    finished_at_ms: row.get(11)?,
                })
            })
            .map_err(|err| CoreError::Storage(format!("Could not query history: {err}")))?;

        let mut entries = Vec::new();
        for row in rows {
            entries.push(row.map_err(|err| {
                CoreError::Storage(format!("Could not decode history row: {err}"))
            })?);
        }
        Ok(entries)
    }

    pub fn delete(&self, id: &str) -> Result<bool, CoreError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| CoreError::Storage("History DB lock poisoned".to_string()))?;

        let affected = conn
            .execute("DELETE FROM download_history WHERE id = ?1", params![id])
            .map_err(|err| CoreError::Storage(format!("Could not delete history entry: {err}")))?;
        Ok(affected > 0)
    }

    pub fn clear(&self) -> Result<(), CoreError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| CoreError::Storage("History DB lock poisoned".to_string()))?;

        conn.execute("DELETE FROM download_history", [])
            .map_err(|err| CoreError::Storage(format!("Could not clear history: {err}")))?;
        Ok(())
    }

    pub fn flush_wal(&self) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        }
    }
}

fn is_corrupt(err: &rusqlite::Error) -> bool {
    matches!(
        err.sqlite_error_code(),
        Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
    )
}

/// Rename a damaged `history.db` to `history.db.corrupt`, with its WAL files.
fn set_aside(path: &Path) -> Result<(), CoreError> {
    let with_suffix = |suffix: &str| {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        PathBuf::from(name)
    };
    for suffix in ["-wal", "-shm"] {
        let _ = fs::rename(
            with_suffix(suffix),
            with_suffix(&format!(".corrupt{suffix}")),
        );
    }
    fs::rename(path, with_suffix(".corrupt")).map_err(|err| {
        CoreError::Storage(format!(
            "Could not set aside damaged history database {}: {err}",
            path.display()
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn sample_entry(id: &str, finished_at_ms: i64) -> HistoryEntry {
        HistoryEntry {
            id: id.to_string(),
            target: DownloadTarget::YouTube,
            url: format!("https://youtube.com/watch?v={id}"),
            title: Some(format!("Video {id}")),
            format_summary: "MP4 1080p".to_string(),
            output_dir: "/tmp/downloads".to_string(),
            output_files: vec![format!("/tmp/downloads/video_{id}.mp4")],
            state: JobState::Completed,
            error_message: None,
            used_cookies: false,
            created_at_ms: finished_at_ms - 1000,
            finished_at_ms,
        }
    }

    #[test]
    fn migrates_empty_db_and_performs_crud() {
        let temp = TempDir::new().unwrap();
        let db_path = temp.path().join("data").join("history.db");
        let store = HistoryStore::open(&db_path).unwrap();

        let mut e1 = sample_entry("job-1", 1000);
        e1.state = JobState::Failed;
        e1.error_message = Some("Video unavailable".to_string());
        let e2 = sample_entry("job-2", 2000);
        store.insert(&e1).unwrap();
        store.insert(&e2).unwrap();

        assert_eq!(store.list(10).unwrap(), vec![e2, e1]);

        assert!(store.delete("job-2").unwrap());
        assert!(!store.delete("does-not-exist").unwrap());
        assert_eq!(store.list(10).unwrap().len(), 1);

        store.clear().unwrap();
        assert!(store.list(10).unwrap().is_empty());
        store.flush_wal();
    }

    #[test]
    fn prunes_beyond_500_most_recent_entries() {
        let temp = TempDir::new().unwrap();
        let store = HistoryStore::open(&temp.path().join("history.db")).unwrap();
        for idx in 0..525 {
            let entry = sample_entry(&format!("job-{idx:04}"), 10_000 + idx as i64);
            store.insert(&entry).unwrap();
        }

        let listed = store.list(600).unwrap();
        assert_eq!(listed.len(), MAX_HISTORY_ENTRIES);
        assert_eq!(listed[0].id, "job-0524");
        assert_eq!(listed[MAX_HISTORY_ENTRIES - 1].id, "job-0025");
    }
    #[test]
    fn damaged_database_is_set_aside_and_replaced() {
        let temp = TempDir::new().unwrap();
        let db_path = temp.path().join("history.db");
        fs::write(&db_path, [0x5a; 4096]).unwrap();

        let store = HistoryStore::open(&db_path).unwrap();
        store.insert(&sample_entry("job-1", 1000)).unwrap();

        assert_eq!(store.list(10).unwrap().len(), 1);
        assert_eq!(
            fs::read(temp.path().join("history.db.corrupt")).unwrap(),
            [0x5a; 4096]
        );
    }

    #[test]
    fn truncated_database_is_replaced() {
        let temp = TempDir::new().unwrap();
        let db_path = temp.path().join("history.db");
        drop(HistoryStore::open(&db_path).unwrap());
        let bytes = fs::read(&db_path).unwrap();
        fs::write(&db_path, &bytes[..bytes.len() / 2]).unwrap();

        let store = HistoryStore::open(&db_path).unwrap();
        store.insert(&sample_entry("job-1", 1000)).unwrap();
        assert_eq!(store.list(10).unwrap().len(), 1);
    }

    #[test]
    fn other_open_errors_leave_the_database_alone() {
        let temp = TempDir::new().unwrap();
        let db_path = temp.path().join("history.db");
        fs::create_dir(&db_path).unwrap();

        assert!(HistoryStore::open(&db_path).is_err());
        assert!(db_path.is_dir());
    }
}
