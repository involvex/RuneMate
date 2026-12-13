//! OpenAI-compatible chat completions, SSE parsing, and a bounded tool loop.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::mcp::McpTool;

/// Cap on concurrent SSE tool-call slots. Untrusted model output can request an
/// arbitrary `index`; without this bound, `Vec::resize` could allocate huge memory.
const MAX_SSE_TOOL_CALLS: usize = 32;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
    #[serde(default)]
    pub tool_call_id: String,
    #[serde(default)]
    pub tool_calls: Vec<ToolCall>,
}

impl ChatMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self::plain("system", content)
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self::plain("user", content)
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self::plain("assistant", content)
    }

    fn plain(role: &str, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: content.into(),
            tool_call_id: String::new(),
            tool_calls: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChatRequest {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub messages: Vec<ChatMessage>,
    pub tools: Vec<McpTool>,
    /// Used when `base_url` is a LiteRT marker. Never logged as an event.
    pub litert_model_path: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Completion {
    pub text: String,
    pub tool_calls: Vec<ToolCall>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TurnTrace {
    pub title: String,
    pub detail: String,
    pub level: String,
}

/// Accept either a non-streaming JSON body or an SSE stream.
pub fn complete_from_body(body: &str) -> Result<Completion, String> {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return Err("empty model response".into());
    }
    if trimmed.starts_with('{') {
        let value: Value = serde_json::from_str(trimmed).map_err(|err| err.to_string())?;
        return completion_from_json(&value);
    }
    Ok(completion_from_sse(trimmed))
}

pub fn completion_from_json(value: &Value) -> Result<Completion, String> {
    if let Some(message) = value.get("error").and_then(|err| err.get("message")) {
        return Err(message.as_str().unwrap_or("model error").to_string());
    }
    let message = value
        .pointer("/choices/0/message")
        .or_else(|| value.pointer("/choices/0/delta"))
        .ok_or("model response has no choices")?;
    Ok(completion_from_message(message))
}

fn completion_from_message(message: &Value) -> Completion {
    let text = message
        .get("content")
        .and_then(|c| c.as_str())
        .unwrap_or("")
        .to_string();
    let tool_calls = message
        .get("tool_calls")
        .and_then(|v| v.as_array())
        .map(|calls| calls.iter().filter_map(tool_call_from_json).collect())
        .unwrap_or_default();
    Completion { text, tool_calls }
}

fn tool_call_from_json(value: &Value) -> Option<ToolCall> {
    let function = value.get("function")?;
    Some(ToolCall {
        id: value
            .get("id")
            .and_then(|id| id.as_str())
            .unwrap_or("call")
            .to_string(),
        name: function.get("name")?.as_str()?.to_string(),
        arguments: function
            .get("arguments")
            .and_then(|args| args.as_str())
            .unwrap_or("{}")
            .to_string(),
    })
}

pub fn completion_from_sse(body: &str) -> Completion {
    let mut text = String::new();
    let mut calls: Vec<ToolCall> = Vec::new();
    for line in body.lines() {
        let Some(data) = line.trim().strip_prefix("data:") else {
            continue;
        };
        let data = data.trim();
        if data.is_empty() || data == "[DONE]" {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(data) else {
            continue;
        };
        if let Some(message) = value.get("error") {
            if text.is_empty() {
                text = message
                    .get("message")
                    .and_then(|m| m.as_str())
                    .unwrap_or("model error")
                    .to_string();
            }
            continue;
        }
        let Some(delta) = value.pointer("/choices/0/delta") else {
            continue;
        };
        if let Some(piece) = delta.get("content").and_then(|c| c.as_str()) {
            text.push_str(piece);
        }
        if let Some(deltas) = delta.get("tool_calls").and_then(|v| v.as_array()) {
            for delta in deltas {
                let raw = delta.get("index").and_then(|i| i.as_u64()).unwrap_or(0);
                let Ok(index) = usize::try_from(raw) else {
                    continue;
                };
                if index >= MAX_SSE_TOOL_CALLS {
                    continue;
                }
                if calls.len() <= index {
                    calls.resize(
                        index + 1,
                        ToolCall {
                            id: String::new(),
                            name: String::new(),
                            arguments: String::new(),
                        },
                    );
                }
                let slot = &mut calls[index];
                if let Some(id) = delta.get("id").and_then(|id| id.as_str()) {
                    if !id.is_empty() {
                        slot.id = id.to_string();
                    }
                }
                if let Some(name) = delta.pointer("/function/name").and_then(|n| n.as_str()) {
                    slot.name.push_str(name);
                }
                if let Some(args) = delta
                    .pointer("/function/arguments")
                    .and_then(|n| n.as_str())
                {
                    slot.arguments.push_str(args);
                }
            }
        }
    }
    calls.retain(|call| !call.name.is_empty());
    for (index, call) in calls.iter_mut().enumerate() {
        if call.id.is_empty() {
            call.id = format!("call-{index}");
        }
        if call.arguments.is_empty() {
            call.arguments = "{}".into();
        }
    }
    Completion {
        text,
        tool_calls: calls,
    }
}

/// At most four model calls. Tool results are fed back until the model stops calling tools.
pub fn run_turn(
    mut messages: Vec<ChatMessage>,
    tools: &[McpTool],
    mut complete: impl FnMut(&[ChatMessage], &[McpTool]) -> Result<Completion, String>,
    mut call_tool: impl FnMut(&str, &str) -> Result<String, String>,
) -> Result<(String, Vec<TurnTrace>), String> {
    let mut traces = Vec::new();
    let mut last = String::new();
    for round in 1..=4 {
        let completion = complete(&messages, tools)?;
        traces.push(TurnTrace {
            title: format!("model round {round}"),
            detail: if completion.text.is_empty() {
                format!("{} tool call(s)", completion.tool_calls.len())
            } else {
                completion.text.clone()
            },
            level: "info".into(),
        });
        last = completion.text.clone();
        if completion.tool_calls.is_empty() {
            return Ok((last, traces));
        }
        messages.push(ChatMessage {
            role: "assistant".into(),
            content: completion.text,
            tool_call_id: String::new(),
            tool_calls: completion.tool_calls.clone(),
        });
        for call in completion.tool_calls {
            let result = call_tool(&call.name, &call.arguments);
            let (detail, level) = match &result {
                Ok(text) => (text.clone(), "info"),
                Err(err) => (err.clone(), "error"),
            };
            traces.push(TurnTrace {
                title: format!("tool {}", call.name),
                detail: detail.clone(),
                level: level.into(),
            });
            messages.push(ChatMessage {
                role: "tool".into(),
                content: detail,
                tool_call_id: call.id,
                tool_calls: Vec::new(),
            });
        }
    }
    traces.push(TurnTrace {
        title: "tool loop stopped".into(),
        detail: "stopped after 4 model rounds".into(),
        level: "error".into(),
    });
    Ok((last, traces))
}

pub fn messages_json(messages: &[ChatMessage], tools: &[McpTool]) -> Value {
    let messages: Vec<Value> = messages.iter().map(message_json).collect();
    let mut body = json!({ "messages": messages });
    if !tools.is_empty() {
        body["tools"] = json!(
            tools
                .iter()
                .map(|tool| json!({
                    "type": "function",
                    "function": {
                        "name": tool.name,
                        "description": tool.description,
                        "parameters": tool.schema,
                    }
                }))
                .collect::<Vec<_>>()
        );
    }
    body
}

fn message_json(message: &ChatMessage) -> Value {
    let mut value = json!({ "role": message.role });
    if message.content.is_empty() && !message.tool_calls.is_empty() {
        value["content"] = Value::Null;
    } else {
        value["content"] = json!(message.content);
    }
    if !message.tool_call_id.is_empty() {
        value["tool_call_id"] = json!(message.tool_call_id);
    }
    if !message.tool_calls.is_empty() {
        value["tool_calls"] = json!(
            message
                .tool_calls
                .iter()
                .map(|call| json!({
                    "id": call.id,
                    "type": "function",
                    "function": { "name": call.name, "arguments": call.arguments }
                }))
                .collect::<Vec<_>>()
        );
    }
    value
}

/// POST `{base}/chat/completions` and parse the body. Streaming SSE is read to completion.
#[cfg(not(target_arch = "wasm32"))]
pub fn post_chat(request: &ChatRequest) -> Result<Completion, String> {
    post_chat_with(request, |_| {})
}

/// Like [`post_chat`], calling `on_text` with the text assembled so far as SSE arrives.
/// Routes `litert://` bases through the on-device LiteRT path.
#[cfg(not(target_arch = "wasm32"))]
pub fn post_chat_with(
    request: &ChatRequest,
    mut on_text: impl FnMut(&str),
) -> Result<Completion, String> {
    let base = request.base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err("set a provider base URL".into());
    }
    if request.model.is_empty() {
        return Err("set a model name".into());
    }
    if crate::litert::is_litert_base(base) {
        let model_path = if request.litert_model_path.trim().is_empty() {
            std::env::var("RUNEMATE_LITERT_MODEL").unwrap_or_default()
        } else {
            request.litert_model_path.clone()
        };
        return crate::litert::complete(request, &model_path, on_text);
    }
    let url = format!("{base}/chat/completions");
    let mut body = messages_json(&request.messages, &request.tools);
    body["model"] = json!(request.model);
    body["stream"] = json!(true);
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(120))
        .build();
    let mut call = agent.post(&url).set("Content-Type", "application/json");
    if !request.api_key.is_empty() {
        call = call.set("Authorization", &format!("Bearer {}", request.api_key));
    }
    let response = call.send_json(body).map_err(|err| err.to_string())?;
    let mut reader = std::io::BufReader::new(response.into_reader());
    let mut raw = String::new();
    let mut line = String::new();
    loop {
        line.clear();
        let read =
            std::io::BufRead::read_line(&mut reader, &mut line).map_err(|err| err.to_string())?;
        if read == 0 {
            break;
        }
        raw.push_str(&line);
        let partial = completion_from_sse(&raw);
        if !partial.text.is_empty() {
            on_text(&partial.text);
        }
    }
    complete_from_body(&raw)
}

#[cfg(target_arch = "wasm32")]
pub fn post_chat(request: &ChatRequest) -> Result<Completion, String> {
    let _ = request;
    Err("model calls run in the desktop or Android app".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sse_text_and_split_tool_calls() {
        let body = "\
data: {\"choices\":[{\"delta\":{\"content\":\"Hi\"}}]}\n\n\
data: {\"choices\":[{\"delta\":{\"content\":\" there\"}}]}\n\n\
data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",\"function\":{\"name\":\"echo\",\"arguments\":\"\"}}]}}]}\n\n\
data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"{\\\"q\\\":1}\"}}]}}]}\n\n\
data: [DONE]\n";
        let done = completion_from_sse(body);
        assert_eq!(done.text, "Hi there");
        assert_eq!(done.tool_calls.len(), 1);
        assert_eq!(done.tool_calls[0].name, "echo");
        assert_eq!(done.tool_calls[0].arguments, "{\"q\":1}");
    }

    #[test]
    fn ignores_oversized_sse_tool_call_index() {
        let body = "\
data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":4000000000,\"id\":\"evil\",\"function\":{\"name\":\"bomb\",\"arguments\":\"{}\"}}]}}]}\n\n\
data: [DONE]\n";
        let done = completion_from_sse(body);
        assert!(done.tool_calls.is_empty());
    }

    #[test]
    fn respects_sse_tool_call_index_cap_boundary() {
        let body = "\
data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":31,\"id\":\"c31\",\"function\":{\"name\":\"keep\",\"arguments\":\"{}\"}}]}}]}\n\n\
data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":32,\"id\":\"c32\",\"function\":{\"name\":\"drop\",\"arguments\":\"{}\"}}]}}]}\n\n\
data: [DONE]\n";
        let done = completion_from_sse(body);
        assert_eq!(done.tool_calls.len(), 1);
        assert_eq!(done.tool_calls[0].name, "keep");
        assert_eq!(done.tool_calls[0].id, "c31");
    }

    #[test]
    fn parses_json_completion() {
        let body = r#"{"choices":[{"message":{"role":"assistant","content":"ok"}}]}"#;
        let done = complete_from_body(body).unwrap();
        assert_eq!(done.text, "ok");
    }

    #[test]
    fn tool_loop_stops_at_four_rounds() {
        let mut calls = 0;
        let (text, traces) = run_turn(
            vec![ChatMessage::user("go")],
            &[McpTool {
                name: "echo".into(),
                description: "Echo".into(),
                schema: json!({"type": "object"}),
            }],
            |_, _| {
                calls += 1;
                Ok(Completion {
                    text: format!("round {calls}"),
                    tool_calls: vec![ToolCall {
                        id: format!("c{calls}"),
                        name: "echo".into(),
                        arguments: "{}".into(),
                    }],
                })
            },
            |name, _| Ok(format!("ran {name}")),
        )
        .unwrap();
        assert_eq!(calls, 4);
        assert_eq!(text, "round 4");
        assert!(
            traces
                .iter()
                .any(|trace| trace.title == "tool loop stopped")
        );
    }

    #[test]
    fn tool_loop_returns_when_the_model_stops() {
        let (text, traces) = run_turn(
            vec![ChatMessage::user("hi")],
            &[],
            |messages, _| {
                if messages.len() == 1 {
                    Ok(Completion {
                        text: String::new(),
                        tool_calls: vec![ToolCall {
                            id: "c".into(),
                            name: "echo".into(),
                            arguments: "{}".into(),
                        }],
                    })
                } else {
                    Ok(Completion {
                        text: "done".into(),
                        tool_calls: Vec::new(),
                    })
                }
            },
            |_, _| Ok("pong".into()),
        )
        .unwrap();
        assert_eq!(text, "done");
        assert!(traces.iter().any(|trace| trace.title == "tool echo"));
    }
}
