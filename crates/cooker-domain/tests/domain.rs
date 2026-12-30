use cooker_domain::{
    aggregate, categorize, normalize_name, nutrition, reconcile, Need, PantryItem, ShoppingItem,
};

fn need(name: &str, qty: f64, unit: &str) -> Need {
    Need {
        name: name.into(),
        qty: Some(qty),
        unit: unit.into(),
    }
}

fn loose(name: &str, unit: &str) -> Need {
    Need {
        name: name.into(),
        qty: None,
        unit: unit.into(),
    }
}

fn at_home(name: &str, qty: Option<f64>, unit: &str) -> PantryItem {
    PantryItem {
        name: name.into(),
        qty,
        unit: unit.into(),
    }
}

// ---------------------------------------------------------------- aggregation

#[test]
fn merges_the_same_product_from_several_recipes() {
    let list = aggregate(
        &[
            need("Mleko 2%", 500.0, "ml"),
            need("MLEKO 3,2%", 300.0, "ml"),
        ],
        &[],
    );
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].unit, "ml");
    assert_eq!(list[0].qty, 1000.0, "800 ml rounded up to one 1000 ml pack");
    assert_eq!(list[0].packages, Some(1));
    assert_eq!(list[0].category, "dairy");
    assert_eq!(list[0].note, None);
}

#[test]
fn merges_kg_and_g_into_grams() {
    let list = aggregate(&[need("Mąka", 1.0, "kg"), need("MĄKA", 500.0, "g")], &[]);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].unit, "g");
    assert_eq!(list[0].qty, 2000.0, "1500 g needs the 2 kg pack");
    assert_eq!(list[0].packages, Some(1));
}

#[test]
fn merges_litres_and_millilitres_without_a_pack_size() {
    let list = aggregate(
        &[need("Бульйон", 1.0, "l"), need("бульйон", 500.0, "ml")],
        &[],
    );
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].unit, "ml");
    assert_eq!(list[0].qty, 1500.0);
    assert_eq!(
        list[0].packages, None,
        "no pack table entry -> raw quantity"
    );
}

#[test]
fn spoons_and_teaspoons_become_millilitres() {
    let list = aggregate(&[need("Ocet", 2.0, "tbsp"), need("ocet", 1.0, "tsp")], &[]);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].qty, 35.0);
    assert_eq!(list[0].unit, "ml");
}

#[test]
fn rounds_up_only_above_the_biggest_pack() {
    let list = aggregate(
        &[need("Mleko", 1200.0, "ml"), need("Jajka", 12.0, "pcs")],
        &[],
    );
    assert_eq!(list[0].qty, 2000.0);
    assert_eq!(list[0].packages, Some(2), "1.2 l -> two 1 l cartons");
    assert_eq!(list[1].unit, "pcs");
    assert_eq!(list[1].qty, 30.0);
    assert_eq!(list[1].packages, Some(1));
}

#[test]
fn unknown_products_keep_their_exact_amount() {
    let list = aggregate(&[need("Ciecierzyca", 250.0, "g")], &[]);
    assert_eq!(list[0].qty, 250.0);
    assert_eq!(list[0].packages, None);
    assert_eq!(list[0].category, "other");
}

#[test]
fn to_taste_stays_on_the_list_without_inventing_a_number() {
    let list = aggregate(&[loose("Сіль", "to_taste")], &[]);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].qty, 0.0);
    assert_eq!(list[0].unit, "to_taste");
    assert_eq!(list[0].packages, None);
    assert_eq!(list[0].note.as_deref(), Some("qty unknown"));
}

#[test]
fn pantry_excludes_covered_products_only() {
    let plan = [
        need("Mleko", 800.0, "ml"),
        need("Sól", 5.0, "g"),
        need("Ryż", 500.0, "g"),
        need("Mąka", 1500.0, "g"),
    ];
    let pantry = [
        at_home("MLEKO 1 l", Some(1000.0), "ml"),
        at_home("sól", None, "g"),
        at_home("ryż", Some(100.0), "g"),
        at_home("mąka", Some(500.0), "g"),
    ];
    let list = aggregate(&plan, &pantry);
    let names: Vec<&str> = list.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["Ryż", "Mąka"],
        "enough milk/salt at home, not enough rice/flour"
    );
}

#[test]
fn different_products_are_never_merged() {
    let list = aggregate(
        &[
            need("Mleko", 500.0, "ml"),
            need("Mleko kokosowe", 400.0, "ml"),
        ],
        &[],
    );
    assert_eq!(list.len(), 2);
}

#[test]
fn mixed_unknown_need_is_never_rounded() {
    let list = aggregate(&[loose("Сіль", "g"), need("Сіль", 5.0, "g")], &[]);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].qty, 5.0, "known grams are kept, never inflated to a pack");
    assert_eq!(list[0].packages, None, "qty:null must never be rounded");
    assert_eq!(list[0].note.as_deref(), Some("qty unknown"));

    // control: a purely known need still rounds to its pack
    let list = aggregate(&[need("Сіль", 5.0, "g")], &[]);
    assert_eq!(list[0].packages, Some(1));
    assert_eq!(list[0].qty, 1000.0);
}

// ---------------------------------------------------------------- nutrition

#[test]
fn nutrition_scales_with_quantity_and_piece_weights() {
    let plan = [
        need("Курка", 200.0, "g"),
        need("Яйця", 2.0, "pcs"),
        loose("Сіль", "to_taste"),
    ];
    let food = nutrition(&plan, 2.0);
    assert_eq!(food.known_weight, 310.0, "200 g chicken + 2 x 55 g eggs");
    let kcal = food
        .kcal
        .expect("two known ingredients outweigh a pinch of salt");
    assert!((kcal - 243.65).abs() < 0.06, "per serving kcal = {kcal}");
    assert!(food.protein.is_some() && food.fat.is_some() && food.carbs.is_some());
    assert_eq!(food.unknown, vec!["Сіль"]);
}

#[test]
fn nutrition_refuses_to_guess_when_too_much_is_unknown() {
    let plan = [
        need("Курка", 200.0, "g"),
        need("Чарівний порошок", 300.0, "g"),
    ];
    let food = nutrition(&plan, 1.0);
    assert_eq!(food.kcal, None, "60% of the weight is unaccounted for");
    assert_eq!(food.protein, None);
    assert_eq!(food.fat, None);
    assert_eq!(food.carbs, None);
    assert_eq!(food.known_weight, 200.0);
    assert_eq!(food.unknown, vec!["Чарівний порошок"]);
}

#[test]
fn nutrition_without_any_known_ingredient_is_none() {
    let food = nutrition(&[need("Щось невідоме", 100.0, "g")], 4.0);
    assert_eq!(food.kcal, None);
    assert_eq!(food.known_weight, 0.0);
    assert_eq!(food.unknown.len(), 1);
}

#[test]
fn pieces_without_a_weight_estimate_stay_unknown() {
    let food = nutrition(&[need("Спеції", 1.0, "pcs")], 1.0);
    assert_eq!(food.kcal, None, "a piece of spice has no weight estimate");
    assert_eq!(food.known_weight, 0.0);
}

#[test]
fn nutrition_refuses_when_a_major_unknown_line_cannot_be_weighed() {
    let food = nutrition(
        &[need("Курка", 200.0, "g"), loose("Хліб", "to_taste")],
        1.0,
    );
    assert_eq!(food.kcal, None, "bread is bulk, not a pinch of seasoning");
    assert_eq!(food.unknown, vec!["Хліб"]);

    // control: two weighed ingredients + salt/pepper to taste must stay Some
    let seasoned = [
        need("Курка", 200.0, "g"),
        need("Картопля", 500.0, "g"),
        loose("сіль", "to_taste"),
        loose("перець", "to_taste"),
    ];
    let seasoned = nutrition(&seasoned, 1.0);
    let kcal = seasoned
        .kcal
        .expect("seasoning to taste must not veto a weighed recipe");
    assert!(kcal > 0.0);
    assert_eq!(seasoned.known_weight, 700.0);
    assert_eq!(seasoned.unknown, vec!["сіль", "перець"]);

    // control: known food "to taste" (oil) must not veto a weighed recipe either
    let oiled = [
        need("Курка", 200.0, "g"),
        need("Картопля", 500.0, "g"),
        need("Цибуля", 100.0, "g"),
        loose("Олія", "to_taste"),
    ];
    let oiled = nutrition(&oiled, 1.0);
    assert!(
        oiled.kcal.is_some(),
        "known food to taste (oil) must not veto a weighed recipe"
    );
    assert_eq!(oiled.known_weight, 800.0);

    // a two-line recipe (one weighed + salt to taste) is not "mostly unknown"
    let two = nutrition(&[need("Яйця", 2.0, "pcs"), loose("сіль", "to_taste")], 1.0);
    assert!(two.kcal.is_some());

    // control: unknown with a known gram weight is still rejected
    let control = nutrition(
        &[
            need("Курка", 200.0, "g"),
            need("Чарівний порошок", 300.0, "g"),
        ],
        1.0,
    );
    assert_eq!(control.kcal, None);

    // control: all-known recipe stays Some
    let known = nutrition(&[need("Курка", 200.0, "g")], 1.0);
    assert!(known.kcal.is_some());
}

// ---------------------------------------------------------------- categorisation

#[test]
fn categorises_real_receipt_lines() {
    let receipt = [
        ("MLEKO 2% 1L", "dairy"),
        ("JOGURT NATURALNY 400G", "dairy"),
        ("TWARÓG PÓŁTŁUSTY 250G", "dairy"),
        ("SER GOUDA PLASTRY 150G", "dairy"),
        ("PIERŚ Z KURCZAKA 500G", "meat"),
        ("KIEŁBASA ŚLĄSKA 500G", "meat"),
        ("ŁOSOŚ WĘDZONY 200G", "fish"),
        ("POMIDORY MALINOWE 500G", "veg"),
        ("ZIEMNIAKI 2KG", "veg"),
        ("JABŁKA LIGOL 1KG", "fruit"),
        ("BANANY 1KG", "fruit"),
        ("CHLEB ŻYTNI 500G", "bakery"),
        ("MĄKA PSZENNA 1KG", "grocery"),
        ("RYŻ BASMATI 1KG", "grocery"),
        ("MROŻONE FRYTKI 1KG", "frozen"),
        ("WODA MINERALNA 1,5L", "drinks"),
        ("COCA COLA 2L", "drinks"),
        ("PAPIER TOALETOWY 8SZT", "household"),
        ("CZEKOLADA MLECZNA 100G", "sweets"),
    ];
    for (line, expected) in receipt {
        assert_eq!(categorize(line), expected, "{line}");
    }
}

#[test]
fn categorises_ukrainian_shopping_names() {
    assert_eq!(categorize("Молоко 2%"), "dairy");
    assert_eq!(categorize("Куряче філе"), "meat");
    assert_eq!(categorize("Картопля"), "veg");
    assert_eq!(categorize("Яблука"), "fruit");
    assert_eq!(categorize("Незрозуміле"), "other");
}

#[test]
fn black_pepper_is_grocery_and_paprika_is_veg() {
    assert_eq!(categorize("чорний перець"), "grocery");
    assert_eq!(categorize("Перець чорний мелений"), "grocery");
    assert_eq!(categorize("паприка"), "veg");
    // sweet/bell pepper is paprika, not black pepper
    assert_eq!(normalize_name("солодкий перець"), "papryka");
    assert_eq!(normalize_name("болгарський перець"), "papryka");
    assert_eq!(categorize("солодкий перець"), "veg");
    assert_eq!(categorize("болгарський перець"), "veg");
    assert_eq!(normalize_name("перець"), "pieprz");
}

#[test]
fn black_pepper_reconciles_with_polish_pieprz() {
    let shopping = aggregate(&[need("чорний перець", 10.0, "g")], &[]);
    let matches = reconcile(&shopping, &[need("PIEPRZ", 1.0, "pcs")]);
    assert_eq!(matches[0].shopping_index, Some(0), "{matches:?}");
    assert!(matches[0].bought, "{matches:?}");
}

#[test]
fn cream_cheese_is_dairy() {
    assert_eq!(categorize("крем-сир"), "dairy");
    assert_eq!(categorize("крем-сиру"), "dairy");
    assert_eq!(categorize("крем"), "household");
    // the collapse is token-boundary safe: "krem serowy" keeps its own token
    assert_eq!(normalize_name("krem serowy"), "krem serowy");
    assert_eq!(normalize_name("ser kremowy"), "ser kremowy");
}

// ---------------------------------------------------------------- matching

#[test]
fn matches_receipt_lines_against_the_plan() {
    let plan = [
        need("Mleko 2%", 1000.0, "ml"),
        need("Pierś z kurczaka", 500.0, "g"),
        need("Pomidory", 500.0, "g"),
        need("Chleb żytni", 500.0, "g"),
    ];
    let shopping: Vec<ShoppingItem> = aggregate(&plan, &[]);
    let receipt = [
        need("MLEKO 2% 1L", 1.0, "pcs"),
        need("PIERŚ Z KURCZAKA 500G", 1.0, "pcs"),
        need("POMIDORY MALINOWE 0,5KG", 1.0, "pcs"),
        need("CHLEB ŻYTNI 500G", 1.0, "pcs"),
        need("PAPIER TOALETOWY 8SZT", 1.0, "pcs"),
    ];

    let matches = reconcile(&shopping, &receipt);
    assert_eq!(matches.len(), 5);

    assert_eq!(matches[0].shopping_index, Some(0));
    assert!((matches[0].score - 1.0).abs() < 1e-6);
    assert!(matches[0].bought);

    assert_eq!(matches[1].shopping_index, Some(1));
    assert!(matches[1].bought);

    assert_eq!(matches[2].shopping_index, Some(2));
    assert!(
        matches[2].score > 0.55 && matches[2].score < 1.0,
        "partial overlap still counts: {}",
        matches[2].score
    );
    assert!(matches[2].bought);

    assert_eq!(matches[3].shopping_index, Some(3));
    assert!(matches[3].bought);

    assert_eq!(
        matches[4].shopping_index, None,
        "nothing planned in household"
    );
    assert_eq!(matches[4].score, 0.0);
    assert!(!matches[4].bought);
}

#[test]
fn reconcile_keeps_receipt_order_and_never_crosses_categories() {
    let shopping = vec![ShoppingItem {
        name: "Mleko".into(),
        qty: 1000.0,
        unit: "ml".into(),
        category: "dairy".into(),
        packages: Some(1),
        note: None,
    }];
    let matches = reconcile(
        &shopping,
        &[need("MLEKO", 1.0, "pcs"), need("MIĘSO MIELONE", 500.0, "g")],
    );
    assert_eq!(matches[0].receipt_index, 0);
    assert!(matches[0].bought);
    assert_eq!(matches[1].receipt_index, 1);
    assert!(!matches[1].bought);
    assert_eq!(matches[1].shopping_index, None);
}

// ---------------------------------------------------------------- normalisation

#[test]
fn normalises_polish_and_ukrainian_names() {
    assert_eq!(normalize_name("ŁOSOŚ Wędzony, 2 szt."), "losos wedzony");
    assert_eq!(normalize_name("MLEKO 2% 1L"), "mleko");
    assert_eq!(normalize_name("  Kiełbasa   Śląska "), "kielbasa slaska");
    assert_eq!(
        normalize_name("м'ясо 500 г"),
        "mieso",
        "ukrainian staple -> polish key"
    );
    assert_eq!(normalize_name("0,5 kg mąki"), "maki");
    assert_eq!(normalize_name("---"), "");
}

#[test]
fn reconciles_a_ukrainian_plan_against_a_polish_receipt() {
    let plan = [
        need("Молоко", 1000.0, "ml"),
        need("Куряче філе", 500.0, "g"),
        need("Помідори", 500.0, "g"),
    ];
    let shopping = aggregate(&plan, &[]);
    assert_eq!(shopping[0].category, "dairy");
    assert_eq!(shopping[1].category, "meat");

    let receipt = [
        need("MLEKO 2% 1L", 1.0, "pcs"),
        need("PIERŚ Z KURCZAKA 500G", 1.0, "pcs"),
        need("POMIDORY MALINOWE 0,5KG", 1.0, "pcs"),
    ];
    let matches = reconcile(&shopping, &receipt);
    assert!(
        matches
            .iter()
            .all(|m| m.bought && m.shopping_index.is_some()),
        "{matches:?}"
    );
}
