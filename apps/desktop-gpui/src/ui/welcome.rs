//! 欢迎页：Hero + KPI + 最近/收藏 + 全部分类工具 + 反馈栏。
//!
//! 结构对齐 Tauri `WelcomePage.tsx`：Hero 与 KPI 行重叠（KPI 上移 24px），
//! KPI 卡片带图标盒；「最近使用 / 收藏」为空时整段隐藏；所有工具按分类分组，
//! 组标题带分类图标与数量；底部为 GitHub 反馈入口。

use gpui::component::scroll::ScrollableElement as _;
use gpui::component::{ActiveTheme, Icon};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Context, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    StatefulInteractiveElement, Styled, TestSupportExt, div, px,
};

use crate::catalog::{self, Category};
use crate::ui::interaction;
use crate::ui::shell::{self, QraftShell};

const ISSUES_URL: &str = "https://github.com/mecoren/qraft/issues/new";

/// 渲染欢迎页。
#[allow(
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::suboptimal_flops
)] // 单一页面视图树；布局列数换算
pub fn render(
    shell: &QraftShell,
    window: &gpui::Window,
    cx: &Context<QraftShell>,
) -> impl IntoElement {
    let theme = cx.theme();
    let foreground = theme.foreground;
    let muted = theme.muted_foreground;
    let primary = theme.primary;
    let card = theme.popover;
    let border = theme.border;
    let lang = shell.lang();

    // 与 Tauri `grid-cols-[repeat(auto-fill,minmax(220px,1fr))]` 等价：
    // 内容宽 = 窗口宽 - 侧栏 - 两侧 20px 内边距；列宽约 220 + 12 间距。
    let sidebar = if shell.sidebar_collapsed() { 56. } else { 224. };
    let content_width = (window.bounds().size.width.as_f32() - sidebar - 40.).max(220.);
    let columns = (((content_width + 12.) / (220. + 12.)).floor() as u16).max(1);
    let card_width = (content_width - 12. * f32::from(columns - 1)) / f32::from(columns);

    let mut page = div()
        .id("welcome-page")
        .test_support()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(shell.welcome_scroll())
        .vertical_scrollbar(shell.welcome_scroll())
        .flex()
        .flex_col();

    // Hero：图标 + 标题 + 内联版本号 + 副标题（纯背景，无卡片边框）。
    page = page.child(
        div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(20.))
            .pt(px(24.))
            .pb(px(24.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        Icon::empty()
                            .path("brand/logo.svg")
                            .size(px(40.))
                            .text_color(foreground),
                    )
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(26.))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(foreground)
                                    .child(shell::label(shell, "chrome.welcome.greeting")),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(muted)
                                    .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
                            ),
                    ),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(muted)
                    .child(shell::label(shell, "chrome.welcome.tagline")),
            ),
    );

    // KPI 行：与 Hero 重叠 24px；窗口 ≥1024 时四列，否则两列（Tauri
    // `grid-cols-2 lg:grid-cols-4`）。用 grid 而非 flex-wrap：固定宽 + 换行在
    // 亚像素差值下会把第 4 张卡挤到第二行（3+1）。
    let kpi_columns = if window.bounds().size.width.as_f32() >= 1024. {
        4
    } else {
        2
    };
    let kpis = div()
        .flex_shrink_0()
        .grid()
        .grid_cols(kpi_columns)
        .gap(px(12.))
        .mt(px(-24.))
        .child(kpi_card(
            shell,
            "boxes",
            "chrome.welcome.stat_tools",
            catalog::visible_tools().count().to_string(),
            muted,
            primary,
            card,
            border,
        ))
        .child(kpi_card(
            shell,
            "heart",
            "chrome.welcome.stat_favorites",
            shell.favorites().len().to_string(),
            muted,
            primary,
            card,
            border,
        ))
        .child(kpi_card(
            shell,
            "clock-arrow-down",
            "chrome.welcome.stat_recents",
            shell.recents().len().to_string(),
            muted,
            primary,
            card,
            border,
        ))
        .child(kpi_card(
            shell,
            "layout-grid",
            "chrome.welcome.stat_categories",
            Category::ALL.len().to_string(),
            muted,
            primary,
            card,
            border,
        ));

    let mut body = div().flex().flex_col().gap(px(4.)).px(px(20.)).pb(px(16.));

    body = body.child(kpis);

    // 最近使用（最多 6 个，为空隐藏）。
    let recents: Vec<&'static catalog::Entry> = shell
        .recents()
        .iter()
        .filter_map(|id| catalog::find(id))
        .filter(|entry| !catalog::is_cut(entry.id))
        .take(6)
        .collect();
    if !recents.is_empty() {
        body = body.child(section_title(
            shell,
            "chrome.welcome.section_recents",
            None,
            muted,
        ));
        body = body.child(tool_grid(shell, &recents, columns, card_width, window, cx));
    }

    // 收藏（为空隐藏）。
    let favorites = shell.favorite_entries();
    if !favorites.is_empty() {
        body = body.child(section_title(
            shell,
            "chrome.welcome.section_favorites",
            None,
            muted,
        ));
        body = body.child(tool_grid(
            shell, &favorites, columns, card_width, window, cx,
        ));
    }

    // 所有工具：按分类分组，组标题带图标与数量（组间 24px，标题下 10px）。
    body = body.child(section_title(shell, "chrome.sidebar.tools", None, muted));
    let mut categories = div().flex().flex_col().gap(px(24.));
    for category in Category::ALL {
        let tools: Vec<&'static catalog::Entry> = catalog::visible_tools()
            .filter(|entry| entry.category == *category)
            .collect();
        if tools.is_empty() {
            continue;
        }
        categories = categories
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .mb(px(10.))
                    .child(
                        Icon::empty()
                            .path(crate::ui::icon_path(category.icon()))
                            .size(px(16.))
                            .text_color(primary),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(foreground)
                            .child(catalog::category_label(*category, lang)),
                    )
                    .child(
                        div()
                            .ml(px(4.))
                            .text_size(px(12.))
                            .text_color(muted)
                            .child(tools.len().to_string()),
                    ),
            )
            .child(tool_grid(shell, &tools, columns, card_width, window, cx));
    }
    body = body.child(categories);

    // 底部反馈栏。
    body = body.child(
        div()
            .mt(px(28.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.))
            .p(px(14.))
            .rounded(px(12.))
            .border_1()
            .border_color(border)
            .bg(card.opacity(0.9))
            .shadow(crate::theme::card_shadow(card))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(12.))
                    .text_color(muted)
                    .child(
                        Icon::empty()
                            .path(crate::ui::icon_path("info"))
                            .size(px(14.))
                            .text_color(primary),
                    )
                    .child(shell::label(shell, "chrome.welcome.feedback")),
            )
            .child({
                let focus = shell.row_focus("welcome-feedback", cx);
                div()
                    .id("welcome-feedback")
                    .role(gpui::Role::Button)
                    .aria_label(shell::label(shell, "chrome.welcome.propose_idea"))
                    .relative()
                    .track_focus(&focus)
                    .when(focus.is_focused(window), |this| {
                        this.child(interaction::focus_ring(primary.opacity(0.6), 6.))
                    })
                    .on_key_down(cx.listener(|_, event: &KeyDownEvent, window, cx| {
                        if interaction::handle_tab(event, window, cx) {
                            return;
                        }
                        if interaction::is_activate_key(event) {
                            crate::boot::link::open_external(ISSUES_URL);
                        }
                    }))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .h(px(28.))
                    .px(px(12.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(border)
                    .text_size(px(12.))
                    .text_color(foreground)
                    .hover(move |style| style.bg(theme.muted))
                    .on_click(|_, _, _| {
                        crate::boot::link::open_external(ISSUES_URL);
                    })
                    .child(shell::label(shell, "chrome.welcome.propose_idea"))
            }),
    );

    page.child(body)
}

/// KPI 卡片：图标盒 + 数字 + 标签。
#[allow(clippy::too_many_arguments)]
fn kpi_card(
    shell: &QraftShell,
    icon: &'static str,
    label_key: &'static str,
    value: String,
    muted: gpui::Hsla,
    primary: gpui::Hsla,
    card: gpui::Hsla,
    border: gpui::Hsla,
) -> impl IntoElement {
    div()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(12.))
        .p(px(14.))
        .rounded(px(12.))
        .border_1()
        .border_color(border)
        .bg(card.opacity(0.9))
        .shadow(crate::theme::card_shadow(card))
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .size(px(40.))
                .rounded(px(8.))
                .bg(primary.opacity(0.1))
                .border_1()
                .border_color(primary.opacity(0.15))
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path(icon))
                        .size(px(20.))
                        .text_color(primary),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(24.))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(primary)
                        .child(value),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(muted)
                        .child(upper_label(shell, label_key)),
                ),
        )
}

/// CSS `uppercase` 的等价：英文标签转大写，中文保持原样。
fn upper_label(shell: &QraftShell, key: &'static str) -> String {
    let label = crate::i18n::t(shell.lang(), key);
    if matches!(shell.lang(), crate::i18n::Lang::EnUs) {
        label.to_uppercase()
    } else {
        label.to_string()
    }
}

/// 区块标题（小号大写标签风）。
fn section_title(
    shell: &QraftShell,
    key: &'static str,
    icon: Option<&'static str>,
    muted: gpui::Hsla,
) -> impl IntoElement {
    let mut row = div()
        .flex()
        .items_center()
        .gap(px(6.))
        .mt(px(28.))
        .mb(px(12.))
        .text_size(px(11.))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(muted);
    if let Some(icon) = icon {
        row = row.child(Icon::empty().path(crate::ui::icon_path(icon)).size(px(14.)));
    }
    row.child(upper_label(shell, key))
}

/// 工具卡网格。
///
/// 用 grid 而不是固定宽 + `flex_wrap`：列宽按内容宽等分后正好铺满，
/// 亚像素取整会让最后一张卡差一点点而换行（Tauri 的 `auto-fill` 网格
/// 不会出现这种 4→3 的掉列）。
fn tool_grid(
    shell: &QraftShell,
    entries: &[&'static catalog::Entry],
    columns: u16,
    card_width: f32,
    window: &gpui::Window,
    cx: &Context<QraftShell>,
) -> impl IntoElement {
    let mut grid = div().grid().grid_cols(columns).gap(px(12.));
    for entry in entries {
        grid = grid.child(crate::ui::tool_card::render(
            shell, entry, card_width, window, cx,
        ));
    }
    grid
}
