//! 欢迎页：Hero + KPI + 最近/收藏 + 全部分类工具。

use gpui::TestSupportExt;
use gpui::component::ActiveTheme;
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, px,
};

use crate::catalog::{self, Category};
use crate::ui::shell::{self, QraftShell};
use crate::ui::tool_card;

#[allow(clippy::too_many_lines)] // 单一视图树，拆分会割裂布局阅读顺序
pub fn render(shell: &QraftShell, cx: &Context<QraftShell>) -> impl IntoElement {
    let theme = cx.theme();
    let foreground = theme.foreground;
    let muted = theme.muted_foreground;
    let card = theme.popover;
    let border = theme.border;
    let primary = theme.primary;

    let mut page = div()
        .id("welcome-page")
        .test_support()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(16.));

    // Hero。
    page = page.child(
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .p(px(16.))
            .rounded(px(8.))
            .border_1()
            .border_color(border)
            .bg(card)
            .child(
                div()
                    .text_size(px(22.))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(foreground)
                    .child(shell::label(shell, "chrome.welcome.greeting")),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(muted)
                    .child(shell::label(shell, "chrome.welcome.tagline")),
            )
            .child(
                div()
                    .mt(px(4.))
                    .text_size(px(11.))
                    .text_color(primary)
                    .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
            ),
    );

    // KPI。
    page = page.child(
        div()
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .child(kpi(
                shell,
                "chrome.welcome.stat_tools",
                catalog::visible_tools().count().to_string(),
                foreground,
                muted,
                card,
                border,
            ))
            .child(kpi(
                shell,
                "chrome.welcome.stat_favorites",
                shell.favorites().len().to_string(),
                foreground,
                muted,
                card,
                border,
            ))
            .child(kpi(
                shell,
                "chrome.welcome.stat_recents",
                shell.recents().len().to_string(),
                foreground,
                muted,
                card,
                border,
            ))
            .child(kpi(
                shell,
                "chrome.welcome.stat_categories",
                Category::ALL.len().to_string(),
                foreground,
                muted,
                card,
                border,
            )),
    );

    // 最近使用。
    let recents: Vec<&'static catalog::Entry> = shell
        .recents()
        .iter()
        .filter_map(|id| catalog::find(id))
        .filter(|entry| !catalog::is_cut(entry.id))
        .take(6)
        .collect();
    if !recents.is_empty() {
        page = page.child(section_title(
            shell::label(shell, "chrome.welcome.section_recents"),
            muted,
        ));
        page = page.child(cards_row(shell, recents, cx));
    }

    // 收藏。
    let favorites: Vec<&'static catalog::Entry> = shell
        .favorites()
        .iter()
        .filter_map(|id| catalog::find(id))
        .filter(|entry| !catalog::is_cut(entry.id))
        .take(6)
        .collect();
    if !favorites.is_empty() {
        page = page.child(section_title(
            shell::label(shell, "chrome.welcome.section_favorites"),
            muted,
        ));
        page = page.child(cards_row(shell, favorites, cx));
    }

    // 全部分类。
    for category in Category::ALL {
        let tools: Vec<&'static catalog::Entry> = catalog::visible_tools()
            .filter(|entry| entry.category == *category)
            .collect();
        if tools.is_empty() {
            continue;
        }
        page = page.child(section_title(
            shell::label(shell, &format!("catalog.categories.{}", category.id())),
            muted,
        ));
        page = page.child(cards_row(shell, tools, cx));
    }

    page
}

fn kpi(
    shell: &QraftShell,
    label_key: &str,
    value: String,
    foreground: gpui::Hsla,
    muted: gpui::Hsla,
    card: gpui::Hsla,
    border: gpui::Hsla,
) -> impl IntoElement {
    div()
        .flex_1()
        .min_w(px(150.))
        .p(px(12.))
        .rounded(px(8.))
        .border_1()
        .border_color(border)
        .bg(card)
        .child(
            div()
                .text_size(px(11.))
                .text_color(muted)
                .child(shell::label(shell, label_key)),
        )
        .child(
            div()
                .text_size(px(20.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(foreground)
                .child(value),
        )
}

fn section_title(text: &'static str, muted: gpui::Hsla) -> impl IntoElement {
    div()
        .mt(px(4.))
        .text_size(px(11.))
        .text_color(muted)
        .child(text)
}

fn cards_row(
    shell: &QraftShell,
    tools: Vec<&'static catalog::Entry>,
    cx: &Context<QraftShell>,
) -> impl IntoElement {
    let mut cards = Vec::new();
    for entry in tools {
        cards.push(tool_card::render(shell, entry, cx).into_any_element());
    }
    div().flex().flex_wrap().gap(px(8.)).children(cards)
}
