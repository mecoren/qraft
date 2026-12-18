//! 欢迎页：紧凑品牌栏 + 页标题/统计元信息 + 分组工具列表。
//!
//! Linear 设计语言：工具不是卡片，而是「28pt 图标盒 + 15pt 名称 + 14pt 单行副标题」
//! 的列表行；分组靠 22pt 留白与小号组标题分隔（不用整宽色带），整屏只保留
//! 少量 indigo 主操作。

use nsh_core::{geometry::px, prelude::*};

use crate::catalog::{self, Category};
use crate::i18n::tr;
use crate::icons;
use crate::state;
use crate::theme::{self, Theme};
use crate::tokens;
use crate::ui::kit;

const ISSUES_URL: &str = "https://github.com/mecoren/qraft/issues/new";

pub fn render() -> AnyElement {
    let t = theme::theme();
    let state = state::shell();
    let sidebar = if state.sidebar_collapsed || state::window_width() < 760. {
        tokens::SIDEBAR_COLLAPSED
    } else {
        tokens::SIDEBAR_WIDTH
    };
    let content_width =
        (state::window_width() - sidebar - tokens::WELCOME_PADDING_X * 2.).max(288.);
    let columns = (((content_width + 8.) / 360.).floor() as usize).clamp(1, 4);
    // 留 2pt 亚像素余量：nsh 的 flex_wrap 对刚好铺满的固定宽度会因取整换行。
    let row_width = ((content_width - 8. * (columns as f32 - 1.)) / columns as f32 - 2.0).max(200.);

    let mut body = view()
        .w_full()
        .flex()
        .flex_col()
        .px(px(tokens::WELCOME_PADDING_X))
        .pt(px(tokens::SPACE_XXL))
        .pb(px(tokens::SPACE_XL))
        .child(hero(&t, &state));

    let recents: Vec<&'static catalog::Entry> = state
        .recents
        .iter()
        .filter_map(|id| catalog::find(id))
        .filter(|entry| entry.special.is_none())
        .take(6)
        .collect();
    if !recents.is_empty() {
        body = body
            .child(group_heading(
                "clock",
                tr("chrome.welcome.section_recents"),
                recents.len(),
                &t,
            ))
            .child(tool_grid(&recents, row_width, &t));
    }

    let favorites: Vec<&'static catalog::Entry> = state
        .favorites
        .iter()
        .filter_map(|id| catalog::find(id))
        .collect();
    if !favorites.is_empty() {
        body = body
            .child(group_heading(
                "heart",
                tr("chrome.welcome.section_favorites"),
                favorites.len(),
                &t,
            ))
            .child(tool_grid(&favorites, row_width, &t));
    }

    for category in Category::ALL {
        let tools = catalog::by_category(*category);
        if tools.is_empty() {
            continue;
        }
        body = body
            .child(group_heading(
                category.icon(),
                catalog::display_category_label(*category),
                tools.len(),
                &t,
            ))
            .child(tool_grid(&tools, row_width, &t));
    }
    body = body.child(feedback(&t));

    scroll()
        .flex_1()
        .min_h_0()
        .w_full()
        .child(body)
        .into_element()
}

fn inline_stat(value: String, label: &'static str, t: &Theme) -> AnyElement {
    view()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(
            text(value)
                .text_size(px(tokens::FONT_BODY))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.foreground),
        )
        .child(
            text(label)
                .text_size(px(tokens::FONT_CAPTION))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.ink_3),
        )
        .into_element()
}

fn hero(t: &Theme, state: &state::ShellState) -> AnyElement {
    view()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(tokens::SPACE_SM))
        .pb(px(20.))
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    view()
                        .size(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .rounded(px(tokens::RADIUS_MD))
                        .border_1()
                        .border_color(t.border)
                        .bg(t.surface_2)
                        .child(icons::icon("code-xml", 15., t.ink_2)),
                )
                .child(
                    text(tr("chrome.welcome.greeting"))
                        .text_size(px(tokens::FONT_HERO))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.foreground),
                )
                .child(
                    text(format!("v{}", env!("CARGO_PKG_VERSION")))
                        .font_family(tokens::FONT_MONO_FAMILY)
                        .text_size(px(tokens::FONT_MICRO))
                        .text_color(t.ink_3)
                        .ml(px(4.)),
                ),
        )
        .child(
            text(tr("chrome.welcome.tagline"))
                .text_size(px(tokens::FONT_BODY))
                .text_color(t.ink_2),
        )
        .child(
            view()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(px(18.))
                .gap_y(px(4.))
                .mt(px(10.))
                .child(inline_stat(
                    catalog::visible_tools().count().to_string(),
                    tr("工具"),
                    t,
                ))
                .child(inline_stat(
                    state.favorites.len().to_string(),
                    tr("收藏"),
                    t,
                ))
                .child(inline_stat(state.recents.len().to_string(), tr("最近"), t))
                .child(inline_stat(Category::ALL.len().to_string(), tr("分类"), t)),
        )
        .into_element()
}

/// 分组标题：状态符号 12 + 组名 13 medium ink-2 + 数量 13 ink-3；上方 22pt 留白。
fn group_heading(icon: &'static str, label: &'static str, count: usize, t: &Theme) -> AnyElement {
    view()
        .flex()
        .items_center()
        .gap(px(8.))
        .mt(px(tokens::SPACE_XXL))
        .mb(px(8.))
        .child(icons::icon(icon, 12., t.ink_3))
        .child(
            text(label)
                .text_size(px(tokens::FONT_META))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.ink_2),
        )
        .child(
            text(count.to_string())
                .text_size(px(tokens::FONT_META))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.ink_3)
                .ml(px(2.)),
        )
        .into_element()
}

/// 工具列表：等宽多列行布局，行间 8pt，无卡片/边框/分割线。
fn tool_grid(entries: &[&'static catalog::Entry], row_width: f32, t: &Theme) -> AnyElement {
    let mut grid = view().w_full().flex().flex_wrap().gap(px(8.));
    for entry in entries {
        grid = grid.child(tool_row(entry, row_width, t));
    }
    grid.into_element()
}

fn tool_row(entry: &'static catalog::Entry, width: f32, t: &Theme) -> AnyElement {
    let id = entry.id;
    let icon = entry.icon;
    nsh_base::button()
        .w(px(width))
        .h(px(48.))
        .min_w(px(0.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(6.))
        .rounded(px(tokens::RADIUS_MD))
        .bg(kit::transparent())
        .text_color(t.foreground)
        .accessibility_label(catalog::display_name(entry))
        .hover(move |s| s.bg(t.accent))
        .active(move |s| s.bg(t.secondary))
        .transition_colors()
        .duration(crate::motion::duration(crate::motion::FAST_MS))
        .on_press(move || state::open_tool(id))
        .child(
            view()
                .w(px(28.))
                .h(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .rounded(px(tokens::RADIUS_MD))
                .bg(t.surface_2)
                .child(icons::icon(icon, 15., t.ink_2)),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    text(catalog::display_name(entry))
                        .text_size(px(tokens::FONT_BODY))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.foreground)
                        .truncate(),
                )
                .child(
                    text(catalog::display_description(entry))
                        .text_size(px(tokens::FONT_SUBTITLE))
                        .text_color(t.ink_2)
                        .truncate(),
                ),
        )
        .into_element()
}

/// 底部反馈栏：一行安静的文字链接，不用卡片包裹。
fn feedback(t: &Theme) -> AnyElement {
    view()
        .w_full()
        .mt(px(tokens::SPACE_XXL))
        .pt(px(14.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(tokens::SPACE_XL))
        .border_t_1()
        .border_t_color(t.border)
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(icons::icon("info", 14., t.ink_3))
                .child(
                    text(tr("chrome.welcome.feedback"))
                        .text_size(px(tokens::FONT_CAPTION))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.ink_2),
                ),
        )
        .child(
            nsh_base::button()
                .h(px(28.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(tokens::SPACE_SM))
                .rounded(px(tokens::RADIUS_SM))
                .border_1()
                .border_color(t.border)
                .bg(kit::transparent())
                .text_size(px(tokens::FONT_CAPTION))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.foreground)
                .hover(move |s| s.bg(t.accent))
                .on_press(|| {
                    drop(nsh_core::element::open_url(ISSUES_URL));
                })
                .child(text(tr("chrome.welcome.propose_idea"))),
        )
        .into_element()
}
