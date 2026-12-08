//! Offline-first store, providers, and channel parsers for RuneMate.
//!
//! The UI folds [`Log`] into a [`World`]. API keys stay in [`Secrets`] and never
//! enter the event log. Sync and bundle export seal each event's kind and payload.

#![forbid(unsafe_code)]

mod command;
mod crypto;
mod git;
mod log;
mod mcp;
mod model;
mod prompt;
mod provider;
mod store;
mod sync;
mod telegram;

pub use command::run_command;
pub use crypto::{open_sealed, seal_bytes};
pub use git::{GitFile, GitStatus, diff_file, git_status, parse_porcelain};
pub use log::Log;
pub use mcp::{
    McpTool, call_tool, frame_message, list_tools, tool_result_text, tools_from_message,
};
pub use model::{
    AGENT, Agent, Event, MEMORY, MESSAGE, MemoryNote, Message, NOTE, Note, PROJECT, Project,
    SETTINGS, SKILL, Settings, Skill, TASK, THREAD, TRACE, Task, Thread, Trace, World, preset,
    to_json,
};
pub use prompt::{assemble, daily_summary_request};
#[cfg(not(target_arch = "wasm32"))]
pub use provider::post_chat_with;
pub use provider::{
    ChatMessage, ChatRequest, Completion, ToolCall, TurnTrace, complete_from_body, post_chat,
    run_turn,
};
pub use store::{Secrets, data_dir, load_log, load_secrets, save_log, save_secrets};
pub use sync::fetch_text;
pub use sync::{
    Envelope, Hub, SyncReport, export_bundle, github_raw_url, import_bundle, sync_against,
    sync_http,
};
#[cfg(not(target_arch = "wasm32"))]
pub use telegram::send_message;
pub use telegram::{Inbound, TelegramBatch, parse_updates, send_message_body};

#[cfg(not(target_arch = "wasm32"))]
pub use telegram::poll_once;
