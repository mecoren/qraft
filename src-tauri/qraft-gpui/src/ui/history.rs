//! 历史页：`history.jsonl` 的最近 200 条记录。
//!
//! 行高固定 56px，用 `uniform_list` 虚拟化；点击行重新打开对应工具。
//! 数据由 `QraftShell::reload_history` 异步载入，视图只读。

// gpui 事件处理器统一使用 `&mut Context` 签名（与仓库现有工具一致），
// 即便个别分支只读；视图分支用 `if let/else` 表达错误/正常两态更直观。
#![allow(clippy::needless_pass_by_ref_mut, clippy::option_if_let_else)]

use std::ops::Range;

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::{ActiveTheme, Icon, IconName, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Context, Hsla, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, div, px, uniform_list,
};

use crate::catalog;
use crate::i18n::{self, Lang};
use crate::ui::shell::{HistoryRow, QraftShell};

const ROW_HEIGHT: f32 = 56.;

/// 渲染历史页。
#[allow(clippy::too_many_lines)] // 单一视图树（头 + 列表 + 空态）
pub fn render(shell: &QraftShell, cx: &Context<QraftShell>) -> gpui::AnyElement {
    let theme = cx.theme();
    let lang = shell.lang();
    let rows = shell.history_rows().clone();
    let count = rows.len();

    let header = div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .px(px(16.))
        .py(px(10.))
        .border_b_1()
        .border_color(theme.border)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(i18n::t(lang, "chrome.history.title")),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted_foreground)
                        .child(count.to_string()),
                ),
        )
        .child(
            div().flex().items_center().gap(px(6.)).child(
                Button::new("history-clear")
                    .small()
                    .ghost()
                    .label(i18n::t(lang, "chrome.history.clear"))
                    .on_click(cx.listener(|this: &mut QraftShell, _, window, cx| {
                        this.clear_history(window, cx);
                    })),
            ),
        );

    let body = if shell.history_loading() && count == 0 {
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(12.))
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
            .text_size(px(12.))
            .text_color(theme.muted_foreground)
            .child(i18n::t(lang, "chrome.history.empty"))
            .into_any_element()
    } else {
        let background = theme.background;
        let list = uniform_list(
            "history-list",
            count,
            cx.processor(
                move |shell: &mut QraftShell, range: Range<usize>, window, cx| {
                    let lang = shell.lang();
                    let (muted, foreground, accent) = {
                        let t = cx.theme();
                        (t.muted_foreground, t.foreground, t.accent)
                    };
                    range
                        .filter_map(|index| {
                            let row = rows.get(index)?;
                            Some(history_row(
                                row, index, lang, muted, foreground, accent, window, cx,
                            ))
                        })
                        .collect::<Vec<_>>()
                },
            ),
        )
        .flex_1()
        .min_h_0()
        .bg(background);
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(list)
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
    lang: Lang,
    muted: Hsla,
    foreground: Hsla,
    accent: Hsla,
    _window: &mut gpui::Window,
    cx: &mut Context<QraftShell>,
) -> gpui::AnyElement {
    let entry = catalog::find(&row.tool_id);
    let title = entry.map_or(row.tool_id.as_str(), |entry| catalog::name(entry, lang));
    let id = entry.map(|entry| entry.id);
    let summary = if row.input_summary.is_empty() {
        row.output_summary.clone()
    } else {
        row.input_summary.clone()
    };
    let timestamp = format_timestamp(row.timestamp);
    let duration = row.duration_ms;

    div()
        .id(format!("history-row-{index}"))
        .h(px(ROW_HEIGHT))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(10.))
        .mx(px(8.))
        .px(px(10.))
        .rounded(px(6.))
        .hover(move |style| style.bg(accent))
        .when_some(id, |this, id| {
            this.on_click(cx.listener(move |this, _, window, cx| this.open_tool(id, window, cx)))
        })
        .child(Icon::new(IconName::Inbox).size(px(14.)).text_color(muted))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(foreground)
                        .truncate()
                        .child(title.to_string()),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(muted)
                        .truncate()
                        .child(summary),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .items_end()
                .gap(px(2.))
                .text_size(px(10.))
                .text_color(muted)
                .child(timestamp)
                .child(format!("{duration} ms")),
        )
        .into_any_element()
}

/// Unix 毫秒 → 本地时间 `YYYY-MM-DD HH:MM:SS`；越界时间回退空串。
fn format_timestamp(timestamp: u64) -> String {
    let Some(datetime) =
        chrono::DateTime::from_timestamp(i64::try_from(timestamp / 1000).unwrap_or(0), 0)
    else {
        return String::new();
    };
    datetime
        .with_timezone(&chrono::Local)
        .format("%Y-%m-%d %H:%M:%S")
        .to_string()
}
