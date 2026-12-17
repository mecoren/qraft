//! 欢迎页：Hero + KPI + 最近 / 收藏 + 分类工具卡网格 + 反馈栏。
//!
//! 结构对齐 Qraft Tauri `WelcomePage.tsx` / GPUI `ui/welcome.rs`：
//! 内容宽 = 窗口宽 - 侧栏 - 40 px 内边距；卡片 `minmax(220px, 1fr)` 自适应列数。

use nsh_core::{geometry::px, prelude::*};

use crate::catalog::{self, Category};
use crate::i18n::tr;
use crate::icons;
use crate::motion;
use crate::state;
use crate::theme::{self, Theme};
use crate::tokens;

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
        (state::window_width() - sidebar - tokens::WELCOME_PADDING_X * 2.).max(220.);
    let (_, card_width) = tokens::welcome_grid(content_width);

    let mut body = view().w_full().flex().flex_col().child(hero(&t)).child(
        view()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(tokens::SPACE_XS))
            .px(px(tokens::WELCOME_PADDING_X))
            .pb(px(tokens::SPACE_XL))
            .child(kpis(&t, &state, content_width)),
    );

    let recents: Vec<&'static catalog::Entry> = state
        .recents
        .iter()
        .filter_map(|id| catalog::find(id))
        .filter(|entry| entry.special.is_none())
        .take(6)
        .collect();
    if !recents.is_empty() {
        body = body.child(section_title(
            tr("chrome.welcome.section_recents"),
            None,
            &t,
        ));
        body = body.child(tool_grid(&recents, card_width, &t));
    }

    let favorites: Vec<&'static catalog::Entry> = state
        .favorites
        .iter()
        .filter_map(|id| catalog::find(id))
        .collect();
    if !favorites.is_empty() {
        body = body.child(section_title(
            tr("chrome.welcome.section_favorites"),
            None,
            &t,
        ));
        body = body.child(tool_grid(&favorites, card_width, &t));
    }

    body = body.child(section_title(tr("chrome.sidebar.tools"), None, &t));
    let mut categories = view()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(tokens::SPACE_XXL))
        .px(px(tokens::WELCOME_PADDING_X));
    for category in Category::ALL {
        let tools = catalog::by_category(*category);
        if tools.is_empty() {
            continue;
        }
        categories = categories.child(
            view()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    view()
                        .flex()
                        .items_center()
                        .gap(px(tokens::SPACE_SM))
                        .child(icons::icon(category.icon(), tokens::ICON_MD, t.primary))
                        .child(
                            text(catalog::display_category_label(*category))
                                .text_size(px(tokens::FONT_BODY))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.foreground),
                        )
                        .child(
                            text(tools.len().to_string())
                                .text_size(px(tokens::FONT_SMALL))
                                .text_color(t.muted_foreground),
                        ),
                )
                .child(tool_grid(&tools, card_width, &t)),
        );
    }
    body = body.child(categories);
    body = body.child(feedback(&t));

    scroll()
        .flex_1()
        .min_h_0()
        .w_full()
        .child(body)
        .into_element()
}

fn hero(t: &Theme) -> AnyElement {
    view()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(tokens::SPACE_SM))
        .px(px(tokens::WELCOME_PADDING_X))
        .pt(px(tokens::SPACE_XXL))
        .pb(px(tokens::SPACE_XXL))
        .child(
            view()
                .flex()
                .items_center()
                .gap(px(tokens::SPACE_LG))
                .child(icons::icon("logo", tokens::ICON_HERO, t.foreground))
                .child(
                    view()
                        .flex()
                        .items_baseline()
                        .gap(px(tokens::SPACE_MD))
                        .child(
                            text(tr("chrome.welcome.greeting"))
                                .text_size(px(tokens::FONT_HERO))
                                .font_weight(FontWeight::BOLD)
                                .text_color(t.foreground),
                        )
                        .child(
                            text(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .text_size(px(tokens::FONT_SMALL))
                                .text_color(t.muted_foreground),
                        ),
                ),
        )
        .child(
            text(tr("chrome.welcome.tagline"))
                .text_size(px(tokens::FONT_BODY))
                .text_color(t.muted_foreground),
        )
        .into_element()
}

fn kpis(t: &Theme, state: &state::ShellState, content_width: f32) -> AnyElement {
    let columns: u16 = if state::window_width() >= 1024. { 4 } else { 2 };
    let card_width =
        (content_width - tokens::TOOL_CARD_GAP * (f32::from(columns) - 1.)) / f32::from(columns);
    view()
        .w_full()
        .flex()
        .flex_wrap()
        .gap(px(tokens::TOOL_CARD_GAP))
        .child(kpi_card(
            "boxes",
            tr("chrome.welcome.stat_tools"),
            catalog::visible_tools().count().to_string(),
            card_width,
            t,
        ))
        .child(kpi_card(
            "heart",
            tr("chrome.welcome.stat_favorites"),
            state.favorites.len().to_string(),
            card_width,
            t,
        ))
        .child(kpi_card(
            "clock-arrow-down",
            tr("chrome.welcome.stat_recents"),
            state.recents.len().to_string(),
            card_width,
            t,
        ))
        .child(kpi_card(
            "layout-grid",
            tr("chrome.welcome.stat_categories"),
            Category::ALL.len().to_string(),
            card_width,
            t,
        ))
        .into_element()
}

fn kpi_card(
    icon: &'static str,
    label: &'static str,
    value: String,
    width: f32,
    t: &Theme,
) -> AnyElement {
    let icon_bg = theme::mix(t.card, t.primary, 0.1);
    view()
        .w(px(width))
        .h(px(72.))
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_LG))
        .p(px(tokens::SPACE_LG))
        .rounded(px(tokens::RADIUS_LG))
        .border_1()
        .border_color(t.border)
        .bg(t.card)
        .shadow_sm()
        .child(
            view()
                .w(px(36.))
                .h(px(36.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(tokens::RADIUS_MD))
                .bg(icon_bg)
                .child(icons::icon(icon, tokens::ICON_MD, t.primary)),
        )
        .child(
            view()
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    text(value)
                        .text_size(px(tokens::FONT_PAGE))
                        .font_weight(FontWeight::BOLD)
                        .text_color(t.foreground),
                )
                .child(
                    text(label)
                        .text_size(px(tokens::FONT_SMALL))
                        .text_color(t.muted_foreground),
                ),
        )
        .into_element()
}

fn section_title(label: &'static str, extra: Option<String>, t: &Theme) -> AnyElement {
    let mut row = view()
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_MD))
        .px(px(tokens::WELCOME_PADDING_X))
        .pt(px(tokens::SPACE_LG))
        .pb(px(tokens::SPACE_MD))
        .child(
            text(label)
                .text_size(px(tokens::FONT_SUBTITLE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.foreground),
        );
    if let Some(extra) = extra {
        row = row.child(
            text(extra)
                .text_size(px(tokens::FONT_SMALL))
                .text_color(t.muted_foreground),
        );
    }
    row.into_element()
}

fn tool_grid(entries: &[&'static catalog::Entry], card_width: f32, t: &Theme) -> AnyElement {
    let mut grid = view()
        .w_full()
        .flex()
        .flex_wrap()
        .gap(px(tokens::TOOL_CARD_GAP))
        .px(px(tokens::WELCOME_PADDING_X));
    for entry in entries {
        grid = grid.child(tool_card(entry, card_width, t));
    }
    grid.into_element()
}

fn tool_card(entry: &'static catalog::Entry, width: f32, t: &Theme) -> AnyElement {
    let id = entry.id;
    let icon = entry.icon;
    let hover_border = t.card_hover_border();
    let hover_bg = t.popover;
    let icon_bg = theme::mix(t.card, t.primary, 0.1);
    let icon_border = theme::mix(t.card, t.primary, 0.16);
    nsh_base::button()
        .w(px(width))
        .h(px(tokens::TOOL_CARD_HEIGHT))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_LG))
        .p(px(tokens::SPACE_LG))
        .rounded(px(tokens::RADIUS_LG))
        .border_1()
        .border_color(t.border)
        .bg(t.card)
        .text_color(t.foreground)
        .accessibility_label(catalog::display_name(entry))
        .hover(move |s| {
            s.border_color(hover_border)
                .bg(hover_bg)
                .shadow_md()
                .top(px(-2.))
        })
        .transition_all()
        .duration(motion::duration(motion::TOOL_CARD_HOVER_MS))
        .ease_bezier(0.4, 0.0, 0.2, 1.0)
        .on_press(move || state::open_tool(id))
        .child(
            view()
                .w(px(tokens::TOOL_CARD_ICON))
                .h(px(tokens::TOOL_CARD_ICON))
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .rounded(px(tokens::RADIUS_MD))
                .border_1()
                .border_color(icon_border)
                .bg(icon_bg)
                .child(icons::icon(icon, tokens::ICON_LG, t.primary)),
        )
        .child(
            view()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    text(catalog::display_name(entry))
                        .text_size(px(tokens::FONT_BODY))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.foreground)
                        .truncate(),
                )
                .child(
                    text(catalog::display_description(entry))
                        .text_size(px(tokens::FONT_SMALL))
                        .text_color(t.muted_foreground)
                        .truncate(),
                ),
        )
        .into_element()
}

fn feedback(t: &Theme) -> AnyElement {
    let cta_bg = theme::mix(t.card, t.primary, 0.1);
    view()
        .w_full()
        .px(px(tokens::WELCOME_PADDING_X))
        .pt(px(tokens::SPACE_XXL))
        .pb(px(tokens::SPACE_XL))
        .child(
            view()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(tokens::SPACE_XL))
                .p(px(14.))
                .rounded(px(tokens::RADIUS_LG))
                .border_1()
                .border_color(t.border)
                .bg(t.card)
                .child(
                    text(tr("chrome.welcome.feedback"))
                        .text_size(px(tokens::FONT_SMALL))
                        .text_color(t.muted_foreground),
                )
                .child(
                    nsh_base::button()
                        .h(px(28.))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .gap(px(tokens::SPACE_SM))
                        .rounded(px(tokens::RADIUS_SM))
                        .bg(cta_bg)
                        .text_size(px(tokens::FONT_SMALL))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.primary)
                        .on_press(|| {
                            drop(nsh_core::element::open_url(ISSUES_URL));
                        })
                        .child(icons::icon("external-link", tokens::ICON_SM, t.primary))
                        .child(text(tr("chrome.welcome.propose_idea"))),
                ),
        )
        .into_element()
}
