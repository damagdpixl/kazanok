//! SQLite access. One connection behind a mutex: the app is single-user and every query is
//! sub-millisecond, so a pool would be ceremony.
//!
//! shortcut: blocking rusqlite calls run on the axum worker thread; swap to `spawn_blocking`
//! with a real pool if a query ever grows past a few ms.

use std::path::Path;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use rusqlite::Connection;

#[derive(Clone)]
pub struct Db {
    conn: Arc<Mutex<Connection>>,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA busy_timeout=5000; PRAGMA foreign_keys=ON;",
        )?;
        conn.execute_batch(include_str!("../../../infra/schema.sql"))?;
        conn.execute_batch(
            "INSERT INTO schema_version(version) SELECT 1
             WHERE NOT EXISTS (SELECT 1 FROM schema_version);",
        )?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn with<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T> {
        let conn = self.conn.lock().unwrap();
        Ok(f(&conn)?)
    }

    pub fn ensure_owner(&self, tg_id: i64) -> Result<()> {
        self.with(|c| {
            c.execute(
                "INSERT INTO users (tg_id, name, role, created_at) VALUES (?1, 'owner', 'owner', ?2)
                 ON CONFLICT(tg_id) DO UPDATE SET role='owner'",
                rusqlite::params![tg_id, now()],
            )?;
            Ok(())
        })
    }

    pub fn user_exists(&self, tg_id: i64) -> Result<bool> {
        self.with(|c| {
            c.query_row(
                "SELECT 1 FROM users WHERE tg_id = ?1",
                [tg_id],
                |r| r.get::<_, i64>(0),
            )
            .map(|_| true)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(false),
                other => Err(other),
            })
        })
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        self.with(|c| {
            c.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
                r.get::<_, String>(0)
            })
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                other => Err(other),
            })
        })
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.with(|c| {
            c.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                rusqlite::params![key, value],
            )?;
            Ok(())
        })
    }
}

pub fn now() -> String {
    chrono::Local::now().to_rfc3339()
}

pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}
