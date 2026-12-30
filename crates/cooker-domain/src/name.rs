//! One canonical spelling per product, so aggregation, pantry exclusion and receipt
//! reconciliation all compare the same strings.

use crate::data::UA_TO_PL;

/// Latin diacritics folded to ASCII. Cyrillic is not transliterated; it is keyed through
/// `UA_TO_PL` so Polish "ser" and Ukrainian "сир" line up.
fn fold(c: char) -> char {
    match c {
        'ą' | 'Ą' => 'a',
        'ć' | 'Ć' => 'c',
        'ę' | 'Ę' => 'e',
        'ł' | 'Ł' => 'l',
        'ń' | 'Ń' => 'n',
        'ó' | 'Ó' => 'o',
        'ś' | 'Ś' => 's',
        'ź' | 'Ź' | 'ż' | 'Ż' => 'z',
        'é' | 'É' | 'è' | 'ê' => 'e',
        'ü' | 'Ü' => 'u',
        'ö' | 'Ö' => 'o',
        'ä' | 'Ä' | 'á' | 'Á' | 'à' => 'a',
        'í' | 'Í' => 'i',
        'ñ' | 'Ñ' => 'n',
        'ß' => 's',
        _ => c,
    }
}

/// Measure words carry no product identity: "MLEKO 2% 1L" and "mleko 500 ml" are one product.
const MEASURES: &[&str] = &[
    // polish
    "g",
    "gr",
    "gram",
    "gramy",
    "gramow",
    "kg",
    "ml",
    "l",
    "litr",
    "litry",
    "litrow",
    "szt",
    "sztuk",
    "sztuki",
    "sztuka",
    "opak",
    "opakowanie",
    "opakowania",
    "paczka",
    "pak",
    "luz",
    "luzem",
    "lyzka",
    "lyzki",
    "lyzek",
    "lyzeczka",
    "lyzeczki",
    "szklanka",
    "garsc",
    "szczypta",
    "op",
    // canonical unit vocabulary shared with cooker-core
    "pcs",
    "pack",
    "pinch",
    "tbsp",
    "tsp",
    "x",
    // ukrainian
    "г",
    "гр",
    "кг",
    "мл",
    "л",
    "шт",
    "штук",
    "штуки",
    "пач",
    "пачка",
    "ложка",
    "ложки",
    "ст",
    "ч",
    "склянка",
    "дрібка",
    "щіпка",
    "жменя",
];

/// Lower-case, diacritics folded, punctuation dropped, measure words dropped, spaces collapsed.
///
/// Ukrainian staples become their Polish key, so a plan written in Ukrainian and a Polish
/// receipt produce comparable names.
pub fn normalize_name(s: &str) -> String {
    let mut flat = String::with_capacity(s.len());
    for ch in s.chars() {
        for c in fold(ch).to_lowercase() {
            if c.is_alphanumeric() {
                flat.push(c);
            } else if !matches!(c, '\'' | '\u{2019}' | '`') {
                // apostrophes are dropped, not split on: "м'ясо" -> "мясо"
                flat.push(' ');
            }
        }
    }
    let tokens: Vec<&str> = flat
        .split_whitespace()
        .filter(|t| !is_noise(t))
        .collect();
    let mut words: Vec<&str> = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        if let Some((pl, len)) = multiword_alias(&tokens[i..]) {
            words.push(pl);
            i += len;
        } else {
            words.push(canonical(tokens[i]));
            i += 1;
        }
    }
    // Cream cheese ("крем-сир") is a dairy product, not cosmetic cream + cheese. Collapse
    // whole token pairs only, so "krem serowy" / "ser kremowy" are not corrupted.
    let mut out: Vec<&str> = Vec::with_capacity(words.len());
    let mut i = 0;
    while i < words.len() {
        if i + 1 < words.len()
            && ((words[i] == "krem" && words[i + 1] == "ser")
                || (words[i] == "ser" && words[i + 1] == "krem"))
        {
            out.push("ser");
            i += 2;
        } else {
            out.push(words[i]);
            i += 1;
        }
    }
    out.join(" ")
}

/// Longest multiword Ukrainian alias at the start of `tokens`; returns (Polish key, word count).
fn multiword_alias(tokens: &[&str]) -> Option<(&'static str, usize)> {
    UA_TO_PL
        .iter()
        .filter_map(|&(ua, pl)| {
            let words: Vec<&str> = ua.split_whitespace().collect();
            if words.len() > 1 && tokens.starts_with(&words) {
                Some((pl, words.len()))
            } else {
                None
            }
        })
        .max_by_key(|&(_, len)| len)
}

/// "500", "1l", "2szt", "0 5kg" and bare units say how much, not what.
fn is_noise(token: &str) -> bool {
    let unit = token.trim_start_matches(|c: char| c.is_numeric());
    unit.is_empty() || MEASURES.contains(&unit)
}

/// Polish key of a Ukrainian staple; anything else is already canonical.
fn canonical(token: &str) -> &str {
    UA_TO_PL
        .iter()
        .find(|(ukrainian, _)| *ukrainian == token)
        .map_or(token, |(_, polish)| polish)
}

/// Words of an already normalised name.
pub(crate) fn tokens(name: &str) -> Vec<&str> {
    name.split_whitespace().collect()
}

/// First four characters: Polish and Ukrainian inflect at the end ("kurczak"/"kurczaka",
/// "mleko"/"mleka"), so exact equality would miss most real pairs.
/// shortcut: fixed 4-char stems, swap in a real stemmer if false merges ever show up.
fn stem(word: &str) -> Option<&str> {
    if word.chars().count() < 4 {
        return None;
    }
    let mut end = 0;
    for (taken, (i, c)) in word.char_indices().enumerate() {
        if taken == 4 {
            break;
        }
        end = i + c.len_utf8();
    }
    Some(&word[..end])
}

fn same_word(a: &str, b: &str) -> bool {
    a == b
        || match (stem(a), stem(b)) {
            (Some(a), Some(b)) => a == b,
            _ => false,
        }
}

/// Sørensen–Dice overlap of two token multisets, 0.0..=1.0.
pub(crate) fn dice(a: &[&str], b: &[&str]) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let mut used = vec![false; b.len()];
    let mut common = 0usize;
    for x in a {
        if let Some(i) = (0..b.len()).find(|&i| !used[i] && same_word(x, b[i])) {
            used[i] = true;
            common += 1;
        }
    }
    2.0 * common as f32 / (a.len() + b.len()) as f32
}

/// Case endings that are almost never a nominative singular in food names, longest first.
/// Only stripped when at least four characters remain, so "вода" is never cut to "вод".
const OBLIQUE: &[&str] = &[
    "ями", "ами", "ях", "ах", "ach", "ami", "ów", "om", "em", "ов", "ев", "ів", "ям", "ам", "у",
    "ю", "и", "і",
];

/// Nominative/plural/adjective forms that end in `у`/`и` but must stay as written.
const KEEP: &[&str] = &["сметана", "сметани", "сметану", "сметані", "сметаною"];

/// A display form that reads like a nominative: the raw name with one oblique ending removed.
/// The note keeps the raw text; this is only for the shopping list and for merging.
///
/// shortcut: a fixed ending list, no dictionary — ambiguous nominatives ("вода", "капуста") are
/// left untouched because the stem would drop below four characters.
pub fn canonical_name(raw: &str) -> String {
    let trimmed = raw.trim();
    let mut out: Vec<String> = Vec::with_capacity(4);
    for token in trimmed.split_whitespace() {
        out.push(strip_one(token));
    }
    out.join(" ")
}

/// A stem ending in a doubled consonant is a plural with a doubled stem ("панчетти"), not an
/// oblique case — cutting it would produce "панчетт".
fn doubled(stem: &str) -> bool {
    let c: Vec<char> = stem.chars().collect();
    c.len() >= 2 && c[c.len() - 1] == c[c.len() - 2] && "мнлсрпквджзбгфхцчшщт".contains(c[c.len() - 1])
}

fn strip_one(token: &str) -> String {
    let lower = token.to_lowercase();
    if KEEP.contains(&lower.as_str()) {
        return token.to_string();
    }
    for end in OBLIQUE {
        if let Some(stem) = lower.strip_suffix(end) {
            if stem.chars().count() >= 4 && token.len() >= stem.len() && !doubled(stem) {
                // Nominative plurals in -ки/-ці/-ги/-хи/-жі/-чі/-ші/-щі are not oblique cases.
                if matches!(*end, "и" | "і")
                    && stem
                        .chars()
                        .last()
                        .is_some_and(|c| "кцгхжчшщ".contains(c))
                {
                    continue;
                }
                return token[..stem.len()].to_string();
            }
        }
    }
    token.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_name_strips_oblique_endings_but_keeps_nominatives() {
        assert_eq!(canonical_name("часнику"), "часник");
        assert_eq!(canonical_name("помідори"), "помідор");
        assert_eq!(canonical_name("вода"), "вода");
        assert_eq!(canonical_name("капуста"), "капуста");
        assert_eq!(canonical_name("šunka"), "šunka");
    }

    #[test]
    fn canonical_name_keeps_the_raw_token_when_nothing_is_stripped() {
        assert_eq!(canonical_name("панчетти"), "панчетти");
        assert_eq!(canonical_name("  сі instanceName  "), "сі instanceName");
    }

    #[test]
    fn canonical_name_keeps_nominative_plurals_and_adjectives() {
        assert_eq!(canonical_name("куряче філе"), "куряче філе");
        assert_eq!(canonical_name("сосиски"), "сосиски");
        assert_eq!(canonical_name("огірки"), "огірки");
        assert_eq!(canonical_name("вершкове масло"), "вершкове масло");
        assert_eq!(canonical_name("сметани 18%"), "сметани 18%");
        // real oblique genitive still normalises
        assert_eq!(canonical_name("часнику"), "часник");
    }

    #[test]
    fn normalize_name_drops_ukrainian_spoon_abbreviations() {
        assert_eq!(normalize_name("2 ст. л. олії"), "олії");
        assert_eq!(normalize_name("1 ч. л. солі"), "солі");
        assert_eq!(normalize_name("2–3 ст. л. на смаження"), "на смаження");
        // Polish forms still normalise
        assert_eq!(normalize_name("2 łyżki mąki"), "maki");
        // token-boundary safe cream-cheese collapse
        assert_eq!(normalize_name("krem serowy"), "krem serowy");
        assert_eq!(normalize_name("ser kremowy"), "ser kremowy");
    }
}
