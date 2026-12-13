//! Provider, sync, Telegram, WhatsApp, MCP, and widget switches.

use rune::{El, col, row, text};
use rune_kit::{Button, Kit, Switch, TextArea, TextInput};
use runemate_core::qr_matrix;

use crate::State;
use crate::actions::{self, Widget};
use crate::ui::chrome::{self, FONT_QR};

pub fn page(state: &State, kit: &Kit) -> El {
    let agent_name = state.active_agent_name();
    let agent_hint = format!(
        "Override the global provider for {agent_name}. Empty fields inherit Provider. Edit the system prompt on the workspace."
    );
    let preset_name = state.world.settings.provider_preset.clone();

    let device = TextInput::new(&state.device_name)
        .label("Device name")
        .width(None)
        .on_edit(|state: &mut State| &mut state.device_name)
        .build(kit)
        .key("device-name");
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
        .build(kit)
        .key("provider-model");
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
        .build(kit)
        .key("agent-model");
    let key = TextInput::new(&state.api_key)
        .label("API key")
        .placeholder("Leave empty for a local server")
        .width(None)
        .on_edit(|state: &mut State| &mut state.api_key)
        .build(kit)
        .key("api-key");
    let presets = row()
        .key("provider-presets")
        .gap(8.0)
        .child(preset(kit, "Ollama", "ollama", &preset_name))
        .child(preset(kit, "LM Studio", "lmstudio", &preset_name))
        .child(preset(kit, "LiteRT", "litert", &preset_name))
        .child(preset(kit, "OpenAI", "openai", &preset_name))
        .child(preset(kit, "OpenRouter", "openrouter", &preset_name));
    let sync_url = TextInput::new(&state.sync_url)
        .label("Sync URL")
        .placeholder("http://127.0.0.1:8787 or a Tailscale address")
        .width(None)
        .on_edit(|state: &mut State| &mut state.sync_url)
        .build(kit)
        .key("sync-url");
    let bearer = TextInput::new(&state.sync_bearer)
        .label("Sync bearer")
        .width(None)
        .on_edit(|state: &mut State| &mut state.sync_bearer)
        .build(kit)
        .key("sync-bearer");
    let passphrase = TextInput::new(&state.sync_pass)
        .label("Sync passphrase")
        .width(None)
        .on_edit(|state: &mut State| &mut state.sync_pass)
        .build(kit)
        .key("sync-passphrase");
    let telegram = TextInput::new(&state.telegram_token)
        .label("Telegram bot token")
        .placeholder("From BotFather")
        .width(None)
        .on_edit(|state: &mut State| &mut state.telegram_token)
        .build(kit)
        .key("telegram-token");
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
        .build(kit)
        .key("mcp-args");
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
    let save_bottom = Button::new("Save settings")
        .on_press(|state: &mut State| actions::save_settings(state))
        .build(kit)
        .key("save-settings-bottom");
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
        .build(kit)
        .key("backup-mega-put");
    let mega_pull = Button::new("mega-get")
        .on_press(|state: &mut State| actions::pull_bundle_backup(state, true))
        .build(kit)
        .key("backup-mega-get");
    let gws_push = Button::new("gws upload")
        .on_press(|state: &mut State| actions::push_bundle_backup(state, false))
        .build(kit)
        .key("backup-gws-upload");
    let gws_pull = Button::new("gws download")
        .on_press(|state: &mut State| actions::pull_bundle_backup(state, false))
        .build(kit)
        .key("backup-gws-download");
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
        .build(kit)
        .key("wa-confirm");
    let wa_unlink = Button::new("Unlink WhatsApp")
        .on_press(|state: &mut State| actions::unlink_whatsapp_action(state))
        .build(kit)
        .key("wa-unlink");

    let mut tools = col().key("mcp-tools").w_full().gap(4.0);
    if state.mcp_tools.is_empty() {
        tools = tools.child(chrome::muted(
            kit,
            "No MCP tools yet. On desktop, save an MCP command — tools refresh on save and at startup. Chat waits for Approve/Deny when approval is on; Telegram and WhatsApp deny tools until you turn approval off.",
        ));
    }
    for (index, tool) in state.mcp_tools.iter().enumerate() {
        let name = tool.name.clone();
        let label = format!("Call {}", tool.name);
        tools = tools.child(
            Button::new(label)
                .on_press(move |state: &mut State| actions::call_mcp(state, &name))
                .build(kit)
                .key(format!("mcp-tool-{index}")),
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
        .build(kit)
        .key("widget-toggle-summary");
    let sync_widget = Switch::new(state.world.settings.show_sync)
        .label("Sync widget")
        .on_toggle(|state: &mut State| actions::toggle_widget(state, Widget::Sync))
        .build(kit)
        .key("widget-toggle-sync");
    let agent = Switch::new(state.world.settings.show_agent)
        .label("Agent widget")
        .on_toggle(|state: &mut State| actions::toggle_widget(state, Widget::Agent))
        .build(kit)
        .key("widget-toggle-agent");

    let wa_qr = if state.whatsapp_qr.is_empty() {
        "Not linked.".to_string()
    } else {
        state.whatsapp_qr.clone()
    };
    let wa_matrix = qr_matrix(&state.whatsapp_qr);

    let mut whatsapp = col()
        .key("whatsapp")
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
        .child(chrome::muted(kit, &state.whatsapp_notice).key("wa-notice"))
        .child(
            row()
                .gap(8.0)
                .child(wa_link)
                .child(wa_confirm)
                .child(wa_unlink),
        );

    let telegram_block = col()
        .key("telegram")
        .w_full()
        .gap(4.0)
        .child(chrome::section_title(kit, "Telegram"))
        .child(chrome::muted(
            kit,
            "Official Bot API. Inbound text is answered by the selected agent.",
        ))
        .child(telegram);

    chrome::page(
        kit,
        "settings",
        col()
            .w_full()
            .gap(16.0)
            .child(chrome::section(
                kit,
                "settings-device",
                "Device",
                Some(
                    "Keys stay in a local secrets file. Sync and exported bundles carry ciphertext, not the key.",
                ),
                vec![device, save],
            ))
            .child(chrome::section(
                kit,
                "settings-provider",
                "Provider",
                Some("Presets fill the global base URL and model. API key stays in secrets.json."),
                vec![presets, base, model, litert, key],
            ))
            .child(chrome::section(
                kit,
                "settings-active-agent",
                "Active agent",
                Some(agent_hint.as_str()),
                vec![agent_base, agent_model, save_agent],
            ))
            .child(chrome::section(
                kit,
                "settings-widgets",
                "Widgets",
                Some("Toggle which cards appear on the workspace."),
                vec![tasks, summary, sync_widget, agent],
            ))
            .child(chrome::section(
                kit,
                "settings-sync",
                "Offline sync",
                Some(
                    "Run `cargo run -p sync-host` on a Tailscale or MyFritz machine, or the Worker under sync/worker. Client posts and gets /v1/events.",
                ),
                vec![
                    sync_url,
                    bearer,
                    passphrase,
                    row()
                        .gap(8.0)
                        .child(sync)
                        .child(export)
                        .child(import),
                    bundle,
                ],
            ))
            .child(chrome::section(
                kit,
                "settings-backup",
                "Bundle backup",
                Some(
                    "Copies the encrypted bundle with megacmd or gws when those CLIs are on PATH.",
                ),
                vec![row()
                    .gap(8.0)
                    .child(mega_push)
                    .child(mega_pull)
                    .child(gws_push)
                    .child(gws_pull)],
            ))
            .child(chrome::section(
                kit,
                "settings-channels",
                "Channels",
                Some(
                    "Telegram and WhatsApp reply with the selected agent. Channel tool calls share the chat MCP loop.",
                ),
                vec![telegram_block, whatsapp],
            ))
            .child(chrome::section(
                kit,
                "settings-mcp",
                "MCP",
                Some(
                    "Stdio MCP on desktop. Save settings to persist the command; List MCP tools refreshes now.",
                ),
                vec![mcp, args, mcp_approval, list, tools, save_bottom],
            )),
    )
}

fn preset(kit: &Kit, label: &str, name: &'static str, active: &str) -> El {
    let mark = if active == name { "active" } else { "open" };
    Button::new(format!("{label} · {mark}"))
        .on_press(move |state: &mut State| actions::set_preset(state, name))
        .build(kit)
        .key(format!("preset-{name}"))
}
