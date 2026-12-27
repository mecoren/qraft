//! 欢迎页：紧凑品牌栏 + 页标题/统计元信息 + 分组工具列表。
//!
//! Linear 设计语言：无工具卡片网格、无卡片边框和投影；每个工具是一行
//! 「28pt 状态图标 + 15pt 名称 + 14pt 副标题」，分组仅靠 22pt 留白与小号组标题
//! 分隔，整屏只保留极少数 indigo 主操作。

use gpui::component::scroll::ScrollableElement as _;
use gpui::component::{ActiveTheme, Icon};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Context, Hsla, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    StatefulInteractiveElement, Styled, TestSupportExt, div, px,
};

use crate::catalog::{self, Category};
use crate::i18n;
use crate::theme;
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
    let ink_2 = theme.muted_foreground;
    let ink_3 = theme::token_for(theme.background, "ink-3").unwrap_or(ink_2);
    let surface_2 = theme.secondary;
    let border = theme.border;
    let lang = shell.lang();

    let sidebar = if shell.sidebar_collapsed() {
        crate::ui::sidebar::SIDEBAR_COLLAPSED
    } else {
        crate::ui::sidebar::SIDEBAR_WIDTH
    };
    let content_width = (window.bounds().size.width.as_f32() - sidebar - 40.).max(288.);
    let columns = (((content_width + 8.) / 360.).floor() as u16).clamp(1, 4);
    let row_width = (content_width - 8. * f32::from(columns - 1)) / f32::from(columns);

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

    // Hero：32pt 图标盒 + 24pt semibold 标题 + 等宽版本号 + 15pt 副标题 + 行内统计。
    page = page.child(
        div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(20.))
            .pt(px(24.))
            .pb(px(18.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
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
                                    .path(crate::ui::icon_path("code-xml"))
                                    .size(px(16.))
                                    .text_color(ink_2),
                            ),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(gpui::rems(24.0 / 15.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(foreground)
                            .child(shell::label(shell, "chrome.welcome.greeting")),
                    )
                    .child(
                        div()
                            .font_family(theme.mono_font_family.clone())
                            .text_size(gpui::rems(11.0 / 15.0))
                            .text_color(ink_3)
                            .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
                    ),
            )
            .child(
                div()
                    .text_size(gpui::rems(1.0))
                    .line_height(px(20.))
                    .text_color(ink_2)
                    .child(shell::label(shell, "chrome.welcome.tagline")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap_x(px(18.))
                    .gap_y(px(4.))
                    .mt(px(10.))
                    .child(inline_stat(
                        catalog::visible_tools().count().to_string(),
                        stat_label(lang, "工具", "tools"),
                        foreground,
                        ink_3,
                    ))
                    .child(inline_stat(
                        shell.favorites().len().to_string(),
                        stat_label(lang, "收藏", "favorites"),
                        foreground,
                        ink_3,
                    ))
                    .child(inline_stat(
                        shell.recents().len().to_string(),
                        stat_label(lang, "最近", "recent"),
                        foreground,
                        ink_3,
                    ))
                    .child(inline_stat(
                        Category::ALL.len().to_string(),
                        stat_label(lang, "分类", "categories"),
                        foreground,
                        ink_3,
                    )),
            ),
    );

    let mut body = div().flex().flex_col().px(px(20.)).pt(px(18.)).pb(px(16.));

    // 最近使用（最多 6 个，为空隐藏）。
    let recents: Vec<&'static catalog::Entry> = shell
        .recents()
        .iter()
        .filter_map(|id| catalog::find(id))
        .filter(|entry| !catalog::is_cut(entry.id))
        .take(6)
        .collect();
    if !recents.is_empty() {
        body = body
            .child(group_heading(
                shell,
                "clock",
                shell::label(shell, "chrome.welcome.section_recents"),
                recents.len(),
                ink_2,
                ink_3,
            ))
            .child(tool_grid(
                shell, &recents, columns, row_width, "recent", window, cx,
            ));
    }

    // 收藏（为空隐藏）。
    let favorites = shell.favorite_entries();
    if !favorites.is_empty() {
        body = body
            .child(group_heading(
                shell,
                "heart",
                shell::label(shell, "chrome.welcome.section_favorites"),
                favorites.len(),
                ink_2,
                ink_3,
            ))
            .child(tool_grid(
                shell, &favorites, columns, row_width, "favorite", window, cx,
            ));
    }

    // 所有工具：按分类分组，组间 22pt 留白，无整宽色带。
    for category in Category::ALL {
        let tools: Vec<&'static catalog::Entry> = catalog::visible_tools()
            .filter(|entry| entry.category == *category)
            .collect();
        if tools.is_empty() {
            continue;
        }
        body = body
            .child(group_heading(
                shell,
                category.icon(),
                catalog::category_label(*category, lang),
                tools.len(),
                ink_2,
                ink_3,
            ))
            .child(tool_grid(shell, &tools, columns, row_width, "", window, cx));
    }

    // 底部反馈栏：一行安静的文字链接，不用卡片包裹。
    body = body.child(
        div()
            .mt(px(22.))
            .pt(px(14.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.))
            .border_t_1()
            .border_color(border)
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Icon::empty()
                            .path(crate::ui::icon_path("info"))
                            .size(px(14.))
                            .text_color(ink_3),
                    )
                    .child(
                        div()
                            .text_size(gpui::rems(13.0 / 15.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(ink_2)
                            .child(shell::label(shell, "chrome.welcome.feedback")),
                    ),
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
                        this.child(interaction::focus_ring(theme.primary.opacity(0.6), 6.))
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
                    .px(px(10.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(border)
                    .text_size(gpui::rems(13.0 / 15.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(foreground)
                    .hover(move |style| style.bg(theme.accent))
                    .on_click(|_, _, _| {
                        crate::boot::link::open_external(ISSUES_URL);
                    })
                    .child(shell::label(shell, "chrome.welcome.propose_idea"))
            }),
    );

    page.child(body)
}

const fn stat_label(lang: i18n::Lang, zh: &'static str, en: &'static str) -> &'static str {
    if matches!(lang, i18n::Lang::EnUs) {
        en
    } else {
        zh
    }
}

/// 行内统计：15 medium 表格数字 + 13 medium ink-3 标签；不做大数字/KPI 卡片。
fn inline_stat(value: String, label: &'static str, ink: Hsla, muted: Hsla) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(
            div()
                .text_size(gpui::rems(1.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(ink)
                .child(value),
        )
        .child(
            div()
                .text_size(gpui::rems(13.0 / 15.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(muted)
                .child(label),
        )
}

/// 分组标题：状态符号 12 + 组名 13 medium ink-2 + 数量 13 ink-3；上方 22pt 留白。
fn group_heading(
    shell: &QraftShell,
    icon: &'static str,
    title: &'static str,
    count: usize,
    ink_2: Hsla,
    ink_3: Hsla,
) -> impl IntoElement {
    let _ = shell;
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .mt(px(22.))
        .mb(px(8.))
        .child(
            Icon::empty()
                .path(crate::ui::icon_path(icon))
                .size(px(12.))
                .text_color(ink_3),
        )
        .child(
            div()
                .text_size(gpui::rems(13.0 / 15.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(ink_2)
                .child(title.to_string()),
        )
        .child(
            div()
                .ml(px(2.))
                .text_size(gpui::rems(13.0 / 15.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(ink_3)
                .child(count.to_string()),
        )
}

/// 工具列表：等宽多列行布局，行间 8pt，无卡片/边框/分割线。
fn tool_grid(
    shell: &QraftShell,
    entries: &[&'static catalog::Entry],
    columns: u16,
    row_width: f32,
    section: &'static str,
    window: &gpui::Window,
    cx: &Context<QraftShell>,
) -> impl IntoElement {
    let mut grid = div().grid().grid_cols(columns).gap(px(8.));
    for entry in entries {
        grid = grid.child(crate::ui::tool_card::render(
            shell, entry, row_width, section, window, cx,
        ));
    }
    grid
}
