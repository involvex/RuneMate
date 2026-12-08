//! Provider, sync, Telegram, MCP, and widget switches.

use rune::{El, col, row};
use rune_kit::{Button, Kit, Switch, TextArea, TextInput};

use crate::State;
use crate::actions::{self, Widget};
use crate::ui::chrome;

pub fn page(state: &State, kit: &Kit) -> El {
    let device = TextInput::new(&state.device_name)
        .label("Device name")
        .width(None)
        .on_edit(|state: &mut State| &mut state.device_name)
        .build(kit);
    let base = TextInput::new(&state.provider_base)
        .label("Provider base URL")
        .placeholder("http://127.0.0.1:11434/v1")
        .width(None)
        .on_edit(|state: &mut State| &mut state.provider_base)
        .build(kit)
        .key("provider-base");
    let model = TextInput::new(&state.provider_model)
        .label("Model")
        .width(None)
        .on_edit(|state: &mut State| &mut state.provider_model)
        .build(kit);
    let key = TextInput::new(&state.api_key)
        .label("API key")
        .placeholder("Leave empty for a local server")
        .width(None)
        .on_edit(|state: &mut State| &mut state.api_key)
        .build(kit);
    let presets = row()
        .gap(8.0)
        .child(preset(kit, "Ollama", "ollama"))
        .child(preset(kit, "LM Studio", "lmstudio"))
        .child(preset(kit, "OpenAI", "openai"))
        .child(preset(kit, "OpenRouter", "openrouter"));
    let sync_url = TextInput::new(&state.sync_url)
        .label("Sync URL")
        .placeholder("https://sync.example/v1 or a Tailscale address")
        .width(None)
        .on_edit(|state: &mut State| &mut state.sync_url)
        .build(kit);
    let bearer = TextInput::new(&state.sync_bearer)
        .label("Sync bearer")
        .width(None)
        .on_edit(|state: &mut State| &mut state.sync_bearer)
        .build(kit);
    let passphrase = TextInput::new(&state.sync_pass)
        .label("Sync passphrase")
        .width(None)
        .on_edit(|state: &mut State| &mut state.sync_pass)
        .build(kit);
    let telegram = TextInput::new(&state.telegram_token)
        .label("Telegram bot token")
        .placeholder("From BotFather. Personal WhatsApp is not connected.")
        .width(None)
        .on_edit(|state: &mut State| &mut state.telegram_token)
        .build(kit);
    let mcp = TextInput::new(&state.mcp_command)
        .label("MCP command")
        .placeholder("npx -y @modelcontextprotocol/server-filesystem /tmp")
        .width(None)
        .on_edit(|state: &mut State| &mut state.mcp_command)
        .build(kit)
        .key("mcp-command");
    let args = TextInput::new(&state.mcp_args)
        .label("Tool arguments JSON")
        .width(None)
        .on_edit(|state: &mut State| &mut state.mcp_args)
        .build(kit);
    let bundle = TextArea::new(&state.bundle)
        .label("Encrypted bundle")
        .rows(4)
        .width(None)
        .on_edit(|state: &mut State| &mut state.bundle)
        .build(kit)
        .key("bundle");

    let save = Button::new("Save settings")
        .on_press(|state: &mut State| actions::save_settings(state))
        .build(kit)
        .key("save-settings");
    let sync = Button::new("Sync now")
        .on_press(|state: &mut State| actions::sync_now(state))
        .build(kit)
        .key("sync-now");
    let export = Button::new("Export bundle")
        .on_press(|state: &mut State| actions::export_now(state))
        .build(kit)
        .key("export-bundle");
    let import = Button::new("Import bundle")
        .on_press(|state: &mut State| actions::import_now(state))
        .build(kit)
        .key("import-bundle");
    let list = Button::new("List MCP tools")
        .on_press(|state: &mut State| actions::list_mcp(state))
        .build(kit)
        .key("list-mcp");

    let mut tools = col().w_full().gap(4.0);
    if state.mcp_tools.is_empty() {
        tools = tools.child(chrome::muted(
            kit,
            "No MCP tools listed. On desktop, save a stdio command and list its tools.",
        ));
    }
    for tool in &state.mcp_tools {
        let name = tool.name.clone();
        let label = format!("Call {}", tool.name);
        tools = tools.child(
            Button::new(label)
                .on_press(move |state: &mut State| actions::call_mcp(state, &name))
                .build(kit),
        );
    }

    let tasks = Switch::new(state.world.settings.show_tasks)
        .label("Task widget")
        .on_toggle(|state: &mut State| actions::toggle_widget(state, Widget::Tasks))
        .build(kit)
        .key("widget-toggle-tasks");
    let summary = Switch::new(state.world.settings.show_summary)
        .label("Summary widget")
        .on_toggle(|state: &mut State| actions::toggle_widget(state, Widget::Summary))
        .build(kit);
    let sync_widget = Switch::new(state.world.settings.show_sync)
        .label("Sync widget")
        .on_toggle(|state: &mut State| actions::toggle_widget(state, Widget::Sync))
        .build(kit);
    let agent = Switch::new(state.world.settings.show_agent)
        .label("Agent widget")
        .on_toggle(|state: &mut State| actions::toggle_widget(state, Widget::Agent))
        .build(kit);

    chrome::page(
        kit,
        "settings",
        col()
            .w_full()
            .gap(10.0)
            .child(chrome::section_title(kit, "Settings"))
            .child(chrome::muted(
                kit,
                "Keys stay in a local secrets file. Sync and exported bundles carry ciphertext, not the key.",
            ))
            .child(device)
            .child(chrome::section_title(kit, "Provider"))
            .child(presets)
            .child(base)
            .child(model)
            .child(key)
            .child(chrome::section_title(kit, "Widgets"))
            .child(tasks)
            .child(summary)
            .child(sync_widget)
            .child(agent)
            .child(chrome::section_title(kit, "Offline sync"))
            .child(chrome::muted(
                kit,
                "Point the URL at your own endpoint: a Cloudflare Worker, a Tailscale address, or a MyFritz host. POST and GET /v1/events.",
            ))
            .child(sync_url)
            .child(bearer)
            .child(passphrase)
            .child(row().gap(8.0).child(sync).child(export).child(import))
            .child(bundle)
            .child(chrome::section_title(kit, "Telegram"))
            .child(chrome::muted(
                kit,
                "Official Bot API only. A personal WhatsApp Web session is not part of this build.",
            ))
            .child(telegram)
            .child(chrome::section_title(kit, "MCP"))
            .child(mcp)
            .child(args)
            .child(list)
            .child(tools)
            .child(save),
    )
}

fn preset(kit: &Kit, label: &str, name: &'static str) -> El {
    Button::new(label.to_string())
        .on_press(move |state: &mut State| actions::set_preset(state, name))
        .build(kit)
}
