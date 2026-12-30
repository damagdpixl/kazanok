use cooker_core::{parse_vault, RecipeKind, Unit};
use std::path::PathBuf;

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("vault")
        .join("Книга рецептів")
}

fn fixture_vault() -> cooker_core::Vault {
    parse_vault(&fixture_dir())
}

/// T-041: parser assertions run against a committed fixture vault without the Obsidian vault.
#[test]
fn fixture_vault_parses_without_obsidian_vault() {
    let v = fixture_vault();
    assert_eq!(v.recipes.len(), 2, "warnings: {:#?}", v.warnings);
    assert_eq!(v.recipes[0].slug, "borshch");
    assert_eq!(v.recipes[0].title, "Борщ");
    assert_eq!(v.recipes[0].emoji, "🍲");
    assert_eq!(v.recipes[0].kind, RecipeKind::Savory);
    assert_eq!(v.recipes[0].time_min, Some(150));
    assert_eq!(v.recipes[1].slug, "sup");
    assert_eq!(v.recipes[1].emoji, "🍜");
    assert!(
        v.recipes.iter().all(|r| r.steps.len() >= 2),
        "steps must be parsed: {:#?}",
        v.warnings
    );
}

/// T-012: multi-ingredient and compound `+` bullets yield every ingredient.
#[test]
fn fixture_multi_ingredient_bullets_split() {
    let v = fixture_vault();
    let borshch = v
        .recipes
        .iter()
        .find(|r| r.slug == "borshch")
        .expect("Борщ");
    let names: Vec<&str> = borshch
        .ingredients
        .iter()
        .map(|i| i.name.as_str())
        .collect();
    assert!(names.contains(&"лавровий лист"), "{names:?}");
    assert!(names.contains(&"паприка"), "{names:?}");
    assert!(names.contains(&"жовтки"), "{names:?}");
    assert!(names.contains(&"ціле яйце"), "{names:?}");
    assert_eq!(
        borshch.ingredients.len(),
        6,
        "4 bullets -> 6 ingredients: {:#?}",
        borshch.ingredients
    );
}

/// T-043: Russian section headings parse like Ukrainian ones.
#[test]
fn fixture_russian_headings_parse_ingredients_and_steps() {
    let v = fixture_vault();
    let sup = v.recipes.iter().find(|r| r.slug == "sup").expect("Суп");
    assert_eq!(sup.ingredients.len(), 3, "{:#?}", sup.ingredients);
    assert_eq!(sup.steps.len(), 2, "{:?}", sup.steps);
    assert_eq!(sup.steps[0], "Вскипятить воду.");
}

/// T-044: ASCII hyphen separator and capital-`По` amounts parse.
#[test]
fn fixture_ascii_hyphen_and_uppercase_po_parse() {
    let v = fixture_vault();
    let sup = v.recipes.iter().find(|r| r.slug == "sup").expect("Суп");
    let spaghetti = sup
        .ingredients
        .iter()
        .find(|i| i.name == "спагеті")
        .expect("спагеті");
    assert_eq!(spaghetti.qty, Some(200.0));
    assert_eq!(spaghetti.unit, Unit::G);
    let pepper = sup
        .ingredients
        .iter()
        .find(|i| i.name == "перець")
        .expect("перець");
    assert_eq!(pepper.qty, Some(0.5));
    assert_eq!(pepper.unit, Unit::Tsp);
}

/// T-042: Latin `x` and Cyrillic `х` multiply servings like `×`.
#[test]
fn fixture_servings_accept_latin_and_cyrillic_x() {
    let v = fixture_vault();
    let borshch = v
        .recipes
        .iter()
        .find(|r| r.slug == "borshch")
        .expect("Борщ");
    assert_eq!(borshch.servings, 4.0);
    let sup = v.recipes.iter().find(|r| r.slug == "sup").expect("Суп");
    assert_eq!(sup.servings, 4.0);
}
