//! Ciphertext sync host for Tailscale / MyFritz / any TCP path.
//!
//! Speaks `GET /v1/events?after=<cursor>` and `POST /v1/events` with
//! `Authorization: Bearer <secret>`. Stores envelopes only; never plaintext.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use runemate_core::{Envelope, Hub};
use serde_json::{Value, json};

fn main() {
    let bind = std::env::var("RUNEMATE_SYNC_BIND").unwrap_or_else(|_| "127.0.0.1:8787".into());
    let bearer = std::env::var("RUNEMATE_SYNC_BEARER").unwrap_or_default();
    let hub = Arc::new(Mutex::new(Hub::default()));
    let listener = TcpListener::bind(&bind).expect("bind sync-host");
    eprintln!("runemate-sync-host listening on http://{bind}");
    eprintln!("Point RuneMate sync URL at that host (Tailscale or MyFritz is fine).");
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let hub = Arc::clone(&hub);
                let bearer = bearer.clone();
                std::thread::spawn(move || {
                    if let Err(error) = handle(stream, &hub, &bearer) {
                        eprintln!("request error: {error}");
                    }
                });
            }
            Err(error) => eprintln!("accept error: {error}"),
        }
    }
}

fn handle(mut stream: TcpStream, hub: &Mutex<Hub>, bearer: &str) -> Result<(), String> {
    let mut buf = [0u8; 64_000];
    let n = stream.read(&mut buf).map_err(|err| err.to_string())?;
    let raw = String::from_utf8_lossy(&buf[..n]);
    let (method, path, headers, body) = parse_http(&raw)?;
    if !bearer.is_empty() {
        let got = headers
            .get("authorization")
            .map(String::as_str)
            .unwrap_or("");
        let expected = format!("Bearer {bearer}");
        if got != expected {
            return respond(&mut stream, 401, json!({"error":"unauthorized"}));
        }
    }
    if method == "POST" && path.starts_with("/v1/events") {
        let value: Value = serde_json::from_str(body).map_err(|err| err.to_string())?;
        let items: Vec<Envelope> =
            serde_json::from_value(value.get("items").cloned().unwrap_or(json!([])))
                .map_err(|err| err.to_string())?;
        let cursor = hub.lock().map_err(|_| "hub lock")?.post(&items);
        return respond(&mut stream, 200, json!({ "cursor": cursor }));
    }
    if method == "GET" && path.starts_with("/v1/events") {
        let after = path
            .split('?')
            .nth(1)
            .unwrap_or("")
            .split('&')
            .find_map(|part| part.strip_prefix("after="))
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0);
        let (cursor, items) = hub.lock().map_err(|_| "hub lock")?.get(after);
        return respond(&mut stream, 200, json!({ "cursor": cursor, "items": items }));
    }
    respond(&mut stream, 404, json!({"error":"not found"}))
}

fn parse_http(raw: &str) -> Result<(String, String, HashMap<String, String>, &str), String> {
    let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((raw, ""));
    let mut lines = head.lines();
    let request = lines.next().ok_or("empty request")?;
    let mut parts = request.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_string();
    let path = parts.next().unwrap_or("/").to_string();
    let mut headers = HashMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    Ok((method, path, headers, body))
}

fn respond(stream: &mut TcpStream, status: u16, body: Value) -> Result<(), String> {
    let text = body.to_string();
    let reason = match status {
        200 => "OK",
        401 => "Unauthorized",
        _ => "Error",
    };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    );
    stream
        .write_all(response.as_bytes())
        .map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use runemate_core::{Log, export_bundle, sync_against};
    use std::io::Write;
    use std::net::TcpStream;
    use std::time::Duration;

    #[test]
    fn round_trips_one_sealed_event_over_http() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let hub = Arc::new(Mutex::new(Hub::default()));
        let serve_hub = Arc::clone(&hub);
        std::thread::spawn(move || {
            if let Ok((stream, _)) = listener.accept() {
                let _ = handle(stream, &serve_hub, "");
            }
        });
        std::thread::sleep(Duration::from_millis(50));

        let mut log = Log::bootstrap("device-a");
        let passphrase = "test-pass";
        let mut local = Hub::default();
        let _ = sync_against(&mut log, passphrase, &mut local).unwrap();
        let pending = log.outbox_events();
        // Seal through export shape then post items.
        let bundle = export_bundle(&log, passphrase).unwrap();
        let value: Value = serde_json::from_str(&bundle).unwrap();
        let body = json!({ "items": value.get("items").cloned().unwrap_or(json!([])) });
        let mut stream = TcpStream::connect(addr).unwrap();
        let payload = body.to_string();
        let req = format!(
            "POST /v1/events HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n{payload}",
            payload.len()
        );
        stream.write_all(req.as_bytes()).unwrap();
        let mut buf = [0u8; 4096];
        let n = stream.read(&mut buf).unwrap();
        let raw = String::from_utf8_lossy(&buf[..n]);
        assert!(raw.contains("200"), "{raw}");
        let _ = pending;
        let (cursor, items) = hub.lock().unwrap().get(0);
        assert!(cursor >= 1);
        assert!(!items.is_empty());
    }
}
