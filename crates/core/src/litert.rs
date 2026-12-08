//! On-device LiteRT path. Weights stay on disk; nothing here enters the event log.

use crate::provider::{ChatMessage, ChatRequest, Completion};

pub fn is_litert_base(base: &str) -> bool {
    let base = base.trim();
    base.eq_ignore_ascii_case("litert") || base.starts_with("litert://")
}

/// Complete a chat turn with an on-device LiteRT model.
///
/// Order:
/// 1. Require a model path that exists on disk.
/// 2. If `RUNEMATE_LITERT` names a runner, pipe a JSON request on stdin and read JSON text out.
/// 3. If the file starts with the `# runemate-litert-echo` marker, echo the last user message (tests / smoke).
/// 4. Otherwise explain how to point `RUNEMATE_LITERT` at a LiteRT runner binary.
#[cfg(not(target_arch = "wasm32"))]
pub fn complete(
    request: &ChatRequest,
    model_path: &str,
    mut on_text: impl FnMut(&str),
) -> Result<Completion, String> {
    let path = model_path.trim();
    if path.is_empty() {
        return Err("set a LiteRT model path under Settings".into());
    }
    let meta = std::fs::metadata(path).map_err(|_| {
        format!("LiteRT model not found at {path}. Put the .tflite (or runner fixture) on disk.")
    })?;
    if !meta.is_file() {
        return Err(format!("LiteRT model path is not a file: {path}"));
    }

    if let Ok(runner) = std::env::var("RUNEMATE_LITERT") {
        let runner = runner.trim();
        if !runner.is_empty() {
            return run_external(runner, path, request, &mut on_text);
        }
    }

    let head = std::fs::read_to_string(path)
        .unwrap_or_default()
        .chars()
        .take(80)
        .collect::<String>();
    if head.trim_start().starts_with("# runemate-litert-echo") {
        let text = last_user_text(&request.messages);
        on_text(&text);
        return Ok(Completion {
            text,
            tool_calls: Vec::new(),
        });
    }

    Err(format!(
        "LiteRT model is at {path}, but no runner is configured. Set RUNEMATE_LITERT to a binary that reads the model path and a JSON chat body on stdin, then prints {{\"text\":\"...\"}}."
    ))
}

#[cfg(target_arch = "wasm32")]
pub fn complete(
    request: &ChatRequest,
    model_path: &str,
    _on_text: impl FnMut(&str),
) -> Result<Completion, String> {
    let _ = (request, model_path);
    Err("LiteRT runs in the desktop or Android app".into())
}

fn last_user_text(messages: &[ChatMessage]) -> String {
    messages
        .iter()
        .rev()
        .find(|message| message.role == "user")
        .map(|message| message.content.clone())
        .unwrap_or_else(|| "ok".into())
}

#[cfg(not(target_arch = "wasm32"))]
fn run_external(
    runner: &str,
    model_path: &str,
    request: &ChatRequest,
    on_text: &mut impl FnMut(&str),
) -> Result<Completion, String> {
    let body = serde_json::json!({
        "model_path": model_path,
        "model": request.model,
        "messages": request.messages.iter().map(|message| serde_json::json!({
            "role": message.role,
            "content": message.content,
        })).collect::<Vec<_>>(),
    });
    let mut child = std::process::Command::new(runner)
        .arg(model_path)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|err| format!("LiteRT runner failed to start ({runner}): {err}"))?;
    {
        use std::io::Write;
        let stdin = child.stdin.as_mut().ok_or("LiteRT runner stdin missing")?;
        stdin
            .write_all(body.to_string().as_bytes())
            .map_err(|err| err.to_string())?;
    }
    let output = child
        .wait_with_output()
        .map_err(|err| format!("LiteRT runner failed: {err}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "LiteRT runner exited {}: {}",
            output.status,
            err.trim()
        ));
    }
    let raw = String::from_utf8_lossy(&output.stdout);
    let value: serde_json::Value =
        serde_json::from_str(raw.trim()).map_err(|err| format!("LiteRT runner JSON: {err}"))?;
    let text = value
        .get("text")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if text.is_empty() {
        return Err("LiteRT runner returned empty text".into());
    }
    on_text(&text);
    Ok(Completion {
        text,
        tool_calls: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_litert_base() {
        assert!(is_litert_base("litert://local"));
        assert!(is_litert_base("litert"));
        assert!(!is_litert_base("http://127.0.0.1:11434/v1"));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn echo_fixture_completes_on_device() {
        let dir = std::env::temp_dir().join(format!("runemate-litert-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("echo.tflite");
        std::fs::write(&path, "# runemate-litert-echo\n").unwrap();
        let request = ChatRequest {
            base_url: "litert://local".into(),
            api_key: String::new(),
            model: "on-device".into(),
            messages: vec![ChatMessage::user("hello device")],
            tools: Vec::new(),
            litert_model_path: path.to_string_lossy().into(),
        };
        let done = complete(&request, path.to_str().unwrap(), |_| {}).unwrap();
        assert_eq!(done.text, "hello device");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
