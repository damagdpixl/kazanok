//! Bot-facing copy and keyboards. Ukrainian, terse, plain text (no parse_mode).

use serde_json::{json, Value};

pub const MENU_TEXT: &str = "Cooker — рецепти, план, покупки й чеки.";

/// The one keyboard: a `web_app` button plus every action the Mini App has.
/// Used for `/start` and `/menu` so there is always one tap back to anything.
pub fn menu_keyboard(webapp_url: &str) -> Value {
    json!({ "inline_keyboard": [
        [{ "text": "🍳 Відкрити Cooker", "web_app": { "url": webapp_url } }],
        [{ "text": "📅 План", "callback_data": "cmd:plan" },
         { "text": "🛒 Покупки", "callback_data": "cmd:shop" }],
        [{ "text": "🧾 Чек", "callback_data": "cmd:receipt" },
         { "text": "📊 Статистика", "callback_data": "cmd:stats" }],
        [{ "text": "🔑 Запросити", "callback_data": "cmd:invite" }],
    ]})
}

/// `cmd:shop` → `Some("shop")`. One dispatcher for buttons and commands.
pub fn callback_action(data: &str) -> Option<&str> {
    data.strip_prefix("cmd:").filter(|a| !a.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_covers_every_action() {
        let kb = menu_keyboard("https://example.test/app");
        let rows = kb["inline_keyboard"].as_array().unwrap();
        let flat: Vec<&Value> = rows.iter().flat_map(|r| r.as_array().unwrap()).collect();

        assert!(flat
            .iter()
            .any(|b| b["web_app"]["url"] == "https://example.test/app"));
        for action in ["plan", "shop", "receipt", "stats", "invite"] {
            let want = format!("cmd:{action}");
            assert!(
                flat.iter().any(|b| b["callback_data"] == want),
                "missing {want}"
            );
        }
        for b in &flat {
            if let Some(data) = b["callback_data"].as_str() {
                assert!(
                    data.len() <= 64,
                    "callback_data over the Bot API limit: {data}"
                );
            }
        }
    }

    #[test]
    fn callback_action_strips_the_prefix() {
        assert_eq!(callback_action("cmd:shop"), Some("shop"));
        assert_eq!(callback_action("cmd:"), None);
        assert_eq!(callback_action("shop"), None);
    }
}
