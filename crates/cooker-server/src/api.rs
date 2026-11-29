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
use crate::labels::{canonical_ua, ua_category};
use crate::{auth, labels, photos, receipts, vault, AppState};

pub type St = Arc<AppState>;

const INDEX_HTML: &str = include_str!("../../../web/index.html");

#[derive(Clone, Copy)]
pub struct UserId(pub i64);

pub struct ApiErr(pub StatusCode, String);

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

fn bad(msg: impl Into<String>) -> ApiErr {
    ApiErr(StatusCode::BAD_REQUEST, msg.into())
}

pub fn router(state: St) -> Router {
    let public = Router::new()
        .route("/", get(index))
        .route("/index.html", get(index))
        .route("/api/health", get(health))
        .route("/api/auth", post(auth_init))
        .route("/api/auth/dev", post(auth_dev))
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
        .route("/api/recipes/{slug}/photo", post(recipe_photo_post))
        .route("/api/recipes/{slug}/photo/{id}", delete(recipe_photo_delete))
        .route(
            "/api/receipts/{id}",
            patch(receipts_patch).delete(receipts_delete),
        )
        .route("/api/stats", get(stats))
        .layer(middleware::from_fn_with_state(state.clone(), require_auth));

    public
        .merge(protected)
        .fallback(get(index))
        .layer(DefaultBodyLimit::max(12 * 1024 * 1024))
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

/// Public, write-nothing endpoint used only while the Telegram login is being debugged: it logs
/// whether the WebView had the Telegram SDK and how long initData was. No identifiers inside.
async fn diag(Json(body): Json<Value>) -> StatusCode {
    eprintln!("diag: {body}");
    StatusCode::NO_CONTENT
}

/// Dish photos and credits. Reads only inside `COOKER_ASSETS_DIR`; anything with `..` is refused,
/// so a hostile URL cannot walk out of the assets tree.
async fn asset(State(st): State<St>, Path(path): Path<String>) -> Response {
    if path.contains("..") || path.starts_with('/') {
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
    Ok(Json(json!({"ok": true, "recipes": recipes, "version": env!("CARGO_PKG_VERSION")})))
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
    // Allowed in prod too, but only when a dev key is actually configured — the key is the secret.
    let key = body.get("key").and_then(|v| v.as_str()).unwrap_or("");
    match (&st.cfg.dev_key, key) {
        (Some(want), got) if want == got => {
            let token = auth::issue_token(&st.secret, st.cfg.owner_id, 30);
            Ok(Json(json!({"token": token, "user": {"id": st.cfg.owner_id}})))
        }
        _ => Err(ApiErr(StatusCode::UNAUTHORIZED, "bad dev key".into())),
    }
}

async fn require_auth(
    State(st): State<St>,
    mut req: Request<axum::body::Body>,
    next: Next,
) -> Result<Response, ApiErr> {
    let raw_bearer = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|v| v.trim());
    // Console-style admin token: the configured key is itself a valid bearer, so a link or a
    // script needs no exchange step. shortcut: plain compare; make it constant-time if this key
    // ever becomes a user-typed password.
    let admin = raw_bearer.filter(|v| st.cfg.dev_key.as_deref() == Some(*v));
    let bearer = raw_bearer.and_then(|v| auth::verify_token(&st.secret, v));
    let dev = if bearer.is_none() && !st.cfg.prod {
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
    let uid = admin
        .map(|_| st.cfg.owner_id)
        .or(bearer)
        .or(dev)
        .ok_or(ApiErr(StatusCode::UNAUTHORIZED, "auth required".into()))?;
    if !st.db.user_exists(uid)? {
        return Err(ApiErr(StatusCode::FORBIDDEN, "no access".into()));
    }
    req.extensions_mut().insert(UserId(uid));
    Ok(next.run(req).await)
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
        let mut st = c.prepare("SELECT day, slug, portions FROM plan WHERE user_id = ?1 ORDER BY day")?;
        let rows = st.query_map([user], |r| {
            Ok(json!({
                "date": r.get::<_, String>(0)?,
                "slug": r.get::<_, String>(1)?,
                "portions": r.get::<_, Option<f64>>(2)?.unwrap_or(1.0),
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
        c.execute(
            "INSERT INTO plan (user_id, day, slug, portions) VALUES (?1,?2,?3,?4)
             ON CONFLICT(user_id, day) DO UPDATE SET slug=excluded.slug, portions=excluded.portions",
            rusqlite::params![uid.0, date, slug, portions],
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
    st.db.with(|c| {
        c.execute(
            "DELETE FROM plan WHERE user_id = ?1 AND day = ?2",
            rusqlite::params![uid.0, date],
        )?;
        Ok(())
    })?;
    Ok(Json(Value::Array(plan_rows(&st.db, uid.0)?)))
}

fn valid_day(s: &str) -> bool {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}

// ---------------------------------------------------------------- shopping

fn shopping_rows(db: &Db, user: i64) -> Result<Vec<Value>, ApiErr> {
    Ok(db.with(|c| {
        let mut st = c.prepare(
            "SELECT id,name,qty,unit,category,source,done,note FROM shopping
             WHERE user_id = ?1 ORDER BY category, done, name",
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
            .map(|c| canonical_ua(c))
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
                           updated_at = ?4 WHERE user_id = ?5 AND id = ?6",
                        rusqlite::params![qty, unit, category, now(), uid.0, id],
                    )?;
                }
                None => {
                    c.execute(
                        "INSERT INTO shopping (user_id, name, norm, qty, unit, category, source, done, updated_at)
                         VALUES (?1,?2,?3,?4,?5,?6,?7,0,?8)",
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
                "UPDATE shopping SET name = ?1, norm = ?2 WHERE user_id = ?3 AND id = ?4",
                rusqlite::params![name, norm, uid.0, id],
            )?;
            Ok(())
        })?;
    }
    if let Some(qty) = body.get("qty").and_then(|v| v.as_f64()) {
        st.db.with(|c| {
            c.execute(
                "UPDATE shopping SET qty = ?1 WHERE user_id = ?2 AND id = ?3",
                rusqlite::params![qty, uid.0, id],
            )?;
            Ok(())
        })?;
    }
    let row = st.db.with(|c| {
        c.query_row(
            "SELECT id,name,qty,unit,category,source,done,note FROM shopping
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
                }))
            },
        )
    })?;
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
        let slug: Option<String> = st
            .db
            .with(|c| {
                c.query_row(
                    "SELECT slug FROM plan WHERE user_id = ?1 AND day = ?2",
                    rusqlite::params![uid.0, day],
                    |r| r.get(0),
                )
                .map(Some)
                .or_else(|e| match e {
                    rusqlite::Error::QueryReturnedNoRows => Ok(None),
                    other => Err(other),
                })
            })?;
        if let Some(slug) = slug {
            if let Some(rec) = vault::recipe_json(&st.db, &slug)? {
                needs.extend(vault::needs_of(&rec));
            }
        }
    }
    let pantry = vault::pantry_items(&st.db, uid.0)?;
    let agg = cooker_domain::aggregate(&needs, &pantry);

    st.db.with(|c| {
        c.execute(
            "DELETE FROM shopping WHERE user_id = ?1 AND source = 'план'",
            [uid.0],
        )?;
        Ok(())
    })?;
    for i in agg {
        if skip_item(&i.name) {
            continue;
        }
        let norm = cooker_domain::normalize_name(&i.name);
        let cat = best_category(&i.name);
        let qty: Option<f64> = if i.qty > 0.0 { Some(i.qty) } else { None };
        st.db.with(|c| {
            c.execute(
                "INSERT INTO shopping (user_id, name, norm, qty, unit, category, source, done, note, updated_at)
                 VALUES (?1,?2,?3,?4,?5,?6,'план',0,?7,?8)",
                rusqlite::params![uid.0, i.name, norm, qty, i.unit, cat, i.note, now()],
            )?;
            Ok(())
        })?;
    }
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
    if name.contains("..") || name.contains('/') {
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
    Ok(Json(json!({"ok": ok})))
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
