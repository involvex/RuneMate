# AGENTS.md

## Commands

- `rune dev` — desktop hot reload / watch-and-restart
- `rune check` — verify pins and `cargo check`
- `cargo test -p runemate-core` — core unit tests
- `cargo test -p app` — headless shell tests
- `cargo run -p sync-host` — local ciphertext sync host (`RUNEMATE_SYNC_BIND`, `RUNEMATE_SYNC_BEARER`)
- `cargo xtask android --abi arm64-v8a` — build APK (no adb); set `RUNEMATE_KOTLINC` if needed
- APK output (when `CARGO_TARGET_DIR` is set): `$CARGO_TARGET_DIR/android/app/arm64-v8a/app-arm64-v8a.apk`

## Layout

- `crates/app` — shared UI (`view.rs` is hot-patchable)
- `crates/core` — event log, providers, channels, sync client
- `crates/desktop` — thin native binary (`runemate`)
- `crates/sync-host` — GET/POST `/v1/events` ciphertext host
- `crates/web` — wasm host
- `sync/worker` — Cloudflare Worker with the same sync contract
- `mobile/android` — AndroidManifest.xml, launcher icons under `res/`
- `xtask` — cross-platform APK packager
- `.agents/skills` — project agent skills

## Conventions

- Keep `rune`, `rune-kit`, `rune-theme-opencode`, and every `[patch.crates-io]` entry on one URL + rev.
- Prefer `rune_theme_opencode::kit` semantic colors over raw hex.
- Pad with `Cx::safe_area()` and `Cx::keyboard_inset()`.

## Gotchas

- Do not vendor Rune Kotlin sources; xtask fetches them for the pinned rev.
- Do not run `adb install` / `am start` from agents; print the commands instead.
- Android launcher icons: `python mobile/android/gen_icons.py` then `cargo xtask android`; grant storage/all-files in system settings after install (manifest declares them).
- Project skill `rune-ui` is the native UI skill; it is not the personal OpenCode ui-outline skill.
- A wasm build of `app` still typechecks `Job`, but only the native worker reads its fields.
- WhatsApp Web for a personal number is unofficial and can risk an account ban; session files stay next to `secrets.json`.

## Current work

- See `ROADMAP.md`.
- API keys live in `secrets.json`, never in the event log.

## Skills

- `.agents/skills/rune-ui/SKILL.md`
- `.agents/skills/rune-cli/SKILL.md`
- `.agents/skills/rune-kit/SKILL.md`
- `.agents/skills/rune-android/SKILL.md`

## Learned preferences

## Learned workspace facts
