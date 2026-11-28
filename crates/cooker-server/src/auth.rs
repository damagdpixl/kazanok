//! Telegram WebApp `initData` verification and stateless bearer tokens.
//!
//! `initData` is signed with a key derived from the bot token; the check-string must exclude
//! both `hash` **and** `signature` (Bot API 8.0+ adds the latter) or every genuine payload fails.

use hmac::{Hmac, Mac};
use sha2::Sha256;

fn hmac_bytes(key: &[u8], msg: &[u8]) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("hmac accepts any key length");
    mac.update(msg);
    mac.finalize().into_bytes().to_vec()
}

fn hmac_hex(key: &[u8], msg: &[u8]) -> String {
    hex::encode(hmac_bytes(key, msg))
}

fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 2;
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8(out).ok()
}

/// Returns the Telegram user id when the signature is valid and `auth_date` is fresh.
pub fn verify_init_data(init_data: &str, bot_token: &str) -> Option<i64> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    let mut hash = None;
    let mut auth_date = None;
    for part in init_data.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = part.split_once('=')?;
        let v = percent_decode(v)?;
        match k {
            "hash" => hash = Some(v),
            // Bot API 8.0 added `signature`; clients differ on whether it is part of the
            // HMAC data-check-string, so both variants are tried below.
            "auth_date" => {
                auth_date = v.parse::<i64>().ok();
                pairs.push((k.to_string(), v));
            }
            _ => pairs.push((k.to_string(), v)),
        }
    }
    let hash = hash?.to_lowercase();
    if let Some(ts) = auth_date {
        let age = chrono::Utc::now().timestamp() - ts;
        if age > 86_400 || age < -300 {
            return None; // replay window: one day
        }
    }
    let mut sorted = pairs.clone();
    sorted.sort();
    let join = |items: &[(String, String)]| {
        items
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let secret = hmac_bytes(b"WebAppData", bot_token.as_bytes());
    let without_sig: Vec<(String, String)> = sorted.iter().filter(|(k, _)| k != "signature").cloned().collect();
    let ok = hmac_hex(&secret, join(&sorted).as_bytes()) == hash
        || hmac_hex(&secret, join(&without_sig).as_bytes()) == hash;
    if !ok {
        return None;
    }
    let user = pairs.iter().find(|(k, _)| k == "user")?.1.clone();
    let v: serde_json::Value = serde_json::from_str(&user).ok()?;
    v.get("id")?.as_i64()
}

/// `uid.exp.hmac` — stateless, expires, no session table.
pub fn issue_token(secret: &[u8], uid: i64, ttl_days: i64) -> String {
    let exp = chrono::Utc::now().timestamp() + ttl_days * 86_400;
    let body = format!("{uid}.{exp}");
    format!("{body}.{}", hmac_hex(secret, body.as_bytes()))
}

pub fn verify_token(secret: &[u8], token: &str) -> Option<i64> {
    let mut it = token.rsplitn(3, '.');
    let sig = it.next()?;
    let exp = it.next()?.parse::<i64>().ok()?;
    let uid = it.next()?.parse::<i64>().ok()?;
    let body = format!("{uid}.{exp}");
    if hmac_hex(secret, body.as_bytes()) != sig.to_lowercase() {
        return None;
    }
    if exp < chrono::Utc::now().timestamp() {
        return None;
    }
    Some(uid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_round_trip() {
        let secret = b"test-secret";
        let t = issue_token(secret, 42, 1);
        assert_eq!(verify_token(secret, &t), Some(42));
        assert_eq!(verify_token(b"other", &t), None);
    }

    #[test]
    fn percent_decoding() {
        assert_eq!(percent_decode("a%20b+c").as_deref(), Some("a b c"));
    }
}
