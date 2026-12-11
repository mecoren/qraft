//! 扩展页：展示内置工具（作为内置扩展）的分类清单与数量，并说明第三方扩展状态。
//!
//! 结构对齐 Tauri `ExtensionsPage.tsx`：页头图标 + 标题/副标题；
//! 「内置扩展」卡片内按分类列出名称与数量；「第三方扩展」虚线卡片说明路线图。

use gpui::component::scroll::ScrollableElement as _;
use gpui::component::{ActiveTheme, Icon};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    TestSupportExt, div, px,
};

use crate::catalog::{self, Category};
use crate::i18n;
use crate::ui::shell::QraftShell;

#[allow(clippy::too_many_lines)]
pub fn render(shell: &QraftShell, cx: &Context<QraftShell>) -> impl IntoElement {
    let theme = cx.theme();
    let foreground = theme.foreground;
    let muted = theme.muted_foreground;
    let border = theme.border;
    let card = theme.popover;
    let lang = shell.lang();

    let count = catalog::visible_tools().count().to_string();
    let summary = i18n::t_with(lang, "extensions.builtin_summary", &[("count", &count)]);

    let page = div()
        .id("extensions-page")
        .test_support()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(shell.extensions_scroll())
        .vertical_scrollbar(shell.extensions_scroll())
        .flex()
        .flex_col()
        .items_center();

    let mut inner = div()
        .w_full()
        .max_w(px(768.))
        .flex()
        .flex_col()
        .gap(px(16.))
        .px(px(16.))
        .py(px(16.));

    // 页头。
    inner = inner.child(
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(40.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(border)
                    .bg(card)
                    .child(
                        Icon::empty()
                            .path(crate::ui::icon_path("puzzle"))
                            .size(px(20.))
                            .text_color(foreground),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(foreground)
                            .child(i18n::t(lang, "extensions.title")),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(muted)
                            .child(i18n::t(lang, "extensions.subtitle")),
                    ),
            ),
    );

    // 内置扩展卡片。
    let builtin = div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .mt(px(8.))
        .p(px(16.))
        .rounded(px(8.))
        .border_1()
        .border_color(border)
        .bg(card)
        .shadow(crate::theme::card_shadow(card))
        .child(
            div()
                .text_size(px(14.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(foreground)
                .child(i18n::t(lang, "extensions.builtin_title")),
        )
        .child(
            div()
                .mt(px(4.))
                .text_size(px(12.))
                .text_color(muted)
                .child(summary),
        );

    let mut rows = div().mt(px(12.)).flex().flex_col();
    let mut first_row = true;
    for category in Category::ALL {
        let tools: Vec<&'static catalog::Entry> = catalog::visible_tools()
            .filter(|entry| entry.category == *category)
            .collect();
        if tools.is_empty() {
            continue;
        }
        let group = i18n::t_with(
            lang,
            "extensions.group_count",
            &[("count", &tools.len().to_string())],
        );
        let show_divider = !first_row;
        first_row = false;
        rows = rows.child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .py(px(10.))
                .when(show_divider, |this| this.border_t_1().border_color(border))
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path(category.icon()))
                        .size(px(16.))
                        .text_color(muted),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(13.))
                        .text_color(foreground)
                        .child(catalog::category_label(*category, lang)),
                )
                .child(div().text_size(px(12.)).text_color(muted).child(group)),
        );
    }
    inner = inner.child(builtin.child(rows));

    // 第三方扩展（虚线卡片）。
    inner = inner.child(
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .p(px(16.))
            .rounded(px(8.))
            .border_1()
            .border_color(border)
            .border_dashed()
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(foreground)
                    .child(i18n::t(lang, "extensions.thirdparty_title")),
            )
            .child(
                div()
                    .mt(px(4.))
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(muted)
                    .child(i18n::t(lang, "extensions.thirdparty_desc")),
            ),
    );

    page.child(inner)
}
