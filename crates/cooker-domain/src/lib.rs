//! Pure domain logic for Cooker — shopping aggregation, approximate nutrition, Polish
//! receipt categorisation and plan↔receipt reconciliation.
//!
//! No IO, no clock, no randomness: every function is a deterministic transform of its
//! arguments, so the whole crate is unit-testable and safe to call per request.

mod data;
mod name;
mod nutrition;

pub use name::{canonical_name, normalize_name};
pub use nutrition::nutrition;

use name::{dice, tokens};

/// One recipe ingredient line, in the unit vocabulary of SPEC §4.1.
#[derive(Debug, Clone, PartialEq)]
pub struct Need {
    pub name: String,
    /// `None` for "до смаку" and for quantities the parser could not read.
    pub qty: Option<f64>,
    /// `g` | `ml` | `pcs` | `tbsp` | `tsp` | `pinch` | `to_taste` | `pack`.
    pub unit: String,
}

/// What is already at home; matching names never reach the shopping list.
#[derive(Debug, Clone, PartialEq)]
pub struct PantryItem {
    pub name: String,
    /// `None` = "є вдома", amount unknown — still excludes the product.
    pub qty: Option<f64>,
    pub unit: String,
}

/// One line of the generated shopping list, already rounded up to buyable packs.
#[derive(Debug, Clone, PartialEq)]
pub struct ShoppingItem {
    pub name: String,
    /// Grams / millilitres / pieces actually bought (packages × pack size).
    pub qty: f64,
    pub unit: String,
    pub category: String,
    /// `None` when no pack size is known for the product — then `qty` is the raw need.
    pub packages: Option<u32>,
    pub note: Option<String>,
}

/// Approximate macros for one serving. `None` fields mean "not enough known ingredients".
#[derive(Debug, Clone, PartialEq)]
pub struct Nutrition {
    pub kcal: Option<f64>,
    pub protein: Option<f64>,
    pub fat: Option<f64>,
    pub carbs: Option<f64>,
    /// Total grams of the ingredients that did enter the sum.
    pub known_weight: f64,
    /// Ingredients with no table entry or no way to weigh them — shown, never estimated.
    pub unknown: Vec<String>,
}

/// How one receipt line relates to the planned shopping list.
#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    pub shopping_index: Option<usize>,
    pub receipt_index: usize,
    /// Best token overlap found (0.0 when nothing shares a category).
    pub score: f32,
    pub bought: bool,
}

/// Name + unit after folding to base units, so "1 kg mąka" and "500 g mąka" are one line.
struct Accumulated {
    key: String,
    name: String,
    unit: String,
    qty: f64,
    unknown: bool,
}

/// Merge the ingredients of every planned dish into one list, drop what the pantry covers,
/// and round everything up to whole packages.
pub fn aggregate(needs: &[Need], pantry: &[PantryItem]) -> Vec<ShoppingItem> {
    let mut accumulated: Vec<Accumulated> = Vec::new();
    for need in needs {
        let key = normalize_name(&need.name);
        if key.is_empty() {
            continue;
        }
        let (unit, factor) = base_unit(&need.unit);
        let qty = need.qty.map(|q| q * factor);
        match accumulated
            .iter_mut()
            .find(|a| a.key == key && a.unit == unit)
        {
            Some(line) => {
                line.qty += qty.unwrap_or(0.0);
                line.unknown |= qty.is_none();
            }
            None => accumulated.push(Accumulated {
                key,
                name: need.name.trim().to_string(),
                unit,
                qty: qty.unwrap_or(0.0),
                unknown: qty.is_none(),
            }),
        }
    }

    let pantry: Vec<(String, String, Option<f64>)> = pantry
        .iter()
        .map(|item| {
            let (unit, factor) = base_unit(&item.unit);
            (
                normalize_name(&item.name),
                unit,
                item.qty.map(|q| q * factor),
            )
        })
        .collect();
    accumulated.retain(|line| {
        !pantry
            .iter()
            .any(|(key, unit, qty)| *key == line.key && pantry_covers(*qty, unit, line))
    });

    accumulated
        .into_iter()
        .map(|line| {
            let (qty, packages) = match data::package(&line.key) {
                Some((sizes, unit))
                    if unit == line.unit.as_str() && line.qty > 0.0 && !line.unknown =>
                {
                    let (qty, packages) = round_up(line.qty, sizes);
                    (qty, Some(packages))
                }
                _ => (line.qty, None),
            };
            ShoppingItem {
                name: line.name,
                qty,
                unit: line.unit,
                category: categorize(&line.key).to_string(),
                packages,
                // the raw line stays recoverable when the display form was rewritten
                note: line.unknown.then(|| "qty unknown".to_string()),
            }
        })
        .collect()
}

/// Pantry covers the need when the amount is unknown, or when it is enough in the same base unit.
fn pantry_covers(qty: Option<f64>, unit: &str, line: &Accumulated) -> bool {
    match qty {
        None => true,
        Some(have) => unit == line.unit && have + 1e-9 >= line.qty,
    }
}

/// Smallest pack that fits, or the smallest number of the biggest packs.
fn round_up(qty: f64, sizes: &[f64]) -> (f64, u32) {
    if let Some(&size) = sizes.iter().find(|&&size| qty <= size + 1e-9) {
        return (size, 1);
    }
    let biggest = sizes[sizes.len() - 1];
    let packs = qty / biggest;
    let packs = if (packs - packs.round()).abs() < 1e-9 {
        packs.round()
    } else {
        packs.ceil()
    }
    .max(1.0);
    (biggest * packs, packs as u32)
}

/// kg→g, l→ml, tbsp→15 ml, tsp→5 ml; everything else is its own base unit.
fn base_unit(unit: &str) -> (String, f64) {
    match unit.trim().to_lowercase().as_str() {
        "kg" => ("g".to_string(), 1000.0),
        "l" => ("ml".to_string(), 1000.0),
        "tbsp" => ("ml".to_string(), 15.0),
        "tsp" => ("ml".to_string(), 5.0),
        other => (other.to_string(), 1.0),
    }
}

/// Category of a product name from the Polish receipt dictionary; `other` when unknown.
pub fn categorize(product: &str) -> &'static str {
    data::category(&normalize_name(product)).unwrap_or("other")
}

/// A receipt line counts as bought when it shares a category and its name overlaps enough.
const MATCH_THRESHOLD: f32 = 0.55;

/// Pair every receipt line with the planned shopping line it most likely pays for.
/// One entry per receipt line, in receipt order.
pub fn reconcile(shopping: &[ShoppingItem], receipt_items: &[Need]) -> Vec<Match> {
    receipt_items
        .iter()
        .enumerate()
        .map(|(receipt_index, item)| {
            let normalized = normalize_name(&item.name);
            let words = tokens(&normalized);
            let category = categorize(&item.name);
            let mut best = (None, 0.0f32);
            for (shopping_index, listed) in shopping.iter().enumerate() {
                if categorize(&listed.name) != category {
                    continue;
                }
                let listed = normalize_name(&listed.name);
                let score = dice(&words, &tokens(&listed));
                if score > best.1 {
                    best = (Some(shopping_index), score);
                }
            }
            let bought = best.1 > MATCH_THRESHOLD;
            Match {
                shopping_index: if bought { best.0 } else { None },
                receipt_index,
                score: best.1,
                bought,
            }
        })
        .collect()
}
