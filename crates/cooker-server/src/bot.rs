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
        // One transaction: the invite is consumed only if the user row lands, and expired or
        // non-user invites are refused (same expiry rule as /api/auth/register).
        self.db
            .tx(|tx| -> Result<bool, rusqlite::Error> {
                let now_s = now();
                let n = tx.execute(
                    "UPDATE invites SET used_by = ?1, used_at = ?2
                     WHERE code = ?3 AND used_by IS NULL AND kind = 'user'
                       AND (expires_at_ms = 0 OR expires_at_ms >= ?4)",
                    params![tg_id, now_s, code, crate::db::now_ms()],
                )?;
                if n != 1 {
                    return Ok(false);
                }
                tx.execute(
                    "INSERT INTO users (id, tg_id, name, role, created_at)
                     VALUES (?1, ?1, ?2, 'member', ?3)
                     ON CONFLICT(tg_id) DO NOTHING",
                    params![tg_id, format!("tg:{tg_id}"), now_s],
                )?;
                Ok(true)
            })
            .unwrap_or(false)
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
            let dest = dir.join(tg_temp_name());
            let size = client.download_file(&path, &dest).await?;
            let bytes = std::fs::read(&dest).with_context(|| "reading downloaded photo")?;
            // The temp download is only a handoff to ingest (which stores by content hash).
            let _ = std::fs::remove_file(&dest);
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
        "plan" => (plan_text(&state.db, chat)?, Some(keyboard(state))),
        "shop" => (shop_text(&state.db, chat)?, Some(keyboard(state))),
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

/// Collision-free temp name for a downloaded receipt photo: two photos in the same second (or
/// millisecond) must never overwrite each other before ingest reads them.
fn tg_temp_name() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!(
        "tg-{}-{}.jpg",
        chrono::Local::now().format("%Y%m%d%H%M%S%.6f"),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

fn plan_text(db: &Db, user: i64) -> Result<String> {
    // One lock: rows and their dish titles (all dishes of a multi-dish day).
    let rows: Vec<(String, Vec<String>)> = db.with(|c| {
        let plan_rows: Vec<(String, String, String)> = {
            let mut st = c.prepare(
                "SELECT p.day, p.slug, p.slugs FROM plan p
                  WHERE p.user_id = ?1 AND p.deleted_at_ms IS NULL ORDER BY p.day LIMIT 8",
            )?;
            let rows = st.query_map([user], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?;
            rows.filter_map(|r| r.ok()).collect()
        };
        let mut title_stmt =
            c.prepare("SELECT COALESCE((SELECT title FROM recipes WHERE slug = ?1), ?1)")?;
        let mut out: Vec<(String, Vec<String>)> = Vec::new();
        for (day, slug, slugs) in plan_rows {
            let mut list: Vec<String> = slugs
                .split(',')
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();
            if list.is_empty() {
                list.push(slug);
            }
            let titles: Vec<String> = list
                .iter()
                .map(|s| {
                    title_stmt
                        .query_row([s], |r| r.get::<_, String>(0))
                        .unwrap_or_else(|_| s.clone())
                })
                .collect();
            out.push((day, titles));
        }
        Ok(out)
    })?;
    if rows.is_empty() {
        return Ok("📅 План порожній. Відкрий Cooker → План і обери страви.".into());
    }
    let mut out = String::from("📅 План:\n");
    for (day, titles) in rows {
        out.push_str(&format!("{day} — {}\n", titles.join(", ")));
    }
    Ok(out)
}

fn shop_text(db: &Db, user: i64) -> Result<String> {
    let rows: Vec<String> = db.with(|c| {
        let mut st = c.prepare(
            "SELECT name FROM shopping
              WHERE user_id = ?1 AND done = 0 AND deleted_at_ms IS NULL
              ORDER BY category, name LIMIT 40",
        )?;
        let rows = st.query_map([user], |r| r.get::<_, String>(0))?;
        Ok(rows.filter_map(|r| r.ok()).collect::<Vec<_>>())
    })?;
    let pending: i64 = db.with(|c| {
        c.query_row(
            "SELECT COUNT(*) FROM shopping WHERE user_id = ?1 AND done = 0 AND deleted_at_ms IS NULL",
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
    db.with(|c| c.query_row("SELECT COUNT(*) FROM recipes", [], |r| r.get(0)))
}

/// Keep `vault` in the module graph for the bot's shopping replies.
#[allow(dead_code)]
fn _touch_vault(state: &AppState) -> Result<()> {
    let _ = vault::LIST_FILE;
    let _ = state;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db() -> (Db, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!(
            "cooker-bot-test-{}-{}.db",
            std::process::id(),
            chrono::Local::now().timestamp_nanos_opt().unwrap()
        ));
        let db = Db::open(&path).unwrap();
        db.ensure_owner(1).unwrap();
        (db, path)
    }

    fn cleanup(path: &std::path::Path) {
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{}", path.display(), suffix));
        }
    }

    // T-008: expired and non-user invites are refused; a valid code consumes invite+user atomically.
    #[test]
    fn redeem_invite_checks_expiry_and_is_atomic() {
        let (db, path) = temp_db();
        let store = BotStore { db: db.clone() };
        db.with(|c| {
            c.execute(
                "INSERT INTO invites (code, created_by, created_at, kind, expires_at_ms) VALUES
                   ('EXPIRED1', 1, 'x', 'user', 1000),
                   ('OWNER234', 1, 'x', 'owner', 0),
                   ('VALID234', 1, 'x', 'user', 0)",
                [],
            )?;
            Ok(())
        })
        .unwrap();

        assert!(!store.redeem_invite("EXPIRED1", 555), "expired invite is refused");
        assert!(!store.redeem_invite("OWNER234", 556), "non-user invite is refused");
        db.with(|c| {
            let users: i64 = c.query_row(
                "SELECT COUNT(*) FROM users WHERE id IN (555, 556)",
                [],
                |r| r.get(0),
            )?;
            assert_eq!(users, 0, "refused invites create no user row");
            let used: Option<i64> = c.query_row(
                "SELECT used_by FROM invites WHERE code = 'EXPIRED1'",
                [],
                |r| r.get(0),
            )?;
            assert!(used.is_none(), "refused invite stays unused");
            Ok(())
        })
        .unwrap();

        assert!(store.redeem_invite("VALID234", 777), "valid invite is redeemed");
        assert!(!store.redeem_invite("VALID234", 778), "a second redeem is refused");
        db.with(|c| {
            let users: i64 =
                c.query_row("SELECT COUNT(*) FROM users WHERE id = 777", [], |r| r.get(0))?;
            assert_eq!(users, 1);
            let used: Option<i64> = c.query_row(
                "SELECT used_by FROM invites WHERE code = 'VALID234'",
                [],
                |r| r.get(0),
            )?;
            assert_eq!(used, Some(777));
            Ok(())
        })
        .unwrap();
        cleanup(&path);
    }

    // T-006: /plan and /shop ignore tombstones and /plan lists every dish of a multi-dish day.
    #[test]
    fn plan_and_shop_text_ignore_tombstones_and_show_all_dishes() {
        let (db, path) = temp_db();
        db.with(|c| {
            c.execute(
                "INSERT INTO recipes (slug,title,kind,json,parsed_at) VALUES
                   ('borsch','Борщ','soup','{}','x'),
                   ('soup','Суп','soup','{}','x'),
                   ('salad','Салат','dish','{}','x')",
                [],
            )?;
            c.execute(
                "INSERT INTO plan (user_id,day,slug,slugs,portions,updated_at_ms) VALUES
                   (1,'2026-12-01','borsch','borsch,soup',1,1)",
                [],
            )?;
            c.execute(
                "INSERT INTO plan (user_id,day,slug,slugs,portions,updated_at_ms,deleted_at_ms) VALUES
                   (1,'2026-12-02','salad','salad',1,1,5)",
                [],
            )?;
            c.execute(
                "INSERT INTO shopping (user_id,name,norm,qty,unit,category,source,done,updated_at,cid) VALUES
                   (1,'Молоко','молоко',1,'л','Інше','вручну',0,'x','c1'),
                   (1,'Хліб','хліб',1,'шт','Інше','вручну',0,'x','c2')",
                [],
            )?;
            c.execute("UPDATE shopping SET deleted_at_ms = 5 WHERE cid = 'c2'", [])?;
            Ok(())
        })
        .unwrap();

        let plan = plan_text(&db, 1).unwrap();
        assert!(plan.contains("2026-12-01 — Борщ, Суп"), "{plan}");
        assert!(!plan.contains("2026-12-02"), "tombstoned day must not show: {plan}");
        assert!(!plan.contains("Салат"), "{plan}");

        let shop = shop_text(&db, 1).unwrap();
        assert!(shop.contains("Молоко"), "{shop}");
        assert!(!shop.contains("Хліб"), "deleted shopping item must not show: {shop}");
        assert!(shop.contains("(1)"), "pending count ignores tombstones: {shop}");
        cleanup(&path);
    }

    // T-036: two temp download names in the same second are distinct.
    #[test]
    fn tg_temp_names_do_not_collide() {
        let a = tg_temp_name();
        let b = tg_temp_name();
        assert_ne!(a, b);
        assert!(a.starts_with("tg-") && a.ends_with(".jpg"), "{a}");
        assert!(b.starts_with("tg-") && b.ends_with(".jpg"), "{b}");
    }
}
