//! Vault side: one-shot import of the recipe notes into SQLite.
//!
//! The vault is no longer a runtime store (owner decision 2026-11-29): the app reads the notes only
//! through `refresh` and never writes back. The shopping-note merge that used to live here was
//! removed with the same decision; git history keeps it.

use anyhow::{anyhow, Result};
use rusqlite::params;
use serde_json::{json, Value};
use std::path::Path;

use crate::db::{now, Db};

pub const LIST_FILE: &str = "🛒Список покупок.md";

fn kind_str(kind: &cooker_core::RecipeKind) -> &'static str {
    match kind {
        cooker_core::RecipeKind::Savory => "savory",
        cooker_core::RecipeKind::Sweet => "sweet",
    }
}

/// Re-parse every note and upsert it. Returns (recipes, warnings).
pub fn refresh(db: &Db, recipes_dir: &Path) -> Result<(usize, usize)> {
    let vault = cooker_core::parse_vault(recipes_dir);
    if vault.recipes.is_empty() {
        return Err(anyhow!(
            "no recipes parsed from {} (is the vault mounted?)",
            recipes_dir.display()
        ));
    }
    let mut keep: Vec<String> = Vec::with_capacity(vault.recipes.len());
    for (i, r) in vault.recipes.iter().enumerate() {
        let body = serde_json::to_string(r)?;
        db.with(|c| {
            c.execute(
                "INSERT INTO recipes (slug,title,emoji,kind,time_min,servings,sort,json,parsed_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)
                 ON CONFLICT(slug) DO UPDATE SET title=excluded.title, emoji=excluded.emoji,
                   kind=excluded.kind, time_min=excluded.time_min, servings=excluded.servings,
                   sort=excluded.sort, json=excluded.json, parsed_at=excluded.parsed_at",
                params![
                    r.slug,
                    r.title,
                    r.emoji,
                    kind_str(&r.kind),
                    r.time_min,
                    r.servings,
                    i as i64,
                    body,
                    now()
                ],
            )?;
            Ok(())
        })?;
        keep.push(r.slug.clone());
    }
    // Drop notes that were deleted or renamed in Obsidian (and their plan references) atomically.
    let existing: Vec<String> = db.with(|c| {
        let mut st = c.prepare("SELECT slug FROM recipes")?;
        let rows = st.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })?;
    for slug in existing {
        if !keep.contains(&slug) {
            remove_recipe(db, &slug)?;
        }
    }
    Ok((vault.recipes.len(), vault.warnings.len()))
}

/// Delete a recipe and drop it from every plan day in one transaction. In the multi-dish model a
/// day keeps its other dishes: only the removed slug leaves the list, and the day is tombstoned
/// when its list empties (never hard-deleted, so the delete syncs to other devices).
fn remove_recipe(db: &Db, slug: &str) -> Result<()> {
    db.tx(|tx| -> Result<(), rusqlite::Error> {
        tx.execute("DELETE FROM recipes WHERE slug = ?1", [slug])?;
        let rows: Vec<(i64, String, String, Option<i64>)> = {
            let mut st = tx.prepare(
                "SELECT user_id, day, slugs, deleted_at_ms FROM plan
                  WHERE slug = ?1 OR (',' || slugs || ',') LIKE '%,' || ?1 || ',%'",
            )?;
            let mapped = st.query_map([slug], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?;
            mapped.filter_map(|r| r.ok()).collect()
        };
        let ms = crate::db::now_ms();
        for (user, day, slugs, deleted) in rows {
            let list: Vec<String> = slugs
                .split(',')
                .filter(|s| !s.is_empty() && *s != slug)
                .map(str::to_string)
                .collect();
            if list.is_empty() || deleted.is_some() {
                tx.execute(
                    "UPDATE plan SET deleted_at_ms = COALESCE(deleted_at_ms, ?1),
                       updated_at_ms = ?1, slugs = '', slug = ''
                      WHERE user_id = ?2 AND day = ?3",
                    params![ms, user, day],
                )?;
            } else {
                tx.execute(
                    "UPDATE plan SET slugs = ?1, slug = ?2, updated_at_ms = ?3
                      WHERE user_id = ?4 AND day = ?5",
                    params![list.join(","), list[0], ms, user, day],
                )?;
            }
        }
        Ok(())
    })?;
    Ok(())
}

/// Recipe list for `/api/bootstrap` — cheap fields only.
pub fn recipes_list(db: &Db) -> Result<Vec<Value>> {
    db.with(|c| {
        let mut st = c.prepare(
            "SELECT slug,title,emoji,kind,time_min,servings,json,
                    (SELECT path FROM recipe_photos p WHERE p.recipe_id = recipes.slug
                     ORDER BY p.is_primary DESC, p.created_at DESC LIMIT 1) AS photo,
                    (SELECT id FROM recipe_photos p WHERE p.recipe_id = recipes.slug
                     ORDER BY p.is_primary DESC, p.created_at DESC LIMIT 1) AS photo_id
             FROM recipes ORDER BY sort, title",
        )?;
        let rows = st.query_map([], |r| {
            let json: String = r.get(6)?;
            let parsed: Value = serde_json::from_str(&json).unwrap_or(Value::Null);
            Ok(json!({
                "slug": r.get::<_, String>(0)?,
                "title": r.get::<_, String>(1)?,
                "emoji": r.get::<_, String>(2)?,
                "kind": r.get::<_, String>(3)?,
                "time_min": r.get::<_, Option<i64>>(4)?,
                "time_text": parsed.get("time_text").cloned().unwrap_or(Value::Null),
                "servings": r.get::<_, f64>(5)?,
                "photo": r.get::<_, Option<String>>(7)?,
                "photo_id": r.get::<_, Option<i64>>(8)?,
            }))
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })
}

pub fn recipe_json(db: &Db, slug: &str) -> Result<Option<Value>> {
    let raw: Option<String> = db.with(|c| {
        c.query_row("SELECT json FROM recipes WHERE slug = ?1", [slug], |r| {
            r.get::<_, String>(0)
        })
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(other),
        })
    })?;
    Ok(raw.and_then(|s| {
        let mut v: Value = serde_json::from_str(&s).ok()?;
        let (path, id) = crate::photos::primary_with_id(db, slug).unwrap_or((None, None));
        v["photo"] = path.map(Value::String).unwrap_or(Value::Null);
        v["photo_id"] = id.map(|i| json!(i)).unwrap_or(Value::Null);
        Some(v)
    }))
}

/// Ingredients of one stored recipe as domain `Need`s.
pub fn needs_of(recipe: &Value) -> Vec<cooker_domain::Need> {
    recipe
        .get("ingredients")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|i| cooker_domain::Need {
                    name: i
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                    qty: i.get("qty").and_then(|v| v.as_f64()),
                    unit: i
                        .get("unit")
                        .and_then(|v| v.as_str())
                        .unwrap_or("to_taste")
                        .to_string(),
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn pantry_items(db: &Db, user: i64) -> Result<Vec<cooker_domain::PantryItem>> {
    db.with(|c| {
        let mut st = c.prepare("SELECT name, qty, unit FROM pantry WHERE user_id = ?1")?;
        let rows = st.query_map([user], |r| {
            Ok(cooker_domain::PantryItem {
                name: r.get::<_, String>(0)?,
                qty: r.get::<_, Option<f64>>(1)?,
                unit: r.get::<_, Option<String>>(2)?.unwrap_or_else(|| "pcs".into()),
            })
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })
}

// The note write-back (shopping merge, atomic replace, section labels) was removed on 2026-11-29:
// the database is the only store now and the vault is read once by `refresh`. The old implementation
// is in git history if a manual export ever comes back.

#[cfg(test)]
mod tests {
    use super::*;

    // T-007: removing a recipe drops only that dish; a day left empty is tombstoned, not deleted.
    #[test]
    fn removing_a_recipe_only_drops_that_dish_from_a_day() {
        let path = std::env::temp_dir().join(format!(
            "cooker-vault-test-{}-{}.db",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap()
        ));
        let db = Db::open(&path).unwrap();
        db.ensure_owner(1).unwrap();
        db.with(|c| {
            c.execute(
                "INSERT INTO recipes (slug,title,kind,json,parsed_at) VALUES
                   ('borsch','Borsch','soup','{}','x'),
                   ('soup','Soup','soup','{}','x'),
                   ('salad','Salad','dish','{}','x')",
                [],
            )?;
            c.execute(
                "INSERT INTO plan (user_id,day,slug,slugs,portions,updated_at_ms) VALUES
                   (1,'2026-12-01','borsch','borsch,soup',1,0),
                   (1,'2026-12-02','salad','salad',1,0),
                   (1,'2026-12-03','borsch','borsch',1,0)",
                [],
            )?;
            Ok(())
        })
        .unwrap();

        remove_recipe(&db, "borsch").unwrap();
        db.with(|c| {
            let (slug, slugs, deleted): (String, String, Option<i64>) = c.query_row(
                "SELECT slug, slugs, deleted_at_ms FROM plan WHERE day = '2026-12-01'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            assert_eq!(slugs, "soup", "other dishes stay on the day");
            assert_eq!(slug, "soup", "primary slug follows the remaining dish");
            assert!(deleted.is_none(), "the day with dishes left stays live");

            let (slugs, deleted): (String, Option<i64>) = c.query_row(
                "SELECT slugs, deleted_at_ms FROM plan WHERE day = '2026-12-03'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            assert!(deleted.is_some(), "a day with only the removed dish is tombstoned");
            assert_eq!(slugs, "");

            let other: String = c.query_row(
                "SELECT slugs FROM plan WHERE day = '2026-12-02'",
                [],
                |r| r.get(0),
            )?;
            assert_eq!(other, "salad", "unrelated days are untouched");
            Ok(())
        })
        .unwrap();

        remove_recipe(&db, "soup").unwrap();
        db.with(|c| {
            let (deleted, count): (Option<i64>, i64) = c.query_row(
                "SELECT deleted_at_ms, (SELECT COUNT(*) FROM plan WHERE day = '2026-12-01')
                   FROM plan WHERE day = '2026-12-01'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            assert!(deleted.is_some(), "removing the last dish tombstones the day");
            assert_eq!(count, 1, "the row is tombstoned, never hard-deleted");
            Ok(())
        })
        .unwrap();
        drop(db);
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{}", path.display(), suffix));
        }
    }
}
