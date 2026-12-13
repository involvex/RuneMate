//! Execution trace and the desktop terminal session.

use rune::{El, col, row};
use rune_kit::{Button, Kit, TextInput};

use crate::State;
use crate::actions;
use crate::ui::chrome::{self, FONT_UI};

pub fn page(state: &State, kit: &Kit) -> El {
    let thread = &state.world.settings.active_thread_id;
    let scoped: Vec<_> = state
        .world
        .traces
        .iter()
        .filter(|trace| trace.thread_id == *thread)
        .rev()
        .take(40)
        .collect();
    let mut lines = col().w_full().gap(6.0).key("trace-list");
    if scoped.is_empty() {
        lines = lines.child(chrome::muted(
            kit,
            "No traces for this thread yet. They show up after a model turn, a tool call, or a channel reply.",
        ));
    }
    for (index, trace) in scoped.into_iter().enumerate() {
        lines = lines.child(
            col()
                .w_full()
                .gap(2.0)
                .key(format!("trace-item-{index}"))
                .child(
                    rune::text(format!("{} · {}", trace.level, trace.title))
                        .font(FONT_UI)
                        .color(kit.c.text_base),
                )
                .child(chrome::muted(kit, &trace.detail)),
        );
    }
    let command = TextInput::new(&state.command)
        .label("Terminal input")
        .placeholder(if actions::native_desktop() {
            "type a command; session stays open"
        } else {
            "Terminal runs on the desktop app"
        })
        .width(None)
        .on_edit(|state: &mut State| &mut state.command)
        .on_submit(|state: &mut State, _| actions::run_command(state))
        .build(kit)
        .key("command");
    let run = Button::new("Send")
        .on_press(|state: &mut State| actions::run_command(state))
        .build(kit)
        .key("run-command");
    let stop = Button::new("Stop")
        .on_press(|state: &mut State| actions::stop_terminal(state))
        .build(kit)
        .key("stop-terminal");
    chrome::page(
        kit,
        "traces",
        col()
            .w_full()
            .h_full()
            .gap(10.0)
            .child(chrome::section_title(kit, "Traces"))
            .child(lines)
            .child(chrome::section_title(kit, "Terminal"))
            .child(chrome::muted(
                kit,
                "Interactive desktop PTY session (Unix PTY / ConPTY). ANSI escapes are stripped for this pane; output streams until you stop it.",
            ))
            .child(row().w_full().gap(8.0).child(command).child(run).child(stop))
            .child(chrome::muted(kit, &state.command_out).key("command-out")),
    )
}
