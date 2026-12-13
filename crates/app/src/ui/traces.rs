//! Execution trace and the desktop terminal session.

use rune::{El, col, row};
use rune_kit::{Button, Kit, TextInput};

use crate::State;
use crate::actions;
use crate::ui::chrome::{self, FONT_UI};

pub fn page(state: &State, kit: &Kit) -> El {
    let thread_id = &state.world.settings.active_thread_id;
    let thread_title = state
        .world
        .threads
        .iter()
        .find(|thread| thread.id == *thread_id)
        .map(|thread| thread.title.as_str())
        .unwrap_or("this thread");
    let scoped: Vec<_> = state
        .world
        .traces
        .iter()
        .filter(|trace| trace.thread_id == *thread_id && !trace.hidden)
        .rev()
        .take(40)
        .collect();
    let count = scoped.len();
    let mut lines = col().w_full().gap(6.0).key("trace-list");
    if scoped.is_empty() {
        lines = lines.child(chrome::muted(
            kit,
            "No traces for this thread yet. They show up after a model turn, a tool call, or a channel reply.",
        ));
    }
    for (index, trace) in scoped.into_iter().enumerate() {
        let mark = level_mark(&trace.level);
        lines = lines.child(
            col()
                .w_full()
                .gap(2.0)
                .key(format!("trace-item-{index}"))
                .child(
                    rune::text(format!("{mark} · {}", trace.title))
                        .font(FONT_UI)
                        .color(kit.c.text_base),
                )
                .child(chrome::muted(kit, &trace.detail)),
        );
    }
    let clear = Button::new("Clear traces")
        .on_press(|state: &mut State| actions::clear_traces(state))
        .build(kit)
        .key("clear-traces");
    let trace_hint = format!(
        "Newest first for “{thread_title}” ({count} shown). Clear soft-hides them; they stay in the event log."
    );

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
    let terminal_row = row()
        .w_full()
        .gap(8.0)
        .key("terminal-controls")
        .child(command)
        .child(run)
        .child(stop);
    let command_out = chrome::muted(kit, &state.command_out).key("command-out");

    chrome::page(
        kit,
        "traces",
        col()
            .w_full()
            .h_full()
            .gap(16.0)
            .child(chrome::section(
                kit,
                "traces-log",
                "Traces",
                Some(trace_hint.as_str()),
                vec![clear, lines],
            ))
            .child(chrome::section(
                kit,
                "traces-terminal",
                "Terminal",
                Some(
                    "Interactive desktop PTY session (Unix PTY / ConPTY). ANSI escapes are stripped for this pane; output streams until you stop it.",
                ),
                vec![terminal_row, command_out],
            )),
    )
}

fn level_mark(level: &str) -> &'static str {
    match level {
        "error" => "error",
        "warn" | "warning" => "warn",
        _ => "info",
    }
}
