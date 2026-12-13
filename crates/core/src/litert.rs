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
/// 3. If the file starts with the `# runemate-litert-echo` marker, echo the last user message.
/// 4. Auto-discover `tools/litert_runner.py` (string graphs, generative vocab siblings,
///    numeric graphs, or `.prompt.txt`).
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

    if let Some(runner) = configured_runner() {
        return run_external(&runner, path, request, &mut on_text);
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

    if let Some(runner) = discover_python_runner() {
        return run_external(&runner, path, request, &mut on_text);
    }

    Err(format!(
        "LiteRT model is at {path}, but no runner is configured. Set RUNEMATE_LITERT, or keep tools/litert_runner.py next to the checkout and `pip install ai-edge-litert`."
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
fn configured_runner() -> Option<Vec<String>> {
    let value = std::env::var("RUNEMATE_LITERT").ok()?;
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    Some(split_cmdline(value))
}

#[cfg(not(target_arch = "wasm32"))]
fn discover_python_runner() -> Option<Vec<String>> {
    let mut roots = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            roots.push(dir.to_path_buf());
            roots.push(dir.join(".."));
            roots.push(dir.join("../.."));
        }
    }
    if let Ok(manifest) = std::env::var("CARGO_MANIFEST_DIR") {
        let manifest = std::path::PathBuf::from(manifest);
        roots.push(manifest.clone());
        roots.push(manifest.join(".."));
        roots.push(manifest.join("../.."));
    }
    for root in roots {
        let candidate = root.join("tools/litert_runner.py");
        if let Ok(path) = candidate.canonicalize() {
            if path.is_file() {
                let tools = path.parent().unwrap_or(path.as_path());
                let venv_python = if cfg!(windows) {
                    tools.join(".venv/Scripts/python.exe")
                } else {
                    tools.join(".venv/bin/python")
                };
                let python = if venv_python.is_file() {
                    venv_python.display().to_string()
                } else if cfg!(windows) {
                    "python".to_string()
                } else {
                    "python3".to_string()
                };
                return Some(vec![python, path.display().to_string()]);
            }
        }
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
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

#[cfg(not(target_arch = "wasm32"))]
fn run_external(
    runner: &[String],
    model_path: &str,
    request: &ChatRequest,
    on_text: &mut impl FnMut(&str),
) -> Result<Completion, String> {
    let (program, args) = runner
        .split_first()
        .ok_or_else(|| "empty LiteRT runner".to_string())?;
    let body = serde_json::json!({
        "model_path": model_path,
        "model": request.model,
        "messages": request.messages.iter().map(|message| serde_json::json!({
            "role": message.role,
            "content": message.content,
        })).collect::<Vec<_>>(),
    });
    let mut child = std::process::Command::new(program)
        .args(args)
        .arg(model_path)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|err| format!("LiteRT runner failed to start ({program}): {err}"))?;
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

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn python_runner_uses_prompt_sibling() {
        let dir = std::env::temp_dir().join(format!("runemate-litert-py-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let model = dir.join("tiny.tflite");
        std::fs::write(&model, "not-a-real-graph").unwrap();
        std::fs::write(
            dir.join("tiny.tflite.prompt.txt"),
            "on-device: {{prompt}}",
        )
        .unwrap();
        let runner = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/litert_runner.py");
        let runner = runner.canonicalize().expect("tools/litert_runner.py");
        assert!(runner.is_file(), "missing {}", runner.display());
        let request = ChatRequest {
            base_url: "litert://local".into(),
            api_key: String::new(),
            model: "on-device".into(),
            messages: vec![ChatMessage::user("ping")],
            tools: Vec::new(),
            litert_model_path: model.to_string_lossy().into(),
        };
        let cmdline = vec![
            if cfg!(windows) {
                "python".into()
            } else {
                "python3".into()
            },
            runner.display().to_string(),
        ];
        let done = run_external(&cmdline, model.to_str().unwrap(), &request, &mut |_| {}).unwrap();
        assert_eq!(done.text, "on-device: ping");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn python_runner_invokes_real_tflite_on_device() {
        let tools = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools");
        let runner = tools.join("litert_runner.py");
        let model = tools.join("fixtures/mnist.tflite");
        let venv = if cfg!(windows) {
            tools.join(".venv/Scripts/python.exe")
        } else {
            tools.join(".venv/bin/python")
        };
        if !venv.is_file() || !model.is_file() {
            eprintln!("skipping: tools/.venv or fixtures/mnist.tflite missing");
            return;
        }
        let request = ChatRequest {
            base_url: "litert://local".into(),
            api_key: String::new(),
            model: "on-device".into(),
            messages: vec![ChatMessage::user("classify this")],
            tools: Vec::new(),
            litert_model_path: model.display().to_string(),
        };
        let cmdline = vec![venv.display().to_string(), runner.display().to_string()];
        let done = run_external(&cmdline, model.to_str().unwrap(), &request, &mut |_| {}).unwrap();
        assert!(
            done.text.contains("On-device LiteRT"),
            "unexpected {}",
            done.text
        );
        assert!(done.text.contains("mnist.tflite"), "{}", done.text);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn python_runner_tokenizes_generative_fixture() {
        let tools = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools");
        let runner = tools.join("litert_runner.py");
        let model = tools.join("fixtures/tiny_gen.tflite");
        assert!(runner.is_file(), "missing {}", runner.display());
        assert!(model.is_file(), "missing {}", model.display());
        assert!(
            tools.join("fixtures/tiny_gen.tflite.vocab.txt").is_file(),
            "missing vocab sibling"
        );
        let request = ChatRequest {
            base_url: "litert://local".into(),
            api_key: String::new(),
            model: "on-device".into(),
            messages: vec![ChatMessage::user("Hello RuneMate tokens")],
            tools: Vec::new(),
            litert_model_path: model.display().to_string(),
        };
        let cmdline = vec![
            if cfg!(windows) {
                "python".into()
            } else {
                "python3".into()
            },
            runner.display().to_string(),
        ];
        let done = run_external(&cmdline, model.to_str().unwrap(), &request, &mut |_| {}).unwrap();
        assert!(
            done.text.contains("On-device LiteRT tokens"),
            "unexpected {}",
            done.text
        );
        assert!(done.text.contains("decoded="), "{}", done.text);
        assert!(
            done.text.to_lowercase().contains("hello"),
            "missing hello in {}",
            done.text
        );
        assert!(
            done.text.to_lowercase().contains("rune")
                || done.text.to_lowercase().contains("mate")
                || done.text.to_lowercase().contains("tokens"),
            "missing vocab hits in {}",
            done.text
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn python_runner_loads_tokenizer_json_sibling() {
        let dir = std::env::temp_dir().join(format!(
            "runemate-litert-tokjson-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let model = dir.join("gen.tflite");
        std::fs::write(&model, "# runemate-litert-tokens\n").unwrap();
        std::fs::write(
            dir.join("gen.tflite.tokenizer.json"),
            r#"{"unk":"<unk>","pad":"<pad>","vocab":{"<pad>":0,"<unk>":1,"ping":2,"pong":3}}"#,
        )
        .unwrap();
        let runner = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/litert_runner.py")
            .canonicalize()
            .expect("tools/litert_runner.py");
        let request = ChatRequest {
            base_url: "litert://local".into(),
            api_key: String::new(),
            model: "on-device".into(),
            messages: vec![ChatMessage::user("ping")],
            tools: Vec::new(),
            litert_model_path: model.to_string_lossy().into(),
        };
        let cmdline = vec![
            if cfg!(windows) {
                "python".into()
            } else {
                "python3".into()
            },
            runner.display().to_string(),
        ];
        let done = run_external(&cmdline, model.to_str().unwrap(), &request, &mut |_| {}).unwrap();
        assert!(done.text.contains("ids="), "{}", done.text);
        assert!(done.text.contains("decoded=ping"), "{}", done.text);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
