//! RuneMate shell shared by desktop, Android, and the web host.

#![forbid(unsafe_code)]

mod actions;
mod view;
mod workers;

pub mod ui;

use rune::{AppSpec, TextEdit};
use rune_kit::diff::DiffState;
use runemate_core::{GitStatus, Log, McpTool, Secrets, World, data_dir, load_log, load_secrets};

pub use view::view;

pub const TITLE: &str = "RuneMate";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Workspace,
    Projects,
    Skills,
    Memory,
    Notes,
    Tasks,
    Traces,
    Settings,
}

/// MCP tool call waiting for Approve / Deny in the chat worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingMcp {
    pub name: String,
    pub arguments: String,
}

pub struct State {
    pub screen: Screen,
    /// Full-width nav sheet on narrow layouts (width under 720).
    pub nav_open: bool,
    pub log: Log,
    pub world: World,
    pub secrets: Secrets,
    pub status: String,
    pub error: String,
    pub stream: String,
    pub busy: bool,
    pub git: GitStatus,
    /// Path currently shown in the Projects diff pane.
    pub selected_git_file: String,
    pub diff: DiffState,
    pub diff_note: String,
    pub mcp_tools: Vec<McpTool>,
    /// MCP command string that [`Self::mcp_tools`] was listed for (desktop).
    pub mcp_listed_for: String,
    /// Set while a chat turn waits for MCP tool approval.
    pub pending_mcp: Option<PendingMcp>,
    pub command_out: String,
    pub composer: TextEdit,
    pub thread_title: TextEdit,
    pub agent_name: TextEdit,
    pub skill_name: TextEdit,
    pub skill_body: TextEdit,
    pub skill_import: TextEdit,
    pub memory_title: TextEdit,
    pub memory_body: TextEdit,
    pub memory_tags: TextEdit,
    pub agent_memory_scope: TextEdit,
    pub note_title: TextEdit,
    pub note_body: TextEdit,
    pub task_title: TextEdit,
    pub project_name: TextEdit,
    pub project_path: TextEdit,
    pub provider_base: TextEdit,
    pub provider_model: TextEdit,
    pub litert_model_path: TextEdit,
    pub agent_base: TextEdit,
    pub agent_model: TextEdit,
    pub agent_system: TextEdit,
    pub api_key: TextEdit,
    pub sync_url: TextEdit,
    pub sync_bearer: TextEdit,
    pub sync_pass: TextEdit,
    pub device_name: TextEdit,
    pub telegram_token: TextEdit,
    pub mcp_command: TextEdit,
    pub mcp_args: TextEdit,
    pub command: TextEdit,
    pub bundle: TextEdit,
    pub whatsapp_qr: String,
    pub whatsapp_notice: String,
}

impl Default for State {
    fn default() -> Self {
        Self::from_parts(Log::bootstrap("device"), Secrets::default())
    }
}

impl State {
    pub fn open() -> Self {
        let fresh = !data_dir().join("log.json").exists();
        let log = load_log().unwrap_or_else(|_| Log::bootstrap("device"));
        let secrets = load_secrets();
        let mut state = Self::from_parts(log, secrets);
        // Disk session only for the real app; tests/default stay empty.
        let wa = runemate_core::load_session();
        state.whatsapp_qr = wa.qr;
        state.whatsapp_notice = wa.notice;
        if fresh {
            actions::persist(&state);
        }
        state
    }

    fn from_parts(log: Log, secrets: Secrets) -> Self {
        let world = log.world();
        let settings = world.settings.clone();
        let note = world
            .notes
            .iter()
            .find(|note| note.id == settings.active_note_id)
            .cloned();
        let skill = world
            .skills
            .iter()
            .find(|skill| skill.id == settings.active_skill_id)
            .cloned();
        let memory = world
            .memories
            .iter()
            .find(|memory| memory.id == settings.active_memory_id)
            .cloned();
        let task = world
            .tasks
            .iter()
            .find(|task| task.id == settings.active_task_id)
            .cloned();
        let project = world
            .projects
            .iter()
            .find(|project| project.id == settings.active_project_id)
            .cloned();
        let active = world
            .agents
            .iter()
            .find(|agent| agent.id == settings.active_agent_id);
        let agent_base = active
            .map(|agent| agent.provider_base.clone())
            .unwrap_or_default();
        let agent_model = active.map(|agent| agent.model.clone()).unwrap_or_default();
        let agent_system = active
            .map(|agent| agent.system.clone())
            .unwrap_or_default();
        let agent_memory_scope = active
            .map(|agent| agent.memory_scope.clone())
            .unwrap_or_else(|| "all".into());
        let agent_name = active
            .map(|agent| agent.name.clone())
            .unwrap_or_default();
        let thread_title = world
            .threads
            .iter()
            .find(|thread| thread.id == settings.active_thread_id)
            .map(|thread| thread.title.clone())
            .unwrap_or_default();
        let wa = runemate_core::WhatsAppSession::default();
        let state = Self {
            screen: Screen::Workspace,
            nav_open: false,
            log,
            world,
            secrets: secrets.clone(),
            status: "Ready".into(),
            error: String::new(),
            stream: String::new(),
            busy: false,
            git: GitStatus::unavailable("Refresh to read this project's git status."),
            selected_git_file: String::new(),
            diff: DiffState::default(),
            diff_note: String::new(),
            mcp_tools: Vec::new(),
            // MCP command string that mcp_tools was listed for (desktop).
            mcp_listed_for: String::new(),
            pending_mcp: None,
            command_out: String::new(),
            composer: TextEdit::new(""),
            thread_title: TextEdit::new(thread_title),
            agent_name: TextEdit::new(agent_name),
            skill_name: TextEdit::new(
                skill
                    .as_ref()
                    .map(|skill| skill.name.as_str())
                    .unwrap_or(""),
            ),
            skill_body: TextEdit::new(
                skill
                    .as_ref()
                    .map(|skill| skill.body.as_str())
                    .unwrap_or(""),
            ),
            skill_import: TextEdit::new("owner/repo/SKILL.md"),
            memory_title: TextEdit::new(
                memory
                    .as_ref()
                    .map(|memory| memory.title.as_str())
                    .unwrap_or(""),
            ),
            memory_body: TextEdit::new(
                memory
                    .as_ref()
                    .map(|memory| memory.body.as_str())
                    .unwrap_or(""),
            ),
            memory_tags: TextEdit::new(
                memory
                    .as_ref()
                    .map(|memory| memory.tags.join(", "))
                    .unwrap_or_default(),
            ),
            agent_memory_scope: TextEdit::new(agent_memory_scope),
            note_title: TextEdit::new(note.as_ref().map(|note| note.title.as_str()).unwrap_or("")),
            note_body: TextEdit::new(note.as_ref().map(|note| note.body.as_str()).unwrap_or("")),
            task_title: TextEdit::new(task.as_ref().map(|task| task.title.as_str()).unwrap_or("")),
            project_name: TextEdit::new(
                project
                    .as_ref()
                    .map(|project| project.name.as_str())
                    .unwrap_or(""),
            ),
            project_path: TextEdit::new(
                project
                    .as_ref()
                    .map(|project| project.path.as_str())
                    .unwrap_or(""),
            ),
            provider_base: TextEdit::new(settings.provider_base),
            provider_model: TextEdit::new(settings.provider_model),
            litert_model_path: TextEdit::new(settings.litert_model_path),
            agent_base: TextEdit::new(agent_base),
            agent_model: TextEdit::new(agent_model),
            agent_system: TextEdit::new(agent_system),
            api_key: TextEdit::new(secrets.api_key),
            sync_url: TextEdit::new(settings.sync_url),
            sync_bearer: TextEdit::new(secrets.sync_bearer),
            sync_pass: TextEdit::new(secrets.sync_passphrase),
            device_name: TextEdit::new(settings.device_name),
            telegram_token: TextEdit::new(secrets.telegram_token),
            mcp_command: TextEdit::new(settings.mcp_command),
            mcp_args: TextEdit::new("{}"),
            command: TextEdit::new(""),
            bundle: TextEdit::new(""),
            whatsapp_qr: wa.qr,
            whatsapp_notice: wa.notice,
        };
        workers::publish(&state);
        state
    }

    pub fn active_agent_name(&self) -> String {
        self.world
            .agents
            .iter()
            .find(|agent| agent.id == self.world.settings.active_agent_id)
            .map(|agent| agent.name.clone())
            .unwrap_or_else(|| "No agent".into())
    }
}

pub fn launch(size: (f32, f32)) {
    let application = rune::App::new(AppSpec::new(TITLE, size, State::open, view::view));
    #[cfg(not(target_arch = "wasm32"))]
    workers::spawn(application.handle());
    application.run();
}

pub fn desktop_spec() -> AppSpec<State> {
    AppSpec::new(TITLE, (1100.0, 760.0), State::open, view::view)
}

#[cfg(target_os = "android")]
pub fn start() {
    launch((390.0, 844.0));
}

#[cfg(target_os = "android")]
rune::android_main!(start);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions;
    use rune::{Env, Runtime};
    use std::sync::Once;

    static TEST_HOME: Once = Once::new();

    fn ensure_test_home() {
        TEST_HOME.call_once(runemate_core::install_test_data_dir);
    }

    fn runtime() -> Runtime<State> {
        ensure_test_home();
        Runtime::new(
            State::default(),
            view::view,
            (1100.0, 760.0),
            Env::new(true, 2.0),
        )
    }

    fn narrow_runtime() -> Runtime<State> {
        ensure_test_home();
        Runtime::new(
            State::default(),
            view::view,
            (390.0, 844.0),
            Env::new(true, 2.0),
        )
    }

    #[test]
    fn workspace_shows_an_empty_thread_and_widgets() {
        let mut rt = runtime();
        rt.frame(0.0);
        assert!(rt.find("toolbar").is_some());
        assert!(rt.find("sidebar").is_some());
        assert!(rt.find("content").is_some());
        assert!(rt.find("workspace").is_some());
        for key in [
            "workspace-widgets",
            "workspace-agent",
            "workspace-threads",
            "workspace-chat",
            "empty-thread",
            "widget-agent",
            "agent-item-0",
            "new-agent",
            "agent-name",
            "rename-agent",
            "agent-system",
            "save-agent-system",
            "thread-item-0",
            "new-thread",
            "thread-title",
            "rename-thread",
            "composer",
            "send",
        ] {
            assert!(rt.find(key).is_some(), "missing {key}");
        }
        assert!(rt.find("nav-toggle").is_none());
    }

    #[test]
    fn workspace_creates_and_archives_threads() {
        let mut rt = runtime();
        rt.frame(0.0);
        assert!(rt.find("thread-item-0").is_some());
        assert!(rt.find("archive-thread-0").is_some());
        tap(&mut rt, "new-thread");
        let mut active = String::new();
        let mut open_count = 0usize;
        rt.update(|state, _| {
            active = state.world.settings.active_thread_id.clone();
            open_count = state
                .world
                .threads
                .iter()
                .filter(|thread| !thread.archived)
                .count();
        });
        assert!(active.starts_with("thread-"));
        assert_eq!(open_count, 2);
        rt.frame(0.0);
        assert!(rt.find("thread-item-1").is_some());
        // Archive the new active thread (index 1 after Today).
        tap(&mut rt, "archive-thread-1");
        let mut archived = false;
        let mut restored_active = String::new();
        rt.update(|state, _| {
            archived = state
                .world
                .threads
                .iter()
                .any(|thread| thread.id.starts_with("thread-") && thread.archived);
            restored_active = state.world.settings.active_thread_id.clone();
            open_count = state
                .world
                .threads
                .iter()
                .filter(|thread| !thread.archived)
                .count();
        });
        assert!(archived);
        assert_eq!(restored_active, "today");
        assert_eq!(open_count, 1);
        rt.frame(0.0);
        assert!(rt.find("restore-thread-0").is_some());
        tap(&mut rt, "restore-thread-0");
        rt.update(|state, _| {
            active = state.world.settings.active_thread_id.clone();
            open_count = state
                .world
                .threads
                .iter()
                .filter(|thread| !thread.archived)
                .count();
            archived = state
                .world
                .threads
                .iter()
                .any(|thread| thread.id == active && thread.archived);
        });
        assert!(active.starts_with("thread-"));
        assert_eq!(open_count, 2);
        assert!(!archived);
    }

    #[test]
    fn workspace_agent_picker_marks_creates_and_renames() {
        let mut rt = runtime();
        rt.frame(0.0);
        assert!(rt.find("agent-item-0").is_some());
        assert!(rt.find("new-agent").is_some());
        assert!(rt.find("agent-name").is_some());
        assert!(rt.find("rename-agent").is_some());
        rt.update(|state, _| {
            assert_eq!(state.agent_name.text, "Mate");
            assert_eq!(state.world.settings.active_agent_id, "mate");
        });
        tap(&mut rt, "new-agent");
        let mut active = String::new();
        let mut name = String::new();
        let mut count = 0usize;
        rt.update(|state, _| {
            active = state.world.settings.active_agent_id.clone();
            name = state.agent_name.text.clone();
            count = state.world.agents.len();
        });
        assert!(active.starts_with("agent-"));
        assert_eq!(name, "New agent");
        assert_eq!(count, 2);
        rt.frame(0.0);
        assert!(rt.find("agent-item-1").is_some());
        rt.update(|state, _| {
            state.agent_name = rune::TextEdit::new("Research");
            actions::rename_agent(state);
        });
        rt.update(|state, _| {
            name = state
                .world
                .agents
                .iter()
                .find(|agent| agent.id == state.world.settings.active_agent_id)
                .map(|agent| agent.name.clone())
                .unwrap_or_default();
            active = state.agent_name.text.clone();
        });
        assert_eq!(name, "Research");
        assert_eq!(active, "Research");
        tap(&mut rt, "agent-item-0");
        rt.update(|state, _| {
            active = state.world.settings.active_agent_id.clone();
            name = state.agent_name.text.clone();
        });
        assert_eq!(active, "mate");
        assert_eq!(name, "Mate");
    }

    #[test]
    fn workspace_edits_the_active_agent_system_prompt() {
        let mut rt = runtime();
        rt.frame(0.0);
        assert!(rt.find("agent-system").is_some());
        assert!(rt.find("save-agent-system").is_some());
        let mut system = String::new();
        rt.update(|state, _| {
            system = state.agent_system.text.clone();
            assert!(system.contains("Mate"));
            state.agent_system = rune::TextEdit::new("You are a terse research clerk.");
            actions::save_agent_system(state);
        });
        rt.update(|state, _| {
            system = state
                .world
                .agents
                .iter()
                .find(|agent| agent.id == state.world.settings.active_agent_id)
                .map(|agent| agent.system.clone())
                .unwrap_or_default();
            assert_eq!(state.agent_system.text, "You are a terse research clerk.");
        });
        assert_eq!(system, "You are a terse research clerk.");
        tap(&mut rt, "new-agent");
        rt.update(|state, _| {
            system = state.agent_system.text.clone();
        });
        assert_eq!(system, "You are a focused helper inside RuneMate.");
        tap(&mut rt, "agent-item-0");
        rt.update(|state, _| {
            system = state.agent_system.text.clone();
        });
        assert_eq!(system, "You are a terse research clerk.");
    }

    #[test]
    fn workspace_renames_the_active_thread() {
        let mut rt = runtime();
        rt.frame(0.0);
        assert!(rt.find("thread-title").is_some());
        assert!(rt.find("rename-thread").is_some());
        rt.update(|state, _| {
            assert_eq!(state.thread_title.text, "Today");
            state.thread_title = rune::TextEdit::new("Morning focus");
            actions::rename_thread(state);
        });
        let mut title = String::new();
        let mut field = String::new();
        rt.update(|state, _| {
            title = state
                .world
                .threads
                .iter()
                .find(|thread| thread.id == state.world.settings.active_thread_id)
                .map(|thread| thread.title.clone())
                .unwrap_or_default();
            field = state.thread_title.text.clone();
        });
        assert_eq!(title, "Morning focus");
        assert_eq!(field, "Morning focus");
        tap(&mut rt, "new-thread");
        rt.update(|state, _| {
            field = state.thread_title.text.clone();
            state.thread_title = rune::TextEdit::new("  ");
            actions::rename_thread(state);
        });
        assert_eq!(field, "Thread 2");
        rt.update(|state, _| {
            title = state
                .world
                .threads
                .iter()
                .find(|thread| thread.id == state.world.settings.active_thread_id)
                .map(|thread| thread.title.clone())
                .unwrap_or_default();
            field = state.thread_title.text.clone();
        });
        assert_eq!(title, "Untitled");
        assert_eq!(field, "Untitled");
    }

    #[test]
    fn narrow_shell_collapses_sidebar_into_nav_sheet() {
        let mut rt = narrow_runtime();
        rt.frame(0.0);
        assert!(rt.find("sidebar").is_none());
        assert!(rt.find("content").is_some());
        assert!(rt.find("nav-toggle").is_some());
        assert!(rt.find("nav-workspace").is_none());
        tap(&mut rt, "nav-toggle");
        assert!(rt.find("nav-workspace").is_some());
        assert!(rt.find("nav-sheet").is_some());
        assert!(rt.find("content").is_none());
        tap(&mut rt, "nav-workspace");
        assert!(rt.find("workspace").is_some());
        assert!(rt.find("sidebar").is_none());
        assert!(rt.find("content").is_some());
        assert!(rt.find("nav-sheet").is_none());
    }

    #[test]
    fn navigation_opens_notes_projects_and_settings() {
        let mut rt = runtime();
        rt.frame(0.0);
        tap(&mut rt, "nav-notes");
        assert!(rt.find("notes").is_some());
        tap(&mut rt, "nav-projects");
        assert!(rt.find("projects").is_some());
        assert!(rt.find("diff").is_some());
        tap(&mut rt, "nav-settings");
        assert!(rt.find("settings").is_some());
        tap(&mut rt, "nav-tasks");
        assert!(rt.find("tasks").is_some());
    }

    #[test]
    fn notes_page_opens_edits_and_clears_for_new() {
        let mut rt = runtime();
        rt.frame(0.0);
        rt.update(|state, _| {
            state.log.append(
                runemate_core::NOTE,
                runemate_core::to_json(&runemate_core::Note {
                    id: "n-plan".into(),
                    title: "Plan".into(),
                    body: "# Plan\n\nShip the notes UX.".into(),
                }),
            );
            state.log.append(
                runemate_core::NOTE,
                runemate_core::to_json(&runemate_core::Note {
                    id: "n-ideas".into(),
                    title: "Ideas".into(),
                    body: "Try a blank New note.".into(),
                }),
            );
            state.world = state.log.world();
        });
        tap(&mut rt, "nav-notes");
        assert!(rt.find("notes").is_some());
        // Bootstrap seeds Welcome; seeded notes follow it.
        assert!(rt.find("note-item-0").is_some());
        assert!(rt.find("note-item-2").is_some());
        assert!(rt.find("note-editor").is_some());
        assert!(rt.find("note-preview").is_some());
        assert!(rt.find("new-note").is_some());
        tap(&mut rt, "note-item-2");
        let mut active = String::new();
        let mut body = String::new();
        rt.update(|state, _| {
            active = state.world.settings.active_note_id.clone();
            body = state.note_body.text.clone();
        });
        assert_eq!(active, "n-ideas");
        assert_eq!(body, "Try a blank New note.");
        tap(&mut rt, "new-note");
        rt.update(|state, _| {
            active = state.world.settings.active_note_id.clone();
            body = state.note_body.text.clone();
        });
        assert!(active.is_empty());
        assert!(body.is_empty());
        rt.update(|state, _| {
            state.note_title = rune::TextEdit::new("Draft");
            state.note_body = rune::TextEdit::new("Fresh body");
            actions::save_note(state);
        });
        let mut saved_id = String::new();
        let mut saved_body = String::new();
        rt.update(|state, _| {
            saved_id = state.world.settings.active_note_id.clone();
            saved_body = state
                .world
                .notes
                .iter()
                .find(|note| note.id == saved_id)
                .map(|note| note.body.clone())
                .unwrap_or_default();
        });
        assert!(saved_id.starts_with("note-"));
        assert_eq!(saved_body, "Fresh body");
    }

    #[test]
    fn tasks_page_opens_edits_toggles_and_clears_for_new() {
        let mut rt = runtime();
        rt.frame(0.0);
        rt.update(|state, _| {
            state.log.append(
                runemate_core::TASK,
                runemate_core::to_json(&runemate_core::Task {
                    id: "t-draft".into(),
                    title: "Draft the weekly note".into(),
                    done: false,
                }),
            );
            state.log.append(
                runemate_core::TASK,
                runemate_core::to_json(&runemate_core::Task {
                    id: "t-ship".into(),
                    title: "Ship tasks UX".into(),
                    done: false,
                }),
            );
            state.world = state.log.world();
        });
        tap(&mut rt, "nav-tasks");
        assert!(rt.find("tasks").is_some());
        assert!(rt.find("task-item-0").is_some());
        assert!(rt.find("task-item-1").is_some());
        assert!(rt.find("task-title").is_some());
        assert!(rt.find("save-task").is_some());
        assert!(rt.find("new-task").is_some());
        assert!(rt.find("toggle-task-1").is_some());
        tap(&mut rt, "task-item-1");
        let mut active = String::new();
        let mut title = String::new();
        rt.update(|state, _| {
            active = state.world.settings.active_task_id.clone();
            title = state.task_title.text.clone();
        });
        assert_eq!(active, "t-ship");
        assert_eq!(title, "Ship tasks UX");
        rt.update(|state, _| {
            state.task_title = rune::TextEdit::new("Ship tasks UX polish");
            actions::save_task(state);
        });
        rt.update(|state, _| {
            title = state
                .world
                .tasks
                .iter()
                .find(|task| task.id == "t-ship")
                .map(|task| task.title.clone())
                .unwrap_or_default();
            active = state.task_title.text.clone();
        });
        assert_eq!(title, "Ship tasks UX polish");
        assert_eq!(active, "Ship tasks UX polish");
        tap(&mut rt, "toggle-task-1");
        let mut done = false;
        rt.update(|state, _| {
            done = state
                .world
                .tasks
                .iter()
                .find(|task| task.id == "t-ship")
                .map(|task| task.done)
                .unwrap_or(false);
        });
        assert!(done);
        tap(&mut rt, "new-task");
        rt.update(|state, _| {
            active = state.world.settings.active_task_id.clone();
            title = state.task_title.text.clone();
            state.task_title = rune::TextEdit::new("  ");
            actions::save_task(state);
        });
        assert!(active.is_empty());
        assert!(title.is_empty());
        rt.update(|state, _| {
            active = state.world.settings.active_task_id.clone();
            title = state
                .world
                .tasks
                .iter()
                .find(|task| task.id == active)
                .map(|task| task.title.clone())
                .unwrap_or_default();
        });
        assert!(active.starts_with("task-"));
        assert_eq!(title, "Untitled");
    }

    #[test]
    fn projects_page_opens_edits_and_clears_for_new() {
        let mut rt = runtime();
        rt.frame(0.0);
        rt.update(|state, _| {
            state.log.append(
                runemate_core::PROJECT,
                runemate_core::to_json(&runemate_core::Project {
                    id: "p-notes".into(),
                    name: "notes".into(),
                    path: "/tmp/notes".into(),
                }),
            );
            state.log.append(
                runemate_core::PROJECT,
                runemate_core::to_json(&runemate_core::Project {
                    id: "p-app".into(),
                    name: "app".into(),
                    path: "/tmp/app".into(),
                }),
            );
            state.world = state.log.world();
        });
        tap(&mut rt, "nav-projects");
        assert!(rt.find("projects").is_some());
        assert!(rt.find("project-item-0").is_some());
        assert!(rt.find("project-item-1").is_some());
        assert!(rt.find("project-name").is_some());
        assert!(rt.find("project-path").is_some());
        assert!(rt.find("save-project").is_some());
        assert!(rt.find("new-project").is_some());
        tap(&mut rt, "project-item-1");
        let mut active = String::new();
        let mut name = String::new();
        let mut path = String::new();
        rt.update(|state, _| {
            active = state.world.settings.active_project_id.clone();
            name = state.project_name.text.clone();
            path = state.project_path.text.clone();
        });
        assert_eq!(active, "p-app");
        assert_eq!(name, "app");
        assert_eq!(path, "/tmp/app");
        rt.update(|state, _| {
            state.project_name = rune::TextEdit::new("RuneMate");
            state.project_path = rune::TextEdit::new("/workspace");
            actions::save_project(state);
        });
        rt.update(|state, _| {
            name = state
                .world
                .projects
                .iter()
                .find(|project| project.id == "p-app")
                .map(|project| project.name.clone())
                .unwrap_or_default();
            path = state
                .world
                .projects
                .iter()
                .find(|project| project.id == "p-app")
                .map(|project| project.path.clone())
                .unwrap_or_default();
            active = state.project_name.text.clone();
        });
        assert_eq!(name, "RuneMate");
        assert_eq!(path, "/workspace");
        assert_eq!(active, "RuneMate");
        tap(&mut rt, "new-project");
        rt.update(|state, _| {
            active = state.world.settings.active_project_id.clone();
            name = state.project_name.text.clone();
            path = state.project_path.text.clone();
            state.project_name = rune::TextEdit::new("  ");
            state.project_path = rune::TextEdit::new("/tmp/blank");
            actions::save_project(state);
        });
        assert!(active.is_empty());
        assert!(name.is_empty());
        assert!(path.is_empty());
        rt.update(|state, _| {
            active = state.world.settings.active_project_id.clone();
            name = state
                .world
                .projects
                .iter()
                .find(|project| project.id == active)
                .map(|project| project.name.clone())
                .unwrap_or_default();
            path = state.project_path.text.clone();
        });
        assert!(active.starts_with("project-"));
        assert_eq!(name, "Untitled");
        assert_eq!(path, "/tmp/blank");
    }

    #[test]
    fn projects_lists_git_files_and_marks_the_selection() {
        let mut rt = runtime();
        rt.frame(0.0);
        tap(&mut rt, "nav-projects");
        assert!(rt.find("projects").is_some());
        assert!(rt.find("git-file-0").is_none());
        rt.update(|state, _| {
            state.git = runemate_core::parse_porcelain(
                "## main\n M src/lib.rs\n?? new.txt\n",
            );
            state.selected_git_file = "src/lib.rs".into();
        });
        rt.frame(0.0);
        assert!(rt.find("git-file-0").is_some());
        assert!(rt.find("git-file-1").is_some());
        tap(&mut rt, "git-file-1");
        let mut selected = String::new();
        rt.update(|state, _| selected = state.selected_git_file.clone());
        assert_eq!(selected, "new.txt");
        rt.update(|state, _| {
            actions::finish_git(
                state,
                Ok(state.git.clone()),
                Ok(String::new()),
                "new.txt".into(),
            );
        });
        rt.frame(0.0);
        assert!(rt.find("git-file-1").is_some());
        let mut note = String::new();
        let mut viewing = String::new();
        rt.update(|state, _| {
            note = state.diff_note.clone();
            viewing = state.selected_git_file.clone();
        });
        assert_eq!(viewing, "new.txt");
        assert_eq!(note, "Working tree matches HEAD.");
    }

    #[test]
    fn memory_page_opens_edits_and_saves_agent_scope() {
        let mut rt = runtime();
        rt.frame(0.0);
        rt.update(|state, _| {
            state.log.append(
                runemate_core::MEMORY,
                runemate_core::to_json(&runemate_core::MemoryNote {
                    id: "m-rust".into(),
                    title: "Rust".into(),
                    body: "Prefer idiomatic Rust.".into(),
                    tags: vec!["rust".into()],
                }),
            );
            state.log.append(
                runemate_core::MEMORY,
                runemate_core::to_json(&runemate_core::MemoryNote {
                    id: "m-writing".into(),
                    title: "Writing".into(),
                    body: "Keep prose short.".into(),
                    tags: vec!["writing".into()],
                }),
            );
            state.world = state.log.world();
        });
        tap(&mut rt, "nav-memory");
        assert!(rt.find("memory").is_some());
        assert!(rt.find("memory-item-0").is_some());
        assert!(rt.find("agent-memory-scope").is_some());
        tap(&mut rt, "memory-item-1");
        let mut active = String::new();
        let mut body = String::new();
        let mut tags = String::new();
        rt.update(|state, _| {
            active = state.world.settings.active_memory_id.clone();
            body = state.memory_body.text.clone();
            tags = state.memory_tags.text.clone();
        });
        assert_eq!(active, "m-writing");
        assert_eq!(body, "Keep prose short.");
        assert_eq!(tags, "writing");
        tap(&mut rt, "new-memory");
        rt.update(|state, _| {
            active = state.world.settings.active_memory_id.clone();
            body = state.memory_body.text.clone();
        });
        assert!(active.is_empty());
        assert!(body.is_empty());
        rt.update(|state, _| {
            state.agent_memory_scope = rune::TextEdit::new("rust");
            actions::set_agent_memory_scope(state);
        });
        let mut scope = String::new();
        rt.update(|state, _| {
            scope = state
                .world
                .agents
                .iter()
                .find(|agent| agent.id == state.world.settings.active_agent_id)
                .map(|agent| agent.memory_scope.clone())
                .unwrap_or_default();
        });
        assert_eq!(scope, "rust");
    }

    #[test]
    fn skills_page_opens_and_toggles_attach_on_the_active_agent() {
        let mut rt = runtime();
        rt.frame(0.0);
        rt.update(|state, _| {
            state.log.append(
                runemate_core::SKILL,
                runemate_core::to_json(&runemate_core::Skill {
                    id: "ship".into(),
                    name: "Ship".into(),
                    body: "Ship small patches.".into(),
                    source: "local".into(),
                }),
            );
            state.log.append(
                runemate_core::SKILL,
                runemate_core::to_json(&runemate_core::Skill {
                    id: "review".into(),
                    name: "Review".into(),
                    body: "Review diffs carefully.".into(),
                    source: "local".into(),
                }),
            );
            state.world = state.log.world();
        });
        tap(&mut rt, "nav-skills");
        assert!(rt.find("skills").is_some());
        assert!(rt.find("skill-item-0").is_some());
        assert!(rt.find("skill-attach-0").is_some());
        tap(&mut rt, "skill-item-1");
        let mut active = String::new();
        let mut body = String::new();
        rt.update(|state, _| {
            active = state.world.settings.active_skill_id.clone();
            body = state.skill_body.text.clone();
        });
        assert_eq!(active, "review");
        assert_eq!(body, "Review diffs carefully.");
        tap(&mut rt, "skill-attach-1");
        let mut attached = Vec::new();
        rt.update(|state, _| {
            attached = state
                .world
                .agents
                .iter()
                .find(|agent| agent.id == state.world.settings.active_agent_id)
                .map(|agent| agent.skill_ids.clone())
                .unwrap_or_default();
        });
        assert!(attached.iter().any(|id| id == "review"));
        tap(&mut rt, "skill-attach-1");
        rt.update(|state, _| {
            attached = state
                .world
                .agents
                .iter()
                .find(|agent| agent.id == state.world.settings.active_agent_id)
                .map(|agent| agent.skill_ids.clone())
                .unwrap_or_default();
        });
        assert!(!attached.iter().any(|id| id == "review"));
        tap(&mut rt, "new-skill");
        rt.update(|state, _| {
            active = state.world.settings.active_skill_id.clone();
            body = state.skill_body.text.clone();
        });
        assert!(active.is_empty());
        assert!(body.is_empty());
    }

    #[test]
    fn mcp_approval_toolbar_approves_and_denies_pending_tools() {
        let mut rt = runtime();
        rt.frame(0.0);
        assert!(rt.find("mcp-approve").is_none());
        rt.update(|state, _| {
            actions::request_mcp_approval(
                state,
                "echo".into(),
                r#"{"message":"hi"}"#.into(),
            );
        });
        rt.frame(0.0);
        assert!(rt.find("mcp-pending").is_some());
        assert!(rt.find("mcp-approve").is_some());
        assert!(rt.find("mcp-deny").is_some());
        tap(&mut rt, "mcp-approve");
        let mut pending = true;
        let mut status = String::new();
        rt.update(|state, _| {
            pending = state.pending_mcp.is_some();
            status = state.status.clone();
        });
        assert!(!pending);
        assert_eq!(status, "Running MCP tool");
        rt.update(|state, _| {
            actions::request_mcp_approval(state, "echo".into(), "{}".into());
        });
        rt.frame(0.0);
        tap(&mut rt, "mcp-deny");
        rt.update(|state, _| {
            pending = state.pending_mcp.is_some();
            status = state.status.clone();
        });
        assert!(!pending);
        assert_eq!(status, "MCP tool denied");
        tap(&mut rt, "nav-settings");
        assert!(rt.find("mcp-require-approval").is_some());
        let mut require = false;
        rt.update(|state, _| {
            require = state.world.settings.mcp_require_approval;
            actions::toggle_mcp_require_approval(state);
        });
        assert!(require);
        rt.update(|state, _| require = state.world.settings.mcp_require_approval);
        assert!(!require);
    }

    #[test]
    fn ensure_mcp_tools_clears_cache_when_command_empty() {
        let mut rt = runtime();
        rt.frame(0.0);
        rt.update(|state, _| {
            let mut schema = std::collections::BTreeMap::new();
            schema.insert("type".to_string(), "object".to_string());
            actions::finish_mcp_list(
                state,
                Ok(vec![runemate_core::McpTool {
                    name: "echo".into(),
                    description: "Echo".into(),
                    schema: runemate_core::to_json(&schema),
                }]),
            );
            state.mcp_listed_for = "npx fake".into();
            state.mcp_command = rune::TextEdit::new("");
            state.world.settings.mcp_command.clear();
            actions::ensure_mcp_tools(state);
        });
        let mut tools = 0;
        let mut listed = String::new();
        rt.update(|state, _| {
            tools = state.mcp_tools.len();
            listed = state.mcp_listed_for.clone();
        });
        assert_eq!(tools, 0);
        assert!(listed.is_empty());
    }

    #[test]
    fn traces_page_shows_only_the_active_thread() {
        let mut rt = runtime();
        rt.frame(0.0);
        let mut active = String::new();
        rt.update(|state, _| {
            active = state.world.settings.active_thread_id.clone();
            state.log.append(
                runemate_core::TRACE,
                runemate_core::to_json(&runemate_core::Trace {
                    id: "trace-other".into(),
                    thread_id: "other-thread".into(),
                    title: "other round".into(),
                    detail: "hidden".into(),
                    level: "info".into(),
                    hidden: false,
                }),
            );
            state.log.append(
                runemate_core::TRACE,
                runemate_core::to_json(&runemate_core::Trace {
                    id: "trace-active".into(),
                    thread_id: active.clone(),
                    title: "active round".into(),
                    detail: "visible".into(),
                    level: "info".into(),
                    hidden: false,
                }),
            );
            state.world = state.log.world();
        });
        tap(&mut rt, "nav-traces");
        assert!(rt.find("traces").is_some());
        assert!(rt.find("traces-log").is_some());
        assert!(rt.find("traces-terminal").is_some());
        assert!(rt.find("clear-traces").is_some());
        assert!(rt.find("trace-item-0").is_some());
        assert!(rt.find("trace-item-1").is_none());
        let mut titles = Vec::new();
        rt.update(|state, _| {
            let thread = state.world.settings.active_thread_id.clone();
            titles = state
                .world
                .traces
                .iter()
                .filter(|trace| trace.thread_id == thread && !trace.hidden)
                .map(|trace| trace.title.clone())
                .collect();
        });
        assert_eq!(titles, vec!["active round".to_string()]);
    }

    #[test]
    fn traces_page_clears_active_thread_only() {
        let mut rt = runtime();
        rt.frame(0.0);
        let mut active = String::new();
        rt.update(|state, _| {
            active = state.world.settings.active_thread_id.clone();
            state.log.append(
                runemate_core::TRACE,
                runemate_core::to_json(&runemate_core::Trace {
                    id: "trace-keep".into(),
                    thread_id: "other-thread".into(),
                    title: "other round".into(),
                    detail: "keep".into(),
                    level: "info".into(),
                    hidden: false,
                }),
            );
            state.log.append(
                runemate_core::TRACE,
                runemate_core::to_json(&runemate_core::Trace {
                    id: "trace-clear".into(),
                    thread_id: active.clone(),
                    title: "active round".into(),
                    detail: "clear me".into(),
                    level: "error".into(),
                    hidden: false,
                }),
            );
            state.world = state.log.world();
        });
        tap(&mut rt, "nav-traces");
        assert!(rt.find("trace-item-0").is_some());
        tap(&mut rt, "clear-traces");
        assert!(rt.find("trace-item-0").is_none());
        let mut active_hidden = false;
        let mut other_hidden = true;
        let mut status = String::new();
        rt.update(|state, _| {
            status = state.status.clone();
            active_hidden = state
                .world
                .traces
                .iter()
                .find(|trace| trace.id == "trace-clear")
                .map(|trace| trace.hidden)
                .unwrap_or(false);
            other_hidden = state
                .world
                .traces
                .iter()
                .find(|trace| trace.id == "trace-keep")
                .map(|trace| trace.hidden)
                .unwrap_or(true);
        });
        assert_eq!(status, "Traces cleared");
        assert!(active_hidden);
        assert!(!other_hidden);
    }

    #[test]
    fn channel_reply_records_tool_traces() {
        let mut rt = runtime();
        rt.frame(0.0);
        let mut thread = String::new();
        rt.update(|state, _| {
            thread = state.world.settings.active_thread_id.clone();
            actions::record_channel(
                state,
                &thread,
                "Telegram 42",
                "status?",
                "all clear",
                vec![
                    runemate_core::TurnTrace {
                        title: "model round 1".into(),
                        detail: "1 tool call(s)".into(),
                        level: "info".into(),
                    },
                    runemate_core::TurnTrace {
                        title: "tool echo".into(),
                        detail: "pong".into(),
                        level: "info".into(),
                    },
                ],
            );
        });
        let mut titles = Vec::new();
        rt.update(|state, _| {
            titles = state
                .world
                .traces
                .iter()
                .map(|trace| trace.title.clone())
                .collect();
        });
        assert!(titles.iter().any(|title| title == "Telegram 42"));
        assert!(titles.iter().any(|title| title == "model round 1"));
        assert!(titles.iter().any(|title| title == "tool echo"));
    }

    #[test]
    fn settings_page_sections_presets_and_saves() {
        let mut rt = runtime();
        rt.frame(0.0);
        tap(&mut rt, "nav-settings");
        for key in [
            "settings-device",
            "settings-provider",
            "settings-active-agent",
            "settings-widgets",
            "settings-sync",
            "settings-backup",
            "settings-channels",
            "settings-mcp",
            "device-name",
            "save-settings",
            "save-settings-bottom",
            "preset-ollama",
            "provider-model",
            "agent-model",
            "save-agent-provider",
            "widget-toggle-summary",
            "sync-url",
            "telegram-token",
            "wa-link",
        ] {
            assert!(rt.find(key).is_some(), "missing {key}");
        }
        rt.update(|state, _| {
            assert_eq!(state.world.settings.provider_preset, "ollama");
            state.device_name = rune::TextEdit::new("desk-one");
            state.agent_base = rune::TextEdit::new("http://127.0.0.1:1234/v1");
            state.agent_model = rune::TextEdit::new("local-model");
            actions::save_settings(state);
            actions::set_agent_provider(state);
        });
        let mut device = String::new();
        let mut agent_base = String::new();
        let mut agent_model = String::new();
        rt.update(|state, _| {
            device = state.world.settings.device_name.clone();
            let agent = state
                .world
                .agents
                .iter()
                .find(|agent| agent.id == state.world.settings.active_agent_id)
                .cloned();
            agent_base = agent
                .as_ref()
                .map(|agent| agent.provider_base.clone())
                .unwrap_or_default();
            agent_model = agent
                .as_ref()
                .map(|agent| agent.model.clone())
                .unwrap_or_default();
        });
        assert_eq!(device, "desk-one");
        assert_eq!(agent_base, "http://127.0.0.1:1234/v1");
        assert_eq!(agent_model, "local-model");
        tap(&mut rt, "preset-openai");
        let mut preset = String::new();
        rt.update(|state, _| {
            preset = state.world.settings.provider_preset.clone();
        });
        assert_eq!(preset, "openai");
        rt.frame(0.0);
        assert!(rt.find("preset-openai").is_some());
    }

    #[test]
    fn settings_default_whatsapp_qr_is_empty() {
        let mut rt = runtime();
        rt.frame(0.0);
        tap(&mut rt, "nav-settings");
        assert!(rt.find("wa-qr").is_some());
        assert!(rt.find("wa-qr-matrix").is_none());
        let mut qr = String::new();
        rt.update(|state, _| qr = state.whatsapp_qr.clone());
        assert!(qr.is_empty());
    }

    #[test]
    fn settings_shows_live_whatsapp_qr_after_session_apply() {
        let mut rt = runtime();
        rt.frame(0.0);
        tap(&mut rt, "nav-settings");
        assert!(rt.find("settings-channels").is_some());
        assert!(rt.find("wa-qr").is_some());
        assert!(rt.find("wa-qr-matrix").is_none());
        rt.update(|state, _| {
            actions::apply_whatsapp_session(
                state,
                runemate_core::WhatsAppSession {
                    linked: false,
                    qr: "2@bridge-live-qr-payload,abcdefghijklmnopqrstuvwxyz".into(),
                    pairing_code: String::new(),
                    notice: "Scan this QR in WhatsApp → Linked devices. Personal number only."
                        .into(),
                },
            );
        });
        rt.frame(0.0);
        assert!(rt.find("wa-qr").is_some());
        assert!(rt.find("wa-qr-matrix").is_some());
        let mut payload = String::new();
        rt.update(|state, _| payload = state.whatsapp_qr.clone());
        assert!(payload.starts_with("2@bridge-live-qr-payload"));
    }

    fn tap(rt: &mut Runtime<State>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
    }
}
