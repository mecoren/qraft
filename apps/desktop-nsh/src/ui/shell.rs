//! 壳层：32 px 标题栏 + 侧栏 + 主区 + 浮层 / Toast。
//!
//! 布局对齐 Qraft Tauri / GPUI（标题栏 32、侧栏 224/56、工具页 px-3 pt-2 pb-3），
//! 交互工艺对齐 Argus（即时 hover/press、焦点环、浮层动效、减少动效）。

use nsh_base::title_bar;
use nsh_core::{desktop::TitleBarStyle, geometry::px, prelude::*};

use crate::catalog;
use crate::i18n::{self, tr};
use crate::icons;
use crate::motion;
use crate::state::{self, Overlay, View};
use crate::theme::{self, Theme};
use crate::tokens;
use crate::ui::{kit, overlays, sidebar, welcome};

/// 应用根：对外层读取 i18n / 主题修订号，任何主题或语言变更都整树重建。
pub fn app_root() -> impl IntoElement {
    let _ = i18n::revision();
    let t = theme::theme();
    let (width, height) = state::window_logical_size();
    view()
        .w(px(width))
        .h(px(height))
        .flex()
        .flex_col()
        .relative()
        .overflow_hidden()
        .bg(t.background)
        .text_color(t.foreground)
        .font_family(state::font_ui_family())
        .text_size(px(tokens::FONT_BODY))
        .child(titlebar())
        .child(dynamic(|| body()))
        .child(dynamic(|| overlays::overlay_layer()))
        .child(dynamic(|| overlays::toast_layer()))
}

/// 自绘标题栏（32 px）：品牌 + 当前工具 / 浮层名 + 原生窗控（nsh 自动避让）。
fn titlebar() -> impl IntoElement {
    let t = theme::theme();
    let state = state::shell();
    let center = titlebar_center(&state, &t);
    title_bar()
        .h(px(tokens::TITLEBAR_HEIGHT))
        .min_h(px(tokens::TITLEBAR_HEIGHT))
        .flex_shrink_0()
        .w_full()
        .flex()
        .items_center()
        .bg(t.sidebar)
        .border_b_1()
        .border_b_color(t.sidebar_border)
        .text_color(t.sidebar_foreground)
        .child(
            view()
                .h_full()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(tokens::SPACE_XXS))
                .pl(px(tokens::SPACE_LG))
                .pr(px(tokens::SPACE_MD))
                .child(icons::icon("logo", tokens::ICON_MD, t.sidebar_foreground))
                .child(
                    text("Qraft")
                        .text_size(px(tokens::FONT_SMALL))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.foreground),
                ),
        )
        .child(
            view()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .child(center),
        )
}

fn titlebar_center(state: &state::ShellState, t: &Theme) -> AnyElement {
    if let Some(overlay) = state.overlay {
        let label = match overlay {
            Overlay::Palette => tr("命令面板"),
            Overlay::Search => tr("搜索工具、设置与页面"),
            Overlay::Settings => tr("设置"),
            Overlay::About => tr("关于"),
            Overlay::Update => tr("检查更新"),
        };
        return view()
            .flex()
            .items_center()
            .gap(px(tokens::SPACE_MD))
            .h_full()
            .child(
                text(label)
                    .text_size(px(tokens::FONT_SMALL))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.muted_foreground),
            )
            .into_element();
    }

    if state.view == View::Tool
        && let Some(entry) = state.current_tool.as_deref().and_then(catalog::find)
    {
        return view()
            .flex()
            .items_center()
            .gap(px(tokens::SPACE_MD))
            .h_full()
            .px(px(tokens::SPACE_XS))
            .child(icons::adaptive(entry.icon, tokens::ICON_MD, || {
                theme::theme().muted_foreground
            }))
            .child(
                text(catalog::display_name(entry))
                    .text_size(px(tokens::FONT_SMALL))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.muted_foreground)
                    .whitespace_nowrap(),
            )
            .into_element();
    }

    if state.view == View::Extensions {
        return titlebar_label("puzzle", tr("扩展"), t);
    }
    if state.view == View::History {
        return titlebar_label("history", tr("历史"), t);
    }
    view().into_element()
}

fn titlebar_label(icon: &'static str, label: &'static str, t: &Theme) -> AnyElement {
    view()
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_MD))
        .h_full()
        .child(icons::icon(icon, tokens::ICON_MD, t.muted_foreground))
        .child(
            text(label)
                .text_size(px(tokens::FONT_SMALL))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.muted_foreground),
        )
        .into_element()
}

/// 标题栏 + 侧栏 + 主区；读取壳层信号，状态变化时整块重建。
fn body() -> AnyElement {
    let state = state::shell();
    let t = theme::theme();
    let collapsed = state.sidebar_collapsed || state::window_width() < 760.;
    let sidebar_width = if collapsed {
        tokens::SIDEBAR_COLLAPSED
    } else {
        tokens::SIDEBAR_WIDTH
    };

    view()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .w_full()
        .flex()
        .overflow_hidden()
        .child(
            view()
                .w(px(sidebar_width))
                .h_full()
                .min_h_0()
                .flex_shrink_0()
                .transition_all()
                .duration(motion::duration(motion::SIDEBAR_COLLAPSE_MS))
                .ease_out()
                .child(dynamic(move || sidebar::render(collapsed))),
        )
        .child(
            view()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .bg(t.background)
                .child(dynamic(move || main_content())),
        )
        .into_element()
}

fn main_content() -> AnyElement {
    let state = state::shell();
    match state.view {
        View::Welcome => welcome::render().into_element(),
        View::Tool => tool_panel().into_element(),
        View::Extensions => overlays::extensions_page().into_element(),
        View::History => overlays::history_page().into_element(),
    }
}

/// 工具页：统一工具引擎面板（目录头部 + 配置栏 + 左右分栏 + 执行状态）。
fn tool_panel() -> impl IntoElement {
    let Some(entry) = state::current_entry() else {
        return view()
            .flex_1()
            .min_h_0()
            .child(kit::empty_state("search", tr("打开工具"), None));
    };
    crate::tools::ensure_session(entry.id);
    view()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .flex()
        .flex_col()
        .px(px(tokens::TOOL_PANEL_PX))
        .pt(px(tokens::TOOL_PANEL_PT))
        .pb(px(tokens::TOOL_PANEL_PB))
        .child(crate::tools::view::render(entry))
}

/// 在独立窗口打开工具（对齐 Tauri / GPUI popout）：共享全局信号与主题。
pub fn open_popout_tool(id: &'static str) {
    let Some(entry) = catalog::find(id) else {
        return;
    };
    let (width, height) = catalog::popout_size(entry);
    let title = format!("{} · Qraft", catalog::display_name(entry));
    let opened = nsh_core::element::desktop::open_window(
        nsh_core::element::desktop::window()
            .id(format!("tool:{id}"))
            .title(title)
            .default_size(nsh_core::geometry::size(px(width), px(height)))
            .content(move || {
                state::init();
                register_shortcuts();
                let t = theme::theme();
                view()
                    .size_full()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .bg(t.background)
                    .text_color(t.foreground)
                    .font_family(state::font_ui_family())
                    .text_size(px(tokens::FONT_BODY))
                    .child(
                        view()
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .px(px(tokens::TOOL_PANEL_PX))
                            .pt(px(tokens::TOOL_PANEL_PT))
                            .pb(px(tokens::TOOL_PANEL_PB))
                            .child(crate::tools::view::render(entry)),
                    )
            }),
    );
    if let Some(window) = opened {
        window.focus();
    }
}

/// nsh 隐藏系统标题栏，但保留原生窗控；高度 32 与 Qraft 一致。
pub fn window_title_bar() -> nsh_core::desktop::TitleBarOptions {
    let mut options = nsh_core::desktop::TitleBarOptions::default();
    options.style = TitleBarStyle::Hidden;
    options.height = Some(px(tokens::TITLEBAR_HEIGHT));
    options
}

/// 注册全局快捷键（仅一次）。
pub fn register_shortcuts() {
    use nsh_core::{
        element::{KeyOptions, KeyScope, on_key_with},
        keymap::When,
    };
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let bind = |text: &'static str, handler: fn()| {
            let options = KeyOptions {
                scope: KeyScope::App,
                when: When::Always,
                ..Default::default()
            };
            on_key_with(text, options, move |_: &str| handler());
        };
        bind("ctrl+b", state::toggle_sidebar);
        bind("ctrl+k", || state::toggle_overlay(Overlay::Palette));
        bind("ctrl+p", || state::toggle_overlay(Overlay::Palette));
        bind("ctrl+,", || state::toggle_overlay(Overlay::Settings));
        bind("ctrl+h", state::show_history);
        bind("ctrl+shift+f", || state::open_overlay(Overlay::Search));
        bind("ctrl+l", || crate::tools::shortcut_clear_input());
        bind("ctrl+enter", || crate::tools::shortcut_execute());
        bind("ctrl+shift+c", || crate::tools::shortcut_copy_output());
        bind("ctrl+s", || crate::tools::shortcut_save());
        bind("ctrl+o", || crate::tools::shortcut_open_file());
        bind("escape", close_topmost);
    });
}

fn close_topmost() {
    if state::shell().overlay.is_some() {
        state::close_overlay();
    } else if state::shell().view == View::Tool {
        crate::tools::shortcut_clear_input();
    }
}
