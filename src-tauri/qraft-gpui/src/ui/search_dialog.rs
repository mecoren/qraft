//! 全局搜索面板（Ctrl+Shift+F）。
//!
//! 对齐 Tauri `SearchDialog.tsx` 的主路径：
//! - 「功能 / 文本」双模式；功能模式索引工具、页面、设置分区、关于分区；
//! - 文本模式搜索当前文本编辑器缓冲区（逐行命中），支持「全部替换」；
//! - 输入框前导模式按钮、大小写 / 正则 / 替换开关、底部键位提示与结果计数。
//!
//! 真正的跨文件搜索与分页替换属于编辑器工作区能力，本版先覆盖当前打开文档。

use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::input::Input;
use gpui::component::{ActiveTheme, Icon, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, div, px,
};

use crate::i18n;
use crate::ui::shell::{QraftShell, SearchMode, SearchResult};

const WIDTH: f32 = 768.;
const HEIGHT: f32 = 560.;

/// 渲染全局搜索面板（遮罩由 `overlays` 负责）。
#[allow(clippy::too_many_lines)]
pub fn render(shell: &QraftShell, _window: &mut Window, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let mode = shell.global_mode();
    let results = shell.global_results(cx);
    let selection = shell
        .global_selection()
        .min(results.len().saturating_sub(1));
    let count = results.len();
    let regex_invalid = shell.global_regex_invalid();

    let mut list = div()
        .id("global-results")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .py(px(4.));

    if results.is_empty() {
        list = list.child(
            div()
                .w_full()
                .px(px(24.))
                .py(px(48.))
                .text_center()
                .text_size(px(14.))
                .text_color(theme.muted_foreground)
                .child(if regex_invalid {
                    i18n::t(lang, "chrome.search_dialog.invalid_regex").to_string()
                } else if mode == SearchMode::Text {
                    i18n::t(lang, "chrome.search_dialog.need_editor_file").to_string()
                } else {
                    i18n::t_with(
                        lang,
                        "chrome.search_dialog.no_matches",
                        &[("query", shell.global_query())],
                    )
                }),
        );
    } else {
        for (index, result) in results.iter().enumerate() {
            list = list.child(result_row(shell, result, index, index == selection, cx));
        }
    }

    let toggles = if mode == SearchMode::Text {
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(toggle_button(
                "search-case",
                "case-sensitive",
                shell.global_case_sensitive(),
                false,
                cx,
                QraftShell::toggle_search_case,
            ))
            .child(toggle_button(
                "search-word",
                "whole-word",
                shell.global_whole_word(),
                false,
                cx,
                QraftShell::toggle_search_whole_word,
            ))
            .child(toggle_button(
                "search-regex",
                "regex",
                shell.global_regex(),
                regex_invalid,
                cx,
                QraftShell::toggle_search_regex,
            ))
            .child(toggle_button(
                "search-replace",
                "replace",
                shell.global_show_replace(),
                false,
                cx,
                QraftShell::toggle_search_replace,
            ))
    } else {
        div()
    };

    let replace_row = if mode == SearchMode::Text && shell.global_show_replace() {
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(12.))
            .pb(px(6.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(shell.global_replace_input()).small().w_full()),
            )
            .child(
                Button::new("replace-all")
                    .small()
                    .secondary()
                    .label(i18n::t(lang, "chrome.search_dialog.replace_all"))
                    .on_click(cx.listener(|this, _, window, cx| this.replace_global(window, cx))),
            )
    } else {
        div()
    };

    div()
        .id("search-panel")
        .test_support()
        .track_focus(shell.overlay_focus())
        .w(px(WIDTH))
        .h(px(HEIGHT))
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(12.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.popover)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            match event.keystroke.key.as_str() {
                "escape" => {
                    cx.stop_propagation();
                    this.close_overlay(window, cx);
                }
                "down" => {
                    cx.stop_propagation();
                    this.move_global_selection(1, cx);
                }
                "up" => {
                    cx.stop_propagation();
                    this.move_global_selection(-1, cx);
                }
                "enter" => {
                    cx.stop_propagation();
                    this.confirm_global_search(window, cx);
                }
                _ => {}
            }
        }))
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap(px(6.))
                .p(px(12.))
                .border_b_1()
                .border_color(theme.border)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(mode_button(
                            SearchMode::Feature,
                            i18n::t(lang, "chrome.search_dialog.mode_feature"),
                            "search",
                            mode,
                            cx,
                        ))
                        .child(mode_button(
                            SearchMode::Text,
                            i18n::t(lang, "chrome.search_dialog.mode_text"),
                            "file-text",
                            mode,
                            cx,
                        ))
                        .child(div().flex_1())
                        .child(toggles),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(Input::new(shell.global_input()).small().w_full()),
                        )
                        .child(
                            div()
                                .id("search-close")
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(26.))
                                .rounded(px(5.))
                                .text_color(theme.muted_foreground)
                                .aria_label(i18n::t(lang, "chrome.search_dialog.footer_close"))
                                .hover(move |style| style.bg(theme.secondary))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.close_overlay(window, cx);
                                }))
                                .child(Icon::empty().path(crate::ui::icon_path("x")).size(px(14.))),
                        ),
                ),
        )
        .child(replace_row)
        .child(list)
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .px(px(12.))
                .py(px(6.))
                .border_t_1()
                .border_color(theme.border)
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(2.))
                                .child(kbd("↑", theme))
                                .child(kbd("↓", theme))
                                .child(i18n::t(lang, "chrome.search_dialog.footer_navigate")),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(2.))
                                .child(kbd("Enter", theme))
                                .child(i18n::t(lang, "chrome.search_dialog.footer_confirm")),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(2.))
                                .child(kbd("Esc", theme))
                                .child(i18n::t(lang, "chrome.search_dialog.footer_close")),
                        ),
                )
                .child(if mode == SearchMode::Text {
                    i18n::t_with(
                        lang,
                        "chrome.search_dialog.lines_count",
                        &[("count", &count.to_string())],
                    )
                } else {
                    i18n::t_with(
                        lang,
                        "chrome.search_dialog.results_count",
                        &[("count", &count.to_string())],
                    )
                }),
        )
        .into_any_element()
}

fn mode_button(
    mode: SearchMode,
    label: &'static str,
    icon: &'static str,
    active: SearchMode,
    cx: &Context<QraftShell>,
) -> AnyElement {
    let theme = cx.theme();
    let selected = mode == active;
    div()
        .id(gpui::SharedString::from(format!("search-mode-{label}")))
        .flex()
        .items_center()
        .gap(px(5.))
        .h(px(26.))
        .px(px(8.))
        .rounded(px(6.))
        .text_size(px(12.))
        .text_color(if selected {
            theme.primary
        } else {
            theme.foreground
        })
        .when(selected, |this| {
            this.bg(theme.primary.opacity(0.1))
                .border_1()
                .border_color(theme.primary.opacity(0.3))
        })
        .hover(move |style| style.bg(theme.secondary))
        .on_click(cx.listener(move |this, _, window, cx| {
            this.set_search_mode(mode, window, cx);
        }))
        .child(Icon::empty().path(crate::ui::icon_path(icon)).size(px(14.)))
        .child(label)
        .into_any_element()
}

fn toggle_button(
    id: &'static str,
    icon: &'static str,
    active: bool,
    invalid: bool,
    cx: &Context<QraftShell>,
    toggle: impl Fn(&mut QraftShell, &mut Context<QraftShell>) + 'static,
) -> AnyElement {
    let theme = cx.theme();
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(24.))
        .rounded(px(5.))
        .when(active, |this| this.bg(theme.primary.opacity(0.12)))
        .when(invalid, |this| this.border_1().border_color(theme.danger))
        .text_color(if invalid {
            theme.danger
        } else if active {
            theme.primary
        } else {
            theme.muted_foreground
        })
        .hover(move |style| style.bg(theme.secondary))
        .on_click(cx.listener(move |this, _, _, cx| toggle(this, cx)))
        .child(Icon::empty().path(crate::ui::icon_path(icon)).size(px(14.)))
        .into_any_element()
}

fn result_row(
    shell: &QraftShell,
    result: &SearchResult,
    index: usize,
    selected: bool,
    cx: &Context<QraftShell>,
) -> AnyElement {
    let theme = cx.theme();
    let action = result.action;
    let query = shell.global_query().to_string();
    div()
        .id(gpui::SharedString::from(format!("search-result-{index}")))
        .role(gpui::Role::Button)
        .aria_label(result.title.clone())
        .aria_selected(selected)
        .flex()
        .items_center()
        .gap(px(10.))
        .h(px(46.))
        .px(px(12.))
        .when(selected, |this| this.bg(theme.primary.opacity(0.1)))
        .hover(move |style| style.bg(theme.secondary))
        .on_click(cx.listener(move |this, _, window, cx| {
            this.activate_search_result(action, query.clone(), window, cx);
        }))
        .child(
            Icon::empty()
                .path(crate::ui::icon_path(result.icon))
                .size(px(16.))
                .text_color(if selected {
                    theme.primary
                } else {
                    theme.muted_foreground
                }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(theme.foreground)
                        .whitespace_nowrap()
                        .truncate()
                        .child(result.title.clone()),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted_foreground)
                        .whitespace_nowrap()
                        .truncate()
                        .child(result.subtitle.clone()),
                ),
        )
        .into_any_element()
}

fn kbd(label: &'static str, theme: &gpui::component::Theme) -> AnyElement {
    div()
        .px(px(4.))
        .rounded(px(3.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.muted)
        .text_size(px(10.))
        .child(label)
        .into_any_element()
}
