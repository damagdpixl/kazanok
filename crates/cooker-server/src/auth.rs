//! Telegram WebApp `initData` verification and stateless bearer tokens.
//!
//! `initData` is signed with a key derived from the bot token; the check-string must exclude
//! both `hash` **and** `signature` (Bot API 8.0+ adds the latter) or every genuine payload fails.

use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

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
        if !(-300..=86_400).contains(&age) {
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

/// A device session token: 32 random bytes, shown once to the client.
pub fn new_token() -> String {
    let mut buf = [0u8; 32];
    rand::RngCore::fill_bytes(&mut rand::rng(), &mut buf);
    hex::encode(buf)
}

/// What the `sessions` table stores; the token itself is never written down.
pub fn token_hash(token: &str) -> String {
    use sha2::Digest;
    hex::encode(Sha256::digest(token.as_bytes()))
}

const LOGIN_LIMIT: usize = 10;
const LOGIN_WINDOW: Duration = Duration::from_secs(15 * 60);

/// Failed password logins per email, in memory: a restart forgives every lockout.
/// shortcut: per-process state, move to the `settings` table if the server ever runs twice.
#[derive(Default)]
pub struct LoginLimiter {
    failures: Mutex<HashMap<String, Vec<Instant>>>,
}

impl LoginLimiter {
    /// False when this email already burned its five failures inside the window.
    pub fn allow(&self, email: &str) -> bool {
        let mut map = self.failures.lock().unwrap();
        let now = Instant::now();
        if map.len() > 1024 {
            // an attacker with a list of emails must not grow the map forever
            map.retain(|_, v| {
                v.retain(|t| now.duration_since(*t) < LOGIN_WINDOW);
                !v.is_empty()
            });
        }
        let (count, empty) = match map.get_mut(email) {
            Some(list) => {
                list.retain(|t| now.duration_since(*t) < LOGIN_WINDOW);
                (list.len(), list.is_empty())
            }
            None => (0, false),
        };
        if empty {
            map.remove(email);
        }
        count < LOGIN_LIMIT
    }

    pub fn fail(&self, email: &str) {
        self.failures
            .lock()
            .unwrap()
            .entry(email.to_string())
            .or_default()
            .push(Instant::now());
    }

    /// A successful login/register forgives earlier failures for that email.
    pub fn clear(&self, email: &str) {
        self.failures.lock().unwrap().remove(email);
    }
}

/// Load the HMAC secret from `settings`, generating and persisting one on first boot. A stored
/// value that is not valid hex is a startup error: a hardcoded fallback key would be public.
pub fn load_or_create_secret(db: &crate::db::Db) -> anyhow::Result<Vec<u8>> {
    match db.setting("auth_secret")? {
        Some(s) => {
            let bytes = hex::decode(&s)
                .map_err(|e| anyhow::anyhow!("stored auth_secret is not valid hex: {e}"))?;
            if bytes.is_empty() {
                anyhow::bail!("stored auth_secret is empty");
            }
            Ok(bytes)
        }
        None => {
            use rand::RngCore;
            let mut buf = [0u8; 32];
            rand::rng().fill_bytes(&mut buf);
            db.set_setting("auth_secret", &hex::encode(buf))?;
            Ok(buf.to_vec())
        }
    }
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

    #[test]
    fn login_limiter_blocks_the_sixth_failure() {
        let lim = LoginLimiter::default();
        for _ in 0..LOGIN_LIMIT {
            assert!(lim.allow("a@b.c"), "attempts up to the limit pass");
            lim.fail("a@b.c");
        }
        assert!(!lim.allow("a@b.c"), "sixth attempt is refused");
        assert!(lim.allow("other@b.c"), "the lockout is per email");
        lim.clear("a@b.c");
        assert!(lim.allow("a@b.c"), "a successful login clears the lockout");
    }

    // T-031: a missing secret is generated and persisted; invalid hex fails, never a fallback key.
    #[test]
    fn stored_secret_must_be_valid_hex() {
        let path = std::env::temp_dir().join(format!(
            "cooker-auth-secret-{}-{}.db",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap()
        ));
        let db = crate::db::Db::open(&path).unwrap();
        let first = load_or_create_secret(&db).unwrap();
        assert_eq!(first.len(), 32);
        assert_ne!(first, b"cooker-fallback-secret".to_vec());
        assert_eq!(
            load_or_create_secret(&db).unwrap(),
            first,
            "the generated secret is persisted and reused"
        );
        db.set_setting("auth_secret", "not-hex!").unwrap();
        assert!(
            load_or_create_secret(&db).is_err(),
            "invalid stored hex must fail startup instead of signing with a known key"
        );
        drop(db);
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{}", path.display(), suffix));
        }
    }
}
