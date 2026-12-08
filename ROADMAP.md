# Roadmap

## Now

- [ ] Install `kotlinc` and finish `cargo xtask android --abi arm64-v8a` packaging (Rust `.so` already builds)

## Later

- [ ] Optional Baileys / RUNEMATE_WHATSAPP bridge packaging
- [ ] Optional ConPTY / Unix PTY upgrade for richer terminal escape handling

## Done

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
- [x] On-device LiteRT provider path (`litert://local` + model path / runner)
- [x] Interactive desktop terminal session
- [x] Ciphertext `sync-host` + Cloudflare Worker for GET/POST `/v1/events`
- [x] Encrypted bundle backup via megacmd and gws
- [x] Personal WhatsApp Web text channel (session outside the log)
- [x] Android Rust `librunemate.so` for `aarch64-linux-android`; xtask respects `CARGO_TARGET_DIR`
