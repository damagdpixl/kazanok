//! Dish photos: upload → the Python sidecar normalises to 640×480 WebP → the file lands under
//! `<data>/photos/<hash>.webp` and a row in `recipe_photos` points at it.
//!
//! The sidecar does the pixel work on purpose: Rust would need an image codec plus a resize path
//! for the same result, and the OCR container already ships Pillow.

use anyhow::{Context, Result};
use rusqlite::params;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::config::Config;
use crate::db::Db;

/// Public URL path served by `GET /photos/{name}`.
fn url_for(name: &str) -> String {
    format!("/photos/{name}")
}

pub fn photos_dir(cfg: &Config) -> std::path::PathBuf {
    cfg.data_dir.join("photos")
}

/// Sends the raw upload to the sidecar and returns the normalised WebP bytes.
pub async fn normalise(http: &reqwest::Client, cfg: &Config, bytes: Vec<u8>) -> Result<Vec<u8>> {
    let url = format!("{}/photo", cfg.ocr_url.trim_end_matches('/'));
    let resp = http
        .post(&url)
        .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
        .body(bytes)
        .timeout(std::time::Duration::from_secs(60))
        .send()
        .await
        .with_context(|| format!("photo sidecar unreachable at {url}"))?;
    if !resp.status().is_success() {
        let code = resp.status();
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("photo normalise failed ({code}): {body}");
    }
    Ok(resp.bytes().await?.to_vec())
}

/// Stores a normalised photo for a recipe. The first photo of a recipe becomes the primary one.
pub fn store(db: &Db, cfg: &Config, slug: &str, webp: &[u8], uploaded_by: i64) -> Result<Value> {
    let exists: bool = db.with(|c| {
        c.query_row("SELECT 1 FROM recipes WHERE slug = ?1", [slug], |_| Ok(()))
            .map(|_| true)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(false),
                other => Err(other),
            })
    })?;
    if !exists {
        anyhow::bail!("no such recipe");
    }

    let dir = photos_dir(cfg);
    std::fs::create_dir_all(&dir)?;
    // Full sha256: two recipes sharing identical bytes share the file, so deleting one photo
    // must not unlink a blob another row still points at.
    let name = format!("{}.webp", hex::encode(Sha256::digest(webp)));
    let path = dir.join(&name);
    std::fs::write(&path, webp)?;

    let id: i64 = db.with(|c| {
        let has_primary: bool = c
            .query_row(
                "SELECT 1 FROM recipe_photos WHERE recipe_id = ?1 AND is_primary = 1",
                [slug],
                |_| Ok(()),
            )
            .map(|_| true)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(false),
                other => Err(other),
            })?;
        c.execute(
            "INSERT INTO recipe_photos(recipe_id, path, bytes, is_primary, uploaded_by, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, datetime('now'))",
            params![slug, url_for(&name), webp.len() as i64, if has_primary { 0 } else { 1 }, uploaded_by],
        )?;
        Ok(c.last_insert_rowid())
    })?;

    Ok(json!({ "id": id, "slug": slug, "photo": url_for(&name), "bytes": webp.len() }))
}

/// Deletes one photo row and its file; promotes the newest remaining photo when the primary goes.
pub fn delete(db: &Db, cfg: &Config, slug: &str, id: i64) -> Result<bool> {
    let row: Option<(String, i64)> = db.with(|c| {
        c.query_row(
            "SELECT path, is_primary FROM recipe_photos WHERE id = ?1 AND recipe_id = ?2",
            params![id, slug],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(other),
        })
    })?;
    let Some((path, was_primary)) = row else {
        return Ok(false);
    };
    db.with(|c| {
        c.execute("DELETE FROM recipe_photos WHERE id = ?1", [id])?;
        Ok(())
    })?;
    // Another recipe can point at the same content-addressed blob; only the last row unlinks it.
    let still_used: bool = db.with(|c| {
        c.query_row("SELECT 1 FROM recipe_photos WHERE path = ?1 LIMIT 1", [&path], |_| {
            Ok(())
        })
        .map(|_| true)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(false),
            other => Err(other),
        })
    })?;
    if !still_used {
        if let Some(name) = path.rsplit('/').next() {
            let _ = std::fs::remove_file(photos_dir(cfg).join(name));
        }
    }
    if was_primary == 1 {
        db.with(|c| {
            c.execute(
                "UPDATE recipe_photos SET is_primary = 1
                 WHERE id = (SELECT id FROM recipe_photos WHERE recipe_id = ?1
                             ORDER BY created_at DESC LIMIT 1)",
                [slug],
            )?;
            Ok(())
        })?;
    }
    Ok(true)
}

/// The photo to show for a recipe: primary first, then newest.
/// Same lookup, but also returns the row id so the client can delete that exact photo.
pub fn primary_with_id(db: &Db, slug: &str) -> Result<(Option<String>, Option<i64>)> {
    db.with(|c| {
        let row = c
            .query_row(
                "SELECT path, id FROM recipe_photos WHERE recipe_id = ?1
                 ORDER BY is_primary DESC, created_at DESC LIMIT 1",
                [slug],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
            )
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                other => Err(other),
            })?;
        Ok(match row {
            Some((p, i)) => (Some(p), Some(i)),
            None => (None, None),
        })
    })
}
