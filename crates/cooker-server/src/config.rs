//! Server configuration, read once from the environment.

use std::env;
use std::path::PathBuf;

#[derive(Clone)]
pub struct Config {
    pub bot_token: Option<String>,
    pub bot_username: String,
    pub owner_id: i64,
    pub vault: PathBuf,
    pub recipes_dir: PathBuf,
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
    pub ocr_url: String,
    pub dev_key: Option<String>,
    pub owner_email: Option<String>,
    pub owner_password: Option<String>,
    pub prod: bool,
    pub host: String,
    pub port: u16,
    /// Static files the page asks for at runtime (dish photos, downloadable credits).
    pub assets_dir: PathBuf,
}

fn var(name: &str) -> Option<String> {
    env::var(name).ok().filter(|v| !v.trim().is_empty())
}

impl Config {
    pub fn from_env() -> Self {
        let vault = PathBuf::from(
            var("COOKER_VAULT_DIR")
                .unwrap_or_else(|| "C:/Users/Admin/Documents/Obsidian/Default/00 Cooking".into()),
        );
        let recipes_dir = vault.join("Книга рецептів");
        let data_dir = PathBuf::from(var("COOKER_DATA_DIR").unwrap_or_else(|| "./data".into()));
        let db_path = PathBuf::from(
            var("COOKER_DB_PATH").unwrap_or_else(|| data_dir.join("cooker.db").display().to_string()),
        );
        Self {
            bot_token: var("COOKER_BOT_TOKEN"),
            bot_username: var("COOKER_BOT_USERNAME")
                .unwrap_or_else(|| "Cooker_sdfglkjhsdgkhjfl_bot".into()),
            owner_id: var("COOKER_OWNER_ID")
                .and_then(|v| v.parse().ok())
                .unwrap_or(485547096),
            vault,
            recipes_dir,
            data_dir,
            db_path,
            ocr_url: var("COOKER_OCR_URL").unwrap_or_else(|| "http://127.0.0.1:8801".into()),
            dev_key: var("COOKER_DEV_KEY"),
            owner_email: var("COOKER_OWNER_EMAIL"),
            owner_password: var("COOKER_OWNER_PASSWORD"),
            prod: var("PROD").map(|v| v == "1").unwrap_or(false),
            host: var("HOST").unwrap_or_else(|| "127.0.0.1".into()),
            port: var("PORT").and_then(|v| v.parse().ok()).unwrap_or(8790),
            assets_dir: PathBuf::from(
                var("COOKER_ASSETS_DIR").unwrap_or_else(|| "./web/assets".into()),
            ),
        }
    }

    pub fn receipts_dir(&self) -> PathBuf {
        self.data_dir.join("receipts")
    }

    /// Public base URL written by the tunnel launcher, if it is running.
    pub fn tunnel_url(&self) -> Option<String> {
        std::fs::read_to_string(self.data_dir.join("tunnel_url.txt"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| s.starts_with("https://"))
    }
}
