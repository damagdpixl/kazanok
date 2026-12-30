//! Whole-state snapshot backup (1.0): the client uploads its JSON, the server keeps the newest
//! three files per user under `<data>/snapshots/<user>/` and mirrors them in the `snapshots` table.
//!
//! A body may be gzip (magic-sniffed, not header-sniffed) so a phone on a slow link sends less.
//! Files are stored exactly as uploaded; `latest` gunzips on the way out so the client always
//! reads plain JSON.

use std::io::Read;
use std::path::PathBuf;

use axum::{
    body::Bytes,
    extract::{Extension, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use rusqlite::params;
use serde_json::{json, Value};

use crate::api::{ApiErr, St, UserId};
use crate::db::now;

/// Upload cap on the wire (`DefaultBodyLimit` on the route enforces it before buffering).
pub const MAX_BODY: usize = 2 * 1024 * 1024;
/// Cap after gunzip: a 2 MB gzip bomb must not become gigabytes of RAM.
const MAX_JSON: usize = 16 * 1024 * 1024;
const KEEP: i64 = 3;

fn dir(cfg: &crate::config::Config, user: i64) -> PathBuf {
    cfg.data_dir.join("snapshots").join(user.to_string())
}

fn gunzip(raw: &[u8]) -> Result<Vec<u8>, ApiErr> {
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(raw)
        .take(MAX_JSON as u64 + 1)
        .read_to_end(&mut out)
        .map_err(|e| ApiErr(StatusCode::BAD_REQUEST, format!("gzip: {e}")))?;
    if out.len() > MAX_JSON {
        return Err(ApiErr(
            StatusCode::PAYLOAD_TOO_LARGE,
            "snapshot over 16 MB after gunzip".into(),
        ));
    }
    Ok(out)
}

pub async fn create(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
    body: Bytes,
) -> Result<Json<Value>, ApiErr> {
    if body.len() > MAX_BODY {
        return Err(ApiErr(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!("snapshot body over {MAX_BODY} bytes"),
        ));
    }
    let gzip = body.starts_with(&[0x1f, 0x8b]);
    let parsed = if gzip {
        gunzip(&body)?
    } else {
        body.to_vec()
    };
    serde_json::from_slice::<Value>(&parsed)
        .map_err(|e| ApiErr(StatusCode::BAD_REQUEST, format!("body is not JSON: {e}")))?;

    let dir = dir(&st.cfg, uid.0);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| ApiErr(StatusCode::INTERNAL_SERVER_ERROR, format!("snapshot dir: {e}")))?;
    // Microseconds keep two uploads in the same second from sharing a filename.
    let name = format!(
        "{}.json{}",
        chrono::Local::now().format("%Y%m%dT%H%M%S%.6f"),
        if gzip { ".gz" } else { "" }
    );
    let path = dir.join(&name);
    tokio::fs::write(&path, &body)
        .await
        .map_err(|e| ApiErr(StatusCode::INTERNAL_SERVER_ERROR, format!("snapshot write: {e}")))?;

    let created_at = now();
    let bytes = body.len() as i64;
    let stored = path.to_string_lossy().to_string();
    let old = st.db.with(|c| {
        store_snapshot_row(c, uid.0, &stored, bytes, gzip, &created_at)
    })?;
    // Files leave only after the commit: a failed commit keeps rows and files together.
    for p in &old {
        if let Err(e) = std::fs::remove_file(p) {
            eprintln!("snapshot: could not remove old backup {p}: {e}");
        }
    }

    Ok(Json(
        json!({ "created_at": created_at, "bytes": bytes, "gzip": gzip }),
    ))
}

/// Insert the snapshot row, delete rows past the retention window and return the old file paths.
/// The caller unlinks them after this transaction commits.
fn store_snapshot_row(
    c: &rusqlite::Connection,
    user: i64,
    stored: &str,
    bytes: i64,
    gzip: bool,
    created_at: &str,
) -> rusqlite::Result<Vec<String>> {
    let tx = c.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO snapshots (user_id, path, bytes, gzip, created_at) VALUES (?1,?2,?3,?4,?5)",
        params![user, stored, bytes, gzip as i64, created_at],
    )?;
    let old: Vec<String> = {
        let mut q = tx.prepare(
            "SELECT path FROM snapshots WHERE user_id = ?1 AND id NOT IN
               (SELECT id FROM snapshots WHERE user_id = ?1 ORDER BY id DESC LIMIT ?2)",
        )?;
        let rows = q.query_map(params![user, KEEP], |r| r.get::<_, String>(0))?;
        rows.filter_map(|r| r.ok()).collect()
    };
    tx.execute(
        "DELETE FROM snapshots WHERE user_id = ?1 AND id NOT IN
           (SELECT id FROM snapshots WHERE user_id = ?1 ORDER BY id DESC LIMIT ?2)",
        params![user, KEEP],
    )?;
    tx.commit()?;
    Ok(old)
}

pub async fn latest(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
) -> Result<Response, ApiErr> {
    let row: Option<(String, i64)> = st.db.with(|c| {
        c.query_row(
            "SELECT path, gzip FROM snapshots WHERE user_id = ?1 ORDER BY id DESC LIMIT 1",
            [uid.0],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(other),
        })
    })?;
    let Some((path, gzip)) = row else {
        return Err(ApiErr(StatusCode::NOT_FOUND, "no snapshot".into()));
    };
    let raw = tokio::fs::read(&path)
        .await
        .map_err(|e| ApiErr(StatusCode::NOT_FOUND, format!("snapshot file: {e}")))?;
    let bytes = if gzip == 1 {
        gunzip(&raw).map_err(|e| ApiErr(StatusCode::INTERNAL_SERVER_ERROR, e.1))?
    } else {
        raw
    };
    Ok((
        [
            (header::CONTENT_TYPE, "application/json"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        bytes,
    )
        .into_response())
}

pub async fn list(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
) -> Result<Json<Value>, ApiErr> {
    let rows = st.db.with(|c| {
        let mut q = c.prepare(
            "SELECT created_at, bytes FROM snapshots WHERE user_id = ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = q.query_map(params![uid.0, KEEP], |r| {
            Ok(json!({
                "created_at": r.get::<_, String>(0)?,
                "bytes": r.get::<_, i64>(1)?,
            }))
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })?;
    Ok(Json(Value::Array(rows)))
}

#[cfg(test)]
mod tests {
    use super::*;

    // T-034: old snapshot files survive a failed commit; only a committed row drops them.
    #[test]
    fn failed_commit_keeps_old_snapshot_files() {
        let dir = std::env::temp_dir().join(format!(
            "cooker-snapshot-test-{}-{}",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let conn = rusqlite::Connection::open(dir.join("t.db")).unwrap();
        // A deferred foreign key lets the INSERT succeed and fails exactly at COMMIT.
        conn.execute_batch(
            "PRAGMA foreign_keys=ON;
             CREATE TABLE users (id INTEGER PRIMARY KEY);
             INSERT INTO users (id) VALUES (7);
             CREATE TABLE snapshots (
               id INTEGER PRIMARY KEY AUTOINCREMENT,
               user_id INTEGER NOT NULL REFERENCES users(id) DEFERRABLE INITIALLY DEFERRED,
               path TEXT NOT NULL,
               bytes INTEGER NOT NULL,
               gzip INTEGER NOT NULL DEFAULT 0,
               created_at TEXT NOT NULL
             );",
        )
        .unwrap();
        let mut old_paths = Vec::new();
        for i in 0..3 {
            let p = dir.join(format!("old{i}.json"));
            std::fs::write(&p, b"{}").unwrap();
            conn.execute(
                "INSERT INTO snapshots (user_id, path, bytes, gzip, created_at) VALUES (7,?1,2,0,'x')",
                params![p.to_string_lossy()],
            )
            .unwrap();
            old_paths.push(p);
        }
        // user 99 does not exist: the deferred FK aborts the COMMIT.
        let res = store_snapshot_row(&conn, 99, "/tmp/new.json", 2, false, "x");
        assert!(res.is_err(), "commit must fail on the deferred foreign key");
        for p in &old_paths {
            assert!(
                p.exists(),
                "a failed commit must not remove old snapshot files"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    // T-034 success path: old paths are returned only after commit and still exist until unlinked.
    #[test]
    fn committed_snapshot_returns_old_paths_for_caller_cleanup() {
        let dir = std::env::temp_dir().join(format!(
            "cooker-snapshot-ok-{}-{}",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let conn = rusqlite::Connection::open(dir.join("t.db")).unwrap();
        conn.execute_batch(
            "CREATE TABLE snapshots (
               id INTEGER PRIMARY KEY AUTOINCREMENT,
               user_id INTEGER NOT NULL,
               path TEXT NOT NULL,
               bytes INTEGER NOT NULL,
               gzip INTEGER NOT NULL DEFAULT 0,
               created_at TEXT NOT NULL
             );",
        )
        .unwrap();
        let mut old_paths = Vec::new();
        for i in 0..3 {
            let p = dir.join(format!("old{i}.json"));
            std::fs::write(&p, b"{}").unwrap();
            conn.execute(
                "INSERT INTO snapshots (user_id, path, bytes, gzip, created_at) VALUES (7,?1,2,0,'x')",
                params![p.to_string_lossy()],
            )
            .unwrap();
            old_paths.push(p);
        }
        let old = store_snapshot_row(&conn, 7, "/tmp/new.json", 2, false, "x").unwrap();
        assert_eq!(old.len(), 1);
        assert_eq!(old[0], old_paths[0].to_string_lossy());
        assert!(old_paths[0].exists(), "unlinking is the caller's post-commit job");
        std::fs::remove_file(&old[0]).unwrap();
        assert!(!old_paths[0].exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
