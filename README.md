# RuneMate

RuneMate is a local-first personal agent harness. The same Rust UI runs on desktop (Linux, Windows, macOS), Android, and the web. Agents, skills, memory, notes, and tasks live in an append-only event log on the device. A provider is any OpenAI-compatible HTTP endpoint, including Ollama and LM Studio on your own machine.

## What you can do

- Talk to one or more named agents. Each agent has a system prompt, attached skills, and a memory scope.
- Keep skills in the app, or import `owner/repo/path` from GitHub.
- Write markdown notes. Fenced code uses rune-kit syntax highlighting.
- Track tasks and ask the selected agent for a daily summary.
- Watch a trace of model rounds and tool calls.
- Point a project at a folder. On desktop, RuneMate reads `git status` and shows the first changed file in a diff view.
- Run one shell command at a time from the Traces page. It stops after 8 seconds. It is not a full terminal.
- Save an MCP stdio command, list its tools, and call one. A chat turn can also call those tools, up to four model rounds.
- Sync the event log to any endpoint that speaks the HTTP contract below, or export an encrypted bundle and copy it yourself.
- Connect a Telegram bot token. Inbound text is answered by the selected agent through the official Bot API.

The window follows the system light and dark appearance through the OpenCode theme.

## What this build does not include

- A personal WhatsApp Web session. The channel seam is the Telegram bot. WhatsApp Web for a personal number is an unofficial client and is not implemented.
- On-device LiteRT. Use an OpenAI-compatible server on the machine instead.
- A deployed Cloudflare Worker, Tailscale, or MyFritz box. The sync client accepts whatever base URL those can expose.
- Megacmd or Google Workspace clients. The encrypted bundle is the file those tools can copy.
- A VT100 terminal.

## Keys

Provider API keys, the sync passphrase, the sync bearer, and the Telegram token are written to `secrets.json` next to `log.json`. They are not events, so they are not sealed into a bundle and they are not uploaded.

Default directory:

- `$RUNEMATE_HOME` if set
- otherwise `~/.runemate` (`%USERPROFILE%\.runemate` on Windows)

`secrets.json` is created with mode `0600` on Unix.

## Sync

`POST /v1/events` and `GET /v1/events?after=<cursor>` with `Authorization: Bearer <secret>`.

The cursor is a server sequence. Each item is an event id, device id, and lamport, plus a passphrase-sealed payload (XChaCha20-Poly1305, key from Argon2id). The server stores ciphertext. Two devices merge by event id.

Offline, unsent events stay in an outbox and go out on the next successful sync. Export bundle writes the same ciphertext to the clipboard field on the Settings page.

## Develop

Rust 1.85 or newer (edition 2024). This repo pins `rune`, `rune-kit`, `rune-theme-opencode`, and every `[patch.crates-io]` crate to one `dev` revision. Move those revisions together.

```sh
cargo test -p runemate-core
cargo test -p app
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

Prerequisites: `ANDROID_HOME` (platforms, build-tools), the NDK, `kotlinc`, `keytool`, and `rustup target add aarch64-linux-android x86_64-linux-android`.

Build a debug APK. This repo does not install or launch it:

```sh
cargo xtask android --abi arm64-v8a
# or: cargo xtask android --abi x86_64
```

Run the printed `adb install` and `am start` commands yourself.

Git status, the command runner, and MCP stdio are desktop-only. The Android UI says so.

### Web

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli
cargo build -p web --target wasm32-unknown-unknown --release
wasm-bindgen --target web --out-dir web/pkg \
  target/wasm32-unknown-unknown/release/web.wasm
python3 -m http.server 4173 --directory web
```

Open the printed local URL. Git, MCP stdio, the command runner, and Telegram polling stay on the desktop app. The web build still shows the same shell and can edit the in-memory log for the session.

## Layout

- `crates/core` (package `runemate-core`) — event log, crypto, sync, provider, git parser, MCP, Telegram
- `crates/app` — shared UI
- `crates/desktop` — native binary and background workers
- `crates/web` — wasm host
- `mobile/android` — manifest
- `xtask` — APK packager (fetches Rune's Kotlin host; it is not vendored)
- `.agents/skills` — Rune UI skills for agents working in this repo
