//! Skills, memory, notes, and tasks.

use rune::{El, col, row};
use rune_kit::{Button, Kit, Markdown, TextArea, TextInput};

use crate::State;
use crate::actions;
use crate::ui::chrome;

pub fn skills(state: &State, kit: &Kit) -> El {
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
    let fetch = Button::new("Import from GitHub")
        .on_press(|state: &mut State| actions::import_skill(state))
        .build(kit)
        .key("import-skill");
    let mut known = col().w_full().gap(4.0);
    if state.world.skills.is_empty() {
        known = known.child(chrome::muted(
            kit,
            "No skills yet. The active agent receives the ones you save.",
        ));
    }
    for skill in &state.world.skills {
        known = known.child(chrome::muted(
            kit,
            &format!("{} · {}", skill.name, skill.source),
        ));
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
            .child(row().gap(8.0).child(save))
            .child(import)
            .child(fetch)
            .child(known),
    )
}

pub fn memory(state: &State, kit: &Kit) -> El {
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
    let mut known = col().w_full().gap(4.0);
    if state.world.memories.is_empty() {
        known = known.child(chrome::muted(
            kit,
            "Memory is empty. Mate includes every memory while its scope is “all”.",
        ));
    }
    for memory in &state.world.memories {
        let tags = if memory.tags.is_empty() {
            "untagged".to_string()
        } else {
            memory.tags.join(", ")
        };
        known = known.child(chrome::muted(kit, &format!("{} · {tags}", memory.title)));
    }
    chrome::page(
        kit,
        "memory",
        col()
            .w_full()
            .h_full()
            .gap(10.0)
            .child(chrome::section_title(kit, "Memory"))
            .child(title)
            .child(tags)
            .child(body)
            .child(save)
            .child(known),
    )
}

pub fn notes(state: &State, kit: &Kit) -> El {
    let title = TextInput::new(&state.note_title)
        .label("Title")
        .width(None)
        .on_edit(|state: &mut State| &mut state.note_title)
        .build(kit);
    let body = TextArea::new(&state.note_body)
        .label("Markdown")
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
    let mut known = col().w_full().gap(4.0);
    for note in &state.world.notes {
        let id = note.id.clone();
        known = known.child(
            Button::new(note.title.clone())
                .on_press(move |state: &mut State| actions::open_note(state, &id))
                .build(kit),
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
            .child(known)
            .child(title)
            .child(body)
            .child(save)
            .child(preview),
    )
}

pub fn tasks(state: &State, kit: &Kit) -> El {
    let title = TextInput::new(&state.task_title)
        .label("Task")
        .placeholder("Draft the weekly note")
        .width(None)
        .on_edit(|state: &mut State| &mut state.task_title)
        .on_submit(|state: &mut State, _| actions::add_task(state))
        .build(kit);
    let add = Button::new("Add task")
        .on_press(|state: &mut State| actions::add_task(state))
        .build(kit)
        .key("add-task");
    let mut known = col().w_full().gap(4.0);
    if state.world.tasks.is_empty() {
        known = known.child(chrome::muted(
            kit,
            "Nothing queued. Summarize today once a few tasks exist.",
        ));
    }
    for task in &state.world.tasks {
        let id = task.id.clone();
        let label = format!("{} {}", if task.done { "done" } else { "open" }, task.title);
        known = known.child(
            Button::new(label)
                .on_press(move |state: &mut State| actions::toggle_task(state, &id))
                .build(kit),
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
            .child(row().gap(8.0).child(title).child(add))
            .child(known),
    )
}
