//! 侧栏：224 px 展开 / 56 px 图标栏。
//!
//! 结构对齐 GPUI `ui/sidebar.rs`：52 px 顶栏（折叠 + 搜索）、导航列表
//! （所有工具 / 固定编辑器 / 收藏 / 8 分类展开）、底部扩展 / 设置 / 关于。

use nsh_core::{geometry::px, prelude::*};

use crate::catalog::{self, Category};
use crate::i18n::tr;
use crate::icons;
use crate::state::{self, View};
use crate::theme::{self, Theme};
use crate::tokens;
use crate::ui::kit;

pub fn render(collapsed: bool) -> AnyElement {
    let t = theme::theme();
    if collapsed {
        render_rail(&t)
    } else {
        render_expanded(&t)
    }
}

fn shell_bg(t: &Theme) -> nsh_core::element::View {
    view()
        .w_full()
        .h_full()
        .min_h_0()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .min_h_0()
        .overflow_hidden()
        .border_r_1()
        .border_r_color(t.sidebar_border)
        .bg(t.sidebar)
        .text_color(t.sidebar_foreground)
}

fn render_expanded(t: &Theme) -> AnyElement {
    let state = state::shell();
    let filtering = !state.sidebar_query.trim().is_empty();

    let top = view()
        .h(px(52.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_MD))
        .px(px(tokens::SPACE_LG))
        .child(toggle_button(t, false))
        .child(
            kit::text_field()
                .flex_1()
                .min_w_0()
                .h(px(32.))
                .value(move || state::shell().sidebar_query)
                .on_change(|value: &str| state::set_sidebar_query(value))
                .placeholder(tr("chrome.sidebar.search_placeholder"))
                .label(tr("chrome.sidebar.search_label")),
        );

    let mut list = view()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(2.))
        .px(px(tokens::SPACE_MD))
        .pb(px(tokens::SPACE_MD))
        .overflow_hidden();

    if filtering {
        let results = catalog::search(&state.sidebar_query);
        if results.is_empty() {
            list = list.child(
                view().px(px(tokens::SPACE_MD)).py(px(24.)).child(
                    text(crate::i18n::tr_fmt(
                        "chrome.sidebar.search_empty",
                        &[state.sidebar_query.as_str()],
                    ))
                    .text_size(px(tokens::FONT_SMALL))
                    .text_color(t.muted_foreground),
                ),
            );
        } else {
            let mut rows = view().flex().flex_col().gap(px(2.));
            for entry in results {
                let active =
                    state.view == View::Tool && state.current_tool.as_deref() == Some(entry.id);
                rows = rows.child(tool_row(t, entry, active, false));
            }
            list = list.child(scroll().flex_1().min_h_0().overflow_hidden().child(rows));
        }
    } else {
        let mut rows = view().flex().flex_col().gap(px(2.));
        rows = rows.child(nav_row(
            t,
            "house",
            tr("chrome.sidebar.tools"),
            state.view == View::Welcome,
            state::show_welcome,
        ));
        if let Some(entry) = catalog::find(catalog::DEFAULT_TOOL_ID) {
            let active =
                state.view == View::Tool && state.current_tool.as_deref() == Some(entry.id);
            rows = rows.child(tool_row(t, entry, active, false));
        }

        // 收藏区：平铺，不重复显示默认编辑器已占用的位置。
        let favorites: Vec<&'static catalog::Entry> = state
            .favorites
            .iter()
            .filter_map(|id| catalog::find(id))
            .collect();
        for entry in favorites {
            let active =
                state.view == View::Tool && state.current_tool.as_deref() == Some(entry.id);
            rows = rows.child(tool_row(t, entry, active, false));
        }

        for category in Category::ALL {
            let tools: Vec<&'static catalog::Entry> = catalog::visible_tools()
                .filter(|entry| entry.category == *category)
                .filter(|entry| entry.id != catalog::DEFAULT_TOOL_ID)
                .collect();
            if tools.is_empty() {
                continue;
            }
            let expanded = state
                .expanded_categories
                .iter()
                .any(|id| id == category.id());
            rows = rows.child(category_row(t, *category, expanded));
            if expanded {
                for entry in tools {
                    let active =
                        state.view == View::Tool && state.current_tool.as_deref() == Some(entry.id);
                    rows = rows.child(tool_row(t, entry, active, true));
                }
            }
        }
        list = list.child(scroll().flex_1().min_h_0().overflow_hidden().child(rows));
    }

    let footer = view()
        .flex_shrink_0()
        .border_t_1()
        .border_t_color(t.sidebar_border)
        .flex()
        .flex_col()
        .gap(px(2.))
        .px(px(tokens::SPACE_SM))
        .py(px(tokens::SPACE_SM))
        .child(nav_row(
            t,
            "puzzle",
            tr("chrome.sidebar.manage_extensions"),
            state.view == View::Extensions,
            state::show_extensions,
        ))
        .child(nav_row(
            t,
            "settings",
            tr("chrome.sidebar.settings"),
            state.overlay == Some(state::Overlay::Settings),
            || state::toggle_overlay(state::Overlay::Settings),
        ))
        .child(nav_row(
            t,
            "info",
            tr("chrome.sidebar.about"),
            state.overlay == Some(state::Overlay::About),
            || state::toggle_overlay(state::Overlay::About),
        ));

    shell_bg(t)
        .child(top)
        .child(list)
        .child(footer)
        .into_element()
}

fn render_rail(t: &Theme) -> AnyElement {
    let state = state::shell();
    let mut column = shell_bg(t)
        .items_center()
        .child(
            view()
                .h(px(48.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .child(toggle_button(t, true)),
        )
        .child(
            scroll().flex_1().min_h_0().child(
                view()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(2.))
                    .py(px(tokens::SPACE_XS))
                    .child(rail_button(
                        t,
                        "house",
                        tr("chrome.sidebar.tools"),
                        state.view == View::Welcome,
                        state::show_welcome,
                    ))
                    .children(
                        if let Some(entry) = catalog::find(catalog::DEFAULT_TOOL_ID) {
                            let active = state.view == View::Tool
                                && state.current_tool.as_deref() == Some(entry.id);
                            let id = entry.id;
                            vec![rail_button(
                                t,
                                entry.icon,
                                catalog::display_name(entry),
                                active,
                                move || state::open_tool(id),
                            )]
                        } else {
                            Vec::new()
                        },
                    )
                    .child(
                        view()
                            .my(px(tokens::SPACE_XS))
                            .h(px(1.))
                            .w(px(24.))
                            .bg(t.sidebar_border),
                    )
                    .children(Category::ALL.iter().map(|category| {
                        let active = state
                            .expanded_categories
                            .iter()
                            .any(|id| id == category.id());
                        let id = category.id();
                        rail_button(
                            t,
                            category.icon(),
                            catalog::display_category_label(*category),
                            active,
                            move || {
                                state::expand_category(id);
                            },
                        )
                    })),
            ),
        )
        .child(
            view()
                .flex_shrink_0()
                .border_t_1()
                .border_t_color(t.sidebar_border)
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.))
                .py(px(tokens::SPACE_SM))
                .child(rail_button(
                    t,
                    "settings",
                    tr("chrome.sidebar.settings"),
                    state.overlay == Some(state::Overlay::Settings),
                    || state::toggle_overlay(state::Overlay::Settings),
                ))
                .child(rail_button(
                    t,
                    "info",
                    tr("chrome.sidebar.about"),
                    state.overlay == Some(state::Overlay::About),
                    || state::toggle_overlay(state::Overlay::About),
                )),
        );
    column = column.w_full();
    column.into_element()
}

fn toggle_button(t: &Theme, rail: bool) -> AnyElement {
    let label = if rail {
        tr("chrome.sidebar.expand")
    } else {
        tr("chrome.sidebar.collapse")
    };
    nsh_base::button()
        .w(px(32.))
        .h(px(32.))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .rounded(px(tokens::RADIUS_SM))
        .bg(kit::transparent())
        .hover(move |s| s.bg(theme::theme().sidebar_accent))
        .active(move |s| s.bg(theme::theme().border))
        .accessibility_label(label)
        .on_press(state::toggle_sidebar)
        .child(icons::icon("menu", tokens::ICON_MD, t.muted_foreground))
        .into_element()
}

fn nav_row(
    t: &Theme,
    icon: &'static str,
    label: &'static str,
    active: bool,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    let row = base_row(t, icon, label, active, false, None);
    row.on_press(move || on_press()).into_element()
}

fn rail_button(
    t: &Theme,
    icon: &'static str,
    label: &'static str,
    active: bool,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    let bg = if active {
        t.sidebar_accent
    } else {
        kit::transparent()
    };
    nsh_base::button()
        .w(px(36.))
        .h(px(36.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(tokens::RADIUS_SM))
        .bg(bg)
        .accessibility_label(label)
        .hover(move |s| s.bg(theme::theme().sidebar_accent))
        .active(move |s| s.bg(theme::theme().border))
        .on_press(move || on_press())
        .child(icons::icon(icon, tokens::ICON_MD, t.sidebar_foreground))
        .into_element()
}

fn category_row(t: &Theme, category: Category, expanded: bool) -> AnyElement {
    let id = category.id();
    let label = catalog::display_category_label(category);
    let icon = category.icon();
    let row = base_row(t, icon, label, false, false, None)
        .on_press(move || state::toggle_category(id))
        .child(icons::icon(
            if expanded {
                "chevron-down"
            } else {
                "chevron-right"
            },
            tokens::ICON_SM,
            t.muted_foreground,
        ));
    row.into_element()
}

fn tool_row(t: &Theme, entry: &'static catalog::Entry, active: bool, nested: bool) -> AnyElement {
    let id = entry.id;
    let favorite = state::is_favorite(id);
    let row = base_row(
        t,
        entry.icon,
        catalog::display_name(entry),
        active,
        nested,
        Some(star_toggle(t, entry, favorite)),
    )
    .on_press(move || state::open_tool(id));
    row.into_element()
}

fn star_toggle(t: &Theme, entry: &'static catalog::Entry, favorite: bool) -> AnyElement {
    let id = entry.id;
    let color = if favorite {
        t.primary
    } else {
        t.muted_foreground
    };
    nsh_base::button()
        .w(px(22.))
        .h(px(22.))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .rounded(px(tokens::RADIUS_XS))
        .bg(kit::transparent())
        .accessibility_label(tr("收藏 / 取消收藏"))
        .hover(move |s| s.bg(theme::theme().border))
        .on_press(move || state::toggle_favorite(id))
        .child(icons::icon("star", tokens::ICON_SM, color))
        .into_element()
}

fn base_row(
    t: &Theme,
    icon: &'static str,
    label: &str,
    active: bool,
    nested: bool,
    trailing: Option<AnyElement>,
) -> nsh_core::element::View {
    let bg = if active {
        t.sidebar_accent
    } else {
        kit::transparent()
    };
    let fg = if active {
        t.sidebar_accent_foreground
    } else {
        t.sidebar_foreground
    };
    let mut row = view()
        .relative()
        .w_full()
        .h(px(tokens::SIDEBAR_ROW_HEIGHT))
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_MD))
        .pl(px(if nested { 28. } else { 8. }))
        .pr(px(tokens::SPACE_MD))
        .rounded(px(tokens::RADIUS_SM))
        .bg(bg)
        .text_color(fg)
        .role(AccessibilityRole::Button)
        .label(label.to_owned())
        .hover(move |s| s.bg(theme::theme().sidebar_accent))
        .active(move |s| s.bg(theme::theme().border))
        .transition_colors()
        .duration(crate::motion::FAST_MS)
        .cursor_pointer();
    if active {
        row = row.child(
            view()
                .absolute()
                .left(px(0.))
                .top(px(6.))
                .w(px(3.))
                .h(px(20.))
                .rounded(px(2.))
                .bg(t.sidebar_primary),
        );
    }
    row = row.child(icons::icon(icon, tokens::ICON_MD, fg)).child(
        view().flex_1().min_w_0().child(
            text(label.to_owned())
                .text_size(px(tokens::FONT_BODY))
                .font_weight(if active {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(fg)
                .whitespace_nowrap(),
        ),
    );
    if let Some(trailing) = trailing {
        row = row.child(trailing);
    }
    row
}
