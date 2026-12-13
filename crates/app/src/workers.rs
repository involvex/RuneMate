//! Background work for native hosts. The view only enqueues jobs.

use crate::State;

use runemate_core::BackupTarget;

#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Mutex, OnceLock};

#[cfg(not(target_arch = "wasm32"))]
use rune::AppHandle;
#[cfg(not(target_arch = "wasm32"))]
use runemate_core::{
    ChatRequest, call_tool, diff_file, fetch_text, git_status, list_tools, poll_inbox, poll_once,
    resolve_diff_file,
    poll_output, post_chat_with, pull_bundle, push_bundle, run_turn, send_message, send_whatsapp,
    start_session, stop_session, sync_http, write_line,
};

#[cfg(not(target_arch = "wasm32"))]
use crate::actions;

#[cfg(not(target_arch = "wasm32"))]
static JOBS: OnceLock<std::sync::mpsc::Sender<Job>> = OnceLock::new();

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone)]
struct Snap {
    token: String,
    offset: i64,
    base: String,
    model: String,
    api_key: String,
    litert_model_path: String,
    agent_ready: bool,
    whatsapp: bool,
    mcp_command: String,
    mcp_tools: Vec<runemate_core::McpTool>,
    mcp_require_approval: bool,
}

#[cfg(not(target_arch = "wasm32"))]
static SNAP: Mutex<Snap> = Mutex::new(Snap {
    token: String::new(),
    offset: 0,
    base: String::new(),
    model: String::new(),
    api_key: String::new(),
    litert_model_path: String::new(),
    agent_ready: false,
    whatsapp: false,
    mcp_command: String::new(),
    mcp_tools: Vec::new(),
    mcp_require_approval: true,
});

/// Oneslot filled by the chat worker while it waits for Approve / Deny.
#[cfg(not(target_arch = "wasm32"))]
static MCP_APPROVAL: Mutex<Option<std::sync::mpsc::Sender<bool>>> = Mutex::new(None);

/// Built on every target so a failed enqueue can show the desktop-only error.
/// Only the native `run_job` reads the fields; wasm drops the job in `enqueue`.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub enum Job {
    Chat {
        request: runemate_core::ChatRequest,
        thread_id: String,
        summary: bool,
        mcp_command: String,
        require_approval: bool,
    },
    ImportSkill {
        url: String,
        spec: String,
    },
    Git {
        path: String,
        /// When set, prefer this path for the diff; otherwise the first status file.
        file: Option<String>,
    },
    Command {
        line: String,
    },
    TerminalStop,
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
    BackupPush {
        target: BackupTarget,
        text: String,
    },
    BackupPull {
        target: BackupTarget,
    },
    TelegramPoll,
    WhatsAppPoll,
}

pub fn publish(state: &State) {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = state;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let agent = state
            .world
            .agents
            .iter()
            .find(|agent| agent.id == state.world.settings.active_agent_id);
        let base = agent
            .map(|agent| agent.provider_base.clone())
            .filter(|base| !base.trim().is_empty())
            .unwrap_or_else(|| state.world.settings.provider_base.clone());
        let model = agent
            .map(|agent| agent.model.clone())
            .filter(|model| !model.trim().is_empty())
            .unwrap_or_else(|| state.world.settings.provider_model.clone());
        let snap = Snap {
            token: state.secrets.telegram_token.clone(),
            offset: state.log.telegram_offset,
            base,
            model,
            api_key: state.secrets.api_key.clone(),
            litert_model_path: state.world.settings.litert_model_path.clone(),
            agent_ready: !state.world.settings.active_agent_id.is_empty(),
            whatsapp: runemate_core::load_session().linked,
            mcp_command: state.mcp_command.text.clone(),
            mcp_tools: state.mcp_tools.clone(),
            mcp_require_approval: state.world.settings.mcp_require_approval,
        };
        if let Ok(mut slot) = SNAP.lock() {
            *slot = snap;
        }
    }
}

/// Resolve a pending chat MCP approval. No-op when nothing is waiting.
pub fn resolve_mcp_approval(approved: bool) {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = approved;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Ok(mut slot) = MCP_APPROVAL.lock() {
            if let Some(tx) = slot.take() {
                let _ = tx.send(approved);
            }
        }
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
    // Worker channel is ready: hydrate MCP tools for chat / Telegram / WhatsApp.
    handle.update(|state, _| actions::ensure_mcp_tools(state));
    std::thread::spawn(move || {
        loop {
            match rx.recv_timeout(std::time::Duration::from_secs(2)) {
                Ok(job) => run_job(&handle, job),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    let session = runemate_core::load_session();
                    handle.update(move |state, _| {
                        actions::apply_whatsapp_session(state, session);
                    });
                    run_job(&handle, Job::TelegramPoll);
                    run_job(&handle, Job::WhatsAppPoll);
                    let out = poll_output();
                    if !out.is_empty() {
                        let text = out.clone();
                        handle.update(move |state, _| {
                            if state.command_out != text {
                                state.command_out = text;
                            }
                        });
                    }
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
            require_approval,
        } => run_chat(
            handle,
            request,
            thread_id,
            summary,
            mcp_command,
            require_approval,
        ),
        Job::ImportSkill { url, spec } => {
            let body = fetch_text(&url);
            handle.update(move |state, _| actions::finish_import(state, spec, body));
        }
        Job::Git { path, file } => {
            let repo = std::path::PathBuf::from(&path);
            let status = git_status(&repo);
            let preferred = file.unwrap_or_default();
            let chosen = status
                .as_ref()
                .ok()
                .map(|status| resolve_diff_file(status, &preferred))
                .unwrap_or_default();
            let diff = if chosen.is_empty() {
                Ok(String::new())
            } else {
                diff_file(&repo, &chosen)
            };
            handle.update(move |state, _| {
                actions::finish_git(state, status, diff, chosen);
            });
        }
        Job::Command { line } => {
            let output = start_session()
                .and_then(|_| write_line(&line))
                .map(|_| {
                    std::thread::sleep(std::time::Duration::from_millis(150));
                    poll_output()
                });
            handle.update(move |state, _| actions::finish_command(state, output));
        }
        Job::TerminalStop => {
            let output = stop_session().map(|_| poll_output());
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
        Job::BackupPush { target, text } => {
            let result = push_bundle(target, &text);
            handle.update(move |state, _| actions::finish_backup(state, result, None));
        }
        Job::BackupPull { target } => {
            let result = pull_bundle(target);
            handle.update(move |state, _| match result {
                Ok(text) => actions::finish_backup(state, Ok("Bundle restored".into()), Some(text)),
                Err(error) => actions::finish_backup(state, Err(error), None),
            });
        }
        Job::TelegramPoll => poll_telegram(handle),
        Job::WhatsAppPoll => poll_whatsapp(handle),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn run_chat(
    handle: &AppHandle<State>,
    request: ChatRequest,
    thread_id: String,
    summary: bool,
    mcp_command: String,
    require_approval: bool,
) {
    let stream = handle.clone();
    let command = mcp_command.clone();
    let approval_handle = handle.clone();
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
                return Err("no MCP command configured".into());
            }
            if require_approval && !wait_for_mcp_approval(&approval_handle, name, arguments) {
                return Err("denied by user".into());
            }
            call_tool(&command, name, arguments)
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

/// Blocks the chat worker until the UI taps Approve or Deny.
#[cfg(not(target_arch = "wasm32"))]
fn wait_for_mcp_approval(handle: &AppHandle<State>, name: &str, arguments: &str) -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    if let Ok(mut slot) = MCP_APPROVAL.lock() {
        *slot = Some(tx);
    }
    let name = name.to_string();
    let arguments = arguments.to_string();
    handle.update(move |state, _| actions::request_mcp_approval(state, name, arguments));
    rx.recv().unwrap_or(false)
}

#[cfg(not(target_arch = "wasm32"))]
fn empty_snap() -> Snap {
    Snap {
        token: String::new(),
        offset: 0,
        base: String::new(),
        model: String::new(),
        api_key: String::new(),
        litert_model_path: String::new(),
        agent_ready: false,
        whatsapp: false,
        mcp_command: String::new(),
        mcp_tools: Vec::new(),
        mcp_require_approval: true,
    }
}

/// Same 4-round MCP tool loop as in-app chat, used by Telegram / WhatsApp replies.
#[cfg(not(target_arch = "wasm32"))]
fn channel_reply(snap: &Snap, system: &str, inbound: &str) -> Result<(String, Vec<runemate_core::TurnTrace>), String> {
    let request = ChatRequest {
        base_url: snap.base.clone(),
        api_key: snap.api_key.clone(),
        model: snap.model.clone(),
        messages: vec![
            runemate_core::ChatMessage::system(system),
            runemate_core::ChatMessage::user(inbound),
        ],
        tools: snap.mcp_tools.clone(),
        litert_model_path: snap.litert_model_path.clone(),
    };
    let command = snap.mcp_command.clone();
    let require_approval = snap.mcp_require_approval;
    run_turn(
        request.messages.clone(),
        &request.tools.clone(),
        {
            let request = request.clone();
            move |messages, tools| {
                let mut partial = request.clone();
                partial.messages = messages.to_vec();
                partial.tools = tools.to_vec();
                post_chat_with(&partial, |_| {})
            }
        },
        move |name, arguments| {
            if command.trim().is_empty() {
                return Err("no MCP command configured".into());
            }
            if require_approval {
                return Err("denied: MCP tools need in-app approval".into());
            }
            call_tool(&command, name, arguments)
        },
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn poll_telegram(handle: &AppHandle<State>) {
    let snap = SNAP.lock().ok().map(|snap| snap.clone()).unwrap_or_else(empty_snap);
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
        match channel_reply(
            &snap,
            "You are Mate. Reply briefly to this Telegram message.",
            &inbound,
        ) {
            Ok((text, traces)) => {
                if let Err(error) = send_message(&snap.token, chat_id, &text) {
                    handle.update(move |state, _| state.error = error);
                } else {
                    let next = offset.max(update_id + 1);
                    offset = next;
                    handle.update(move |state, _| {
                        actions::record_telegram(state, chat_id, inbound, text, next, traces);
                    });
                }
            }
            Err(error) => {
                handle.update(move |state, _| state.error = error);
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn poll_whatsapp(handle: &AppHandle<State>) {
    let snap = SNAP.lock().ok().map(|snap| snap.clone()).unwrap_or_else(empty_snap);
    if !snap.whatsapp || !snap.agent_ready || snap.base.is_empty() || snap.model.is_empty() {
        return;
    }
    let Ok(items) = poll_inbox() else {
        return;
    };
    for item in items {
        match channel_reply(
            &snap,
            "You are Mate. Reply briefly to this WhatsApp message.",
            &item.text,
        ) {
            Ok((text, traces)) => {
                if let Err(error) = send_whatsapp(&item.chat_id, &text) {
                    handle.update(move |state, _| state.error = error);
                } else {
                    let chat_id = item.chat_id.clone();
                    let inbound = item.text.clone();
                    handle.update(move |state, _| {
                        let thread = state.world.settings.active_thread_id.clone();
                        actions::record_channel(
                            state,
                            &thread,
                            &format!("WhatsApp {chat_id}"),
                            &inbound,
                            &text,
                            traces,
                        );
                    });
                }
            }
            Err(error) => {
                handle.update(move |state, _| state.error = error);
            }
        }
    }
}
