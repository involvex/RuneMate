# Roadmap

## Now

- [ ] (empty)

## Later

- [ ] (empty)

## Done

- [x] Workspace sectioning (keyed Widgets/Agent/Threads/Chat sections)
- [x] Traces page polish (keyed Traces/Terminal sections; Clear soft-hides active thread)
- [x] Settings section polish (keyed Device/Provider/Agent/Widgets/Sync/Backup/Channels/MCP; active presets)
- [x] Interactive agent system prompt editor (workspace TextArea + Save system prompt)
- [x] Interactive Projects open/edit + New blank editor (list marks editing/open; Save name/path)
- [x] Interactive Tasks open/edit + New blank editor (list marks editing/open; Mark done / Mark todo)
- [x] Interactive agent picker polish (active/open marks, New agent, Rename agent)
- [x] Interactive Threads rename (title field + Rename for the active open thread)
- [x] Interactive Threads create + archive (picker marks active; Restore for archived)
- [x] Interactive Notes open/edit + New blank editor (list marks editing/open; live markdown preview)
- [x] MCP tool approval before chat execution (toolbar Approve/Deny; channels deny while approval is on)
- [x] Interactive Memory open/edit + active-agent memory_scope UX
- [x] Interactive Skills attach/detach + editor load for the active agent
- [x] MCP auto-list on save/startup + Traces scoped to the active thread
- [x] Channel MCP tools (Telegram / WhatsApp replies share the chat 4-round tool loop + traces)
- [x] Projects git file picker (select any changed file for the diff pane)
- [x] Generative LLM .tflite tokenizer path (sibling vocab / tokenizer.json encode→invoke→decode)
- [x] ConPTY / Unix PTY terminal session with ANSI/CR sanitization for the traces pane
- [x] Live WhatsApp QR from `whatsapp.session.json` (worker reload + mono matrix in Settings)
- [x] Shared Rune shell for desktop, Android, and web (`runemate` binary)
- [x] Append-only event log for agents, threads, skills, memory, notes, tasks, projects, traces
- [x] OpenAI-compatible chat (Ollama / LM Studio presets) with a 4-round tool loop
- [x] Skills in-app and GitHub `owner/repo/path` import
- [x] Desktop git status + first-file diff, MCP stdio
- [x] Passphrase-sealed sync client and encrypted bundle; keys in `secrets.json`
- [x] Telegram Bot API long-poll answered by the selected agent
- [x] Widgets, daily summary prompt, markdown notes, system light/dark theme
- [x] Web crate depends on `app` only under `wasm32`
- [x] Silence unread `Job` fields on wasm32
- [x] Per-agent OpenAI-compatible base URL
- [x] On-device LiteRT (`ai_edge_litert` + `tools/litert_runner.py` + fixture model invoke)
- [x] Interactive desktop terminal session
- [x] Ciphertext `sync-host` + Cloudflare Worker for GET/POST `/v1/events`
- [x] Encrypted bundle backup via megacmd and gws
- [x] Personal WhatsApp Web bridge (`tools/whatsapp_bridge.mjs` + Baileys doctor)
- [x] Android arm64 APK via `cargo xtask android --abi arm64-v8a` (print adb; do not run it)
