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
    st.db.with(|c| {
        let tx = c.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO snapshots (user_id, path, bytes, gzip, created_at) VALUES (?1,?2,?3,?4,?5)",
            params![uid.0, stored, bytes, gzip as i64, created_at],
        )?;
        let old: Vec<String> = {
            let mut q = tx.prepare(
                "SELECT path FROM snapshots WHERE user_id = ?1 AND id NOT IN
                   (SELECT id FROM snapshots WHERE user_id = ?1 ORDER BY id DESC LIMIT ?2)",
            )?;
            let rows = q.query_map(params![uid.0, KEEP], |r| r.get::<_, String>(0))?;
            rows.filter_map(|r| r.ok()).collect()
        };
        tx.execute(
            "DELETE FROM snapshots WHERE user_id = ?1 AND id NOT IN
               (SELECT id FROM snapshots WHERE user_id = ?1 ORDER BY id DESC LIMIT ?2)",
            params![uid.0, KEEP],
        )?;
        // Files leave inside the transaction: a failed commit keeps rows and files together.
        for p in &old {
            let _ = std::fs::remove_file(p);
        }
        tx.commit()?;
        Ok(())
    })?;

    Ok(Json(
        json!({ "created_at": created_at, "bytes": bytes, "gzip": gzip }),
    ))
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
