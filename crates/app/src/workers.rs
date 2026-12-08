//! Background work for native hosts. The view only enqueues jobs.

use std::sync::{Mutex, OnceLock};

use crate::State;

#[cfg(not(target_arch = "wasm32"))]
use rune::AppHandle;
#[cfg(not(target_arch = "wasm32"))]
use runemate_core::{
    ChatRequest, call_tool, diff_file, fetch_text, git_status, list_tools, poll_once,
    post_chat_with, run_command, run_turn, send_message, sync_http,
};

#[cfg(not(target_arch = "wasm32"))]
use crate::actions;

static JOBS: OnceLock<std::sync::mpsc::Sender<Job>> = OnceLock::new();

#[derive(Clone)]
struct Snap {
    token: String,
    offset: i64,
    base: String,
    model: String,
    api_key: String,
    agent_ready: bool,
}

static SNAP: Mutex<Snap> = Mutex::new(Snap {
    token: String::new(),
    offset: 0,
    base: String::new(),
    model: String::new(),
    api_key: String::new(),
    agent_ready: false,
});

pub enum Job {
    Chat {
        request: runemate_core::ChatRequest,
        thread_id: String,
        summary: bool,
        mcp_command: String,
    },
    ImportSkill {
        url: String,
        spec: String,
    },
    Git {
        path: String,
    },
    Command {
        line: String,
    },
    McpList {
        command: String,
    },
    McpCall {
        command: String,
        name: String,
        arguments: String,
    },
    Sync {
        log: runemate_core::Log,
        passphrase: String,
        bearer: String,
        url: String,
    },
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    TelegramPoll,
}

pub fn publish(state: &State) {
    let snap = Snap {
        token: state.secrets.telegram_token.clone(),
        offset: state.log.telegram_offset,
        base: state.world.settings.provider_base.clone(),
        model: state.world.settings.provider_model.clone(),
        api_key: state.secrets.api_key.clone(),
        agent_ready: !state.world.settings.active_agent_id.is_empty(),
    };
    if let Ok(mut slot) = SNAP.lock() {
        *slot = snap;
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn enqueue(job: Job) -> bool {
    JOBS.get().is_some_and(|tx| tx.send(job).is_ok())
}

#[cfg(target_arch = "wasm32")]
pub fn enqueue(_job: Job) -> bool {
    false
}

#[cfg(not(target_arch = "wasm32"))]
pub fn spawn(handle: AppHandle<State>) {
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = JOBS.set(tx);
    std::thread::spawn(move || {
        loop {
            match rx.recv_timeout(std::time::Duration::from_secs(4)) {
                Ok(job) => run_job(&handle, job),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    run_job(&handle, Job::TelegramPoll)
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn run_job(handle: &AppHandle<State>, job: Job) {
    match job {
        Job::Chat {
            request,
            thread_id,
            summary,
            mcp_command,
        } => run_chat(handle, request, thread_id, summary, mcp_command),
        Job::ImportSkill { url, spec } => {
            let body = fetch_text(&url);
            handle.update(move |state, _| actions::finish_import(state, spec, body));
        }
        Job::Git { path } => {
            let repo = std::path::PathBuf::from(&path);
            let status = git_status(&repo);
            let file = status
                .as_ref()
                .ok()
                .and_then(|status| status.files.first().map(|file| file.path.clone()))
                .unwrap_or_default();
            let diff = if file.is_empty() {
                Ok(String::new())
            } else {
                diff_file(&repo, &file)
            };
            handle.update(move |state, _| actions::finish_git(state, status, diff));
        }
        Job::Command { line } => {
            let output = run_command(&line);
            handle.update(move |state, _| actions::finish_command(state, output));
        }
        Job::McpList { command } => {
            let tools = list_tools(&command);
            handle.update(move |state, _| actions::finish_mcp_list(state, tools));
        }
        Job::McpCall {
            command,
            name,
            arguments,
        } => {
            let result = call_tool(&command, &name, &arguments);
            handle.update(move |state, _| actions::finish_mcp_call(state, name, result));
        }
        Job::Sync {
            mut log,
            passphrase,
            bearer,
            url,
        } => {
            let result = sync_http(&mut log, &passphrase, &bearer, &url).map(|_| log);
            handle.update(move |state, _| actions::finish_sync(state, result));
        }
        Job::TelegramPoll => poll_telegram(handle),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn run_chat(
    handle: &AppHandle<State>,
    request: ChatRequest,
    thread_id: String,
    summary: bool,
    mcp_command: String,
) {
    let stream = handle.clone();
    let command = mcp_command.clone();
    let outcome = run_turn(
        request.messages.clone(),
        &request.tools.clone(),
        {
            let request = request.clone();
            let stream = stream.clone();
            move |messages, tools| {
                let mut partial = request.clone();
                partial.messages = messages.to_vec();
                partial.tools = tools.to_vec();
                let stream = stream.clone();
                post_chat_with(&partial, move |text| {
                    let text = text.to_string();
                    stream.update(move |state, _| actions::accept_stream(state, text));
                })
            }
        },
        move |name, arguments| {
            if command.trim().is_empty() {
                Err("no MCP command configured".into())
            } else {
                call_tool(&command, name, arguments)
            }
        },
    );
    handle.update(move |state, _| match outcome {
        Ok((text, traces)) => actions::finish_chat(state, thread_id, text, traces, summary, None),
        Err(error) => actions::finish_chat(
            state,
            thread_id,
            String::new(),
            Vec::new(),
            summary,
            Some(error),
        ),
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn poll_telegram(handle: &AppHandle<State>) {
    let snap = SNAP.lock().ok().map(|snap| snap.clone()).unwrap_or(Snap {
        token: String::new(),
        offset: 0,
        base: String::new(),
        model: String::new(),
        api_key: String::new(),
        agent_ready: false,
    });
    if snap.token.is_empty() || !snap.agent_ready || snap.base.is_empty() || snap.model.is_empty() {
        return;
    }
    let batch = match poll_once(&snap.token, snap.offset) {
        Ok(batch) => batch,
        Err(error) => {
            handle.update(move |state, _| state.error = error);
            return;
        }
    };
    let mut offset = batch.next_offset;
    for update in batch.updates {
        let update_id = update.update_id;
        let chat_id = update.chat_id;
        let inbound = update.text;
        let request = ChatRequest {
            base_url: snap.base.clone(),
            api_key: snap.api_key.clone(),
            model: snap.model.clone(),
            messages: vec![
                runemate_core::ChatMessage::system(
                    "You are Mate. Reply briefly to this Telegram message.",
                ),
                runemate_core::ChatMessage::user(inbound.clone()),
            ],
            tools: Vec::new(),
        };
        match post_chat_with(&request, |_| {}) {
            Ok(done) => {
                let text = done.text;
                if let Err(error) = send_message(&snap.token, chat_id, &text) {
                    handle.update(move |state, _| state.error = error);
                } else {
                    let next = offset.max(update_id + 1);
                    offset = next;
                    handle.update(move |state, _| {
                        actions::record_telegram(state, chat_id, inbound, text, next);
                    });
                }
            }
            Err(error) => {
                handle.update(move |state, _| state.error = error);
            }
        }
    }
}
