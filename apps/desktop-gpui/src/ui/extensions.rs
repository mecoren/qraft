//! 扩展页：内置扩展清单（按分类分组）+ 第三方扩展规划说明。
//!
//! Linear 设计语言：数据面板 14pt 圆角 + 7% 发丝描边、无卡片投影；图标盒
//! 28pt / 7pt 圆角 / surface-2 底，正文 15pt，元信息 12pt ink-2。

use gpui::component::scroll::ScrollableElement as _;
use gpui::component::{ActiveTheme, Icon};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    TestSupportExt, div, px,
};

use crate::catalog::{self, Category};
use crate::i18n;
use crate::theme;
use crate::ui::shell::QraftShell;

#[allow(clippy::too_many_lines)]
pub fn render(shell: &QraftShell, cx: &Context<QraftShell>) -> impl IntoElement {
    let theme = cx.theme();
    let foreground = theme.foreground;
    let muted = theme.muted_foreground;
    let border = theme.border;
    let surface_2 = theme.secondary;
    let card = theme.popover;
    let lang = shell.lang();
    let ink_3 = theme::token_for(theme.background, "ink-3").unwrap_or(muted);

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

    // 页头：32pt 图标盒 + 24pt semibold 标题（与欢迎页同一标题尺度）。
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
                    .size(px(32.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(border)
                    .bg(surface_2)
                    .child(
                        Icon::empty()
                            .path(crate::ui::icon_path("puzzle"))
                            .size(px(16.))
                            .text_color(muted),
                    ),
            )
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(gpui::rems(24.0 / 15.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(foreground)
                            .child(i18n::t(lang, "extensions.title")),
                    )
                    .child(
                        div()
                            .text_size(gpui::rems(1.0))
                            .text_color(muted)
                            .child(i18n::t(lang, "extensions.subtitle")),
                    ),
            ),
    );

    // 内置扩展：数据面板。
    let builtin = div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .mt(px(8.))
        .p(px(16.))
        .rounded(px(12.))
        .border_1()
        .border_color(border)
        .bg(card)
        .child(
            div()
                .text_size(gpui::rems(1.0))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(foreground)
                .child(i18n::t(lang, "extensions.builtin_title")),
        )
        .child(
            div()
                .mt(px(4.))
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(ink_3)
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
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(28.))
                        .rounded(px(7.))
                        .bg(surface_2)
                        .child(
                            Icon::empty()
                                .path(crate::ui::icon_path(category.icon()))
                                .size(px(15.))
                                .text_color(muted),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(gpui::rems(1.0))
                        .text_color(foreground)
                        .child(catalog::category_label(*category, lang)),
                )
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(ink_3)
                        .child(group),
                ),
        );
    }
    inner = inner.child(builtin.child(rows));

    // 第三方扩展：同规格数据面板说明，不提供假开关。
    inner = inner.child(
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .p(px(16.))
            .rounded(px(12.))
            .border_1()
            .border_color(border)
            .bg(card)
            .child(
                div()
                    .text_size(gpui::rems(1.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(foreground)
                    .child(i18n::t(lang, "extensions.thirdparty_title")),
            )
            .child(
                div()
                    .mt(px(4.))
                    .text_size(gpui::rems(12.0 / 15.0))
                    .line_height(px(18.))
                    .text_color(muted)
                    .child(i18n::t(lang, "extensions.thirdparty_desc")),
            ),
    );

    page.child(inner)
}
