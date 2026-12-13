//! OpenCode shell: title strip, toolbar, sidebar / narrow nav, and the active page.

use rune::{Cx, El, ScrollSpec, Spring, TextStyle, col, el, row, spacer, text};
use rune_kit::{Button, Kit};

use crate::Screen;
use crate::State;
use crate::actions;
use crate::ui::{lists, projects, settings, traces, workspace};

const TITLEBAR_H: f32 = 28.0;
const TOOLBAR_H: f32 = 50.0;
const SIDEBAR_W: f32 = 220.0;
const NAV_ROW_H: f32 = 44.0;
const NARROW_MAX: f32 = 720.0;
const RADIUS: f32 = 6.0;
const SPRING: Spring = Spring::new(0.28, 0.0);

pub const FONT_UI: TextStyle = TextStyle::new(12.0, 440.0).lh(16.0);
pub const FONT_UI_SEMIBOLD: TextStyle = TextStyle::new(12.0, 600.0).lh(16.0);
pub const FONT_MD: TextStyle = TextStyle::new(14.0, 600.0).lh(19.0).tracking(-0.05);
/// Monospace blocks for a scannable WhatsApp QR matrix.
pub const FONT_QR: TextStyle = TextStyle::new(6.0, 500.0).lh(7.0).mono();

fn titlebar_h() -> f32 {
    if cfg!(any(target_os = "macos", target_os = "windows")) {
        TITLEBAR_H
    } else {
        0.0
    }
}

pub fn narrow(cx: &Cx<State>) -> bool {
    cx.window_size().0 < NARROW_MAX
}

pub fn root(state: &State, cx: &mut Cx<State>) -> El {
    let dark = cx.system_dark();
    let kit = rune_theme_opencode::kit(dark);
    let [top, right, bottom, left] = cx.safe_area();
    let bottom_pad = bottom.max(cx.keyboard_inset());
    let is_narrow = narrow(cx);

    let title_strip = el()
        .key("titlebar")
        .w_full()
        .h(titlebar_h())
        .fill(kit.c.bg_deep);

    let status = if state.error.is_empty() {
        state.status.clone()
    } else {
        state.error.clone()
    };
    let mut toolbar = row()
        .key("toolbar")
        .w_full()
        .h(TOOLBAR_H)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .fill(kit.c.bg_deep);
    if is_narrow {
        toolbar = toolbar.child(
            Button::new(if state.nav_open { "Close" } else { "Menu" })
                .on_press(|state: &mut State| actions::toggle_nav(state))
                .build(&kit)
                .key("nav-toggle"),
        );
    }
    toolbar = toolbar
        .child(text(crate::TITLE).font(FONT_MD).color(kit.c.text_base))
        .child(spacer());
    if let Some(pending) = &state.pending_mcp {
        let args = pending.arguments.chars().take(48).collect::<String>();
        let detail = if args.is_empty() {
            pending.name.clone()
        } else {
            format!("{} · {args}", pending.name)
        };
        toolbar = toolbar
            .child(
                text(detail)
                    .font(FONT_UI)
                    .color(kit.c.text_muted)
                    .key("mcp-pending"),
            )
            .child(
                Button::new("Approve")
                    .on_press(|state: &mut State| actions::approve_mcp(state))
                    .build(&kit)
                    .key("mcp-approve"),
            )
            .child(
                Button::new("Deny")
                    .on_press(|state: &mut State| actions::deny_mcp(state))
                    .build(&kit)
                    .key("mcp-deny"),
            );
    }
    toolbar = toolbar.child(
        text(status)
            .font(FONT_UI)
            .color(kit.c.text_muted)
            .key("status"),
    );

    let page = match state.screen {
        Screen::Workspace => workspace::page(state, &kit, is_narrow),
        Screen::Projects => projects::page(state, &kit),
        Screen::Skills => lists::skills(state, &kit),
        Screen::Memory => lists::memory(state, &kit),
        Screen::Notes => lists::notes(state, &kit),
        Screen::Tasks => lists::tasks(state, &kit),
        Screen::Traces => traces::page(state, &kit),
        Screen::Settings => settings::page(state, &kit),
    };

    let content = col()
        .key("content")
        .w_full()
        .h_full()
        .fill(kit.c.layer_01)
        .child(page);

    let body = if is_narrow {
        if state.nav_open {
            col()
                .key("body")
                .w_full()
                .grow(1.0)
                .child(nav_sheet(state, &kit))
        } else {
            col()
                .key("body")
                .w_full()
                .grow(1.0)
                .child(content)
        }
    } else {
        row()
            .key("body")
            .w_full()
            .grow(1.0)
            .child(sidebar(state, &kit))
            .child(el().w(1.0).h_full().fill(kit.c.border_muted))
            .child(content)
    };

    col()
        .w_full()
        .h_full()
        .pt(top)
        .pr(right)
        .pb(bottom_pad)
        .pl(left)
        .fill(kit.c.bg_base)
        .child(title_strip)
        .child(toolbar)
        .child(el().w_full().h(1.0).fill(kit.c.border_muted))
        .child(body)
}

fn sidebar(state: &State, kit: &Kit) -> El {
    nav_list(state, kit, false)
        .key("sidebar")
        .w(SIDEBAR_W)
        .h_full()
        .padding(8.0)
        .gap(4.0)
        .fill(kit.c.bg_base)
}

fn nav_sheet(state: &State, kit: &Kit) -> El {
    nav_list(state, kit, true)
        .key("nav-sheet")
        .w_full()
        .h_full()
        .padding(12.0)
        .gap(6.0)
        .fill(kit.c.bg_base)
        .scroll(ScrollSpec::default())
}

fn nav_list(state: &State, kit: &Kit, tall: bool) -> El {
    col()
        .w_full()
        .h_full()
        .child(nav(
            kit,
            "Workspace",
            "nav-workspace",
            state.screen == Screen::Workspace,
            Screen::Workspace,
            tall,
        ))
        .child(nav(
            kit,
            "Projects",
            "nav-projects",
            state.screen == Screen::Projects,
            Screen::Projects,
            tall,
        ))
        .child(nav(
            kit,
            "Skills",
            "nav-skills",
            state.screen == Screen::Skills,
            Screen::Skills,
            tall,
        ))
        .child(nav(
            kit,
            "Memory",
            "nav-memory",
            state.screen == Screen::Memory,
            Screen::Memory,
            tall,
        ))
        .child(nav(
            kit,
            "Notes",
            "nav-notes",
            state.screen == Screen::Notes,
            Screen::Notes,
            tall,
        ))
        .child(nav(
            kit,
            "Tasks",
            "nav-tasks",
            state.screen == Screen::Tasks,
            Screen::Tasks,
            tall,
        ))
        .child(nav(
            kit,
            "Traces",
            "nav-traces",
            state.screen == Screen::Traces,
            Screen::Traces,
            tall,
        ))
        .child(nav(
            kit,
            "Settings",
            "nav-settings",
            state.screen == Screen::Settings,
            Screen::Settings,
            tall,
        ))
}

fn nav(
    kit: &Kit,
    label: &'static str,
    key: &'static str,
    selected: bool,
    screen: Screen,
    tall: bool,
) -> El {
    let bg = if selected {
        kit.c.layer_01
    } else {
        kit.c.bg_base.alpha(0.0)
    };
    let height = if tall { NAV_ROW_H } else { 32.0 };
    row()
        .key(key)
        .w_full()
        .h(height)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(RADIUS)
        .fill(bg)
        .motion(SPRING)
        .on_press(move |state: &mut State| actions::go(state, screen))
        .child(el().size(8.0, 8.0).radius(4.0).fill(if selected {
            kit.c.bg_accent
        } else {
            kit.c.border_base
        }))
        .child(
            text(label)
                .font(if selected { FONT_UI_SEMIBOLD } else { FONT_UI })
                .color(if selected {
                    kit.c.text_base
                } else {
                    kit.c.text_muted
                }),
        )
}

pub fn page(kit: &Kit, key: &'static str, body: El) -> El {
    let _ = kit;
    col()
        .key(key)
        .w_full()
        .h_full()
        .padding(16.0)
        .gap(12.0)
        .scroll(ScrollSpec::default())
        .child(body)
}

pub fn section_title(kit: &Kit, label: &str) -> El {
    text(label.to_string()).font(FONT_MD).color(kit.c.text_base)
}

pub fn muted(kit: &Kit, label: &str) -> El {
    text(label.to_string())
        .font(FONT_UI)
        .color(kit.c.text_muted)
        .wrap()
}

/// Keyed Settings / list block: title, optional hint, then children.
pub fn section(kit: &Kit, key: &str, title: &str, hint: Option<&str>, children: Vec<El>) -> El {
    let mut body = col()
        .key(key.to_string())
        .w_full()
        .gap(8.0)
        .child(section_title(kit, title));
    if let Some(hint) = hint {
        body = body.child(muted(kit, hint));
    }
    for child in children {
        body = body.child(child);
    }
    body
}
