//! Projects and a read-only git diff.

use rune::{El, col, row, text};
use rune_kit::diff::DiffView;
use rune_kit::{Button, Kit, TextInput};

use crate::State;
use crate::actions;
use crate::ui::chrome::{self, FONT_UI_SEMIBOLD};

pub fn page(state: &State, kit: &Kit) -> El {
    let name = TextInput::new(&state.project_name)
        .label("Name")
        .placeholder("notes")
        .width(None)
        .on_edit(|state: &mut State| &mut state.project_name)
        .build(kit);
    let path = TextInput::new(&state.project_path)
        .label("Path")
        .placeholder("/home/me/src/notes")
        .width(None)
        .on_edit(|state: &mut State| &mut state.project_path)
        .build(kit);
    let add = Button::new("Add project")
        .on_press(|state: &mut State| actions::add_project(state))
        .build(kit)
        .key("add-project");
    let refresh = Button::new("Refresh git")
        .on_press(|state: &mut State| actions::refresh_git(state))
        .build(kit)
        .key("refresh-git");

    let mut projects = col().w_full().gap(4.0);
    if state.world.projects.is_empty() {
        projects = projects.child(chrome::muted(
            kit,
            "No projects yet. Add a folder to see its branch and diff.",
        ));
    }
    for project in &state.world.projects {
        let id = project.id.clone();
        let selected = state.world.settings.active_project_id == project.id;
        let label = format!(
            "{}  {}",
            project.name,
            if selected { "· selected" } else { "" }
        );
        projects = projects.child(
            Button::new(label)
                .on_press(move |state: &mut State| actions::select_project(state, &id))
                .build(kit),
        );
    }

    let branch = if state.git.available {
        format!(
            "{}{}  +{} / -{}",
            state.git.branch,
            if state.git.upstream.is_empty() {
                String::new()
            } else {
                format!(" → {}", state.git.upstream)
            },
            state.git.ahead,
            state.git.behind
        )
    } else {
        state.git.detail.clone()
    };
    let mut files = col().w_full().gap(2.0);
    if state.git.available && state.git.files.is_empty() {
        files = files.child(chrome::muted(kit, "No changed files."));
    }
    for (index, file) in state.git.files.iter().enumerate() {
        let path = file.path.clone();
        let selected = state.selected_git_file == file.path;
        let label = format!(
            "{} {}{}",
            file.code,
            file.path,
            if selected { "  · viewing" } else { "" }
        );
        files = files.child(
            Button::new(label)
                .on_press(move |state: &mut State| actions::select_git_file(state, &path))
                .build(kit)
                .key(format!("git-file-{index}")),
        );
    }
    let diff = DiffView::new(
        |state: &State| &state.diff,
        |state: &mut State| &mut state.diff,
    )
    .key("diff")
    .build(state, kit);
    let note = if state.diff_note.is_empty() {
        el_skip()
    } else {
        chrome::muted(kit, &state.diff_note)
    };

    chrome::page(
        kit,
        "projects",
        col()
            .w_full()
            .h_full()
            .gap(10.0)
            .child(chrome::section_title(kit, "Projects"))
            .child(name)
            .child(path)
            .child(row().gap(8.0).child(add).child(refresh))
            .child(projects)
            .child(
                text(branch)
                    .font(FONT_UI_SEMIBOLD)
                    .color(kit.c.text_base)
                    .key("git-branch"),
            )
            .child(files)
            .child(note)
            .child(col().w_full().h(280.0).child(diff)),
    )
}

fn el_skip() -> El {
    rune::el()
}
