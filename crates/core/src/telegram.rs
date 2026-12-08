//! Telegram Bot API updates. This is the official bot API, not a personal-account client.

use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
pub struct Inbound {
    pub update_id: i64,
    pub chat_id: i64,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TelegramBatch {
    pub updates: Vec<Inbound>,
    pub next_offset: i64,
}

pub fn parse_updates(body: &str) -> Result<TelegramBatch, String> {
    let value: Value = serde_json::from_str(body).map_err(|err| err.to_string())?;
    if value.get("ok").and_then(|ok| ok.as_bool()) == Some(false) {
        let desc = value
            .get("description")
            .and_then(|d| d.as_str())
            .unwrap_or("telegram error");
        return Err(desc.to_string());
    }
    let result = value
        .get("result")
        .and_then(|r| r.as_array())
        .ok_or("telegram response has no result")?;
    let mut updates = Vec::new();
    let mut next_offset = 0;
    for item in result {
        let update_id = item
            .get("update_id")
            .and_then(|id| id.as_i64())
            .unwrap_or(0);
        next_offset = next_offset.max(update_id + 1);
        let Some(message) = item.get("message") else {
            continue;
        };
        let Some(text) = message.get("text").and_then(|t| t.as_str()) else {
            continue;
        };
        let Some(chat_id) = message.pointer("/chat/id").and_then(|id| id.as_i64()) else {
            continue;
        };
        updates.push(Inbound {
            update_id,
            chat_id,
            text: text.to_string(),
        });
    }
    Ok(TelegramBatch {
        updates,
        next_offset,
    })
}

pub fn send_message_body(chat_id: i64, text: &str) -> Value {
    json!({ "chat_id": chat_id, "text": text })
}

#[cfg(not(target_arch = "wasm32"))]
pub fn poll_once(token: &str, offset: i64) -> Result<TelegramBatch, String> {
    if token.trim().is_empty() {
        return Ok(TelegramBatch {
            updates: Vec::new(),
            next_offset: offset,
        });
    }
    let url = format!("https://api.telegram.org/bot{token}/getUpdates?timeout=0&offset={offset}");
    let body = ureq::get(&url)
        .timeout(std::time::Duration::from_secs(20))
        .call()
        .map_err(|err| err.to_string())?
        .into_string()
        .map_err(|err| err.to_string())?;
    parse_updates(&body)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn send_message(token: &str, chat_id: i64, text: &str) -> Result<(), String> {
    let url = format!("https://api.telegram.org/bot{token}/sendMessage");
    ureq::post(&url)
        .timeout(std::time::Duration::from_secs(20))
        .send_json(send_message_body(chat_id, text))
        .map_err(|err| err.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_text_updates_and_skips_non_messages() {
        let body = r#"{
            "ok": true,
            "result": [
                {"update_id": 4, "message": {"text": "hello", "chat": {"id": 9}}},
                {"update_id": 5, "edited_message": {"text": "nope"}}
            ]
        }"#;
        let batch = parse_updates(body).unwrap();
        assert_eq!(batch.updates.len(), 1);
        assert_eq!(batch.updates[0].text, "hello");
        assert_eq!(batch.updates[0].chat_id, 9);
        assert_eq!(batch.next_offset, 6);
        assert_eq!(send_message_body(9, "hi")["chat_id"], 9);
    }
}
