# RuneMate

RuneMate is a local-first personal agent harness. The same Rust UI runs on desktop (Linux, Windows, macOS), Android, and the web. Agents, skills, memory, notes, and tasks live in an append-only event log on the device. A provider is any OpenAI-compatible HTTP endpoint, including Ollama and LM Studio, or an on-device LiteRT model.

## What you can do

- Talk to one or more named agents. The workspace is keyed into Widgets, Agent, Threads, and Chat sections. The Agent picker marks the active agent, starts a New agent, and Rename agent updates the name. Edit the system prompt there (Save system prompt); each agent also has an optional provider base URL, attached skills, and a memory scope.
- Start a New thread under Threads, switch with the picker, Rename the active title, and Archive ones you are done with (Restore brings them back). Chat shows the active agent · thread. Traces stay scoped to the active thread.
- Keep skills in the app, or import `owner/repo/path` from GitHub. Open a skill to edit it; Attach / Detach toggles it on the active agent (new saves attach automatically).
- Store memory notes with tags. Open one to edit it; set the active agent's memory scope to `all` or a tag so only matching memories enter the system prompt.
- Write markdown notes. Open one to edit it; New clears the editor for a blank draft. Live preview renders below; fenced code uses rune-kit syntax highlighting.
- Track tasks. Open one to edit its title; New clears the editor for a blank draft. Mark done / Mark todo flips status for the daily summary.
- Watch traces for the active thread (keyed Traces + Terminal sections). Levels mark info/warn/error; Clear traces soft-hides the active thread’s entries.
- Point a project at a folder. Open one to edit its name and path; New clears the editor for a blank draft. On desktop, RuneMate reads `git status`, lists changed files, and shows the selected file in a diff view.
- Run an interactive shell session from the Traces page (desktop). Output streams until you stop it.
- Open Settings for keyed sections (Device, Provider, Active agent, Widgets, Offline sync, Bundle backup, Channels, MCP). Provider presets mark active; Save settings sits on Device and again under MCP. Chat turns can call MCP tools (up to four model rounds) and, by default, wait for Approve / Deny in the toolbar before each call. Telegram and WhatsApp share the same tools but deny them while chat approval is on — turn the MCP switch off to let channels run tools. The Traces pane shows the active thread only.
- Sync the event log to any endpoint that speaks the HTTP contract below, or export an encrypted bundle and copy it yourself (megacmd / gws helpers included).
- Connect a Telegram bot token. Inbound text is answered by the selected agent through the official Bot API, including the same MCP tool loop as in-app chat (up to four rounds) when tools are listed.
- Link a personal WhatsApp Web session on desktop (own number, not Business). Replies use the same MCP tools as chat. Session files stay next to `secrets.json`. Optional bridge: `node tools/whatsapp_bridge.mjs` with `@whiskeysockets/baileys`.

The window follows the system light and dark appearance through the OpenCode theme.

## Providers

Presets: Ollama, LM Studio, OpenAI, OpenRouter, LiteRT.

LiteRT uses `litert://local` as the base URL and the model path from Settings. Weights stay on disk. Prefer `tools/.venv` with `ai-edge-litert` (see [`tools/README.md`](tools/README.md)). The app auto-discovers [`tools/litert_runner.py`](tools/litert_runner.py). Override with `RUNEMATE_LITERT`. `tools/fixtures/mnist.tflite` is a numeric smoke model; generative graphs use a sibling `{model}.vocab.txt` / `{model}.tokenizer.json` for encode→invoke→decode (`tools/fixtures/tiny_gen.tflite` covers the tokenizer path offline).

Each agent can override the global base URL and model. Empty agent fields inherit Settings. That is how one agent stays on Ollama while another points at a remote OpenAI-compatible endpoint.

## Keys

Provider API keys, the sync passphrase, the sync bearer, and the Telegram token are written to `secrets.json` next to `log.json`. They are not events, so they are not sealed into a bundle and they are not uploaded.

WhatsApp session state is `whatsapp.session.json` in the same directory.

Default directory:

- `$RUNEMATE_HOME` if set
- otherwise `~/.runemate` (`%USERPROFILE%\.runemate` on Windows)

`secrets.json` is created with mode `0600` on Unix.

## Sync

`POST /v1/events` and `GET /v1/events?after=<cursor>` with `Authorization: Bearer <secret>`.

The cursor is a server sequence. Each item is an event id, device id, and lamport, plus a passphrase-sealed payload (XChaCha20-Poly1305, key from Argon2id). The server stores ciphertext. Two devices merge by event id.

Offline, unsent events stay in an outbox and go out on the next successful sync. Export bundle writes the same ciphertext to the clipboard field on the Settings page.

### Local sync-host

```sh
cargo run -p sync-host
# optional: RUNEMATE_SYNC_BIND=0.0.0.0:8787 RUNEMATE_SYNC_BEARER=secret
```

Reach that process over Tailscale or MyFritz. Point Settings → Sync URL at `http://<host>:8787`.

### Cloudflare Worker

See [sync/worker](sync/worker). Same routes. Do not deploy unless you choose to.

### Bundle backup

Settings → Bundle backup runs `mega-put` / `mega-get` or `gws drive files upload|download` when those CLIs are on `PATH`. Account credentials stay with those tools / `secrets.json`, never in the event log.

## Develop

Rust 1.85 or newer (edition 2024). This repo pins `rune`, `rune-kit`, `rune-theme-opencode`, and every `[patch.crates-io]` crate to one `dev` revision. Move those revisions together.

```sh
cargo test -p runemate-core
cargo test -p app
cargo test -p sync-host
rune check
rune dev
```

`rune dev` hot-patches `crates/app/src/view.rs` and `crates/app/src/ui/**/*.rs`. Changing `State` or a function signature restarts the process.

Install the CLI at the same revision as `Cargo.toml`:

```sh
cargo install --git https://github.com/anomalyco/rune --rev <rev> rune-cli
```

### Windows

The native binary is `runemate`, built from the `desktop` package. Use the MSVC toolchain (`x86_64-pc-windows-msvc`). The GNU toolchain also needs MinGW-w64 binutils on `PATH` because `windows-link` imports with `raw-dylib`. Upstream notes: install [MSYS2](https://www.msys2.org), run `pacman -S mingw-w64-ucrt-x86_64-binutils`, and put `C:\msys64\ucrt64\bin` on `PATH`.

### Android

The manifest uses `Theme.DeviceDefault.NoActionBar`, `adjustNothing`, `dev.rune.RuneActivity` (`singleTask`), `dev.rune.lib_name` = `runemate`, and clipboard authority `dev.involvex.runemate.rune.clipboard`.

Prerequisites: `ANDROID_HOME` (platforms, build-tools), the NDK, `kotlinc` on `PATH`, `keytool`, and `rustup target add aarch64-linux-android x86_64-linux-android`. The xtask reads `CARGO_TARGET_DIR` when set.

Build a debug APK. This repo does not install or launch it:

```sh
cargo xtask android --abi arm64-v8a
# or: cargo xtask android --abi x86_64
```

`cargo xtask android` resolves `kotlinc` from `PATH`, `RUNEMATE_KOTLINC`, or `%LOCALAPPDATA%\kotlin\kotlinc\bin`. Run the printed `adb install` and `am start` commands yourself after a successful APK build.

Git status, the interactive terminal, MCP stdio, Telegram polling, and WhatsApp linking are desktop-only. The Android UI says so where it matters.

### Web

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli
cargo build -p web --target wasm32-unknown-unknown --release
wasm-bindgen --target web --out-dir web/pkg \
  target/wasm32-unknown-unknown/release/web.wasm
python3 -m http.server 4173 --directory web
```

Open the printed local URL. Git, MCP stdio, the terminal, Telegram, and WhatsApp stay on the desktop app. The web build still shows the same shell and can edit the in-memory log for the session.

## Layout

- `crates/core` (package `runemate-core`) — event log, crypto, sync, provider, LiteRT path, git parser, MCP, Telegram, WhatsApp, backup helpers
- `crates/app` — shared UI
- `crates/desktop` — native binary and background workers
- `crates/sync-host` — ciphertext HTTP host
- `crates/web` — wasm host
- `sync/worker` — Cloudflare Worker
- `mobile/android` — manifest
- `xtask` — APK packager (fetches Rune's Kotlin host; it is not vendored)
- `.agents/skills` — Rune UI skills for agents working in this repo
