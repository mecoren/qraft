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
    let muted = theme.muted_foreground;
    let warning = theme.warning;

    let Some(_entry) = shell.current_tool() else {
        return div()
            .id("tool-panel")
            .flex_1()
            .min_h_0()
            .p(px(16.))
            .child(i18n::t(shell.lang(), "chrome.welcome.open_tool"))
            .into_any_element();
    };

    match shell.tool_view() {
        Some(view) => {
            let empty = view.read(cx).is_empty();
            if empty {
                div()
                    .id("tool-panel")
                    .test_support()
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
                    .id("tool-panel")
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .px(px(12.))
                    .pt(px(8.))
                    .pb(px(12.))
                    .child(
                        div()
                            .id("tool-shell")
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .overflow_hidden()
                            .rounded(px(8.))
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.popover)
                            .child(view.clone()),
                    )
                    .into_any_element()
            }
        }
        None => div()
            .id("tool-panel")
            .test_support()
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
    }
}
