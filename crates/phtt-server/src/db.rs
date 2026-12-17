use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use anyhow::{Context, Result};
use rusqlite::Connection;

use crate::error::ApiError;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS users(id TEXT PRIMARY KEY, name TEXT, handle TEXT UNIQUE,
    public INTEGER NOT NULL DEFAULT 0, created_ms INTEGER);
CREATE TABLE IF NOT EXISTS devices(id TEXT PRIMARY KEY, user_id TEXT REFERENCES users ON DELETE CASCADE,
    name TEXT, platform TEXT, cli_version TEXT, token_hash TEXT UNIQUE, created_ms INTEGER,
    last_seen_ms INTEGER, revoked INTEGER DEFAULT 0, nickname TEXT);
CREATE TABLE IF NOT EXISTS usage(device_id TEXT REFERENCES devices ON DELETE CASCADE, event_id TEXT,
    ts_ms INTEGER, agent TEXT, host TEXT, provider TEXT, model TEXT, input INTEGER, output INTEGER,
    cache_read INTEGER, cache_write INTEGER, reasoning INTEGER, PRIMARY KEY (device_id, event_id));
CREATE TABLE IF NOT EXISTS sources(device_id TEXT REFERENCES devices ON DELETE CASCADE, agent TEXT,
    state TEXT, last_event_ms INTEGER, detail TEXT, updated_ms INTEGER, PRIMARY KEY (device_id, agent));
CREATE TABLE IF NOT EXISTS sessions(token_hash TEXT PRIMARY KEY,
    user_id TEXT REFERENCES users ON DELETE CASCADE, expires_ms INTEGER);
CREATE INDEX IF NOT EXISTS usage_ts ON usage(ts_ms);
CREATE INDEX IF NOT EXISTS usage_device_ts ON usage(device_id, ts_ms);
CREATE INDEX IF NOT EXISTS devices_user ON devices(user_id);
CREATE INDEX IF NOT EXISTS sessions_user ON sessions(user_id);
";

/// Brings databases created by older servers up to the current schema.
fn migrate(conn: &Connection) -> Result<()> {
    let has_nickname = conn
        .prepare("SELECT 1 FROM pragma_table_info('devices') WHERE name = 'nickname'")?
        .exists([])?;
    if !has_nickname {
        conn.execute_batch("ALTER TABLE devices ADD COLUMN nickname TEXT")?;
    }
    Ok(())
}

/// A small fixed pool of SQLite connections. Blocking work runs on tokio's blocking threads.
#[derive(Clone)]
pub struct Db {
    inner: Arc<Pool>,
}

struct Pool {
    conns: Vec<Mutex<Connection>>,
    next: AtomicUsize,
}

impl Db {
    pub fn open(path: &Path, size: usize) -> Result<Db> {
        let mut conns = Vec::with_capacity(size.max(1));
        for i in 0..size.max(1) {
            let conn =
                Connection::open(path).with_context(|| format!("opening {}", path.display()))?;
            conn.busy_timeout(Duration::from_secs(5))?;
            conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA synchronous = NORMAL;")?;
            if i == 0 {
                conn.pragma_update(None, "journal_mode", "WAL")?;
                conn.execute_batch(SCHEMA).context("creating schema")?;
                migrate(&conn).context("migrating schema")?;
            }
            conns.push(Mutex::new(conn));
        }
        Ok(Db {
            inner: Arc::new(Pool {
                conns,
                next: AtomicUsize::new(0),
            }),
        })
    }

    /// Runs `f` with a connection on a blocking thread.
    pub async fn call<T, F>(&self, f: F) -> Result<T, ApiError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T, ApiError> + Send + 'static,
    {
        let pool = self.inner.clone();
        tokio::task::spawn_blocking(move || f(&mut pool.acquire()))
            .await
            .map_err(|e| ApiError::internal(anyhow::anyhow!("database task failed: {e}")))?
    }
}

impl Pool {
    fn acquire(&self) -> MutexGuard<'_, Connection> {
        let n = self.conns.len();
        let start = self.next.fetch_add(1, Ordering::Relaxed);
        for i in 0..n {
            if let Ok(guard) = self.conns[(start + i) % n].try_lock() {
                return guard;
            }
        }
        // A panic while holding a connection leaves SQLite itself consistent, so poisoning is ignored.
        self.conns[start % n]
            .lock()
            .unwrap_or_else(|p| p.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_nickname_to_a_pre_nickname_database() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.db");
        let old = Connection::open(&path).unwrap();
        old.execute_batch(
            "CREATE TABLE devices(id TEXT PRIMARY KEY, user_id TEXT, name TEXT, platform TEXT,
                cli_version TEXT, token_hash TEXT UNIQUE, created_ms INTEGER, last_seen_ms INTEGER,
                revoked INTEGER DEFAULT 0);
             INSERT INTO devices(id, name) VALUES ('dev_1', 'pal-nat186');",
        )
        .unwrap();
        drop(old);
        for _ in 0..2 {
            let db = Db::open(&path, 1).unwrap();
            let conn = db.inner.acquire();
            let (name, nick): (String, Option<String>) = conn
                .query_row(
                    "SELECT name, nickname FROM devices WHERE id = 'dev_1'",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap();
            assert_eq!((name.as_str(), nick), ("pal-nat186", None));
        }
    }
}
