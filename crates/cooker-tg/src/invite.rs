//! Invite codes: 6 chars of Crockford base32 (no I, L, O, U), uppercase.
//!
//! `create_invite` in the store must retry on a UNIQUE collision; `new_code` supplies the value.

use rand::Rng;

pub const CODE_LEN: usize = 6;

/// Crockford base32: digits plus A-Z without I, L, O, U (no look-alikes, no accidental words).
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Six random characters from [`ALPHABET`]. Pure, so tests can seed the RNG.
pub fn generate_code(rng: &mut impl Rng) -> String {
    (0..CODE_LEN)
        .map(|_| ALPHABET[rng.random_range(0..ALPHABET.len())] as char)
        .collect()
}

/// Code from the OS-seeded thread RNG. The server calls this from `Store::create_invite`.
pub fn new_code() -> String {
    generate_code(&mut rand::rng())
}

/// Canonical code from a `/start` payload (`inv_ab12cd` → `AB12CD`), or `None` if malformed.
/// Validating here means the store only ever sees one casing and one alphabet.
pub fn invite_code(payload: &str) -> Option<String> {
    let code = payload.strip_prefix("inv_")?.trim().to_ascii_uppercase();
    let ok = code.len() == CODE_LEN && code.bytes().all(|b| ALPHABET.contains(&b));
    ok.then_some(code)
}

/// `https://t.me/<bot>?start=inv_<code>` — what `/invite` replies with.
pub fn invite_link(bot_username: &str, code: &str) -> String {
    format!(
        "https://t.me/{}?start=inv_{code}",
        bot_username.trim_start_matches('@')
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{rngs::StdRng, SeedableRng};

    #[test]
    fn code_shape_is_six_crockford_chars() {
        let mut rng = StdRng::seed_from_u64(7);
        let mut seen = std::collections::HashSet::new();
        for _ in 0..2_000 {
            let code = generate_code(&mut rng);
            assert_eq!(code.len(), CODE_LEN);
            assert!(code.bytes().all(|b| ALPHABET.contains(&b)), "{code}");
            assert!(!code.bytes().any(|b| b"I L O U".contains(&b)), "{code}");
            seen.insert(code);
        }
        // 32^6 space: 2k draws should not repeat, a constant generator would.
        assert!(seen.len() > 1_990, "only {} distinct", seen.len());
    }

    #[test]
    fn payload_is_lowercased_and_validated() {
        assert_eq!(invite_code("inv_ab12cd").as_deref(), Some("AB12CD"));
        assert_eq!(invite_code("inv_AB12CD").as_deref(), Some("AB12CD"));
        assert_eq!(invite_code("ab12cd"), None, "prefix required");
        assert_eq!(invite_code("inv_AB12C"), None, "too short");
        assert_eq!(invite_code("inv_AB12CDX"), None, "too long");
        assert_eq!(invite_code("inv_AB12CI"), None, "I is not in the alphabet");
        assert_eq!(invite_code("inv_AB12CL"), None);
        assert_eq!(invite_code("inv_AB12CO"), None);
        assert_eq!(invite_code("inv_AB12CU"), None);
        assert_eq!(invite_code("inv_"), None);
    }

    #[test]
    fn link_has_the_start_payload() {
        assert_eq!(
            invite_link("@Cooker_sdfglkjhsdgkhjfl_bot", "AB12CD"),
            "https://t.me/Cooker_sdfglkjhsdgkhjfl_bot?start=inv_AB12CD"
        );
    }
}
