//! Personal WhatsApp Web text channel (own number, not Business).
//!
//! Session state lives next to `secrets.json` and never enters the event log.
//! Linking uses a QR / pairing challenge written for a desktop bridge. The bridge
//! is optional: set `RUNEMATE_WHATSAPP` to a helper that speaks the file protocol
//! below, or drop inbox lines into `whatsapp_inbox.jsonl` yourself.

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::store::data_dir;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct WhatsAppSession {
    pub linked: bool,
    pub qr: String,
    pub pairing_code: String,
    pub notice: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct WhatsAppInbound {
    pub chat_id: String,
    pub text: String,
}

pub fn session_path() -> std::path::PathBuf {
    data_dir().join("whatsapp.session.json")
}

pub fn inbox_path() -> std::path::PathBuf {
    data_dir().join("whatsapp_inbox.jsonl")
}

#[allow(dead_code)]
pub fn outbox_path() -> std::path::PathBuf {
    data_dir().join("whatsapp_outbox.jsonl")
}

pub fn load_session() -> WhatsAppSession {
    load_session_from(&data_dir())
}

pub fn load_session_from(dir: &std::path::Path) -> WhatsAppSession {
    let Ok(text) = std::fs::read_to_string(dir.join("whatsapp.session.json")) else {
        return WhatsAppSession::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

/// Placeholder written by [`begin_link`] before the desktop bridge replaces it.
pub fn is_live_qr_payload(qr: &str) -> bool {
    let qr = qr.trim();
    !qr.is_empty() && !qr.starts_with("runemate-wa://")
}

/// Monospace QR matrix for Settings. Returns `None` for empty or placeholder payloads.
pub fn qr_matrix(payload: &str) -> Option<String> {
    if !is_live_qr_payload(payload) {
        return None;
    }
    let code = qrcode::QrCode::new(payload.as_bytes()).ok()?;
    Some(
        code.render::<char>()
            .quiet_zone(true)
            .module_dimensions(1, 1)
            .dark_color('█')
            .light_color(' ')
            .build(),
    )
}

pub fn save_session(session: &WhatsAppSession) -> Result<(), String> {
    save_session_in(&data_dir(), session)
}

pub fn save_session_in(dir: &std::path::Path, session: &WhatsAppSession) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|err| err.to_string())?;
    let text = serde_json::to_string_pretty(session).map_err(|err| err.to_string())?;
    std::fs::write(dir.join("whatsapp.session.json"), text).map_err(|err| err.to_string())
}

/// Start (or refresh) a link challenge. Shows a QR payload the user scans in WhatsApp.
pub fn begin_link() -> Result<WhatsAppSession, String> {
    begin_link_in(&data_dir())
}

pub fn begin_link_in(dir: &std::path::Path) -> Result<WhatsAppSession, String> {
    let mut bytes = [0u8; 8];
    let _ = getrandom::getrandom(&mut bytes);
    let code = bytes
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<String>();
    let session = WhatsAppSession {
        linked: false,
        qr: format!("runemate-wa://link/{code}"),
        pairing_code: code.chars().take(8).collect(),
        notice: "Scan this with WhatsApp → Linked devices. Personal number only; not the Business API. Unofficial clients can violate WhatsApp terms and risk a ban.".into(),
    };
    save_session_in(dir, &session)?;
    spawn_bridge(&["link"]);
    Ok(session)
}

/// Mark the session linked after the bridge (or a manual confirm) finishes pairing.
pub fn confirm_linked() -> Result<WhatsAppSession, String> {
    confirm_linked_in(&data_dir())
}

pub fn confirm_linked_in(dir: &std::path::Path) -> Result<WhatsAppSession, String> {
    let mut session = load_session_from(dir);
    if session.pairing_code.is_empty() && session.qr.is_empty() {
        session = begin_link_in(dir)?;
    }
    session.linked = true;
    session.notice = "WhatsApp linked on this device. Text messages only.".into();
    save_session_in(dir, &session)?;
    Ok(session)
}

pub fn unlink() -> Result<(), String> {
    let _ = std::fs::remove_file(session_path());
    let _ = std::fs::remove_file(inbox_path());
    Ok(())
}

pub fn poll_inbox() -> Result<Vec<WhatsAppInbound>, String> {
    poll_inbox_in(&data_dir())
}

pub fn poll_inbox_in(dir: &std::path::Path) -> Result<Vec<WhatsAppInbound>, String> {
    let path = dir.join("whatsapp_inbox.jsonl");
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(&path).map_err(|err| err.to_string())?;
    let mut items = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Ok(item) = serde_json::from_str::<WhatsAppInbound>(line) {
            items.push(item);
        }
    }
    // Consume the inbox so the same text is not answered twice.
    let _ = std::fs::write(&path, "");
    Ok(items)
}

pub fn send_text(chat_id: &str, text: &str) -> Result<(), String> {
    send_text_in(&data_dir(), chat_id, text)
}

pub fn send_text_in(dir: &std::path::Path, chat_id: &str, text: &str) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|err| err.to_string())?;
    let line = json!({ "chat_id": chat_id, "text": text }).to_string();
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("whatsapp_outbox.jsonl"))
        .map_err(|err| err.to_string())?;
    writeln!(file, "{line}").map_err(|err| err.to_string())?;
    spawn_bridge(&["flush"]);
    Ok(())
}

fn spawn_bridge(args: &[&str]) {
    // Unit tests must not launch Node/Baileys or touch the network.
    // `cfg!(test)` covers `cargo test -p runemate-core`; the data-dir override
    // covers dependent crates (`app`) that link core without `--cfg test`.
    if cfg!(test) || crate::store::data_dir_is_overridden() {
        let _ = args;
        return;
    }
    if let Ok(runner) = std::env::var("RUNEMATE_WHATSAPP") {
        let runner = runner.trim();
        if !runner.is_empty() {
            let mut parts = split_cmdline(runner);
            if let Some(program) = parts.first().cloned() {
                let rest: Vec<String> = parts.drain(1..).collect();
                let _ = std::process::Command::new(program)
                    .args(&rest)
                    .args(args)
                    .spawn();
            }
            return;
        }
    }
    if let Some(script) = discover_bridge_script() {
        let node = if cfg!(windows) { "node" } else { "node" };
        let _ = std::process::Command::new(node)
            .arg(&script)
            .args(args)
            .spawn();
    }
}

fn discover_bridge_script() -> Option<std::path::PathBuf> {
    let mut roots = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }
    if let Ok(manifest) = std::env::var("CARGO_MANIFEST_DIR") {
        let manifest = std::path::PathBuf::from(manifest);
        roots.push(manifest.join("../.."));
    }
    for root in roots {
        let candidate = root.join("tools/whatsapp_bridge.mjs");
        if let Ok(path) = candidate.canonicalize() {
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}

fn split_cmdline(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in value.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ' ' if !in_quotes => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(ch),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_and_inbox_stay_out_of_event_shape() {
        let dir = std::env::temp_dir().join(format!("runemate-wa-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let session = begin_link_in(&dir).unwrap();
        assert!(!session.qr.is_empty());
        assert!(!session.linked);
        let linked = confirm_linked_in(&dir).unwrap();
        assert!(linked.linked);
        let inbox = dir.join("whatsapp_inbox.jsonl");
        std::fs::write(
            &inbox,
            "{\"chat_id\":\"x\",\"text\":\"hi from wa\"}\n",
        )
        .unwrap();
        let items = poll_inbox_in(&dir).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].text, "hi from wa");
        send_text_in(&dir, "x", "reply").unwrap();
        let out = std::fs::read_to_string(dir.join("whatsapp_outbox.jsonl")).unwrap();
        assert!(out.contains("reply"));
        assert!(dir.join("whatsapp.session.json").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rewritten_session_file_is_what_load_returns() {
        let dir = std::env::temp_dir().join(format!("runemate-wa-reload-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        begin_link_in(&dir).unwrap();
        let bridge = WhatsAppSession {
            linked: true,
            qr: "2@bridge-live-qr-payload,abcdefghijklmnopqrstuvwxyz".into(),
            pairing_code: String::new(),
            notice: "WhatsApp linked on this device. Text messages only.".into(),
        };
        save_session_in(&dir, &bridge).unwrap();
        let loaded = load_session_from(&dir);
        assert_eq!(loaded, bridge);
        assert!(is_live_qr_payload(&loaded.qr));
        let matrix = qr_matrix(&loaded.qr).expect("live payload renders");
        assert!(matrix.contains('█'));
        assert!(qr_matrix("runemate-wa://link/ABCD").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
