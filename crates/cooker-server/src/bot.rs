//! Telegram side: long-poll loop, invite redemption, chat commands and the weekly report.

use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use rusqlite::params;
use serde_json::{json, Value};

use cooker_tg::{
    callback_action, invite_link, menu_keyboard, new_code, poll_forever, route::Update, Store,
    TgClient, MENU_TEXT,
};

use crate::db::{now, today, Db};
use crate::{receipts, vault, AppState};

pub type St = Arc<AppState>;

struct BotStore {
    db: Db,
}

impl Store for BotStore {
    fn is_allowed(&self, tg_id: i64) -> bool {
        self.db.user_exists(tg_id).unwrap_or(false)
    }

    fn redeem_invite(&self, code: &str, tg_id: i64) -> bool {
        let ok = self
            .db
            .with(|c| {
                let n = c.execute(
                    "UPDATE invites SET used_by = ?1, used_at = ?2
                     WHERE code = ?3 AND used_by IS NULL",
                    params![tg_id, now(), code],
                )?;
                Ok(n == 1)
            })
            .unwrap_or(false);
        if ok {
            let _ = self.db.with(|c| {
                c.execute(
                    "INSERT INTO users (id, tg_id, name, role, created_at)
                     VALUES (?1, ?1, ?2, 'member', ?3)
                     ON CONFLICT(tg_id) DO NOTHING",
                    params![tg_id, format!("tg:{tg_id}"), now()],
                )?;
                Ok(())
            });
        }
        ok
    }

    fn create_invite(&self, by: i64) -> String {
        for _ in 0..8 {
            let code = new_code();
            let ok = self
                .db
                .with(|c| {
                    c.execute(
                        "INSERT INTO invites (code, created_by, created_at) VALUES (?1,?2,?3)",
                        params![code, by, now()],
                    )?;
                    Ok(())
                })
                .is_ok();
            if ok {
                return code;
            }
        }
        "ПОМИЛКА".into()
    }
}

pub fn spawn(state: St, token: String) {
    tokio::spawn(async move {
        let client = TgClient::new(token, None);
        let store = Arc::new(BotStore {
            db: state.db.clone(),
        });

        if let Err(e) = client
            .set_my_commands(&[
                ("menu", "Меню Cooker"),
                ("plan", "План на тиждень"),
                ("shop", "Що купити"),
                ("receipt", "Додати чек"),
                ("stats", "Витрати за місяць"),
                ("invite", "Запросити доступ"),
            ])
            .await
        {
            eprintln!("cooker bot: setMyCommands failed: {e:#}");
        }
        if let Some(url) = state.cfg.tunnel_url() {
            let app = format!("{url}/#/today");
            if let Err(e) = client.set_menu_button(&app, "Cooker").await {
                eprintln!("cooker bot: setChatMenuButton failed: {e:#}");
            }
        }

        spawn_weekly_report(state.clone());

        let handler_state = state.clone();
        let handler_client = client.clone();
        poll_forever(&client, store.as_ref(), move |update| {
            let st = handler_state.clone();
            let c = handler_client.clone();
            async move {
                if let Err(e) = handle(st, c, update).await {
                    eprintln!("cooker bot: {e:#}");
                }
            }
        })
        .await;
    });
}

fn keyboard(state: &AppState) -> Value {
    match state.cfg.tunnel_url() {
        Some(url) => menu_keyboard(&format!("{url}/#/today")),
        None => json!({ "inline_keyboard": [
            [{ "text": "📅 План", "callback_data": "cmd:plan" }, { "text": "🛒 Покупки", "callback_data": "cmd:shop" }],
            [{ "text": "🧾 Чек", "callback_data": "cmd:receipt" }, { "text": "📊 Статистика", "callback_data": "cmd:stats" }],
            [{ "text": "🔑 Запросити", "callback_data": "cmd:invite" }],
        ]}),
    }
}

async fn handle(state: St, client: TgClient, update: Update) -> Result<()> {
    match update {
        Update::Start { chat, .. } | Update::Menu { chat } => {
            client
                .send_message(chat, MENU_TEXT, Some(keyboard(&state)))
                .await?;
        }
        Update::Command { chat, name } => dispatch(&state, &client, chat, &name).await?,
        Update::Callback { id, chat, data } => {
            let _ = client.answer_callback(&id, "").await;
            if let Some(action) = callback_action(&data) {
                dispatch(&state, &client, chat, action).await?;
            }
        }
        Update::ReceiptPhoto { chat, file_id } => {
            let path = client.get_file_path(&file_id).await?;
            let dir = state.cfg.receipts_dir();
            std::fs::create_dir_all(&dir)?;
            let dest = dir.join(format!(
                "tg-{}.jpg",
                chrono::Local::now().format("%Y%m%d%H%M%S")
            ));
            let size = client.download_file(&path, &dest).await?;
            let bytes = std::fs::read(&dest).with_context(|| "reading downloaded photo")?;
            let receipt = receipts::ingest(&state, bytes, chat).await?;
            let total = receipt.get("total").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let items = receipt
                .get("items")
                .and_then(|v| v.as_array())
                .map(|a| a.len())
                .unwrap_or(0);
            let text = format!(
                "🧾 {} · {} zł · {} поз.\nФото {} КБ збережено. Відкрий Cooker, щоб виправити позиції.",
                receipt.get("store").and_then(|v| v.as_str()).unwrap_or("Чек"),
                format!("{total:.2}").replace('.', ","),
                items,
                size / 1024
            );
            client
                .send_message(chat, &text, Some(keyboard(&state)))
                .await?;
        }
        Update::Ignore => {}
    }
    Ok(())
}

async fn dispatch(state: &AppState, client: &TgClient, chat: i64, action: &str) -> Result<()> {
    let (text, kb) = match action {
        "plan" => (plan_text(state, chat)?, Some(keyboard(state))),
        "shop" => (shop_text(state, chat)?, Some(keyboard(state))),
        "receipt" => (
            "🧾 Надішли фото чека сюди або відкрий Cooker → Чеки.".to_string(),
            Some(keyboard(state)),
        ),
        "stats" => (stats_text(state, chat)?, Some(keyboard(state))),
        "invite" => {
            let by = state.cfg.owner_id;
            let code = create_invite(state, by);
            let link = invite_link(&state.cfg.bot_username, &code);
            (
                format!("🔑 Одноразове запрошення:\n{link}\nДіє до першого використання."),
                Some(keyboard(state)),
            )
        }
        _ => (MENU_TEXT.to_string(), Some(keyboard(state))),
    };
    client.send_message(chat, &text, kb).await?;
    Ok(())
}

fn create_invite(state: &AppState, by: i64) -> String {
    let store = BotStore {
        db: state.db.clone(),
    };
    store.create_invite(by)
}

fn plan_text(state: &AppState, user: i64) -> Result<String> {
    let rows: Vec<(String, String, String)> = state.db.with(|c| {
        let mut st = c.prepare(
            "SELECT p.day, p.slug, COALESCE(r.title, p.slug) FROM plan p
             LEFT JOIN recipes r ON r.slug = p.slug
             WHERE p.user_id = ?1 ORDER BY p.day LIMIT 8",
        )?;
        let rows = st.query_map([user], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })?;
    if rows.is_empty() {
        return Ok("📅 План порожній. Відкрий Cooker → План і обери страви.".into());
    }
    let mut out = String::from("📅 План:\n");
    for (day, _, title) in rows {
        out.push_str(&format!("{day} — {title}\n"));
    }
    Ok(out)
}

fn shop_text(state: &AppState, user: i64) -> Result<String> {
    let rows: Vec<String> = state.db.with(|c| {
        let mut st = c.prepare(
            "SELECT name FROM shopping WHERE user_id = ?1 AND done = 0
             ORDER BY category, name LIMIT 40",
        )?;
        let rows = st.query_map([user], |r| r.get::<_, String>(0))?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })?;
    let pending: i64 = state.db.with(|c| {
        c.query_row(
            "SELECT COUNT(*) FROM shopping WHERE user_id = ?1 AND done = 0",
            [user],
            |r| r.get(0),
        )
    })?;
    if rows.is_empty() {
        return Ok("🛒 Список порожній — згенеруй його з плану в Cooker.".into());
    }
    let mut out = format!("🛒 Купити ({pending}):\n");
    for r in rows {
        out.push_str(&format!("• {r}\n"));
    }
    Ok(out)
}

fn stats_text(state: &AppState, user: i64) -> Result<String> {
    let month = &today()[..7];
    let like = format!("{month}%");
    let (total, n): (f64, i64) = state.db.with(|c| {
        c.query_row(
            "SELECT COALESCE(SUM(total),0), COUNT(*) FROM receipts
             WHERE user_id = ?1 AND day LIKE ?2",
            params![user, &like],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
    })?;
    let top: Option<(String, f64)> = state
        .db
        .with(|c| {
            c.query_row(
                "SELECT COALESCE(it.category,'Інше'), SUM(COALESCE(it.price,0)*COALESCE(it.qty,1)) v
             FROM receipt_items it JOIN receipts r ON r.id = it.receipt_id
             WHERE r.user_id = ?1 AND r.day LIKE ?2 GROUP BY 1 ORDER BY v DESC LIMIT 1",
                params![user, &like],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
        })
        .ok();
    let mut out = format!(
        "📊 {month}: {} zł за {n} чеками",
        format!("{total:.2}").replace('.', ",")
    );
    if let Some((cat, v)) = top {
        out.push_str(&format!(
            "\nНайбільше: {cat} — {} zł",
            format!("{v:.2}").replace('.', ",")
        ));
    }
    Ok(out)
}

/// Weekly spending report, Monday 09:00 local. One message, no other notifications.
fn spawn_weekly_report(state: St) {
    tokio::spawn(async move {
        let Some(token) = state.cfg.bot_token.clone() else {
            return;
        };
        let client = TgClient::new(token, None);
        loop {
            tokio::time::sleep(Duration::from_secs(1800)).await;
            let now = chrono::Local::now();
            if now.format("%u").to_string() != "1" || now.format("%H").to_string() != "09" {
                continue;
            }
            let stamp = now.format("%Y-%m-%d").to_string();
            let sent = state
                .db
                .setting("last_weekly_report")
                .ok()
                .flatten()
                .unwrap_or_default();
            if sent == stamp {
                continue;
            }
            let since = (now - chrono::Duration::days(7))
                .format("%Y-%m-%d")
                .to_string();
            let total: f64 = state
                .db
                .with(|c| {
                    c.query_row(
                        "SELECT COALESCE(SUM(total),0) FROM receipts
                         WHERE user_id = ?1 AND day >= ?2",
                        params![state.cfg.owner_id, &since],
                        |r| r.get(0),
                    )
                })
                .unwrap_or(0.0);
            let text = format!(
                "📈 Тиждень: {} zł на продукти. Відкрий Cooker → Чеки для деталей.",
                format!("{total:.2}").replace('.', ",")
            );
            if client
                .send_message(state.cfg.owner_id, &text, None)
                .await
                .is_ok()
            {
                let _ = state.db.set_setting("last_weekly_report", &stamp);
            }
        }
    });
}

/// Used by /api/health style checks in tests: the table must be readable after boot.
#[allow(dead_code)]
fn _assert_recipes(db: &Db) -> Result<i64> {
    Ok(db.with(|c| c.query_row("SELECT COUNT(*) FROM recipes", [], |r| r.get(0)))?)
}

/// Keep `vault` in the module graph for the bot's shopping replies.
#[allow(dead_code)]
fn _touch_vault(state: &AppState) -> Result<()> {
    let _ = vault::LIST_FILE;
    let _ = state;
    Ok(())
}
