//! Cooker Telegram bot: Bot API client, long-poll loop, invite codes and the update router.
//!
//! The crate knows nothing about SQLite — the server implements [`Store`] and hands it to
//! [`poll_forever`]. Text goes out without `parse_mode` (plain), so no escaping is needed.

pub mod invite;
pub mod menu;
pub mod route;

pub use invite::{generate_code, invite_code, invite_link, new_code};
pub use menu::{callback_action, menu_keyboard, MENU_TEXT};
pub use route::{route, Update};

use std::path::Path;
use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use serde_json::{json, Value};

pub const DEFAULT_API: &str = "https://api.telegram.org";

/// Retry ladder for a failing long poll (3 → 6 → 12 → 24 → 30 s). Telegram can answer
/// 502/504 for minutes; a fixed 3 s hammer turns the blip into a flood ban.
const BACKOFF: [u64; 5] = [3, 6, 12, 24, 30];

/// What the bot needs from the database. Implemented by the server over rusqlite.
pub trait Store: Send + Sync {
    fn is_allowed(&self, tg_id: i64) -> bool;
    /// Marks `code` as used by `tg_id`; `false` if unknown or already used.
    fn redeem_invite(&self, code: &str, tg_id: i64) -> bool;
    /// Must retry on a UNIQUE collision (a fresh [`new_code`] each attempt).
    fn create_invite(&self, by: i64) -> String;
}

#[derive(Clone)]
pub struct TgClient {
    token: String,
    api: String,
    http: reqwest::Client,
}

impl TgClient {
    /// `api_base` overrides `https://api.telegram.org` (a local mock server in tests).
    pub fn new(token: String, api_base: Option<String>) -> Self {
        let api = api_base
            .unwrap_or_else(|| DEFAULT_API.to_string())
            .trim_end_matches('/')
            .to_string();
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            // Above the 30 s long poll, below "hangs forever".
            .timeout(Duration::from_secs(55))
            .build()
            .expect("TLS backend");
        Self { token, api, http }
    }

    async fn call(&self, method: &str, body: Value) -> Result<Value> {
        let url = format!("{}/bot{}/{}", self.api, self.token, method);
        // `without_url()` keeps the bot token out of any logged/returned error.
        let resp = self
            .http
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|e| anyhow!("{method}: request failed: {}", e.without_url()))?;
        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| anyhow!("{method}: body read failed: {}", e.without_url()))?;
        let v: Value = serde_json::from_str(&text).with_context(|| {
            let head: String = text.chars().take(200).collect();
            format!("{method}: HTTP {status}, non-JSON body: {head}")
        })?;
        if v["ok"].as_bool() == Some(true) {
            Ok(v.get("result").cloned().unwrap_or(Value::Null))
        } else {
            Err(anyhow!(
                "{method}: {} {}",
                v["error_code"],
                v["description"].as_str().unwrap_or("unknown error")
            ))
        }
    }

    /// Raw `getMe` result (the live smoke test asserts on it).
    pub async fn get_me(&self) -> Result<Value> {
        self.call("getMe", json!({})).await
    }

    /// One long poll. `timeout_s` must stay under the client timeout (55 s).
    pub async fn get_updates(&self, offset: Option<i64>, timeout_s: u32) -> Result<Vec<Value>> {
        let r = self
            .call(
                "getUpdates",
                json!({
                    "offset": offset,
                    "timeout": timeout_s,
                    "allowed_updates": ["message", "callback_query"],
                }),
            )
            .await?;
        Ok(r.as_array().cloned().unwrap_or_default())
    }

    /// Sends plain text; returns the message id (for a later [`edit_message`]).
    pub async fn send_message(&self, chat: i64, text: &str, kb: Option<Value>) -> Result<i64> {
        let mut body = json!({ "chat_id": chat, "text": text });
        if let Some(kb) = kb {
            body["reply_markup"] = kb;
        }
        let r = self.call("sendMessage", body).await?;
        Ok(r["message_id"].as_i64().unwrap_or_default())
    }

    pub async fn edit_message(
        &self,
        chat: i64,
        message_id: i64,
        text: &str,
        kb: Option<Value>,
    ) -> Result<()> {
        let mut body = json!({ "chat_id": chat, "message_id": message_id, "text": text });
        if let Some(kb) = kb {
            body["reply_markup"] = kb;
        }
        match self.call("editMessageText", body).await {
            // Redrawing an unchanged screen is not a failure.
            Err(e) if e.to_string().contains("message is not modified") => Ok(()),
            other => other.map(|_| ()),
        }
    }

    /// Answers the callback spinner. Call it first, before the slow work.
    pub async fn answer_callback(&self, id: &str, text: &str) -> Result<()> {
        self.call(
            "answerCallbackQuery",
            json!({ "callback_query_id": id, "text": text }),
        )
        .await
        .map(|_| ())
    }

    pub async fn get_file_path(&self, file_id: &str) -> Result<String> {
        let r = self.call("getFile", json!({ "file_id": file_id })).await?;
        r["file_path"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| anyhow!("getFile: no file_path for {file_id}"))
    }

    /// Bot API caps bot downloads at 20 MB; a receipt photo is far below that, so the body
    /// is buffered whole. `shortcut: whole file in memory, stream it above ~20 MB`.
    pub async fn download_file(&self, path: &str, dest: &Path) -> Result<u64> {
        let url = format!("{}/file/bot{}/{}", self.api, self.token, path);
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| anyhow!("download {path}: request failed: {}", e.without_url()))?
            .error_for_status()
            .map_err(|e| anyhow!("download {path}: HTTP error: {}", e.without_url()))?;
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| anyhow!("download {path}: read failed: {}", e.without_url()))?;
        if let Some(dir) = dest.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("mkdir {}", dir.display()))?;
        }
        std::fs::write(dest, &bytes).with_context(|| format!("write {}", dest.display()))?;
        Ok(bytes.len() as u64)
    }

    /// `/` autocomplete. Commands only appear after a restart — call this at startup.
    pub async fn set_my_commands(&self, cmds: &[(&str, &str)]) -> Result<()> {
        let commands: Vec<Value> = cmds
            .iter()
            .map(|(cmd, desc)| json!({ "command": cmd, "description": desc }))
            .collect();
        self.call("setMyCommands", json!({ "commands": commands }))
            .await
            .map(|_| ())
    }

    /// The button next to the input field (default scope). Needs a public https URL.
    pub async fn set_menu_button(&self, url: &str, text: &str) -> Result<()> {
        self.call(
            "setChatMenuButton",
            json!({ "menu_button": { "type": "web_app", "text": text, "web_app": { "url": url } } }),
        )
        .await
        .map(|_| ())
    }
}

fn chat_id(update: &Update) -> Option<i64> {
    match update {
        Update::Start { chat, .. }
        | Update::Menu { chat }
        | Update::Command { chat, .. }
        | Update::ReceiptPhoto { chat, .. }
        | Update::Callback { chat, .. } => Some(*chat),
        Update::Ignore => None,
    }
}

fn backoff_delay(fails: u32) -> u64 {
    BACKOFF[(fails.saturating_sub(1) as usize).min(BACKOFF.len() - 1)]
}

/// Long-poll forever: dispatch allowed chats to `on_update`, redeem `inv_` codes for the rest,
/// stay silent for everyone else. Backs off 3/6/12/24/30 s and logs `poll #N` / `poll recovered`.
///
/// The offset lives in memory: after a restart Telegram replays up to 24 h of updates, so a
/// handler must tolerate seeing the same update twice.
pub async fn poll_forever<F, Fut>(client: &TgClient, store: &dyn Store, mut on_update: F)
where
    F: FnMut(Update) -> Fut,
    Fut: std::future::Future<Output = ()>,
{
    let mut offset: Option<i64> = None;
    let mut fails: u32 = 0;
    loop {
        let updates = match client.get_updates(offset, 30).await {
            Ok(updates) => updates,
            Err(e) => {
                fails += 1;
                let delay = backoff_delay(fails);
                eprintln!("cooker-tg: poll #{fails} failed: {e:#}; retry in {delay}s");
                tokio::time::sleep(Duration::from_secs(delay)).await;
                continue;
            }
        };
        if fails > 0 {
            eprintln!("cooker-tg: poll recovered after {fails} failure(s)");
            fails = 0;
        }

        for raw in &updates {
            if let Some(id) = raw["update_id"].as_i64() {
                offset = Some(id + 1);
            }
            let update = route(raw);
            let Some(chat) = chat_id(&update) else {
                continue;
            };

            if !store.is_allowed(chat) {
                if let Update::Start {
                    payload: Some(payload),
                    ..
                } = &update
                {
                    let ok =
                        invite_code(payload).is_some_and(|code| store.redeem_invite(&code, chat));
                    let text = if ok {
                        "✅ Доступ відкрито. Тисни /menu."
                    } else {
                        "❌ Код недійсний або вже використаний."
                    };
                    if let Err(e) = client.send_message(chat, text, None).await {
                        eprintln!("cooker-tg: invite reply to {chat} failed: {e:#}");
                    }
                }
                continue; // silent for strangers: a "forbidden" reply only confirms the bot
            }

            on_update(update).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_ladder() {
        let got: Vec<u64> = (1..=8).map(backoff_delay).collect();
        assert_eq!(got, vec![3, 6, 12, 24, 30, 30, 30, 30]);
    }

    // T-009: a transport error must not leak the bot token embedded in the request URL.
    #[tokio::test]
    async fn request_errors_do_not_leak_the_bot_token() {
        let token = "123456:SECRET-TOKEN-VALUE";
        let client = TgClient::new(token.into(), Some("http://127.0.0.1:1".into()));
        let err = client.get_me().await.unwrap_err();
        let full = format!("{err:#}");
        assert!(!full.contains(token), "bot token leaked in error: {full}");
        assert!(!full.contains("SECRET-TOKEN-VALUE"), "bot token leaked in error: {full}");
        assert!(full.contains("getMe"), "error still names the method: {full}");

        let dest = std::env::temp_dir().join("cooker-tg-never-downloaded.jpg");
        let err = client.download_file("photos/file.jpg", &dest).await.unwrap_err();
        let full = format!("{err:#}");
        assert!(!full.contains(token), "bot token leaked in download error: {full}");
        assert!(full.contains("download photos/file.jpg"), "error still names the file: {full}");
    }
}
