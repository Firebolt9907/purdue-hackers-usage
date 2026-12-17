use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use phtt_core::{Agent, UsageRecord};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Read position of one session file. `offset` always sits just past a complete line.
#[derive(Debug, Clone, PartialEq)]
pub struct FileRow {
    pub agent: Agent,
    pub size: u64,
    pub mtime_ns: i64,
    pub inode: u64,
    pub offset: u64,
    pub state: Value,
}

/// A queued record exactly as it will be sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboxRow {
    pub event_id: String,
    pub record_json: String,
}

/// Cumulative reading statistics per agent, the input of source health.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentStats {
    /// Files read at least partly (files skipped by the backfill cutoff do not count).
    pub files_read: u64,
    pub lines: u64,
    pub records: u64,
    pub last_event_ms: Option<i64>,
    /// Short reason of the last failed scan, cleared by a clean one. Never a path.
    pub error: Option<String>,
}

/// Outcome of a compare-and-swap commit of one file's progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Commit {
    /// Offset, state and records were stored; the count is how many outbox rows changed.
    Stored(usize),
    /// Another collector process moved this file first. Nothing was written.
    Conflict,
}

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Store> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let conn = Connection::open(path).context("cannot open state.db")?;
        conn.busy_timeout(Duration::from_secs(10))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS files(
                path TEXT PRIMARY KEY, agent TEXT NOT NULL, size INTEGER NOT NULL,
                mtime_ns INTEGER NOT NULL, inode INTEGER NOT NULL, offset INTEGER NOT NULL,
                state_json TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS outbox(
                event_id TEXT PRIMARY KEY, record_json TEXT NOT NULL, ts_ms INTEGER NOT NULL,
                agent TEXT NOT NULL, dirty INTEGER NOT NULL);
             CREATE INDEX IF NOT EXISTS outbox_dirty ON outbox(dirty, ts_ms);
             CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);",
        )?;
        Ok(Store { conn })
    }

    pub fn file(&self, path: &str) -> Result<Option<FileRow>> {
        self.conn
            .query_row(
                "SELECT agent, size, mtime_ns, inode, offset, state_json FROM files WHERE path = ?1",
                [path],
                |row| {
                    let agent: String = row.get(0)?;
                    let state: String = row.get(5)?;
                    Ok((agent, row.get::<_, i64>(1)?, row.get(2)?, row.get::<_, i64>(3)?, row.get::<_, i64>(4)?, state))
                },
            )
            .optional()?
            .map(|(agent, size, mtime_ns, inode, offset, state)| {
                Ok(FileRow {
                    agent: Agent::from_slug(&agent).context("unknown agent in state.db")?,
                    size: size as u64,
                    mtime_ns,
                    inode: inode as u64,
                    offset: offset as u64,
                    state: serde_json::from_str(&state).unwrap_or(Value::Null),
                })
            })
            .transpose()
    }

    /// Stores a file's new position, its parser state, and the records read up to it in one
    /// transaction, but only if the stored offset is still `expected` (`None`: no row yet).
    pub fn commit_file(
        &mut self,
        path: &str,
        expected: Option<u64>,
        row: &FileRow,
        records: &[UsageRecord],
    ) -> Result<Commit> {
        let tx = self.conn.transaction()?;
        let current: Option<i64> = tx
            .query_row("SELECT offset FROM files WHERE path = ?1", [path], |r| {
                r.get(0)
            })
            .optional()?;
        if current.map(|o| o as u64) != expected {
            return Ok(Commit::Conflict);
        }
        tx.execute(
            "INSERT INTO files(path, agent, size, mtime_ns, inode, offset, state_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(path) DO UPDATE SET agent = excluded.agent, size = excluded.size,
                mtime_ns = excluded.mtime_ns, inode = excluded.inode, offset = excluded.offset,
                state_json = excluded.state_json",
            params![
                path,
                row.agent.slug(),
                row.size as i64,
                row.mtime_ns,
                row.inode as i64,
                row.offset as i64,
                row.state.to_string()
            ],
        )?;
        let mut changed = 0;
        {
            let mut upsert = tx.prepare_cached(
                "INSERT INTO outbox(event_id, record_json, ts_ms, agent, dirty)
                 VALUES (?1, ?2, ?3, ?4, 1)
                 ON CONFLICT(event_id) DO UPDATE SET record_json = excluded.record_json,
                    ts_ms = excluded.ts_ms, agent = excluded.agent, dirty = 1
                 WHERE outbox.record_json != excluded.record_json",
            )?;
            for record in records {
                let json = serde_json::to_string(record)?;
                changed += upsert.execute(params![
                    record.event_id,
                    json,
                    record.ts_ms,
                    record.agent.slug()
                ])?;
            }
        }
        tx.commit()?;
        Ok(Commit::Stored(changed))
    }

    /// Queued records not yet acknowledged by the server, oldest first.
    pub fn dirty_batch(&self, limit: usize) -> Result<Vec<OutboxRow>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT event_id, record_json FROM outbox WHERE dirty = 1 ORDER BY ts_ms, event_id LIMIT ?1",
        )?;
        let rows = stmt
            .query_map([limit as i64], |r| {
                Ok(OutboxRow {
                    event_id: r.get(0)?,
                    record_json: r.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Marks sent rows clean, unless a correction replaced a row while it was in flight.
    pub fn mark_clean(&mut self, rows: &[OutboxRow]) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare_cached(
                "UPDATE outbox SET dirty = 0 WHERE event_id = ?1 AND record_json = ?2",
            )?;
            for row in rows {
                stmt.execute(params![row.event_id, row.record_json])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn pending(&self) -> Result<u64> {
        let n: i64 =
            self.conn
                .query_row("SELECT COUNT(*) FROM outbox WHERE dirty = 1", [], |r| {
                    r.get(0)
                })?;
        Ok(n as u64)
    }

    /// Drops acknowledged rows older than `before_ms`. A later correction of such an event is
    /// simply sent again, which the server treats as a replace.
    pub fn prune_clean(&self, before_ms: i64) -> Result<usize> {
        Ok(self.conn.execute(
            "DELETE FROM outbox WHERE dirty = 0 AND ts_ms < ?1",
            [before_ms],
        )?)
    }

    pub fn meta(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
            .optional()?)
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO meta(key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [key, value],
        )?;
        Ok(())
    }

    pub fn delete_meta(&self, key: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM meta WHERE key = ?1", [key])?;
        Ok(())
    }

    pub fn revoked(&self) -> Result<bool> {
        Ok(self.meta(META_REVOKED)?.as_deref() == Some("true"))
    }

    pub fn set_revoked(&self, revoked: bool) -> Result<()> {
        if revoked {
            self.set_meta(META_REVOKED, "true")
        } else {
            self.delete_meta(META_REVOKED)
        }
    }

    pub fn last_upload_ms(&self) -> Result<Option<i64>> {
        Ok(self.meta(META_LAST_UPLOAD)?.and_then(|v| v.parse().ok()))
    }

    pub fn set_last_upload_ms(&self, ms: i64) -> Result<()> {
        self.set_meta(META_LAST_UPLOAD, &ms.to_string())
    }

    pub fn stats(&self, agent: Agent) -> Result<AgentStats> {
        Ok(self
            .meta(&stats_key(agent))?
            .and_then(|v| serde_json::from_str(&v).ok())
            .unwrap_or_default())
    }

    pub fn set_stats(&self, agent: Agent, stats: &AgentStats) -> Result<()> {
        self.set_meta(&stats_key(agent), &serde_json::to_string(stats)?)
    }

    pub fn tracked_files(&self, agent: Agent) -> Result<u64> {
        let n: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM files WHERE agent = ?1",
            [agent.slug()],
            |r| r.get(0),
        )?;
        Ok(n as u64)
    }
}

const META_REVOKED: &str = "revoked";
const META_LAST_UPLOAD: &str = "last_upload_ms";

fn stats_key(agent: Agent) -> String {
    format!("stats.{}", agent.slug())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, ts: i64, input: u64) -> UsageRecord {
        let mut r = UsageRecord::new(Agent::Codex, id, ts);
        r.input = Some(input);
        r
    }

    fn row(offset: u64) -> FileRow {
        FileRow {
            agent: Agent::Codex,
            size: offset,
            mtime_ns: 1,
            inode: 1,
            offset,
            state: Value::Null,
        }
    }

    #[test]
    fn outbox_upsert_marks_only_changed_rows_dirty() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(&dir.path().join("s.db")).unwrap();
        let first = [record("a", 2, 1), record("b", 1, 1)];
        assert_eq!(
            store.commit_file("f", None, &row(10), &first).unwrap(),
            Commit::Stored(2)
        );
        let batch = store.dirty_batch(10).unwrap();
        assert_eq!(batch.len(), 2);
        assert!(
            batch[0].record_json.contains(&first[1].event_id),
            "oldest first"
        );
        store.mark_clean(&batch).unwrap();
        assert_eq!(store.pending().unwrap(), 0);

        let again = [record("a", 2, 1), record("b", 1, 5)];
        assert_eq!(
            store.commit_file("f", Some(10), &row(20), &again).unwrap(),
            Commit::Stored(1)
        );
        let batch = store.dirty_batch(10).unwrap();
        assert_eq!(batch.len(), 1, "only the corrected record is re-sent");
        assert!(batch[0].record_json.contains("\"input\":5"));
    }

    #[test]
    fn correction_during_upload_stays_dirty() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(&dir.path().join("s.db")).unwrap();
        store
            .commit_file("f", None, &row(1), &[record("a", 1, 1)])
            .unwrap();
        let in_flight = store.dirty_batch(10).unwrap();
        store
            .commit_file("f", Some(1), &row(2), &[record("a", 1, 9)])
            .unwrap();
        store.mark_clean(&in_flight).unwrap();
        assert_eq!(store.pending().unwrap(), 1);
    }

    #[test]
    fn commit_is_compare_and_swap_on_offset() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(&dir.path().join("s.db")).unwrap();
        store.commit_file("f", None, &row(10), &[]).unwrap();
        let stale = store
            .commit_file("f", None, &row(5), &[record("x", 1, 1)])
            .unwrap();
        assert_eq!(stale, Commit::Conflict);
        assert_eq!(store.file("f").unwrap().unwrap().offset, 10);
        assert_eq!(
            store.pending().unwrap(),
            0,
            "a conflicting commit writes no records"
        );
    }
}
