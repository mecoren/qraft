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
use gpui::component::scroll::ScrollableElement as _;
use gpui::component::{ActiveTheme, Disableable, Icon, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, Focusable as _, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement, StatefulInteractiveElement, Styled, TestSupportExt, Window, div,
    px,
};

use crate::i18n;
use crate::ui::interaction;
use crate::ui::shell::{
    MATCH_BATCH_SIZE, QraftShell, SearchAction, SearchMode, SearchResult, TextSearchGroup,
    TextSearchMatch,
};

const WIDTH: f32 = 768.;
const HEIGHT: f32 = 560.;

/// 渲染全局搜索面板（遮罩由 `overlays` 负责）。
#[allow(clippy::too_many_lines)]
pub fn render(shell: &QraftShell, window: &Window, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let mode = shell.global_mode();
    let results = shell.global_results(cx);
    let text_groups = if mode == SearchMode::Text && !shell.global_query().trim().is_empty() {
        shell.text_groups(cx)
    } else {
        Vec::new()
    };
    let has_more = mode == SearchMode::Text && shell.text_search_has_more(cx);
    // 命中高亮与搜索使用同一组选项（大小写 / 整词 / 正则）；非法正则不高亮。
    let matcher = (mode == SearchMode::Text)
        .then(|| {
            search_matcher(
                shell.global_query(),
                shell.global_case_sensitive(),
                shell.global_whole_word(),
                shell.global_regex(),
            )
        })
        .flatten();
    let selection = shell
        .global_selection()
        .min(results.len().saturating_sub(1));
    // 文本模式显示文件内命中总数，功能模式即结果数。
    let count = if mode == SearchMode::Text {
        text_groups.iter().map(|group| group.count).sum()
    } else {
        results.len()
    };
    let loaded_count: usize = text_groups.iter().map(|group| group.matches.len()).sum();
    let regex_invalid = shell.global_regex_invalid();

    let mut list = div()
        .id("global-results")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(shell.search_scroll())
        .vertical_scrollbar(shell.search_scroll())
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
                .text_size(gpui::rems(14.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(if regex_invalid {
                    i18n::t(lang, "chrome.search_dialog.invalid_regex").to_string()
                } else if mode == SearchMode::Text {
                    if shell.editor_tab_count(cx) == 0 {
                        i18n::t(lang, "chrome.search_dialog.need_editor_file").to_string()
                    } else if shell.global_query().trim().is_empty() {
                        i18n::t(lang, "chrome.search_dialog.text_search_hint").to_string()
                    } else {
                        i18n::t_with(
                            lang,
                            "chrome.search_dialog.no_matches",
                            &[("query", shell.global_query())],
                        )
                    }
                } else {
                    i18n::t_with(
                        lang,
                        "chrome.search_dialog.no_matches",
                        &[("query", shell.global_query())],
                    )
                }),
        );
    } else if mode == SearchMode::Text {
        let mut row_index = 0usize;
        for group in &text_groups {
            if group.matches.is_empty() {
                continue;
            }
            list = list.child(text_group_header(shell, group, cx));
            for hit in &group.matches {
                list = list.child(text_match_row(
                    shell,
                    group,
                    hit,
                    row_index,
                    row_index == selection,
                    matcher.as_ref(),
                    cx,
                ));
                row_index += 1;
            }
        }
        if has_more {
            list = list.child(load_more_row(shell, cx));
        }
    } else {
        let lang = shell.lang();
        let mut last_kind = None;
        for (index, result) in results.iter().enumerate() {
            if last_kind != Some(result.kind) {
                last_kind = Some(result.kind);
                list = list.child(
                    div()
                        .px(px(12.))
                        .pt(px(8.))
                        .pb(px(4.))
                        .text_size(gpui::rems(11.0 / 15.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, result.kind.group_key())),
                );
            }
            list = list.child(result_row(shell, result, index, index == selection, cx));
        }
    }

    let toggles = if mode == SearchMode::Text {
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(toggle_button(
                shell,
                "search-replace",
                "replace",
                "chrome.search_dialog.toggle_replace",
                shell.global_show_replace(),
                false,
                window,
                cx,
                QraftShell::toggle_search_replace,
            ))
            .child(toggle_button(
                shell,
                "search-case",
                "case-sensitive",
                "chrome.search_dialog.match_case",
                shell.global_case_sensitive(),
                false,
                window,
                cx,
                QraftShell::toggle_search_case,
            ))
            .child(toggle_button(
                shell,
                "search-word",
                "whole-word",
                "chrome.search_dialog.match_word",
                shell.global_whole_word(),
                false,
                window,
                cx,
                QraftShell::toggle_search_whole_word,
            ))
            .child(toggle_button(
                shell,
                "search-regex",
                "regex",
                "chrome.search_dialog.match_regex",
                shell.global_regex(),
                regex_invalid,
                window,
                cx,
                QraftShell::toggle_search_regex,
            ))
    } else {
        div()
    };

    let replace_row = if mode == SearchMode::Text && shell.global_show_replace() {
        let can_replace = !text_groups.is_empty();
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .py(px(8.))
            .border_b_1()
            .border_color(theme.border)
            .child(
                Icon::empty()
                    .path(crate::ui::icon_path("replace"))
                    .size(px(14.))
                    .text_color(theme.muted_foreground),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(shell.global_replace_input()).h(px(32.)).w_full()),
            )
            .child(
                Button::new("replace-all")
                    .small()
                    .primary()
                    .h(px(32.))
                    .icon(
                        Icon::empty()
                            .path(crate::ui::icon_path("replace-all"))
                            .size(px(14.)),
                    )
                    .label(i18n::t(lang, "chrome.search_dialog.replace_all"))
                    .disabled(!can_replace)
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
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.popover)
        .shadow(crate::theme::palette_shadow())
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            let replace_focused = this.global_show_replace()
                && this.global_mode() == SearchMode::Text
                && this
                    .global_replace_input()
                    .read(cx)
                    .focus_handle(cx)
                    .is_focused(window);
            // Enter/Space 属于聚焦中的开关按钮，面板捕获阶段不得抢走激活键。
            let toggle_focused = [
                "search-replace",
                "search-case",
                "search-word",
                "search-regex",
            ]
            .iter()
            .any(|id| this.row_focus(*id, cx).is_focused(window));
            match event.keystroke.key.as_str() {
                "escape" => {
                    cx.stop_propagation();
                    this.close_overlay(window, cx);
                }
                "down" if !replace_focused && !toggle_focused => {
                    cx.stop_propagation();
                    this.move_global_selection(1, cx);
                }
                "up" if !replace_focused && !toggle_focused => {
                    cx.stop_propagation();
                    this.move_global_selection(-1, cx);
                }
                "enter" if !replace_focused && !toggle_focused => {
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
                .items_center()
                .gap(px(8.))
                .h(px(48.))
                .px(px(12.))
                .border_b_1()
                .border_color(theme.border)
                .child(
                    // 与 Tauri QuickPick `leading` 同形:muted 分段容器 + 选中白底阴影。
                    div()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .p(px(2.))
                        .rounded(px(6.))
                        .bg(theme.muted)
                        .child(mode_button(
                            shell,
                            SearchMode::Feature,
                            i18n::t(lang, "chrome.search_dialog.mode_feature"),
                            "search",
                            mode,
                            window,
                            cx,
                        ))
                        .child(mode_button(
                            shell,
                            SearchMode::Text,
                            i18n::t(lang, "chrome.search_dialog.mode_text"),
                            "file-text",
                            mode,
                            window,
                            cx,
                        )),
                )
                .child(
                    div().flex_1().min_w_0().child(
                        Input::new(shell.global_input())
                            .appearance(false)
                            .small()
                            .h(px(44.))
                            .w_full(),
                    ),
                )
                .child(toggles)
                .child({
                    let focus = shell.row_focus("search-close", cx);
                    div()
                        .id("search-close")
                        .relative()
                        .role(gpui::Role::Button)
                        .track_focus(&focus)
                        .when(focus.is_focused(window), |this| {
                            this.child(interaction::focus_ring(theme.primary.opacity(0.6), 5.))
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(26.))
                        .rounded(px(6.))
                        .text_color(theme.muted_foreground)
                        .aria_label(i18n::t(lang, "chrome.search_dialog.footer_close"))
                        .hover(move |style| style.bg(theme.accent))
                        .active(move |style| style.bg(theme.list_active))
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                            if interaction::handle_tab(event, window, cx) {
                                return;
                            }
                            if interaction::is_activate_key(event) {
                                this.close_overlay(window, cx);
                            }
                        }))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.close_overlay(window, cx);
                        }))
                        .child(Icon::empty().path(crate::ui::icon_path("x")).size(px(14.)))
                }),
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
                .px(px(16.))
                .py(px(8.))
                .border_t_1()
                .border_color(theme.border)
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(16.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(crate::ui::kbd_chip("↑", theme))
                                .child(crate::ui::kbd_chip("↓", theme))
                                .child(i18n::t(lang, "chrome.search_dialog.footer_navigate")),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(crate::ui::kbd_chip("Enter", theme))
                                .child(i18n::t(lang, "chrome.search_dialog.footer_confirm")),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(crate::ui::kbd_chip("Esc", theme))
                                .child(i18n::t(lang, "chrome.search_dialog.footer_close")),
                        ),
                )
                .child(if mode == SearchMode::Text {
                    i18n::t_with(
                        lang,
                        "chrome.command_footer.loaded_count",
                        &[
                            ("loaded", &loaded_count.to_string()),
                            ("total", &count.to_string()),
                        ],
                    )
                } else {
                    i18n::t_with(
                        lang,
                        "chrome.command_footer.count",
                        &[("count", &count.to_string())],
                    )
                }),
        )
        .into_any_element()
}

fn mode_button(
    shell: &QraftShell,
    mode: SearchMode,
    label: &'static str,
    icon: &'static str,
    active: SearchMode,
    window: &Window,
    cx: &Context<QraftShell>,
) -> AnyElement {
    let theme = cx.theme();
    let selected = mode == active;
    let key = match mode {
        SearchMode::Feature => "search-mode-feature",
        SearchMode::Text => "search-mode-text",
    };
    let focus = shell.row_focus(key, cx);
    div()
        .id(gpui::SharedString::from(format!("search-mode-{label}")))
        .relative()
        .role(gpui::Role::Tab)
        .aria_label(label)
        .aria_selected(selected)
        .track_focus(&focus)
        .when(focus.is_focused(window), |this| {
            this.child(interaction::focus_ring(theme.primary.opacity(0.6), 5.))
        })
        .flex()
        .items_center()
        .gap(px(4.))
        .h(px(28.))
        .px(px(8.))
        .rounded(px(6.))
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(if selected {
            theme.foreground
        } else {
            theme.muted_foreground
        })
        .when(selected, |this| {
            this.bg(theme.background).shadow(vec![
                gpui::BoxShadow::new(gpui::px(0.), gpui::px(1.), gpui::black().opacity(0.08))
                    .blur_radius(gpui::px(2.)),
            ])
        })
        .when(!selected, |this| {
            this.hover(move |style| style.text_color(theme.foreground))
        })
        .on_key_down(
            cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                if interaction::handle_tab(event, window, cx) {
                    return;
                }
                if interaction::is_activate_key(event) {
                    this.set_search_mode(mode, window, cx);
                }
            }),
        )
        .on_click(cx.listener(move |this, _, window, cx| {
            this.set_search_mode(mode, window, cx);
        }))
        .child(Icon::empty().path(crate::ui::icon_path(icon)).size(px(14.)))
        .child(label)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)] // 样式/语义/焦点/键盘回调均需宿主上下文
fn toggle_button(
    shell: &QraftShell,
    id: &'static str,
    icon: &'static str,
    label_key: &'static str,
    active: bool,
    invalid: bool,
    window: &Window,
    cx: &Context<QraftShell>,
    toggle: fn(&mut QraftShell, &mut Context<QraftShell>),
) -> AnyElement {
    let theme = cx.theme();
    let label = i18n::t(i18n::current(), label_key).to_string();
    let tooltip_label = label.clone();
    let focus = shell.row_focus(id, cx);
    div()
        .id(id)
        .relative()
        .role(gpui::Role::Button)
        .aria_label(label)
        .aria_selected(active)
        .track_focus(&focus)
        .when(focus.is_focused(window), |this| {
            this.child(interaction::focus_ring(theme.primary.opacity(0.65), 5.))
        })
        .tooltip(move |window, cx| crate::ui::tooltip(tooltip_label.clone()).build(window, cx))
        .flex()
        .items_center()
        .justify_center()
        .size(px(28.))
        .rounded(px(6.))
        .cursor_pointer()
        .when(active, |this| {
            this.bg(theme.primary.opacity(0.18))
                .border_1()
                .border_color(theme.primary.opacity(0.45))
        })
        .when(invalid, |this| this.border_1().border_color(theme.danger))
        .text_color(if invalid {
            theme.danger
        } else if active {
            theme.primary
        } else {
            theme.muted_foreground
        })
        .hover(move |style| style.bg(theme.accent))
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            if interaction::handle_tab(event, window, cx) {
                return;
            }
            if interaction::is_activate_key(event) {
                cx.stop_propagation();
                toggle(this, cx);
            }
        }))
        .on_click(cx.listener(move |this, _, _, cx| toggle(this, cx)))
        .child(Icon::empty().path(crate::ui::icon_path(icon)).size(px(14.)))
        .into_any_element()
}

/// 文本结果的文件分组标题：文件名 + 可选「替换该文件」 + 命中计数。
fn text_group_header(
    shell: &QraftShell,
    group: &TextSearchGroup,
    cx: &Context<QraftShell>,
) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let title = group.title.clone();
    let tab_id = group.tab_id;
    let replace_open = shell.global_show_replace();
    let count_label = if group.truncated {
        i18n::t_with(
            lang,
            "chrome.search_dialog.lines_progress",
            &[
                ("current", &group.matches.len().to_string()),
                ("total", &group.count.to_string()),
            ],
        )
    } else {
        i18n::t_with(
            lang,
            "chrome.search_dialog.lines_count",
            &[("count", &group.count.to_string())],
        )
    };
    let replace_title = i18n::t_with(
        lang,
        "chrome.search_dialog.replace_file_title",
        &[("title", &title)],
    );
    let toast_title = title.clone();

    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(8.))
        .py(px(6.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(gpui::rems(12.0 / 15.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme.muted_foreground)
                .child(title),
        )
        .when(replace_open, |this| {
            this.child(
                div()
                    .id(gpui::SharedString::from(format!(
                        "search-replace-file-{tab_id}"
                    )))
                    .role(gpui::Role::Button)
                    .aria_label(replace_title)
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(20.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .text_color(theme.muted_foreground)
                    .hover(move |style| style.bg(theme.accent))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.replace_global_in_file(tab_id, &toast_title, window, cx);
                    }))
                    .child(
                        Icon::empty()
                            .path(crate::ui::icon_path("replace"))
                            .size(px(12.)),
                    ),
            )
        })
        .child(
            div()
                .flex_shrink_0()
                .px(px(6.))
                .py(px(2.))
                .rounded(px(6.))
                .bg(theme.muted)
                .text_size(gpui::rems(11.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(count_label),
        )
        .into_any_element()
}

/// 文本命中行：行号 + 行内容，点击跳到对应 Tab 行。
fn text_match_row(
    shell: &QraftShell,
    group: &TextSearchGroup,
    hit: &TextSearchMatch,
    index: usize,
    selected: bool,
    matcher: Option<&regex::Regex>,
    cx: &Context<QraftShell>,
) -> AnyElement {
    let theme = cx.theme();
    let action = SearchAction::EditorLocation {
        tab_id: group.tab_id,
        line: hit.line,
    };
    let query = shell.global_query().to_string();
    let click_query = query;
    let aria = format!("{}:{}: {}", group.title, hit.line, hit.content);

    div()
        .id(gpui::SharedString::from(format!("search-match-{index}")))
        .role(gpui::Role::Button)
        .aria_label(aria)
        .aria_selected(selected)
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(32.))
        .px(px(12.))
        .when(selected, |this| this.bg(theme.sidebar_accent))
        .hover(move |style| style.bg(theme.accent))
        .active(move |style| style.bg(theme.list_active))
        .on_click(cx.listener(move |this, _, window, cx| {
            this.activate_search_result(action, &click_query, window, cx);
        }))
        .child(
            div()
                .w(px(32.))
                .flex_shrink_0()
                .text_right()
                .font_family(theme.mono_font_family.clone())
                .text_size(gpui::rems(11.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(hit.line.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .child(highlighted_content(hit.content.as_str(), matcher, theme)),
        )
        .into_any_element()
}

/// 按当前匹配选项（大小写 / 整词 / 正则）构造命中高亮用的正则。
fn search_matcher(
    query: &str,
    case_sensitive: bool,
    whole_word: bool,
    regex_mode: bool,
) -> Option<regex::Regex> {
    let needle = query.trim();
    if needle.is_empty() {
        return None;
    }
    let mut pattern = if regex_mode {
        needle.to_string()
    } else {
        regex::escape(needle)
    };
    if whole_word {
        pattern = format!(r"\b(?:{pattern})\b");
    }
    regex::RegexBuilder::new(&pattern)
        .case_insensitive(!case_sensitive)
        .build()
        .ok()
}

/// 文本命中行内高亮：Tauri `.search-text-match-inline`（半透明橙黄）。
///
/// 逐段拼接为 nowrap flex 行；超长内容按行裁剪（不换行），与搜索面板单行结果一致。
fn highlighted_content(
    content: &str,
    matcher: Option<&regex::Regex>,
    theme: &gpui::component::Theme,
) -> AnyElement {
    let plain = |text: String| {
        div()
            .flex_shrink_0()
            .text_size(gpui::rems(12.0 / 15.0))
            .font_family(theme.mono_font_family.clone())
            .text_color(theme.foreground)
            .child(text)
    };
    let Some(matcher) = matcher else {
        return div()
            .flex()
            .items_center()
            .child(plain(content.to_string()))
            .into_any_element();
    };

    let mut segments: Vec<AnyElement> = Vec::new();
    let mut cursor = 0usize;
    for found in matcher.find_iter(content) {
        let (start, end) = (found.start(), found.end());
        if start < cursor || start == end {
            continue;
        }
        if start > cursor {
            segments.push(plain(content[cursor..start].to_string()).into_any_element());
        }
        segments.push(
            div()
                .flex_shrink_0()
                .rounded(px(6.))
                .bg(gpui::hsla(24., 1., 0.5, 0.38))
                .text_size(gpui::rems(12.0 / 15.0))
                .font_family(theme.mono_font_family.clone())
                .text_color(theme.foreground)
                .child(content[start..end].to_string())
                .into_any_element(),
        );
        cursor = end;
    }
    if cursor < content.len() {
        segments.push(plain(content[cursor..].to_string()).into_any_element());
    }
    if segments.is_empty() {
        segments.push(plain(content.to_string()).into_any_element());
    }
    div()
        .flex()
        .items_center()
        .whitespace_nowrap()
        .children(segments)
        .into_any_element()
}

/// 底部「加载更多命中」行。
fn load_more_row(shell: &QraftShell, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let label = format!(
        "{} · {}",
        i18n::t(lang, "chrome.search_dialog.too_many_hits"),
        i18n::t_with(
            lang,
            "chrome.search_dialog.load_more_count",
            &[("count", &MATCH_BATCH_SIZE.to_string())],
        )
    );
    div()
        .id("search-load-more")
        .role(gpui::Role::Button)
        .aria_label(label.clone())
        .flex()
        .items_center()
        .justify_center()
        .w_full()
        .px(px(24.))
        .py(px(8.))
        .cursor_pointer()
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(theme.muted_foreground)
        .hover(move |style| style.text_color(theme.foreground))
        .on_click(cx.listener(|this, _, _, cx| this.load_more_text(cx)))
        .child(label)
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
        .h(px(48.))
        .px(px(12.))
        .when(selected, |this| this.bg(theme.sidebar_accent))
        .hover(move |style| style.bg(theme.accent))
        .active(move |style| style.bg(theme.list_active))
        .on_click(cx.listener(move |this, _, window, cx| {
            this.activate_search_result(action, &query, window, cx);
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
                        .text_size(gpui::rems(14.0 / 15.0))
                        .text_color(theme.foreground)
                        .whitespace_nowrap()
                        .truncate()
                        .child(result.title.clone()),
                )
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .whitespace_nowrap()
                        .truncate()
                        .child(result.subtitle.clone()),
                ),
        )
        .when(!result.group.is_empty(), |this| {
            this.child(
                div()
                    .flex_shrink_0()
                    .px(px(6.))
                    .py(px(2.))
                    .rounded(px(6.))
                    .bg(theme.muted)
                    .text_size(gpui::rems(11.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(result.group.clone()),
            )
        })
        .into_any_element()
}
