//! 扩展页：内置工具按分类展示（M1 只读；第三方扩展机制不入本版范围）。

use gpui::TestSupportExt;
use gpui::component::ActiveTheme;
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, px,
};

use crate::catalog::{self, Category};
use crate::i18n;
use crate::ui::shell::QraftShell;
use crate::ui::tool_card;

pub fn render(shell: &QraftShell, cx: &Context<QraftShell>) -> impl IntoElement {
    let theme = cx.theme();
    let foreground = theme.foreground;
    let muted = theme.muted_foreground;
    let border = theme.border;
    let card = theme.popover;

    let count = catalog::visible_tools().count().to_string();
    let summary = i18n::t_with(
        shell.lang(),
        "extensions.builtin_summary",
        &[("count", &count)],
    );

    let mut page = div()
        .id("extensions-page")
        .test_support()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(16.));

    page = page.child(
        div()
            .flex()
            .flex_col()
            .gap(px(3.))
            .p(px(16.))
            .rounded(px(8.))
            .border_1()
            .border_color(border)
            .bg(card)
            .child(
                div()
                    .text_size(px(20.))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(foreground)
                    .child(i18n::t(shell.lang(), "extensions.title")),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(muted)
                    .child(i18n::t(shell.lang(), "extensions.subtitle")),
            ),
    );

    page = page.child(
        div()
            .text_size(px(12.))
            .text_color(muted)
            .child(i18n::t(shell.lang(), "extensions.builtin_title")),
    );
    page = page.child(div().text_size(px(11.)).text_color(muted).child(summary));

    for category in Category::ALL {
        let tools: Vec<&'static catalog::Entry> = catalog::visible_tools()
            .filter(|entry| entry.category == *category)
            .collect();
        if tools.is_empty() {
            continue;
        }
        page = page.child(
            div()
                .mt(px(4.))
                .text_size(px(11.))
                .text_color(muted)
                .child(i18n::t(
                    shell.lang(),
                    &format!("catalog.categories.{}", category.id()),
                )),
        );
        let mut cards = Vec::new();
        for entry in tools {
            cards.push(tool_card::render(shell, entry, cx).into_any_element());
        }
        page = page.child(div().flex().flex_wrap().gap(px(8.)).children(cards));
    }

    page
}
