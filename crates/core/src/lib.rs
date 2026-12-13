//! Offline-first store, providers, and channel parsers for RuneMate.
//!
//! The UI folds [`Log`] into a [`World`]. API keys stay in [`Secrets`] and never
//! enter the event log. Sync and bundle export seal each event's kind and payload.

#![forbid(unsafe_code)]

mod backup;
mod command;
mod crypto;
mod git;
mod litert;
mod log;
mod mcp;
mod model;
mod prompt;
mod provider;
mod store;
mod sync;
mod telegram;
mod whatsapp;

pub use backup::{BackupTarget, bundle_path, pull_bundle, push_bundle, write_bundle_file};
pub use command::{poll_output, run_command, session_alive, start_session, stop_session, write_line};
pub use crypto::{open_sealed, seal_bytes};
pub use git::{GitFile, GitStatus, diff_file, git_status, parse_porcelain, resolve_diff_file};
pub use litert::is_litert_base;
pub use log::Log;
pub use mcp::{
    MAX_FRAME_BYTES, McpTool, call_tool, frame_message, list_tools, read_frame, tool_result_text,
    tools_from_message,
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
pub use store::{
    Secrets, data_dir, install_test_data_dir, load_log, load_secrets, save_log, save_secrets,
};
pub use sync::fetch_text;
pub use sync::{
    Envelope, Hub, SyncReport, export_bundle, github_raw_url, import_bundle, sync_against,
    sync_http,
};
#[cfg(not(target_arch = "wasm32"))]
pub use telegram::send_message;
pub use telegram::{Inbound, TelegramBatch, parse_updates, send_message_body};
pub use whatsapp::{
    WhatsAppInbound, WhatsAppSession, begin_link, confirm_linked, is_live_qr_payload, load_session,
    poll_inbox, qr_matrix, save_session, send_text as send_whatsapp, unlink as unlink_whatsapp,
};

#[cfg(not(target_arch = "wasm32"))]
pub use telegram::poll_once;
