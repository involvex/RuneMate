//! UI mutations. Network and process work is handed to [`crate::workers`].

use rune::TextEdit;
use rune_kit::diff::DiffState;
use runemate_core::{
    Agent, ChatMessage, ChatRequest, GitStatus, MEMORY, MESSAGE, McpTool, MemoryNote, Message,
    NOTE, Note, PROJECT, Project, SETTINGS, SKILL, Skill, TASK, THREAD, TRACE, Task, Thread, Trace,
    TurnTrace, assemble, daily_summary_request, export_bundle, github_raw_url, import_bundle,
    save_log, save_secrets, to_json,
};

use crate::Screen;
use crate::State;
use crate::workers::{self, Job};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Widget {
    Tasks,
    Summary,
    Sync,
    Agent,
}

pub fn persist(state: &State) {
    let _ = save_log(&state.log);
    let _ = save_secrets(&state.secrets);
    workers::publish(state);
}

pub fn go(state: &mut State, screen: Screen) {
    state.screen = screen;
    state.nav_open = false;
    state.error.clear();
}

pub fn toggle_nav(state: &mut State) {
    state.nav_open = !state.nav_open;
    state.error.clear();
}

pub fn select_agent(state: &mut State, id: &str) {
    let mut settings = state.world.settings.clone();
    settings.active_agent_id = id.to_string();
    settings.telegram_agent_id = id.to_string();
    let agent = state
        .world
        .agents
        .iter()
        .find(|agent| agent.id == id)
        .cloned();
    commit_settings(state, settings);
    if let Some(agent) = agent {
        state.agent_name = TextEdit::new(agent.name);
        state.agent_base = TextEdit::new(agent.provider_base);
        state.agent_model = TextEdit::new(agent.model);
        state.agent_system = TextEdit::new(agent.system);
        state.agent_memory_scope = TextEdit::new(agent.memory_scope);
    }
}

pub fn save_agent_system(state: &mut State) {
    let Some(agent) = active_agent(state).cloned() else {
        state.error = "Select an agent first".into();
        return;
    };
    let system = state.agent_system.text.trim().to_string();
    let mut next = agent;
    next.system = system.clone();
    state.log.append(runemate_core::AGENT, to_json(&next));
    state.status = "System prompt saved".into();
    refresh(state);
    state.agent_system = TextEdit::new(system);
}

pub fn rename_agent(state: &mut State) {
    let id = state.world.settings.active_agent_id.clone();
    if id.is_empty() {
        state.error = "Select an agent to rename.".into();
        return;
    }
    let Some(agent) = state
        .world
        .agents
        .iter()
        .find(|agent| agent.id == id)
        .cloned()
    else {
        return;
    };
    let name = {
        let name = state.agent_name.text.trim();
        if name.is_empty() {
            "Untitled".to_string()
        } else {
            name.to_string()
        }
    };
    state.log.append(
        runemate_core::AGENT,
        to_json(&Agent {
            name: name.clone(),
            ..agent
        }),
    );
    state.status = "Agent renamed".into();
    refresh(state);
    state.agent_name = TextEdit::new(name);
}

pub fn select_thread(state: &mut State, id: &str) {
    let mut settings = state.world.settings.clone();
    settings.active_thread_id = id.to_string();
    commit_settings(state, settings);
    load_thread_title(state);
}

pub fn new_thread(state: &mut State) {
    let id = format!("thread-{}", state.log.lamport + 1);
    let agent_id = state.world.settings.active_agent_id.clone();
    let n = state
        .world
        .threads
        .iter()
        .filter(|thread| !thread.archived)
        .count()
        + 1;
    let title = format!("Thread {n}");
    state.log.append(
        THREAD,
        to_json(&Thread {
            id: id.clone(),
            agent_id,
            title: title.clone(),
            archived: false,
        }),
    );
    let mut settings = state.world.settings.clone();
    settings.active_thread_id = id;
    state.log.append(SETTINGS, to_json(&settings));
    state.status = "Thread added".into();
    refresh(state);
    state.thread_title = TextEdit::new(title);
}

pub fn archive_thread(state: &mut State, id: &str) {
    let Some(thread) = state
        .world
        .threads
        .iter()
        .find(|thread| thread.id == id)
        .cloned()
    else {
        return;
    };
    let was_active = state.world.settings.active_thread_id == id;
    state.log.append(
        THREAD,
        to_json(&Thread {
            archived: true,
            ..thread
        }),
    );
    if was_active {
        let next = state
            .world
            .threads
            .iter()
            .find(|thread| thread.id != id && !thread.archived)
            .map(|thread| thread.id.clone())
            .unwrap_or_default();
        let mut settings = state.world.settings.clone();
        settings.active_thread_id = next;
        state.log.append(SETTINGS, to_json(&settings));
    }
    state.status = "Thread archived".into();
    refresh(state);
    load_thread_title(state);
}

pub fn restore_thread(state: &mut State, id: &str) {
    let Some(thread) = state
        .world
        .threads
        .iter()
        .find(|thread| thread.id == id)
        .cloned()
    else {
        return;
    };
    if !thread.archived {
        return;
    }
    let title = thread.title.clone();
    state.log.append(
        THREAD,
        to_json(&Thread {
            archived: false,
            ..thread
        }),
    );
    let mut settings = state.world.settings.clone();
    settings.active_thread_id = id.to_string();
    state.log.append(SETTINGS, to_json(&settings));
    state.status = "Thread restored".into();
    refresh(state);
    state.thread_title = TextEdit::new(title);
}

pub fn rename_thread(state: &mut State) {
    let id = state.world.settings.active_thread_id.clone();
    if id.is_empty() {
        state.error = "Select a thread to rename.".into();
        return;
    }
    let Some(thread) = state
        .world
        .threads
        .iter()
        .find(|thread| thread.id == id)
        .cloned()
    else {
        return;
    };
    if thread.archived {
        state.error = "Restore the thread before renaming it.".into();
        return;
    }
    let title = {
        let title = state.thread_title.text.trim();
        if title.is_empty() {
            "Untitled".to_string()
        } else {
            title.to_string()
        }
    };
    state.log.append(
        THREAD,
        to_json(&Thread {
            title: title.clone(),
            ..thread
        }),
    );
    state.status = "Thread renamed".into();
    refresh(state);
    state.thread_title = TextEdit::new(title);
}

pub fn send(state: &mut State) {
    let text = state.composer.text.trim().to_string();
    if text.is_empty() || state.busy {
        return;
    }
    let thread = state.world.settings.active_thread_id.clone();
    let mut messages = assemble(&state.world, &state.world.settings.active_agent_id, &thread);
    messages.push(ChatMessage::user(text.clone()));
    push_message(state, &thread, "user", &text);
    state.composer = TextEdit::new("");
    state.stream.clear();
    refresh(state);
    dispatch_chat(state, messages, thread, false);
}

pub fn summarize(state: &mut State) {
    if state.busy {
        return;
    }
    let prompt = daily_summary_request(&state.world);
    let thread = state.world.settings.active_thread_id.clone();
    let mut messages = assemble(&state.world, &state.world.settings.active_agent_id, &thread);
    messages.push(ChatMessage::user(prompt));
    dispatch_chat(state, messages, thread, true);
}

pub fn finish_chat(
    state: &mut State,
    thread_id: String,
    text: String,
    traces: Vec<TurnTrace>,
    summary: bool,
    error: Option<String>,
) {
    state.busy = false;
    state.stream.clear();
    clear_pending_mcp(state);
    if let Some(error) = error {
        state.error = error.clone();
        push_trace(state, &thread_id, "model error", &error, "error");
        state.status = "Ready".into();
        refresh(state);
        return;
    }
    if summary {
        let mut settings = state.world.settings.clone();
        settings.last_summary = text.clone();
        state.log.append(
            NOTE,
            to_json(&Note {
                id: format!("summary-{}", state.log.lamport + 1),
                title: "Daily summary".into(),
                body: text.clone(),
            }),
        );
        state.log.append(SETTINGS, to_json(&settings));
        state.status = "Summary saved".into();
    } else if !text.is_empty() {
        push_message(state, &thread_id, "assistant", &text);
        state.status = "Ready".into();
    }
    for trace in traces {
        push_trace(state, &thread_id, &trace.title, &trace.detail, &trace.level);
    }
    refresh(state);
}

pub fn accept_stream(state: &mut State, text: String) {
    state.stream = text;
}

pub fn save_skill(state: &mut State) {
    let name = state.skill_name.text.trim().to_string();
    if name.is_empty() {
        state.error = "Name the skill first.".into();
        return;
    }
    let is_new = state.world.settings.active_skill_id.is_empty();
    let id = if is_new {
        slug(&name)
    } else {
        state.world.settings.active_skill_id.clone()
    };
    let source = state
        .world
        .skills
        .iter()
        .find(|skill| skill.id == id)
        .map(|skill| skill.source.clone())
        .unwrap_or_else(|| "local".into());
    state.log.append(
        SKILL,
        to_json(&Skill {
            id: id.clone(),
            name,
            body: state.skill_body.text.clone(),
            source,
        }),
    );
    if is_new {
        attach_skill(state, &id);
    }
    let mut settings = state.world.settings.clone();
    settings.active_skill_id = id;
    state.log.append(SETTINGS, to_json(&settings));
    state.status = "Skill saved".into();
    refresh(state);
}

pub fn open_skill(state: &mut State, id: &str) {
    let mut settings = state.world.settings.clone();
    settings.active_skill_id = id.to_string();
    if let Some(skill) = state.world.skills.iter().find(|skill| skill.id == id) {
        state.skill_name = TextEdit::new(skill.name.clone());
        state.skill_body = TextEdit::new(skill.body.clone());
    }
    commit_settings(state, settings);
}

pub fn new_skill(state: &mut State) {
    let mut settings = state.world.settings.clone();
    settings.active_skill_id.clear();
    state.skill_name = TextEdit::new("");
    state.skill_body = TextEdit::new("");
    commit_settings(state, settings);
    state.status = "New skill".into();
}

pub fn toggle_skill_attach(state: &mut State, id: &str) {
    let Some(mut agent) = state
        .world
        .agents
        .iter()
        .find(|agent| agent.id == state.world.settings.active_agent_id)
        .cloned()
    else {
        return;
    };
    if let Some(pos) = agent.skill_ids.iter().position(|existing| existing == id) {
        agent.skill_ids.remove(pos);
        state.status = "Skill detached".into();
    } else {
        agent.skill_ids.push(id.to_string());
        state.status = "Skill attached".into();
    }
    state.log.append(runemate_core::AGENT, to_json(&agent));
    refresh(state);
}

pub fn import_skill(state: &mut State) {
    let spec = state.skill_import.text.trim().to_string();
    match github_raw_url(&spec) {
        Ok(url) => {
            state.status = "Importing skill".into();
            if !workers::enqueue(Job::ImportSkill { url, spec }) {
                state.error = native_only();
            }
        }
        Err(error) => state.error = error,
    }
}

pub fn finish_import(state: &mut State, spec: String, body: Result<String, String>) {
    match body {
        Ok(body) => {
            let name = spec
                .rsplit('/')
                .next()
                .unwrap_or("skill")
                .trim_end_matches(".md");
            let id = slug(name);
            state.log.append(
                SKILL,
                to_json(&Skill {
                    id: id.clone(),
                    name: name.to_string(),
                    body,
                    source: spec,
                }),
            );
            attach_skill(state, &id);
            state.status = "Skill imported".into();
            refresh(state);
        }
        Err(error) => state.error = error,
    }
}

pub fn save_memory(state: &mut State) {
    let title = state.memory_title.text.trim().to_string();
    if title.is_empty() {
        state.error = "Give the memory a title.".into();
        return;
    }
    let is_new = state.world.settings.active_memory_id.is_empty();
    let id = if is_new {
        format!("memory-{}", state.log.lamport + 1)
    } else {
        state.world.settings.active_memory_id.clone()
    };
    let tags = state
        .memory_tags
        .text
        .split(',')
        .map(|tag| tag.trim().to_string())
        .filter(|tag| !tag.is_empty())
        .collect::<Vec<_>>();
    state.log.append(
        MEMORY,
        to_json(&MemoryNote {
            id: id.clone(),
            title,
            body: state.memory_body.text.clone(),
            tags,
        }),
    );
    let mut settings = state.world.settings.clone();
    settings.active_memory_id = id;
    state.log.append(SETTINGS, to_json(&settings));
    state.status = "Memory saved".into();
    refresh(state);
}

pub fn open_memory(state: &mut State, id: &str) {
    let mut settings = state.world.settings.clone();
    settings.active_memory_id = id.to_string();
    if let Some(memory) = state.world.memories.iter().find(|memory| memory.id == id) {
        state.memory_title = TextEdit::new(memory.title.clone());
        state.memory_body = TextEdit::new(memory.body.clone());
        state.memory_tags = TextEdit::new(memory.tags.join(", "));
    }
    commit_settings(state, settings);
}

pub fn new_memory(state: &mut State) {
    let mut settings = state.world.settings.clone();
    settings.active_memory_id.clear();
    state.memory_title = TextEdit::new("");
    state.memory_body = TextEdit::new("");
    state.memory_tags = TextEdit::new("");
    commit_settings(state, settings);
    state.status = "New memory".into();
}

pub fn set_agent_memory_scope(state: &mut State) {
    let Some(agent) = active_agent(state).cloned() else {
        state.error = "Select an agent first".into();
        return;
    };
    let scope = state.agent_memory_scope.text.trim().to_string();
    if scope.is_empty() {
        state.error = "Set a memory scope (all, or a tag).".into();
        return;
    }
    let mut next = agent;
    next.memory_scope = scope;
    state.log.append(runemate_core::AGENT, to_json(&next));
    state.status = "Memory scope saved".into();
    refresh(state);
}

pub fn open_note(state: &mut State, id: &str) {
    let mut settings = state.world.settings.clone();
    settings.active_note_id = id.to_string();
    if let Some(note) = state.world.notes.iter().find(|note| note.id == id) {
        state.note_title = TextEdit::new(note.title.clone());
        state.note_body = TextEdit::new(note.body.clone());
    }
    commit_settings(state, settings);
}

pub fn new_note(state: &mut State) {
    let mut settings = state.world.settings.clone();
    settings.active_note_id.clear();
    state.note_title = TextEdit::new("");
    state.note_body = TextEdit::new("");
    commit_settings(state, settings);
    state.status = "New note".into();
}

pub fn save_note(state: &mut State) {
    let id = if state.world.settings.active_note_id.is_empty() {
        format!("note-{}", state.log.lamport + 1)
    } else {
        state.world.settings.active_note_id.clone()
    };
    let title = {
        let title = state.note_title.text.trim();
        if title.is_empty() { "Untitled" } else { title }
    };
    state.log.append(
        NOTE,
        to_json(&Note {
            id: id.clone(),
            title: title.to_string(),
            body: state.note_body.text.clone(),
        }),
    );
    let mut settings = state.world.settings.clone();
    settings.active_note_id = id;
    state.log.append(SETTINGS, to_json(&settings));
    state.status = "Note saved".into();
    refresh(state);
}

pub fn open_task(state: &mut State, id: &str) {
    let mut settings = state.world.settings.clone();
    settings.active_task_id = id.to_string();
    if let Some(task) = state.world.tasks.iter().find(|task| task.id == id) {
        state.task_title = TextEdit::new(task.title.clone());
    }
    commit_settings(state, settings);
}

pub fn new_task(state: &mut State) {
    let mut settings = state.world.settings.clone();
    settings.active_task_id.clear();
    state.task_title = TextEdit::new("");
    commit_settings(state, settings);
    state.status = "New task".into();
}

pub fn save_task(state: &mut State) {
    let id = if state.world.settings.active_task_id.is_empty() {
        format!("task-{}", state.log.lamport + 1)
    } else {
        state.world.settings.active_task_id.clone()
    };
    let title = {
        let title = state.task_title.text.trim();
        if title.is_empty() {
            "Untitled".to_string()
        } else {
            title.to_string()
        }
    };
    let done = state
        .world
        .tasks
        .iter()
        .find(|task| task.id == id)
        .map(|task| task.done)
        .unwrap_or(false);
    state.log.append(
        TASK,
        to_json(&Task {
            id: id.clone(),
            title: title.clone(),
            done,
        }),
    );
    let mut settings = state.world.settings.clone();
    settings.active_task_id = id;
    state.log.append(SETTINGS, to_json(&settings));
    state.status = "Task saved".into();
    refresh(state);
    state.task_title = TextEdit::new(title);
}

pub fn toggle_task(state: &mut State, id: &str) {
    let Some(task) = state.world.tasks.iter().find(|task| task.id == id).cloned() else {
        return;
    };
    state.log.append(
        TASK,
        to_json(&Task {
            done: !task.done,
            ..task
        }),
    );
    refresh(state);
    if state.world.settings.active_task_id == id {
        if let Some(task) = state.world.tasks.iter().find(|task| task.id == id) {
            state.task_title = TextEdit::new(task.title.clone());
        }
    }
}

pub fn open_project(state: &mut State, id: &str) {
    let mut settings = state.world.settings.clone();
    settings.active_project_id = id.to_string();
    if let Some(project) = state.world.projects.iter().find(|project| project.id == id) {
        state.project_name = TextEdit::new(project.name.clone());
        state.project_path = TextEdit::new(project.path.clone());
    }
    commit_settings(state, settings);
}

pub fn new_project(state: &mut State) {
    let mut settings = state.world.settings.clone();
    settings.active_project_id.clear();
    state.project_name = TextEdit::new("");
    state.project_path = TextEdit::new("");
    commit_settings(state, settings);
    state.status = "New project".into();
}

pub fn save_project(state: &mut State) {
    let path = state.project_path.text.trim().to_string();
    if path.is_empty() {
        state.error = "A project needs a filesystem path.".into();
        return;
    }
    let name = {
        let name = state.project_name.text.trim();
        if name.is_empty() {
            "Untitled".to_string()
        } else {
            name.to_string()
        }
    };
    let id = if state.world.settings.active_project_id.is_empty() {
        format!("project-{}", state.log.lamport + 1)
    } else {
        state.world.settings.active_project_id.clone()
    };
    state.log.append(
        PROJECT,
        to_json(&Project {
            id: id.clone(),
            name: name.clone(),
            path: path.clone(),
        }),
    );
    let mut settings = state.world.settings.clone();
    settings.active_project_id = id;
    state.log.append(SETTINGS, to_json(&settings));
    state.status = "Project saved".into();
    refresh(state);
    state.project_name = TextEdit::new(name);
    state.project_path = TextEdit::new(path);
}

pub fn refresh_git(state: &mut State) {
    let preferred = (!state.selected_git_file.is_empty()).then(|| state.selected_git_file.clone());
    enqueue_git(state, preferred);
}

pub fn select_git_file(state: &mut State, file: &str) {
    state.selected_git_file = file.to_string();
    enqueue_git(state, Some(file.to_string()));
}

fn enqueue_git(state: &mut State, file: Option<String>) {
    if !native_desktop() {
        state.git = GitStatus::unavailable("Git status runs on the desktop app.");
        state.diff_note = state.git.detail.clone();
        return;
    }
    let Some(project) = active_project(state) else {
        state.error = "Add a project path first.".into();
        return;
    };
    let path = project.path.clone();
    state.status = if file.is_some() {
        "Reading diff".into()
    } else {
        "Reading git".into()
    };
    if !workers::enqueue(Job::Git { path, file }) {
        state.error = native_only();
    }
}

pub fn finish_git(
    state: &mut State,
    status: Result<GitStatus, String>,
    diff: Result<String, String>,
    selected: String,
) {
    match status {
        Ok(status) => {
            state.selected_git_file = if selected.is_empty() {
                status
                    .files
                    .first()
                    .map(|file| file.path.clone())
                    .unwrap_or_default()
            } else {
                selected
            };
            state.git = status;
        }
        Err(error) => {
            state.git = GitStatus::unavailable(error);
            if !selected.is_empty() {
                state.selected_git_file = selected;
            }
        }
    }
    match diff {
        Ok(patch) => {
            let files = rune_kit::diff::parse(&patch);
            if files.is_empty() {
                state.diff = DiffState::default();
                state.diff_note = if patch.trim().is_empty() {
                    "Working tree matches HEAD.".into()
                } else {
                    patch
                };
            } else {
                state.diff = DiffState::new(files);
                state.diff_note.clear();
            }
        }
        Err(error) => {
            state.diff = DiffState::default();
            state.diff_note = error;
        }
    }
    state.status = "Ready".into();
}

pub fn run_command(state: &mut State) {
    if !native_desktop() {
        state.command_out = "The terminal session is part of the desktop app.".into();
        return;
    }
    let line = state.command.text.clone();
    state.status = "Terminal".into();
    if !workers::enqueue(Job::Command { line }) {
        state.error = native_only();
    } else {
        state.command = TextEdit::new("");
    }
}

pub fn stop_terminal(state: &mut State) {
    if !native_desktop() {
        state.error = "The terminal session is part of the desktop app.".into();
        return;
    }
    if !workers::enqueue(Job::TerminalStop) {
        state.error = native_only();
    }
}

pub fn finish_command(state: &mut State, output: Result<String, String>) {
    state.command_out = match output {
        Ok(text) => text,
        Err(error) => error,
    };
    state.status = "Ready".into();
}

pub fn push_bundle_backup(state: &mut State, mega: bool) {
    remember_settings(state);
    let text = if state.bundle.text.trim().is_empty() {
        match export_bundle(&state.log, &state.secrets.sync_passphrase) {
            Ok(text) => {
                state.bundle = TextEdit::new(text.clone());
                text
            }
            Err(error) => {
                state.error = error;
                return;
            }
        }
    } else {
        state.bundle.text.clone()
    };
    let target = if mega {
        runemate_core::BackupTarget::Mega
    } else {
        runemate_core::BackupTarget::Gws
    };
    if !workers::enqueue(Job::BackupPush { target, text }) {
        state.error = native_only();
    } else {
        state.status = format!("Backing up with {}", target.label());
    }
}

pub fn pull_bundle_backup(state: &mut State, mega: bool) {
    remember_settings(state);
    let target = if mega {
        runemate_core::BackupTarget::Mega
    } else {
        runemate_core::BackupTarget::Gws
    };
    if !workers::enqueue(Job::BackupPull { target }) {
        state.error = native_only();
    } else {
        state.status = format!("Restoring with {}", target.label());
    }
}

pub fn finish_backup(state: &mut State, result: Result<String, String>, pulled: Option<String>) {
    match result {
        Ok(message) => {
            state.status = message;
            if let Some(text) = pulled {
                state.bundle = TextEdit::new(text);
            }
        }
        Err(error) => state.error = error,
    }
}

/// Copy a WhatsApp session file into UI state and refresh the worker snap.
pub fn apply_whatsapp_session(state: &mut State, session: runemate_core::WhatsAppSession) {
    let changed =
        state.whatsapp_qr != session.qr || state.whatsapp_notice != session.notice;
    if changed {
        state.whatsapp_qr = session.qr;
        state.whatsapp_notice = session.notice;
        if session.linked {
            state.status = "WhatsApp linked".into();
        }
    }
    workers::publish(state);
}

pub fn link_whatsapp(state: &mut State) {
    if !native_desktop() {
        state.error = "WhatsApp linking runs on the desktop app.".into();
        return;
    }
    match runemate_core::begin_link() {
        Ok(session) => {
            state.whatsapp_qr = session.qr;
            state.whatsapp_notice = session.notice;
            state.status = "Scan the WhatsApp QR / pairing code".into();
            workers::publish(state);
        }
        Err(error) => state.error = error,
    }
}

pub fn confirm_whatsapp(state: &mut State) {
    match runemate_core::confirm_linked() {
        Ok(session) => {
            apply_whatsapp_session(state, session);
            state.status = "WhatsApp linked".into();
        }
        Err(error) => state.error = error,
    }
}

pub fn unlink_whatsapp_action(state: &mut State) {
    match runemate_core::unlink_whatsapp() {
        Ok(()) => {
            state.whatsapp_qr.clear();
            state.whatsapp_notice = "WhatsApp unlinked.".into();
            state.status = "WhatsApp unlinked".into();
            workers::publish(state);
        }
        Err(error) => state.error = error,
    }
}

pub fn set_agent_provider(state: &mut State) {
    let Some(agent) = active_agent(state).cloned() else {
        state.error = "Select an agent first".into();
        return;
    };
    let mut next = agent;
    next.provider_base = state.agent_base.text.trim().to_string();
    next.model = state.agent_model.text.trim().to_string();
    state.log.append(runemate_core::AGENT, to_json(&next));
    state.status = "Agent provider saved".into();
    refresh(state);
}

pub fn list_mcp(state: &mut State) {
    remember_settings(state);
    if !native_desktop() {
        state.error = "MCP stdio runs on the desktop app.".into();
        return;
    }
    // Force a fresh list even when tools already match the command.
    state.mcp_listed_for.clear();
    ensure_mcp_tools(state);
}

/// List MCP tools when a stdio command is set and the cache is stale or empty.
/// No-op on wasm/Android. Called after settings save and once when the worker starts.
pub fn ensure_mcp_tools(state: &mut State) {
    if !native_desktop() {
        return;
    }
    let command = state.world.settings.mcp_command.trim().to_string();
    if command.is_empty() {
        state.mcp_tools.clear();
        state.mcp_listed_for.clear();
        return;
    }
    if state.mcp_listed_for == command && !state.mcp_tools.is_empty() {
        return;
    }
    state.status = "Asking MCP server".into();
    if !workers::enqueue(Job::McpList {
        command: command.clone(),
    }) {
        state.error = native_only();
    }
}

pub fn finish_mcp_list(state: &mut State, tools: Result<Vec<McpTool>, String>) {
    match tools {
        Ok(tools) => {
            state.status = format!("{} tools", tools.len());
            state.mcp_listed_for = state.world.settings.mcp_command.clone();
            state.mcp_tools = tools;
            workers::publish(state);
        }
        Err(error) => state.error = error,
    }
}

pub fn call_mcp(state: &mut State, name: &str) {
    if !native_desktop() {
        state.error = "MCP stdio runs on the desktop app.".into();
        return;
    }
    let command = state.world.settings.mcp_command.clone();
    let arguments = state.mcp_args.text.clone();
    let name = name.to_string();
    state.status = format!("Calling {name}");
    if !workers::enqueue(Job::McpCall {
        command,
        name,
        arguments,
    }) {
        state.error = native_only();
    }
}

pub fn finish_mcp_call(state: &mut State, name: String, result: Result<String, String>) {
    let (detail, level) = match result {
        Ok(text) => (text, "info"),
        Err(error) => (error, "error"),
    };
    let thread = state.world.settings.active_thread_id.clone();
    push_trace(state, &thread, &format!("mcp {name}"), &detail, level);
    state.command_out = detail;
    state.status = "Ready".into();
    refresh(state);
}

/// Shown by the chat worker before an MCP tool runs when approval is required.
pub fn request_mcp_approval(state: &mut State, name: String, arguments: String) {
    state.pending_mcp = Some(crate::PendingMcp { name, arguments });
    state.status = "Approve MCP tool?".into();
    state.error.clear();
}

pub fn approve_mcp(state: &mut State) {
    if state.pending_mcp.is_none() {
        return;
    }
    state.pending_mcp = None;
    state.status = "Running MCP tool".into();
    workers::resolve_mcp_approval(true);
}

pub fn deny_mcp(state: &mut State) {
    if state.pending_mcp.is_none() {
        return;
    }
    state.pending_mcp = None;
    state.status = "MCP tool denied".into();
    workers::resolve_mcp_approval(false);
}

pub fn toggle_mcp_require_approval(state: &mut State) {
    let mut settings = draft_settings(state);
    settings.mcp_require_approval = !settings.mcp_require_approval;
    commit_settings(state, settings);
    state.status = if state.world.settings.mcp_require_approval {
        "MCP chat approval on".into()
    } else {
        "MCP chat approval off".into()
    };
}

pub fn save_settings(state: &mut State) {
    remember_settings(state);
    state.status = "Settings saved".into();
    refresh(state);
    ensure_mcp_tools(state);
}

pub fn set_preset(state: &mut State, preset: &str) {
    let (base, model) = runemate_core::preset(preset);
    if !base.is_empty() {
        state.provider_base = TextEdit::new(base);
        state.provider_model = TextEdit::new(model);
    }
    remember_settings(state);
    let mut settings = state.world.settings.clone();
    settings.provider_preset = preset.to_string();
    commit_settings(state, settings);
}

pub fn toggle_widget(state: &mut State, which: Widget) {
    let mut settings = draft_settings(state);
    match which {
        Widget::Tasks => settings.show_tasks = !settings.show_tasks,
        Widget::Summary => settings.show_summary = !settings.show_summary,
        Widget::Sync => settings.show_sync = !settings.show_sync,
        Widget::Agent => settings.show_agent = !settings.show_agent,
    }
    commit_settings(state, settings);
}

pub fn sync_now(state: &mut State) {
    remember_settings(state);
    if state.world.settings.sync_url.is_empty() && state.sync_url.text.trim().is_empty() {
        state.error =
            "Set a sync URL first. Export a bundle if you want to copy it by hand.".into();
        return;
    }
    let url = if state.sync_url.text.trim().is_empty() {
        state.world.settings.sync_url.clone()
    } else {
        state.sync_url.text.trim().to_string()
    };
    state.busy = true;
    state.status = "Syncing".into();
    let job = Job::Sync {
        log: state.log.clone(),
        passphrase: state.secrets.sync_passphrase.clone(),
        bearer: state.secrets.sync_bearer.clone(),
        url,
    };
    if !workers::enqueue(job) {
        state.busy = false;
        state.error = "HTTP sync runs in the desktop or Android app.".into();
    }
}

pub fn finish_sync(state: &mut State, result: Result<runemate_core::Log, String>) {
    state.busy = false;
    match result {
        Ok(log) => {
            state.log = log;
            state.status = "Sync finished".into();
            refresh(state);
        }
        Err(error) => {
            state.error = error;
            state.status = "Ready".into();
        }
    }
}

pub fn export_now(state: &mut State) {
    remember_settings(state);
    match export_bundle(&state.log, &state.secrets.sync_passphrase) {
        Ok(text) => {
            state.bundle = TextEdit::new(text);
            state.status = "Bundle ready".into();
        }
        Err(error) => state.error = error,
    }
}

pub fn import_now(state: &mut State) {
    remember_settings(state);
    match import_bundle(
        &mut state.log,
        &state.secrets.sync_passphrase,
        &state.bundle.text,
    ) {
        Ok(added) => {
            state.status = format!("Imported {added} events");
            refresh(state);
        }
        Err(error) => state.error = error,
    }
}

pub fn new_agent(state: &mut State) {
    let id = format!("agent-{}", state.log.lamport + 1);
    let name = "New agent".to_string();
    let system = "You are a focused helper inside RuneMate.".to_string();
    state.log.append(
        runemate_core::AGENT,
        to_json(&Agent {
            id: id.clone(),
            name: name.clone(),
            system: system.clone(),
            model: String::new(),
            provider_base: String::new(),
            skill_ids: Vec::new(),
            memory_scope: "all".into(),
        }),
    );
    let mut settings = state.world.settings.clone();
    settings.active_agent_id = id;
    settings.telegram_agent_id = settings.active_agent_id.clone();
    state.log.append(SETTINGS, to_json(&settings));
    state.agent_name = TextEdit::new(name);
    state.agent_base = TextEdit::new("");
    state.agent_model = TextEdit::new("");
    state.agent_system = TextEdit::new(system);
    state.agent_memory_scope = TextEdit::new("all");
    state.status = "Agent added".into();
    refresh(state);
}

pub fn record_telegram(
    state: &mut State,
    chat_id: i64,
    inbound: String,
    reply: String,
    offset: i64,
    traces: Vec<TurnTrace>,
) {
    let thread = state.world.settings.active_thread_id.clone();
    record_channel(
        state,
        &thread,
        &format!("Telegram {chat_id}"),
        &inbound,
        &reply,
        traces,
    );
    state.log.telegram_offset = offset;
    persist(state);
}

pub fn record_channel(
    state: &mut State,
    thread: &str,
    source: &str,
    inbound: &str,
    reply: &str,
    traces: Vec<TurnTrace>,
) {
    push_message(
        state,
        thread,
        "user",
        &format!("{source}: {inbound}"),
    );
    if !reply.is_empty() {
        push_message(state, thread, "assistant", reply);
    }
    push_trace(state, thread, source, inbound, "info");
    for trace in traces {
        push_trace(state, thread, &trace.title, &trace.detail, &trace.level);
    }
    refresh(state);
}

fn dispatch_chat(state: &mut State, messages: Vec<ChatMessage>, thread_id: String, summary: bool) {
    let request = ChatRequest {
        base_url: provider_base(state),
        api_key: state.api_key.text.trim().to_string(),
        model: model_name(state),
        messages,
        tools: state.mcp_tools.clone(),
        litert_model_path: state.world.settings.litert_model_path.clone(),
    };
    state.busy = true;
    state.error.clear();
    state.pending_mcp = None;
    state.status = if summary {
        "Summarizing".into()
    } else {
        "Waiting for the model".into()
    };
    let mcp_command = state.mcp_command.text.clone();
    let require_approval = state.world.settings.mcp_require_approval;
    if !workers::enqueue(Job::Chat {
        request,
        thread_id,
        summary,
        mcp_command,
        require_approval,
    }) {
        state.busy = false;
        state.status = "Ready".into();
        state.error = native_only();
    }
}

fn clear_pending_mcp(state: &mut State) {
    if state.pending_mcp.take().is_some() {
        workers::resolve_mcp_approval(false);
    }
}

fn active_agent<'a>(state: &'a State) -> Option<&'a runemate_core::Agent> {
    state
        .world
        .agents
        .iter()
        .find(|agent| agent.id == state.world.settings.active_agent_id)
}

fn provider_base(state: &State) -> String {
    let agent_base = active_agent(state)
        .map(|agent| agent.provider_base.clone())
        .unwrap_or_default();
    if !agent_base.trim().is_empty() {
        agent_base
    } else {
        state.provider_base.text.trim().to_string()
    }
}

fn model_name(state: &State) -> String {
    let agent_model = active_agent(state)
        .map(|agent| agent.model.clone())
        .unwrap_or_default();
    if !agent_model.trim().is_empty() {
        agent_model
    } else {
        state.provider_model.text.trim().to_string()
    }
}

fn push_message(state: &mut State, thread_id: &str, role: &str, text: &str) {
    state.log.append(
        MESSAGE,
        to_json(&Message {
            id: format!("msg-{}-{role}", state.log.lamport + 1),
            thread_id: thread_id.to_string(),
            role: role.to_string(),
            text: text.to_string(),
        }),
    );
}

fn push_trace(state: &mut State, thread_id: &str, title: &str, detail: &str, level: &str) {
    state.log.append(
        TRACE,
        to_json(&Trace {
            id: format!("trace-{}", state.log.lamport + 1),
            thread_id: thread_id.to_string(),
            title: title.to_string(),
            detail: detail.chars().take(4_000).collect(),
            level: level.to_string(),
            hidden: false,
        }),
    );
}

/// Soft-hide every visible trace for the active thread.
pub fn clear_traces(state: &mut State) {
    let thread = state.world.settings.active_thread_id.clone();
    if thread.is_empty() {
        state.error = "Select a thread first".into();
        return;
    }
    let targets: Vec<_> = state
        .world
        .traces
        .iter()
        .filter(|trace| trace.thread_id == thread && !trace.hidden)
        .cloned()
        .collect();
    if targets.is_empty() {
        state.status = "No traces to clear".into();
        return;
    }
    for mut trace in targets {
        trace.hidden = true;
        state.log.append(TRACE, to_json(&trace));
    }
    state.status = "Traces cleared".into();
    refresh(state);
}

fn attach_skill(state: &mut State, id: &str) {
    let Some(mut agent) = state
        .world
        .agents
        .iter()
        .find(|agent| agent.id == state.world.settings.active_agent_id)
        .cloned()
    else {
        return;
    };
    if !agent.skill_ids.iter().any(|existing| existing == id) {
        agent.skill_ids.push(id.to_string());
        state.log.append(runemate_core::AGENT, to_json(&agent));
    }
}

fn remember_settings(state: &mut State) {
    let settings = draft_settings(state);
    state.secrets.api_key = state.api_key.text.trim().to_string();
    state.secrets.sync_bearer = state.sync_bearer.text.trim().to_string();
    state.secrets.sync_passphrase = state.sync_pass.text.to_string();
    state.secrets.telegram_token = state.telegram_token.text.trim().to_string();
    commit_settings(state, settings);
}

fn draft_settings(state: &State) -> runemate_core::Settings {
    let mut settings = state.world.settings.clone();
    settings.device_name = state.device_name.text.trim().to_string();
    settings.provider_base = state.provider_base.text.trim().to_string();
    settings.provider_model = state.provider_model.text.trim().to_string();
    settings.litert_model_path = state.litert_model_path.text.trim().to_string();
    settings.sync_url = state.sync_url.text.trim().to_string();
    settings.mcp_command = state.mcp_command.text.trim().to_string();
    settings
}

fn commit_settings(state: &mut State, settings: runemate_core::Settings) {
    state.log.append(SETTINGS, to_json(&settings));
    refresh(state);
}

fn load_thread_title(state: &mut State) {
    let title = state
        .world
        .threads
        .iter()
        .find(|thread| thread.id == state.world.settings.active_thread_id)
        .map(|thread| thread.title.as_str())
        .unwrap_or("");
    state.thread_title = TextEdit::new(title);
}

fn refresh(state: &mut State) {
    state.world = state.log.world();
    persist(state);
}

fn active_project(state: &State) -> Option<&Project> {
    let id = &state.world.settings.active_project_id;
    state
        .world
        .projects
        .iter()
        .find(|project| &project.id == id)
}

fn slug(name: &str) -> String {
    let slug: String = name
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let slug = slug.trim_matches('-').to_string();
    if slug.is_empty() { "item".into() } else { slug }
}

pub fn native_desktop() -> bool {
    cfg!(not(any(target_arch = "wasm32", target_os = "android")))
}

fn native_only() -> String {
    "This action runs in the desktop or Android app.".into()
}
