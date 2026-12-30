//! HTTP surface. Same shape the Mini App was built against (see SPEC §4.3 and web/index.html).

use std::collections::HashMap;
use std::sync::Arc;

use axum::{
    extract::{DefaultBodyLimit, Extension, Multipart, Path, Query, State},
    http::{header, Request, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post},
    Json, Router,
};
use serde_json::{json, Value};

use crate::db::{now, today, Db};
use rusqlite::{params, OptionalExtension};
use crate::labels::ua_category;
use crate::{auth, labels, photos, receipts, snapshot, vault, AppState};

pub type St = Arc<AppState>;

const INDEX_HTML: &str = include_str!("../../../web/index.html");

#[derive(Clone, Copy)]
pub struct UserId(pub i64);

#[derive(Debug)]
pub struct ApiErr(pub StatusCode, pub String);

impl IntoResponse for ApiErr {
    fn into_response(self) -> Response {
        (
            self.0,
            Json(json!({"error": {"code": self.0.as_u16(), "message": self.1}})),
        )
            .into_response()
    }
}

impl From<anyhow::Error> for ApiErr {
    fn from(e: anyhow::Error) -> Self {
        ApiErr(StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}"))
    }
}

impl From<rusqlite::Error> for ApiErr {
    fn from(e: rusqlite::Error) -> Self {
        ApiErr(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
    }
}

pub(crate) fn bad(msg: impl Into<String>) -> ApiErr {
    ApiErr(StatusCode::BAD_REQUEST, msg.into())
}

pub(crate) fn valid_day(s: &str) -> bool {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}

pub fn router(state: St) -> Router {
    let public = Router::new()
        .route("/", get(index))
        .route("/index.html", get(index))
        .route("/api/health", get(health))
        .route("/api/auth", post(auth_init))
        .route("/api/auth/dev", post(auth_dev))
        .route("/api/auth/login", post(auth_login))
        .route("/api/auth/register", post(auth_register))
        .route("/api/auth/logout", post(auth_logout))
        .route("/assets/{*path}", get(asset))
        .route("/photos/{*name}", get(photo_file))
        .route("/api/diag", post(diag));

    let protected = Router::new()
        .route("/api/bootstrap", get(bootstrap))
        .route("/api/refresh", post(refresh))
        .route("/api/recipe/{slug}", get(recipe))
        .route("/api/plan", get(plan_get).post(plan_set).delete(plan_del))
        .route("/api/shopping", get(shopping_get).post(shopping_add))
        .route("/api/shopping/generate", post(shopping_generate))
        .route("/api/shopping/{id}", patch(shopping_patch))
        .route("/api/pantry", get(pantry_get).post(pantry_add))
        .route("/api/pantry/{id}", delete(pantry_del))
        .route("/api/receipts", get(receipts_get).post(receipts_post))
        .route("/api/receipts/{id}/photo", get(receipt_photo))
        .route(
            "/api/snapshot",
            post(snapshot::create).layer(DefaultBodyLimit::max(snapshot::MAX_BODY)),
        )
        .route("/api/snapshot/latest", get(snapshot::latest))
        .route("/api/snapshot/list", get(snapshot::list))
        .route("/api/recipes/{slug}/photo", post(recipe_photo_post))
        .route("/api/recipes/{slug}/photo/{id}", delete(recipe_photo_delete))
        .route(
            "/api/receipts/{id}",
            patch(receipts_patch).delete(receipts_delete),
        )
        .route("/api/stats", get(stats))
        .route("/api/sync/state", get(crate::sync::state))
        .route("/api/sync/pull", get(crate::sync::pull))
        .route(
            "/api/sync/push",
            post(crate::sync::push).layer(DefaultBodyLimit::max(256 * 1024)),
        )
        .layer(middleware::from_fn_with_state(state.clone(), require_auth));

    public
        .merge(protected)
        .fallback(get(index))
        // 1.2 P7 (J36a): 32 MB covers the largest receipt photo; sync stays capped at 256 KiB
        .layer(DefaultBodyLimit::max(32 * 1024 * 1024))
        .with_state(state)
}

async fn index(State(st): State<St>) -> Response {
    // Never let a WebView serve a stale page: the app changes often and a cached build looks
    // like a broken login. Assets keep their long-lived immutable cache.
    let no_store = (header::CACHE_CONTROL, "no-store, must-revalidate");
    // Dev reads the page from disk so a CSS tweak doesn't need a Rust rebuild; prod uses the embedded copy.
    if !st.cfg.prod {
        if let Ok(bytes) = tokio::fs::read("web/index.html").await {
            return (
                [(header::CONTENT_TYPE, "text/html; charset=utf-8"), no_store],
                bytes,
            )
                .into_response();
        }
    }
    (
        [(header::CONTENT_TYPE, "text/html; charset=utf-8"), no_store],
        INDEX_HTML,
    )
        .into_response()
}

/// Cap for one `/api/diag` log line: the endpoint is public, so a caller must not be able to
/// fill the log or the disk with an arbitrarily large body.
const DIAG_CAP: usize = 2048;

fn diag_line(body: &str, prod: bool) -> Option<String> {
    if prod {
        return None;
    }
    let preview: String = body.chars().take(DIAG_CAP).collect();
    Some(format!("diag: {preview}"))
}

/// Public, write-nothing endpoint used only while the Telegram login is being debugged: it logs
/// whether the WebView had the Telegram SDK and how long initData was. No identifiers inside.
async fn diag(State(st): State<St>, Json(body): Json<Value>) -> StatusCode {
    if st.cfg.prod {
        return StatusCode::NOT_FOUND;
    }
    if let Some(line) = diag_line(&body.to_string(), st.cfg.prod) {
        eprintln!("{line}");
    }
    StatusCode::NO_CONTENT
}

/// True when `path` is a plain relative path safely under the served root. Rejects `..`,
/// backslashes (on Windows `Path::join` treats them as separators and a root-relative path
/// discards the root), leading `/` and any non-normal component.
pub(crate) fn safe_rel_path(path: &str) -> bool {
    if path.is_empty() || path.contains("..") || path.contains('\\') || path.starts_with('/') {
        return false;
    }
    std::path::Path::new(path)
        .components()
        .all(|c| matches!(c, std::path::Component::Normal(_)))
}

/// Dish photos and credits. Reads only inside `COOKER_ASSETS_DIR`; anything with `..` is refused,
/// so a hostile URL cannot walk out of the assets tree.
async fn asset(State(st): State<St>, Path(path): Path<String>) -> Response {
    if !safe_rel_path(&path) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let file = st.cfg.assets_dir.join(&path);
    match tokio::fs::read(&file).await {
        Ok(bytes) => {
            let mime = match file.extension().and_then(|e| e.to_str()).unwrap_or("") {
                "webp" => "image/webp",
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "svg" => "image/svg+xml",
                "css" => "text/css; charset=utf-8",
                "json" => "application/json",
                "md" => "text/plain; charset=utf-8",
                _ => "application/octet-stream",
            };
            (
                [
                    (header::CONTENT_TYPE, mime),
                    (header::CACHE_CONTROL, "public, max-age=604800, immutable"),
                ],
                bytes,
            )
                .into_response()
        }
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn health(State(st): State<St>) -> Result<Json<Value>, ApiErr> {
    let recipes: i64 = st
        .db
        .with(|c| c.query_row("SELECT COUNT(*) FROM recipes", [], |r| r.get(0)))?;
    // 1.2 P5: how old the parsed vault is, so a missing /vault copy is visible
    let vault_age: Option<i64> = st
        .db
        .with(|c| {
            c.query_row(
                "SELECT CAST((julianday('now') - julianday(MAX(parsed_at))) * 86400 AS INTEGER) FROM recipes",
                [],
                |r| r.get::<_, Option<i64>>(0),
            )
        })
        .ok()
        .flatten();
    Ok(Json(json!({
        "ok": true,
        "recipes": recipes,
        "version": env!("CARGO_PKG_VERSION"),
        "vault_age": vault_age,
    })))
}

async fn auth_init(State(st): State<St>, Json(body): Json<Value>) -> Result<Json<Value>, ApiErr> {
    let init = body
        .get("init_data")
        .and_then(|v| v.as_str())
        .ok_or_else(|| bad("init_data missing"))?;
    let token = st
        .cfg
        .bot_token
        .as_deref()
        .ok_or(ApiErr(StatusCode::SERVICE_UNAVAILABLE, "bot token not configured".into()))?;
    let uid = match auth::verify_init_data(init, token) {
        Some(u) => u,
        None => {
            // Diagnostic line only — no user data, no hash. Lets us tell "no initData" from
            // "stale" and "wrong bot token" without a debugger on the phone.
            eprintln!(
                "auth: initData rejected (len={}, fields={:?})",
                init.len(),
                init.split('&').filter_map(|kv| kv.split('=').next()).collect::<Vec<_>>()
            );
            return Err(ApiErr(StatusCode::UNAUTHORIZED, "bad initData".into()));
        }
    };
    if !st.db.user_exists(uid)? {
        return Err(ApiErr(StatusCode::FORBIDDEN, "no access".into()));
    }
    let token = auth::issue_token(&st.secret, uid, 30);
    Ok(Json(json!({"token": token, "user": {"id": uid}})))
}

async fn auth_dev(State(st): State<St>, Json(body): Json<Value>) -> Result<Json<Value>, ApiErr> {
    // Dev-only: in prod neither this route nor the key-as-bearer path is accepted (HANDOFF-auth #6).
    if st.cfg.prod {
        return Err(ApiErr(StatusCode::NOT_FOUND, "not found".into()));
    }
    let key = body.get("key").and_then(|v| v.as_str()).unwrap_or("");
    match (&st.cfg.dev_key, key) {
        (Some(want), got) if want == got => {
            let token = auth::issue_token(&st.secret, st.cfg.owner_id, 30);
            Ok(Json(json!({"token": token, "user": {"id": st.cfg.owner_id}})))
        }
        _ => Err(ApiErr(StatusCode::UNAUTHORIZED, "bad dev key".into())),
    }
}

fn bearer(headers: &axum::http::HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|v| v.trim())
}

/// A valid hash of random bytes, verified when the email is unknown: a miss costs the same
/// Argon2id work as a wrong password, so timing does not reveal which accounts exist.
fn dummy_hash() -> &'static str {
    static DUMMY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DUMMY.get_or_init(|| {
        use argon2::PasswordHasher;
        let mut secret = [0u8; 32];
        rand::RngCore::fill_bytes(&mut rand::rng(), &mut secret);
        let salt = argon2::password_hash::SaltString::encode_b64(&[9u8; 16]).unwrap();
        let params = argon2::Params::new(19456, 2, 1, None).unwrap();
        argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params)
            .hash_password(&secret, &salt)
            .unwrap()
            .to_string()
    })
}

/// Password login for a device: argon2id verify off the async thread, then a session token.
async fn auth_login(
    State(st): State<St>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiErr> {
    let email = body
        .get("email")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_lowercase();
    let password = body.get("password").and_then(|v| v.as_str()).unwrap_or("");
    let device = body
        .get("device")
        .and_then(|v| v.as_str())
        .map(|d| d.chars().take(64).collect::<String>());
    if email.is_empty() || password.is_empty() {
        return Err(ApiErr(StatusCode::UNAUTHORIZED, "invalid credentials".into()));
    }
    if !st.login.allow(&email) {
        return Err(ApiErr(
            StatusCode::TOO_MANY_REQUESTS,
            "too many attempts, try again later".into(),
        ));
    }

    let row: Option<(i64, Option<String>, Option<String>)> = st.db.with(|c| {
        c.query_row(
            "SELECT id, name, pass_hash FROM users WHERE email = ?1",
            [&email],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(other),
        })
    })?;

    let known = row.as_ref().map(|r| r.2.is_some()).unwrap_or(false);
    let stored = row
        .as_ref()
        .and_then(|r| r.2.clone())
        .unwrap_or_else(|| dummy_hash().to_string());
    let password = password.to_string();
    let ok = tokio::task::spawn_blocking(move || {
        use argon2::PasswordVerifier;
        argon2::PasswordHash::new(&stored)
            .map(|p| argon2::Argon2::default().verify_password(password.as_bytes(), &p).is_ok())
            .unwrap_or(false)
    })
    .await
    .unwrap_or(false);
    let Some((id, name, _)) = row.filter(|_| known && ok) else {
        st.login.fail(&email);
        return Err(ApiErr(StatusCode::UNAUTHORIZED, "invalid credentials".into()));
    };

    st.login.clear(&email);
    let token = auth::new_token();
    let token_hash = auth::token_hash(&token);
    st.db.with(|c| {
        c.execute(
            "INSERT INTO sessions (token_hash, user_id, device, created_at, last_seen)
             VALUES (?1,?2,?3,?4,?4)",
            rusqlite::params![token_hash, id, device, now()],
        )?;
        Ok(())
    })?;
    Ok(Json(json!({
        "token": token,
        "user": { "id": id, "email": email, "name": name },
    })))
}


/// Invite-only registration (1.2 P7, J34a): a valid unused code, then the same session shape as login.
async fn auth_register(
    State(st): State<St>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiErr> {
    let code = body.get("code").and_then(|v| v.as_str()).unwrap_or("").trim().to_uppercase();
    let email = body
        .get("email")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_lowercase();
    let password = body.get("password").and_then(|v| v.as_str()).unwrap_or("");
    if code.is_empty() || email.is_empty() || password.len() < 8 {
        if !email.is_empty() {
            st.login.fail(&email);
        }
        return Err(bad("code, email and a password of 8+ characters are required"));
    }
    if !st.login.allow(&email) {
        return Err(ApiErr(
            StatusCode::TOO_MANY_REQUESTS,
            "too many attempts, try again later".into(),
        ));
    }
    // one transaction: the code is consumed only if the user insert lands
    let created: (i64, String) = match st.db.tx(|tx| -> Result<(i64, String), ApiErr> {
        let row: (Option<i64>, i64) = tx
            .query_row(
                "SELECT used_by, expires_at_ms FROM invites WHERE code = ?1",
                params![code],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => ApiErr(StatusCode::BAD_REQUEST, "unknown code".into()),
                other => ApiErr(StatusCode::INTERNAL_SERVER_ERROR, other.to_string()),
            })?;
        let (used_by, expires) = row;
        if used_by.is_some() {
            return Err(ApiErr(StatusCode::BAD_REQUEST, "code already used".into()));
        }
        let now_ms = crate::db::now_ms();
        if expires > 0 && expires < now_ms {
            return Err(ApiErr(StatusCode::BAD_REQUEST, "code expired".into()));
        }
        let taken: bool = tx
            .query_row("SELECT 1 FROM users WHERE email = ?1", params![email], |_| Ok(()))
            .optional()?
            .is_some();
        if taken {
            return Err(ApiErr(StatusCode::BAD_REQUEST, "email exists".into()));
        }
        let hash = {
            use argon2::PasswordHasher;
            let salt = argon2::password_hash::SaltString::encode_b64(&rand::random::<[u8; 16]>()).unwrap();
            let params = argon2::Params::new(19456, 2, 1, None).unwrap();
            argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params)
                .hash_password(password.as_bytes(), &salt)
                .unwrap()
                .to_string()
        };
        if let Err(e) = tx.execute(
            "INSERT INTO users (email, pass_hash, role, created_at) VALUES (?1,?2,'member',?3)",
            params![email, hash, now()],
        ) {
            return Err(match e {
                rusqlite::Error::SqliteFailure(err, _)
                    if err.code == rusqlite::ErrorCode::ConstraintViolation =>
                {
                    ApiErr(StatusCode::BAD_REQUEST, "email exists".into())
                }
                other => ApiErr(StatusCode::INTERNAL_SERVER_ERROR, other.to_string()),
            });
        }
        let id = tx.last_insert_rowid();
        tx.execute(
            "UPDATE invites SET used_by = ?1, used_at = ?2 WHERE code = ?3",
            params![id, now(), code],
        )?;
        Ok((id, email.clone()))
    }) {
        Ok(v) => v,
        Err(e) => {
            // Bad codes and duplicate emails count toward the per-email lockout, like login.
            st.login.fail(&email);
            return Err(e);
        }
    };
    st.login.clear(&email);
    let (id, email) = created;
    let token = auth::new_token();
    let token_hash = auth::token_hash(&token);
    st.db.with(|c| {
        c.execute(
            "INSERT INTO sessions (token_hash, user_id, device, created_at, last_seen)
             VALUES (?1,?2,?3,?4,?4)",
            rusqlite::params![token_hash, id, "register", now()],
        )?;
        Ok(())
    })?;
    Ok(Json(json!({
        "token": token,
        "user": { "id": id, "email": email },
    })))
}

/// Revokes the presented session, if any. Always 200: the client cannot learn whether the
/// token existed, and a retried logout is harmless.
async fn auth_logout(State(st): State<St>, headers: axum::http::HeaderMap) -> Json<Value> {
    if let Some(token) = bearer(&headers) {
        let hash = auth::token_hash(token);
        let _ = st.db.with(|c| {
            c.execute(
                "UPDATE sessions SET revoked_at = ?1 WHERE token_hash = ?2 AND revoked_at IS NULL",
                rusqlite::params![now(), hash],
            )
            .map(|_| ())
        });
    }
    Json(json!({ "ok": true }))
}

/// A live session token's user; `last_seen` is refreshed at most once an hour.
fn session_user(st: &St, token: &str) -> Option<i64> {
    let hash = auth::token_hash(token);
    let row: Option<(i64, String)> = st
        .db
        .with(|c| {
            c.query_row(
                "SELECT user_id, last_seen FROM sessions
                 WHERE token_hash = ?1 AND revoked_at IS NULL",
                [&hash],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                other => Err(other),
            })
        })
        .ok()?;
    let (uid, last_seen) = row?;
    let stale = chrono::DateTime::parse_from_rfc3339(&last_seen)
        .map(|t| chrono::Utc::now().signed_duration_since(t).num_seconds() >= 3600)
        .unwrap_or(true);
    if stale {
        let _ = st.db.with(|c| {
            c.execute(
                "UPDATE sessions SET last_seen = ?1 WHERE token_hash = ?2",
                rusqlite::params![now(), hash],
            )
            .map(|_| ())
        });
    }
    Some(uid)
}

async fn require_auth(
    State(st): State<St>,
    mut req: Request<axum::body::Body>,
    next: Next,
) -> Result<Response, ApiErr> {
    let raw_bearer = bearer(req.headers());
    // Console-style admin token: the configured key is itself a valid bearer in dev only, so a
    // link or a script needs no exchange step. In PROD the key is refused (HANDOFF-auth #6).
    // shortcut: plain compare; make it constant-time if this key ever becomes a user-typed password.
    let admin = raw_bearer.filter(|v| !st.cfg.prod && st.cfg.dev_key.as_deref() == Some(*v));
    let mut uid = admin.map(|_| st.cfg.owner_id);
    if uid.is_none() {
        if let Some(v) = raw_bearer {
            uid = auth::verify_token(&st.secret, v).or_else(|| session_user(&st, v));
        }
    }
    let dev = if uid.is_none() && !st.cfg.prod {
        match &st.cfg.dev_key {
            Some(k)
                if req.headers().get("x-dev-key").and_then(|v| v.to_str().ok())
                    == Some(k.as_str()) =>
            {
                Some(st.cfg.owner_id)
            }
            _ => None,
        }
    } else {
        None
    };
    let uid = uid
        .or(dev)
        .ok_or(ApiErr(StatusCode::UNAUTHORIZED, "auth required".into()))?;
    if !st.db.user_exists(uid)? {
        return Err(ApiErr(StatusCode::FORBIDDEN, "no access".into()));
    }
    req.extensions_mut().insert(UserId(uid));
    let mut resp = next.run(req).await;
    // Authenticated JSON must never sit in a shared cache (Cloudflare ignores Authorization in
    // its cache key); handlers that already chose a stricter header keep it.
    if !resp.headers().contains_key(header::CACHE_CONTROL) {
        resp.headers_mut().insert(
            header::CACHE_CONTROL,
            axum::http::HeaderValue::from_static("private, no-store"),
        );
    }
    Ok(resp)
}

// ---------------------------------------------------------------- recipes

async fn refresh(State(st): State<St>) -> Result<Json<Value>, ApiErr> {
    let (recipes, warnings) = vault::refresh(&st.db, &st.cfg.recipes_dir)
        .map_err(|e| ApiErr(StatusCode::BAD_GATEWAY, format!("{e:#}")))?;
    Ok(Json(json!({"ok": true, "recipes": recipes, "warnings": warnings})))
}

async fn bootstrap(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
) -> Result<Json<Value>, ApiErr> {
    Ok(Json(json!({
        "recipes": vault::recipes_list(&st.db)?,
        "plan": plan_rows(&st.db, uid.0)?,
        "shopping": shopping_rows(&st.db, uid.0)?,
        "pantry": pantry_rows(&st.db, uid.0)?,
        // one source of truth for category labels (emoji included) so the client never drifts
        "categories": labels::CATS,
    })))
}

async fn recipe(State(st): State<St>, Path(slug): Path<String>) -> Result<Json<Value>, ApiErr> {
    let Some(mut r) = vault::recipe_json(&st.db, &slug)? else {
        return Err(ApiErr(StatusCode::NOT_FOUND, "no such recipe".into()));
    };
    let needs = vault::needs_of(&r);
    let servings = r.get("servings").and_then(|v| v.as_f64()).unwrap_or(2.0) as f32;
    let n = cooker_domain::nutrition(&needs, servings);
    r["nutrition"] = json!({
        "kcal": n.kcal.map(|v| v.round()),
        "protein": n.protein.map(|v| (v * 10.0).round() / 10.0),
        "fat": n.fat.map(|v| (v * 10.0).round() / 10.0),
        "carbs": n.carbs.map(|v| (v * 10.0).round() / 10.0),
        "known_weight": n.known_weight.round(),
        "unknown": n.unknown,
    });
    if let Some(arr) = r.get_mut("ingredients").and_then(|v| v.as_array_mut()) {
        for ing in arr.iter_mut() {
            let name = ing.get("name").and_then(|v| v.as_str()).unwrap_or("");
            ing["category"] = json!(ua_category(cooker_domain::categorize(name)));
        }
    }
    Ok(Json(r))
}

// ---------------------------------------------------------------- plan

fn plan_rows(db: &Db, user: i64) -> Result<Vec<Value>, ApiErr> {
    Ok(db.with(|c| {
        let mut st = c.prepare(
            "SELECT day, slug, slugs, portions FROM plan
              WHERE user_id = ?1 AND deleted_at_ms IS NULL ORDER BY day",
        )?;
        let rows = st.query_map([user], |r| {
            Ok(json!({
                "date": r.get::<_, String>(0)?,
                "slug": r.get::<_, String>(1)?,
                "slugs": r.get::<_, String>(2)?.split(',').filter(|s| !s.is_empty()).collect::<Vec<_>>(),
                "portions": r.get::<_, Option<f64>>(3)?.unwrap_or(1.0),
            }))
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })?)
}

async fn plan_get(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
) -> Result<Json<Value>, ApiErr> {
    Ok(Json(Value::Array(plan_rows(&st.db, uid.0)?)))
}

async fn plan_set(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiErr> {
    let date = body.get("date").and_then(|v| v.as_str()).unwrap_or("");
    let slug = body.get("slug").and_then(|v| v.as_str()).unwrap_or("");
    if !valid_day(date) {
        return Err(bad("date must be YYYY-MM-DD"));
    }
    let exists: bool = st.db.with(|c| {
        c.query_row("SELECT 1 FROM recipes WHERE slug = ?1", [slug], |r| {
            r.get::<_, i64>(0)
        })
        .map(|_| true)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(false),
            other => Err(other),
        })
    })?;
    if !exists {
        return Err(bad("unknown recipe"));
    }
    let portions = body.get("portions").and_then(|v| v.as_f64()).unwrap_or(1.0);
    st.db.with(|c| {
        // 0004: several dishes per day — the day's list grows, the row stays one per day.
        // A tombstoned day's slugs are stale (KI-1): reviving it starts a fresh list.
        let (slugs, deleted): (String, Option<i64>) = c
            .query_row(
                "SELECT slugs, deleted_at_ms FROM plan WHERE user_id = ?1 AND day = ?2",
                rusqlite::params![uid.0, date],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap_or_default();
        let mut list: Vec<String> = if deleted.is_some() {
            Vec::new()
        } else {
            slugs.split(',').filter(|s| !s.is_empty()).map(str::to_string).collect()
        };
        if !list.iter().any(|s| s == slug) {
            list.push(slug.to_string());
        }
        let joined = list.join(",");
        // `slug` mirrors the first dish, same rule as the delete paths and sync data.
        let primary = list.first().cloned().unwrap_or_else(|| slug.to_string());
        c.execute(
            "INSERT INTO plan (user_id, day, slug, slugs, portions, updated_at_ms)
             VALUES (?1,?2,?3,?4,?5,?6)
             ON CONFLICT(user_id, day) DO UPDATE SET
               slug=excluded.slug,
               slugs=excluded.slugs,
               portions=excluded.portions,
               updated_at_ms=excluded.updated_at_ms,
               deleted_at_ms=NULL",
            rusqlite::params![uid.0, date, primary, joined, portions, crate::db::now_ms()],
        )?;
        Ok(())
    })?;
    Ok(Json(Value::Array(plan_rows(&st.db, uid.0)?)))
}

async fn plan_del(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiErr> {
    let date = body.get("date").and_then(|v| v.as_str()).unwrap_or("");
    if !valid_day(date) {
        return Err(bad("date must be YYYY-MM-DD"));
    }
    let slug = body.get("slug").and_then(|v| v.as_str()).unwrap_or("");
    st.db.with(|c| {
        let (slugs, deleted): (String, Option<i64>) = c
            .query_row(
                "SELECT slugs, deleted_at_ms FROM plan WHERE user_id = ?1 AND day = ?2",
                rusqlite::params![uid.0, date],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap_or_default();
        let mut list: Vec<String> = slugs.split(',').filter(|s| !s.is_empty()).map(str::to_string).collect();
        // Slug-less delete (web × button, legacy clients) means the whole day — same
        // rule as the sync path (KI-1). Retaining by "" alone would silently no-op.
        if slug.is_empty() {
            list.clear();
        } else {
            list.retain(|s| s != slug);
        }
        if list.is_empty() || deleted.is_some() {
            c.execute(
                "UPDATE plan SET deleted_at_ms = ?1, updated_at_ms = ?1, slugs = '', slug = ''
                  WHERE user_id = ?2 AND day = ?3",
                rusqlite::params![crate::db::now_ms(), uid.0, date],
            )?;
        } else {
            c.execute(
                "UPDATE plan SET slugs = ?1, slug = ?2, updated_at_ms = ?3
                  WHERE user_id = ?4 AND day = ?5",
                rusqlite::params![list.join(","), list[0], crate::db::now_ms(), uid.0, date],
            )?;
        }
        Ok(())
    })?;
    Ok(Json(Value::Array(plan_rows(&st.db, uid.0)?)))
}

// ---------------------------------------------------------------- shopping

fn shopping_rows(db: &Db, user: i64) -> Result<Vec<Value>, ApiErr> {
    Ok(db.with(|c| {
        let mut st = c.prepare(
            "SELECT id,name,qty,unit,category,source,done,note,cid FROM shopping
              WHERE user_id = ?1 AND deleted_at_ms IS NULL ORDER BY category, done, name",
        )?;
        let rows = st.query_map([user], |r| {
            Ok(json!({
                "id": r.get::<_, i64>(0)?,
                "name": r.get::<_, String>(1)?,
                "qty": r.get::<_, Option<f64>>(2)?,
                "unit": r.get::<_, Option<String>>(3)?.unwrap_or_else(|| "pcs".into()),
                "category": r.get::<_, Option<String>>(4)?.unwrap_or_else(|| "Інше".into()),
                "source": r.get::<_, Option<String>>(5)?.unwrap_or_else(|| "вручну".into()),
                "done": r.get::<_, i64>(6)? != 0,
                "note": r.get::<_, Option<String>>(7)?,
                "cid": r.get::<_, Option<String>>(8)?,
            }))
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })?)
}

async fn shopping_get(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
) -> Result<Json<Value>, ApiErr> {
    Ok(Json(Value::Array(shopping_rows(&st.db, uid.0)?)))
}

async fn shopping_add(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiErr> {
    let items = body
        .get("items")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_else(|| vec![body.clone()]);
    for it in items {
        let name = it.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        if name.is_empty() {
            continue;
        }
        let norm = cooker_domain::normalize_name(&name);
        let qty = it.get("qty").and_then(|v| v.as_f64());
        let unit = it.get("unit").and_then(|v| v.as_str()).unwrap_or("pcs").to_string();
        let category = it
            .get("category")
            .and_then(|v| v.as_str())
            .map(crate::labels::canonical_ua)
            .unwrap_or_else(|| "Інше".into());
        let source = it.get("source").and_then(|v| v.as_str()).unwrap_or("вручну").to_string();
        st.db.with(|c| {
            let existing: Option<i64> = c
                .query_row(
                    "SELECT id FROM shopping WHERE user_id = ?1 AND norm = ?2",
                    rusqlite::params![uid.0, &norm],
                    |r| r.get(0),
                )
                .ok();
            match existing {
                Some(id) => {
                    c.execute(
                        "UPDATE shopping SET qty = COALESCE(?1, qty), unit = ?2, category = ?3,
                           updated_at = ?4, deleted_at_ms = NULL WHERE user_id = ?5 AND id = ?6",
                        rusqlite::params![qty, unit, category, now(), uid.0, id],
                    )?;
                }
                None => {
                    c.execute(
                        "INSERT INTO shopping
                           (user_id, name, norm, qty, unit, category, source, done, updated_at, cid)
                         VALUES (?1,?2,?3,?4,?5,?6,?7,0,?8,
                                 'srv-' || lower(hex(randomblob(16))))",
                        rusqlite::params![uid.0, name, norm, qty, unit, category, source, now()],
                    )?;
                }
            }
            Ok(())
        })?;
    }
    Ok(Json(Value::Array(shopping_rows(&st.db, uid.0)?)))
}

async fn shopping_patch(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
    Path(id): Path<i64>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiErr> {
    if let Some(done) = body.get("done").and_then(|v| v.as_bool()) {
        st.db.with(|c| {
            c.execute(
                "UPDATE shopping SET done = ?1, updated_at = ?2 WHERE user_id = ?3 AND id = ?4",
                rusqlite::params![done as i64, now(), uid.0, id],
            )?;
            Ok(())
        })?;
    }
    if let Some(name) = body.get("name").and_then(|v| v.as_str()) {
        let norm = cooker_domain::normalize_name(name);
        st.db.with(|c| {
            c.execute(
                "UPDATE shopping SET name = ?1, norm = ?2, updated_at = ?3 WHERE user_id = ?4 AND id = ?5",
                rusqlite::params![name, norm, now(), uid.0, id],
            )?;
            Ok(())
        })?;
    }
    if let Some(q) = body.get("qty") {
        // Explicit `null` clears the quantity (GOTCHAS: qty:null must flow intact).
        let qty: Option<f64> = match q {
            Value::Null => None,
            v => v.as_f64(),
        };
        st.db.with(|c| {
            c.execute(
                "UPDATE shopping SET qty = ?1, updated_at = ?2 WHERE user_id = ?3 AND id = ?4",
                rusqlite::params![qty, now(), uid.0, id],
            )?;
            Ok(())
        })?;
    }
    let row: Option<Value> = st.db.with(|c| {
        c.query_row(
            "SELECT id,name,qty,unit,category,source,done,note,cid FROM shopping
             WHERE user_id = ?1 AND id = ?2",
            rusqlite::params![uid.0, id],
            |r| {
                Ok(json!({
                    "id": r.get::<_, i64>(0)?,
                    "name": r.get::<_, String>(1)?,
                    "qty": r.get::<_, Option<f64>>(2)?,
                    "unit": r.get::<_, Option<String>>(3)?,
                    "category": r.get::<_, Option<String>>(4)?,
                    "source": r.get::<_, Option<String>>(5)?,
                    "done": r.get::<_, i64>(6)? != 0,
                    "note": r.get::<_, Option<String>>(7)?,
                    "cid": r.get::<_, Option<String>>(8)?,
                }))
            },
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(other),
        })
    })?;
    let row = row.ok_or(ApiErr(StatusCode::NOT_FOUND, "shopping item not found".into()))?;
    Ok(Json(row))
}

async fn shopping_generate(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiErr> {
    let dates: Vec<String> = body
        .get("dates")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    if dates.is_empty() {
        return Err(bad("dates[] required"));
    }
    let mut needs = Vec::new();
    for day in &dates {
        // 1.2: every dish of the day contributes; rows written before 0004 have empty slugs
        let slugs: Vec<String> = st
            .db
            .with(|c| {
                let row: Option<(String, String)> = c
                    .query_row(
                        "SELECT slug, slugs FROM plan
                          WHERE user_id = ?1 AND day = ?2 AND deleted_at_ms IS NULL",
                        rusqlite::params![uid.0, day],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .map(Some)
                    .or_else(|e| match e {
                        rusqlite::Error::QueryReturnedNoRows => Ok(None),
                        other => Err(other),
                    })?;
                Ok(match row {
                    Some((slug, list)) => {
                        let v: Vec<String> = list.split(',').filter(|x| !x.is_empty()).map(str::to_string).collect();
                        if v.is_empty() { vec![slug] } else { v }
                    }
                    None => Vec::new(),
                })
            })?;
        for slug in slugs {
            if let Some(rec) = vault::recipe_json(&st.db, &slug)? {
                needs.extend(vault::needs_of(&rec));
            }
        }
    }
    let pantry = vault::pantry_items(&st.db, uid.0)?;
    let agg = cooker_domain::aggregate(&needs, &pantry);

    // Diff-and-patch, never delete-and-reinsert: `done` and a user's qty on an untouched row must
    // survive a regeneration, and a hard DELETE would blast every other device with ghosts.
    st.db.tx(|tx| -> Result<(), ApiErr> {
        type Desired = (String, Option<f64>, String, String, Option<String>);
        let mut desired: HashMap<String, Desired> = HashMap::new();
        for i in agg {
            if skip_item(&i.name) {
                continue;
            }
            let norm = cooker_domain::normalize_name(&i.name);
            let cat = best_category(&i.name);
            let qty: Option<f64> = if i.qty > 0.0 { Some(i.qty) } else { None };
            desired.insert(
                format!("gen-{norm}"),
                // display form reads like a nominative; the key stays the normal form
                (cooker_domain::canonical_name(&i.name), qty, i.unit, cat, i.note),
            );
        }

        let existing: Vec<(i64, String, Option<i64>)> = {
            let mut st = tx.prepare(
                "SELECT id, cid, deleted_at_ms FROM shopping
                  WHERE user_id = ?1 AND source = 'план'",
            )?;
            let rows = st.query_map([uid.0], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?;
            rows.filter_map(|r| r.ok()).collect()
        };

        for (id, cid, deleted) in existing {
            if let Some((_name, qty, unit, cat, note)) = desired.remove(&cid) {
                tx.execute(
                    "UPDATE shopping SET qty = ?1, unit = ?2, category = ?3, note = ?4,
                       deleted_at_ms = NULL, updated_at = ?5
                     WHERE user_id = ?6 AND id = ?7",
                    rusqlite::params![qty, unit, cat, note, now(), uid.0, id],
                )?;
            } else if deleted.is_none() {
                tx.execute(
                    "UPDATE shopping SET deleted_at_ms = ?1, updated_at = ?2
                      WHERE user_id = ?3 AND id = ?4",
                    rusqlite::params![crate::db::now_ms(), now(), uid.0, id],
                )?;
            }
        }

        for (cid, (name, qty, unit, cat, note)) in desired {
            let norm = cid.strip_prefix("gen-").unwrap_or(&cid);
            tx.execute(
                "INSERT INTO shopping
                   (user_id, name, norm, qty, unit, category, source, done, note, updated_at, cid)
                 VALUES (?1,?2,?3,?4,?5,?6,'план',0,?7,?8,?9)",
                rusqlite::params![uid.0, name, norm, qty, unit, cat, note, now(), cid],
            )?;
        }
        Ok(())
    })?;
    Ok(Json(Value::Array(shopping_rows(&st.db, uid.0)?)))
}

/// Water, ice, parchment, sleeves — things a shopping list must not contain.
fn skip_item(name: &str) -> bool {
    let n = cooker_domain::normalize_name(name);
    [
        "вода",
        "води",
        "воды",
        "water",
        "лід",
        "льоду",
        "для варіння",
        "для смаження",
        "для бланшування",
        "рукав",
        "пергамент",
        "фольга",
        "зубочистк",
        "шпажк",
    ]
    .iter()
    .any(|w| n.contains(w))
}

/// Receipt-grade category for a recipe line: whole phrase first, then single words — the notes
/// write ingredients in the genitive ("пармезану"), which the dictionary only knows in the nominative.
fn best_category(name: &str) -> String {
    let whole = cooker_domain::categorize(name);
    if whole != "other" && whole != "grocery" {
        return ua_category(whole).to_string();
    }
    // The notes use the genitive ("пармезану", "часнику"), the dictionary the nominative:
    // retry each word with one or two trailing letters trimmed.
    for tok in name.split(|c: char| !c.is_alphanumeric()).filter(|t| t.chars().count() >= 4) {
        for cut in 0..=2usize {
            let n = tok.chars().count();
            if n <= cut + 3 {
                break;
            }
            let stem: String = tok.chars().take(n - cut).collect();
            let c = cooker_domain::categorize(&stem);
            if c != "other" && c != "grocery" {
                return ua_category(c).to_string();
            }
        }
    }
    ua_category(whole).to_string()
}

// ---------------------------------------------------------------- pantry

fn pantry_rows(db: &Db, user: i64) -> Result<Vec<Value>, ApiErr> {
    Ok(db.with(|c| {
        let mut st = c.prepare("SELECT id,name,qty,unit FROM pantry WHERE user_id = ?1 ORDER BY name")?;
        let rows = st.query_map([user], |r| {
            Ok(json!({
                "id": r.get::<_, i64>(0)?,
                "name": r.get::<_, String>(1)?,
                "qty": r.get::<_, Option<f64>>(2)?,
                "unit": r.get::<_, Option<String>>(3)?.unwrap_or_else(|| "pcs".into()),
            }))
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })?)
}

async fn pantry_get(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
) -> Result<Json<Value>, ApiErr> {
    Ok(Json(Value::Array(pantry_rows(&st.db, uid.0)?)))
}

async fn pantry_add(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiErr> {
    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if name.is_empty() {
        return Err(bad("name required"));
    }
    let norm = cooker_domain::normalize_name(&name);
    let qty = body.get("qty").and_then(|v| v.as_f64());
    let unit = body.get("unit").and_then(|v| v.as_str()).unwrap_or("pcs").to_string();
    st.db.with(|c| {
        c.execute(
            "INSERT INTO pantry (user_id, name, norm, qty, unit, updated_at) VALUES (?1,?2,?3,?4,?5,?6)
             ON CONFLICT(user_id, norm) DO UPDATE SET qty=excluded.qty, unit=excluded.unit, updated_at=excluded.updated_at",
            rusqlite::params![uid.0, name, norm, qty, unit, now()],
        )?;
        Ok(())
    })?;
    Ok(Json(Value::Array(pantry_rows(&st.db, uid.0)?)))
}

async fn pantry_del(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiErr> {
    st.db.with(|c| {
        c.execute(
            "DELETE FROM pantry WHERE user_id = ?1 AND id = ?2",
            rusqlite::params![uid.0, id],
        )?;
        Ok(())
    })?;
    Ok(Json(Value::Array(pantry_rows(&st.db, uid.0)?)))
}

// ---------------------------------------------------------------- receipts

async fn receipts_post(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
    mut mp: Multipart,
) -> Result<Json<Value>, ApiErr> {
    let mut bytes: Option<Vec<u8>> = None;
    while let Some(field) = mp
        .next_field()
        .await
        .map_err(|e| bad(format!("multipart: {e}")))?
    {
        let is_photo = field.name() == Some("photo") || field.file_name().is_some();
        if is_photo {
            bytes = Some(
                field
                    .bytes()
                    .await
                    .map_err(|e| bad(format!("photo: {e}")))?
                    .to_vec(),
            );
            break;
        }
    }
    let bytes = bytes.ok_or_else(|| bad("photo field required"))?;
    let receipt = receipts::ingest(&st, bytes, uid.0)
        .await
        .map_err(|e| ApiErr(StatusCode::BAD_GATEWAY, format!("{e:#}")))?;
    Ok(Json(receipt))
}

async fn receipts_get(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Json<Value>, ApiErr> {
    let month = q.get("month").map(|s| s.as_str()).filter(|s| s.len() == 7);
    Ok(Json(Value::Array(receipts::list(&st.db, month, uid.0)?)))
}

async fn receipts_patch(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
    Path(id): Path<i64>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ApiErr> {
    if receipts::get(&st.db, id, uid.0)?.is_none() {
        return Err(ApiErr(StatusCode::NOT_FOUND, format!("receipt {id} not found")));
    }
    Ok(Json(receipts::patch(&st.db, id, &body, uid.0)?))
}

// ---------------------------------------------------------------- recipe photos

/// Upload a dish photo. The sidecar resizes/crops it to the card ratio and answers WebP, so the
/// bytes that reach the database are already the ones the app renders.
async fn recipe_photo_post(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
    Path(slug): Path<String>,
    mut mp: Multipart,
) -> Result<Json<Value>, ApiErr> {
    let mut bytes: Option<Vec<u8>> = None;
    while let Some(field) = mp
        .next_field()
        .await
        .map_err(|e| bad(format!("multipart: {e}")))?
    {
        if field.name() == Some("photo") || field.file_name().is_some() {
            bytes = Some(
                field
                    .bytes()
                    .await
                    .map_err(|e| bad(format!("photo: {e}")))?
                    .to_vec(),
            );
            break;
        }
    }
    let bytes = bytes.ok_or_else(|| bad("photo field required"))?;
    if bytes.is_empty() {
        return Err(bad("empty photo"));
    }
    let webp = photos::normalise(&st.http, &st.cfg, bytes)
        .await
        .map_err(|e| ApiErr(StatusCode::BAD_GATEWAY, format!("{e:#}")))?;
    let row = photos::store(&st.db, &st.cfg, &slug, &webp, uid.0)
        .map_err(|e| ApiErr(StatusCode::BAD_REQUEST, format!("{e:#}")))?;
    Ok(Json(row))
}

async fn recipe_photo_delete(
    State(st): State<St>,
    Path((slug, id)): Path<(String, i64)>,
) -> Result<Json<Value>, ApiErr> {
    let gone = photos::delete(&st.db, &st.cfg, &slug, id)?;
    if !gone {
        return Err(ApiErr(StatusCode::NOT_FOUND, "no such photo".into()));
    }
    Ok(Json(json!({ "ok": true })))
}

/// Public read of a normalised photo. Names are content hashes, and the route refuses traversal.
async fn photo_file(State(st): State<St>, Path(name): Path<String>) -> Response {
    if !safe_rel_path(&name) {
        return StatusCode::NOT_FOUND.into_response();
    }
    match tokio::fs::read(photos::photos_dir(&st.cfg).join(&name)).await {
        Ok(bytes) => (
            [
                (header::CONTENT_TYPE, "image/webp"),
                (header::CACHE_CONTROL, "public, max-age=604800, immutable"),
            ],
            bytes,
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn receipts_delete(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
    Path(id): Path<i64>,
) -> Result<Json<Value>, ApiErr> {
    let ok = receipts::delete(&st.db, id, uid.0)?;
    if !ok {
        return Err(ApiErr(StatusCode::NOT_FOUND, format!("receipt {id} not found")));
    }
    Ok(Json(json!({"ok": ok})))
}

/// Receipt photos are private: same bytes as before, but behind the session and never cached.
/// The file lives under `<data>/receipts`, so the public `/photos/*` route never serves it.
async fn receipt_photo(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
    Path(id): Path<i64>,
) -> Response {
    let photo = st
        .db
        .with(|c| {
            c.query_row(
                "SELECT photo FROM receipts WHERE user_id = ?1 AND id = ?2",
                rusqlite::params![uid.0, id],
                |r| r.get::<_, Option<String>>(0),
            )
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                other => Err(other),
            })
        })
        .ok()
        .flatten()
        .flatten();
    let Some(path) = photo else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(bytes) = tokio::fs::read(&path).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mime = match std::path::Path::new(&path).extension().and_then(|e| e.to_str()) {
        Some("pdf") => "application/pdf",
        Some("json") => "application/json",
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        _ => "image/jpeg",
    };
    (
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "private, no-store"),
        ],
        bytes,
    )
        .into_response()
}

// ---------------------------------------------------------------- stats

async fn stats(
    State(st): State<St>,
    Extension(uid): Extension<UserId>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Json<Value>, ApiErr> {
    let month = q
        .get("month")
        .cloned()
        .unwrap_or_else(|| today()[..7].to_string());
    let like = format!("{month}%");
    let total: f64 = st.db.with(|c| {
        c.query_row(
            "SELECT COALESCE(SUM(total),0) FROM receipts WHERE user_id = ?1 AND day LIKE ?2",
            rusqlite::params![uid.0, &like],
            |r| r.get(0),
        )
    })?;
    let by_category = st.db.with(|c| {
        let mut st = c.prepare(
            "SELECT COALESCE(it.category,'Інше') c, SUM(COALESCE(it.price,0)*COALESCE(it.qty,1)) v
             FROM receipt_items it JOIN receipts r ON r.id = it.receipt_id
             WHERE r.user_id = ?1 AND r.day LIKE ?2 GROUP BY c ORDER BY v DESC",
        )?;
        let rows = st.query_map(rusqlite::params![uid.0, &like], |r| {
            Ok(json!({"name": r.get::<_, String>(0)?, "value": r.get::<_, f64>(1)?}))
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })?;
    let by_store = st.db.with(|c| {
        let mut st = c.prepare(
            "SELECT COALESCE(store,'—'), SUM(total) FROM receipts
             WHERE user_id = ?1 AND day LIKE ?2
             GROUP BY 1 ORDER BY 2 DESC",
        )?;
        let rows = st.query_map(rusqlite::params![uid.0, &like], |r| {
            Ok(json!({"name": r.get::<_, String>(0)?, "value": r.get::<_, f64>(1)?}))
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })?;
    Ok(Json(json!({
        "month": month,
        "total": total,
        "by_category": by_category,
        "by_store": by_store,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{to_bytes, Body};
    use axum::http::HeaderMap;
    use tower::ServiceExt;

    /// A fresh database + data dir per test, with the owner seeded exactly like main.rs does.
    fn harness() -> (St, std::path::PathBuf) {
        harness_cfg(false)
    }

    fn harness_cfg(prod: bool) -> (St, std::path::PathBuf) {
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cooker-api-test-{}-{}-{}",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap(),
            SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = crate::config::Config {
            bot_token: None,
            bot_username: "test".into(),
            owner_id: 7,
            vault: dir.clone(),
            recipes_dir: dir.join("recipes"),
            data_dir: dir.clone(),
            db_path: dir.join("cooker.db"),
            ocr_url: "http://127.0.0.1:1".into(),
            dev_key: Some("test-dev-key".into()),
            owner_email: None,
            owner_password: None,
            prod,
            host: "127.0.0.1".into(),
            port: 0,
            assets_dir: dir.join("assets"),
        };
        let db = Db::open(&cfg.db_path).unwrap();
        db.ensure_owner(7).unwrap();
        db.seed_owner_password(7, Some("owner@example.com"), Some("pw"))
            .unwrap();
        let st = Arc::new(AppState {
            db,
            cfg,
            http: reqwest::Client::new(),
            secret: b"test-secret".to_vec(),
            login: Default::default(),
        });
        (st, dir)
    }

    fn cleanup(dir: &std::path::Path) {
        let _ = std::fs::remove_dir_all(dir);
    }

    async fn send(
        app: &Router,
        method: &str,
        uri: &str,
        token: Option<&str>,
        json: Option<Value>,
        raw: Option<Vec<u8>>,
    ) -> (StatusCode, HeaderMap, Vec<u8>) {
        let mut b = Request::builder().method(method).uri(uri);
        if let Some(t) = token {
            b = b.header(header::AUTHORIZATION, format!("Bearer {t}"));
        }
        let body = match (json, raw) {
            (Some(v), _) => {
                b = b.header(header::CONTENT_TYPE, "application/json");
                Body::from(v.to_string())
            }
            (_, Some(bytes)) => Body::from(bytes),
            _ => Body::empty(),
        };
        let resp = app.clone().oneshot(b.body(body).unwrap()).await.unwrap();
        let status = resp.status();
        let headers = resp.headers().clone();
        let bytes = to_bytes(resp.into_body(), usize::MAX).await.unwrap().to_vec();
        (status, headers, bytes)
    }

    async fn login(app: &Router) -> String {
        let (s, _, b) = send(
            app,
            "POST",
            "/api/auth/login",
            None,
            Some(json!({"email": "owner@example.com", "password": "pw"})),
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        serde_json::from_slice::<Value>(&b).unwrap()["token"]
            .as_str()
            .unwrap()
            .to_string()
    }

    #[tokio::test]
    async fn login_ok_bad_password_and_rate_limit() {
        let (st, dir) = harness();
        let app = router(st.clone());

        let token = login(&app).await;
        assert_eq!(token.len(), 64, "32 random bytes as hex");

        let bad = json!({"email": "owner@example.com", "password": "wrong"});
        let (s, _, b) = send(&app, "POST", "/api/auth/login", None, Some(bad.clone()), None).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);
        let text = String::from_utf8_lossy(&b);
        assert!(text.contains("invalid credentials"), "{text}");
        assert!(!text.contains("wrong"), "no echo of the submitted password");

        for _ in 0..9 {
            let (s, _, _) = send(&app, "POST", "/api/auth/login", None, Some(bad.clone()), None).await;
            assert_eq!(s, StatusCode::UNAUTHORIZED);
        }
        let (s, _, _) = send(
            &app,
            "POST",
            "/api/auth/login",
            None,
            Some(json!({"email": "owner@example.com", "password": "pw"})),
            None,
        )
        .await;
        assert_eq!(s, StatusCode::TOO_MANY_REQUESTS, "ten failures lock the email");
        assert!(!st.login.allow("owner@example.com"));
        drop(app);
        cleanup(&dir);
    }

    #[tokio::test]
    async fn logout_revokes_the_session_but_the_dev_key_still_works() {
        let (st, dir) = harness();
        let app = router(st.clone());

        let token = login(&app).await;
        let (s, _, _) = send(&app, "GET", "/api/bootstrap", Some(&token), None, None).await;
        assert_eq!(s, StatusCode::OK);

        // last_seen is refreshed at most hourly: backdate it, one request moves it, the next does not.
        let hash = auth::token_hash(&token);
        let backdated = (chrono::Local::now() - chrono::Duration::hours(2)).to_rfc3339();
        st.db
            .with(|c| {
                c.execute(
                    "UPDATE sessions SET last_seen = ?1 WHERE token_hash = ?2",
                    rusqlite::params![backdated, hash],
                )?;
                Ok(())
            })
            .unwrap();
        let (s, _, _) = send(&app, "GET", "/api/bootstrap", Some(&token), None, None).await;
        assert_eq!(s, StatusCode::OK);
        let seen: String = st
            .db
            .with(|c| {
                c.query_row(
                    "SELECT last_seen FROM sessions WHERE token_hash = ?1",
                    [&hash],
                    |r| r.get(0),
                )
            })
            .unwrap();
        assert_ne!(seen, backdated, "stale last_seen is refreshed");
        let (s, _, _) = send(&app, "GET", "/api/bootstrap", Some(&token), None, None).await;
        assert_eq!(s, StatusCode::OK);
        let seen_again: String = st
            .db
            .with(|c| {
                c.query_row(
                    "SELECT last_seen FROM sessions WHERE token_hash = ?1",
                    [&hash],
                    |r| r.get(0),
                )
            })
            .unwrap();
        assert_eq!(seen, seen_again, "a fresh last_seen is left alone");

        let (s, _, _) = send(&app, "GET", "/api/bootstrap", Some("test-dev-key"), None, None).await;
        assert_eq!(s, StatusCode::OK, "COOKER_DEV_KEY stays a usable bearer");

        let (s, _, _) = send(&app, "POST", "/api/auth/logout", Some(&token), None, None).await;
        assert_eq!(s, StatusCode::OK);
        let (s, _, _) = send(&app, "GET", "/api/bootstrap", Some(&token), None, None).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED, "revoked token is dead");
        drop(app);
        cleanup(&dir);
    }

    fn gz(bytes: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(bytes).unwrap();
        e.finish().unwrap()
    }

    #[tokio::test]
    async fn snapshot_roundtrip_and_retention() {
        let (st, dir) = harness();
        let app = router(st);
        let token = login(&app).await;

        let first = json!({"version": 1, "recipes": [], "note": "first"});
        let (s, _, _) = send(&app, "POST", "/api/snapshot", Some(&token), Some(first.clone()), None).await;
        assert_eq!(s, StatusCode::OK);

        let (s, h, b) = send(&app, "GET", "/api/snapshot/latest", Some(&token), None, None).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(h.get(header::CONTENT_TYPE).unwrap(), "application/json");
        assert_eq!(h.get(header::CACHE_CONTROL).unwrap(), "no-store");
        assert_eq!(serde_json::from_slice::<Value>(&b).unwrap(), first);

        // gzip upload is stored as .gz and served as plain JSON
        let second = json!({"n": 2});
        let (s, _, _) = send(
            &app,
            "POST",
            "/api/snapshot",
            Some(&token),
            None,
            Some(gz(second.to_string().as_bytes())),
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        let (s, _, b) = send(&app, "GET", "/api/snapshot/latest", Some(&token), None, None).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(serde_json::from_slice::<Value>(&b).unwrap(), second);

        for n in 3..=4 {
            let (s, _, _) = send(&app, "POST", "/api/snapshot", Some(&token), Some(json!({"n": n})), None).await;
            assert_eq!(s, StatusCode::OK);
        }
        let (s, _, b) = send(&app, "GET", "/api/snapshot/list", Some(&token), None, None).await;
        assert_eq!(s, StatusCode::OK);
        let list: Vec<Value> = serde_json::from_slice(&b).unwrap();
        assert_eq!(list.len(), 3);
        assert_eq!(
            list[0]["bytes"].as_u64().unwrap(),
            json!({"n": 4}).to_string().len() as u64
        );

        let files = std::fs::read_dir(dir.join("snapshots").join("7"))
            .unwrap()
            .filter_map(|e| e.ok())
            .count();
        assert_eq!(files, 3, "only the newest three files stay on disk");
        drop(app);
        cleanup(&dir);
    }

    #[test]
    fn photo_store_uses_full_hash_and_delete_keeps_shared_blob() {
        let (st, dir) = harness();
        st.db
            .with(|c| {
                c.execute(
                    "INSERT INTO recipes (slug,title,kind,json,parsed_at) VALUES
                       ('r1','R1','dish','{}','x'), ('r2','R2','dish','{}','x')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();

        let row = photos::store(&st.db, &st.cfg, "r1", b"same-bytes", 7).unwrap();
        let url = row["photo"].as_str().unwrap().to_string();
        let name = url.rsplit('/').next().unwrap().to_string();
        assert_eq!(name.len(), 64 + 5, "full sha256 hex plus .webp");

        let row2 = photos::store(&st.db, &st.cfg, "r2", b"same-bytes", 7).unwrap();
        assert_eq!(row2["photo"], url, "identical bytes share one blob");

        assert!(photos::delete(
            &st.db,
            &st.cfg,
            "r1",
            row["id"].as_i64().unwrap()
        )
        .unwrap());
        assert!(
            photos::photos_dir(&st.cfg).join(&name).exists(),
            "another row still points at the blob"
        );
        assert!(photos::delete(
            &st.db,
            &st.cfg,
            "r2",
            row2["id"].as_i64().unwrap()
        )
        .unwrap());
        assert!(!photos::photos_dir(&st.cfg).join(&name).exists(), "last row unlinks");
        cleanup(&dir);
    }

    #[tokio::test]
    async fn receipt_photo_requires_a_bearer() {
        let (st, dir) = harness();
        let app = router(st.clone());
        let photo = dir.join("receipts").join("test.jpg");
        std::fs::create_dir_all(photo.parent().unwrap()).unwrap();
        std::fs::write(&photo, b"jpeg-bytes").unwrap();
        st.db
            .with(|c| {
                c.execute(
                    "INSERT INTO receipts (id,user_id,store,day,total,currency,photo,created_at,updated_at)
                     VALUES (1,7,'Shop','2026-11-01',10.0,'PLN',?1,'x','x')",
                    [photo.to_string_lossy().to_string()],
                )?;
                Ok(())
            })
            .unwrap();

        let (s, _, _) = send(&app, "GET", "/api/receipts/1/photo", None, None, None).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);

        let token = login(&app).await;
        let (s, h, b) = send(&app, "GET", "/api/receipts/1/photo", Some(&token), None, None).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(h.get(header::CONTENT_TYPE).unwrap(), "image/jpeg");
        assert_eq!(h.get(header::CACHE_CONTROL).unwrap(), "private, no-store");
        assert_eq!(b, b"jpeg-bytes");
        drop(app);
        cleanup(&dir);
    }

    #[tokio::test]
    async fn register_consumes_an_invite_once() {
        let (st, dir) = harness();
        let app = router(st.clone());
        st.db
            .with(|c| {
                c.execute(
                    "INSERT INTO invites (code, created_by, created_at) VALUES ('ABC234DEF678', 1, 'x')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let body = json!({"code": "abc234def678", "email": "new@example.com", "password": "longenough1"});
        let (s, _, b) = send(&app, "POST", "/api/auth/register", None, Some(body.clone()), None).await;
        assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
        let again = send(&app, "POST", "/api/auth/register", None, Some(body), None).await;
        assert_eq!(again.0, StatusCode::BAD_REQUEST, "a used code must not register twice");
        drop(app);
        cleanup(&dir);
    }

    #[tokio::test]
    async fn plan_delete_slugless_clears_day_but_slug_removes_one() {
        let (st, dir) = harness();
        let app = router(st.clone());
        let tok = Some("test-dev-key");
        // Seed directly: plan_set validates slugs against the vault, which is empty here.
        let seed_day = |day: &str| {
            st.db
                .with(|c| {
                    c.execute(
                        "INSERT OR REPLACE INTO plan (user_id, day, slug, slugs, portions, updated_at_ms, deleted_at_ms)
                         VALUES (7, ?1, 'borsch', 'borsch,soup', 1, 1, NULL)",
                        [day],
                    )?;
                    Ok(())
                })
                .unwrap();
        };
        seed_day("2026-12-21");
        // Slug-less delete (web × button sends only {date}): whole day goes.
        let (s, _, b) = send(
            &app,
            "DELETE",
            "/api/plan",
            tok,
            Some(json!({"date": "2026-12-21"})),
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
        let plan: Value = serde_json::from_slice(&b).unwrap();
        assert!(plan.as_array().unwrap().is_empty(), "slug-less delete must clear the day: {plan}");

        // With a slug, only that dish is removed.
        seed_day("2026-12-21");
        let (s, _, b) = send(
            &app,
            "DELETE",
            "/api/plan",
            tok,
            Some(json!({"date": "2026-12-21", "slug": "borsch"})),
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
        let plan: Value = serde_json::from_slice(&b).unwrap();
        let slugs = plan[0]["slugs"].as_array().unwrap();
        assert_eq!(slugs.len(), 1);
        assert_eq!(slugs[0], "soup");
        drop(app);
        cleanup(&dir);
    }

    // T-001: the dev key and /api/auth/dev are refused when PROD=1.
    #[tokio::test]
    async fn prod_rejects_dev_key_and_dev_route() {
        let (st, dir) = harness_cfg(true);
        let app = router(st.clone());
        let (s, _, _) = send(&app, "GET", "/api/bootstrap", Some("test-dev-key"), None, None).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED, "COOKER_DEV_KEY must not be an owner bearer in prod");
        let (s, _, _) = send(
            &app,
            "POST",
            "/api/auth/dev",
            None,
            Some(json!({"key": "test-dev-key"})),
            None,
        )
        .await;
        assert_eq!(s, StatusCode::NOT_FOUND, "/api/auth/dev is off in prod");
        // A real session still works in prod.
        let token = login(&app).await;
        let (s, _, _) = send(&app, "GET", "/api/bootstrap", Some(&token), None, None).await;
        assert_eq!(s, StatusCode::OK);
        drop(app);
        cleanup(&dir);
    }

    // T-002/T-004: a tombstoned day revives empty, and `slug` mirrors the first dish.
    #[tokio::test]
    async fn plan_add_after_delete_starts_a_fresh_day() {
        let (st, dir) = harness();
        let app = router(st.clone());
        let tok = Some("test-dev-key");
        st.db
            .with(|c| {
                c.execute(
                    "INSERT INTO recipes (slug,title,kind,json,parsed_at) VALUES
                       ('borsch','Борщ','soup','{}','x'),
                       ('soup','Суп','soup','{}','x'),
                       ('salad','Салат','dish','{}','x')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let (s, _, _) = send(
            &app,
            "POST",
            "/api/plan",
            tok,
            Some(json!({"date": "2026-12-22", "slug": "borsch"})),
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        let (s, _, b) = send(
            &app,
            "POST",
            "/api/plan",
            tok,
            Some(json!({"date": "2026-12-22", "slug": "soup"})),
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
        let plan: Value = serde_json::from_slice(&b).unwrap();
        assert_eq!(plan[0]["slugs"], json!(["borsch", "soup"]));
        assert_eq!(plan[0]["slug"], "borsch", "slug is the first dish of the day");

        let (s, _, _) = send(
            &app,
            "DELETE",
            "/api/plan",
            tok,
            Some(json!({"date": "2026-12-22"})),
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        let (s, _, b) = send(
            &app,
            "POST",
            "/api/plan",
            tok,
            Some(json!({"date": "2026-12-22", "slug": "salad"})),
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
        let plan: Value = serde_json::from_slice(&b).unwrap();
        assert_eq!(plan[0]["slugs"], json!(["salad"]), "deleted dishes must not resurrect");
        assert_eq!(plan[0]["slug"], "salad");
        drop(app);
        cleanup(&dir);
    }

    // T-006: shopping_generate ignores tombstoned plan days.
    #[tokio::test]
    async fn shopping_generate_skips_tombstoned_days() {
        let (st, dir) = harness();
        let app = router(st.clone());
        let tok = Some("test-dev-key");
        st.db
            .with(|c| {
                c.execute(
                    "INSERT INTO recipes (slug,title,kind,json,parsed_at) VALUES ('borsch','Борщ','soup',?1,'x')",
                    [r#"{"ingredients":[{"name":"Молоко","qty":1.0,"unit":"л"}]}"#],
                )?;
                c.execute(
                    "INSERT INTO plan (user_id,day,slug,slugs,portions,updated_at_ms,deleted_at_ms)
                     VALUES (7,'2026-12-23','borsch','borsch',1,1,5)",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let (s, _, b) = send(
            &app,
            "POST",
            "/api/shopping/generate",
            tok,
            Some(json!({"dates": ["2026-12-23"]})),
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
        let list: Value = serde_json::from_slice(&b).unwrap();
        assert!(
            list.as_array().unwrap().is_empty(),
            "a tombstoned day must not generate shopping: {list}"
        );
        // Control: a live day still generates.
        st.db
            .with(|c| {
                c.execute("UPDATE plan SET deleted_at_ms = NULL WHERE day = '2026-12-23'", [])?;
                Ok(())
            })
            .unwrap();
        let (s, _, b) = send(
            &app,
            "POST",
            "/api/shopping/generate",
            tok,
            Some(json!({"dates": ["2026-12-23"]})),
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        let list: Value = serde_json::from_slice(&b).unwrap();
        assert!(!list.as_array().unwrap().is_empty(), "live day generates items");
        drop(app);
        cleanup(&dir);
    }

    // T-010: register rejects duplicate emails with 400, counts bad codes, clears on success.
    #[tokio::test]
    async fn register_duplicate_is_400_and_bad_codes_are_rate_limited() {
        let (st, dir) = harness();
        let app = router(st.clone());
        st.db
            .with(|c| {
                c.execute(
                    "INSERT INTO invites (code, created_by, created_at) VALUES
                       ('INVITE000001', 1, 'x'), ('INVITE000002', 1, 'x')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let body = json!({"code": "INVITE000001", "email": "dup@example.com", "password": "longenough1"});
        let (s, _, b) = send(&app, "POST", "/api/auth/register", None, Some(body), None).await;
        assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));

        let dup = json!({"code": "INVITE000002", "email": "dup@example.com", "password": "longenough1"});
        let (s, _, b) = send(&app, "POST", "/api/auth/register", None, Some(dup), None).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "duplicate email: {}", String::from_utf8_lossy(&b));

        let bad = json!({"code": "NOPE99999999", "email": "guess@example.com", "password": "longenough1"});
        for i in 0..10 {
            let (s, _, b) = send(&app, "POST", "/api/auth/register", None, Some(bad.clone()), None).await;
            assert_eq!(s, StatusCode::BAD_REQUEST, "attempt {i}: {}", String::from_utf8_lossy(&b));
        }
        let (s, _, _) = send(&app, "POST", "/api/auth/register", None, Some(bad), None).await;
        assert_eq!(s, StatusCode::TOO_MANY_REQUESTS, "bad register codes must count toward the lockout");

        // A successful login clears prior failures for that email.
        for _ in 0..9 {
            st.login.fail("owner@example.com");
        }
        let _ = login(&app).await;
        st.login.fail("owner@example.com");
        assert!(st.login.allow("owner@example.com"), "successful login resets the counter");
        drop(app);
        cleanup(&dir);
    }

    // T-011: the path guard rejects Windows separators and traversal, accepts plain slugs.
    #[test]
    fn path_guard_rejects_traversal_variants() {
        assert!(!safe_rel_path("\\..\\..\\Windows\\win.ini"));
        assert!(!safe_rel_path("\\Windows\\win.ini"));
        assert!(!safe_rel_path("..%2Fsecret"));
        assert!(!safe_rel_path("../secret"));
        assert!(!safe_rel_path("dishes/../../secret"));
        assert!(!safe_rel_path("/etc/passwd"));
        assert!(!safe_rel_path(""));
        assert!(safe_rel_path("dishes/borsch.webp"));
        assert!(safe_rel_path("credits.json"));
    }

    // T-030: authenticated JSON carries Cache-Control: private, no-store; assets stay public.
    #[tokio::test]
    async fn authenticated_api_responses_are_not_cacheable() {
        let (st, dir) = harness();
        std::fs::create_dir_all(st.cfg.assets_dir.join("dishes")).unwrap();
        std::fs::write(st.cfg.assets_dir.join("dishes/a.webp"), b"webp").unwrap();
        let app = router(st.clone());
        let token = login(&app).await;
        for (method, uri) in [
            ("GET", "/api/bootstrap"),
            ("GET", "/api/plan"),
            ("GET", "/api/shopping"),
            ("GET", "/api/sync/pull"),
            ("GET", "/api/receipts"),
        ] {
            let (s, h, _) = send(&app, method, uri, Some(&token), None, None).await;
            assert_eq!(s, StatusCode::OK, "{uri}");
            assert_eq!(
                h.get(header::CACHE_CONTROL).map(|v| v.to_str().unwrap()),
                Some("private, no-store"),
                "{uri}"
            );
        }
        let (s, h, _) = send(&app, "GET", "/assets/dishes/a.webp", None, None, None).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(
            h.get(header::CACHE_CONTROL).unwrap(),
            "public, max-age=604800, immutable"
        );
        drop(app);
        cleanup(&dir);
    }

    // T-032: explicit qty:null clears the quantity; unknown ids answer 404, never 500.
    #[tokio::test]
    async fn shopping_patch_qty_null_and_not_found_are_handled() {
        let (st, dir) = harness();
        let app = router(st.clone());
        let tok = Some("test-dev-key");
        st.db
            .with(|c| {
                c.execute(
                    "INSERT INTO shopping (user_id,name,norm,qty,unit,category,source,done,updated_at,cid)
                     VALUES (7,'Молоко','молоко',2.0,'л','Інше','вручну',0,'old','cid-1')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let id: i64 = st
            .db
            .with(|c| c.query_row("SELECT id FROM shopping WHERE cid='cid-1'", [], |r| r.get(0)))
            .unwrap();
        let (s, _, b) = send(
            &app,
            "PATCH",
            &format!("/api/shopping/{id}"),
            tok,
            Some(json!({"qty": null})),
            None,
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
        let row: Value = serde_json::from_slice(&b).unwrap();
        assert!(row["qty"].is_null(), "explicit qty:null clears it: {row}");
        let stored: Option<f64> = st
            .db
            .with(|c| c.query_row("SELECT qty FROM shopping WHERE id=?1", [id], |r| r.get(0)))
            .unwrap();
        assert_eq!(stored, None);
        let updated: String = st
            .db
            .with(|c| c.query_row("SELECT updated_at FROM shopping WHERE id=?1", [id], |r| r.get(0)))
            .unwrap();
        assert_ne!(updated, "old", "qty edits must touch updated_at");

        let (s, _, _) = send(&app, "PATCH", "/api/shopping/9999", tok, Some(json!({"done": true})), None).await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        let (s, _, _) = send(&app, "PATCH", "/api/receipts/9999", tok, Some(json!({"store": "X"})), None).await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        let (s, _, _) = send(&app, "DELETE", "/api/receipts/9999", tok, None, None).await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        drop(app);
        cleanup(&dir);
    }

    // T-037: /api/diag is capped, and off in prod.
    #[test]
    fn diag_line_is_capped() {
        let big = "x".repeat(5000);
        let line = diag_line(&big, false).unwrap();
        assert_eq!(line.len(), "diag: ".len() + DIAG_CAP);
        assert!(line.starts_with("diag: "));
        assert!(diag_line(&big, true).is_none());
    }

    #[tokio::test]
    async fn diag_is_disabled_in_prod_and_accepts_non_prod() {
        let (st, dir) = harness_cfg(true);
        let app = router(st.clone());
        let (s, _, _) = send(&app, "POST", "/api/diag", None, Some(json!({"x": 1})), None).await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        drop(app);
        cleanup(&dir);

        let (st, dir) = harness();
        let app = router(st.clone());
        let big = json!({"blob": "y".repeat(1024 * 1024)});
        let (s, _, _) = send(&app, "POST", "/api/diag", None, Some(big), None).await;
        assert_eq!(s, StatusCode::NO_CONTENT);
        drop(app);
        cleanup(&dir);
    }
}
