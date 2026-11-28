//! Ukrainian category labels used by the UI, and the single mapping from the English keys
//! produced by `cooker-domain` / the OCR sidecar.

pub const CATS: [&str; 6] = ["Овочі", "Молочне", "М’ясо", "Бакалія", "Хліб", "Інше"];

pub fn ua_category(en: &str) -> &'static str {
    match en {
        "dairy" => "Молочне",
        "meat" | "fish" => "М’ясо",
        "veg" | "fruit" => "Овочі",
        "bakery" => "Хліб",
        "household" => "Інше",
        _ => "Бакалія",
    }
}

/// Any spelling the note or the OCR produced → one of [`CATS`].
pub fn canonical_ua(raw: &str) -> String {
    let n = cooker_domain::normalize_name(raw);
    for c in CATS {
        if cooker_domain::normalize_name(c) == n {
            return c.to_string();
        }
    }
    match n.as_str() {
        "мясо" | "meat" => "М’ясо".into(),
        "молочка" | "молочные" | "dairy" => "Молочне".into(),
        "бакалея" | "grocery" => "Бакалія".into(),
        _ => "Інше".into(),
    }
}
