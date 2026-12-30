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
    if let Some(existing) = by_photo(&state.db, &hash, user)? {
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
            "INSERT INTO receipts
               (user_id,store,nip,day,total,currency,photo,qr_raw,engine,confidence,created_by,created_at,updated_at)
             VALUES (?1,?2,?3,?4,?5,'PLN',?6,?7,?8,?9,?10,?11,?12)",
            params![
                user, store, nip, day, total,
                path.to_string_lossy(), qr_raw, engine, confidence, user, now(), now()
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
                "INSERT INTO receipt_items (receipt_id,user_id,name,qty,unit,price,category,confidence,updated_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![
                    id,
                    user,
                    name,
                    it.get("qty").and_then(|v| v.as_f64()),
                    it.get("unit").and_then(|v| v.as_str()).unwrap_or("pcs"),
                    it.get("price").and_then(|v| v.as_f64()),
                    cat,
                    // 1.2 P3: the OCR line confidence, 1.0 when the source is not OCR
                    it.get("confidence").and_then(|v| v.as_f64()).unwrap_or(1.0).clamp(0.0, 1.0),
                    now()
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

    get(&state.db, id, user)?.ok_or_else(|| anyhow!("receipt vanished after insert"))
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

fn by_photo(db: &Db, hash: &str, user: i64) -> Result<Option<Value>> {
    let id: Option<i64> = db.with(|c| {
        c.query_row(
            "SELECT id FROM receipts WHERE user_id = ?1 AND photo LIKE ?2
             ORDER BY id DESC LIMIT 1",
            params![user, format!("%{hash}%")],
            |r| r.get::<_, i64>(0),
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(other),
        })
    })?;
    match id {
        Some(id) => get(db, id, user),
        None => Ok(None),
    }
}

pub fn get(db: &Db, id: i64, user: i64) -> Result<Option<Value>> {
    let base: Option<Value> = db.with(|c| {
        c.query_row(
            "SELECT id,store,day,total,currency,engine,confidence,created_at FROM receipts
             WHERE user_id = ?1 AND id = ?2",
            params![user, id],
            |r| {
                Ok(json!({
                    "id": r.get::<_, i64>(0)?,
                    "store": r.get::<_, Option<String>>(1)?,
                    "day": r.get::<_, Option<String>>(2)?,
                    "total": r.get::<_, Option<f64>>(3)?,
                    "currency": r.get::<_, Option<String>>(4)?,
                    "engine": r.get::<_, Option<String>>(5)?,
                    "confidence": r.get::<_, Option<f64>>(6)?,
                    "created_at": r.get::<_, Option<String>>(7)?,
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
            "SELECT id,name,qty,price,category,confidence FROM receipt_items WHERE receipt_id = ?1 ORDER BY id",
        )?;
        let rows = st.query_map([id], |r| {
            Ok(json!({
                "id": r.get::<_, i64>(0)?,
                "name": r.get::<_, String>(1)?,
                "qty": r.get::<_, Option<f64>>(2)?,
                "price": r.get::<_, Option<f64>>(3)?,
                "category": r.get::<_, Option<String>>(4)?,
                "confidence": r.get::<_, Option<f64>>(5)?,
            }))
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })
}

pub fn list(db: &Db, month: Option<&str>, user: i64) -> Result<Vec<Value>> {
    let ids: Vec<i64> = db.with(|c| {
        if let Some(m) = month {
            let mut st = c.prepare(
                "SELECT id FROM receipts WHERE user_id = ?1 AND day LIKE ?2
                 ORDER BY day DESC, id DESC",
            )?;
            let rows = st.query_map(params![user, format!("{m}%")], |r| r.get::<_, i64>(0))?;
            Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
        } else {
            let mut st = c.prepare(
                "SELECT id FROM receipts WHERE user_id = ?1 ORDER BY day DESC, id DESC LIMIT 200",
            )?;
            let rows = st.query_map([user], |r| r.get::<_, i64>(0))?;
            Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
        }
    })?;
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some(r) = get(db, id, user)? {
            out.push(r);
        }
    }
    Ok(out)
}

pub fn patch(db: &Db, id: i64, body: &Value, user: i64) -> Result<Value> {
    if get(db, id, user)?.is_none() {
        return Err(anyhow!("receipt {id} not found"));
    }
    if let Some(store) = body.get("store").and_then(|v| v.as_str()) {
        db.with(|c| {
            c.execute(
                "UPDATE receipts SET store = ?1, updated_at = ?2 WHERE user_id = ?3 AND id = ?4",
                params![store, now(), user, id],
            )?;
            Ok(())
        })?;
    }
    if let Some(day) = body.get("day").and_then(|v| v.as_str()) {
        db.with(|c| {
            c.execute(
                "UPDATE receipts SET day = ?1, updated_at = ?2 WHERE user_id = ?3 AND id = ?4",
                params![day, now(), user, id],
            )?;
            Ok(())
        })?;
    }
    let items_supplied = body.get("items").and_then(|v| v.as_array());
    if let Some(items) = items_supplied {
        // One transaction: replacing items must never leave a receipt with half its lines.
        db.tx(|tx| -> Result<(), rusqlite::Error> {
            // Remember per-line confidence so OCR scores of same-named lines survive the edit.
            let mut old_conf: Vec<(String, f64)> = {
                let mut st = tx.prepare(
                    "SELECT name, confidence FROM receipt_items
                      WHERE user_id = ?1 AND receipt_id = ?2 ORDER BY id",
                )?;
                let rows = st.query_map(params![user, id], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?))
                })?;
                rows.filter_map(|r| r.ok()).collect()
            };
            tx.execute(
                "DELETE FROM receipt_items WHERE user_id = ?1 AND receipt_id = ?2",
                params![user, id],
            )?;
            for it in items {
                let name = it.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
                if name.is_empty() {
                    continue;
                }
                let cat = it
                    .get("category")
                    .and_then(|v| v.as_str())
                    .map(crate::labels::canonical_ua)
                    .unwrap_or_else(|| "Інше".to_string());
                let confidence = match it.get("confidence").and_then(|v| v.as_f64()) {
                    Some(c) => c.clamp(0.0, 1.0),
                    None => match old_conf.iter().position(|(n, _)| n == name) {
                        Some(i) => old_conf.remove(i).1,
                        None => 1.0,
                    },
                };
                tx.execute(
                    "INSERT INTO receipt_items
                       (receipt_id,user_id,name,qty,price,category,confidence,updated_at)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                    params![
                        id,
                        user,
                        name,
                        it.get("qty").and_then(|v| v.as_f64()),
                        it.get("price").and_then(|v| v.as_f64()),
                        cat,
                        confidence,
                        now()
                    ],
                )?;
            }
            Ok(())
        })?;
    }
    // Only touch `total` when asked: a metadata-only edit (store/day) must keep the recorded
    // fiscal total; an explicit `total` wins, an item list recomputes from the new lines
    // (owner-accepted Run2 semantics).
    let total: Option<f64> = match body.get("total").and_then(|v| v.as_f64()) {
        Some(t) => Some(t),
        None if items_supplied.is_some() => db
            .with(|c| {
                c.query_row(
                    "SELECT COALESCE(SUM(COALESCE(price,0)*COALESCE(qty,1)),0) FROM receipt_items
                     WHERE user_id = ?1 AND receipt_id = ?2",
                    params![user, id],
                    |r| r.get::<_, f64>(0),
                )
            })
            .ok(),
        None => None,
    };
    if let Some(total) = total {
        db.with(|c| {
            c.execute(
                "UPDATE receipts SET total = ?1, updated_at = ?2 WHERE user_id = ?3 AND id = ?4",
                params![total, now(), user, id],
            )?;
            Ok(())
        })?;
    }
    get(db, id, user)?.ok_or_else(|| anyhow!("receipt {id} not found"))
}

pub fn delete(db: &Db, id: i64, user: i64) -> Result<bool> {
    let photo: Option<String> = db
        .with(|c| {
            c.query_row(
                "SELECT photo FROM receipts WHERE user_id = ?1 AND id = ?2",
                params![user, id],
                |r| r.get::<_, Option<String>>(0),
            )
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                other => Err(other),
            })
        })?
        .flatten();
    let changed = db.with(|c| {
        c.execute(
            "DELETE FROM receipts WHERE user_id = ?1 AND id = ?2",
            params![user, id],
        )?;
        Ok(c.changes() as usize)
    })?;
    if let Some(p) = photo {
        // The same photo bytes can back receipts of another user (content-hash filename).
        let used: bool = db.with(|c| {
            c.query_row("SELECT 1 FROM receipts WHERE photo = ?1 LIMIT 1", [&p], |_| {
                Ok(true)
            })
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(false),
                other => Err(other),
            })
        })?;
        if !used {
            let _ = fs::remove_file(p);
        }
    }
    Ok(changed > 0)
}

/// Delete receipts older than 90 days and any photo no row references.
pub fn prune(db: &Db, data_dir: &std::path::Path) -> Result<usize> {
    let cutoff = (chrono::Local::now() - chrono::Duration::days(90))
        .to_rfc3339();
    let stale: Vec<(i64, i64, Option<String>)> = db.with(|c| {
        let mut st = c.prepare("SELECT id, user_id, photo FROM receipts WHERE created_at < ?1")?;
        let rows = st.query_map([cutoff], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })?;
    let mut removed = 0;
    for (id, user, photo) in stale {
        delete(db, id, user)?;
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
            if referenced.iter().any(|r| r.ends_with(&name)) {
                continue;
            }
            // Receipt files live in every supported format; `tg-*` temp downloads are removed only
            // once stale, so an in-flight bot photo is never deleted under the reader.
            let remove = if name.starts_with("tg-") {
                fs::metadata(&p)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .map(|d| d.as_secs() >= 3600)
                    .unwrap_or(false)
            } else {
                [".jpg", ".jpeg", ".png", ".pdf", ".json"]
                    .iter()
                    .any(|ext| name.ends_with(ext))
            };
            if remove {
                let _ = fs::remove_file(p);
                removed += 1;
            }
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_filters_by_user_and_optional_month() {
        let path = std::env::temp_dir().join(format!(
            "cooker-receipts-test-{}-{}.db",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap()
        ));
        let db = Db::open(&path).unwrap();
        db.ensure_owner(1).unwrap();
        db.with(|c| {
            c.execute(
                "INSERT INTO users (id, email, created_at) VALUES (2, 'b@c.d', 'x')",
                [],
            )?;
            c.execute(
                "INSERT INTO receipts (id, user_id, day, total, currency, created_at, updated_at)
                 VALUES (1, 1, '2026-05-01', 10, 'PLN', 'x', 'x'),
                        (2, 1, '2026-06-02', 20, 'PLN', 'x', 'x'),
                        (3, 2, '2026-05-03', 30, 'PLN', 'x', 'x')",
                [],
            )?;
            Ok(())
        })
        .unwrap();
        assert_eq!(list(&db, None, 1).unwrap().len(), 2);
        assert_eq!(list(&db, Some("2026-05"), 1).unwrap().len(), 1);
        assert_eq!(list(&db, Some("2026-05"), 2).unwrap().len(), 1);
        drop(db);
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{}", path.display(), suffix));
        }
    }

    // T-005: a metadata-only PATCH keeps the recorded total; items recompute and keep confidence.
    #[test]
    fn patch_keeps_total_on_metadata_edits_and_recomputes_for_items() {
        let path = std::env::temp_dir().join(format!(
            "cooker-receipts-patch-{}-{}.db",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap()
        ));
        let db = Db::open(&path).unwrap();
        db.ensure_owner(1).unwrap();
        db.with(|c| {
            c.execute(
                "INSERT INTO receipts (id, user_id, store, day, total, currency, created_at, updated_at)
                 VALUES (1, 1, 'Shop', '2026-05-01', 100, 'PLN', 'x', 'x')",
                [],
            )?;
            c.execute(
                "INSERT INTO receipt_items (receipt_id, user_id, name, qty, price, category, confidence, updated_at)
                 VALUES (1, 1, 'A', 1, 10, 'Інше', 0.5, 'x'), (1, 1, 'B', 1, 5, 'Інше', 0.8, 'x')",
                [],
            )?;
            Ok(())
        })
        .unwrap();

        // Metadata-only edit must not clobber the recorded fiscal total.
        let r = patch(&db, 1, &json!({"store": "New Shop"}), 1).unwrap();
        assert_eq!(r["store"], "New Shop");
        assert_eq!(r["total"], 100.0, "metadata PATCH must keep the stored total");

        // Explicit total wins.
        let r = patch(&db, 1, &json!({"total": 50.0}), 1).unwrap();
        assert_eq!(r["total"], 50.0);

        // Item replacement recomputes from the new lines and carries same-named confidence.
        let r = patch(
            &db,
            1,
            &json!({"items": [
                {"name": "A", "qty": 2, "price": 3.0},
                {"name": "C", "qty": 1, "price": 4.0}
            ]}),
            1,
        )
        .unwrap();
        assert_eq!(r["total"], 10.0, "items recompute the total");
        let items = r["items"].as_array().unwrap();
        let a = items.iter().find(|i| i["name"] == "A").unwrap();
        assert_eq!(a["confidence"], 0.5, "existing line confidence survives an item edit");
        let cc = items.iter().find(|i| i["name"] == "C").unwrap();
        assert_eq!(cc["confidence"], 1.0);

        drop(db);
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{}", path.display(), suffix));
        }
    }

    // T-033: the orphan sweep covers pdf/json and stale tg-* files, keeping referenced and fresh.
    #[test]
    fn prune_sweeps_all_receipt_extensions_and_stale_temp_files() {
        use std::time::{Duration, SystemTime};
        let base = std::env::temp_dir().join(format!(
            "cooker-receipts-prune-{}-{}",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap()
        ));
        let dir = base.join("receipts");
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = base.join("cooker.db");
        let db = Db::open(&db_path).unwrap();
        db.ensure_owner(1).unwrap();

        let referenced = dir.join("abcdef-referenced.jpg");
        std::fs::write(&referenced, b"jpg").unwrap();
        db.with(|c| {
            c.execute(
                "INSERT INTO receipts (id, user_id, store, day, total, currency, photo, created_at, updated_at)
                 VALUES (1, 1, 'Shop', '2026-05-01', 10, 'PLN', ?1, ?2, ?2)",
                params![referenced.to_string_lossy(), now()],
            )?;
            Ok(())
        })
        .unwrap();

        let orphan_pdf = dir.join("orphan.pdf");
        let orphan_json = dir.join("orphan.json");
        let stale_tg = dir.join("tg-stale.jpg");
        let fresh_tg = dir.join("tg-fresh.jpg");
        for p in [&orphan_pdf, &orphan_json, &stale_tg, &fresh_tg] {
            std::fs::write(p, b"x").unwrap();
        }
        // Backdate the stale temp file two hours.
        let old = SystemTime::now() - Duration::from_secs(7200);
        std::fs::File::options()
            .write(true)
            .open(&stale_tg)
            .unwrap()
            .set_modified(old)
            .unwrap();

        prune(&db, &base).unwrap();

        assert!(!orphan_pdf.exists(), "orphan pdf is swept");
        assert!(!orphan_json.exists(), "orphan json is swept");
        assert!(!stale_tg.exists(), "stale tg- temp file is swept");
        assert!(fresh_tg.exists(), "fresh tg- temp file is kept");
        assert!(referenced.exists(), "referenced photo is kept");

        drop(db);
        let _ = std::fs::remove_dir_all(&base);
    }
}
