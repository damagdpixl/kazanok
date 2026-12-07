//! Cooker server: one binary serving the Mini App, the JSON API, the bot long-poll and the
//! receipt pipeline. Everything is embedded — no asset directory at runtime.

mod api;
mod auth;
mod bot;
mod config;
mod db;
mod labels;
mod photos;
mod receipts;
mod snapshot;
mod sync;
mod vault;

use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use rand::RngCore;

pub struct AppState {
    pub db: db::Db,
    pub cfg: config::Config,
    pub http: reqwest::Client,
    pub secret: Vec<u8>,
    pub login: auth::LoginLimiter,
}

/// Minimal `.env` reader for local runs; the container gets real env vars from compose.
fn load_dotenv(path: &str) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            if std::env::var_os(k.trim()).is_none() {
                std::env::set_var(k.trim(), v.trim());
            }
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    load_dotenv(".env");
    let cfg = config::Config::from_env();
    std::fs::create_dir_all(&cfg.data_dir).with_context(|| "creating data dir")?;
    std::fs::create_dir_all(cfg.receipts_dir()).with_context(|| "creating receipts dir")?;

    let db = db::Db::open(&cfg.db_path)?;
    db.ensure_owner(cfg.owner_id)?;
    db.seed_owner_password(
        cfg.owner_id,
        cfg.owner_email.as_deref(),
        cfg.owner_password.as_deref(),
    )?;

    let secret_hex = match db.setting("auth_secret")? {
        Some(s) => s,
        None => {
            let mut buf = [0u8; 32];
            rand::rng().fill_bytes(&mut buf);
            let s = hex::encode(buf);
            db.set_setting("auth_secret", &s)?;
            s
        }
    };
    let secret = hex::decode(secret_hex).unwrap_or_else(|_| b"cooker-fallback-secret".to_vec());

    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()?;

    let state = Arc::new(AppState {
        db,
        cfg,
        http,
        secret,
        login: auth::LoginLimiter::default(),
    });

    match vault::refresh(&state.db, &state.cfg.recipes_dir) {
        Ok((n, w)) => println!("vault: {n} recipes parsed, {w} warnings"),
        Err(e) => eprintln!("vault: refresh failed (mount missing?): {e:#}"),
    }

    if let Some(token) = state.cfg.bot_token.clone() {
        bot::spawn(state.clone(), token);
    } else {
        eprintln!("bot: COOKER_BOT_TOKEN not set — running API only");
    }

    // retention: photos + rows older than 90 days, hourly
    {
        let st = state.clone();
        tokio::spawn(async move {
            loop {
                match sync::prune(&st.db, 5_000) {
                    Ok(n) if n > 0 => println!("prune: removed {n} old sync rows"),
                    Ok(_) => {}
                    Err(e) => eprintln!("sync prune failed: {e:#}"),
                }
                match receipts::prune(&st.db, &st.cfg.data_dir) {
                    Ok(n) if n > 0 => println!("prune: removed {n} old receipts/photos"),
                    Ok(_) => {}
                    Err(e) => eprintln!("prune failed: {e:#}"),
                }
                tokio::time::sleep(Duration::from_secs(3600)).await;
            }
        });
    }

    // 1.2 P5: re-read the vault nightly, not only on boot
    {
        let st = state.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(24 * 3600)).await;
                match vault::refresh(&st.db, &st.cfg.recipes_dir) {
                    Ok((n, w)) => println!("vault: nightly refresh {n} recipes, {w} warnings"),
                    Err(e) => eprintln!("vault: nightly refresh failed: {e:#}"),
                }
            }
        });
    }

    let addr = format!("{}:{}", state.cfg.host, state.cfg.port);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .with_context(|| format!("binding {addr}"))?;
    println!("cooker-server listening on http://{addr}");
    axum::serve(listener, api::router(state)).await?;
    Ok(())
}
