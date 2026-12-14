//! 侧栏：展开 224px / 折叠 56px，结构与 Tauri `Sidebar.tsx` 对齐。
//!
//! 展开态（自上而下）：折叠按钮 + 搜索框；「所有工具」；固定「文本编辑器」；
//! 收藏工具（平铺）；8 个可折叠分类（图标 + 展开箭头）；底部「管理扩展 / 设置 / 关于」。
//! 折叠态只留图标栏；点击分类图标会展开侧栏并同时展开该分类。
//!
//! 右键菜单：工具行提供「在新窗口打开 / 收藏 / 取消收藏 / 上移 / 下移」；
//! 固定文本编辑器只提供「在新窗口打开」。收藏顺序持久化到 `prefs.json`。

use gpui::component::input::Input;
use gpui::component::menu::{ContextMenuExt, PopupMenuItem};
use gpui::component::scroll::ScrollableElement as _;
use gpui::component::{ActiveTheme, Icon};
use gpui::prelude::FluentBuilder as _;

use gpui::{
    AnyElement, Context, Hsla, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, div, px,
};

use crate::catalog::{self, Category, Entry};
use crate::i18n;
use crate::ui::shell::{self, Overlay, QraftShell, SidebarNavItem, View};

pub const SIDEBAR_WIDTH: f32 = 224.;
pub const SIDEBAR_COLLAPSED: f32 = 56.;
const ROW_HEIGHT: f32 = 32.;

/// 侧栏渲染期收集的可见行顺序（方向键导航用）。
///
/// 每帧重建：搜索过滤、分类展开与收藏顺序变化都会改变可见行集合。
#[derive(Default)]
struct NavLog {
    items: Vec<SidebarNavItem>,
    list_rows: usize,
}

impl NavLog {
    /// 滚动容器内的行；`list_index` 是它的直接子元素下标。
    fn push_list(&mut self, key: impl Into<String>) {
        self.items.push(SidebarNavItem {
            focus_key: key.into(),
            list_index: Some(self.list_rows),
        });
        self.list_rows += 1;
    }

    /// 顶栏 / 底部入口：不在滚动容器内，只参与焦点移动。
    fn push_chrome(&mut self, key: impl Into<String>) {
        self.items.push(SidebarNavItem {
            focus_key: key.into(),
            list_index: None,
        });
    }
}

/// 渲染侧栏。
#[allow(clippy::too_many_lines)] // 单一视图树，拆分会割裂布局阅读顺序
pub fn render(shell: &QraftShell, window: &Window, cx: &Context<QraftShell>) -> gpui::AnyElement {
    let theme = cx.theme();
    let base_alpha = if shell.surface_translucent() {
        crate::theme::layer_alpha(shell.palette(), "layer-base").unwrap_or(1.)
    } else {
        1.
    };
    let background = theme.sidebar.opacity(base_alpha);
    let border = theme.sidebar_border;
    let foreground = theme.sidebar_foreground;
    let muted = theme.muted_foreground;
    let hover = theme.sidebar_accent;
    let item_background = theme.sidebar_accent;
    let item_foreground = theme.sidebar_accent_foreground;
    let collapsed = shell.sidebar_collapsed();
    let lang = shell.lang();
    let view = shell.view();
    let current_id = shell.current_tool().map(|entry| entry.id);
    let filtering = !shell.search_query().trim().is_empty();
    let mut nav = NavLog::default();

    let column = div()
        .id("qraft-sidebar")
        .test_support()
        .w_full()
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .overflow_hidden()
        .border_r_1()
        .border_color(border)
        .bg(background)
        .text_color(foreground);

    if collapsed {
        let rail = render_rail(
            shell,
            column,
            border,
            foreground,
            muted,
            hover,
            item_background,
            item_foreground,
            &mut nav,
            window,
            cx,
        );
        shell.set_sidebar_nav(nav.items);
        return rail.into_any_element();
    }

    // 顶栏：折叠按钮 + 搜索框（Tauri 的汉堡与搜索同一行）。
    let toggle_focus = shell.row_focus("sidebar-toggle", cx);
    let column = column.child(
        div()
            .h(px(52.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .child(
                div()
                    .id("sidebar-toggle")
                    .relative()
                    .track_focus(&toggle_focus)
                    .when(toggle_focus.is_focused(window), |this| {
                        this.child(focus_outline(cx))
                    })
                    .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                        if handle_tab(event, window, cx) {
                            return;
                        }
                        if is_activate_key(event) {
                            this.toggle_sidebar(cx);
                        }
                    }))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(32.))
                    .rounded(px(6.))
                    .aria_label(i18n::t(lang, "chrome.sidebar.collapse"))
                    .hover_fills_in_place()
                    .hover(move |style| style.bg(hover))
                    .tooltip(move |window, cx| {
                        crate::ui::tooltip(i18n::t(lang, "chrome.sidebar.collapse"))
                            .build(window, cx)
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_sidebar(cx)))
                    .child(
                        Icon::empty()
                            .path(crate::ui::icon_path("menu"))
                            .size(px(16.))
                            .text_color(muted),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .capture_key_down(cx.listener(
                        |this, event: &gpui::KeyDownEvent, window, cx| {
                            let modifiers = event.keystroke.modifiers;
                            if event.keystroke.key == "down"
                                && !modifiers.control
                                && !modifiers.alt
                                && !modifiers.shift
                                && !modifiers.platform
                                && this.focus_first_sidebar_row(window, cx)
                            {
                                cx.stop_propagation();
                                return;
                            }
                            if event.keystroke.key == "tab" {
                                cx.stop_propagation();
                                if modifiers.shift {
                                    window.focus_prev(cx);
                                } else {
                                    window.focus_next(cx);
                                }
                            }
                        },
                    ))
                    .child(
                        Input::new(shell.search_input())
                            .cleanable(true)
                            .aria_label(i18n::t(lang, "chrome.sidebar.search_label"))
                            .prefix(
                                Icon::empty()
                                    .path(crate::ui::icon_path("search"))
                                    .size(px(14.))
                                    .text_color(muted),
                            )
                            .w_full(),
                    ),
            ),
    );

    let mut list = div()
        .id("sidebar-list")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(shell.sidebar_scroll())
        .vertical_scrollbar(shell.sidebar_scroll())
        .flex()
        .flex_col()
        .gap(px(2.))
        .px(px(8.))
        .pb(px(8.));

    if filtering {
        let results = shell.search_results();
        if results.is_empty() {
            list = list.child(
                div()
                    .id("sidebar-search-empty")
                    .test_support()
                    .px(px(8.))
                    .py(px(24.))
                    .text_center()
                    .text_size(px(12.))
                    .text_color(muted)
                    .child(i18n::t_with(
                        lang,
                        "chrome.sidebar.search_empty",
                        &[("query", shell.search_query())],
                    )),
            );
        } else {
            for entry in results {
                let active = view == View::Tool && Some(entry.id) == current_id;
                list = list.child(tool_row(
                    shell,
                    entry,
                    active,
                    foreground,
                    hover,
                    item_background,
                    item_foreground,
                    false,
                    window,
                    cx,
                    &mut nav,
                ));
            }
        }
    } else {
        // 所有工具 / 固定文本编辑器。
        list = list
            .child(nav_row(
                shell,
                "sidebar-all-tools",
                "house",
                shell::label(shell, "chrome.sidebar.tools"),
                view == View::Welcome,
                foreground,
                hover,
                item_background,
                item_foreground,
                None,
                window,
                cx,
                QraftShell::show_welcome,
                &mut nav,
            ))
            .child(catalog::find(catalog::DEFAULT_TOOL_ID).map_or_else(
                || div().into_any_element(),
                |entry| {
                    nav_row(
                        shell,
                        "sidebar-text-editor",
                        entry.icon,
                        catalog::name(entry, shell.lang()),
                        view == View::Tool && current_id == Some(catalog::DEFAULT_TOOL_ID),
                        foreground,
                        hover,
                        item_background,
                        item_foreground,
                        Some(entry),
                        window,
                        cx,
                        |this, window, cx| this.open_tool(catalog::DEFAULT_TOOL_ID, window, cx),
                        &mut nav,
                    )
                    .into_any_element()
                },
            ));

        // 收藏区（平铺，无分组标题；与 Tauri 一致）。
        for entry in shell.favorite_entries() {
            let active = view == View::Tool && Some(entry.id) == current_id;
            list = list.child(tool_row(
                shell,
                entry,
                active,
                foreground,
                hover,
                item_background,
                item_foreground,
                false,
                window,
                cx,
                &mut nav,
            ));
        }

        // 分类分组。
        for category in Category::ALL {
            let tools: Vec<&'static Entry> = catalog::visible_tools()
                .filter(|entry| entry.category == *category)
                .filter(|entry| entry.id != catalog::DEFAULT_TOOL_ID)
                .collect();
            if tools.is_empty() {
                continue;
            }

            let expanded = shell.is_category_expanded(category.id());
            list = list.child(category_header(
                shell, *category, expanded, foreground, muted, hover, window, cx, &mut nav,
            ));

            if expanded {
                for entry in tools {
                    let active = view == View::Tool && Some(entry.id) == current_id;
                    list = list.child(tool_row(
                        shell,
                        entry,
                        active,
                        foreground,
                        hover,
                        item_background,
                        item_foreground,
                        true,
                        window,
                        cx,
                        &mut nav,
                    ));
                }
            }
        }
    }

    let active_overlay = shell.overlay();

    let column = column.child(list).child(
        div()
            .flex_shrink_0()
            .border_t_1()
            .border_color(border)
            .flex()
            .flex_col()
            .gap(px(1.))
            .px(px(6.))
            .py(px(6.))
            .child(footer_row(
                shell,
                "sidebar-extensions",
                "puzzle",
                shell::label(shell, "chrome.sidebar.manage_extensions"),
                view == View::Extensions,
                foreground,
                hover,
                item_background,
                item_foreground,
                window,
                cx,
                QraftShell::show_extensions,
                &mut nav,
            ))
            .child(footer_row(
                shell,
                "sidebar-settings",
                "settings",
                shell::label(shell, "settings.title"),
                active_overlay == Some(Overlay::Settings),
                foreground,
                hover,
                item_background,
                item_foreground,
                window,
                cx,
                |this, window, cx| this.open_overlay(Overlay::Settings, window, cx),
                &mut nav,
            ))
            .child(footer_row(
                shell,
                "sidebar-about",
                "info",
                shell::label(shell, "chrome.about.title"),
                active_overlay == Some(Overlay::About),
                foreground,
                hover,
                item_background,
                item_foreground,
                window,
                cx,
                |this, window, cx| this.open_overlay(Overlay::About, window, cx),
                &mut nav,
            )),
    );

    shell.set_sidebar_nav(nav.items);
    column.into_any_element()
}

/// 折叠态图标栏：展开按钮、首页、固定编辑器、分类、底部设置/关于。
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn render_rail<E: ParentElement + Styled + IntoElement>(
    shell: &QraftShell,
    mut column: E,
    border: Hsla,
    foreground: Hsla,
    muted: Hsla,
    hover: Hsla,
    item_background: Hsla,
    item_foreground: Hsla,
    nav: &mut NavLog,
    window: &Window,
    cx: &Context<QraftShell>,
) -> E {
    let lang = shell.lang();
    let editor_label = catalog::find(catalog::DEFAULT_TOOL_ID)
        .map_or("Text Editor", |entry| catalog::name(entry, lang));
    let view = shell.view();
    let current_id = shell.current_tool().map(|entry| entry.id);
    let settings_active = shell.overlay() == Some(Overlay::Settings);
    let about_active = shell.overlay() == Some(Overlay::About);
    let expand_focus = shell.row_focus("sidebar-rail-expand", cx);
    nav.push_chrome("sidebar-rail-expand");

    column = column
        .child(
            div()
                .h(px(48.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .id("sidebar-expand")
                        .relative()
                        .track_focus(&expand_focus)
                        .when(expand_focus.is_focused(window), |this| {
                            this.child(focus_outline(cx))
                        })
                        .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                            if handle_tab(event, window, cx) {
                                return;
                            }
                            if this.row_navigates(event, window, cx) {
                                return;
                            }
                            if is_activate_key(event) {
                                this.toggle_sidebar(cx);
                            }
                        }))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(32.))
                        .rounded(px(6.))
                        .aria_label(i18n::t(lang, "chrome.sidebar.expand"))
                        .hover_fills_in_place()
                        .hover(move |style| style.bg(hover))
                        .tooltip(move |window, cx| {
                            crate::ui::tooltip(i18n::t(lang, "chrome.sidebar.expand"))
                                .build(window, cx)
                        })
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_sidebar(cx)))
                        .child(
                            Icon::empty()
                                .path(crate::ui::icon_path("menu"))
                                .size(px(16.))
                                .text_color(muted),
                        ),
                ),
        )
        .child(
            div()
                .id("sidebar-rail-list")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(shell.rail_scroll())
                .vertical_scrollbar(shell.rail_scroll())
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.))
                .py(px(4.))
                .child(rail_icon(
                    shell,
                    "rail-home",
                    "house",
                    i18n::t(lang, "chrome.sidebar.tools"),
                    view == View::Welcome,
                    foreground,
                    hover,
                    item_background,
                    item_foreground,
                    window,
                    cx,
                    QraftShell::show_welcome,
                    nav,
                ))
                .child(rail_icon(
                    shell,
                    "rail-editor",
                    "file-code",
                    editor_label,
                    view == View::Tool && current_id == Some(catalog::DEFAULT_TOOL_ID),
                    foreground,
                    hover,
                    item_background,
                    item_foreground,
                    window,
                    cx,
                    |this, window, cx| this.open_tool(catalog::DEFAULT_TOOL_ID, window, cx),
                    nav,
                ))
                .child(div().my(px(4.)).h(px(1.)).w(px(24.)).bg(border))
                .children(Category::ALL.iter().map(|category| {
                    let id = category.id();
                    let icon = category.icon();
                    let label = catalog::category_label(*category, lang);
                    let focus = shell.row_focus(format!("sidebar-rail-{id}"), cx);
                    nav.push_chrome(format!("sidebar-rail-{id}"));
                    div()
                        .id(SharedString::from(format!("rail-{id}")))
                        .track_focus(&focus)
                        .when(focus.is_focused(window), |this| {
                            this.child(focus_outline(cx))
                        })
                        .on_key_down(cx.listener(
                            move |this, event: &gpui::KeyDownEvent, window, cx| {
                                if handle_tab(event, window, cx) {
                                    return;
                                }
                                if this.row_navigates(event, window, cx) {
                                    return;
                                }
                                if is_activate_key(event) {
                                    this.expand_category(id, cx);
                                    this.toggle_sidebar(cx);
                                }
                            },
                        ))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(36.))
                        .rounded(px(6.))
                        .hover_fills_in_place()
                        .hover(move |style| style.bg(hover))
                        .tooltip(move |window, cx| crate::ui::tooltip(label).build(window, cx))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.expand_category(id, cx);
                            this.toggle_sidebar(cx);
                        }))
                        .child(
                            Icon::empty()
                                .path(crate::ui::icon_path(icon))
                                .size(px(16.))
                                .text_color(foreground),
                        )
                })),
        )
        .child(
            div()
                .flex_shrink_0()
                .border_t_1()
                .border_color(border)
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.))
                .py(px(6.))
                .child(rail_icon(
                    shell,
                    "rail-settings",
                    "settings",
                    i18n::t(lang, "chrome.sidebar.settings"),
                    settings_active,
                    foreground,
                    hover,
                    item_background,
                    item_foreground,
                    window,
                    cx,
                    |this, window, cx| this.open_overlay(Overlay::Settings, window, cx),
                    nav,
                ))
                .child(rail_icon(
                    shell,
                    "rail-about",
                    "info",
                    i18n::t(lang, "chrome.sidebar.about"),
                    about_active,
                    foreground,
                    hover,
                    item_background,
                    item_foreground,
                    window,
                    cx,
                    |this, window, cx| this.open_overlay(Overlay::About, window, cx),
                    nav,
                )),
        );

    column.text_color(foreground)
}

/// 通用导航行（所有工具 / 固定编辑器 / 底部入口）。
#[allow(clippy::too_many_arguments)]
fn nav_row(
    shell: &QraftShell,
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    active: bool,
    foreground: Hsla,
    hover: Hsla,
    item_background: Hsla,
    item_foreground: Hsla,
    menu_entry: Option<&'static Entry>,
    window: &Window,
    cx: &Context<QraftShell>,
    on_click: impl Fn(&mut QraftShell, &mut Window, &mut Context<QraftShell>) + 'static,
    nav: &mut NavLog,
) -> AnyElement {
    nav.push_list(format!("sidebar-nav-{id}"));
    let menu_this = cx.entity();
    let focus = shell.row_focus(format!("sidebar-nav-{id}"), cx);
    let activate = std::rc::Rc::new(on_click);
    let click_activate = activate.clone();

    let row = div()
        .id(id)
        .test_support()
        .role(gpui::Role::Button)
        .aria_label(label)
        .aria_selected(active)
        .track_focus(&focus)
        .when(focus.is_focused(window), |this| {
            this.child(focus_outline(cx))
        })
        .on_key_down(
            cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                if handle_tab(event, window, cx) {
                    return;
                }
                if this.row_navigates(event, window, cx) {
                    return;
                }
                if is_activate_key(event) {
                    activate(this, window, cx);
                }
            }),
        )
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(ROW_HEIGHT))
        .relative()
        .px(px(8.))
        .rounded(px(6.))
        .when(active, |this| {
            this.bg(item_background.opacity(0.8)).shadow(vec![
                gpui::BoxShadow::new(px(0.), px(0.), cx.theme().sidebar_border)
                    .spread_radius(px(1.))
                    .inset(),
            ])
        })
        .text_color(if active { item_foreground } else { foreground })
        .hover_fills_in_place()
        // 仅底色变化，hover 原地填充；改文字色会让整行重绘（缓存视图）。
        .hover(move |style| style.bg(hover.opacity(0.5)))
        .active(move |style| style.bg(hover))
        .on_click(cx.listener(move |this, _, window, cx| {
            click_activate(this, window, cx);
        }))
        .when(active, |this| {
            this.child(active_indicator(cx.theme().sidebar_primary))
        })
        .child(
            Icon::empty()
                .path(crate::ui::icon_path(icon))
                .size(px(16.))
                .text_color(if active { item_foreground } else { foreground }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(13.))
                .font_weight(if active {
                    gpui::FontWeight::MEDIUM
                } else {
                    gpui::FontWeight::NORMAL
                })
                .child(label),
        );

    if let Some(entry) = menu_entry {
        row.context_menu(crate::ui::gated_context_menu(move |menu, _window, _cx| {
            let this = menu_this.clone();
            menu.item(
                PopupMenuItem::new(i18n::t(i18n::current(), "chrome.sidebar.popout")).on_click(
                    move |_, window, cx| {
                        this.update(cx, |shell, cx| shell.open_popout(entry, window, cx));
                    },
                ),
            )
        }))
        .into_any_element()
    } else {
        row.into_any_element()
    }
}

/// 分类标题行：图标 + 名称 + 右侧展开箭头。
#[allow(clippy::too_many_arguments)]
fn category_header(
    shell: &QraftShell,
    category: Category,
    expanded: bool,
    foreground: Hsla,
    muted: Hsla,
    hover: Hsla,
    window: &Window,
    cx: &Context<QraftShell>,
    nav: &mut NavLog,
) -> impl IntoElement {
    let lang = shell.lang();
    let id = category.id();
    nav.push_list(format!("sidebar-cat-{id}"));
    let focus = shell.row_focus(format!("sidebar-cat-{id}"), cx);
    let press = cx.theme().secondary_active;
    div()
        .id(SharedString::from(format!("category-{id}")))
        .test_support()
        .role(gpui::Role::Button)
        .aria_label(catalog::category_label(category, lang))
        .aria_expanded(expanded)
        .relative()
        .track_focus(&focus)
        .when(focus.is_focused(window), |this| {
            this.child(focus_outline(cx))
        })
        .on_key_down(
            cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                if handle_tab(event, window, cx) {
                    return;
                }
                if this.row_navigates(event, window, cx) {
                    return;
                }
                if is_activate_key(event) {
                    this.toggle_category(id, cx);
                }
            }),
        )
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(ROW_HEIGHT))
        .px(px(8.))
        .rounded(px(6.))
        .text_color(foreground)
        .hover_fills_in_place()
        .hover(move |style| style.bg(hover))
        .active(move |style| style.bg(press))
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_category(id, cx)))
        .child(
            Icon::empty()
                .path(crate::ui::icon_path(category.icon()))
                .size(px(16.))
                .text_color(foreground),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(13.))
                .child(catalog::category_label(category, lang)),
        )
        .child(
            Icon::empty()
                .path(crate::ui::icon_path(if expanded {
                    "chevron-down"
                } else {
                    "chevron-right"
                }))
                .size(px(14.))
                .text_color(muted),
        )
}

/// 工具行：图标 + 名称；右键菜单含弹出/收藏/排序。
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn tool_row(
    shell: &QraftShell,
    entry: &'static Entry,
    active: bool,
    foreground: Hsla,
    hover: Hsla,
    item_background: Hsla,
    item_foreground: Hsla,
    nested: bool,
    window: &Window,
    cx: &Context<QraftShell>,
    nav: &mut NavLog,
) -> impl IntoElement {
    let id = entry.id;
    let lang = shell.lang();
    let press = cx.theme().secondary_active;
    let is_favorite = shell.is_favorite(id);
    let in_favorites = shell.favorites().iter().any(|item| item == id);
    let favorite_index = shell.favorites().iter().position(|item| item == id);
    let favorite_count = shell.favorites().len();
    let menu_this = cx.entity();
    let name = catalog::name(entry, lang);
    nav.push_list(format!("sidebar-tool-{id}"));
    let focus = shell.row_focus(format!("sidebar-tool-{id}"), cx);

    let row = div()
        .id(SharedString::from(format!("tool-{id}")))
        .test_support()
        .role(gpui::Role::Button)
        .aria_label(name)
        .aria_selected(active)
        .track_focus(&focus)
        .when(focus.is_focused(window), |this| {
            this.child(focus_outline(cx))
        })
        .on_key_down(
            cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                if handle_tab(event, window, cx) {
                    return;
                }
                if this.row_navigates(event, window, cx) {
                    return;
                }
                if is_activate_key(event) {
                    this.open_entry(id, window, cx);
                }
            }),
        )
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(ROW_HEIGHT))
        .relative()
        .pl(px(if nested { 28. } else { 10. }))
        .pr(px(8.))
        .rounded(px(6.))
        .when(active, |this| this.bg(item_background))
        .when(active, |this| {
            this.child(active_indicator(cx.theme().sidebar_primary))
        })
        .text_color(if active { item_foreground } else { foreground })
        .hover_fills_in_place()
        .hover(move |style| style.bg(hover))
        .active(move |style| style.bg(press))
        .on_click(cx.listener(move |this, _, window, cx| this.open_entry(id, window, cx)))
        .child(
            Icon::empty()
                .path(crate::ui::icon_path(entry.icon))
                .size(px(16.))
                .text_color(if active { item_foreground } else { foreground }),
        )
        .child(
            div()
                .id(SharedString::from(format!("sidebar-tool-name-{id}")))
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(13.))
                .child(name)
                .tooltip(move |window, cx| crate::ui::tooltip(name).build(window, cx)),
        );

    // 设置 / 扩展是页面而不是工具：与 Tauri 一致不提供弹窗/收藏菜单。
    if entry.special.is_some() {
        return row.into_any_element();
    }
    row.context_menu(crate::ui::gated_context_menu(move |menu, _window, _cx| {
        let popout = PopupMenuItem::new(i18n::t(lang, "chrome.sidebar.popout"))
            .icon(
                Icon::empty()
                    .path(crate::ui::icon_path("maximize-2"))
                    .size(px(14.)),
            )
            .on_click({
                let this = menu_this.clone();
                move |_, window, cx| {
                    if let Some(entry) = catalog::find(id) {
                        this.update(cx, |shell, cx| shell.open_popout(entry, window, cx));
                    }
                }
            });
        let favorite_label = if is_favorite {
            i18n::t(lang, "chrome.sidebar.unfavorite")
        } else {
            i18n::t(lang, "chrome.sidebar.favorite")
        };
        let favorite_icon = if is_favorite { "star-off" } else { "star" };
        let mut menu = menu.item(popout).separator().item(
            PopupMenuItem::new(favorite_label)
                .icon(
                    Icon::empty()
                        .path(crate::ui::icon_path(favorite_icon))
                        .size(px(14.)),
                )
                .on_click({
                    let this = menu_this.clone();
                    move |_, _, cx| {
                        this.update(cx, |shell, cx| shell.toggle_favorite(id, cx));
                    }
                }),
        );

        if in_favorites {
            menu = menu
                .item(
                    PopupMenuItem::new(i18n::t(lang, "chrome.sidebar.move_up"))
                        .icon(
                            Icon::empty()
                                .path(crate::ui::icon_path("arrow-up"))
                                .size(px(14.)),
                        )
                        .disabled(favorite_index.is_none_or(|index| index == 0))
                        .on_click({
                            let this = menu_this.clone();
                            move |_, _, cx| {
                                this.update(cx, |shell, cx| shell.move_favorite(id, -1, cx));
                            }
                        }),
                )
                .item(
                    PopupMenuItem::new(i18n::t(lang, "chrome.sidebar.move_down"))
                        .icon(
                            Icon::empty()
                                .path(crate::ui::icon_path("arrow-down"))
                                .size(px(14.)),
                        )
                        .disabled(favorite_index.is_none_or(|index| index + 1 >= favorite_count))
                        .on_click({
                            let this = menu_this.clone();
                            move |_, _, cx| {
                                this.update(cx, |shell, cx| shell.move_favorite(id, 1, cx));
                            }
                        }),
                );
        }
        menu
    }))
    .into_any_element()
}

/// 折叠栏图标按钮。
#[allow(clippy::too_many_arguments)]
fn rail_icon(
    shell: &QraftShell,
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    active: bool,
    muted: Hsla,
    hover: Hsla,
    item_background: Hsla,
    item_foreground: Hsla,
    window: &Window,
    cx: &Context<QraftShell>,
    on_click: impl Fn(&mut QraftShell, &mut Window, &mut Context<QraftShell>) + 'static,
    nav: &mut NavLog,
) -> impl IntoElement {
    nav.push_chrome(format!("sidebar-{id}"));
    let focus = shell.row_focus(format!("sidebar-{id}"), cx);
    let activate = std::rc::Rc::new(on_click);
    let click_activate = activate.clone();
    let primary = cx.theme().sidebar_primary;
    let ring = cx.theme().sidebar_border;
    div()
        .id(id)
        .track_focus(&focus)
        .role(gpui::Role::Button)
        .aria_label(label)
        .aria_selected(active)
        .tooltip(move |window, cx| crate::ui::tooltip(label).build(window, cx))
        .when(focus.is_focused(window), |this| {
            this.child(focus_outline(cx))
        })
        .on_key_down(
            cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                if handle_tab(event, window, cx) {
                    return;
                }
                if this.row_navigates(event, window, cx) {
                    return;
                }
                if is_activate_key(event) {
                    activate(this, window, cx);
                }
            }),
        )
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .size(px(36.))
        .rounded(px(6.))
        .when(active, |this| {
            this.bg(item_background.opacity(0.8)).shadow(vec![
                gpui::BoxShadow::new(px(0.), px(0.), ring)
                    .spread_radius(px(1.))
                    .inset(),
            ])
        })
        .hover_fills_in_place()
        .hover(move |style| style.bg(hover.opacity(0.5)))
        .active(move |style| style.bg(hover))
        .on_click(cx.listener(move |this, _, window, cx| {
            click_activate(this, window, cx);
        }))
        .when(active, |this| {
            this.child(
                div()
                    .absolute()
                    .top(px(0.))
                    .left(px(6.))
                    .right(px(6.))
                    .h(px(2.))
                    .rounded(px(1.))
                    .bg(gpui::linear_gradient(
                        90.,
                        gpui::linear_color_stop(primary, 0.),
                        gpui::linear_color_stop(primary.opacity(0.3), 1.),
                    )),
            )
        })
        .child(
            Icon::empty()
                .path(crate::ui::icon_path(icon))
                .size(px(16.))
                .text_color(if active { item_foreground } else { muted }),
        )
}

/// 底部入口行。
#[allow(clippy::too_many_arguments)]
fn footer_row(
    shell: &QraftShell,
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    active: bool,
    foreground: Hsla,
    hover: Hsla,
    item_background: Hsla,
    item_foreground: Hsla,
    window: &Window,
    cx: &Context<QraftShell>,
    on_click: impl Fn(&mut QraftShell, &mut Window, &mut Context<QraftShell>) + 'static,
    nav: &mut NavLog,
) -> impl IntoElement {
    nav.push_chrome(format!("sidebar-footer-{id}"));
    let focus = shell.row_focus(format!("sidebar-footer-{id}"), cx);
    let activate = std::rc::Rc::new(on_click);
    let click_activate = activate.clone();
    let press = cx.theme().secondary_active;
    div()
        .id(id)
        .test_support()
        .role(gpui::Role::Button)
        .aria_label(label)
        .aria_selected(active)
        .track_focus(&focus)
        .when(focus.is_focused(window), |this| {
            this.child(focus_outline(cx))
        })
        .on_key_down(
            cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                if handle_tab(event, window, cx) {
                    return;
                }
                if this.row_navigates(event, window, cx) {
                    return;
                }
                if is_activate_key(event) {
                    activate(this, window, cx);
                }
            }),
        )
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(ROW_HEIGHT))
        .relative()
        .px(px(8.))
        .rounded(px(6.))
        .when(active, |this| this.bg(item_background))
        .text_color(if active { item_foreground } else { foreground })
        .hover_fills_in_place()
        .hover(move |style| style.bg(hover))
        .active(move |style| style.bg(press))
        .on_click(cx.listener(move |this, _, window, cx| {
            click_activate(this, window, cx);
        }))
        .when(active, |this| {
            this.child(active_indicator(cx.theme().primary))
        })
        .child(
            Icon::empty()
                .path(crate::ui::icon_path(icon))
                .size(px(16.))
                .text_color(if active { item_foreground } else { foreground }),
        )
        .child(div().flex_1().min_w_0().text_size(px(13.)).child(label))
}

/// 行键盘激活：Enter / Space（Tauri button 语义）。
fn is_activate_key(event: &gpui::KeyDownEvent) -> bool {
    matches!(event.keystroke.key.as_str(), "enter" | "space")
}

/// 行内 Tab / Shift+Tab：在可聚焦行之间移动（Tauri button 的浏览器语义）。
fn handle_tab(
    event: &gpui::KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<QraftShell>,
) -> bool {
    if event.keystroke.key != "tab" {
        return false;
    }
    if event.keystroke.modifiers.shift {
        window.focus_prev(cx);
    } else {
        window.focus_next(cx);
    }
    true
}

/// 行焦点环：相对行外扩 2px 的描边子元素，不改变布局、不会填充透明行。
fn focus_outline(cx: &Context<QraftShell>) -> impl IntoElement {
    div()
        .absolute()
        .top(px(-2.))
        .left(px(-2.))
        .right(px(-2.))
        .bottom(px(-2.))
        .rounded(px(8.))
        .border_2()
        .border_color(cx.theme().primary.opacity(0.6))
}

/// 激活项左侧 3×20 指示条，颜色由 `sidebar-primary` 向下渐隐到 30%
/// （Tauri `h-5 w-[3px]` + `linear-gradient(180deg, primary, 30% transparent)`）。
fn active_indicator(color: Hsla) -> impl IntoElement {
    div()
        .absolute()
        .left(px(0.))
        .top(px(6.))
        .h(px(20.))
        .w(px(3.))
        .rounded(px(2.))
        .bg(gpui::linear_gradient(
            180.,
            gpui::linear_color_stop(color, 0.),
            gpui::linear_color_stop(color.opacity(0.3), 1.),
        ))
}
