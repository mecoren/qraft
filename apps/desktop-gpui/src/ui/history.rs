//! 历史页：`history.jsonl` 的最近记录。
//!
//! 对齐 Tauri `HistoryPanel.tsx`：头部标题 + 清空按钮（空列表禁用）；
//! 行高 56px 的 `uniform_list` 虚拟列表；行内容为 toolId、相对时间与输入摘要；
//! 点击行重新打开对应工具。数据由 `QraftShell::reload_history` 异步载入。

// gpui 事件处理器统一使用 `&mut Context` 签名（与仓库现有工具一致），
// 即便个别分支只读；视图分支用 `if let/else` 表达错误/正常两态更直观。
#![allow(clippy::needless_pass_by_ref_mut, clippy::option_if_let_else)]

use std::ops::Range;

use gpui::component::ActiveTheme;
use gpui::component::button::{Button, ButtonVariants};
use gpui::component::{Disableable, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Context, Hsla, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px, uniform_list,
};

use crate::catalog;
use crate::i18n::{self, Lang};
use crate::ui::shell::{HistoryRow, QraftShell};

/// 渲染历史页。
#[allow(clippy::too_many_lines)] // 单一视图树（头 + 列表 + 空态）
pub fn render(shell: &QraftShell, window: &Window, cx: &Context<QraftShell>) -> gpui::AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let rows = shell.history_rows().clone();
    let count = rows.len();

    let header = div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(16.))
        .py(px(8.))
        .border_b_1()
        .border_color(theme.border)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(gpui::rems(26.0 / 15.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .child(i18n::t(lang, "chrome.history.title")),
        )
        .child(
            Button::new("history-clear")
                .small()
                .ghost()
                .disabled(count == 0)
                .icon(
                    gpui::component::Icon::empty()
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
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .items_center()
            .justify_center()
            .text_size(gpui::rems(12.0 / 15.0))
            .text_color(theme.muted_foreground)
            .child("…")
            .into_any_element()
    } else if count == 0 {
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .items_center()
            .justify_center()
            .text_size(gpui::rems(13.0 / 15.0))
            .text_color(theme.muted_foreground)
            .child(i18n::t(lang, "chrome.history.empty"))
            .into_any_element()
    } else {
        let base_alpha = if shell.surface_translucent() {
            crate::theme::layer_alpha(shell.palette(), "layer-base").unwrap_or(1.)
        } else {
            1.
        };
        let background = theme.background.opacity(base_alpha);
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
                    range
                        .filter_map(|index| {
                            let row = rows.get(index)?;
                            let selected = index == shell.history_selection();
                            Some(history_row(
                                row, index, selected, lang, muted, foreground, hover, window, cx,
                            ))
                        })
                        .collect::<Vec<_>>()
                },
            ),
        )
        .flex_1()
        .min_h_0()
        .px(px(8.))
        .bg(background)
        .track_focus(shell.history_focus())
        .track_scroll(shell.history_scroll())
        .when(shell.history_focus().is_focused(window), |this| {
            this.shadow(vec![
                gpui::BoxShadow::new(px(0.), px(0.), theme.primary.opacity(0.55))
                    .spread_radius(px(2.)),
            ])
        })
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

#[allow(clippy::too_many_arguments)] // 颜色与窗口上下文都是渲染必需的独立入参
fn history_row(
    row: &HistoryRow,
    index: usize,
    selected: bool,
    lang: Lang,
    muted: Hsla,
    foreground: Hsla,
    hover: Hsla,
    _window: &mut gpui::Window,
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
    let theme = cx.theme();
    let press = theme.list_active;
    let surface_2 = theme.secondary;
    let ink_3 = crate::theme::token_for(theme.background, "ink-3").unwrap_or(muted);
    let icon = catalog::find(&row.tool_id).map_or("wrench", |entry| entry.icon);

    div()
        .id(format!("history-row-{index}"))
        .role(gpui::Role::Button)
        .aria_label(title)
        .aria_selected(selected)
        .h(px(56.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(8.))
        .rounded(px(7.))
        .when(selected, |this| this.bg(surface_2))
        .hover(move |style| style.bg(hover))
        .active(move |style| style.bg(press))
        .when_some(id, |this, id| {
            this.on_click(cx.listener(move |this, _, window, cx| this.open_tool(id, window, cx)))
        })
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .size(px(28.))
                .rounded(px(7.))
                .bg(surface_2)
                .child(
                    gpui::component::Icon::empty()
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
                        .text_size(gpui::rems(14.0 / 15.0))
                        .line_height(px(19.))
                        .text_color(muted)
                        .whitespace_nowrap()
                        .truncate()
                        .child(if summary.is_empty() {
                            "—".to_string()
                        } else {
                            summary
                        }),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(ink_3)
                .child(relative),
        )
        .into_any_element()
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
