//! Browser host. The view is the same one desktop and Android use.
//! Git, MCP stdio, the command runner, and Telegram polling stay on the desktop app.

#![forbid(unsafe_code)]

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    rune::App::new(runemate::desktop_spec()).run();
}
