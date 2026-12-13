//! Encrypted event envelopes, an in-process hub, and the HTTP sync client.
//!
//! `GET /v1/events?after=<cursor>` and `POST /v1/events` with
//! `Authorization: Bearer <secret>`. The cursor is a server sequence, not a lamport,
//! so devices that write at the same time still see each other. The body is ciphertext.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::crypto::{Sealed, open_sealed, seal_bytes};
use crate::log::Log;
use crate::model::Event;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Envelope {
    pub id: String,
    pub device_id: String,
    pub lamport: u64,
    pub salt: String,
    pub nonce: String,
    pub ciphertext: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SyncReport {
    pub pushed: usize,
    pub pulled: usize,
    pub cursor: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Hub {
    next: u64,
    items: Vec<(u64, Envelope)>,
}

impl Hub {
    pub fn post(&mut self, items: &[Envelope]) -> u64 {
        for item in items {
            if self
                .items
                .iter()
                .any(|(_, existing)| existing.id == item.id)
            {
                continue;
            }
            self.next += 1;
            self.items.push((self.next, item.clone()));
        }
        self.next
    }

    pub fn get(&self, after: u64) -> (u64, Vec<Envelope>) {
        let items = self
            .items
            .iter()
            .filter(|(seq, _)| *seq > after)
            .map(|(_, item)| item.clone())
            .collect();
        (self.next, items)
    }
}

pub fn sync_against(log: &mut Log, passphrase: &str, hub: &mut Hub) -> Result<SyncReport, String> {
    let pending = log.outbox_events();
    let sealed = seal_events(passphrase, &pending)?;
    let ids: Vec<String> = pending.iter().map(|event| event.id.clone()).collect();
    let _cursor = hub.post(&sealed);
    log.ack_outbox(&ids);
    let (cursor, items) = hub.get(log.sync_cursor);
    let _ = cursor;
    let incoming = open_events(passphrase, &items)?;
    let pulled = log.merge(&incoming);
    log.sync_cursor = hub.get(0).0;
    Ok(SyncReport {
        pushed: ids.len(),
        pulled,
        cursor: log.sync_cursor,
    })
}

const BUNDLE_VERSION: u64 = 1;

pub fn export_bundle(log: &Log, passphrase: &str) -> Result<String, String> {
    let items = seal_events(passphrase, &log.events)?;
    serde_json::to_string_pretty(&json!({ "v": BUNDLE_VERSION, "items": items }))
        .map_err(|err| err.to_string())
}

pub fn import_bundle(log: &mut Log, passphrase: &str, json_text: &str) -> Result<usize, String> {
    let value: Value = serde_json::from_str(json_text).map_err(|err| err.to_string())?;
    match value.get("v").and_then(Value::as_u64) {
        Some(BUNDLE_VERSION) => {}
        Some(other) => return Err(format!("unsupported bundle version {other}")),
        None => return Err("unsupported bundle version".into()),
    }
    let items: Vec<Envelope> =
        serde_json::from_value(value.get("items").cloned().unwrap_or(Value::Null))
            .map_err(|err| err.to_string())?;
    let incoming = open_events(passphrase, &items)?;
    Ok(log.merge(&incoming))
}

pub fn github_raw_url(spec: &str) -> Result<String, String> {
    let mut parts = spec.splitn(3, '/');
    let owner = parts.next().unwrap_or("");
    let repo = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");
    if !segment_ok(owner) || !segment_ok(repo) || !path_ok(path) {
        return Err("use owner/repo/path, for example octocat/skills/SKILL.md".into());
    }
    Ok(format!(
        "https://raw.githubusercontent.com/{owner}/{repo}/HEAD/{path}"
    ))
}

fn segment_ok(part: &str) -> bool {
    !part.is_empty()
        && part
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}

fn path_ok(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
        && path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c))
}

fn seal_events(passphrase: &str, events: &[Event]) -> Result<Vec<Envelope>, String> {
    events
        .iter()
        .map(|event| seal_event(passphrase, event))
        .collect()
}

fn seal_event(passphrase: &str, event: &Event) -> Result<Envelope, String> {
    let plain = serde_json::to_vec(&json!({
        "kind": event.kind,
        "payload": event.payload
    }))
    .map_err(|err| err.to_string())?;
    let sealed = seal_bytes(passphrase, &plain)?;
    Ok(envelope_from(event, sealed))
}

fn envelope_from(event: &Event, sealed: Sealed) -> Envelope {
    Envelope {
        id: event.id.clone(),
        device_id: event.device_id.clone(),
        lamport: event.lamport,
        salt: sealed.salt,
        nonce: sealed.nonce,
        ciphertext: sealed.ciphertext,
    }
}

fn open_events(passphrase: &str, items: &[Envelope]) -> Result<Vec<Event>, String> {
    items
        .iter()
        .map(|item| open_event(passphrase, item))
        .collect()
}

fn open_event(passphrase: &str, item: &Envelope) -> Result<Event, String> {
    let plain = open_sealed(
        passphrase,
        &Sealed {
            salt: item.salt.clone(),
            nonce: item.nonce.clone(),
            ciphertext: item.ciphertext.clone(),
        },
    )?;
    let value: Value = serde_json::from_slice(&plain).map_err(|err| err.to_string())?;
    Ok(Event {
        id: item.id.clone(),
        device_id: item.device_id.clone(),
        lamport: item.lamport,
        kind: value
            .get("kind")
            .and_then(|k| k.as_str())
            .unwrap_or("")
            .to_string(),
        payload: value.get("payload").cloned().unwrap_or(Value::Null),
    })
}

#[cfg(not(target_arch = "wasm32"))]
pub fn sync_http(
    log: &mut Log,
    passphrase: &str,
    bearer: &str,
    base: &str,
) -> Result<SyncReport, String> {
    let base = base.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err("set a sync URL".into());
    }
    let pending = log.outbox_events();
    let sealed = seal_events(passphrase, &pending)?;
    let ids: Vec<String> = pending.iter().map(|event| event.id.clone()).collect();
    if !sealed.is_empty() {
        let url = format!("{base}/v1/events");
        let response = http_json("POST", &url, bearer, Some(json!({ "items": sealed })))?;
        let _ = response;
        log.ack_outbox(&ids);
    }
    let url = format!("{base}/v1/events?after={}", log.sync_cursor);
    let response = http_json("GET", &url, bearer, None)?;
    let cursor = response
        .get("cursor")
        .and_then(|c| c.as_u64())
        .unwrap_or(log.sync_cursor);
    let items: Vec<Envelope> =
        serde_json::from_value(response.get("items").cloned().unwrap_or(json!([])))
            .map_err(|err| err.to_string())?;
    let incoming = open_events(passphrase, &items)?;
    let pulled = log.merge(&incoming);
    log.sync_cursor = cursor;
    Ok(SyncReport {
        pushed: ids.len(),
        pulled,
        cursor,
    })
}

#[cfg(target_arch = "wasm32")]
pub fn sync_http(
    log: &mut Log,
    passphrase: &str,
    bearer: &str,
    base: &str,
) -> Result<SyncReport, String> {
    let _ = (log, passphrase, bearer, base);
    Err("HTTP sync runs in the desktop or Android app. Export a bundle to copy it by hand.".into())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn fetch_text(url: &str) -> Result<String, String> {
    ureq::get(url)
        .timeout(std::time::Duration::from_secs(20))
        .call()
        .map_err(|err| err.to_string())?
        .into_string()
        .map_err(|err| err.to_string())
}

#[cfg(target_arch = "wasm32")]
pub fn fetch_text(url: &str) -> Result<String, String> {
    let _ = url;
    Err("GitHub import runs in the desktop or Android app".into())
}

#[cfg(not(target_arch = "wasm32"))]
fn http_json(method: &str, url: &str, bearer: &str, body: Option<Value>) -> Result<Value, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(30))
        .build();
    let request = match method {
        "POST" => agent.post(url),
        _ => agent.get(url),
    };
    let request = if bearer.is_empty() {
        request
    } else {
        request.set("Authorization", &format!("Bearer {bearer}"))
    };
    let response = if let Some(body) = body {
        request
            .set("Content-Type", "application/json")
            .send_json(body)
            .map_err(|err| err.to_string())?
    } else {
        request.call().map_err(|err| err.to_string())?
    };
    let text = response.into_string().map_err(|err| err.to_string())?;
    serde_json::from_str(&text).map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MESSAGE, Message, to_json};

    #[test]
    fn two_devices_merge_and_the_bundle_hides_plaintext() {
        let mut left = Log::bootstrap("left");
        left.append(
            MESSAGE,
            to_json(&Message {
                id: "m1".into(),
                thread_id: "today".into(),
                role: "user".into(),
                text: "secret plan alpha".into(),
            }),
        );
        let mut right = Log::bootstrap("right");
        right.append(
            MESSAGE,
            to_json(&Message {
                id: "m2".into(),
                thread_id: "today".into(),
                role: "user".into(),
                text: "from the other device".into(),
            }),
        );
        let mut hub = Hub::default();
        sync_against(&mut left, "phrase", &mut hub).unwrap();
        let report = sync_against(&mut right, "phrase", &mut hub).unwrap();
        assert!(report.pulled > 0);
        sync_against(&mut left, "phrase", &mut hub).unwrap();
        let left_world = left.world();
        let right_world = right.world();
        assert!(
            left_world
                .messages
                .iter()
                .any(|m| m.text == "from the other device")
        );
        assert!(
            right_world
                .messages
                .iter()
                .any(|m| m.text == "secret plan alpha")
        );
        let bundle = export_bundle(&left, "phrase").unwrap();
        assert!(!bundle.contains("secret plan alpha"));
        let mut fresh = Log::empty("fresh");
        let added = import_bundle(&mut fresh, "phrase", &bundle).unwrap();
        assert!(added > 0);
        assert!(
            fresh
                .world()
                .messages
                .iter()
                .any(|m| m.text == "secret plan alpha")
        );
        assert!(import_bundle(&mut Log::empty("x"), "wrong", &bundle).is_err());
    }

    #[test]
    fn import_bundle_rejects_unknown_version() {
        let err = import_bundle(&mut Log::empty("x"), "phrase", r#"{"v":2,"items":[]}"#)
            .expect_err("v:2 must fail");
        assert!(err.contains("unsupported bundle version"));

        let err = import_bundle(&mut Log::empty("x"), "phrase", r#"{"items":[]}"#)
            .expect_err("missing v must fail");
        assert!(err.contains("unsupported bundle version"));

        let added = import_bundle(&mut Log::empty("x"), "phrase", r#"{"v":1,"items":[]}"#).unwrap();
        assert_eq!(added, 0);
    }

    #[test]
    fn github_spec_rejects_traversal() {
        assert!(github_raw_url("octocat/skills/notes/SKILL.md").is_ok());
        assert!(github_raw_url("octocat/skills/../../etc/passwd").is_err());
        assert!(github_raw_url("not a spec").is_err());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn http_sync_roundtrip() {
        let hub = std::sync::Arc::new(std::sync::Mutex::new(Hub::default()));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server_hub = std::sync::Arc::clone(&hub);
        std::thread::spawn(move || {
            for _ in 0..4 {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let response = handle_http(&mut stream, &server_hub);
                let _ = std::io::Write::write_all(&mut stream, response.as_bytes());
            }
        });
        let base = format!("http://{addr}");
        let mut log = Log::bootstrap("http");
        log.append(
            MESSAGE,
            to_json(&Message {
                id: "http-1".into(),
                thread_id: "today".into(),
                role: "user".into(),
                text: "via http".into(),
            }),
        );
        let report = sync_http(&mut log, "phrase", "tok", &base).unwrap();
        assert!(report.pushed > 0);
        let mut other = Log::bootstrap("other");
        let pulled = sync_http(&mut other, "phrase", "tok", &base).unwrap();
        assert!(pulled.pulled > 0);
        assert!(other.world().messages.iter().any(|m| m.text == "via http"));
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn handle_http(
        stream: &mut std::net::TcpStream,
        hub: &std::sync::Arc<std::sync::Mutex<Hub>>,
    ) -> String {
        use std::io::Read;
        let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
        let mut raw = Vec::new();
        let mut tmp = [0u8; 8192];
        loop {
            let n = stream.read(&mut tmp).unwrap_or(0);
            if n == 0 {
                break;
            }
            raw.extend_from_slice(&tmp[..n]);
            if raw.windows(4).any(|window| window == b"\r\n\r\n") {
                break;
            }
        }
        let split = raw
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .unwrap_or(raw.len());
        let header = String::from_utf8_lossy(&raw[..split]).into_owned();
        let mut body = raw.get(split + 4..).unwrap_or(&[]).to_vec();
        let mut content_length = 0usize;
        let mut auth_ok = false;
        for line in header.split("\r\n").skip(1) {
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                content_length = value.trim().parse().unwrap_or(0);
            }
            if line.eq_ignore_ascii_case("Authorization: Bearer tok") {
                auth_ok = true;
            }
        }
        if !auth_ok {
            return http_response(401, r#"{"error":"unauthorized"}"#);
        }
        while body.len() < content_length {
            let n = stream.read(&mut tmp).unwrap_or(0);
            if n == 0 {
                break;
            }
            body.extend_from_slice(&tmp[..n]);
        }
        let body = String::from_utf8_lossy(&body[..content_length.min(body.len())]).into_owned();
        let request = header.lines().next().unwrap_or("");
        let mut hub = hub.lock().unwrap();
        let response = if request.starts_with("POST ") {
            let value: Value = serde_json::from_str(&body).unwrap_or(json!({}));
            let items: Vec<Envelope> =
                serde_json::from_value(value.get("items").cloned().unwrap_or(json!([])))
                    .unwrap_or_default();
            let cursor = hub.post(&items);
            json!({ "cursor": cursor }).to_string()
        } else {
            let after = request
                .split("after=")
                .nth(1)
                .and_then(|rest| rest.split_whitespace().next())
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
            let (cursor, items) = hub.get(after);
            json!({ "cursor": cursor, "items": items }).to_string()
        };
        drop(hub);
        http_response(200, &response)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn http_response(status: u16, body: &str) -> String {
        format!(
            "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }
}
