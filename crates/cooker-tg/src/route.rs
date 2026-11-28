//! Pure update router. No network, no store: the caller gates on `Store::is_allowed`.

use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Update {
    /// `/start` with the optional deep-link payload kept raw (`inv_AB12CD`, …).
    Start {
        chat: i64,
        payload: Option<String>,
    },
    Menu {
        chat: i64,
    },
    /// Any other `/command`, name without the slash, lowercased, `@bot` suffix stripped.
    Command {
        chat: i64,
        name: String,
    },
    /// Message photo (largest size) or an image document — the receipt to OCR.
    ReceiptPhoto {
        chat: i64,
        file_id: String,
    },
    Callback {
        id: String,
        chat: i64,
        data: String,
    },
    Ignore,
}

/// Telegram update → what the bot should do. Pure.
pub fn route(update: &Value) -> Update {
    if let Some(cq) = update.get("callback_query") {
        let (Some(id), Some(chat)) = (cq["id"].as_str(), cq["message"]["chat"]["id"].as_i64())
        else {
            return Update::Ignore; // inline-mode callbacks carry no chat
        };
        return Update::Callback {
            id: id.to_string(),
            chat,
            data: cq["data"].as_str().unwrap_or_default().to_string(),
        };
    }

    let Some(msg) = update.get("message") else {
        return Update::Ignore;
    };
    let Some(chat) = msg["chat"]["id"].as_i64() else {
        return Update::Ignore;
    };

    if let Some(file_id) = msg["photo"].as_array().and_then(|sizes| sizes.last()) {
        if let Some(file_id) = file_id["file_id"].as_str() {
            return Update::ReceiptPhoto {
                chat,
                file_id: file_id.to_string(),
            };
        }
    }
    if let Some(file_id) = msg.get("document").and_then(|d| {
        let image = d["mime_type"]
            .as_str()
            .is_some_and(|m| m.starts_with("image/"));
        image.then(|| d["file_id"].as_str()).flatten()
    }) {
        return Update::ReceiptPhoto {
            chat,
            file_id: file_id.to_string(),
        };
    }

    let Some(text) = msg["text"].as_str() else {
        return Update::Ignore;
    };
    let text = text.trim();
    let Some(rest) = text.strip_prefix('/') else {
        return Update::Ignore;
    };
    let (head, arg) = match rest.split_once(char::is_whitespace) {
        Some((head, arg)) => (head, Some(arg.trim()).filter(|a| !a.is_empty())),
        None => (rest, None),
    };
    let name = head
        .split('@')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    match name.as_str() {
        "start" => Update::Start {
            chat,
            payload: arg.map(str::to_string),
        },
        "menu" => Update::Menu { chat },
        "" => Update::Ignore, // a bare "/"
        _ => Update::Command { chat, name },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn message(chat: i64, text: &str) -> Value {
        json!({ "update_id": 1, "message": { "message_id": 5, "chat": { "id": chat, "type": "private" }, "text": text } })
    }

    #[test]
    fn start_with_invite_payload() {
        assert_eq!(
            route(&message(42, "/start inv_AB12CD")),
            Update::Start {
                chat: 42,
                payload: Some("inv_AB12CD".into())
            }
        );
    }

    #[test]
    fn start_bare_and_with_bot_suffix() {
        assert_eq!(
            route(&message(42, "/start")),
            Update::Start {
                chat: 42,
                payload: None
            }
        );
        assert_eq!(
            route(&message(
                42,
                "/start@Cooker_sdfglkjhsdgkhjfl_bot inv_AB12CD"
            )),
            Update::Start {
                chat: 42,
                payload: Some("inv_AB12CD".into())
            }
        );
    }

    #[test]
    fn commands() {
        assert_eq!(
            route(&message(42, "/plan")),
            Update::Command {
                chat: 42,
                name: "plan".into()
            }
        );
        assert_eq!(
            route(&message(42, "  /Plan@Cooker_bot  ")),
            Update::Command {
                chat: 42,
                name: "plan".into()
            }
        );
        assert_eq!(route(&message(42, "/menu")), Update::Menu { chat: 42 });
        assert_eq!(route(&message(42, "/")), Update::Ignore);
    }

    #[test]
    fn plain_text_is_ignored() {
        assert_eq!(route(&message(42, "привіт")), Update::Ignore);
        assert_eq!(route(&message(42, "inv_AB12CD")), Update::Ignore);
    }

    #[test]
    fn photo_takes_the_largest_size() {
        let u = json!({ "update_id": 2, "message": {
            "message_id": 6, "chat": { "id": 42 },
            "photo": [ { "file_id": "small", "width": 90 }, { "file_id": "big", "width": 1280 } ]
        }});
        assert_eq!(
            route(&u),
            Update::ReceiptPhoto {
                chat: 42,
                file_id: "big".into()
            }
        );
    }

    #[test]
    fn image_document_is_a_receipt() {
        let u = json!({ "update_id": 3, "message": {
            "message_id": 7, "chat": { "id": 42 },
            "document": { "file_id": "doc1", "mime_type": "image/jpeg", "file_name": "paragon.jpg" }
        }});
        assert_eq!(
            route(&u),
            Update::ReceiptPhoto {
                chat: 42,
                file_id: "doc1".into()
            }
        );

        let pdf = json!({ "update_id": 4, "message": {
            "message_id": 8, "chat": { "id": 42 },
            "document": { "file_id": "doc2", "mime_type": "application/pdf" }
        }});
        assert_eq!(route(&pdf), Update::Ignore);
    }

    #[test]
    fn callback_cmd_shop() {
        let u = json!({ "update_id": 9, "callback_query": {
            "id": "cb1", "data": "cmd:shop",
            "message": { "message_id": 10, "chat": { "id": 42 } }
        }});
        assert_eq!(
            route(&u),
            Update::Callback {
                id: "cb1".into(),
                chat: 42,
                data: "cmd:shop".into()
            }
        );
    }

    #[test]
    fn foreign_chat_is_routed_with_its_own_chat_id() {
        // route is pure; the owner gate lives in the poll loop via Store::is_allowed.
        assert_eq!(
            route(&message(999, "/plan")),
            Update::Command {
                chat: 999,
                name: "plan".into()
            }
        );
        assert_eq!(route(&message(999, "hi")), Update::Ignore);
    }

    #[test]
    fn non_message_updates_are_ignored() {
        assert_eq!(
            route(
                &json!({ "update_id": 11, "edited_message": { "chat": { "id": 42 }, "text": "/plan" } })
            ),
            Update::Ignore
        );
        assert_eq!(route(&json!({ "update_id": 12 })), Update::Ignore);
        assert_eq!(
            route(&json!({ "update_id": 13, "message": { "text": "/plan" } })),
            Update::Ignore
        );
    }
}
