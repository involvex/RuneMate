//! Agent thread, composer, and the home widgets.

use rune::{El, ScrollSpec, col, row, text};
use rune_kit::{Button, Kit, TextArea, TextInput};

use crate::State;
use crate::actions;
use crate::ui::chrome::{self, FONT_UI, FONT_UI_SEMIBOLD};

pub fn page(state: &State, kit: &Kit, narrow: bool) -> El {
    let chat_hint = format!("{} · {}", state.active_agent_name(), thread_title(state));
    chrome::page(
        kit,
        "workspace",
        col()
            .w_full()
            .h_full()
            .gap(16.0)
            .child(chrome::section(
                kit,
                "workspace-widgets",
                "Widgets",
                Some("Cards toggled in Settings. Narrow stacks them; wide keeps a row."),
                vec![widgets(state, kit, narrow)],
            ))
            .child(chrome::section(
                kit,
                "workspace-agent",
                "Agent",
                Some("Pick the active agent, rename it, or edit the system prompt."),
                vec![agent_block(state, kit)],
            ))
            .child(chrome::section(
                kit,
                "workspace-threads",
                "Threads",
                Some("Open threads for the workspace. Archive hides them; Restore brings them back."),
                vec![threads_block(state, kit)],
            ))
            .child(chrome::section(
                kit,
                "workspace-chat",
                "Chat",
                Some(chat_hint.as_str()),
                vec![thread(state, kit), composer_block(state, kit, narrow)],
            )),
    )
}

fn composer_block(state: &State, kit: &Kit, narrow: bool) -> El {
    let composer = TextArea::new(&state.composer)
        .label("Message")
        .placeholder("Ask Mate, or leave a task for the daily summary")
        .rows(if narrow { 4 } else { 3 })
        .width(None)
        .on_edit(|state: &mut State| &mut state.composer)
        .on_submit(|state: &mut State, _| actions::send(state))
        .build(kit)
        .key("composer");
    let send = Button::new(if state.busy { "Working" } else { "Send" })
        .on_press(|state: &mut State| actions::send(state))
        .build(kit)
        .key("send");
    let summarize = Button::new("Summarize today")
        .on_press(|state: &mut State| actions::summarize(state))
        .build(kit)
        .key("summarize");

    if narrow {
        col()
            .key("composer-block")
            .w_full()
            .gap(8.0)
            .child(composer)
            .child(row().w_full().gap(8.0).child(send).child(summarize))
    } else {
        row()
            .key("composer-block")
            .w_full()
            .gap(8.0)
            .child(composer)
            .child(send)
            .child(summarize)
    }
}

fn agent_block(state: &State, kit: &Kit) -> El {
    let mut agents = row().gap(6.0).key("agents");
    if state.world.agents.is_empty() {
        agents = agents.child(chrome::muted(
            kit,
            "No agents yet. New agent starts one you can rename below.",
        ));
    }
    for (index, agent) in state.world.agents.iter().enumerate() {
        let id = agent.id.clone();
        let is_active = state.world.settings.active_agent_id == agent.id;
        let select = if is_active { "active" } else { "open" };
        let label = format!("{} · {select}", agent.name);
        agents = agents.child(
            Button::new(label)
                .on_press(move |state: &mut State| actions::select_agent(state, &id))
                .build(kit)
                .key(format!("agent-item-{index}")),
        );
    }
    agents = agents.child(
        Button::new("New agent")
            .on_press(|state: &mut State| actions::new_agent(state))
            .build(kit)
            .key("new-agent"),
    );
    let agent_name = TextInput::new(&state.agent_name)
        .label("Agent name")
        .placeholder("Mate")
        .width(None)
        .on_edit(|state: &mut State| &mut state.agent_name)
        .build(kit)
        .key("agent-name");
    let rename_agent = Button::new("Rename agent")
        .on_press(|state: &mut State| actions::rename_agent(state))
        .build(kit)
        .key("rename-agent");
    let agent_rename = row()
        .key("agent-rename")
        .w_full()
        .gap(8.0)
        .child(agent_name)
        .child(rename_agent);
    let agent_system = TextArea::new(&state.agent_system)
        .label("System prompt")
        .placeholder("You are a focused helper inside RuneMate.")
        .rows(4)
        .width(None)
        .on_edit(|state: &mut State| &mut state.agent_system)
        .build(kit)
        .key("agent-system");
    let save_system = Button::new("Save system prompt")
        .on_press(|state: &mut State| actions::save_agent_system(state))
        .build(kit)
        .key("save-agent-system");
    let agent_system_block = col()
        .key("agent-system-block")
        .w_full()
        .gap(8.0)
        .child(agent_system)
        .child(save_system);
    col()
        .w_full()
        .gap(8.0)
        .child(agents)
        .child(agent_rename)
        .child(agent_system_block)
}

fn threads_block(state: &State, kit: &Kit) -> El {
    let open: Vec<_> = state
        .world
        .threads
        .iter()
        .filter(|thread| !thread.archived)
        .collect();
    let archived: Vec<_> = state
        .world
        .threads
        .iter()
        .filter(|thread| thread.archived)
        .collect();
    let mut threads = row().gap(6.0).key("threads");
    if open.is_empty() {
        threads = threads.child(chrome::muted(
            kit,
            "No open threads. New starts one, or restore an archived thread below.",
        ));
    }
    for (index, thread) in open.iter().enumerate() {
        let id = thread.id.clone();
        let archive_id = thread.id.clone();
        let is_active = state.world.settings.active_thread_id == thread.id;
        let select = if is_active { "active" } else { "open" };
        let label = format!("{} · {select}", thread.title);
        threads = threads.child(
            Button::new(label)
                .on_press(move |state: &mut State| actions::select_thread(state, &id))
                .build(kit)
                .key(format!("thread-item-{index}")),
        );
        threads = threads.child(
            Button::new("Archive")
                .on_press(move |state: &mut State| actions::archive_thread(state, &archive_id))
                .build(kit)
                .key(format!("archive-thread-{index}")),
        );
    }
    threads = threads.child(
        Button::new("New thread")
            .on_press(|state: &mut State| actions::new_thread(state))
            .build(kit)
            .key("new-thread"),
    );
    let title = TextInput::new(&state.thread_title)
        .label("Thread title")
        .placeholder("Today")
        .width(None)
        .on_edit(|state: &mut State| &mut state.thread_title)
        .build(kit)
        .key("thread-title");
    let rename = Button::new("Rename")
        .on_press(|state: &mut State| actions::rename_thread(state))
        .build(kit)
        .key("rename-thread");
    let rename_row = row()
        .key("thread-rename")
        .w_full()
        .gap(8.0)
        .child(title)
        .child(rename);
    let mut stack = col()
        .w_full()
        .gap(8.0)
        .child(threads)
        .child(rename_row);
    if !archived.is_empty() {
        let mut restored = row().gap(6.0).key("archived-threads");
        restored = restored.child(chrome::muted(kit, "Archived"));
        for (index, thread) in archived.iter().enumerate() {
            let id = thread.id.clone();
            let label = format!("Restore · {}", thread.title);
            restored = restored.child(
                Button::new(label)
                    .on_press(move |state: &mut State| actions::restore_thread(state, &id))
                    .build(kit)
                    .key(format!("restore-thread-{index}")),
            );
        }
        stack = stack.child(restored);
    }
    stack
}

fn widgets(state: &State, kit: &Kit, narrow: bool) -> El {
    let settings = &state.world.settings;
    let mut cards = Vec::new();
    if settings.show_agent {
        cards.push(card(
            kit,
            "widget-agent",
            "Agent",
            &state.active_agent_name(),
            narrow,
        ));
    }
    if settings.show_tasks {
        let open = state.world.tasks.iter().filter(|task| !task.done).count();
        cards.push(card(
            kit,
            "widget-tasks",
            "Open tasks",
            &open.to_string(),
            narrow,
        ));
    }
    if settings.show_summary {
        let summary = if settings.last_summary.is_empty() {
            "No summary yet".to_string()
        } else {
            settings.last_summary.chars().take(80).collect()
        };
        cards.push(card(kit, "widget-summary", "Today", &summary, narrow));
    }
    if settings.show_sync {
        cards.push(card(
            kit,
            "widget-sync",
            "Sync cursor",
            &state.log.sync_cursor.to_string(),
            narrow,
        ));
    }
    if narrow {
        let mut stack = col().key("widgets").w_full().gap(8.0);
        for card in cards {
            stack = stack.child(card);
        }
        stack
    } else {
        let mut row = row().key("widgets").w_full().gap(8.0);
        for card in cards {
            row = row.child(card);
        }
        row
    }
}

fn card(kit: &Kit, key: &str, title: &str, body: &str, narrow: bool) -> El {
    let mut card = col()
        .key(key)
        .padding(12.0)
        .gap(6.0)
        .radius(6.0)
        .fill(kit.c.bg_base)
        .border(1.0, kit.c.border_muted)
        .child(
            text(title.to_string())
                .font(FONT_UI_SEMIBOLD)
                .color(kit.c.text_base),
        )
        .child(
            text(body.to_string())
                .font(FONT_UI)
                .color(kit.c.text_muted)
                .wrap(),
        );
    if narrow {
        card = card.w_full();
    } else {
        card = card.w(180.0);
    }
    card
}

fn thread(state: &State, kit: &Kit) -> El {
    let messages: Vec<_> = state
        .world
        .messages
        .iter()
        .filter(|message| message.thread_id == state.world.settings.active_thread_id)
        .collect();
    let mut list = col().w_full().gap(8.0).py(8.0);
    if messages.is_empty() && state.stream.is_empty() {
        list = list.child(
            chrome::muted(
                kit,
                "No messages yet. Write one below, or import a skill and attach it to Mate.",
            )
            .key("empty-thread"),
        );
    }
    for message in messages.iter().rev().take(40).rev() {
        let mine = message.role == "user";
        list = list.child(
            col()
                .w_full()
                .padding(10.0)
                .radius(6.0)
                .fill(if mine { kit.c.bg_base } else { kit.c.layer_02 })
                .child(
                    text(message.role.clone())
                        .font(FONT_UI_SEMIBOLD)
                        .color(kit.c.text_muted),
                )
                .child(
                    text(message.text.clone())
                        .font(FONT_UI)
                        .color(kit.c.text_base)
                        .wrap(),
                ),
        );
    }
    if !state.stream.is_empty() {
        list = list.child(
            text(state.stream.clone())
                .font(FONT_UI)
                .color(kit.c.text_base)
                .wrap()
                .key("stream"),
        );
    }
    col()
        .key("thread")
        .w_full()
        .grow(1.0)
        .scroll(ScrollSpec::stick_bottom())
        .child(list)
}

fn thread_title(state: &State) -> String {
    state
        .world
        .threads
        .iter()
        .find(|thread| thread.id == state.world.settings.active_thread_id)
        .map(|thread| thread.title.clone())
        .unwrap_or_else(|| "Thread".into())
}
