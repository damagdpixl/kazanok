//! Approximate macros from the embedded per-100 g table. Nothing is guessed: an ingredient
//! the table cannot weigh goes to `unknown`, and a mostly-unknown recipe returns `None`.

use crate::data;
use crate::name::normalize_name;
use crate::{Need, Nutrition};

/// Above this share of unweighable/unknown weight the totals would be fiction, so we report None.
const UNKNOWN_SHARE_LIMIT: f64 = 0.30;

/// Known foods whose "to taste"/"pinch" line carries no meaningful weight and must not veto an
/// otherwise weighed recipe: seasonings plus small condiments (oil, sugar). Bulk foods
/// (bread, meat, ...) still count as unknown.
const TO_TASTE_OK: &[&str] = &[
    "sol",
    "pieprz",
    "przyprawy",
    "soda",
    "cynamon",
    "bazylia",
    "koperek",
    "natka",
    "olej",
    "oliwa",
    "cukier",
];

fn is_to_taste(food_key: &str, unit: &str) -> bool {
    matches!(unit.trim().to_lowercase().as_str(), "to_taste" | "pinch")
        && TO_TASTE_OK.contains(&food_key)
}

/// Grams of one ingredient line; `pcs` needs the table's piece estimate.
fn grams(need: &Need, piece_g: f64) -> Option<f64> {
    let qty = need.qty.filter(|q| q.is_finite() && *q > 0.0)?;
    Some(match need.unit.trim().to_lowercase().as_str() {
        "kg" | "l" => qty * 1000.0,
        "tbsp" => qty * 15.0,
        "tsp" => qty * 5.0,
        "g" | "ml" => qty,
        "pcs" if piece_g > 0.0 => qty * piece_g,
        _ => return None,
    })
}

/// Macros of one serving (totals divided by `servings`), rounded to 0.1 — the UI shows ≈ anyway.
/// `known_weight` and `unknown` describe the whole batch, so the caller can show why it is None.
pub fn nutrition(needs: &[Need], servings: f32) -> Nutrition {
    let mut sums = [0.0f64; 4]; // kcal, protein, fat, carbs
    let mut known_weight = 0.0;
    let mut unknown_weight = 0.0;
    let mut unknown = Vec::new();
    let mut major_unweighable = 0usize;

    for need in needs {
        let food = data::food(&normalize_name(&need.name));
        let weight = grams(need, food.map_or(0.0, |f| f.5));
        match (food, weight) {
            (Some(food), Some(weight)) => {
                known_weight += weight;
                for (sum, per_100) in sums.iter_mut().zip([food.1, food.2, food.3, food.4]) {
                    *sum += per_100 * weight / 100.0;
                }
            }
            _ => {
                if weight.is_none() {
                    let known_to_taste = food.is_some_and(|f| is_to_taste(f.0, &need.unit));
                    if !known_to_taste {
                        major_unweighable += 1;
                    }
                }
                unknown_weight += weight.unwrap_or(0.0);
                unknown.push(need.name.clone());
            }
        }
    }

    let total = known_weight + unknown_weight;
    // Unweighable lines contribute no grams, so a count guard catches a recipe whose major
    // ingredient, e.g. bread "to taste", has no weight at all. Salt/pepper "to taste" lines
    // are seasoning, not bulk, and do not veto a recipe whose known weight dominates.
    let enough = known_weight > 0.0
        && major_unweighable == 0
        && unknown_weight / total <= UNKNOWN_SHARE_LIMIT;
    let servings = if servings.is_finite() && servings > 0.0 {
        f64::from(servings)
    } else {
        1.0
    };
    let per_serving = |v: f64| {
        if enough {
            Some((v / servings * 10.0).round() / 10.0)
        } else {
            None
        }
    };

    Nutrition {
        kcal: per_serving(sums[0]),
        protein: per_serving(sums[1]),
        fat: per_serving(sums[2]),
        carbs: per_serving(sums[3]),
        known_weight,
        unknown,
    }
}
