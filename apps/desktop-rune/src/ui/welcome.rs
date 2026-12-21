//! 欢迎页：紧凑品牌栏 + 页标题/统计元信息 + 分组工具列表。

use rune::{El, ScrollSpec, TextStyle, col, row};

use crate::app::{Overlay, QraftApp};
use crate::catalog::{self, Category, icons};
use crate::i18n::{Lang, bi};
use crate::theme::Theme;
use crate::ui::{self, glyph};
use rune_kit::{Kit, ScrollBar as _};

/// 欢迎页快捷动作：带键帽提示的轻量胶囊按钮。
fn quick_action(
    key: &'static str,
    icon: &'static rune::Icon,
    label: &str,
    shortcut: &str,
    theme: &Theme,
    action: impl Fn(&mut QraftApp) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(format!("{label} ({shortcut})"))
        .help(shortcut.to_string())
        .focusable(true)
        .press_on_return()
        .h(28.0)
        .items_center()
        .gap(8.0)
        .px(10.0)
        .radius(7.0)
        .fill(theme.card)
        .border(1.0, theme.border)
        .cursor(rune::Cursor::Pointer)
        .hover(ui::hover_fill(theme))
        .press(ui::press_fill(theme))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .on_press(action)
        .child(glyph(icon, 13.0, theme.muted_foreground))
        .child(
            rune::text(label.to_string())
                .font(ui::small_medium())
                .color(theme.foreground),
        )
        .child(ui::keycap(shortcut, theme))
}

/// 列表行副标题：14pt ink-2，单行截断（规范 5.3）。
fn subtitle_style() -> TextStyle {
    ui::subtitle()
}

pub fn render(app: &QraftApp, theme: &Theme, kit: &Kit, width: f32) -> El {
    let lang = app.lang;
    let columns = welcome_columns(width, app.sidebar_width);

    let hero = col()
        .w_full()
        .gap(6.0)
        .pb(20.0)
        .child(
            row()
                .items_center()
                .gap(10.0)
                .child(
                    rune::el()
                        .size(28.0, 28.0)
                        .radius(7.0)
                        .center()
                        .fill(theme.surface_2)
                        .border(1.0, theme.border)
                        .child(glyph(&icons::CodeXml, 15.0, theme.ink_2)),
                )
                .child(
                    rune::text(if lang.is_zh() {
                        "欢迎使用 Qraft".to_string()
                    } else {
                        "Welcome to Qraft".to_string()
                    })
                    .font(ui::hero())
                    .color(theme.foreground),
                )
                .child(
                    rune::el()
                        .h(20.0)
                        .px(6.0)
                        .center()
                        .radius(5.0)
                        .fill(theme.surface_2)
                        .border(1.0, theme.border)
                        .child(
                            rune::text(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .font(ui::code())
                                .color(theme.ink_3),
                        ),
                ),
        )
        .child(
            rune::text(if lang.is_zh() {
                "本地优先的开发者工具箱 —— 离线可用、零遥测"
            } else {
                "A local-first developer toolbox — offline, zero telemetry"
            })
            .font(ui::body())
            .color(theme.ink_2),
        )
        .child(
            row()
                .items_center()
                .gap(12.0)
                .mt(10.0)
                .child(inline_stat(
                    catalog::TOOL_COUNT,
                    if lang.is_zh() { "工具" } else { "tools" },
                    theme,
                ))
                .child(stat_divider(theme))
                .child(inline_stat(
                    app.prefs.favorites.len(),
                    if lang.is_zh() { "收藏" } else { "favorites" },
                    theme,
                ))
                .child(stat_divider(theme))
                .child(inline_stat(
                    app.prefs.recents.len(),
                    if lang.is_zh() { "最近" } else { "recent" },
                    theme,
                ))
                .child(stat_divider(theme))
                .child(inline_stat(
                    Category::ALL.len(),
                    if lang.is_zh() { "分类" } else { "categories" },
                    theme,
                )),
        )
        .child(
            row()
                .items_center()
                .flex_wrap()
                .gap(8.0)
                .mt(12.0)
                .child(quick_action(
                    "welcome-open-palette",
                    &icons::Command,
                    bi(lang, "命令面板", "Command palette"),
                    "Ctrl+P",
                    theme,
                    |app: &mut QraftApp| app.open_overlay(Overlay::Palette),
                ))
                .child(quick_action(
                    "welcome-open-search",
                    &icons::Search,
                    bi(lang, "全局搜索", "Global search"),
                    "Ctrl+Shift+F",
                    theme,
                    |app: &mut QraftApp| app.open_overlay(Overlay::Search),
                )),
        );

    let mut content = col()
        .w_full()
        .gap(0.0)
        .px(16.0)
        .pt(20.0)
        .pb(16.0)
        .child(hero);

    let recent_entries: Vec<_> = app
        .prefs
        .recents
        .iter()
        .filter_map(|id| catalog::by_id(id))
        .filter(|entry| catalog::is_available(entry.id))
        .take(6)
        .collect();
    if !recent_entries.is_empty() {
        content = content
            .child(group_heading(
                &icons::Clock,
                if lang.is_zh() {
                    "最近使用"
                } else {
                    "Recent"
                },
                recent_entries.len(),
                theme,
            ))
            .child(tool_grid(app, theme, &recent_entries, columns));
    }

    let favorite_entries: Vec<_> = app
        .prefs
        .favorites
        .iter()
        .filter_map(|id| catalog::by_id(id))
        .filter(|entry| catalog::is_available(entry.id))
        .collect();
    if !favorite_entries.is_empty() {
        content = content
            .child(group_heading(
                &icons::Star,
                if lang.is_zh() { "收藏" } else { "Favorites" },
                favorite_entries.len(),
                theme,
            ))
            .child(tool_grid(app, theme, &favorite_entries, columns));
    }

    for category in Category::ALL {
        let entries: Vec<_> = catalog::by_category(*category).collect();
        if entries.is_empty() {
            continue;
        }
        content = content
            .child(group_heading(
                catalog::category_icon(*category),
                catalog::category_label(*category, lang),
                entries.len(),
                theme,
            ))
            .child(tool_grid(app, theme, &entries, columns));
    }

    content = content.child(feedback_bar(lang, theme));

    col()
        .key("welcome-page")
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .w_full()
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(20.0)
        .child(content)
        .scroll_bar_styled(ui::scroll_style(kit, theme))
}

fn stat_divider(theme: &Theme) -> El {
    rune::el().w(1.0).h(12.0).fill(theme.border)
}

fn inline_stat(value: usize, label: &str, theme: &Theme) -> El {
    row()
        .items_center()
        .gap(4.0)
        .child(
            rune::text(value.to_string())
                .font(TextStyle::new(15.0, 500.0).lh(20.0).features("'tnum' 1"))
                .color(theme.foreground),
        )
        .child(
            rune::text(label.to_string())
                .font(ui::label())
                .color(theme.ink_3),
        )
}

/// 欢迎页列数：用动画中的实际侧栏宽度计算，避免折叠动画期间列数突跳。
fn welcome_columns(width: f32, sidebar_width: f32) -> usize {
    let content_width = (width - sidebar_width - 32.0).max(220.0);
    (((content_width + 12.0) / 360.0).floor() as usize).clamp(1, 4)
}

/// 分组标题：状态符号 12 + 组名 13 medium ink-2 + 数量 13 ink-3；上方 22pt 留白。
fn group_heading(icon: &'static rune::Icon, title: &str, count: usize, theme: &Theme) -> El {
    row()
        .items_center()
        .gap(8.0)
        .mt(22.0)
        .mb(8.0)
        .child(glyph(icon, 12.0, theme.ink_3))
        .child(
            rune::text(title.to_string())
                .font(ui::label())
                .color(theme.ink_2),
        )
        .child(
            rune::el()
                .ml(2.0)
                .h(18.0)
                .px(5.0)
                .center()
                .radius(5.0)
                .fill(theme.surface_2)
                .child(
                    rune::text(count.to_string())
                        .font(ui::small_medium())
                        .color(theme.ink_3),
                ),
        )
}

/// 工具列表：多列等宽行布局（桌面宽屏按可用宽度自适应列数），无卡片/边框/分割线。
fn tool_grid(
    app: &QraftApp,
    theme: &Theme,
    entries: &[&'static catalog::Entry],
    columns: usize,
) -> El {
    let mut grid = col().w_full().equal_columns(columns).gap(8.0);
    for entry in entries {
        grid = grid.child(tool_row(app, theme, entry));
    }
    grid
}

fn tool_row(app: &QraftApp, theme: &Theme, entry: &'static catalog::Entry) -> El {
    let lang = app.lang;
    row()
        .radius(7.0)
        .key(format!("tool-card-{}", entry.id))
        .role("button")
        .label(catalog::name(entry, lang).to_string())
        .focusable(true)
        .press_on_return()
        .h(48.0)
        .min_w(0.0)
        .w_full()
        .items_center()
        .gap(12.0)
        .px(6.0)
        .cursor(rune::Cursor::Pointer)
        .hover(ui::hover_fill(theme))
        .press(ui::press_fill(theme))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .on_press(move |app: &mut QraftApp| app.open_tool(entry.id))
        .child(ui::icon_box(
            catalog::icon(entry),
            28.0,
            15.0,
            theme.surface_2,
            theme.ink_2,
        ))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    rune::text(catalog::name(entry, lang).to_string())
                        .font(ui::title())
                        .color(theme.foreground)
                        .truncate(),
                )
                .child({
                    let description = catalog::description(entry, lang).to_string();
                    rune::text(description.clone())
                        .font(subtitle_style())
                        .color(theme.ink_2)
                        .truncate()
                        .help_when_truncated(description)
                }),
        )
        .child(glyph(&icons::ChevronRight, 14.0, theme.ink_3.alpha(0.65)))
}

/// 底部反馈栏：一行安静的文字链接，不使用卡片包裹。
fn feedback_bar(lang: Lang, theme: &Theme) -> El {
    row()
        .w_full()
        .mt(22.0)
        .pt(14.0)
        .items_center()
        .justify_between()
        .flex_wrap()
        .gap(12.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.border)
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .items_center()
                .gap(8.0)
                .child(glyph(&icons::Info, 14.0, theme.ink_3))
                .child(
                    rune::text(if lang.is_zh() {
                        "找不到想要的东西？在 GitHub 上提出功能请求"
                    } else {
                        "Missing something? Request a feature on GitHub"
                    })
                    .font(ui::label())
                    .color(theme.ink_2)
                    .wrap(),
                ),
        )
        .child(
            rune::el()
                .key("welcome-suggest-idea")
                .role("button")
                .label(if lang.is_zh() {
                    "提出想法"
                } else {
                    "Suggest an idea"
                })
                .focusable(true)
                .press_on_return()
                .h(28.0)
                .px(10.0)
                .center()
                .radius(6.0)
                .border(1.0, theme.border)
                .cursor(rune::Cursor::Pointer)
                .hover(ui::hover_fill(theme))
                .press(ui::press_fill(theme))
                .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
                .on_press(|_app: &mut QraftApp, tx: &mut rune::Tx| {
                    let _ = tx.open_url("https://github.com/mecoren/qraft/issues/new");
                })
                .child(
                    rune::text(if lang.is_zh() {
                        "提出想法"
                    } else {
                        "Suggest an idea"
                    })
                    .font(ui::label())
                    .color(theme.foreground),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::welcome_columns;

    #[test]
    fn columns_follow_animated_sidebar_width() {
        assert_eq!(welcome_columns(1200.0, 224.0), 2);
        assert_eq!(welcome_columns(1200.0, 56.0), 3);
        assert_eq!(welcome_columns(720.0, 224.0), 1);
        assert_eq!(welcome_columns(1600.0, 56.0), 4);
    }
}
