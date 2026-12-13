//! Domain records and the fold from the event log into the current world.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const AGENT: &str = "agent.upsert";
pub const THREAD: &str = "thread.upsert";
pub const MESSAGE: &str = "message.append";
pub const SKILL: &str = "skill.upsert";
pub const MEMORY: &str = "memory.upsert";
pub const NOTE: &str = "note.upsert";
pub const TASK: &str = "task.upsert";
pub const PROJECT: &str = "project.upsert";
pub const TRACE: &str = "trace.append";
pub const SETTINGS: &str = "settings.patch";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Event {
    pub id: String,
    pub device_id: String,
    pub lamport: u64,
    pub kind: String,
    pub payload: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub system: String,
    pub model: String,
    /// Empty means the global Settings provider_base.
    #[serde(default)]
    pub provider_base: String,
    pub skill_ids: Vec<String>,
    pub memory_scope: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Thread {
    pub id: String,
    pub agent_id: String,
    pub title: String,
    /// Soft-hide from the workspace picker; messages and traces stay in the log.
    #[serde(default)]
    pub archived: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Message {
    pub id: String,
    pub thread_id: String,
    pub role: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub body: String,
    pub source: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MemoryNote {
    pub id: String,
    pub title: String,
    pub body: String,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Note {
    pub id: String,
    pub title: String,
    pub body: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub done: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub path: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Trace {
    pub id: String,
    pub thread_id: String,
    pub title: String,
    pub detail: String,
    pub level: String,
    /// Soft-hide from the Traces page and daily summary; stays in the event log.
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Settings {
    pub device_name: String,
    pub show_tasks: bool,
    pub show_summary: bool,
    pub show_sync: bool,
    pub show_agent: bool,
    pub provider_preset: String,
    pub provider_base: String,
    pub provider_model: String,
    /// On-disk LiteRT model path. Not a secret and never written as an event payload of its own.
    #[serde(default)]
    pub litert_model_path: String,
    pub sync_url: String,
    pub telegram_agent_id: String,
    pub mcp_command: String,
    /// When true (default), in-app chat waits for Approve/Deny before each MCP tool call.
    /// Channel replies (Telegram / WhatsApp) never prompt; they deny tools while this is on.
    #[serde(default = "default_true")]
    pub mcp_require_approval: bool,
    pub active_agent_id: String,
    pub active_thread_id: String,
    pub active_project_id: String,
    pub active_note_id: String,
    pub active_skill_id: String,
    #[serde(default)]
    pub active_memory_id: String,
    #[serde(default)]
    pub active_task_id: String,
    pub last_summary: String,
}

impl Settings {
    pub fn fresh(agent_id: &str, thread_id: &str) -> Self {
        let (base, model) = preset("ollama");
        Self {
            device_name: "This device".into(),
            show_tasks: true,
            show_summary: true,
            show_sync: true,
            show_agent: true,
            provider_preset: "ollama".into(),
            provider_base: base.into(),
            provider_model: model.into(),
            litert_model_path: String::new(),
            sync_url: String::new(),
            telegram_agent_id: agent_id.into(),
            mcp_command: String::new(),
            mcp_require_approval: true,
            active_agent_id: agent_id.into(),
            active_thread_id: thread_id.into(),
            active_project_id: String::new(),
            active_note_id: "welcome".into(),
            active_skill_id: String::new(),
            active_memory_id: String::new(),
            active_task_id: String::new(),
            last_summary: String::new(),
        }
    }
}

fn default_true() -> bool {
    true
}

/// Base URL and default model for a named provider. Unknown names stay custom.
pub fn preset(name: &str) -> (&'static str, &'static str) {
    match name {
        "openai" => ("https://api.openai.com/v1", "gpt-4o-mini"),
        "openrouter" => ("https://openrouter.ai/api/v1", "openai/gpt-4o-mini"),
        "ollama" => ("http://127.0.0.1:11434/v1", "llama3.2"),
        "lmstudio" => ("http://127.0.0.1:1234/v1", "local-model"),
        "litert" => ("litert://local", "on-device"),
        _ => ("", ""),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct World {
    pub agents: Vec<Agent>,
    pub threads: Vec<Thread>,
    pub messages: Vec<Message>,
    pub skills: Vec<Skill>,
    pub memories: Vec<MemoryNote>,
    pub notes: Vec<Note>,
    pub tasks: Vec<Task>,
    pub projects: Vec<Project>,
    pub traces: Vec<Trace>,
    pub settings: Settings,
}

impl World {
    pub fn fold(events: &[Event]) -> Self {
        let mut ordered = events.to_vec();
        ordered.sort_by(|a, b| a.lamport.cmp(&b.lamport).then(a.id.cmp(&b.id)));
        let mut world = World {
            agents: Vec::new(),
            threads: Vec::new(),
            messages: Vec::new(),
            skills: Vec::new(),
            memories: Vec::new(),
            notes: Vec::new(),
            tasks: Vec::new(),
            projects: Vec::new(),
            traces: Vec::new(),
            settings: Settings::fresh("mate", "today"),
        };
        let mut seen = std::collections::BTreeSet::new();
        for event in ordered {
            if !seen.insert(event.id.clone()) {
                continue;
            }
            apply(&mut world, &event);
        }
        world
    }
}

fn apply(world: &mut World, event: &Event) {
    let payload = &event.payload;
    match event.kind.as_str() {
        AGENT => upsert(&mut world.agents, payload, |a: &Agent| a.id.clone()),
        THREAD => upsert(&mut world.threads, payload, |t: &Thread| t.id.clone()),
        MESSAGE => upsert(&mut world.messages, payload, |m: &Message| m.id.clone()),
        SKILL => upsert(&mut world.skills, payload, |s: &Skill| s.id.clone()),
        MEMORY => upsert(&mut world.memories, payload, |m: &MemoryNote| m.id.clone()),
        NOTE => upsert(&mut world.notes, payload, |n: &Note| n.id.clone()),
        TASK => upsert(&mut world.tasks, payload, |t: &Task| t.id.clone()),
        PROJECT => upsert(&mut world.projects, payload, |p: &Project| p.id.clone()),
        TRACE => upsert(&mut world.traces, payload, |t: &Trace| t.id.clone()),
        SETTINGS => {
            if let Ok(settings) = serde_json::from_value(payload.clone()) {
                world.settings = settings;
            }
        }
        _ => {}
    }
}

fn upsert<T: for<'de> Deserialize<'de>>(
    items: &mut Vec<T>,
    payload: &Value,
    id_of: impl Fn(&T) -> String,
) {
    let Ok(next) = serde_json::from_value::<T>(payload.clone()) else {
        return;
    };
    let id = id_of(&next);
    if let Some(slot) = items.iter_mut().find(|item| id_of(item) == id) {
        *slot = next;
    } else {
        items.push(next);
    }
}

pub fn mate_system() -> String {
    "You are Mate, a personal agent inside RuneMate. Help with the user's tasks, notes, and projects. Be concise. When a tool result is present, use it. Do not invent tool output.".into()
}

pub fn welcome_note() -> Note {
    Note {
        id: "welcome".into(),
        title: "Welcome to RuneMate".into(),
        body: "RuneMate keeps agents, skills, and memory on this device.\n\n\
               Set a provider under Settings. Ollama and LM Studio work without an account. \
               Skills can be written here or imported from `owner/repo/path` on GitHub.\n\n\
               ```rust\nfn main() {\n    println!(\"offline first\");\n}\n```\n"
            .into(),
    }
}

pub fn to_json<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(json!({}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(id: &str, lamport: u64, kind: &str, payload: Value) -> Event {
        Event {
            id: id.into(),
            device_id: "dev".into(),
            lamport,
            kind: kind.into(),
            payload,
        }
    }

    fn note(id: &str, title: &str) -> Note {
        Note {
            id: id.into(),
            title: title.into(),
            body: String::new(),
        }
    }

    #[test]
    fn fold_applies_by_lamport_then_id_not_input_order() {
        let later = event("b-2", 2, NOTE, to_json(&note("n1", "later")));
        let earlier = event("a-1", 1, NOTE, to_json(&note("n1", "earlier")));
        // Higher lamport wins even when it appears first in the slice.
        let world = World::fold(&[later, earlier]);
        assert_eq!(world.notes.len(), 1);
        assert_eq!(world.notes[0].title, "later");
    }

    #[test]
    fn fold_skips_duplicate_event_ids() {
        let first = event("same-id", 1, NOTE, to_json(&note("n1", "first")));
        let duplicate = event("same-id", 2, NOTE, to_json(&note("n1", "ignored")));
        let world = World::fold(&[first, duplicate]);
        assert_eq!(world.notes.len(), 1);
        assert_eq!(world.notes[0].title, "first");
    }

    #[test]
    fn settings_last_write_wins_whole_record() {
        let mut first = Settings::fresh("mate", "today");
        first.device_name = "alpha".into();
        first.provider_model = "keep-me".into();
        let mut second = Settings::fresh("mate", "today");
        second.device_name = "beta".into();
        // Whole-record replace: fields not in the "intent" of the later patch
        // still come from the later event payload, not a field-level merge.
        second.provider_model = "replaced".into();
        let world = World::fold(&[
            event("s1", 1, SETTINGS, to_json(&first)),
            event("s2", 2, SETTINGS, to_json(&second)),
        ]);
        assert_eq!(world.settings.device_name, "beta");
        assert_eq!(world.settings.provider_model, "replaced");
    }

    #[test]
    fn upsert_replaces_entity_by_domain_id() {
        let world = World::fold(&[
            event("e1", 1, TASK, to_json(&Task {
                id: "t1".into(),
                title: "open".into(),
                done: false,
            })),
            event("e2", 2, TASK, to_json(&Task {
                id: "t1".into(),
                title: "done".into(),
                done: true,
            })),
        ]);
        assert_eq!(world.tasks.len(), 1);
        assert!(world.tasks[0].done);
        assert_eq!(world.tasks[0].title, "done");
    }
}
