//! Vault side: re-parsing the recipe notes into SQLite, and the single write path back —
//! `🛒Список покупок.md`, merged by item name (owner decision 2026-11-28).
//!
//! Safety rules for the write (council, 2026-11-28): hash before/after, refuse on drift, write
//! a temp file in the same directory, fsync, rename over the target, keep one `.bak`. Manual
//! lines, the `**Категорія**` headers the app does not own, and everything after the first
//! `---` (the `# **Меню:**` block) are never touched.

use anyhow::{anyhow, Result};
use rusqlite::params;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

use crate::db::{now, Db};
use crate::labels::canonical_ua;
use crate::AppState;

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

pub fn pantry_items(db: &Db) -> Result<Vec<cooker_domain::PantryItem>> {
    db.with(|c| {
        let mut st = c.prepare("SELECT name, qty, unit FROM pantry")?;
        let rows = st.query_map([], |r| {
            Ok(cooker_domain::PantryItem {
                name: r.get::<_, String>(0)?,
                qty: r.get::<_, Option<f64>>(1)?,
                unit: r.get::<_, Option<String>>(2)?.unwrap_or_else(|| "pcs".into()),
            })
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })
}

pub fn fmt_qty(qty: Option<f64>, unit: &str) -> String {
    let unit = match unit {
        "g" => "г",
        "ml" => "мл",
        "pcs" => "шт",
        "tbsp" => "ст. л.",
        "tsp" => "ч. л.",
        "pack" => "уп.",
        "pinch" => "дрібка",
        _ => "",
    };
    match (qty, unit) {
        (Some(q), u) if !u.is_empty() && u != "дрібка" => {
            let num = if (q - q.round()).abs() < 0.01 {
                format!("{}", q.round() as i64)
            } else {
                format!("{q:.1}").replace('.', ",")
            };
            format!("{num} {u}")
        }
        (Some(q), _) => format!("{}", (q * 100.0).round() / 100.0),
        (None, _) => String::new(),
    }
}

struct NoteLine {
    raw: String,
    kind: LineKind,
}

#[derive(PartialEq)]
enum LineKind {
    Header,
    Item { done: bool, text: String },
    Other,
}

fn parse_line(raw: &str) -> LineKind {
    let t = raw.trim_start();
    for (marker, done) in [("- [ ] ", false), ("- [x] ", true), ("- [X] ", true)] {
        if let Some(rest) = t.strip_prefix(marker) {
            return LineKind::Item {
                done,
                text: rest.trim().to_string(),
            };
        }
    }
    let trimmed = t.trim();
    if trimmed.starts_with("**") && trimmed.ends_with("**") && trimmed.len() > 4 {
        return LineKind::Header;
    }
    LineKind::Other
}

fn split_note(content: &str) -> (Vec<NoteLine>, usize) {
    let body = content.strip_suffix('\n').unwrap_or(content);
    let mut lines: Vec<NoteLine> = body
        .split('\n')
        .map(|l| NoteLine {
            raw: l.trim_end_matches('\r').to_string(),
            kind: LineKind::Other,
        })
        .collect();
    for l in lines.iter_mut() {
        l.kind = parse_line(&l.raw);
    }
    let trailer = lines
        .iter()
        .position(|l| l.raw.trim() == "---")
        .unwrap_or(lines.len());
    (lines, trailer)
}

fn split_paren(text: &str) -> (String, String) {
    match (text.find('('), text.rfind(')')) {
        (Some(a), Some(b)) if b > a => (
            text[..a].trim().to_string(),
            text[a..=b].to_string(),
        ),
        _ => (text.trim().to_string(), String::new()),
    }
}

fn sha(content: &str) -> String {
    hex::encode(Sha256::digest(content.as_bytes()))
}

pub struct SyncOutcome {
    pub added: usize,
    pub updated: usize,
    pub total: usize,
    pub sha256: String,
}

/// Merge the app's list into the note. `preview` returns the plan without writing.
pub fn sync_shopping(state: &AppState, preview: bool) -> Result<SyncOutcome> {
    let path: PathBuf = state.cfg.vault.join(LIST_FILE);
    let before = fs::read_to_string(&path)
        .map_err(|e| anyhow!("cannot read {}: {e}", path.display()))?;
    let hash_before = sha(&before);

    let mut rows: Vec<(String, Option<f64>, String, String, bool)> = state.db.with(|c| {
        let mut st =
            c.prepare("SELECT name, qty, unit, COALESCE(category,'Інше'), done FROM shopping ORDER BY category, name")?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<f64>>(1)?,
                r.get::<_, Option<String>>(2)?.unwrap_or_else(|| "pcs".into()),
                r.get::<_, Option<String>>(3)?.unwrap_or_else(|| "Інше".into()),
                r.get::<_, i64>(4)? != 0,
            ))
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })?;
    // Pantry items are already at home: never write them into the note.
    let pantry: Vec<String> = pantry_items(&state.db)?
        .iter()
        .map(|p| cooker_domain::normalize_name(&p.name))
        .collect();
    rows.retain(|(name, _, _, _, _)| !pantry.contains(&cooker_domain::normalize_name(name)));

    let (mut lines, _) = split_note(&before);

    let mut added = 0usize;
    let mut updated = 0usize;
    for (name, qty, unit, category, done) in &rows {
        let norm = cooker_domain::normalize_name(name);
        let qty_text = fmt_qty(*qty, unit);
        let idx = lines.iter().position(|l| match &l.kind {
            LineKind::Item { text, .. } => {
                cooker_domain::normalize_name(&split_paren(text).0) == norm
            }
            _ => false,
        });
        match idx {
            Some(i) => {
                if let LineKind::Item { text, .. } = &lines[i].kind {
                    let (_, paren) = split_paren(text);
                    let body = if qty_text.is_empty() {
                        name.clone()
                    } else {
                        format!("{qty_text} {name}")
                    };
                    let body = if paren.is_empty() {
                        body
                    } else {
                        format!("{body} {paren}")
                    };
                    let marker = if *done { "- [x] " } else { "- [ ] " };
                    lines[i].raw = format!("{}{marker}{body}", leading_ws(&lines[i].raw));
                    lines[i].kind = LineKind::Item {
                        done: *done,
                        text: body,
                    };
                    updated += 1;
                }
            }
            None => {
                // insert after the last item of the section that covers this item's category
                let label = canonical_ua(category);
                let header = lines.iter().position(|l| {
                    matches!(&l.kind, LineKind::Header)
                        && section_labels(&l.raw).iter().any(|s| *s == label)
                });
                let body = if qty_text.is_empty() {
                    name.clone()
                } else {
                    format!("{qty_text} {name}")
                };
                let marker = if *done { "- [x] " } else { "- [ ] " };
                let line = NoteLine {
                    raw: format!("{marker}{body}"),
                    kind: LineKind::Item {
                        done: *done,
                        text: body,
                    },
                };
                let at = match header {
                    Some(h) => {
                        // re-read the trailer each time: earlier inserts shift the indices
                        let trailer_now = lines
                            .iter()
                            .position(|l| l.raw.trim() == "---")
                            .unwrap_or(lines.len());
                        let end = lines[h + 1..trailer_now]
                            .iter()
                            .position(|l| !matches!(l.kind, LineKind::Item { .. }))
                            .map(|off| h + 1 + off)
                            .unwrap_or(trailer_now);
                        end
                    }
                    None => lines
                        .iter()
                        .position(|l| l.raw.trim() == "---")
                        .unwrap_or(lines.len()),
                };
                lines.insert(at, line);
                added += 1;
            }
        }
    }

    let eol = if before.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out: String = lines.iter().map(|l| l.raw.as_str()).collect::<Vec<_>>().join(eol);
    if before.ends_with('\n') {
        out.push_str(eol);
    }
    let total = lines
        .iter()
        .filter(|l| matches!(l.kind, LineKind::Item { .. }))
        .count();

    if !preview {
        let now_hash = sha(&fs::read_to_string(&path)?);
        if now_hash != hash_before {
            return Err(anyhow!(
                "note changed while generating the list (409) — re-open and try again"
            ));
        }
        write_atomic(&path, &out)?;
        let _ = fs::write(path.with_extension("md.bak"), &before);
    }

    Ok(SyncOutcome {
        added,
        updated,
        total,
        sha256: sha(&out),
    })
}

fn leading_ws(s: &str) -> &str {
    &s[..s.len() - s.trim_start().len()]
}

/// Which shopping categories a `**…**` header in the note covers. The owner's note groups some
/// categories together ("Бакалія та хліб"), so a header can cover more than one label.
fn section_labels(header_raw: &str) -> Vec<&'static str> {
    // Raw lowercase, not the folded form: `normalize_name` translates Ukrainian staples to Polish
    // ("мясо" → "mieso"), which would hide the Cyrillic words this matcher looks for.
    let raw = header_raw
        .trim()
        .trim_matches('*')
        .replace(['\'', '’', 'ʼ'], "")
        .to_lowercase();
    let fold = cooker_domain::normalize_name(&raw);
    let has = |w: &str| raw.contains(w) || fold.contains(w);
    let mut out = Vec::new();
    if has("мяс") || has("риб") || has("meat") || has("fish") || has("mieso") {
        out.push("М’ясо");
    }
    if has("молоч") || has("dairy") || has("mleko") {
        out.push("Молочне");
    }
    if has("овоч") || has("фрукт") || has("veg") || has("owoc") {
        out.push("Овочі");
    }
    if has("бакал") || has("grocery") || has("хліб") || has("хлеб") || has("bakery") || has("chleb")
    {
        out.push("Бакалія");
    }
    if has("бакал") || has("хліб") || has("хлеб") || has("chleb") {
        out.push("Хліб");
    }
    if has("інше") || has("инше") || has("other") || has("inne") {
        out.push("Інше");
    }
    out
}

fn write_atomic(path: &Path, content: &str) -> Result<()> {
    let tmp = path.with_file_name(format!(
        ".{}.cooker-tmp",
        path.file_name().unwrap().to_string_lossy()
    ));
    fs::write(&tmp, content)?;
    // fsync the bytes before the rename so a crash cannot leave an empty note
    if let Ok(f) = fs::File::open(&tmp) {
        let _ = f.sync_all();
    }
    let mut last = None;
    for _ in 0..3 {
        match fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(180));
            }
        }
    }
    let _ = fs::remove_file(&tmp);
    Err(anyhow!(
        "could not replace {}: {}",
        path.display(),
        last.map(|e| e.to_string()).unwrap_or_default()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_match_the_owners_headers() {
        // the real headers of 🛒Список покупок.md
        assert!(section_labels("**М'ясо та риба**").contains(&"М’ясо"));
        assert!(section_labels("**Молочні продукти**").contains(&"Молочне"));
        assert!(section_labels("**Овочі та фрукти**").contains(&"Овочі"));
        let grouped = section_labels("**Бакалія та хліб**");
        assert!(grouped.contains(&"Бакалія") && grouped.contains(&"Хліб"));
        assert!(section_labels("**Інше**").contains(&"Інше"));
        // a category the note never mentions must not land in the first section by accident
        assert!(section_labels("**Молочні продукти**").iter().all(|s| *s != "М’ясо"));
    }

    #[test]
    fn note_is_split_without_losing_the_menu_trailer() {
        let note = "**Овочі**\n- [ ] 2 шт буряки\n- [x] сіль (запаси)\n\n---\n# **Меню:**\n1. Борщ\n";
        let (lines, trailer) = split_note(note);
        assert_eq!(trailer, 4);
        assert!(matches!(lines[1].kind, LineKind::Item { done: false, .. }));
        assert!(matches!(lines[2].kind, LineKind::Item { done: true, .. }));
        assert_eq!(lines[4].raw, "---");
    }

    #[test]
    fn quantities_render_in_ukrainian_units() {
        assert_eq!(fmt_qty(Some(600.0), "g"), "600 г");
        assert_eq!(fmt_qty(Some(1000.0), "ml"), "1000 мл");
        assert_eq!(fmt_qty(Some(1.5), "ml"), "1,5 мл");
        assert_eq!(fmt_qty(Some(2.0), "pcs"), "2 шт");
        assert_eq!(fmt_qty(None, "to_taste"), "");
    }

    #[test]
    fn parenthetical_hints_survive_a_merge() {
        let (name, paren) = split_paren("600 г куряче філе (2 великі грудки)");
        assert_eq!(name, "600 г куряче філе");
        assert_eq!(paren, "(2 великі грудки)");
    }
}
