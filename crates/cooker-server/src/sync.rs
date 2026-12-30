//! Per-record sync for `plan` and `shopping` (1.1).
//!
//! The server owns the only order that matters: `changes.id`, an append-only integer assigned by
//! SQLite. A push carries `base_rev` — the revision the client last saw for that key — and a stale
//! value is answered with the current server row instead of overwriting it. Wall clocks never
//! decide. Receipts stay out: OCR creates them server-side and `GET /api/receipts` is authoritative.

use axum::{
    extract::{Extension, Query, State},
    Json,
};
use rusqlite::{params, OptionalExtension, Transaction};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::api::{bad, ApiErr, St, UserId};
use crate::db::Db;

/// Must match `DefaultBodyLimit` on the route.
const MAX_OPS: usize = 50;
const MAX_KEY: usize = 200;
const MAX_ROWS: i64 = 500;
const DEFAULT_ROWS: i64 = 200;

#[derive(Deserialize)]
pub struct PullQuery {
    since: Option<i64>,
    limit: Option<i64>,
}

#[derive(Deserialize)]
pub struct PushBody {
    ops: Vec<Op>,
}

#[derive(Deserialize)]
pub struct Op {
    op_id: String,
    entity: String,
    key: String,
    #[serde(default)]
    base_rev: i64,
    #[serde(default)]
    deleted: bool,
    #[serde(default)]
    data: Value,
}

pub async fn state(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
) -> Result<Json<Value>, ApiErr> {
    let rev: i64 = st.db.with(|c| {
        c.query_row(
            "SELECT COALESCE(MAX(id),0) FROM changes WHERE user_id = ?1",
            [uid.0],
            |r| r.get(0),
        )
    })?;
    Ok(Json(json!({"rev": rev, "server_ms": now_ms()})))
}

pub async fn pull(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
    Query(q): Query<PullQuery>,
) -> Result<Json<Value>, ApiErr> {
    Ok(Json(pull_rows(
        &st.db,
        uid.0,
        q.since.unwrap_or(0).max(0),
        q.limit.unwrap_or(DEFAULT_ROWS).clamp(1, MAX_ROWS),
    )?))
}

pub async fn push(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
    Json(body): Json<PushBody>,
) -> Result<Json<Value>, ApiErr> {
    Ok(Json(push_ops(&st.db, uid.0, body)?))
}

/// Latest change per key after `since`, plus the cursor at the same instant. One lock acquisition:
/// a push landing between two `with` calls would otherwise advance the cursor past an unseen row.
///
/// The cursor is the **last row of the page**, never the global max: rows are page-limited, so a
/// global max would silently skip every key whose latest change sits below it (repro: 3 keys,
/// `limit=1` → keys 2 and 3 never delivered). Keys are ordered by `id` and a page holds the `n`
/// smallest latest-ids, so every excluded key has a *higher* id and arrives in a later page.
pub fn pull_rows(db: &Db, user: i64, since: i64, limit: i64) -> Result<Value, ApiErr> {
    let (rows, rev, more) = db.with(|c| {
        let mut stmt = c.prepare(
            "SELECT c.entity, c.entity_key, c.id
             FROM changes c
             JOIN (SELECT entity, entity_key, MAX(id) AS mid
                   FROM changes
                   WHERE user_id = ?1 AND id > ?2
                   GROUP BY entity, entity_key) m ON m.mid = c.id
             ORDER BY c.id
             LIMIT ?3",
        )?;
        let changes: Vec<(String, String, i64)> = stmt
            .query_map(params![user, since, limit], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?
            .filter_map(|r| r.ok())
            .collect();

        let mut rows = Vec::with_capacity(changes.len());
        for (entity, key, change_id) in changes {
            rows.push(row_json(c, user, &entity, &key, change_id)?);
        }

        // Last row of the page; `since` itself when the page is empty (nothing consumed).
        let rev: i64 = rows
            .last()
            .and_then(|r| r.get("rev").and_then(Value::as_i64))
            .unwrap_or(since);
        let more: bool = c.query_row(
            "SELECT EXISTS(SELECT 1 FROM changes
               WHERE user_id = ?1 AND id > ?2)",
            params![user, rev],
            |r| r.get(0),
        )?;
        Ok((rows, rev, more))
    })?;
    Ok(json!({"rev": rev, "more": more, "rows": rows}))
}

/// One transaction for the whole batch: a bad op rolls back every earlier op in it.
pub fn push_ops(db: &Db, user: i64, body: PushBody) -> Result<Value, ApiErr> {
    if body.ops.is_empty() || body.ops.len() > MAX_OPS {
        return Err(bad(format!("ops must be 1..={MAX_OPS}")));
    }
    for op in &body.ops {
        validate(op)?;
    }
    let (results, rev) = db.tx(|tx| -> Result<(Vec<Value>, i64), ApiErr> {
        let mut out = Vec::with_capacity(body.ops.len());
        for op in &body.ops {
            out.push(apply(tx, user, op)?);
        }
        // Inside the same transaction: a push landing after the commit has a higher id and will be
        // pulled later, while a rev read after the commit could already include it and skip it.
        let rev: i64 = tx.query_row(
            "SELECT COALESCE(MAX(id),0) FROM changes WHERE user_id = ?1",
            [user],
            |r| r.get(0),
        )?;
        Ok((out, rev))
    })?;
    Ok(json!({"rev": rev, "results": results}))
}

fn validate(op: &Op) -> Result<(), ApiErr> {
    if op.op_id.is_empty() || op.op_id.len() > 64 {
        return Err(bad("op_id must be 1..=64 chars"));
    }
    if op.key.is_empty() || op.key.len() > MAX_KEY {
        return Err(bad(format!("key must be 1..={MAX_KEY} chars")));
    }
    match op.entity.as_str() {
        "plan" => {
            if !crate::api::valid_day(&op.key) {
                return Err(bad("plan key must be YYYY-MM-DD"));
            }
            if !op.deleted && op.data.get("slug").and_then(Value::as_str).is_none() {
                return Err(bad("plan data.slug required"));
            }
        }
        "shopping" => {
            if !op.deleted
                && op
                    .data
                    .get("name")
                    .and_then(Value::as_str)
                    .map(|n| n.trim().is_empty())
                    .unwrap_or(true)
            {
                return Err(bad("shopping data.name required"));
            }
        }
        _ => return Err(bad("entity must be plan or shopping")),
    }
    Ok(())
}

fn apply(tx: &Transaction<'_>, user: i64, op: &Op) -> Result<Value, ApiErr> {
    // A retried batch returns the first result instead of writing twice. The result row is in the
    // same transaction as the write, so a rollback never leaves a half-recorded op_id.
    if let Some(raw) = tx
        .query_row(
            "SELECT result FROM sync_ops WHERE user_id = ?1 AND op_id = ?2",
            params![user, op.op_id],
            |r| r.get::<_, String>(0),
        )
        .optional()?
    {
        return Ok(serde_json::from_str(&raw).unwrap_or(Value::Null));
    }

    let current: i64 = tx.query_row(
        "SELECT COALESCE(MAX(id),0) FROM changes
          WHERE user_id = ?1 AND entity = ?2 AND entity_key = ?3",
        params![user, op.entity, op.key],
        |r| r.get(0),
    )?;

    let result = if current != op.base_rev {
        json!({
            "op_id": op.op_id,
            "status": "conflict",
            "rev": current,
            "data": server_data(tx, user, &op.entity, &op.key)?,
        })
    } else {
        let ms = now_ms();
        match (op.entity.as_str(), op.deleted) {
            ("plan", false) => {
                let slug = op.data.get("slug").and_then(Value::as_str).unwrap_or("");
                let known: bool = tx
                    .query_row("SELECT 1 FROM recipes WHERE slug = ?1", [slug], |_| Ok(true))
                    .optional()?
                    .unwrap_or(false);
                if !known {
                    return Err(bad("unknown recipe"));
                }
                let portions = op
                    .data
                    .get("portions")
                    .and_then(Value::as_f64)
                    .unwrap_or(1.0)
                    .clamp(0.0, 100.0);
                // 1.2: several dishes per day — append to the list, never replace it.
                // A tombstoned day's stale slugs must not resurrect (KI-1): revive it empty.
                let existing: Option<(String, Option<i64>)> = tx
                    .query_row(
                        "SELECT slugs, deleted_at_ms FROM plan WHERE user_id = ?1 AND day = ?2",
                        params![user, op.key],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;
                let mut list: Vec<String> = match existing {
                    Some((slugs, deleted)) if deleted.is_none() => slugs
                        .split(',')
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect(),
                    _ => Vec::new(),
                };
                if !list.iter().any(|s| s == slug) {
                    list.push(slug.to_string());
                }
                // `slug` mirrors the first dish so legacy readers see the same dish as `slugs`.
                let primary = list.first().cloned().unwrap_or_else(|| slug.to_string());
                tx.execute(
                    "INSERT INTO plan (user_id, day, slug, slugs, portions, updated_at_ms, deleted_at_ms)
                     VALUES (?1,?2,?3,?4,?5,?6,NULL)
                     ON CONFLICT(user_id, day) DO UPDATE SET
                       slug = excluded.slug,
                       slugs = excluded.slugs,
                       portions = excluded.portions,
                       updated_at_ms = excluded.updated_at_ms,
                       deleted_at_ms = NULL",
                    params![user, op.key, primary, list.join(","), portions, ms],
                )?;
            }
            ("plan", true) => {
                // 1.2: delete one dish; the day is tombstoned only when the list empties.
                // Legacy (pre-1.2) deletes carry no slug (data Null/absent): those mean
                // "delete the whole day" — tombstone, never silently keep the row alive.
                let slug = op.data.get("slug").and_then(Value::as_str).unwrap_or("");
                let slugs: String = tx
                    .query_row(
                        "SELECT slugs FROM plan WHERE user_id = ?1 AND day = ?2",
                        params![user, op.key],
                        |r| r.get(0),
                    )
                    .unwrap_or_default();
                let mut list: Vec<String> = slugs
                    .split(',')
                    .filter(|s| !s.is_empty() && *s != slug)
                    .map(str::to_string)
                    .collect();
                if slug.is_empty() || list.is_empty() {
                    tx.execute(
                        "UPDATE plan SET deleted_at_ms = ?1, updated_at_ms = ?1,
                           slugs = '', slug = ''
                          WHERE user_id = ?2 AND day = ?3",
                        params![ms, user, op.key],
                    )?;
                } else {
                    tx.execute(
                        "UPDATE plan SET slugs = ?1, slug = ?2, updated_at_ms = ?3
                          WHERE user_id = ?4 AND day = ?5",
                        params![list.join(","), list[0], ms, user, op.key],
                    )?;
                }
            }
            ("shopping", false) => {
                let name = op
                    .data
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                if name.is_empty() {
                    return Err(bad("shopping data.name required"));
                }
                let norm = cooker_domain::normalize_name(name);
                let qty = op.data.get("qty").and_then(Value::as_f64);
                let unit = op
                    .data
                    .get("unit")
                    .and_then(Value::as_str)
                    .unwrap_or("pcs");
                let category = op
                    .data
                    .get("category")
                    .and_then(Value::as_str)
                    .unwrap_or("Інше");
                let source = op
                    .data
                    .get("source")
                    .and_then(Value::as_str)
                    .unwrap_or("вручну");
                let done = op.data.get("done").and_then(Value::as_bool).unwrap_or(false);
                let note = op.data.get("note").and_then(Value::as_str);
                tx.execute(
                    "INSERT INTO shopping
                       (user_id,name,norm,qty,unit,category,source,done,note,updated_at,cid,deleted_at_ms)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,NULL)
                     ON CONFLICT(user_id, cid) DO UPDATE SET
                       name = excluded.name,
                       norm = excluded.norm,
                       qty = excluded.qty,
                       unit = excluded.unit,
                       category = excluded.category,
                       source = excluded.source,
                       done = excluded.done,
                       note = excluded.note,
                       updated_at = excluded.updated_at,
                       deleted_at_ms = NULL",
                    params![
                        user, name, norm, qty, unit, category, source, done as i64, note,
                        crate::db::now(), op.key
                    ],
                )?;
            }
            ("shopping", true) => {
                tx.execute(
                    "UPDATE shopping SET deleted_at_ms = ?1, updated_at = ?2
                      WHERE user_id = ?3 AND cid = ?4",
                    params![ms, crate::db::now(), user, op.key],
                )?;
            }
            _ => unreachable!("validated"),
        }
        let rev: i64 = tx.query_row(
            "SELECT COALESCE(MAX(id),0) FROM changes
              WHERE user_id = ?1 AND entity = ?2 AND entity_key = ?3",
            params![user, op.entity, op.key],
            |r| r.get(0),
        )?;
        json!({
            "op_id": op.op_id,
            "status": "applied",
            "rev": rev,
            "data": server_data(tx, user, &op.entity, &op.key)?,
        })
    };

    tx.execute(
        "INSERT OR REPLACE INTO sync_ops (user_id, op_id, result, at_ms)
         VALUES (?1,?2,?3,?4)",
        params![user, op.op_id, result.to_string(), now_ms()],
    )?;
    Ok(result)
}

/// Plan `data` shape shared by pull rows and push results: the first dish in `slug` (legacy
/// readers), the full list in `slugs` (multi-dish clients) and the day's portions.
fn plan_data(slug: &str, slugs: &str, portions: f64) -> Value {
    let mut list: Vec<String> = slugs
        .split(',')
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    if list.is_empty() && !slug.is_empty() {
        // Pre-0004 rows: empty slugs column means the single dish in `slug`.
        list.push(slug.to_string());
    }
    let first = list.first().cloned().unwrap_or_else(|| slug.to_string());
    json!({ "slug": first, "slugs": list, "portions": portions })
}

/// Current server state of one key, or `null` when the row is missing or tombstoned. `rev` is
/// added by the caller; this is only the `data` half.
fn server_data(
    tx: &Transaction<'_>,
    user: i64,
    entity: &str,
    key: &str,
) -> Result<Value, ApiErr> {
    Ok(match entity {
        "plan" => {
            let row = tx
                .query_row(
                    "SELECT slug, slugs, portions, deleted_at_ms FROM plan
                      WHERE user_id = ?1 AND day = ?2",
                    params![user, key],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, f64>(2)?,
                            r.get::<_, Option<i64>>(3)?,
                        ))
                    },
                )
                .optional()?;
            match row {
                Some((slug, slugs, portions, None)) => plan_data(&slug, &slugs, portions),
                _ => Value::Null,
            }
        }
        "shopping" => {
            let row = tx
                .query_row(
                    "SELECT name,qty,unit,category,source,done,note,deleted_at_ms FROM shopping
                      WHERE user_id = ?1 AND cid = ?2",
                    params![user, key],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, Option<f64>>(1)?,
                            r.get::<_, Option<String>>(2)?,
                            r.get::<_, Option<String>>(3)?,
                            r.get::<_, Option<String>>(4)?,
                            r.get::<_, i64>(5)?,
                            r.get::<_, Option<String>>(6)?,
                            r.get::<_, Option<i64>>(7)?,
                        ))
                    },
                )
                .optional()?;
            match row {
                Some((name, qty, unit, category, source, done, note, None)) => json!({
                    "cid": key,
                    "name": name,
                    "qty": qty,
                    "unit": unit.unwrap_or_else(|| "pcs".into()),
                    "category": category.unwrap_or_else(|| "Інше".into()),
                    "source": source.unwrap_or_else(|| "вручну".into()),
                    "done": done != 0,
                    "note": note,
                }),
                _ => Value::Null,
            }
        }
        _ => Value::Null,
    })
}

fn row_json(
    c: &rusqlite::Connection,
    user: i64,
    entity: &str,
    key: &str,
    rev: i64,
) -> rusqlite::Result<Value> {
    let data = match entity {
        "plan" => {
            let row = c
                .query_row(
                    "SELECT slug, slugs, portions, deleted_at_ms FROM plan
                      WHERE user_id = ?1 AND day = ?2",
                    params![user, key],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, f64>(2)?,
                            r.get::<_, Option<i64>>(3)?,
                        ))
                    },
                )
                .optional()?;
            match row {
                Some((slug, slugs, portions, None)) => plan_data(&slug, &slugs, portions),
                _ => Value::Null,
            }
        }
        "shopping" => {
            let row = c
                .query_row(
                    "SELECT name,qty,unit,category,source,done,note,deleted_at_ms FROM shopping
                      WHERE user_id = ?1 AND cid = ?2",
                    params![user, key],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, Option<f64>>(1)?,
                            r.get::<_, Option<String>>(2)?,
                            r.get::<_, Option<String>>(3)?,
                            r.get::<_, Option<String>>(4)?,
                            r.get::<_, i64>(5)?,
                            r.get::<_, Option<String>>(6)?,
                            r.get::<_, Option<i64>>(7)?,
                        ))
                    },
                )
                .optional()?;
            match row {
                Some((name, qty, unit, category, source, done, note, None)) => json!({
                    "cid": key,
                    "name": name,
                    "qty": qty,
                    "unit": unit.unwrap_or_else(|| "pcs".into()),
                    "category": category.unwrap_or_else(|| "Інше".into()),
                    "source": source.unwrap_or_else(|| "вручну".into()),
                    "done": done != 0,
                    "note": note,
                }),
                _ => Value::Null,
            }
        }
        _ => Value::Null,
    };
    Ok(json!({
        "entity": entity,
        "key": key,
        "rev": rev,
        "deleted": data.is_null(),
        "data": data,
    }))
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    pub(crate) fn temp_db() -> (Db, PathBuf) {
        let path = std::env::temp_dir().join(format!(
            "cooker-sync-{}-{}.db",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap()
        ));
        let db = Db::open(&path).unwrap();
        db.with(|c| {
            c.execute(
                "INSERT INTO users (id, email, created_at) VALUES (1,'a@b.c','x')",
                [],
            )?;
            c.execute(
                "INSERT INTO users (id, email, created_at) VALUES (2,'c@d.e','x')",
                [],
            )?;
            c.execute(
                "INSERT INTO recipes (slug,title,kind,json,parsed_at)
                 VALUES ('borsch','Borsch','soup','{}','x'), ('soup','Soup','soup','{}','x'),
                        ('salad','Salad','dish','{}','x')",
                [],
            )?;
            Ok(())
        })
        .unwrap();
        (db, path)
    }

    pub(crate) fn cleanup(path: &PathBuf) {
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{}", path.display(), suffix));
        }
    }

    fn op(id: &str, entity: &str, key: &str, base: i64, deleted: bool, data: Value) -> Op {
        Op {
            op_id: id.into(),
            entity: entity.into(),
            key: key.into(),
            base_rev: base,
            deleted,
            data,
        }
    }

    pub(crate) fn plan(id: &str, day: &str, base: i64, slug: &str) -> Op {
        op(id, "plan", day, base, false, json!({"slug": slug, "portions": 2}))
    }

    pub(crate) fn push(db: &Db, ops: Vec<Op>) -> Result<Value, ApiErr> {
        push_ops(db, 1, PushBody { ops })
    }

    #[test]
    fn push_is_idempotent() {
        let (db, path) = temp_db();
        let body = || PushBody { ops: vec![plan("op-1", "2026-12-01", 0, "borsch")] };
        let first = push_ops(&db, 1, body()).unwrap();
        let second = push_ops(&db, 1, body()).unwrap();
        assert_eq!(first, second);
        db.with(|c| {
            assert_eq!(
                c.query_row("SELECT COUNT(*) FROM plan", [], |r| r.get::<_, i64>(0))?,
                1
            );
            assert_eq!(
                c.query_row("SELECT COUNT(*) FROM changes", [], |r| r.get::<_, i64>(0))?,
                1
            );
            Ok(())
        })
        .unwrap();
        cleanup(&path);
    }

    #[test]
    fn stale_base_rev_conflicts() {
        let (db, path) = temp_db();
        let first = push(&db, vec![plan("op-1", "2026-12-01", 0, "borsch")]).unwrap();
        let rev = first["results"][0]["rev"].as_i64().unwrap();
        let stale = push(&db, vec![plan("op-2", "2026-12-01", 0, "soup")]).unwrap();
        assert_eq!(stale["results"][0]["status"], "conflict");
        assert_eq!(stale["results"][0]["rev"], rev);
        assert_eq!(stale["results"][0]["data"]["slug"], "borsch");
        db.with(|c| {
            assert_eq!(
                c.query_row("SELECT slug FROM plan WHERE day='2026-12-01'", [], |r| r
                    .get::<_, String>(0))?,
                "borsch"
            );
            Ok(())
        })
        .unwrap();
        cleanup(&path);
    }

    #[test]
    fn pull_is_user_scoped() {
        let (db, path) = temp_db();
        push(&db, vec![plan("op-1", "2026-12-01", 0, "borsch")]).unwrap();
        let other = pull_rows(&db, 2, 0, 200).unwrap();
        assert_eq!(other["rev"], 0);
        assert!(other["rows"].as_array().unwrap().is_empty());
        let mine = pull_rows(&db, 1, 0, 200).unwrap();
        assert_eq!(mine["rows"].as_array().unwrap().len(), 1);
        cleanup(&path);
    }

    #[test]
    fn plan_delete_is_a_tombstone_and_revives() {
        let (db, path) = temp_db();
        let first = push(&db, vec![plan("op-1", "2026-12-01", 0, "borsch")]).unwrap();
        let rev = first["results"][0]["rev"].as_i64().unwrap();
        let deleted = op("op-2", "plan", "2026-12-01", rev, true, Value::Null);
        let second = push(&db, vec![deleted]).unwrap();
        assert_eq!(second["results"][0]["status"], "applied");
        let pulled = pull_rows(&db, 1, 0, 200).unwrap();
        assert_eq!(pulled["rows"][0]["deleted"], true);
        assert!(pulled["rows"][0]["data"].is_null());

        let rev2 = second["results"][0]["rev"].as_i64().unwrap();
        let revived = push(&db, vec![plan("op-3", "2026-12-01", rev2, "soup")]).unwrap();
        assert_eq!(revived["results"][0]["status"], "applied");
        let pulled = pull_rows(&db, 1, 0, 200).unwrap();
        assert_eq!(pulled["rows"][0]["deleted"], false);
        assert_eq!(pulled["rows"][0]["data"]["slug"], "soup");
        cleanup(&path);
    }

    #[test]
    fn plan_delete_by_slug_keeps_other_dishes() {
        let (db, path) = temp_db();
        push(&db, vec![plan("op-1", "2026-12-01", 0, "borsch")]).unwrap();
        let second = push(&db, vec![plan("op-2", "2026-12-01", 1, "soup")]).unwrap();
        let rev = second["results"][0]["rev"].as_i64().unwrap();
        let del = op(
            "op-3",
            "plan",
            "2026-12-01",
            rev,
            true,
            json!({"slug": "borsch"}),
        );
        let third = push(&db, vec![del]).unwrap();
        assert_eq!(third["results"][0]["status"], "applied");
        let pulled = pull_rows(&db, 1, 0, 200).unwrap();
        assert_eq!(pulled["rows"][0]["deleted"], false);
        assert_eq!(pulled["rows"][0]["data"]["slug"], "soup");
        db.with(|c| {
            assert_eq!(
                c.query_row("SELECT slugs FROM plan WHERE day='2026-12-01'", [], |r| r
                    .get::<_, String>(0))?,
                "soup"
            );
            Ok(())
        })
        .unwrap();
        cleanup(&path);
    }

    // T-002: a tombstoned day revives with only the newly added dish; old slugs stay dead.
    #[test]
    fn plan_tombstone_does_not_resurrect_deleted_dishes() {
        let (db, path) = temp_db();
        push(&db, vec![plan("op-1", "2026-12-01", 0, "borsch")]).unwrap();
        let rev = push(&db, vec![plan("op-2", "2026-12-01", 1, "soup")]).unwrap()["results"][0]
            ["rev"]
            .as_i64()
            .unwrap();
        let del = op("op-3", "plan", "2026-12-01", rev, true, Value::Null);
        let deleted = push(&db, vec![del]).unwrap();
        let rev2 = deleted["results"][0]["rev"].as_i64().unwrap();
        let revived = push(&db, vec![plan("op-4", "2026-12-01", rev2, "salad")]).unwrap();
        assert_eq!(revived["results"][0]["status"], "applied");
        assert_eq!(revived["results"][0]["data"]["slugs"], json!(["salad"]));
        let pulled = pull_rows(&db, 1, 0, 200).unwrap();
        let row = &pulled["rows"][0];
        assert_eq!(row["deleted"], false);
        assert_eq!(row["data"]["slugs"], json!(["salad"]));
        assert_eq!(row["data"]["slug"], "salad");
        cleanup(&path);
    }

    // T-004: sync plan data carries the full slugs list, with `slug` as the first dish.
    #[test]
    fn plan_sync_data_carries_all_slugs() {
        let (db, path) = temp_db();
        push(&db, vec![plan("op-1", "2026-12-01", 0, "borsch")]).unwrap();
        let second = push(&db, vec![plan("op-2", "2026-12-01", 1, "soup")]).unwrap();
        assert_eq!(second["results"][0]["status"], "applied");
        assert_eq!(second["results"][0]["data"]["slugs"], json!(["borsch", "soup"]));
        assert_eq!(second["results"][0]["data"]["slug"], "borsch");
        let pulled = pull_rows(&db, 1, 0, 200).unwrap();
        let data = &pulled["rows"][0]["data"];
        assert_eq!(data["slugs"], json!(["borsch", "soup"]));
        assert_eq!(data["slug"], "borsch");
        // Conflict responses use the same data shape.
        let stale = push(&db, vec![plan("op-3", "2026-12-01", 0, "salad")]).unwrap();
        assert_eq!(stale["results"][0]["status"], "conflict");
        assert_eq!(stale["results"][0]["data"]["slugs"], json!(["borsch", "soup"]));
        assert_eq!(stale["results"][0]["data"]["slug"], "borsch");
        cleanup(&path);
    }

    #[test]
    fn revision_order_beats_clock_skew() {
        let (db, path) = temp_db();
        let first = push(&db, vec![plan("op-1", "2026-12-01", 0, "borsch")]).unwrap();
        let rev1 = first["results"][0]["rev"].as_i64().unwrap();
        // A phone clock set to 1970 must not change the server order. The write itself is a change
        // (the trigger logs it) whatever the timestamp says, so the next push is stale, not newer.
        db.with(|c| {
            c.execute("UPDATE plan SET updated_at_ms = 0 WHERE day = '2026-12-01'", [])
        })
        .unwrap();
        let after_skew: i64 = db
            .with(|c| {
                c.query_row(
                    "SELECT COALESCE(MAX(id),0) FROM changes
                      WHERE user_id = 1 AND entity = 'plan' AND entity_key = '2026-12-01'",
                    [],
                    |r| r.get(0),
                )
            })
            .unwrap();
        assert!(after_skew > rev1, "the skew write must be logged as a change");

        let stale = push(&db, vec![plan("op-2", "2026-12-01", rev1, "soup")]).unwrap();
        assert_eq!(stale["results"][0]["status"], "conflict");
        assert_eq!(stale["results"][0]["data"]["slug"], "borsch");

        let fresh = push(&db, vec![plan("op-3", "2026-12-01", after_skew, "soup")]).unwrap();
        assert_eq!(fresh["results"][0]["status"], "applied");
        let rev3 = fresh["results"][0]["rev"].as_i64().unwrap();
        assert!(rev3 > after_skew);
        let pulled = pull_rows(&db, 1, after_skew, 200).unwrap();
        assert_eq!(pulled["rows"].as_array().unwrap().len(), 1);
        assert_eq!(pulled["rows"][0]["rev"], rev3);
        // T-004: `slug` is the day's first dish; the added dish lives in `slugs`.
        assert_eq!(pulled["rows"][0]["data"]["slug"], "borsch");
        assert_eq!(pulled["rows"][0]["data"]["slugs"], json!(["borsch", "soup"]));
        cleanup(&path);
    }

    #[test]
    fn batch_is_atomic() {
        let (db, path) = temp_db();
        let err = push(
            &db,
            vec![
                plan("op-1", "2026-12-01", 0, "borsch"),
                op("op-2", "nope", "x", 0, false, json!({})),
            ],
        )
        .unwrap_err();
        assert_eq!(err.0, axum::http::StatusCode::BAD_REQUEST);
        db.with(|c| {
            assert_eq!(
                c.query_row("SELECT COUNT(*) FROM plan", [], |r| r.get::<_, i64>(0))?,
                0
            );
            assert_eq!(
                c.query_row("SELECT COUNT(*) FROM changes", [], |r| r.get::<_, i64>(0))?,
                0
            );
            assert_eq!(
                c.query_row("SELECT COUNT(*) FROM sync_ops", [], |r| r.get::<_, i64>(0))?,
                0
            );
            Ok(())
        })
        .unwrap();
        cleanup(&path);
    }

    #[test]
    fn pull_returns_one_row_per_key() {
        let (db, path) = temp_db();
        let first = push(&db, vec![plan("op-1", "2026-12-01", 0, "borsch")]).unwrap();
        let rev = first["results"][0]["rev"].as_i64().unwrap();
        push(&db, vec![plan("op-2", "2026-12-01", rev, "soup")]).unwrap();
        let pulled = pull_rows(&db, 1, 0, 200).unwrap();
        assert_eq!(pulled["rows"].as_array().unwrap().len(), 1);
        cleanup(&path);
    }

    #[test]
    fn pull_pages_do_not_skip_rows() {
        let (db, path) = temp_db();
        let days = ["2026-12-01", "2026-12-02", "2026-12-03", "2026-12-04", "2026-12-05"];
        for (i, day) in days.iter().enumerate() {
            push(&db, vec![plan(&format!("op-{i}"), day, 0, "borsch")]).unwrap();
        }
        // Page size 2: the cursor must walk the log, not jump to the global max.
        let mut since = 0;
        let mut keys: Vec<String> = Vec::new();
        let mut pages = 0;
        loop {
            let page = pull_rows(&db, 1, since, 2).unwrap();
            pages += 1;
            assert!(pages <= days.len() + 1, "pagination must terminate");
            let rows = page["rows"].as_array().unwrap().clone();
            if rows.is_empty() {
                assert_eq!(page["more"], false);
                break;
            }
            assert!(rows.len() <= 2);
            for r in &rows {
                keys.push(r["key"].as_str().unwrap().to_string());
            }
            since = page["rev"].as_i64().unwrap();
        }
        keys.sort();
        assert_eq!(keys, days.iter().map(|d| d.to_string()).collect::<Vec<_>>());
    }
}

/// Retention for the sync log: keep the newest `keep` changes per user and drop the rest, plus
/// `sync_ops` older than the same window. Unbounded tables sit on the hot path of every pull.
pub fn prune(db: &Db, keep: i64) -> anyhow::Result<usize> {
    let n = db.with(|c| {
        let mut gone = 0usize;
        let users: Vec<i64> = {
            let mut st = c.prepare("SELECT DISTINCT user_id FROM changes")?;
            let rows = st.query_map([], |r| r.get::<_, i64>(0))?;
            rows.filter_map(|r| r.ok()).collect()
        };
        for u in users {
            gone += c.execute(
                "DELETE FROM changes WHERE user_id = ?1 AND id NOT IN (
                     SELECT id FROM changes WHERE user_id = ?1 ORDER BY id DESC LIMIT ?2)",
                rusqlite::params![u, keep],
            )?;
        }
        gone += c.execute(
            "DELETE FROM sync_ops WHERE at_ms < ?1",
            rusqlite::params![crate::db::now_ms() - 7 * 24 * 3600 * 1000],
        )?;
        Ok(gone)
    })?;
    Ok(n)
}

#[cfg(test)]
mod prune_tests {
    use super::prune;
    use super::tests::*;
    use crate::sync::Op;

    #[test]
    fn prune_keeps_the_newest_per_user() {
        let (db, path) = temp_db();
        for i in 0..7 {
            let op = Op {
                op_id: format!("op-{i}"),
                entity: "shopping".into(),
                key: format!("cid-{i}"),
                base_rev: 0,
                deleted: false,
                data: serde_json::json!({"name": "Milk"}),
            };
            push(&db, vec![op]).unwrap();
        }
        assert_eq!(prune(&db, 5).unwrap(), 2);
        let n: i64 = db.with(|c| c.query_row("SELECT COUNT(*) FROM changes", [], |r| r.get(0))).unwrap();
        assert_eq!(n, 5);
        cleanup(&path);
    }
}
