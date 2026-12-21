//! 侧栏：52px 头部（折叠 + 实时搜索）、所有工具 / 文本编辑器 / 收藏 / 分类，
//! 折叠态为 36px 图标轨，底部「管理扩展 / 设置 / 关于」。
//!
//! 结构与 GPUI 版对齐：搜索非空时用模糊匹配结果替换整棵树；分类展开状态持久化
//! 在 `prefs.json`；折叠态点分类图标会展开侧栏并展开该分类。

use rune::{El, Key, ScrollSpec, col, row};
use rune_kit::{Kit, ScrollBar as _, TextInput};

use crate::app::{Overlay, Page, QraftApp};
use crate::catalog::{self, Category, icons};
use crate::i18n::bi;
use crate::theme::Theme;
use crate::ui::search::fuzzy_score;
use crate::ui::{self, ROW_HEIGHT, glyph};

pub fn render(app: &QraftApp, theme: &Theme, kit: &Kit, width: f32) -> El {
    if app.prefs.sidebar_collapsed {
        return rail(app, theme, kit, width);
    }
    let lang = app.lang;
    let query = app.sidebar_query.text.trim().to_string();

    let mut list = col().w_full().gap(2.0).px(8.0).pb(8.0);
    if query.is_empty() {
        let all_active = app.page == Page::Welcome;
        list = list.child(
            nav_row(
                "nav-all",
                &icons::House,
                bi(lang, "所有工具", "All tools"),
                all_active,
                false,
                theme,
            )
            .on_press(|app: &mut QraftApp| app.open_page(Page::Welcome)),
        );

        let editor_active = app.page == Page::Tool && app.current_tool == Some("text_editor");
        list = list.child(
            nav_row(
                "nav-text-editor",
                &icons::FileCode,
                bi(lang, "文本编辑器", "Text editor"),
                editor_active,
                false,
                theme,
            )
            .on_press(|app: &mut QraftApp| app.open_tool("text_editor")),
        );

        if !app.prefs.favorites.is_empty() {
            list = list.child(section_label(bi(lang, "收藏", "Favorites"), theme));
        }
        for tool_id in &app.prefs.favorites {
            let Some(entry) = catalog::by_id(tool_id) else {
                continue;
            };
            let active = app.page == Page::Tool && app.current_tool == Some(entry.id);
            list = list.child(with_tool_menu(
                nav_row(
                    entry.id,
                    catalog::icon(entry),
                    catalog::name(entry, lang),
                    active,
                    false,
                    theme,
                )
                .on_press(move |app: &mut QraftApp| app.open_tool(entry.id)),
                entry.id,
            ));
        }

        list = list.child(section_label(bi(lang, "分类", "Categories"), theme));
        let active_category = app
            .page
            .eq(&Page::Tool)
            .then(|| app.current_tool.and_then(catalog::by_id))
            .flatten()
            .map(|entry| entry.category);
        for category in Category::ALL {
            let id = category.id();
            let expanded = app.prefs.is_category_expanded(id);
            let active = active_category == Some(*category);
            list = list.child(category_row(app, theme, *category, expanded, active));
            if expanded {
                for entry in
                    catalog::by_category(*category).filter(|entry| entry.id != "text_editor")
                {
                    let active = app.page == Page::Tool && app.current_tool == Some(entry.id);
                    list = list.child(with_tool_menu(
                        nav_row(
                            entry.id,
                            catalog::icon(entry),
                            catalog::name(entry, lang),
                            active,
                            true,
                            theme,
                        )
                        .on_press(move |app: &mut QraftApp| app.open_tool(entry.id)),
                        entry.id,
                    ));
                }
            }
        }
    } else {
        let hits = sidebar_hits(app);

        if hits.is_empty() {
            list = list.child(
                col()
                    .w_full()
                    .items_center()
                    .gap(6.0)
                    .px(8.0)
                    .py(20.0)
                    .child(glyph(&icons::Search, 18.0, theme.ink_3))
                    .child(
                        rune::text(format!(
                            "{} “{query}”",
                            bi(lang, "没有匹配的工具", "No tools match")
                        ))
                        .font(ui::small_medium())
                        .color(theme.muted_foreground)
                        .wrap(),
                    )
                    .child(
                        rune::text(bi(lang, "试试工具名或关键词", "Try a tool name or keyword"))
                            .font(ui::small())
                            .color(theme.ink_3)
                            .wrap(),
                    ),
            );
        } else {
            for (_, entry) in hits {
                let active = app.page == Page::Tool && app.current_tool == Some(entry.id);
                list = list.child(with_tool_menu(
                    nav_row(
                        entry.id,
                        catalog::icon(entry),
                        catalog::name(entry, lang),
                        active,
                        false,
                        theme,
                    )
                    .on_press(move |app: &mut QraftApp| app.open_tool(entry.id)),
                    entry.id,
                ));
            }
        }
    }

    let mut footer = col().w_full().gap(2.0).px(6.0).py(6.0);
    footer = footer
        .child(rune::el().h(1.0).w_full().fill(theme.border).mb(4.0))
        .child(
            footer_row(
                app,
                theme,
                "nav-extensions",
                &icons::Puzzle,
                bi(lang, "管理扩展", "Extensions"),
            )
            .on_press(|app: &mut QraftApp| app.open_page(Page::Extensions)),
        )
        .child(
            footer_row(
                app,
                theme,
                "nav-settings",
                &icons::Settings,
                bi(lang, "设置", "Settings"),
            )
            .on_press(|app: &mut QraftApp| app.open_overlay(Overlay::Settings)),
        )
        .child(
            footer_row(
                app,
                theme,
                "nav-about",
                &icons::Info,
                bi(lang, "关于", "About"),
            )
            .on_press(|app: &mut QraftApp| app.open_overlay(Overlay::About)),
        );

    col()
        .key("sidebar")
        .role("navigation")
        .label(bi(lang, "侧栏导航", "Sidebar navigation").to_string())
        .w(width)
        .h_full()
        .min_h(0.0)
        .fill(theme.surface(theme.sidebar))
        .border_sides([0.0, 1.0, 0.0, 0.0], theme.border)
        .child(header(app, theme, kit))
        .child(
            col()
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(16.0)
                .child(list)
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        )
        .child(footer)
}

/// 52px 头部：32×32 折叠按钮 + 实时搜索框（对齐 GPUI `sidebar.rs` 94-167）。
fn header(app: &QraftApp, theme: &Theme, kit: &Kit) -> El {
    let lang = app.lang;
    let toggle = rune::el()
        .key("sidebar-toggle")
        .role("button")
        .label(bi(lang, "切换侧栏", "Toggle sidebar"))
        .help(bi(lang, "切换侧栏", "Toggle sidebar").to_string())
        .focusable(true)
        .press_on_return()
        .size(32.0, 32.0)
        .radius(6.0)
        .center()
        .hover(ui::hover_fill(theme))
        .press(ui::press_fill(theme))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .on_press(|app: &mut QraftApp| app.toggle_sidebar())
        .child(glyph(&icons::Menu, 16.0, theme.muted_foreground));

    let search = TextInput::new(&app.sidebar_query)
        .width(None)
        .height(30.0)
        .label(bi(lang, "搜索工具", "Search tools").to_string())
        .text_style(ui::body())
        .placeholder(bi(lang, "搜索工具…", "Search tools…").to_string())
        .leading_icon(&icons::Search)
        .leading_icon_size(14.0);
    // 空查询不显示清除按钮，避免标题区多出一个无意义的 ×。
    let search = if app.sidebar_query.text.is_empty() {
        search
    } else {
        search.clear_button()
    };
    let search = search
        .on_edit(|app: &mut QraftApp| &mut app.sidebar_query)
        .on_key(|app: &mut QraftApp, event, tx| match &event.key {
            Key::Escape if !app.sidebar_query.text.is_empty() => {
                app.sidebar_query = rune::TextEdit::new("");
                true
            }
            Key::Down => {
                let Some(target) = search_down_target(app) else {
                    return false;
                };
                tx.focus(target, true);
                true
            }
            _ => false,
        })
        .build(kit);

    row()
        .key("sidebar-header")
        .w_full()
        .h(52.0)
        .shrink()
        .items_center()
        .gap(8.0)
        .px(12.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
        .child(toggle)
        .child(search.grow(1.0))
}

/// 侧栏搜索的模糊命中（渲染与键盘 ↓ 共用，排序与 `render` 完全一致）。
fn sidebar_hits(app: &QraftApp) -> Vec<(i32, &'static catalog::Entry)> {
    let lang = app.lang;
    let query = app.sidebar_query.text.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<(i32, &'static catalog::Entry)> = catalog::tools()
        .filter(|entry| catalog::is_available(entry.id))
        .filter_map(|entry| {
            let name = catalog::name(entry, lang);
            let mut best = fuzzy_score(query, name);
            for keyword in entry.keywords {
                if let Some(score) = fuzzy_score(query, keyword) {
                    best = Some(best.map_or(score, |current: i32| current.max(score)));
                }
            }
            if best.is_none() {
                best = fuzzy_score(query, catalog::description(entry, lang));
            }
            best.map(|score| (score, entry))
        })
        .collect();
    hits.sort_by_key(|hit| std::cmp::Reverse(hit.0));
    hits
}

/// 搜索框按 ↓ 的落点：空查询到「所有工具」，否则首个模糊命中工具行。
fn search_down_target(app: &QraftApp) -> Option<String> {
    if app.sidebar_query.text.trim().is_empty() {
        return Some("nav-all".to_string());
    }
    sidebar_hits(app)
        .first()
        .map(|(_, entry)| entry.id.to_string())
}

/// 折叠态 36px 图标轨：顶部展开按钮、首页 / 编辑器 / 分类，底部设置与关于。
fn rail(app: &QraftApp, theme: &Theme, kit: &Kit, width: f32) -> El {
    let lang = app.lang;
    let expand = rune::el()
        .key("sidebar-expand")
        .role("button")
        .label(bi(lang, "展开侧栏", "Expand sidebar"))
        .help(bi(lang, "展开侧栏", "Expand sidebar").to_string())
        .focusable(true)
        .press_on_return()
        .size(32.0, 32.0)
        .radius(6.0)
        .center()
        .hover(ui::hover_fill(theme))
        .press(ui::press_fill(theme))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .on_press(|app: &mut QraftApp| app.toggle_sidebar())
        .child(glyph(&icons::Menu, 16.0, theme.muted_foreground));

    let mut list = col().w_full().items_center().gap(2.0).py(4.0).px(6.0);
    list = list
        .child(rail_icon(
            "rail-home",
            &icons::House,
            bi(lang, "所有工具", "All tools"),
            app.page == Page::Welcome,
            theme,
            |app: &mut QraftApp| app.open_page(Page::Welcome),
        ))
        .child(rail_icon(
            "rail-editor",
            &icons::FileCode,
            bi(lang, "文本编辑器", "Text editor"),
            app.page == Page::Tool && app.current_tool == Some("text_editor"),
            theme,
            |app: &mut QraftApp| app.open_tool("text_editor"),
        ))
        .child(rune::el().my(4.0).h(1.0).w(24.0).fill(theme.sidebar_border));

    let active_category = app
        .page
        .eq(&Page::Tool)
        .then(|| app.current_tool.and_then(catalog::by_id))
        .flatten()
        .map(|entry| entry.category);
    for category in Category::ALL {
        let id = category.id();
        let label = catalog::category_label(*category, lang);
        list = list.child(rail_icon(
            format!("rail-{id}"),
            catalog::category_icon(*category),
            label,
            active_category == Some(*category),
            theme,
            move |app: &mut QraftApp| {
                app.prefs.sidebar_collapsed = false;
                app.prefs.save();
                if !app.prefs.is_category_expanded(id) {
                    app.toggle_category(id);
                }
                app.sidebar_width = ui::SIDEBAR_WIDTH;
            },
        ));
    }

    let footer = col()
        .w_full()
        .items_center()
        .gap(2.0)
        .py(6.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.sidebar_border)
        .child(rail_icon(
            "rail-settings",
            &icons::Settings,
            bi(lang, "设置", "Settings"),
            app.overlay == Some(Overlay::Settings),
            theme,
            |app: &mut QraftApp| app.open_overlay(Overlay::Settings),
        ))
        .child(rail_icon(
            "rail-about",
            &icons::Info,
            bi(lang, "关于", "About"),
            app.overlay == Some(Overlay::About),
            theme,
            |app: &mut QraftApp| app.open_overlay(Overlay::About),
        ));

    col()
        .key("sidebar")
        .role("navigation")
        .label(bi(lang, "侧栏导航", "Sidebar navigation").to_string())
        .w(width)
        .h_full()
        .min_h(0.0)
        .fill(theme.surface(theme.sidebar))
        .border_sides([0.0, 1.0, 0.0, 0.0], theme.border)
        .child(
            col()
                .w_full()
                .h(52.0)
                .shrink()
                .center()
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
                .child(expand),
        )
        .child(
            col()
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .scroll(ScrollSpec::default())
                .child(list)
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        )
        .child(footer)
}

/// 侧栏分组微标签：收藏 / 分类，弱化显示并留出上间距；右侧接发丝线收束视觉分组。
fn section_label(label: &str, theme: &Theme) -> El {
    row()
        .w_full()
        .items_center()
        .gap(8.0)
        .px(10.0)
        .pt(10.0)
        .pb(2.0)
        .child(
            rune::text(label.to_string())
                .font(ui::small())
                .color(theme.ink_3),
        )
        .child(rune::el().grow(1.0).h(1.0).fill(theme.sidebar_border))
}

fn category_row(
    app: &QraftApp,
    theme: &Theme,
    category: Category,
    expanded: bool,
    active: bool,
) -> El {
    let lang = app.lang;
    let id = category.id();
    let chevron = if expanded {
        &icons::ChevronDown
    } else {
        &icons::ChevronRight
    };
    row()
        .key(format!("cat-{id}"))
        .role("button")
        .label(catalog::category_label(category, lang))
        .expanded(expanded)
        .focusable(true)
        .press_on_return()
        .w_full()
        .h(ROW_HEIGHT)
        .items_center()
        .gap(8.0)
        .pl(10.0)
        .pr(8.0)
        .radius(6.0)
        .cursor(rune::Cursor::Pointer)
        .hover(ui::hover_fill(theme))
        .press(ui::press_fill(theme))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .on_press(move |app: &mut QraftApp| app.toggle_category(id))
        .child(glyph(
            catalog::category_icon(category),
            16.0,
            if active {
                theme.foreground
            } else {
                theme.sidebar_foreground
            },
        ))
        .child(
            rune::text(catalog::category_label(category, lang).to_string())
                .font(if active {
                    ui::body_medium()
                } else {
                    ui::body()
                })
                .color(theme.sidebar_foreground)
                .grow(1.0),
        )
        .child(
            rune::text(
                catalog::by_category(category)
                    .filter(|entry| entry.id != "text_editor")
                    .count()
                    .to_string(),
            )
            .font(ui::code())
            .color(theme.ink_3),
        )
        .child(glyph(chevron, 14.0, theme.muted_foreground))
}

fn nav_row(
    key: impl Into<String>,
    icon: &'static rune::Icon,
    label: &str,
    active: bool,
    nested: bool,
    theme: &Theme,
) -> El {
    let key: String = key.into();
    let mut content = row()
        .w_full()
        .h(ROW_HEIGHT)
        .items_center()
        .gap(8.0)
        .pl(if nested { 28.0 } else { 10.0 })
        .pr(8.0)
        .radius(6.0)
        .cursor(rune::Cursor::Pointer)
        .hover(ui::hover_fill(theme))
        .press(ui::press_fill(theme));
    if active {
        content = content
            .fill(theme.sidebar_accent)
            .border_sides([0.0, 0.0, 0.0, 2.0], theme.primary);
    }
    let row = content
        .child(glyph(
            icon,
            16.0,
            if active {
                theme.sidebar_accent_foreground
            } else {
                theme.sidebar_foreground
            },
        ))
        .child(
            rune::text(label.to_string())
                .font(if active {
                    ui::body_medium()
                } else {
                    ui::body()
                })
                .color(if active {
                    theme.sidebar_accent_foreground
                } else {
                    theme.sidebar_foreground
                })
                .truncate(),
        );
    let row = row
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(true)
        .press_on_return();
    if active {
        row.current(rune::Current::Page)
    } else {
        row
    }
}

fn footer_row(
    app: &QraftApp,
    theme: &Theme,
    key: &'static str,
    icon: &'static rune::Icon,
    label: &str,
) -> El {
    let active = match key {
        "nav-extensions" => app.page == Page::Extensions,
        "nav-settings" => app.overlay == Some(Overlay::Settings),
        _ => app.overlay == Some(Overlay::About),
    };
    let mut row = row()
        .w_full()
        .h(ROW_HEIGHT)
        .items_center()
        .gap(8.0)
        .pl(10.0)
        .pr(8.0)
        .radius(6.0)
        .cursor(rune::Cursor::Pointer)
        .hover(ui::hover_fill(theme))
        .press(ui::press_fill(theme));
    if active {
        row = row
            .fill(theme.sidebar_accent)
            .border_sides([0.0, 0.0, 0.0, 2.0], theme.primary);
    }
    let row = row
        .child(glyph(
            icon,
            16.0,
            if active {
                theme.sidebar_accent_foreground
            } else {
                theme.sidebar_foreground
            },
        ))
        .child(
            rune::text(label.to_string())
                .font(if active {
                    ui::body_medium()
                } else {
                    ui::body()
                })
                .color(if active {
                    theme.sidebar_accent_foreground
                } else {
                    theme.sidebar_foreground
                }),
        );
    let row = row
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(true)
        .press_on_return();
    if active {
        row.current(rune::Current::Page)
    } else {
        row
    }
}

/// 给工具行挂右键菜单入口（收藏 / 上移 / 下移，由 `app.rs` 挂载菜单）。
fn with_tool_menu(row: El, tool_id: &'static str) -> El {
    row.on_secondary_press(move |app: &mut QraftApp, press, _tx| {
        app.sidebar_menu = Some((tool_id, press));
    })
}

fn rail_icon(
    key: impl Into<String>,
    icon: &'static rune::Icon,
    label: &str,
    active: bool,
    theme: &Theme,
    action: impl Fn(&mut QraftApp) + 'static,
) -> El {
    let key: String = key.into();
    let mut button = rune::el()
        .key(key)
        .role("button")
        .label(label.to_string())
        .help(label.to_string())
        .focusable(true)
        .press_on_return()
        .size(36.0, 36.0)
        .radius(6.0)
        .center()
        .hover(ui::hover_fill(theme))
        .press(ui::press_fill(theme))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .on_press(action)
        .child(glyph(
            icon,
            16.0,
            if active {
                theme.sidebar_accent_foreground
            } else {
                theme.sidebar_foreground
            },
        ));
    if active {
        button = button
            .fill(theme.sidebar_accent)
            .current(rune::Current::Page);
    }
    button
}
