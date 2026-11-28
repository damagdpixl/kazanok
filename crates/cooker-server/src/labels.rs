//! Ukrainian category labels used by the UI, and the single mapping from the English keys
//! produced by `cooker-domain` / the OCR sidecar.

pub const CATS: [&str; 16] = [
    "🥬 Овочі",
    "🍎 Фрукти",
    "🥛 Молочне",
    "🥩 М’ясо",
    "🐟 Риба",
    "🍞 Хліб",
    "🍝 Бакалія",
    "🥤 Напої",
    "🍫 Солодке",
    "🥨 Снеки",
    "🧊 Заморозка",
    "🥫 Соуси",
    "🍷 Алкоголь",
    "🧴 Гігієна",
    "🧻 Побутове",
    "📦 Інше",
];

/// English key from the parser → the Ukrainian label from [`CATS`].
pub fn ua_category(en: &str) -> &'static str {
    match en {
        "veg" | "vegetables" => "🥬 Овочі",
        "fruit" => "🍎 Фрукти",
        "dairy" => "🥛 Молочне",
        "meat" => "🥩 М’ясо",
        "fish" => "🐟 Риба",
        "bakery" => "🍞 Хліб",
        "drinks" => "🥤 Напої",
        "sweets" => "🍫 Солодке",
        "snacks" => "🥨 Снеки",
        "frozen" => "🧊 Заморозка",
        "sauces" => "🥫 Соуси",
        "hygiene" => "🧴 Гігієна",
        "household" => "🧻 Побутове",
        "alcohol" => "🍷 Алкоголь",
        _ => "🍝 Бакалія",
    }
}

/// The label without its leading emoji: "🥛 Молочне" → "Молочне".
pub fn strip_emoji(label: &str) -> &str {
    let starts_with_emoji = label.chars().next().is_some_and(|c| !c.is_alphabetic());
    if !starts_with_emoji {
        return label;
    }
    for (i, c) in label.char_indices() {
        if c == ' ' {
            return &label[i + 1..];
        }
    }
    label
}

/// Any spelling the note or the OCR produced → one of [`CATS`].
pub fn canonical_ua(raw: &str) -> String {
    let n = cooker_domain::normalize_name(raw);
    for c in CATS {
        if cooker_domain::normalize_name(strip_emoji(c)) == n {
            return c.to_string();
        }
    }
    match n.as_str() {
        "мясо" | "meat" => "🥩 М’ясо".into(),
        "молочка" | "молочные" | "dairy" => "🥛 Молочне".into(),
        "бакалея" | "grocery" => "🍝 Бакалія".into(),
        "напитки" | "drinks" => "🥤 Напої".into(),
        "сладости" | "sweets" => "🍫 Солодке".into(),
        "рыба" | "fish" => "🐟 Риба".into(),
        _ => "📦 Інше".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_parser_key_lands_on_a_known_label() {
        for key in [
            "veg", "vegetables", "fruit", "dairy", "meat", "fish", "bakery", "drinks", "sweets",
            "snacks", "frozen", "sauces", "hygiene", "household", "alcohol", "other", "",
        ] {
            let label = ua_category(key);
            assert!(CATS.contains(&label), "{key} → {label} not in CATS");
        }
    }

    #[test]
    fn labels_keep_their_emoji_and_canonicalize_without_it() {
        assert_eq!(strip_emoji("🥛 Молочне"), "Молочне");
        assert_eq!(strip_emoji("Овочі"), "Овочі");
        assert_eq!(canonical_ua("Молочне"), "🥛 Молочне");
        assert_eq!(canonical_ua("Снеки"), "🥨 Снеки");
        assert_eq!(canonical_ua("какая-то ерунда"), "📦 Інше");
    }
}
