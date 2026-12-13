//! MCP stdio framing (LSP-style Content-Length) plus a short initialize / tools handshake.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct McpTool {
    pub name: String,
    pub description: String,
    pub schema: Value,
}

/// Cap on MCP stdio body size. Tool lists and tool-call text fit; a hostile
/// Content-Length must not allocate the read buffer.
pub const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;

pub fn frame_message(json_text: &str) -> Vec<u8> {
    let body = json_text.as_bytes();
    let mut out = format!("Content-Length: {}\r\n\r\n", body.len()).into_bytes();
    out.extend_from_slice(body);
    out
}

/// Read one LSP-style framed JSON-RPC message from `reader`.
pub fn read_frame(reader: &mut impl std::io::BufRead) -> Result<Value, String> {
    let mut len = None;
    loop {
        let mut line = String::new();
        let n = reader
            .read_line(&mut line)
            .map_err(|err| err.to_string())?;
        if n == 0 {
            return Err("MCP server closed the pipe".into());
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some(value) = trimmed.to_ascii_lowercase().strip_prefix("content-length:") {
            len = Some(
                value
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| "bad content-length".to_string())?,
            );
        }
    }
    let len = len.ok_or("MCP frame is missing Content-Length")?;
    if len > MAX_FRAME_BYTES {
        return Err(format!(
            "MCP Content-Length {len} exceeds limit of {MAX_FRAME_BYTES} bytes"
        ));
    }
    let mut buf = vec![0u8; len];
    reader
        .read_exact(&mut buf)
        .map_err(|err| err.to_string())?;
    serde_json::from_slice(&buf).map_err(|err| err.to_string())
}

pub fn tools_from_message(value: &Value) -> Vec<McpTool> {
    let Some(tools) = value.pointer("/result/tools").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    tools
        .iter()
        .filter_map(|tool| {
            let name = tool.get("name")?.as_str()?.to_string();
            let description = tool
                .get("description")
                .and_then(|d| d.as_str())
                .unwrap_or("")
                .to_string();
            let schema = tool
                .get("inputSchema")
                .cloned()
                .unwrap_or_else(|| json!({"type": "object", "properties": {}}));
            Some(McpTool {
                name,
                description,
                schema,
            })
        })
        .collect()
}

pub fn tool_result_text(value: &Value) -> String {
    let Some(content) = value.pointer("/result/content").and_then(|v| v.as_array()) else {
        return value.to_string();
    };
    let texts: Vec<&str> = content
        .iter()
        .filter_map(|block| block.get("text").and_then(|t| t.as_str()))
        .collect();
    if texts.is_empty() {
        value.to_string()
    } else {
        texts.concat()
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn list_tools(command: &str) -> Result<Vec<McpTool>, String> {
    if command.trim().is_empty() {
        return Err("set an MCP command".into());
    }
    let mut session = Session::spawn(command)?;
    let init = session.request(
        "initialize",
        json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": { "name": "runemate", "version": "0.1.0" }
        }),
    )?;
    if init.get("error").is_some() {
        return Err(init.to_string());
    }
    session.notify("notifications/initialized", json!({}))?;
    let listed = session.request("tools/list", json!({}))?;
    Ok(tools_from_message(&listed))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn call_tool(command: &str, name: &str, arguments: &str) -> Result<String, String> {
    let args: Value = serde_json::from_str(arguments).unwrap_or(json!({}));
    let mut session = Session::spawn(command)?;
    let init = session.request(
        "initialize",
        json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": { "name": "runemate", "version": "0.1.0" }
        }),
    )?;
    if init.get("error").is_some() {
        return Err(init.to_string());
    }
    session.notify("notifications/initialized", json!({}))?;
    let result = session.request("tools/call", json!({ "name": name, "arguments": args }))?;
    if let Some(err) = result.get("error") {
        return Err(err.to_string());
    }
    Ok(tool_result_text(&result))
}

#[cfg(target_arch = "wasm32")]
pub fn list_tools(command: &str) -> Result<Vec<McpTool>, String> {
    let _ = command;
    Err("MCP stdio runs on the desktop app".into())
}

#[cfg(target_arch = "wasm32")]
pub fn call_tool(command: &str, name: &str, arguments: &str) -> Result<String, String> {
    let _ = (command, name, arguments);
    Err("MCP stdio runs on the desktop app".into())
}

#[cfg(not(target_arch = "wasm32"))]
struct Session {
    child: std::sync::Arc<std::sync::Mutex<std::process::Child>>,
    stdin: std::process::ChildStdin,
    stdout: std::io::BufReader<std::process::ChildStdout>,
    next_id: i64,
}

#[cfg(not(target_arch = "wasm32"))]
impl Session {
    fn spawn(command: &str) -> Result<Self, String> {
        let mut child = shell(command)?
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|err| err.to_string())?;
        let stdin = child.stdin.take().ok_or("mcp stdin missing")?;
        let stdout = child.stdout.take().ok_or("mcp stdout missing")?;
        let child = std::sync::Arc::new(std::sync::Mutex::new(child));
        let watch = std::sync::Arc::clone(&child);
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(8));
            if let Ok(mut child) = watch.lock() {
                let _ = child.kill();
            }
        });
        Ok(Self {
            child,
            stdin,
            stdout: std::io::BufReader::new(stdout),
            next_id: 1,
        })
    }

    fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        self.write(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        }))?;
        loop {
            let value = self.read()?;
            if value.get("id").and_then(|v| v.as_i64()) == Some(id) {
                return Ok(value);
            }
        }
    }

    fn notify(&mut self, method: &str, params: Value) -> Result<(), String> {
        self.write(&json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params
        }))
    }

    fn write(&mut self, value: &Value) -> Result<(), String> {
        use std::io::Write;
        let bytes = frame_message(&value.to_string());
        self.stdin
            .write_all(&bytes)
            .map_err(|err| err.to_string())?;
        self.stdin.flush().map_err(|err| err.to_string())
    }

    fn read(&mut self) -> Result<Value, String> {
        read_frame(&mut self.stdout)
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for Session {
    fn drop(&mut self) {
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn shell(command: &str) -> Result<std::process::Command, String> {
    let mut cmd = if cfg!(windows) {
        let mut cmd = std::process::Command::new("cmd");
        cmd.args(["/C", command]);
        cmd
    } else {
        let mut cmd = std::process::Command::new("sh");
        cmd.args(["-c", command]);
        cmd
    };
    cmd.stdin(std::process::Stdio::piped());
    Ok(cmd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_and_reads_tool_names() {
        let framed = frame_message("{\"ok\":true}");
        let text = String::from_utf8(framed).unwrap();
        assert!(text.starts_with("Content-Length: "));
        assert!(text.contains("\r\n\r\n{\"ok\":true}"));
        let message = json!({
            "result": {
                "tools": [{
                    "name": "echo",
                    "description": "Echo",
                    "inputSchema": { "type": "object" }
                }]
            }
        });
        let tools = tools_from_message(&message);
        assert_eq!(tools[0].name, "echo");
        assert_eq!(
            tool_result_text(&json!({"result": {"content": [{"type": "text", "text": "pong"}]}})),
            "pong"
        );
    }

    #[test]
    fn tool_result_text_concatenates_all_text_blocks() {
        let value = json!({
            "result": {
                "content": [
                    {"type": "text", "text": "hello"},
                    {"type": "text", "text": " "},
                    {"type": "text", "text": "world"}
                ]
            }
        });
        assert_eq!(tool_result_text(&value), "hello world");
    }

    #[test]
    fn tool_result_text_skips_non_text_blocks() {
        let value = json!({
            "result": {
                "content": [
                    {"type": "image", "data": "abc", "mimeType": "image/png"},
                    {"type": "text", "text": "only-this"},
                    {"type": "resource", "resource": {"uri": "file://x"}}
                ]
            }
        });
        assert_eq!(tool_result_text(&value), "only-this");
    }

    #[test]
    fn tool_result_text_falls_back_when_no_text() {
        let value = json!({"result": {"content": [{"type": "image", "data": "abc"}]}});
        assert_eq!(tool_result_text(&value), value.to_string());
    }

    #[test]
    fn read_frame_decodes_a_small_message() {
        let framed = frame_message(r#"{"ok":true}"#);
        let mut cursor = std::io::Cursor::new(framed);
        let value = read_frame(&mut cursor).unwrap();
        assert_eq!(value, json!({"ok": true}));
    }

    #[test]
    fn read_frame_rejects_oversized_content_length() {
        let header = format!("Content-Length: {}\r\n\r\n", usize::MAX);
        let mut cursor = std::io::Cursor::new(header.into_bytes());
        let err = read_frame(&mut cursor).unwrap_err();
        assert!(
            err.contains(&MAX_FRAME_BYTES.to_string()),
            "expected limit in error, got {err}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn handshake_with_a_fake_server() {
        let path = std::env::temp_dir().join("runemate-mcp-fake.py");
        std::fs::write(
            &path,
            r#"
import json, sys
def read_msg():
    length = None
    while True:
        line = sys.stdin.buffer.readline()
        if line in (b"",):
            return None
        if line in (b"\r\n", b"\n"):
            break
        text = line.decode().strip()
        if text.lower().startswith("content-length:"):
            length = int(text.split(":", 1)[1].strip())
    if length is None:
        return None
    return json.loads(sys.stdin.buffer.read(length).decode())
def write(obj):
    body = json.dumps(obj).encode()
    sys.stdout.buffer.write(f"Content-Length: {len(body)}\r\n\r\n".encode() + body)
    sys.stdout.buffer.flush()
while True:
    msg = read_msg()
    if not msg:
        break
    method = msg.get("method")
    if method == "initialize":
        write({"jsonrpc":"2.0","id":msg["id"],"result":{"protocolVersion":"2024-11-05","capabilities":{},"serverInfo":{"name":"fake","version":"0"}}})
    elif method == "notifications/initialized":
        continue
    elif method == "tools/list":
        write({"jsonrpc":"2.0","id":msg["id"],"result":{"tools":[{"name":"echo","description":"Echo","inputSchema":{"type":"object"}}]}})
    elif method == "tools/call":
        write({"jsonrpc":"2.0","id":msg["id"],"result":{"content":[{"type":"text","text":"pong"}]}})
    else:
        break
"#,
        )
        .unwrap();
        let command = format!("python3 {}", path.display());
        let tools = list_tools(&command).unwrap();
        assert_eq!(tools[0].name, "echo");
        assert_eq!(call_tool(&command, "echo", "{}").unwrap(), "pong");
    }

    #[cfg(unix)]
    #[test]
    fn call_tool_surfaces_initialize_error() {
        let path = std::env::temp_dir().join("runemate-mcp-init-fail.py");
        std::fs::write(
            &path,
            r#"
import json, sys
called = {"tools_call": 0}
def read_msg():
    length = None
    while True:
        line = sys.stdin.buffer.readline()
        if line in (b"",):
            return None
        if line in (b"\r\n", b"\n"):
            break
        text = line.decode().strip()
        if text.lower().startswith("content-length:"):
            length = int(text.split(":", 1)[1].strip())
    if length is None:
        return None
    return json.loads(sys.stdin.buffer.read(length).decode())
def write(obj):
    body = json.dumps(obj).encode()
    sys.stdout.buffer.write(f"Content-Length: {len(body)}\r\n\r\n".encode() + body)
    sys.stdout.buffer.flush()
while True:
    msg = read_msg()
    if not msg:
        break
    method = msg.get("method")
    if method == "initialize":
        write({"jsonrpc":"2.0","id":msg["id"],"error":{"code":-32000,"message":"nope"}})
    elif method == "notifications/initialized":
        continue
    elif method == "tools/call":
        called["tools_call"] += 1
        write({"jsonrpc":"2.0","id":msg["id"],"result":{"content":[{"type":"text","text":"should-not-run"}]}})
    else:
        break
"#,
        )
        .unwrap();
        let command = format!("python3 {}", path.display());
        let err = call_tool(&command, "echo", "{}").unwrap_err();
        assert!(
            err.contains("nope"),
            "expected initialize error message, got {err}"
        );
        assert!(
            !err.contains("should-not-run"),
            "tools/call must not run after initialize error"
        );
    }
}
