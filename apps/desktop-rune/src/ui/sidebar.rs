//! 侧栏：所有工具 / 文本编辑器 / 分类与工具 / 收藏 / 底部导航。
//!
//! 224px 展开、56px 折叠；行高 32；分类展开状态持久化在 `prefs.json`。
//! 折叠态只显示图标，点击分类会展开侧栏并切换该分类。

use rune::{El, ScrollSpec, col, row};

use crate::app::{Page, QraftApp};
use crate::catalog::{self, Category, icons};
use crate::i18n::bi;
use crate::theme::Theme;
use crate::ui::{self, ROW_HEIGHT, glyph};
use rune_kit::{Kit, ScrollBar as _};

pub fn render(app: &QraftApp, theme: &Theme, kit: &Kit, width: f32) -> El {
    let collapsed = app.prefs.sidebar_collapsed;
    let lang = app.lang;

    let all_active = app.page == Page::Welcome;
    let all_tools = nav_row(
        "nav-all",
        &icons::LayoutGrid,
        bi(lang, "所有工具", "All tools"),
        all_active,
        false,
        collapsed,
        theme,
    )
    .on_press(|app: &mut QraftApp| app.open_page(Page::Welcome));

    let text_editor_active = app.page == Page::Tool && app.current_tool == Some("text_editor");
    let text_editor = nav_row(
        "nav-text-editor",
        &icons::FileCode,
        bi(lang, "文本编辑器", "Text editor"),
        text_editor_active,
        false,
        collapsed,
        theme,
    )
    .on_press(|app: &mut QraftApp| app.open_tool("text_editor"));

    let mut list = col().w_full().gap(1.0).px(8.0);
    list = list.child(all_tools).child(text_editor);

    if !collapsed {
        list = list.child(rune::el().h(6.0));
    }

    // 收藏（有内容才显示）。
    if !collapsed && !app.prefs.favorites.is_empty() {
        list = list.child(
            row()
                .h(24.0)
                .items_center()
                .gap(6.0)
                .px(8.0)
                .child(glyph(&icons::Star, 12.0, theme.primary))
                .child(ui::section_label(bi(lang, "收藏", "Favorites"), theme)),
        );
        for tool_id in &app.prefs.favorites {
            let Some(entry) = catalog::by_id(tool_id) else {
                continue;
            };
            let active = app.page == Page::Tool && app.current_tool == Some(entry.id);
            let row = nav_row(
                entry.id,
                catalog::icon(entry),
                catalog::name(entry, lang),
                active,
                true,
                collapsed,
                theme,
            )
            .on_press(move |app: &mut QraftApp| app.open_tool(entry.id));
            list = list.child(row);
        }
        list = list.child(rune::el().h(6.0));
    }

    for category in Category::ALL {
        let id = category.id();
        let expanded = app.prefs.is_category_expanded(id);
        let count = catalog::by_category(*category).count();
        let chevron = if expanded {
            &icons::ChevronDown
        } else {
            &icons::ChevronRight
        };
        let mut header = row()
            .key(format!("cat-{id}"))
            .role("button")
            .label(catalog::category_label(*category, lang))
            .focusable(true)
            .w_full()
            .h(ROW_HEIGHT)
            .items_center()
            .gap(8.0)
            .px(8.0)
            .cursor(rune::Cursor::Pointer)
            .child(glyph(
                catalog::category_icon(*category),
                16.0,
                theme.muted_foreground,
            ))
            .child(
                rune::text(catalog::category_label(*category, lang).to_string())
                    .font(ui::BODY_MEDIUM)
                    .color(theme.foreground)
                    .grow(1.0),
            );
        if !collapsed {
            header = header
                .child(
                    rune::text(count.to_string())
                        .font(ui::SMALL)
                        .color(theme.muted_foreground),
                )
                .child(glyph(chevron, 14.0, theme.muted_foreground));
        }
        header = ui::interactive_row(header, theme, 6.0).on_press(move |app: &mut QraftApp| {
            if app.prefs.sidebar_collapsed {
                app.prefs.sidebar_collapsed = false;
                app.prefs.save();
            }
            app.toggle_category(id);
        });
        list = list.child(header);

        if !collapsed && expanded {
            for entry in catalog::by_category(*category) {
                let active = app.page == Page::Tool && app.current_tool == Some(entry.id);
                let item = nav_row(
                    entry.id,
                    catalog::icon(entry),
                    catalog::name(entry, lang),
                    active,
                    true,
                    collapsed,
                    theme,
                )
                .on_press(move |app: &mut QraftApp| app.open_tool(entry.id));
                list = list.child(item);
            }
        }
    }

    let mut bottom = col().w_full().gap(1.0).px(8.0).pb(8.0);
    bottom = bottom.child(rune::el().h(1.0).w_full().fill(theme.border));
    for (key, icon, zh, en, page) in [
        (
            "nav-extensions",
            &icons::Puzzle,
            "管理扩展",
            "Extensions",
            Page::Extensions,
        ),
        (
            "nav-settings",
            &icons::Settings,
            "设置",
            "Settings",
            Page::Welcome,
        ),
        ("nav-about", &icons::Info, "关于", "About", Page::Welcome),
    ] {
        let active = key == "nav-extensions" && app.page == Page::Extensions;
        let row = nav_row(key, icon, bi(lang, zh, en), active, false, collapsed, theme);
        let row = match key {
            "nav-settings" => {
                row.on_press(|app: &mut QraftApp| app.open_overlay(crate::app::Overlay::Settings))
            }
            "nav-about" => {
                row.on_press(|app: &mut QraftApp| app.open_overlay(crate::app::Overlay::About))
            }
            _ => row.on_press(move |app: &mut QraftApp| app.open_page(page)),
        };
        bottom = bottom.child(row);
    }

    col()
        .key("sidebar")
        .w(width)
        .h_full()
        .min_h(0.0)
        .fill(theme.surface(theme.sidebar))
        .border_sides([0.0, 1.0, 0.0, 0.0], theme.border)
        .child(
            col()
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .scroll(ScrollSpec::default())
                .child(list)
                .scroll_bar(kit),
        )
        .child(bottom)
}

fn nav_row(
    key: impl Into<String>,
    icon: &'static rune::Icon,
    label: &str,
    active: bool,
    indent: bool,
    collapsed: bool,
    theme: &Theme,
) -> El {
    let foreground = if active {
        theme.primary
    } else {
        theme.foreground
    };
    let icon_color = if active {
        theme.primary
    } else {
        theme.muted_foreground
    };
    let mut content = row()
        .w_full()
        .h(ROW_HEIGHT)
        .items_center()
        .gap(8.0)
        .px(8.0)
        .radius(6.0)
        .cursor(rune::Cursor::Pointer);
    if active {
        content = content.fill(ui::active_fill(theme));
    }
    if indent && !collapsed {
        content = content.pl(24.0);
    }
    if collapsed {
        content = content.justify_center().px(0.0);
    }
    let row = content.child(glyph(icon, 16.0, icon_color));
    let row = if collapsed {
        row
    } else {
        row.child(
            rune::text(label.to_string())
                .font(ui::BODY)
                .color(foreground)
                .truncate(),
        )
    };
    ui::interactive_row(row, theme, 6.0)
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
}
