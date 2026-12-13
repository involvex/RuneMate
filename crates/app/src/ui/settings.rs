//! Provider, sync, Telegram, WhatsApp, MCP, and widget switches.

use rune::{El, col, row, text};
use rune_kit::{Button, Kit, Switch, TextArea, TextInput};
use runemate_core::qr_matrix;

use crate::State;
use crate::actions::{self, Widget};
use crate::ui::chrome::{self, FONT_QR};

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
    let litert = TextInput::new(&state.litert_model_path)
        .label("LiteRT model path")
        .placeholder("C:\\models\\mate.tflite")
        .width(None)
        .on_edit(|state: &mut State| &mut state.litert_model_path)
        .build(kit)
        .key("litert-path");
    let agent_base = TextInput::new(&state.agent_base)
        .label("Active agent base URL (empty = global)")
        .placeholder("https://api.openai.com/v1 or litert://local")
        .width(None)
        .on_edit(|state: &mut State| &mut state.agent_base)
        .build(kit)
        .key("agent-base");
    let agent_model = TextInput::new(&state.agent_model)
        .label("Active agent model (empty = global)")
        .width(None)
        .on_edit(|state: &mut State| &mut state.agent_model)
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
        .child(preset(kit, "LiteRT", "litert"))
        .child(preset(kit, "OpenAI", "openai"))
        .child(preset(kit, "OpenRouter", "openrouter"));
    let sync_url = TextInput::new(&state.sync_url)
        .label("Sync URL")
        .placeholder("http://127.0.0.1:8787 or a Tailscale address")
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
        .placeholder("From BotFather")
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
    let save_agent = Button::new("Save agent provider")
        .on_press(|state: &mut State| actions::set_agent_provider(state))
        .build(kit)
        .key("save-agent-provider");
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
    let mega_push = Button::new("mega-put")
        .on_press(|state: &mut State| actions::push_bundle_backup(state, true))
        .build(kit);
    let mega_pull = Button::new("mega-get")
        .on_press(|state: &mut State| actions::pull_bundle_backup(state, true))
        .build(kit);
    let gws_push = Button::new("gws upload")
        .on_press(|state: &mut State| actions::push_bundle_backup(state, false))
        .build(kit);
    let gws_pull = Button::new("gws download")
        .on_press(|state: &mut State| actions::pull_bundle_backup(state, false))
        .build(kit);
    let list = Button::new("List MCP tools")
        .on_press(|state: &mut State| actions::list_mcp(state))
        .build(kit)
        .key("list-mcp");
    let mcp_approval = Switch::new(state.world.settings.mcp_require_approval)
        .label("Require chat approval for MCP tools")
        .on_toggle(|state: &mut State| actions::toggle_mcp_require_approval(state))
        .build(kit)
        .key("mcp-require-approval");
    let wa_link = Button::new("Link WhatsApp")
        .on_press(|state: &mut State| actions::link_whatsapp(state))
        .build(kit)
        .key("wa-link");
    let wa_confirm = Button::new("Confirm linked")
        .on_press(|state: &mut State| actions::confirm_whatsapp(state))
        .build(kit);
    let wa_unlink = Button::new("Unlink WhatsApp")
        .on_press(|state: &mut State| actions::unlink_whatsapp_action(state))
        .build(kit);

    let mut tools = col().w_full().gap(4.0);
    if state.mcp_tools.is_empty() {
        tools = tools.child(chrome::muted(
            kit,
            "No MCP tools yet. On desktop, save an MCP command — tools refresh on save and at startup. Chat waits for Approve/Deny when approval is on; Telegram and WhatsApp deny tools until you turn approval off.",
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

    let wa_qr = if state.whatsapp_qr.is_empty() {
        "Not linked.".to_string()
    } else {
        state.whatsapp_qr.clone()
    };
    let wa_matrix = qr_matrix(&state.whatsapp_qr);

    let mut whatsapp = col()
        .w_full()
        .gap(4.0)
        .child(chrome::section_title(kit, "WhatsApp"))
        .child(chrome::muted(
            kit,
            "Personal WhatsApp Web (own number, not Business). Unofficial; can violate WhatsApp terms and risk a ban. Session stays next to secrets.json. Link starts the desktop bridge; Settings follows whatsapp.session.json for the live QR.",
        ))
        .child(chrome::muted(kit, &wa_qr).key("wa-qr"));
    if let Some(matrix) = wa_matrix {
        whatsapp = whatsapp.child(
            text(matrix)
                .font(FONT_QR)
                .color(kit.c.text_base)
                .key("wa-qr-matrix"),
        );
    }
    whatsapp = whatsapp
        .child(chrome::muted(kit, &state.whatsapp_notice))
        .child(row().gap(8.0).child(wa_link).child(wa_confirm).child(wa_unlink));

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
            .child(litert)
            .child(key)
            .child(chrome::section_title(kit, "Active agent"))
            .child(chrome::muted(
                kit,
                "Override the global provider for the selected agent. Empty fields inherit Settings. Edit the system prompt on the workspace.",
            ))
            .child(agent_base)
            .child(agent_model)
            .child(save_agent)
            .child(chrome::section_title(kit, "Widgets"))
            .child(tasks)
            .child(summary)
            .child(sync_widget)
            .child(agent)
            .child(chrome::section_title(kit, "Offline sync"))
            .child(chrome::muted(
                kit,
                "Run `cargo run -p sync-host` on a Tailscale or MyFritz machine, or the Worker under sync/worker. Client posts and gets /v1/events.",
            ))
            .child(sync_url)
            .child(bearer)
            .child(passphrase)
            .child(row().gap(8.0).child(sync).child(export).child(import))
            .child(bundle)
            .child(chrome::section_title(kit, "Bundle backup"))
            .child(chrome::muted(
                kit,
                "Copies the encrypted bundle with megacmd or gws when those CLIs are on PATH.",
            ))
            .child(
                row()
                    .gap(8.0)
                    .child(mega_push)
                    .child(mega_pull)
                    .child(gws_push)
                    .child(gws_pull),
            )
            .child(chrome::section_title(kit, "Telegram"))
            .child(chrome::muted(
                kit,
                "Official Bot API. Inbound text is answered by the selected agent.",
            ))
            .child(telegram)
            .child(whatsapp)
            .child(chrome::section_title(kit, "MCP"))
            .child(mcp)
            .child(args)
            .child(mcp_approval)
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
