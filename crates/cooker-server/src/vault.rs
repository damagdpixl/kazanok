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
    // Drop notes that were deleted or renamed in Obsidian.
    let existing: Vec<String> = db.with(|c| {
        let mut st = c.prepare("SELECT slug FROM recipes")?;
        let rows = st.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })?;
    for slug in existing {
        if !keep.contains(&slug) {
            db.with(|c| {
                c.execute("DELETE FROM recipes WHERE slug = ?1", [&slug])?;
                c.execute("DELETE FROM plan WHERE slug = ?1", [&slug])?;
                Ok(())
            })?;
        }
    }
    Ok((vault.recipes.len(), vault.warnings.len()))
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
