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
        .font_family(tokens::FONT_SANS_FAMILY)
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
                .duration(motion::SIDEBAR_COLLAPSE_MS)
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

/// 工具页：N1 先提供目录头部与真实空态，N2 起接入统一工具引擎面板。
fn tool_panel() -> impl IntoElement {
    let t = theme::theme();
    let Some(entry) = state::current_entry() else {
        return view()
            .flex_1()
            .min_h_0()
            .child(kit::empty_state("search", tr("打开工具"), None));
    };
    let state = state::shell();
    view()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .flex()
        .flex_col()
        .px(px(tokens::TOOL_PANEL_PX))
        .pt(px(tokens::TOOL_PANEL_PT))
        .pb(px(tokens::TOOL_PANEL_PB))
        .child(
            kit::card()
                .flex_1()
                .min_h_0()
                .child(
                    view()
                        .h(px(48.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(tokens::SPACE_MD))
                        .px(px(tokens::SPACE_LG))
                        .border_b_1()
                        .border_b_color(t.border)
                        .child(
                            view()
                                .flex()
                                .items_center()
                                .justify_center()
                                .w(px(32.))
                                .h(px(32.))
                                .rounded(px(tokens::RADIUS_MD))
                                .bg(theme::mix(t.card, t.primary, 0.1))
                                .child(icons::icon(entry.icon, tokens::ICON_MD, t.primary)),
                        )
                        .child(
                            view()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(1.))
                                .child(
                                    text(catalog::display_name(entry))
                                        .text_size(px(tokens::FONT_BODY))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(t.foreground),
                                )
                                .child(
                                    text(catalog::display_description(entry))
                                        .text_size(px(tokens::FONT_CAPTION))
                                        .text_color(t.muted_foreground)
                                        .max_w(px(680.)),
                                ),
                        )
                        .child(
                            nsh_base::button()
                                .w(px(30.))
                                .h(px(30.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(tokens::RADIUS_SM))
                                .hover(move |s| s.bg(theme::theme().muted))
                                .accessibility_label(tr("收藏 / 取消收藏"))
                                .on_press(move || state::toggle_favorite(entry.id))
                                .child(icons::adaptive("star", tokens::ICON_MD, move || {
                                    if state::is_favorite(entry.id) {
                                        theme::theme().primary
                                    } else {
                                        theme::theme().muted_foreground
                                    }
                                })),
                        ),
                )
                .child(kit::empty_state(
                    entry.icon,
                    tr("待接入工具引擎"),
                    Some(format!(
                        "{} · {}",
                        entry.id,
                        if state.view == View::Tool {
                            tr("执行")
                        } else {
                            ""
                        }
                    )),
                )),
        )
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
