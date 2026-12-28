//! 全局浮层：命令面板（Ctrl+K）、设置（Ctrl+,）、关于与全局搜索。
//!
//! 三者共用同一套「遮罩 + 居中面板 + Esc 关闭」骨架，同一时刻只开一个
//! （`QraftShell::overlay` 单槽位）。设置/关于面板自己持有焦点，Esc 走
//! `capture_key_down`，不依赖 gpui-component 的 Dialog 栈；M2 换成正式
//! 模态栈时只需替换外壳，内容函数可原样复用。动效对齐 Argus：遮罩
//! 167ms、面板入场 83ms 淡入、退场 100ms 淡出。

use gpui::component::input::Input;
use gpui::component::scroll::ScrollableElement as _;
use gpui::component::{ActiveTheme, Icon, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, FontWeight, HighlightStyle, Hsla,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, StyledText, TestSupportExt, Window, div, hsla, px,
};

use crate::i18n;
use crate::ui::motion;
use crate::ui::shell::{Overlay, PaletteAction, QraftShell};

const COMMAND_PALETTE_WIDTH: f32 = 768.;
const COMMAND_PALETTE_HEIGHT: f32 = 560.;

/// 渲染当前浮层（含遮罩）。`leaving` 为真时只播退场画面，不再响应拖动。
#[allow(clippy::too_many_lines)] // 单一浮层骨架
pub fn render(
    shell: &QraftShell,
    overlay: Overlay,
    leaving: bool,
    window: &mut Window,
    cx: &Context<QraftShell>,
) -> AnyElement {
    let viewport = crate::ui::tools::config::viewport_size(window);
    let rect = shell.overlay_rect(overlay, viewport);
    let content = match overlay {
        Overlay::CommandPalette => command_palette(shell, cx),
        Overlay::Settings => crate::ui::settings::render(shell, window, cx),
        Overlay::About => crate::ui::about::render(shell, window, cx),
        Overlay::Search => crate::ui::search_dialog::render(shell, window, cx),
    };

    // 设置 / 关于可拖动缩放：面板包在绝对定位盒里；其余浮层固定居中。
    let panel = if let Some(rect) = rect {
        div()
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.width))
            .h(px(rect.height))
            .flex()
            .child(content)
    } else {
        div().flex().child(content)
    };

    let panel: AnyElement = if cx.reduce_motion() {
        panel.into_any_element()
    } else if leaving {
        panel
            .with_animation(
                "qraft-panel-out",
                Animation::new(motion::PANEL_EXIT_FADE),
                |this, progress| this.opacity(1.0 - progress),
            )
            .into_any_element()
    } else {
        panel
            .with_animation(
                "qraft-panel-in",
                Animation::new(motion::PANEL_ENTER_FADE),
                Styled::opacity,
            )
            .into_any_element()
    };

    // 遮罩单独做 167ms 淡入 / 淡出，与面板入场 83ms / 退场 100ms 分离。
    let scrim = div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .bg(hsla(0., 0., 0., 0.8));
    let scrim: AnyElement = if cx.reduce_motion() {
        scrim.into_any_element()
    } else if leaving {
        scrim
            .with_animation(
                "qraft-scrim-out",
                Animation::new(motion::SCRIM_FADE),
                |this, progress| this.opacity(1.0 - progress),
            )
            .into_any_element()
    } else {
        scrim
            .with_animation(
                "qraft-scrim-in",
                Animation::new(motion::SCRIM_FADE),
                Styled::opacity,
            )
            .into_any_element()
    };

    // 更新弹窗叠在关于面板之上：Tauri 在 AboutDialog 打开时再弹一层 UpdateDialog。
    // 单槽位 `Overlay` 仍保持 About，关闭更新弹窗只清 update_status，不关关于页。
    let update_layer: Option<AnyElement> = if overlay == Overlay::About
        && shell.update_dialog_open()
        && let Some(dialog) = crate::ui::about::update_dialog(shell, shell.lang(), cx)
    {
        let dialog: AnyElement = if cx.reduce_motion() {
            dialog
        } else {
            div()
                .child(dialog)
                .with_animation(
                    "qraft-update-dialog-in",
                    Animation::new(motion::PANEL_ENTER_FADE),
                    Styled::opacity,
                )
                .into_any_element()
        };
        Some(
            div()
                .id("qraft-update-layer")
                .test_support()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .bg(hsla(0., 0., 0., 0.55))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                // 安装期间点击遮罩不关闭（Tauri 同语义）。
                                if !this.update_installing() {
                                    this.dismiss_update(cx);
                                }
                                cx.stop_propagation();
                            }),
                        ),
                )
                .child(dialog)
                .into_any_element(),
        )
    } else {
        None
    };

    div()
        .id("qraft-overlay")
        .test_support()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, _, window, cx| {
                this.close_overlay(window, cx);
            }),
        )
        .on_mouse_move(cx.listener(
            |this: &mut QraftShell, event: &gpui::MouseMoveEvent, window, cx| {
                if this.is_overlay_dragging() {
                    let viewport = crate::ui::tools::config::viewport_size(window);
                    this.update_overlay_drag(event.position, viewport, cx);
                }
            },
        ))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this: &mut QraftShell, _, _, cx| this.end_overlay_drag(cx)),
        )
        .child(scrim)
        .child(panel)
        .children(update_layer)
        .into_any_element()
}

/// 面板骨架：固定宽高、圆角边框、焦点与 Esc 处理。
fn panel(
    id: &'static str,
    width: f32,
    height: f32,
    shell: &QraftShell,
    cx: &Context<QraftShell>,
    is_palette: bool,
) -> impl ParentElement + IntoElement {
    let theme = cx.theme();
    div()
        .id(id)
        .test_support()
        .track_focus(shell.overlay_focus())
        .w(px(width))
        .h(px(height))
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(12.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.popover)
        .shadow(crate::theme::palette_shadow())
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .capture_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            match event.keystroke.key.as_str() {
                "escape" => {
                    cx.stop_propagation();
                    // 更新弹窗叠在关于页之上：Esc 只关弹窗，不关关于页；
                    // 下载中 dismiss_update 自身拒绝，Esc 等同于无效。
                    if this.update_dialog_open() {
                        this.dismiss_update(cx);
                    } else {
                        this.close_overlay(window, cx);
                    }
                }
                "down" if is_palette => {
                    cx.stop_propagation();
                    this.move_palette_selection(1, cx);
                }
                "up" if is_palette => {
                    cx.stop_propagation();
                    this.move_palette_selection(-1, cx);
                }
                "enter" if is_palette => {
                    cx.stop_propagation();
                    this.confirm_palette(window, cx);
                }
                _ => {}
            }
        }))
}

// ---------------------------------------------------------------------------
// 命令面板
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_lines)] // 单一视图树，拆分会割裂布局阅读顺序
fn command_palette(shell: &QraftShell, cx: &Context<QraftShell>) -> AnyElement {
    let theme = cx.theme();
    let results = shell.palette_results();
    let clipboard = shell.clipboard_detections();
    let clipboard_len = clipboard.len();
    let selected = if shell.palette_selection_active() {
        shell.palette_selection()
    } else {
        usize::MAX
    };
    let lang = shell.lang();
    let query = shell.palette_query();

    let mut list = div()
        .id("command-palette-list")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(shell.palette_scroll())
        .vertical_scrollbar(shell.palette_scroll())
        .py(px(4.));

    // 剪贴板检测组（Tauri 命令面板第一组）；点击先把原文交给目标工具。
    if clipboard_len > 0 {
        list = list.child(
            div()
                .px(px(8.))
                .py(px(6.))
                .text_size(gpui::rems(12.0 / 15.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "chrome.palette.detect_clipboard")),
        );
        for (index, detection) in clipboard.iter().enumerate() {
            let is_selected = index == selected;
            let background = if is_selected {
                theme.accent
            } else {
                theme.popover
            };
            let tool_id = detection.tool_id;
            let entry = crate::catalog::find(tool_id);
            let name = entry.map_or(tool_id, |entry| crate::catalog::name(entry, lang));
            let reason = i18n::t(lang, detection.reason);
            let name_color = if is_selected {
                theme.accent_foreground
            } else {
                theme.foreground
            };
            let mut row = div()
                .id(format!("palette-detect-{tool_id}"))
                .test_support()
                .relative()
                .role(gpui::Role::Button)
                .aria_label(name)
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(48.))
                .px(px(12.))
                .bg(background)
                .when(is_selected, |this| {
                    this.child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(px(2.))
                            .bg(theme.primary),
                    )
                })
                .hover(move |style| style.bg(theme.accent))
                .on_click(cx.listener(move |this, _, window, cx| {
                    let text = this.detected_text().to_string();
                    if !text.is_empty() {
                        this.request_handoff(tool_id, text);
                    }
                    this.open_tool(tool_id, window, cx);
                }));
            if let Some(entry) = entry {
                row = row.child(
                    Icon::empty()
                        .path(crate::ui::icon_path(entry.icon))
                        .size(px(16.))
                        .text_color(if is_selected {
                            theme.accent_foreground
                        } else {
                            theme.muted_foreground
                        }),
                );
            }
            row = row.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .truncate()
                            .text_size(gpui::rems(14.0 / 15.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(name_color)
                            .child(name),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(theme.muted_foreground)
                            .child(reason),
                    ),
            );
            if let Some(entry) = entry {
                let category_key = format!("catalog.categories.{}", entry.category.id());
                row = row.child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .h(px(18.))
                        .px(px(6.))
                        .rounded(px(6.))
                        .bg(theme.muted)
                        .text_size(gpui::rems(11.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, &category_key)),
                );
            }
            list = list.child(row);
        }
    }

    if results.is_empty() && clipboard_len == 0 {
        list = list.child(
            div()
                .id("command-palette-empty")
                .test_support()
                .px(px(24.))
                .py(px(48.))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.))
                .text_center()
                .text_size(gpui::rems(14.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(
                    div()
                        .id("palette-empty-icon")
                        .test_support()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(38.))
                        .rounded(px(10.))
                        .bg(theme.secondary)
                        .child(
                            Icon::empty()
                                .path(crate::ui::icon_path("search"))
                                .size(px(18.))
                                .text_color(theme.muted_foreground.opacity(0.7)),
                        ),
                )
                .child(i18n::t(lang, "chrome.palette.no_match")),
        );
    } else if !results.is_empty() {
        list = list.child(
            div()
                .px(px(8.))
                .py(px(6.))
                .text_size(gpui::rems(12.0 / 15.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "chrome.palette.group_tools")),
        );
        for (index, entry) in results.iter().enumerate() {
            let is_selected = clipboard_len + index == selected;
            let background = if is_selected {
                theme.accent
            } else {
                theme.popover
            };
            let name_color = if is_selected {
                theme.accent_foreground
            } else {
                theme.foreground
            };
            let category_key = format!("catalog.categories.{}", entry.category.id());
            let id = entry.id;

            list = list.child(
                div()
                    .id(format!("palette-item-{id}"))
                    .test_support()
                    .relative()
                    .role(gpui::Role::Button)
                    .aria_label(crate::catalog::name(entry, lang))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(48.))
                    .px(px(12.))
                    .bg(background)
                    .when(is_selected, |this| {
                        this.child(
                            div()
                                .absolute()
                                .left_0()
                                .top_0()
                                .bottom_0()
                                .w(px(2.))
                                .bg(theme.primary),
                        )
                    })
                    .hover(move |style| style.bg(theme.accent))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.open_entry(id, window, cx)),
                    )
                    .child(
                        Icon::empty()
                            .path(crate::ui::icon_path(entry.icon))
                            .size(px(16.))
                            .text_color(if is_selected {
                                theme.accent_foreground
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
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(name_color)
                                    .child(palette_highlighted_text(
                                        crate::catalog::name(entry, lang),
                                        query,
                                        if is_selected {
                                            theme.accent_foreground
                                        } else {
                                            theme.primary
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(gpui::rems(12.0 / 15.0))
                                    .text_color(theme.muted_foreground)
                                    .child(palette_highlighted_text(
                                        crate::catalog::description(entry, lang),
                                        query,
                                        if is_selected {
                                            theme.accent_foreground
                                        } else {
                                            theme.primary
                                        },
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .h(px(18.))
                            .px(px(6.))
                            .rounded(px(6.))
                            .bg(theme.muted)
                            .text_size(gpui::rems(11.0 / 15.0))
                            .text_color(theme.muted_foreground)
                            .child(i18n::t(lang, &category_key)),
                    ),
            );
        }
    }

    // 操作区（固定项）：欢迎页 / 历史 / 设置 / 弹出当前工具 / 清空历史。
    let tools_len = clipboard_len + results.len();
    list = list.child(
        div()
            .px(px(8.))
            .py(px(6.))
            .text_size(gpui::rems(12.0 / 15.0))
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(theme.muted_foreground)
            .child(i18n::t(lang, "chrome.palette.group_actions")),
    );
    let actions = shell.palette_actions();
    for (index, action) in actions.iter().enumerate() {
        let (icon, key) = match action {
            PaletteAction::Home => ("house", "chrome.palette.back_home"),
            PaletteAction::History => ("clock-arrow-down", "chrome.palette.open_history"),
            PaletteAction::Settings => ("settings", "chrome.palette.open_settings"),
            PaletteAction::Popout => ("square-arrow-out-up-right", "chrome.palette.popout_current"),
            PaletteAction::ClearHistory => ("trash-2", "chrome.palette.clear_history"),
        };
        let selected =
            shell.palette_selection_active() && shell.palette_selection() == tools_len + index;
        list = list.child(
            div()
                .id(format!("palette-action-{index}"))
                .relative()
                .role(gpui::Role::Button)
                .aria_label(i18n::t(lang, key))
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(32.))
                .px(px(12.))
                .when(selected, |this| {
                    this.bg(theme.accent).child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(px(2.))
                            .bg(theme.primary),
                    )
                })
                .hover(move |style| style.bg(theme.accent))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.run_palette_action(index, window, cx);
                }))
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path(icon))
                        .size(px(16.))
                        .text_color(theme.muted_foreground.opacity(0.7)),
                )
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .text_size(gpui::rems(14.0 / 15.0))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.foreground)
                        .child(palette_highlighted_text(
                            i18n::t(lang, key),
                            query,
                            theme.primary,
                        )),
                ),
        );
    }

    let count = crate::catalog::ENTRIES.len();
    let footer = div()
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
                        .child(i18n::t(lang, "chrome.command_footer.navigate")),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(crate::ui::kbd_chip("Enter", theme))
                        .child(i18n::t(lang, "chrome.command_footer.confirm")),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(crate::ui::kbd_chip("Esc", theme))
                        .child(i18n::t(lang, "chrome.command_footer.close")),
                ),
        )
        .child(i18n::t_with(
            lang,
            "chrome.command_footer.count",
            &[("count", &count.to_string())],
        ));

    panel(
        "command-palette",
        COMMAND_PALETTE_WIDTH,
        COMMAND_PALETTE_HEIGHT,
        shell,
        cx,
        true,
    )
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
                Icon::empty()
                    .path(crate::ui::icon_path("search"))
                    .size(px(16.))
                    .text_color(theme.muted_foreground),
            )
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(shell.palette_input())
                        .appearance(false)
                        .small()
                        .h(px(44.))
                        .w_full(),
                ),
            ),
    )
    .child(list)
    .child(footer)
    .into_any_element()
}

/// 命令面板查询命中范围：大小写不敏感、非重叠子串匹配。
///
/// 小写展开会改变字节长度（如 `İ`）时放弃高亮，避免返回错位的字节区间。
fn palette_search_ranges(text: &str, query: &str) -> Vec<std::ops::Range<usize>> {
    let query = query.trim().to_lowercase();
    if query.is_empty() || text.is_empty() {
        return Vec::new();
    }
    let lower = text.to_lowercase();
    if lower.len() != text.len() {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    let mut from = 0;
    while from < lower.len() {
        let Some(offset) = lower[from..].find(&query) else {
            break;
        };
        let start = from + offset;
        let end = start + query.len();
        ranges.push(start..end);
        from = end;
    }
    ranges
}

/// 把命令面板文本按查询命中拆成 `StyledText` 高亮 run。
fn palette_highlighted_text(text: &str, query: &str, highlight: Hsla) -> StyledText {
    let mut styled = StyledText::new(text.to_string());
    let ranges = palette_search_ranges(text, query);
    if !ranges.is_empty() {
        let highlights: Vec<(std::ops::Range<usize>, HighlightStyle)> = ranges
            .into_iter()
            .map(|range| {
                (
                    range,
                    HighlightStyle {
                        color: Some(highlight),
                        font_weight: Some(FontWeight::BOLD),
                        ..HighlightStyle::default()
                    },
                )
            })
            .collect();
        styled = styled.with_highlights(highlights);
    }
    styled
}

#[cfg(test)]
mod tests {
    use super::palette_search_ranges;

    #[test]
    fn palette_search_ranges_matches_case_insensitive_substrings() {
        assert_eq!(palette_search_ranges("Base64 Codec", "base"), vec![0..4]);
        assert_eq!(
            palette_search_ranges("format data", "at"),
            vec![4..6, 8..10]
        );
        assert_eq!(palette_search_ranges("文本比较", "比较"), vec![6..12]);
        assert_eq!(
            palette_search_ranges("Base64", "   "),
            Vec::<std::ops::Range<usize>>::new()
        );
        assert_eq!(
            palette_search_ranges("Base64", "zzz"),
            Vec::<std::ops::Range<usize>>::new()
        );
        // 小写展开改变字节长度时不返回错位区间。
        assert_eq!(
            palette_search_ranges("İstanbul", "stan"),
            Vec::<std::ops::Range<usize>>::new()
        );
    }
}
