//! SQLite access. One connection behind a mutex: the app is single-user and every query is
//! sub-millisecond, so a pool would be ceremony.
//!
//! shortcut: blocking rusqlite calls run on the axum worker thread; swap to `spawn_blocking`
//! with a real pool if a query ever grows past a few ms.

use std::path::Path;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use argon2::PasswordHasher;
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
        migrate(&conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn with<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T> {
        let conn = self.conn.lock().unwrap();
        Ok(f(&conn)?)
    }

    /// One mutex, one transaction: the whole closure commits or rolls back. `with` re-locks per
    /// call, so several `with`s can never be atomic no matter what the caller believes.
    pub fn tx<T, E: From<rusqlite::Error>>(
        &self,
        f: impl FnOnce(&rusqlite::Transaction<'_>) -> Result<T, E>,
    ) -> Result<T, E> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().map_err(E::from)?;
        let out = f(&tx)?;
        tx.commit().map_err(E::from)?;
        Ok(out)
    }

    pub fn ensure_owner(&self, tg_id: i64) -> Result<()> {
        self.with(|c| {
            // id = tg_id: account ids are the auth principal, so data rows can reference them.
            c.execute(
                "INSERT INTO users (id, tg_id, name, role, created_at)
                 VALUES (?1, ?1, 'owner', 'owner', ?2)
                 ON CONFLICT(tg_id) DO UPDATE SET role='owner'",
                rusqlite::params![tg_id, now()],
            )?;
            Ok(())
        })
    }

    /// Hash the owner's password once when both env values are set; later boots leave it alone.
    pub fn seed_owner_password(
        &self,
        owner_id: i64,
        email: Option<&str>,
        password: Option<&str>,
    ) -> Result<()> {
        let (Some(email), Some(password)) = (email, password) else {
            return Ok(());
        };
        let existing: Option<String> = self.with(|c| {
            c.query_row(
                "SELECT pass_hash FROM users WHERE id = ?1",
                [owner_id],
                |r| r.get::<_, Option<String>>(0),
            )
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                other => Err(other),
            })
        })?;
        if existing.is_some() {
            return Ok(());
        }
        let mut salt_bytes = [0u8; 16];
        rand::RngCore::fill_bytes(&mut rand::rng(), &mut salt_bytes);
        let salt = argon2::password_hash::SaltString::encode_b64(&salt_bytes)
            .map_err(|e| anyhow::anyhow!("salt: {e}"))?;
        let params = argon2::Params::new(19456, 2, 1, None)
            .map_err(|e| anyhow::anyhow!("argon2 params: {e}"))?;
        let argon2 = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
        let hash = argon2
            .hash_password(password.as_bytes(), &salt)
            .map_err(|e| anyhow::anyhow!("argon2: {e}"))?
            .to_string();
        self.with(|c| {
            c.execute(
                "UPDATE users SET email = ?1, pass_hash = ?2 WHERE id = ?3",
                rusqlite::params![email, hash, owner_id],
            )?;
            Ok(())
        })
    }

    pub fn user_exists(&self, user_id: i64) -> Result<bool> {
        self.with(|c| {
            c.query_row(
                "SELECT 1 FROM users WHERE id = ?1",
                [user_id],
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

/// Server-assigned epoch milliseconds for sync metadata. Never a phone clock.
pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Forward-only migrations, one file per `user_version`. Each step and its version bump commit
/// together, so a failed step leaves both the schema and the version untouched.
const MIGRATIONS: &[&str] = &[
    include_str!("../../../infra/migrations/0001_multi_user.sql"),
    include_str!("../../../infra/migrations/0002_sessions_snapshots.sql"),
    include_str!("../../../infra/migrations/0003_sync.sql"),
    include_str!("../../../infra/migrations/0004_plan_multi.sql"),
    include_str!("../../../infra/migrations/0005_receipt_confidence.sql"),
    include_str!("../../../infra/migrations/0006_invites_kind.sql"),
];

fn migrate(conn: &Connection) -> Result<()> {
    let mut version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate() {
        let step = i as i64 + 1;
        if step <= version {
            continue;
        }
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", step)?;
        tx.commit()?;
        version = step;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_run_once_and_keys_are_per_user() {
        let path = std::env::temp_dir().join(format!(
            "cooker-db-test-{}-{}.db",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap()
        ));
        {
            let db = Db::open(&path).unwrap();
            db.ensure_owner(1).unwrap();
            db.seed_owner_password(1, Some("owner@example.com"), Some("secret")).unwrap();
            let first: String = db
                .with(|c| c.query_row("SELECT pass_hash FROM users WHERE id = 1", [], |r| r.get(0)))
                .unwrap();
            db.seed_owner_password(1, Some("owner@example.com"), Some("other")).unwrap();
            db.with(|c| {
                let hash: String =
                    c.query_row("SELECT pass_hash FROM users WHERE id = 1", [], |r| r.get(0))?;
                assert_eq!(hash, first, "second seed must not rehash");
                assert!(hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"));
                assert!(argon2::PasswordHash::new(&hash).is_ok());
                c.execute(
                    "INSERT INTO users (id, email, created_at) VALUES (2, 'a@b.c', 'x')",
                    [],
                )?;
                assert!(
                    c.execute(
                        "INSERT INTO users (id, email, created_at) VALUES (3, 'OWNER@EXAMPLE.COM', 'x')",
                        [],
                    )
                    .is_err(),
                    "email uniqueness must be case-insensitive"
                );
                c.execute(
                    "INSERT INTO plan (user_id, day, slug, portions)
                     VALUES (1, '2026-01-01', 'a', 1), (2, '2026-01-01', 'b', 1)",
                    [],
                )?;
                c.execute(
                    "INSERT INTO pantry (user_id, name, norm, updated_at)
                     VALUES (1, 'Milk', 'milk', 'x'), (2, 'Milk', 'milk', 'x')",
                    [],
                )?;
                let v: i64 = c.pragma_query_value(None, "user_version", |r| r.get(0))?;
                assert_eq!(v, 6);
                assert!(c
                    .query_row("SELECT 1 FROM sessions LIMIT 1", [], |r| r.get::<_, i64>(0))
                    .is_err(), "sessions table exists but is empty");
                assert!(c
                    .query_row("SELECT 1 FROM snapshots LIMIT 1", [], |r| r.get::<_, i64>(0))
                    .is_err(), "snapshots table exists but is empty");
                Ok(())
            })
            .unwrap();
        }
        // Second boot: the runner must not touch the schema again.
        let db = Db::open(&path).unwrap();
        db.with(|c| {
            let v: i64 = c.pragma_query_value(None, "user_version", |r| r.get(0))?;
            assert_eq!(v, 6);
            assert_eq!(
                c.query_row("SELECT COUNT(*) FROM plan", [], |r| r.get::<_, i64>(0))?,
                2
            );
            Ok(())
        })
        .unwrap();
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{}", path.display(), suffix));
        }
    }
}

pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}
