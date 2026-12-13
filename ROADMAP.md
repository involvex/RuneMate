# Roadmap

## Now

- [ ] Direct event-log tests for fold order, duplicate ids, settings last-write-wins, merge and outbox invariants (model.rs, log.rs)
- [ ] Bundle import rejects unknown "v" (export writes v:1, import ignores it)
- [ ] UTF-8-safe terminal output truncation and a per-command output cursor (no panic on multibyte output, no stale text)
- [ ] Windows-safe untracked diff (NUL instead of /dev/null) plus diff_file tests
- [ ] Bound the SSE tool-call index before resize (untrusted model output can request a huge allocation)
- [ ] MCP results concatenate all text blocks; initialize errors surface from call_tool
- [ ] Atomic log/secrets writes via temp file + rename (crash cannot leave truncated JSON)
- [ ] Preserve malformed WhatsApp inbox lines instead of silently dropping them
- [ ] One shared split_cmdline helper for the LiteRT and WhatsApp runners
- [ ] Widen device id from 4 to 8-16 bytes to reduce event-id collisions
- [ ] sync-host hardening: HTTP parser/401/cursor tests, bounded request body, CORS headers
- [ ] Cloudflare Worker: declare KV binding, CORS, Set-based dedupe, invalid "after" guard, node:test suite
- [ ] Disable Send/Summarize while busy or empty; disable platform-gated buttons with inline hints
- [ ] Unsaved-draft hint + Discard in Notes/Skills/Memory/Tasks/Projects/Agent editors (no State fields)
- [ ] Error surfacing: danger styling + keyed Dismiss action
- [ ] Enter-to-save on editor fields and keyboard-activatable nav rows
- [ ] Traces level colors/count/zero state; widget cards link to their source sections
- [ ] Tests for chat send/summarize/finish_chat and streamed state (currently untested)
- [ ] Fix rune check (CLI at pinned rev / reconcile accesskit patches) and add wasm-bindgen CLI version check
- [ ] CI workflow: core/app/sync-host tests, rune check --pins-only, wasm cargo check
- [ ] Docs: cargo test -p sync-host in AGENTS.md, rune doctor --manifest-path, pinned wasm-bindgen 0.2.130 + CARGO_TARGET_DIR in README
- [ ] Portable Android icon generation (remove hardcoded absolute path)
- [ ] LiteRT fixture smoke script + tools README

## Later

- [ ] Web persistence via localStorage (wasm load_log returns a fresh bootstrap every call)
- [ ] Versioned crypto envelope (seal KDF metadata + params, v2 import path) and envelope-id sealing; requires sync-host/Worker migration
- [ ] Field-level settings merge instead of whole-record last-write-wins
- [ ] Persist streamed assistant text into the log (only the final text is appended today)
- [ ] Scheduled daily summary with a wall-clock trigger and widget
- [ ] Real WhatsApp pairing verification instead of manual confirm; retry/backoff for the outbox
- [ ] Sync cursor from the POST response and ack hardening (sync_against has dead reads)
- [ ] Android release packaging (signing/versioning) + CI artifact upload
- [ ] Signal/Matrix channel adapters sharing the chat tool loop
- [ ] Split the near-duplicate native PTY/pipe command modules in command.rs

## Done

- [x] Hermetic tests: temp RUNEMATE_HOME and no WhatsApp bridge/network during cargo test (fixes the QR test that fails against a real ~/.runemate)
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
