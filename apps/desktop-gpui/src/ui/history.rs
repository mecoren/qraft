//! 历史页：`history.jsonl` 的最近记录。
//!
//! 对齐 Tauri `HistoryPanel.tsx`：头部标题 + 清空按钮（空列表禁用）；
//! 行高 64px 的 `uniform_list` 虚拟列表；行内容为工具名、输入/输出摘要、
//! 相对时间与耗时；点击行重新打开对应工具，右键可复制输入/输出或回到工具。
//! 加载时显示骨架行（减少动效时降级为静态占位）。数据由
//! `QraftShell::reload_history` 异步载入。

// gpui 事件处理器统一使用 `&mut Context` 签名（与仓库现有工具一致），
// 即便个别分支只读；视图分支用 `if let/else` 表达错误/正常两态更直观。
#![allow(
    clippy::needless_pass_by_ref_mut,
    clippy::option_if_let_else,
    clippy::cast_precision_loss,
    clippy::suboptimal_flops
)]

use std::f32::consts::PI;
use std::ops::Range;
use std::time::Duration;

use gpui::component::ActiveTheme;
use gpui::component::button::{Button, ButtonVariants};
use gpui::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui::component::{Disableable, Icon, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Animation, AnimationExt as _, Context, Hsla, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, StatefulInteractiveElement, Styled, TestSupportExt as _, Window, div, px,
    uniform_list,
};

use crate::catalog;
use crate::i18n::{self, Lang};
use crate::ui::shell::{HistoryRow, QraftShell};

const SKELETON_ROWS: usize = 6;
const SKELETON_PULSE: Duration = Duration::from_millis(1100);

/// 渲染历史页。
#[allow(clippy::too_many_lines)] // 单一视图树（头 + 列表 + 空态）
pub fn render(shell: &QraftShell, _window: &Window, cx: &Context<QraftShell>) -> gpui::AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let rows = shell.history_rows().clone();
    let count = rows.len();

    let header = div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(20.))
        .py(px(12.))
        .border_b_1()
        .border_color(theme.border)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(gpui::rems(18.0 / 15.0))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child(i18n::t(lang, "chrome.history.title")),
        )
        .child(
            Button::new("history-clear")
                .small()
                .ghost()
                .disabled(count == 0)
                .icon(
                    Icon::empty()
                        .path(crate::ui::icon_path("trash-2"))
                        .size(px(16.)),
                )
                .label(i18n::t(lang, "chrome.history.clear"))
                .accessibility_label(i18n::t(lang, "chrome.history.clear_aria"))
                .on_click(cx.listener(|this: &mut QraftShell, _, window, cx| {
                    this.clear_history(window, cx);
                })),
        );

    let body = if shell.history_loading() && count == 0 {
        history_skeleton(cx)
    } else if count == 0 {
        history_empty_state(lang, cx)
    } else {
        let focus_handle = shell.history_focus();
        let list = uniform_list(
            "history-list",
            count,
            cx.processor(
                move |shell: &mut QraftShell, range: Range<usize>, window, cx| {
                    let lang = shell.lang();
                    let (muted, foreground, hover) = {
                        let t = cx.theme();
                        (t.muted_foreground, t.foreground, t.accent)
                    };
                    let list_focused = shell.history_focus().is_focused(window);
                    range
                        .filter_map(|index| {
                            let row = rows.get(index)?;
                            let selected = index == shell.history_selection();
                            Some(history_row(
                                row,
                                index,
                                selected,
                                selected && list_focused,
                                lang,
                                muted,
                                foreground,
                                hover,
                                cx,
                            ))
                        })
                        .collect::<Vec<_>>()
                },
            ),
        )
        .flex_1()
        .min_h_0()
        .px(px(8.))
        .track_focus(focus_handle)
        .track_scroll(shell.history_scroll())
        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
            match event.keystroke.key.as_str() {
                "down" => this.move_history_selection(1, cx),
                "up" => this.move_history_selection(-1, cx),
                "enter" | "space" => this.confirm_history_selection(window, cx),
                _ => {}
            }
        }));
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(list)
            // uniform_list 没有 Div 的 scrollbar 扩展：用绝对定位的
            // gpui-base Scrollbar 覆盖在列表右侧，主题与其余列表一致。
            .child(
                div().absolute().inset_0().child(
                    gpui::base::Scrollbar::new(shell.history_scroll())
                        .id("history-scrollbar")
                        .axis(gpui::base::ScrollbarAxis::Vertical)
                        .viewport_from_layout(),
                ),
            )
            .into_any_element()
    };

    div()
        .id("qraft-history")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .child(header)
        .child(body)
        .into_any_element()
}

/// 加载态骨架行：结构与真实行同高（64px），减少动效时保持静态占位。
fn history_skeleton(cx: &Context<QraftShell>) -> gpui::AnyElement {
    let theme = cx.theme();
    let bar = theme.muted_foreground.opacity(0.22);
    let mut rows = div()
        .id("history-skeleton")
        .test_support()
        .flex()
        .flex_col()
        .gap(px(4.))
        .px(px(8.))
        .py(px(4.));
    for index in 0..SKELETON_ROWS {
        let width_seed = (index % 3) as f32;
        rows = rows.child(
            div()
                .h(px(64.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(12.))
                .px(px(8.))
                .child(div().flex_shrink_0().size(px(30.)).rounded(px(7.)).bg(bar))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .flex()
                        .flex_col()
                        .gap(px(7.))
                        .child(
                            div()
                                .h(px(10.))
                                .w(px(150. + width_seed * 36.))
                                .rounded(px(4.))
                                .bg(bar),
                        )
                        .child(
                            div()
                                .h(px(8.))
                                .w(px(260. + width_seed * 54.))
                                .rounded(px(4.))
                                .bg(bar.opacity(0.7)),
                        )
                        .child(
                            div()
                                .h(px(8.))
                                .w(px(210. + width_seed * 30.))
                                .rounded(px(4.))
                                .bg(bar.opacity(0.5)),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .h(px(8.))
                        .w(px(58.))
                        .rounded(px(4.))
                        .bg(bar.opacity(0.7)),
                ),
        );
    }
    let container = div().flex_1().min_h_0().overflow_hidden().child(rows);
    if cx.reduce_motion() {
        container.into_any_element()
    } else {
        container
            .with_animation(
                "history-skeleton-pulse",
                Animation::new(SKELETON_PULSE).repeat().with_easing(|p| {
                    // 0.55 → 1.0 的柔和呼吸，避免骨架闪烁。
                    0.55 + 0.45 * (PI * p).sin().abs()
                }),
                Styled::opacity,
            )
            .into_any_element()
    }
}

/// 空态：居中图标 + 说明 + 打开命令面板入口。
fn history_empty_state(lang: Lang, cx: &Context<QraftShell>) -> gpui::AnyElement {
    let theme = cx.theme();
    div()
        .id("history-empty")
        .test_support()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(10.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(44.))
                .rounded(px(12.))
                .bg(theme.secondary)
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path("clock-arrow-down"))
                        .size(px(22.))
                        .text_color(theme.muted_foreground),
                ),
        )
        .child(
            div()
                .text_size(gpui::rems(13.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "chrome.history.empty")),
        )
        .child(
            Button::new("history-empty-palette")
                .small()
                .ghost()
                .icon(
                    Icon::empty()
                        .path(crate::ui::icon_path("search"))
                        .size(px(14.)),
                )
                .label(i18n::t(lang, "chrome.history.open_palette"))
                .on_click(cx.listener(|this: &mut QraftShell, _, window, cx| {
                    this.toggle_command_palette(window, cx);
                })),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)] // 颜色与窗口上下文都是渲染必需的独立入参
fn history_row(
    row: &HistoryRow,
    index: usize,
    selected: bool,
    focused: bool,
    lang: Lang,
    muted: Hsla,
    foreground: Hsla,
    hover: Hsla,
    cx: &mut Context<QraftShell>,
) -> gpui::AnyElement {
    let id = catalog::find(&row.tool_id).map(|entry| entry.id);
    let title = row.tool_id.clone();
    let display_name = catalog::find(&row.tool_id).map_or_else(
        || title.clone(),
        |entry| catalog::name(entry, lang).to_string(),
    );
    let relative = relative_time(row.timestamp, lang);
    let summary = row.input_summary.clone();
    let output = row.output_summary.clone();
    let duration = (row.duration_ms > 0).then(|| {
        i18n::t_with(
            lang,
            "chrome.history.duration_ms",
            &[("ms", &row.duration_ms.to_string())],
        )
    });
    let theme = cx.theme();
    let press = theme.list_active;
    let surface_2 = theme.secondary;
    let ink_3 = crate::theme::token_for(theme.background, "ink-3").unwrap_or(muted);
    let icon = catalog::find(&row.tool_id).map_or("wrench", |entry| entry.icon);
    let entity = cx.entity();
    let menu_input = summary.clone();
    let menu_output = output.clone();
    let tool_id = row.tool_id.clone();

    div()
        .id(format!("history-row-{index}"))
        .test_support()
        .relative()
        .role(gpui::Role::Button)
        .aria_label(&display_name)
        .aria_selected(selected)
        .h(px(64.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(8.))
        .rounded(px(8.))
        .cursor_pointer()
        .when(selected, |this| this.bg(surface_2))
        .hover(move |style| style.bg(hover))
        .active(move |style| style.bg(press))
        .when(focused, move |this| {
            this.child(crate::ui::interaction::focus_ring_inside(
                theme.primary.opacity(0.75),
                8.,
            ))
        })
        .when_some(id, |this, id| {
            this.on_click(cx.listener(move |this, _, window, cx| this.open_tool(id, window, cx)))
        })
        .context_menu(crate::ui::gated_context_menu(move |menu, _window, _cx| {
            let lang = i18n::current();
            let copy_input = menu_input.clone();
            let copy_output = menu_output.clone();
            let open_tool_id = catalog::find(&tool_id).map(|entry| entry.id);
            let mut menu = menu.item(history_menu_item(
                "history-menu-copy-input",
                i18n::t(lang, "chrome.history.copy_input").to_string(),
                false,
                entity.clone(),
                move |_this, _window, cx| {
                    crate::ui::toast_bus::copy(copy_input.clone(), cx);
                },
            ));
            menu = menu.item(history_menu_item(
                "history-menu-copy-output",
                i18n::t(lang, "chrome.history.copy_output").to_string(),
                copy_output.is_empty(),
                entity.clone(),
                move |_this, _window, cx| {
                    crate::ui::toast_bus::copy(copy_output.clone(), cx);
                },
            ));
            if let Some(open_tool_id) = open_tool_id {
                menu = menu.separator().item(history_menu_item(
                    "history-menu-open-tool",
                    i18n::t(lang, "chrome.welcome.open_tool").to_string(),
                    false,
                    entity.clone(),
                    move |this, window, cx| this.open_tool(open_tool_id, window, cx),
                ));
            }
            menu
        }))
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .size(px(30.))
                .rounded(px(7.))
                .bg(surface_2)
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path(icon))
                        .size(px(15.))
                        .text_color(muted),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .text_size(gpui::rems(1.0))
                        .line_height(px(20.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(foreground)
                        .whitespace_nowrap()
                        .truncate()
                        .child(display_name),
                )
                .child(
                    div()
                        .min_w(px(0.))
                        .text_size(gpui::rems(13.0 / 15.0))
                        .line_height(px(18.))
                        .text_color(muted)
                        .whitespace_nowrap()
                        .truncate()
                        .child(if summary.is_empty() {
                            "—".to_string()
                        } else {
                            summary
                        }),
                )
                .child(
                    div()
                        .id(format!("history-row-{index}-output"))
                        .test_support()
                        .min_w(px(0.))
                        .text_size(gpui::rems(12.0 / 15.0))
                        .line_height(px(17.))
                        .text_color(ink_3)
                        .whitespace_nowrap()
                        .truncate()
                        .child(if output.is_empty() {
                            "—".to_string()
                        } else {
                            format!("→ {output}")
                        }),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .items_end()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(ink_3)
                        .child(relative),
                )
                .when_some(duration, |this, duration| {
                    this.child(
                        div()
                            .id(format!("history-row-{index}-duration"))
                            .test_support()
                            .text_size(gpui::rems(11.0 / 15.0))
                            .text_color(muted)
                            .child(duration),
                    )
                }),
        )
        .into_any_element()
}

fn history_menu_item(
    id: &'static str,
    label: String,
    disabled: bool,
    entity: gpui::Entity<QraftShell>,
    action: impl Fn(&mut QraftShell, &mut Window, &mut Context<QraftShell>) + 'static,
) -> PopupMenuItem {
    PopupMenuItem::element(move |_, _cx| {
        div()
            .id(id)
            .test_support()
            .w_full()
            .child(label.clone())
            .into_any_element()
    })
    .disabled(disabled)
    .on_click(move |_, window, cx| {
        entity.update(cx, |this, cx| action(this, window, cx));
    })
}

/// 相对时间（与 date-fns `formatDistanceToNow` 同量级，语言跟随界面）。
fn relative_time(timestamp: u64, lang: Lang) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| {
            u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
        });
    let delta_secs = now.saturating_sub(timestamp) / 1000;
    let (value, unit) = if delta_secs < 60 {
        (delta_secs, "second")
    } else if delta_secs < 3600 {
        (delta_secs / 60, "minute")
    } else if delta_secs < 86_400 {
        (delta_secs / 3600, "hour")
    } else {
        (delta_secs / 86_400, "day")
    };
    match lang {
        Lang::ZhCn => {
            let unit = match unit {
                "second" => "秒",
                "minute" => "分钟",
                "hour" => "小时",
                _ => "天",
            };
            format!("{value} {unit}前")
        }
        Lang::EnUs => {
            let suffix = if value == 1 { "" } else { "s" };
            format!("{value} {unit}{suffix} ago")
        }
    }
}
