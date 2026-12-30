//! Deterministic parser for the Obsidian recipe vault.
//!
//! Reads `# <emoji> <Назва>` notes with `**Час:** … · **Порції:** …`, `## Інгредієнти`,
//! `## Приготування` and `## Бюджетні варіанти`. Anything that cannot be understood is
//! reported as a [`Warning`] instead of guessed.

use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// Menu note, lives next to the recipe folder; defines order, emoji and sweet/savory.
pub const MENU_FILE: &str = "🍽️ Меню блюд.md";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RecipeKind {
    Savory,
    Sweet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    G,
    Ml,
    Pcs,
    Tbsp,
    Tsp,
    Pinch,
    Pack,
    ToTaste,
}

#[derive(Debug, Clone, Serialize)]
pub struct Ingredient {
    pub raw: String,
    pub name: String,
    pub qty: Option<f64>,
    pub unit: Unit,
    pub optional: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Recipe {
    pub slug: String,
    pub file: String,
    pub emoji: String,
    pub title: String,
    pub kind: RecipeKind,
    pub time_text: String,
    pub time_min: Option<u32>,
    pub portions_text: String,
    pub servings: f32,
    pub ingredients: Vec<Ingredient>,
    pub steps: Vec<String>,
    pub tips: Vec<String>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Warning {
    pub file: String,
    pub line: usize,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Vault {
    pub recipes: Vec<Recipe>,
    pub warnings: Vec<Warning>,
}

struct MenuEntry {
    order: usize,
    emoji: String,
    kind: RecipeKind,
}

/// Parse every `.md` note in `dir`; the menu note is read from its parent folder.
pub fn parse_vault(dir: &Path) -> Vault {
    let menu = load_menu(dir.parent().unwrap_or(dir));
    let mut warnings = Vec::new();
    let mut ordered: Vec<(usize, Recipe)> = Vec::new();
    let mut unlisted: Vec<Recipe> = Vec::new();

    let mut paths: Vec<_> = match fs::read_dir(dir) {
        Ok(rd) => rd
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "md"))
            .collect(),
        Err(e) => {
            warnings.push(Warning {
                file: dir.display().to_string(),
                line: 0,
                message: format!("cannot read vault dir: {e}"),
            });
            Vec::new()
        }
    };
    paths.sort();

    for path in paths {
        let file = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        if file == MENU_FILE {
            continue;
        }
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let entry = menu.get(&stem);
        if let Some(recipe) = parse_note(&path, &file, entry, &mut warnings) {
            match entry {
                Some(m) => ordered.push((m.order, recipe)),
                None => unlisted.push(recipe),
            }
        }
    }

    ordered.sort_by_key(|(order, _)| *order);
    unlisted.sort_by(|a, b| a.file.cmp(&b.file));
    Vault {
        recipes: ordered
            .into_iter()
            .map(|(_, r)| r)
            .chain(unlisted)
            .collect(),
        warnings,
    }
}

fn load_menu(root: &Path) -> HashMap<String, MenuEntry> {
    let Ok(text) = fs::read_to_string(root.join(MENU_FILE)) else {
        return HashMap::new();
    };
    let mut kind = RecipeKind::Savory;
    let mut order = 0;
    let mut out = HashMap::new();
    for line in text.lines() {
        let t = line.trim();
        if let Some(h) = t.strip_prefix("## ") {
            let h = h.to_lowercase();
            kind = if h.contains("слад") || h.contains("солод") {
                RecipeKind::Sweet
            } else {
                RecipeKind::Savory
            };
        } else if let Some((target, label)) = wikilink(t) {
            out.insert(
                target.to_string(),
                MenuEntry {
                    order,
                    emoji: split_emoji(label).0.unwrap_or_default(),
                    kind,
                },
            );
            order += 1;
        }
    }
    out
}

/// `[[target|label]]` -> ("target", "label"); `[[target]]` -> ("target", "target").
fn wikilink(line: &str) -> Option<(&str, &str)> {
    let start = line.find("[[")? + 2;
    let end = line[start..].find("]]")? + start;
    let inner = &line[start..end];
    Some(match inner.split_once('|') {
        Some((t, l)) => (t.trim(), l.trim()),
        None => (inner.trim(), inner.trim()),
    })
}

/// Split a leading non-alphanumeric token (an emoji) off `"🍝 Паста Карбонара"`.
fn split_emoji(s: &str) -> (Option<String>, String) {
    let s = s.trim();
    match s.split_once(char::is_whitespace) {
        Some((first, rest)) if !first.chars().any(|c| c.is_alphanumeric()) => {
            (Some(first.to_string()), rest.trim().to_string())
        }
        _ => (None, s.to_string()),
    }
}

fn parse_note(
    path: &Path,
    file: &str,
    menu: Option<&MenuEntry>,
    warnings: &mut Vec<Warning>,
) -> Option<Recipe> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            warnings.push(Warning {
                file: file.to_string(),
                line: 0,
                message: format!("read error: {e}"),
            });
            return None;
        }
    };
    let text = text.trim_start_matches('\u{feff}');
    let lines: Vec<&str> = text.lines().collect();

    let Some((heading_idx, heading)) = lines
        .iter()
        .enumerate()
        .find_map(|(i, l)| l.strip_prefix("# ").map(|h| (i, h.trim())))
    else {
        warnings.push(Warning {
            file: file.to_string(),
            line: 1,
            message: "no '# title' heading — skipped".to_string(),
        });
        return None;
    };

    let (heading_emoji, title) = split_emoji(heading);
    let emoji = heading_emoji
        .or_else(|| menu.map(|m| m.emoji.clone()))
        .unwrap_or_default();
    let kind = menu.map_or(RecipeKind::Savory, |m| m.kind);

    // Meta: `**Час:** ~30 хв (активно 20 хв) · **Порції:** 2 особи × 2 дні`
    let meta_idx = lines
        .iter()
        .position(|l| l.contains("Час:") || l.contains("Порції:"))
        .unwrap_or(heading_idx);
    let meta = lines[meta_idx];

    let time_text = field(meta, "Час:")
        .map(|v| cut_paren(&v))
        .unwrap_or_default();
    let time_min = parse_time_min(&time_text);
    if time_min.is_none() {
        warnings.push(Warning {
            file: file.to_string(),
            line: meta_idx + 1,
            message: format!("time not parsed: {time_text:?}"),
        });
    }

    let portions_text = field(meta, "Порції:")
        .map(|v| cut_paren(&v))
        .unwrap_or_default();
    let servings = parse_servings(&portions_text).unwrap_or_else(|| {
        warnings.push(Warning {
            file: file.to_string(),
            line: meta_idx + 1,
            message: format!("servings not parsed: {portions_text:?}, assuming 2"),
        });
        2.0
    });

    let (mut ingredients, mut steps, mut tips, mut serving) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut section = String::new();
    for (line_idx, line) in lines.iter().enumerate() {
        let t = line.trim();
        if let Some(h) = t.strip_prefix("## ") {
            section = h.trim().to_lowercase();
            continue;
        }
        if let Some(b) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            if section.starts_with("інгредієнти") || section.starts_with("ингредиент") {
                if unsplittable_compound(b) {
                    warnings.push(Warning {
                        file: file.to_string(),
                        line: line_idx + 1,
                        message: format!("compound ingredient not split: {b}"),
                    });
                }
                ingredients.extend(parse_ingredient(b));
            } else if section.starts_with("бюджетні") || section.starts_with("бюджетн") {
                tips.push(b.trim().to_string());
            } else if section.starts_with("як подавати") || section.starts_with("как подавать") {
                serving.push(b.trim().to_string());
            }
        } else if section.starts_with("приготування") || section.starts_with("приготовлен") {
            if let Some(s) = numbered(t) {
                steps.push(s);
            }
        }
    }
    if steps.is_empty() {
        steps = serving; // "## Як подавати" is the only preparation a fruit plate has
    }
    if steps.is_empty() {
        warnings.push(Warning {
            file: file.to_string(),
            line: heading_idx + 1,
            message: "no preparation steps".to_string(),
        });
    }

    Some(Recipe {
        slug: slugify(&title),
        file: file.to_string(),
        emoji,
        title,
        kind,
        time_text,
        time_min,
        portions_text,
        servings,
        ingredients,
        steps,
        tips,
        tags: Vec::new(),
    })
}

/// Value after `label` up to the next `·`, e.g. `field(line, "Час:")` on the meta line.
fn field(line: &str, label: &str) -> Option<String> {
    let i = line.find(label)?;
    let v = &line[i + label.len()..];
    Some(
        v.split('·')
            .next()
            .unwrap_or(v)
            .trim_start_matches('*')
            .trim()
            .to_string(),
    )
}

/// Drop trailing parenthetical notes: `"~30 хв (активно 20 хв)"` -> `"~30 хв"`.
fn cut_paren(s: &str) -> String {
    let end = s.find(['(', '（']).unwrap_or(s.len());
    s[..end].trim().to_string()
}

fn numbered(s: &str) -> Option<String> {
    let digits = s.find(|c: char| !c.is_ascii_digit())?;
    if digits == 0 {
        return None;
    }
    let rest = s[digits..].strip_prefix('.')?;
    let step = rest.trim();
    (!step.is_empty()).then(|| step.to_string())
}

// ---------------------------------------------------------------- ingredients

/// One bullet may name several ingredients: split on ` + ` compounds and on a comma when
/// the left side is already a complete `name — amount` pair.
fn split_compound(raw: &str) -> Vec<String> {
    fn split_comma(part: &str, out: &mut Vec<String>) {
        if let Some((left, right)) = part.split_once(", ") {
            let left_complete = split_sep(left)
                .is_some_and(|(l, r)| !starts_digit(l) && parse_amount(r).is_some());
            if left_complete {
                out.push(left.to_string());
                split_comma(right, out);
                return;
            }
        }
        out.push(part.to_string());
    }
    let mut out = Vec::new();
    for part in raw.split(" + ") {
        split_comma(part, &mut out);
    }
    out.into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// A comma-separated bullet with its own amount on the left but no split rule for the right.
fn unsplittable_compound(raw: &str) -> bool {
    let Some((left, right)) = raw.split_once(", ") else {
        return false;
    };
    let left_complete =
        split_sep(left).is_some_and(|(l, r)| !starts_digit(l) && parse_amount(r).is_some());
    !left_complete
        && left.chars().any(|c| c.is_ascii_digit())
        && split_sep(right).is_some()
}

fn parse_ingredient(raw: &str) -> Vec<Ingredient> {
    split_compound(raw)
        .iter()
        .map(|piece| parse_single(piece))
        .collect()
}

fn parse_single(raw: &str) -> Ingredient {
    let lower = raw.to_lowercase();
    let optional = ["за бажанням", "опційно", "за потреби"]
        .iter()
        .any(|m| lower.contains(m));

    let mut parsed: Option<(String, Option<f64>, Unit)> = None;

    // name-first: `Спагеті — 200 г`
    if let Some((left, right)) = split_sep(raw) {
        if !starts_digit(left) {
            if let Some((qty, unit, _)) = parse_amount(right) {
                parsed = Some((left.to_string(), qty, unit));
            }
        }
    }
    // qty-first: `400 г спагеті`
    if parsed.is_none() {
        if let Some((Some(qty), unit, rest)) = parse_amount(raw) {
            let name = strip_tail(rest);
            if !name.is_empty() {
                parsed = Some((name, Some(qty), unit));
            }
        }
    }
    // bare unit: `дрібка солі`
    if parsed.is_none() {
        if let Some((None, unit, rest)) = parse_amount(raw) {
            let name = strip_tail(rest);
            if !name.is_empty() && unit != Unit::ToTaste {
                parsed = Some((name, None, unit));
            }
        }
    }

    let (name, qty, unit) = parsed.unwrap_or_else(|| {
        let name = split_sep(raw).map_or(raw, |(left, _)| left);
        (name.to_string(), None, Unit::ToTaste)
    });

    Ingredient {
        raw: raw.trim().to_string(),
        name: clean_name(&name),
        qty,
        unit,
        optional,
    }
}

/// Split at the first en/em dash (or space-surrounded ASCII hyphen) that acts as a
/// name/amount separator.
fn split_sep(s: &str) -> Option<(&str, &str)> {
    if let Some(i) = s.find(['—', '–']) {
        if i == 0 {
            return None;
        }
        let right = s[i..].trim_start_matches(['—', '–']).trim_start();
        return Some((s[..i].trim(), right));
    }
    let i = s.find(" - ")?;
    if i == 0 {
        return None;
    }
    Some((s[..i].trim(), s[i + 3..].trim_start()))
}

fn starts_digit(s: &str) -> bool {
    s.trim_start()
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_digit())
}

/// `(qty, unit, leftover-name)`; `qty` is None for bare units and "to taste".
fn parse_amount(s: &str) -> Option<(Option<f64>, Unit, &str)> {
    let s = s.trim_start();
    let without_po = strip_po(s).map_or(s, str::trim_start);
    if let Some((qty, rest)) = parse_number(without_po) {
        let (unit, mult, rest) = match_unit(rest).unwrap_or((Unit::Pcs, 1.0, rest));
        return Some((Some(qty * mult), unit, rest));
    }
    let lower = s.to_lowercase();
    if [
        "до смаку",
        "за смаком",
        "за бажанням",
        "по смаку",
        "опційно",
    ]
    .iter()
    .any(|p| lower.starts_with(p))
    {
        return Some((None, Unit::ToTaste, ""));
    }
    let (unit, _, rest) = match_unit(s)?;
    Some((None, unit, rest))
}

/// Strip a leading `по ` / `По ` (case-insensitive Cyrillic).
fn strip_po(s: &str) -> Option<&str> {
    let mut it = s.chars();
    if matches!(it.next(), Some('п' | 'П'))
        && matches!(it.next(), Some('о' | 'О'))
        && it.next() == Some(' ')
    {
        Some(it.as_str())
    } else {
        None
    }
}

/// Leading number: `200`, `1,5`, `0.5`, `1/2`, `2-3` (upper bound wins). Returns the rest.
fn parse_number(s: &str) -> Option<(f64, &str)> {
    let s = s.trim_start_matches(['~', '≈', '+', '>', ' ']);
    let end = s
        .find(|c: char| !(c.is_ascii_digit() || c == ',' || c == '.'))
        .unwrap_or(s.len());
    let mut end = end;
    while end > 0 && matches!(s.as_bytes()[end - 1], b',' | b'.') {
        end -= 1;
    }
    if end == 0 {
        return None;
    }
    let mut value: f64 = s[..end].replace(',', ".").parse().ok()?;
    let mut rest = &s[end..];

    if let Some(tail) = rest.strip_prefix('/') {
        if let Some((div, tail)) = parse_number(tail) {
            if div != 0.0 {
                value /= div;
                rest = tail;
            }
        }
    }

    let trimmed = rest.trim_start();
    if let Some(tail) = trimmed.strip_prefix(['-', '–', '—']) {
        if let Some((high, tail)) = parse_number(tail) {
            value = value.max(high);
            rest = tail;
        }
    }
    Some((value, rest))
}

fn split_token(s: &str) -> (&str, &str) {
    let s = s.trim_start();
    match s.find(char::is_whitespace) {
        Some(i) => (&s[..i], &s[i..]),
        None => (s, ""),
    }
}

fn unit_of_token(tok: &str) -> Option<(Unit, f64)> {
    let t = tok.trim_end_matches('.').to_lowercase();
    let t = t.as_str();
    Some(match t {
        "г" | "гр" | "g" => (Unit::G, 1.0),
        "кг" | "kg" => (Unit::G, 1000.0),
        "мл" | "ml" => (Unit::Ml, 1.0),
        "л" | "l" => (Unit::Ml, 1000.0),
        "шт" => (Unit::Pcs, 1.0),
        "ст" => (Unit::Tbsp, 1.0),
        "ч" => (Unit::Tsp, 1.0),
        _ if t.starts_with("ст") && t.contains('л') => (Unit::Tbsp, 1.0),
        _ if t.starts_with('ч') && t.contains('л') => (Unit::Tsp, 1.0),
        _ if t.starts_with("зуб")
            || t.starts_with("шмат")
            || t.starts_with("скиб")
            || t.starts_with("лист")
            || t.starts_with("аркуш")
            || t.starts_with("гілоч")
            || t.starts_with("рулон")
            || t.starts_with("головк") =>
        {
            (Unit::Pcs, 1.0)
        }
        _ if t.starts_with("дрібк") || t.starts_with("жмен") => (Unit::Pinch, 1.0),
        _ if t.starts_with("пуч") || t.starts_with("банк") || t.starts_with("пачк") => {
            (Unit::Pack, 1.0)
        }
        _ => return None,
    })
}

fn match_unit(s: &str) -> Option<(Unit, f64, &str)> {
    let (tok, rest) = split_token(s);
    let (unit, mult) = unit_of_token(tok)?;
    let mut rest = rest;
    if matches!(unit, Unit::Tbsp | Unit::Tsp) {
        let (next, after) = split_token(rest);
        if next.trim_end_matches('.').eq_ignore_ascii_case("л") {
            rest = after;
        }
    }
    Some((unit, mult, rest))
}

/// Trim name residue: leading separators and trailing `— note`.
fn strip_tail(s: &str) -> String {
    let s = s.trim_start_matches(['—', '–', '-', ':', ' ']);
    let cut = s.find(" — ").or_else(|| s.find(" – ")).unwrap_or(s.len());
    s[..cut].trim().to_string()
}

/// Lowercase, drop parentheticals, drop "до смаку" suffixes.
fn clean_name(s: &str) -> String {
    let mut visible = String::new();
    let mut depth = 0usize;
    for c in s.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth > 0 => {}
            _ => visible.push(c),
        }
    }
    let mut name = visible.to_lowercase();
    for suffix in [" до смаку", " за смаком", " за бажанням", " на смак"]
    {
        if let Some(i) = name.find(suffix) {
            name.truncate(i);
        }
    }
    name.trim()
        .trim_end_matches(['.', ',', ';', ':'])
        .trim()
        .to_string()
}

// ----------------------------------------------------------------- time/serves

/// `~2 год 30 хв` = 150, `~30 хв + 1 год` = 90, `~3,5 год` = 210.
fn parse_time_min(text: &str) -> Option<u32> {
    let mut total = 0.0;
    let mut found = false;
    let mut i = 0;
    while i < text.len() {
        if text.as_bytes()[i].is_ascii_digit() {
            if let Some((n, rest)) = parse_number(&text[i..]) {
                i = text.len() - rest.len();
                let tail = text[i..].trim_start().to_lowercase();
                if tail.starts_with("год") {
                    total += n * 60.0;
                    found = true;
                } else if tail.starts_with("хв") {
                    total += n;
                    found = true;
                }
                continue;
            }
        }
        i += 1;
    }
    found.then(|| total.round() as u32)
}

/// `2 особи × 2 дні` = 4.0; `2 особи` = 2.0. Latin `x` and Cyrillic `х` count as `×`.
fn parse_servings(text: &str) -> Option<f32> {
    let normalized: String = text
        .chars()
        .map(|c| match c {
            'x' | 'X' | 'х' | 'Х' | '*' => '×',
            other => other,
        })
        .collect();
    let nums = numbers(&normalized);
    let people = *nums.first()?;
    let days = if normalized.contains('×') {
        nums.get(1).copied().unwrap_or(1.0)
    } else {
        1.0
    };
    (people > 0.0).then_some(people * days)
}

fn numbers(text: &str) -> Vec<f32> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        if text.as_bytes()[i].is_ascii_digit() {
            if let Some((n, rest)) = parse_number(&text[i..]) {
                out.push(n as f32);
                i = text.len() - rest.len();
                continue;
            }
        }
        i += 1;
    }
    out
}

// ---------------------------------------------------------------------- slug

pub fn slugify(title: &str) -> String {
    let mut raw = String::new();
    for c in title.to_lowercase().chars() {
        let t: &str = match c {
            'а' => "a",
            'б' => "b",
            'в' => "v",
            'г' => "h",
            'ґ' => "g",
            'д' => "d",
            'е' => "e",
            'ё' => "e",
            'є' => "ye",
            'ж' => "zh",
            'з' => "z",
            'и' => "y",
            'і' => "i",
            'ї' => "yi",
            'й' => "i",
            'к' => "k",
            'л' => "l",
            'м' => "m",
            'н' => "n",
            'о' => "o",
            'п' => "p",
            'р' => "r",
            'с' => "s",
            'т' => "t",
            'у' => "u",
            'ф' => "f",
            'х' => "kh",
            'ц' => "ts",
            'ч' => "ch",
            'ш' => "sh",
            'щ' => "shch",
            'ъ' => "",
            'ы' => "y",
            'ь' => "",
            'э' => "e",
            'ю' => "yu",
            'я' => "ya",
            'a'..='z' | '0'..='9' => {
                raw.push(c);
                continue;
            }
            _ => "-",
        };
        raw.push_str(t);
    }
    let mut slug = String::with_capacity(raw.len());
    for c in raw.chars() {
        if c == '-' {
            if !slug.ends_with('-') && !slug.is_empty() {
                slug.push('-');
            }
        } else {
            slug.push(c);
        }
    }
    slug.trim_end_matches('-').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const VAULT: &str = r"C:/Users/Admin/Documents/Obsidian/Default/00 Cooking/Книга рецептів";

    fn vault() -> Option<Vault> {
        let dir = Path::new(VAULT);
        if !dir.is_dir() {
            eprintln!("note: vault {VAULT} not found — skipping vault tests");
            return None;
        }
        Some(parse_vault(dir))
    }

    macro_rules! vault_or_skip {
        () => {
            match vault() {
                Some(v) => v,
                None => return,
            }
        };
    }

    #[test]
    #[ignore = "needs Obsidian vault"]
    fn parses_all_46_recipes() {
        let v = vault_or_skip!();
        assert_eq!(v.recipes.len(), 46, "warnings: {:#?}", v.warnings);
    }

    #[test]
    #[ignore = "needs Obsidian vault"]
    fn warnings_touch_at_most_six_files() {
        let v = vault_or_skip!();
        let mut files: Vec<&str> = v.warnings.iter().map(|w| w.file.as_str()).collect();
        files.sort_unstable();
        files.dedup();
        assert!(46 - files.len() >= 40, "warned files: {files:?}");
    }

    #[test]
    #[ignore = "needs Obsidian vault"]
    fn borshch_is_two_and_a_half_hours() {
        let v = vault_or_skip!();
        let b = v.recipes.iter().find(|r| r.title == "Борщ").expect("Борщ");
        assert_eq!(b.time_min, Some(150));
        assert_eq!(b.time_text, "~2 год 30 хв");
        assert_eq!(b.servings, 4.0);
        assert_eq!(b.portions_text, "2 особи × 2 дні");
        assert_eq!(b.kind, RecipeKind::Savory);
        assert_eq!(b.emoji, "🍲");
        assert_eq!(b.slug, "borshch");
    }

    #[test]
    #[ignore = "needs Obsidian vault"]
    fn carbonara_has_a_200g_ingredient() {
        let v = vault_or_skip!();
        let c = v
            .recipes
            .iter()
            .find(|r| r.slug == "pasta-karbonara")
            .expect("Паста Карбонара");
        assert_eq!(c.title, "Паста Карбонара");
        assert_eq!(c.time_min, Some(30));
        assert_eq!(c.emoji, "🍝");
        assert!(
            c.ingredients
                .iter()
                .any(|i| i.unit == Unit::G && (i.qty.unwrap_or(0.0) - 200.0).abs() < 1e-6),
            "{:#?}",
            c.ingredients
        );
    }

    #[test]
    #[ignore = "needs Obsidian vault"]
    fn every_recipe_is_cookable() {
        let v = vault_or_skip!();
        // Фрукты is a buy-and-serve note (2 ingredients, no cooking section): the only
        // exception, and its steps come from "Як подавати" — verified, not invented.
        for r in v.recipes.iter().filter(|r| r.slug != "frukty-na-vybor") {
            assert!(r.ingredients.len() >= 3, "{}: {:#?}", r.slug, r.ingredients);
            assert!(r.steps.len() >= 2, "{}: {:?}", r.slug, r.steps);
        }
        let fruit = v
            .recipes
            .iter()
            .find(|r| r.slug == "frukty-na-vybor")
            .expect("Фрукты");
        assert_eq!(fruit.ingredients.len(), 2);
        assert_eq!(fruit.steps.len(), 3);
    }

    #[test]
    #[ignore = "needs Obsidian vault"]
    fn slugs_are_unique() {
        let v = vault_or_skip!();
        let mut slugs: Vec<&str> = v.recipes.iter().map(|r| r.slug.as_str()).collect();
        let n = slugs.len();
        slugs.sort_unstable();
        slugs.dedup();
        assert_eq!(slugs.len(), n);
    }

    #[test]
    #[ignore = "needs Obsidian vault"]
    fn menu_section_decides_kind_and_emoji() {
        let v = vault_or_skip!();
        let cinnamon = v.recipes.iter().find(|r| r.title == "Синабоны").unwrap();
        assert_eq!(cinnamon.kind, RecipeKind::Sweet);
        assert_eq!(cinnamon.emoji, "🌀");
        // menu order is preserved: Карбонара first, Синабоны first of the sweet block
        assert_eq!(v.recipes[0].slug, "pasta-karbonara");
        let i = v
            .recipes
            .iter()
            .position(|r| r.title == "Синабоны")
            .unwrap();
        assert_eq!(
            v.recipes[i - 1].title,
            "Овощное рагу с курицей (кабачки, баклажаны, морковь, перец, курица)"
        );
    }

    fn ing(raw: &str) -> Ingredient {
        let mut pieces = parse_ingredient(raw);
        assert_eq!(pieces.len(), 1, "expected one ingredient for {raw}");
        pieces.remove(0)
    }

    #[test]
    fn numbers_ranges_and_fractions() {
        assert_eq!(parse_number("200 г").unwrap().0, 200.0);
        assert_eq!(parse_number("1,5 кг").unwrap().0, 1.5);
        assert_eq!(parse_number("0.5 ч. л.").unwrap().0, 0.5);
        assert_eq!(parse_number("1/2 шт.").unwrap().0, 0.5);
        assert_eq!(parse_number("2-3 шт.").unwrap().0, 3.0);
        assert_eq!(parse_number("1,6–1,8 кг").unwrap().0, 1.8);
        assert_eq!(parse_number("~400 г").unwrap().0, 400.0);
        assert!(parse_number("сік лимона").is_none());
    }

    #[test]
    fn units_and_quantities() {
        let cases = [
            ("Спагеті — 200 г", Some(200.0), Unit::G, "спагеті"),
            (
                "Курка ціла — 1,6–1,8 кг",
                Some(1800.0),
                Unit::G,
                "курка ціла",
            ),
            ("Вода — 2,5 л", Some(2500.0), Unit::Ml, "вода"),
            ("Молоко — 200 мл", Some(200.0), Unit::Ml, "молоко"),
            ("Олія — 1 ст. л.", Some(1.0), Unit::Tbsp, "олія"),
            ("1 ч.л. солі", Some(1.0), Unit::Tsp, "солі"),
            ("2 ст.л. олії", Some(2.0), Unit::Tbsp, "олії"),
            ("Сіль — 1 ч. л.", Some(1.0), Unit::Tsp, "сіль"),
            (
                "Чорний перець, паприка — по 1/2 ч. л.",
                Some(0.5),
                Unit::Tsp,
                "чорний перець, паприка",
            ),
            ("Цибуля — 2 шт.", Some(2.0), Unit::Pcs, "цибуля"),
            ("Лимон — 1/2 шт.", Some(0.5), Unit::Pcs, "лимон"),
            ("2 зубці часнику", Some(2.0), Unit::Pcs, "часнику"),
            ("Кріп — пучок", None, Unit::Pack, "кріп"),
            (
                "Ананаси — 1 банка (580 мл)",
                Some(1.0),
                Unit::Pack,
                "ананаси",
            ),
            ("дрібка солі", None, Unit::Pinch, "солі"),
            ("Зелень — жменя", None, Unit::Pinch, "зелень"),
            (
                "Сіль, чорний перець — до смаку",
                None,
                Unit::ToTaste,
                "сіль, чорний перець",
            ),
            ("Олія — для смаження", None, Unit::ToTaste, "олія"),
            ("Тунець — 1 банка (~150 г)", Some(1.0), Unit::Pack, "тунець"),
            (
                "1,5–2 кг сезонних фруктів на два дні",
                Some(2000.0),
                Unit::G,
                "сезонних фруктів на два дні",
            ),
        ];
        for (raw, qty, unit, name) in cases {
            let i = ing(raw);
            assert_eq!(i.qty, qty, "{raw}");
            assert_eq!(i.unit, unit, "{raw}");
            assert_eq!(i.name, name, "{raw}");
            assert_eq!(i.raw, raw);
        }
    }

    #[test]
    fn optional_flag() {
        assert!(ing("1 ст. л. оливкової олії (якщо бекон пісний)").optional == false);
        assert!(ing("Кунжут — 1 ч. л. (за бажанням)").optional);
        assert!(ing("Ковбаса або сосиски — 150 г (за бажанням)").optional);
        assert_eq!(
            ing("Ковбаса або сосиски — 150 г (за бажанням)").qty,
            Some(150.0)
        );
        assert!(ing("Зелень — за бажанням").optional);
        assert!(ing("Васабі або імбир — опційно").optional);
    }

    #[test]
    fn time_text_forms() {
        assert_eq!(parse_time_min("~2 год 30 хв"), Some(150));
        assert_eq!(parse_time_min("~30 хв"), Some(30));
        assert_eq!(parse_time_min("~1 год"), Some(60));
        assert_eq!(parse_time_min("~2 хв"), Some(2));
        assert_eq!(parse_time_min("~3,5 год"), Some(210));
        assert_eq!(parse_time_min("~1 год 15 хв"), Some(75));
        assert_eq!(parse_time_min("~30 хв + 1 год у холодильнику"), Some(90));
        assert_eq!(parse_time_min("невідомо"), None);
    }

    #[test]
    fn servings_from_people_times_days() {
        assert_eq!(parse_servings("2 особи × 2 дні"), Some(4.0));
        assert_eq!(parse_servings("2 особи"), Some(2.0));
        assert_eq!(parse_servings("3 особи × 2 дні"), Some(6.0));
        assert_eq!(parse_servings("без чисел"), None);
    }

    #[test]
    fn parse_servings_accepts_latin_and_cyrillic_x() {
        assert_eq!(parse_servings("2 особи x 2 дні"), Some(4.0));
        assert_eq!(parse_servings("2 особи X 2 дні"), Some(4.0));
        assert_eq!(parse_servings("3 особи х 2 дні"), Some(6.0));
        assert_eq!(parse_servings("3 особи Х 2 дні"), Some(6.0));
        assert_eq!(parse_servings("2 особи × 2 дні"), Some(4.0));
    }

    #[test]
    fn multi_ingredient_and_compound_bullets_split_into_all_ingredients() {
        let list = parse_ingredient("Лавровий лист — 1 шт., паприка — 1 ч. л.");
        assert_eq!(list.len(), 2, "{list:#?}");
        assert_eq!(list[0].name, "лавровий лист");
        assert_eq!(list[0].qty, Some(1.0));
        assert_eq!(list[0].unit, Unit::Pcs);
        assert_eq!(list[1].name, "паприка");
        assert_eq!(list[1].qty, Some(1.0));
        assert_eq!(list[1].unit, Unit::Tsp);

        let list = parse_ingredient("4 жовтки + 1 ціле яйце");
        assert_eq!(list.len(), 2, "{list:#?}");
        assert_eq!(list[0].name, "жовтки");
        assert_eq!(list[0].qty, Some(4.0));
        assert_eq!(list[1].name, "ціле яйце");
        assert_eq!(list[1].qty, Some(1.0));

        let list = parse_ingredient("Сіль, чорний перець — за смаком");
        assert_eq!(list.len(), 1, "{list:#?}");
        assert_eq!(list[0].name, "сіль, чорний перець");
        assert_eq!(list[0].qty, None);
        assert_eq!(list[0].unit, Unit::ToTaste);
    }

    #[test]
    fn parse_ingredient_accepts_ascii_hyphen_and_capital_po() {
        let i = ing("Спагеті - 200 г");
        assert_eq!(i.name, "спагеті");
        assert_eq!(i.qty, Some(200.0));
        assert_eq!(i.unit, Unit::G);

        let i = ing("Перець — По 1/2 ч. л.");
        assert_eq!(i.name, "перець");
        assert_eq!(i.qty, Some(0.5));
        assert_eq!(i.unit, Unit::Tsp);
    }

    #[test]
    fn slugify_transliterates() {
        assert_eq!(slugify("Паста Карбонара"), "pasta-karbonara");
        assert_eq!(slugify("Борщ"), "borshch");
        assert_eq!(slugify("М'ясо по-французски"), "m-yaso-po-frantsuzsky");
        assert_eq!(slugify("👍 Гарячі бутерброди"), "haryachi-buterbrody");
    }

    #[test]
    fn emoji_split() {
        assert_eq!(
            split_emoji("🍝 Паста Карбонара"),
            (Some("🍝".into()), "Паста Карбонара".into())
        );
        assert_eq!(split_emoji("❤️ Салат"), (Some("❤️".into()), "Салат".into()));
        assert_eq!(split_emoji("Тортик"), (None, "Тортик".into()));
    }
}
