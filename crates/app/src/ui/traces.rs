//! Execution trace and the desktop command runner.

use rune::{El, col, row};
use rune_kit::{Button, Kit, TextInput};

use crate::State;
use crate::actions;
use crate::ui::chrome::{self, FONT_UI};

pub fn page(state: &State, kit: &Kit) -> El {
    let mut lines = col().w_full().gap(6.0).key("trace-list");
    if state.world.traces.is_empty() {
        lines = lines.child(chrome::muted(
            kit,
            "Traces show up after a model turn, a tool call, or a Telegram reply.",
        ));
    }
    for trace in state.world.traces.iter().rev().take(40) {
        lines = lines.child(
            col()
                .w_full()
                .gap(2.0)
                .child(
                    rune::text(format!("{} · {}", trace.level, trace.title))
                        .font(FONT_UI)
                        .color(kit.c.text_base),
                )
                .child(chrome::muted(kit, &trace.detail)),
        );
    }
    let command = TextInput::new(&state.command)
        .label("Command")
        .placeholder(if actions::native_desktop() {
            "git status"
        } else {
            "Commands run on the desktop app"
        })
        .width(None)
        .on_edit(|state: &mut State| &mut state.command)
        .on_submit(|state: &mut State, _| actions::run_command(state))
        .build(kit)
        .key("command");
    let run = Button::new("Run")
        .on_press(|state: &mut State| actions::run_command(state))
        .build(kit)
        .key("run-command");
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
                "One command at a time, stopped after 8 seconds. This is not a full terminal.",
            ))
            .child(row().w_full().gap(8.0).child(command).child(run))
            .child(chrome::muted(kit, &state.command_out).key("command-out")),
    )
}
