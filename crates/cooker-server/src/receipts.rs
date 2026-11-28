//! Receipt pipeline: photo → OCR sidecar → draft row → editable items.
//!
//! Retention: photos and rows older than 90 days are pruned by a daily task; photos are written
//! by content hash, so the same receipt photographed twice resolves to one row.

use anyhow::{anyhow, Result};
use rusqlite::params;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;

use crate::db::{now, Db};
use crate::labels::ua_category;
use crate::AppState;

pub async fn ingest(state: &AppState, bytes: Vec<u8>, user: i64) -> Result<Value> {
    if bytes.is_empty() {
        return Err(anyhow!("empty photo"));
    }
    let hash = hex::encode(Sha256::digest(&bytes));
    if let Some(existing) = by_photo(&state.db, &hash)? {
        return Ok(existing);
    }
    let dir = state.cfg.receipts_dir();
    fs::create_dir_all(&dir)?;
    // Keep the real type: a fiscal receipt may be a photo, an e-paragon JSON or a PDF, and the
    // sidecar sniffs the content anyway — but a sensible extension makes the folder readable.
    let ext = if bytes.starts_with(b"%PDF-") {
        "pdf"
    } else if matches!(bytes.iter().find(|b| !b.is_ascii_whitespace()), Some(b'{') | Some(b'[')) {
        "json"
    } else {
        "jpg"
    };
    let path = dir.join(format!("{hash}.{ext}"));
    fs::write(&path, &bytes)?;

    let parsed = match call_ocr(state, &path).await {
        Ok(v) => v,
        Err(e) => {
            // keep the photo, let the owner type the receipt in by hand
            json!({
                "ok": true, "engine": "manual", "error": e.to_string(),
                "store": null, "day": null, "total": null, "items": []
            })
        }
    };

    let store = parsed
        .get("store")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| "НЕВІДОМО".into());
    let day = parsed
        .get("day")
        .or_else(|| parsed.get("date"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(crate::db::today);
    let total = parsed.get("total").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let engine = parsed
        .get("engine")
        .and_then(|v| v.as_str())
        .unwrap_or("manual")
        .to_string();
    let confidence = parsed.get("confidence").and_then(|v| v.as_f64());
    let qr_raw = parsed.get("qr_raw").and_then(|v| v.as_str());
    let nip = parsed.get("nip").and_then(|v| v.as_str());

    let items = parsed
        .get("items")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let id = state.db.with(|c| {
        c.execute(
            "INSERT INTO receipts (store,nip,day,total,currency,photo,qr_raw,engine,confidence,created_by,created_at)
             VALUES (?1,?2,?3,?4,'PLN',?5,?6,?7,?8,?9,?10)",
            params![
                store, nip, day, total,
                path.to_string_lossy(), qr_raw, engine, confidence, user, now()
            ],
        )?;
        Ok(c.last_insert_rowid())
    })?;

    for it in &items {
        let name = it.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if name.is_empty() {
            continue;
        }
        let cat = it
            .get("category")
            .and_then(|v| v.as_str())
            .map(ua_category)
            .unwrap_or("Інше");
        state.db.with(|c| {
            c.execute(
                "INSERT INTO receipt_items (receipt_id,name,qty,unit,price,category)
                 VALUES (?1,?2,?3,?4,?5,?6)",
                params![
                    id,
                    name,
                    it.get("qty").and_then(|v| v.as_f64()),
                    it.get("unit").and_then(|v| v.as_str()).unwrap_or("pcs"),
                    it.get("price").and_then(|v| v.as_f64()),
                    cat
                ],
            )?;
            Ok(())
        })?;
    }

    if (total - 0.0).abs() < f64::EPSILON {
        // no total from the receipt: never invent one, keep the sum of the items
        let sum: f64 = state.db.with(|c| {
            c.query_row(
                "SELECT COALESCE(SUM(COALESCE(price,0) * COALESCE(qty,1)),0) FROM receipt_items WHERE receipt_id = ?1",
                [id],
                |r| r.get::<_, f64>(0),
            )
        })?;
        if sum > 0.0 {
            state.db.with(|c| {
                c.execute("UPDATE receipts SET total = ?1 WHERE id = ?2", params![sum, id])?;
                Ok(())
            })?;
        }
    }

    get(&state.db, id)?.ok_or_else(|| anyhow!("receipt vanished after insert"))
}

async fn call_ocr(state: &AppState, path: &std::path::Path) -> Result<Value> {
    let abs = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let url = format!("{}/ocr", state.cfg.ocr_url.trim_end_matches('/'));
    let resp = state
        .http
        .post(&url)
        .json(&json!({ "image_path": abs.to_string_lossy() }))
        .timeout(std::time::Duration::from_secs(180))
        .send()
        .await
        .map_err(|e| anyhow!("OCR unreachable at {url}: {e}"))?;
    let body: Value = resp.json().await.map_err(|e| anyhow!("OCR bad JSON: {e}"))?;
    if body.get("ok").and_then(|v| v.as_bool()) != Some(true) {
        return Err(anyhow!(
            "OCR failed: {}",
            body.get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown error")
        ));
    }
    Ok(body)
}

fn by_photo(db: &Db, hash: &str) -> Result<Option<Value>> {
    let id: Option<i64> = db.with(|c| {
        c.query_row(
            "SELECT id FROM receipts WHERE photo LIKE ?1 ORDER BY id DESC LIMIT 1",
            [format!("%{hash}%")],
            |r| r.get::<_, i64>(0),
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(other),
        })
    })?;
    match id {
        Some(id) => get(db, id),
        None => Ok(None),
    }
}

pub fn get(db: &Db, id: i64) -> Result<Option<Value>> {
    let base: Option<Value> = db.with(|c| {
        c.query_row(
            "SELECT id,store,day,total,engine,confidence,created_at FROM receipts WHERE id = ?1",
            [id],
            |r| {
                Ok(json!({
                    "id": r.get::<_, i64>(0)?,
                    "store": r.get::<_, Option<String>>(1)?,
                    "day": r.get::<_, Option<String>>(2)?,
                    "total": r.get::<_, Option<f64>>(3)?,
                    "engine": r.get::<_, Option<String>>(4)?,
                    "confidence": r.get::<_, Option<f64>>(5)?,
                    "created_at": r.get::<_, Option<String>>(6)?,
                }))
            },
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(other),
        })
    })?;
    let Some(mut receipt) = base else {
        return Ok(None);
    };
    let items = items_of(db, id)?;
    receipt["items"] = Value::Array(items);
    Ok(Some(receipt))
}

fn items_of(db: &Db, id: i64) -> Result<Vec<Value>> {
    db.with(|c| {
        let mut st = c.prepare(
            "SELECT id,name,qty,price,category FROM receipt_items WHERE receipt_id = ?1 ORDER BY id",
        )?;
        let rows = st.query_map([id], |r| {
            Ok(json!({
                "id": r.get::<_, i64>(0)?,
                "name": r.get::<_, String>(1)?,
                "qty": r.get::<_, Option<f64>>(2)?,
                "price": r.get::<_, Option<f64>>(3)?,
                "category": r.get::<_, Option<String>>(4)?,
            }))
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })
}

pub fn list(db: &Db, month: Option<&str>) -> Result<Vec<Value>> {
    let ids: Vec<i64> = db.with(|c| {
        let (sql, arg) = match month {
            Some(m) => (
                "SELECT id FROM receipts WHERE day LIKE ?1 ORDER BY day DESC, id DESC",
                format!("{m}%"),
            ),
            None => (
                "SELECT id FROM receipts ORDER BY day DESC, id DESC LIMIT 200",
                "%".to_string(),
            ),
        };
        let mut st = c.prepare(sql)?;
        let rows = st.query_map([arg], |r| r.get::<_, i64>(0))?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })?;
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some(r) = get(db, id)? {
            out.push(r);
        }
    }
    Ok(out)
}

pub fn patch(db: &Db, id: i64, body: &Value) -> Result<Value> {
    if let Some(store) = body.get("store").and_then(|v| v.as_str()) {
        db.with(|c| {
            c.execute("UPDATE receipts SET store = ?1 WHERE id = ?2", params![store, id])?;
            Ok(())
        })?;
    }
    if let Some(day) = body.get("day").and_then(|v| v.as_str()) {
        db.with(|c| {
            c.execute("UPDATE receipts SET day = ?1 WHERE id = ?2", params![day, id])?;
            Ok(())
        })?;
    }
    if let Some(items) = body.get("items").and_then(|v| v.as_array()) {
        db.with(|c| {
            c.execute("DELETE FROM receipt_items WHERE receipt_id = ?1", [id])?;
            Ok(())
        })?;
        for it in items {
            let name = it.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
            if name.is_empty() {
                continue;
            }
            let cat = it
                .get("category")
                .and_then(|v| v.as_str())
                .map(|c| crate::labels::canonical_ua(c))
                .unwrap_or_else(|| "Інше".to_string());
            db.with(|c| {
                c.execute(
                    "INSERT INTO receipt_items (receipt_id,name,qty,price,category)
                     VALUES (?1,?2,?3,?4,?5)",
                    params![
                        id,
                        name,
                        it.get("qty").and_then(|v| v.as_f64()),
                        it.get("price").and_then(|v| v.as_f64()),
                        cat
                    ],
                )?;
                Ok(())
            })?;
        }
    }
    let total = body
        .get("total")
        .and_then(|v| v.as_f64())
        .or_else(|| {
            db.with(|c| {
                c.query_row(
                    "SELECT COALESCE(SUM(COALESCE(price,0)*COALESCE(qty,1)),0) FROM receipt_items WHERE receipt_id = ?1",
                    [id],
                    |r| r.get::<_, f64>(0),
                )
            })
            .ok()
        })
        .unwrap_or(0.0);
    db.with(|c| {
        c.execute("UPDATE receipts SET total = ?1 WHERE id = ?2", params![total, id])?;
        Ok(())
    })?;
    get(db, id)?.ok_or_else(|| anyhow!("receipt {id} not found"))
}

pub fn delete(db: &Db, id: i64) -> Result<bool> {
    let photo: Option<String> = db
        .with(|c| {
            c.query_row("SELECT photo FROM receipts WHERE id = ?1", [id], |r| {
                r.get::<_, Option<String>>(0)
            })
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                other => Err(other),
            })
        })?
        .flatten();
    let changed = db.with(|c| {
        c.execute("DELETE FROM receipts WHERE id = ?1", [id])?;
        Ok(c.changes() as usize)
    })?;
    if let Some(p) = photo {
        let _ = fs::remove_file(p);
    }
    Ok(changed > 0)
}

/// Delete receipts older than 90 days and any photo no row references.
pub fn prune(db: &Db, data_dir: &std::path::Path) -> Result<usize> {
    let cutoff = (chrono::Local::now() - chrono::Duration::days(90))
        .to_rfc3339();
    let stale: Vec<(i64, Option<String>)> = db.with(|c| {
        let mut st = c.prepare("SELECT id, photo FROM receipts WHERE created_at < ?1")?;
        let rows = st.query_map([cutoff], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?))
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })?;
    let mut removed = 0;
    for (id, photo) in stale {
        delete(db, id)?;
        if photo.is_some() {
            removed += 1;
        }
    }
    // orphans: a file the DB does not reference (failed inserts, manual drops)
    let referenced: Vec<String> = db.with(|c| {
        let mut st = c.prepare("SELECT COALESCE(photo,'') FROM receipts")?;
        let rows = st.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })?;
    let dir = data_dir.join("receipts");
    if let Ok(entries) = fs::read_dir(&dir) {
        for e in entries.flatten() {
            let p = e.path();
            let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
            if name.ends_with(".jpg")
                && !name.starts_with("tg-")
                && !referenced.iter().any(|r| r.ends_with(&name))
            {
                let _ = fs::remove_file(p);
                removed += 1;
            }
        }
    }
    Ok(removed)
}
