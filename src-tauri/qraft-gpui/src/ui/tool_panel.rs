//! 工具页外壳：M1 只验证路由与标题栏；工具视图从 M3 起按台账接入。
//!
//! 这里刻意显示「M3 接入」提示，而不是画一个看起来可用的假工具。

use gpui::TestSupportExt;
use gpui::component::ActiveTheme;
use gpui::{Context, InteractiveElement, IntoElement, ParentElement, Styled, div, px};

use crate::i18n;
use crate::ui::shell::QraftShell;

#[allow(clippy::too_many_lines, clippy::option_if_let_else)] // 单一视图树
pub fn render(shell: &QraftShell, cx: &Context<QraftShell>) -> gpui::AnyElement {
    let theme = cx.theme();
    let foreground = theme.foreground;
    let muted = theme.muted_foreground;
    let border = theme.border;
    let card = theme.popover;
    let warning = theme.warning;

    let Some(entry) = shell.current_tool() else {
        return div()
            .id("tool-panel")
            .flex_1()
            .min_h_0()
            .p(px(16.))
            .child(i18n::t(shell.lang(), "chrome.welcome.open_tool"))
            .into_any_element();
    };

    let category_key = format!("catalog.categories.{}", entry.category.id());

    div()
        .id("tool-panel")
        .test_support()
        .flex_1()
        .min_h_0()
        .p(px(16.))
        .child(
            div()
                .size_full()
                .flex()
                .flex_col()
                .overflow_hidden()
                .rounded(px(8.))
                .border_1()
                .border_color(border)
                .bg(card)
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .px(px(14.))
                        .py(px(10.))
                        .border_b_1()
                        .border_color(border)
                        .child(
                            div()
                                .text_size(px(16.))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(foreground)
                                .child(crate::catalog::name(entry, shell.lang())),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(muted)
                                .child(i18n::t(shell.lang(), &category_key)),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .px(px(14.))
                        .py(px(8.))
                        .text_size(px(12.))
                        .text_color(muted)
                        .child(crate::catalog::description(entry, shell.lang())),
                )
                .child(match shell.tool_view() {
                    Some(view) => {
                        let empty = view.read(cx).is_empty();
                        if empty {
                            div()
                                .flex_1()
                                .min_h_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .p(px(24.))
                                .child(
                                    div()
                                        .max_w(px(520.))
                                        .rounded(px(6.))
                                        .border_1()
                                        .border_color(warning)
                                        .p(px(12.))
                                        .text_size(px(12.))
                                        .text_color(muted)
                                        .child(i18n::t(shell.lang(), "chrome.gpui.preview_notice")),
                                )
                                .into_any_element()
                        } else {
                            div()
                                .flex_1()
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .child(view.clone())
                                .into_any_element()
                        }
                    }
                    None => div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .p(px(24.))
                        .child(
                            div()
                                .max_w(px(520.))
                                .rounded(px(6.))
                                .border_1()
                                .border_color(warning)
                                .p(px(12.))
                                .text_size(px(12.))
                                .text_color(muted)
                                .child(i18n::t(shell.lang(), "chrome.gpui.preview_notice")),
                        )
                        .into_any_element(),
                }),
        )
        .into_any_element()
}
