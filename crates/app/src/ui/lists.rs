//! Skills, memory, notes, and tasks.

use rune::{El, col, row};
use rune_kit::{Button, Kit, Markdown, TextArea, TextInput};

use crate::State;
use crate::actions;
use crate::ui::chrome;

pub fn skills(state: &State, kit: &Kit) -> El {
    let agent_name = state.active_agent_name();
    let attached = state
        .world
        .agents
        .iter()
        .find(|agent| agent.id == state.world.settings.active_agent_id)
        .map(|agent| agent.skill_ids.clone())
        .unwrap_or_default();
    let name = TextInput::new(&state.skill_name)
        .label("Name")
        .placeholder("Ship small patches")
        .width(None)
        .on_edit(|state: &mut State| &mut state.skill_name)
        .build(kit);
    let body = TextArea::new(&state.skill_body)
        .label("Instructions")
        .placeholder("What this agent should do when the skill is attached")
        .rows(6)
        .width(None)
        .on_edit(|state: &mut State| &mut state.skill_body)
        .build(kit);
    let import = TextInput::new(&state.skill_import)
        .label("GitHub")
        .placeholder("owner/repo/SKILL.md")
        .width(None)
        .on_edit(|state: &mut State| &mut state.skill_import)
        .build(kit);
    let save = Button::new("Save skill")
        .on_press(|state: &mut State| actions::save_skill(state))
        .build(kit)
        .key("save-skill");
    let fresh = Button::new("New skill")
        .on_press(|state: &mut State| actions::new_skill(state))
        .build(kit)
        .key("new-skill");
    let fetch = Button::new("Import from GitHub")
        .on_press(|state: &mut State| actions::import_skill(state))
        .build(kit)
        .key("import-skill");
    let mut known = col().w_full().gap(4.0);
    if state.world.skills.is_empty() {
        known = known.child(chrome::muted(
            kit,
            &format!(
                "No skills yet. New skills attach to {agent_name}; open one to edit or detach."
            ),
        ));
    } else {
        known = known.child(chrome::muted(
            kit,
            &format!("Attached skills feed {agent_name}'s system prompt."),
        ));
    }
    for (index, skill) in state.world.skills.iter().enumerate() {
        let id = skill.id.clone();
        let id_toggle = skill.id.clone();
        let is_active = state.world.settings.active_skill_id == skill.id;
        let is_attached = attached.iter().any(|existing| existing == &skill.id);
        let mark = if is_attached { "on" } else { "off" };
        let select = if is_active { "editing" } else { "open" };
        let label = format!("{mark} · {} · {} · {select}", skill.name, skill.source);
        let toggle_label = if is_attached { "Detach" } else { "Attach" };
        known = known.child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    Button::new(label)
                        .on_press(move |state: &mut State| actions::open_skill(state, &id))
                        .build(kit)
                        .key(format!("skill-item-{index}")),
                )
                .child(
                    Button::new(toggle_label)
                        .on_press(move |state: &mut State| {
                            actions::toggle_skill_attach(state, &id_toggle)
                        })
                        .build(kit)
                        .key(format!("skill-attach-{index}")),
                ),
        );
    }
    chrome::page(
        kit,
        "skills",
        col()
            .w_full()
            .h_full()
            .gap(10.0)
            .child(chrome::section_title(kit, "Skills"))
            .child(name)
            .child(body)
            .child(row().gap(8.0).child(save).child(fresh))
            .child(import)
            .child(fetch)
            .child(known),
    )
}

pub fn memory(state: &State, kit: &Kit) -> El {
    let agent_name = state.active_agent_name();
    let scope = state
        .world
        .agents
        .iter()
        .find(|agent| agent.id == state.world.settings.active_agent_id)
        .map(|agent| agent.memory_scope.clone())
        .unwrap_or_else(|| "all".into());
    let scope_field = TextInput::new(&state.agent_memory_scope)
        .label("Active agent memory scope")
        .placeholder("all, or a tag such as rust")
        .width(None)
        .on_edit(|state: &mut State| &mut state.agent_memory_scope)
        .build(kit)
        .key("agent-memory-scope");
    let save_scope = Button::new("Save scope")
        .on_press(|state: &mut State| actions::set_agent_memory_scope(state))
        .build(kit)
        .key("save-memory-scope");
    let title = TextInput::new(&state.memory_title)
        .label("Title")
        .placeholder("Editor")
        .width(None)
        .on_edit(|state: &mut State| &mut state.memory_title)
        .build(kit);
    let tags = TextInput::new(&state.memory_tags)
        .label("Tags")
        .placeholder("rust, writing")
        .width(None)
        .on_edit(|state: &mut State| &mut state.memory_tags)
        .build(kit);
    let body = TextArea::new(&state.memory_body)
        .label("Memory")
        .placeholder("Something the agent should keep")
        .rows(5)
        .width(None)
        .on_edit(|state: &mut State| &mut state.memory_body)
        .build(kit);
    let save = Button::new("Save memory")
        .on_press(|state: &mut State| actions::save_memory(state))
        .build(kit)
        .key("save-memory");
    let fresh = Button::new("New memory")
        .on_press(|state: &mut State| actions::new_memory(state))
        .build(kit)
        .key("new-memory");
    let mut known = col().w_full().gap(4.0);
    if state.world.memories.is_empty() {
        known = known.child(chrome::muted(
            kit,
            &format!(
                "Memory is empty. {agent_name} includes every memory while its scope is “all”, or only memories tagged with the scope."
            ),
        ));
    } else {
        known = known.child(chrome::muted(
            kit,
            &format!("Scope “{scope}” filters what {agent_name} sees in the system prompt."),
        ));
    }
    for (index, memory) in state.world.memories.iter().enumerate() {
        let id = memory.id.clone();
        let is_active = state.world.settings.active_memory_id == memory.id;
        let in_scope = scope == "all" || memory.tags.iter().any(|tag| tag == &scope);
        let mark = if in_scope { "in" } else { "out" };
        let select = if is_active { "editing" } else { "open" };
        let tags = if memory.tags.is_empty() {
            "untagged".to_string()
        } else {
            memory.tags.join(", ")
        };
        let label = format!("{mark} · {} · {tags} · {select}", memory.title);
        known = known.child(
            Button::new(label)
                .on_press(move |state: &mut State| actions::open_memory(state, &id))
                .build(kit)
                .key(format!("memory-item-{index}")),
        );
    }
    chrome::page(
        kit,
        "memory",
        col()
            .w_full()
            .h_full()
            .gap(10.0)
            .child(chrome::section_title(kit, "Memory"))
            .child(scope_field)
            .child(save_scope)
            .child(title)
            .child(tags)
            .child(body)
            .child(row().gap(8.0).child(save).child(fresh))
            .child(known),
    )
}

pub fn notes(state: &State, kit: &Kit) -> El {
    let title = TextInput::new(&state.note_title)
        .label("Title")
        .placeholder("Weekly plan")
        .width(None)
        .on_edit(|state: &mut State| &mut state.note_title)
        .build(kit);
    let body = TextArea::new(&state.note_body)
        .label("Markdown")
        .placeholder("Write with ```fenced``` code when you need highlighting")
        .rows(8)
        .width(None)
        .on_edit(|state: &mut State| &mut state.note_body)
        .build(kit)
        .key("note-editor");
    let preview = Markdown::new(state.note_body.text.clone())
        .build(kit)
        .key("note-preview");
    let save = Button::new("Save note")
        .on_press(|state: &mut State| actions::save_note(state))
        .build(kit)
        .key("save-note");
    let fresh = Button::new("New note")
        .on_press(|state: &mut State| actions::new_note(state))
        .build(kit)
        .key("new-note");
    let mut known = col().w_full().gap(4.0);
    if state.world.notes.is_empty() {
        known = known.child(chrome::muted(
            kit,
            "No notes yet. Write markdown above, then Save — or open one later to edit.",
        ));
    } else {
        known = known.child(chrome::muted(
            kit,
            "Open a note to edit it. New clears the editor for a fresh draft.",
        ));
    }
    for (index, note) in state.world.notes.iter().enumerate() {
        let id = note.id.clone();
        let is_active = state.world.settings.active_note_id == note.id;
        let select = if is_active { "editing" } else { "open" };
        let label = format!("{} · {select}", note.title);
        known = known.child(
            Button::new(label)
                .on_press(move |state: &mut State| actions::open_note(state, &id))
                .build(kit)
                .key(format!("note-item-{index}")),
        );
    }
    chrome::page(
        kit,
        "notes",
        col()
            .w_full()
            .h_full()
            .gap(10.0)
            .child(chrome::section_title(kit, "Notes"))
            .child(title)
            .child(body)
            .child(row().gap(8.0).child(save).child(fresh))
            .child(known)
            .child(chrome::section_title(kit, "Preview"))
            .child(preview),
    )
}

pub fn tasks(state: &State, kit: &Kit) -> El {
    let title = TextInput::new(&state.task_title)
        .label("Task")
        .placeholder("Draft the weekly note")
        .width(None)
        .on_edit(|state: &mut State| &mut state.task_title)
        .on_submit(|state: &mut State, _| actions::save_task(state))
        .build(kit)
        .key("task-title");
    let save = Button::new("Save task")
        .on_press(|state: &mut State| actions::save_task(state))
        .build(kit)
        .key("save-task");
    let fresh = Button::new("New task")
        .on_press(|state: &mut State| actions::new_task(state))
        .build(kit)
        .key("new-task");
    let mut known = col().w_full().gap(4.0);
    if state.world.tasks.is_empty() {
        known = known.child(chrome::muted(
            kit,
            "Nothing queued. Save a title above, or open one later to edit.",
        ));
    } else {
        known = known.child(chrome::muted(
            kit,
            "Open a task to edit its title. Toggle flips done for the daily summary.",
        ));
    }
    for (index, task) in state.world.tasks.iter().enumerate() {
        let id = task.id.clone();
        let toggle_id = task.id.clone();
        let is_active = state.world.settings.active_task_id == task.id;
        let select = if is_active { "editing" } else { "open" };
        let status = if task.done { "done" } else { "todo" };
        let label = format!("{} · {status} · {select}", task.title);
        known = known.child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    Button::new(label)
                        .on_press(move |state: &mut State| actions::open_task(state, &id))
                        .build(kit)
                        .key(format!("task-item-{index}")),
                )
                .child(
                    Button::new(if task.done { "Mark todo" } else { "Mark done" })
                        .on_press(move |state: &mut State| actions::toggle_task(state, &toggle_id))
                        .build(kit)
                        .key(format!("toggle-task-{index}")),
                ),
        );
    }
    chrome::page(
        kit,
        "tasks",
        col()
            .w_full()
            .h_full()
            .gap(10.0)
            .child(chrome::section_title(kit, "Tasks"))
            .child(title)
            .child(row().gap(8.0).child(save).child(fresh))
            .child(known),
    )
}
