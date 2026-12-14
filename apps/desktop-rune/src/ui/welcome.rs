//! 欢迎页：Hero、KPI、最近使用、全部工具（按分类）。

use rune::{El, ScrollSpec, TextStyle, col, row};

use crate::app::QraftApp;
use crate::catalog::{self, Category, icons};
use crate::i18n::{Lang, bi};
use crate::theme::Theme;
use crate::ui::{self, glyph};
use rune_kit::{Kit, ScrollBar as _};

pub fn render(app: &QraftApp, theme: &Theme, kit: &Kit, width: f32) -> El {
    let lang = app.lang;
    // 列数按侧栏端点宽度计算，折叠动画期间不重排列（对齐 GPUI 常量算法）。
    let sidebar = if app.prefs.sidebar_collapsed {
        ui::SIDEBAR_COLLAPSED
    } else {
        ui::SIDEBAR_WIDTH
    };
    let content_width = (width - sidebar - 40.0).max(220.0);
    let columns = (((content_width + 12.0) / 232.0).floor() as usize).max(1);
    let kpi_columns = if width >= 1024.0 { 4 } else { 2 };

    let hero = col()
        .w_full()
        .gap(6.0)
        .pb(24.0)
        .child(
            row()
                .items_center()
                .gap(12.0)
                .child(ui::icon_box(
                    &icons::CodeXml,
                    40.0,
                    20.0,
                    theme.primary.alpha(if theme.light { 0.1 } else { 0.18 }),
                    theme.primary,
                ))
                .child(
                    row()
                        .items_center()
                        .gap(8.0)
                        .child(
                            rune::text(bi(lang, "欢迎使用 Qraft", "Welcome to Qraft"))
                                .font(ui::hero())
                                .color(theme.foreground),
                        )
                        .child(
                            rune::text(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .font(ui::label())
                                .color(theme.muted_foreground),
                        ),
                ),
        )
        .child(
            rune::text(bi(
                lang,
                "本地优先的开发者工具箱 —— 离线可用、零遥测",
                "A local-first developer toolbox — offline, zero telemetry",
            ))
            .font(ui::body())
            .color(theme.muted_foreground),
        );

    let recent_entries: Vec<_> = app
        .prefs
        .recents
        .iter()
        .filter_map(|id| catalog::by_id(id))
        .filter(|entry| catalog::is_available(entry.id))
        .take(6)
        .collect();

    let kpi = col()
        .w_full()
        .equal_columns(kpi_columns)
        .gap(12.0)
        .mt(-24.0)
        .child(kpi_card(
            &icons::CodeXml,
            catalog::TOOL_COUNT,
            bi(lang, "工具总数", "Total tools"),
            lang,
            theme,
        ))
        .child(kpi_card(
            &icons::Heart,
            app.prefs.favorites.len(),
            bi(lang, "收藏数", "Favorites"),
            lang,
            theme,
        ))
        .child(kpi_card(
            &icons::Clock,
            app.prefs.recents.len(),
            bi(lang, "最近使用", "Recent"),
            lang,
            theme,
        ))
        .child(kpi_card(
            &icons::LayoutGrid,
            Category::ALL.len(),
            bi(lang, "工具分类", "Categories"),
            lang,
            theme,
        ));

    let mut content = col()
        .w_full()
        .gap(0.0)
        .px(20.0)
        .pt(24.0)
        .pb(16.0)
        .child(hero)
        .child(kpi);

    if !recent_entries.is_empty() {
        content = content
            .child(section_title(bi(lang, "最近使用", "Recent"), lang, theme))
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
            .child(section_title(bi(lang, "收藏", "Favorites"), lang, theme))
            .child(tool_grid(app, theme, &favorite_entries, columns));
    }

    content = content.child(section_title(
        bi(lang, "所有工具", "All tools"),
        lang,
        theme,
    ));

    for category in Category::ALL {
        let entries: Vec<_> = catalog::by_category(*category).collect();
        if entries.is_empty() {
            continue;
        }
        content = content.child(
            col()
                .w_full()
                .mt(24.0)
                .child(
                    row()
                        .items_center()
                        .gap(6.0)
                        .mb(10.0)
                        .child(glyph(
                            catalog::category_icon(*category),
                            16.0,
                            theme.primary,
                        ))
                        .child(
                            rune::text(catalog::category_label(*category, lang).to_string())
                                .font(TextStyle::new(13.0, 600.0))
                                .color(theme.foreground),
                        )
                        .child(
                            rune::text(entries_count(*category).to_string())
                                .font(ui::label())
                                .color(theme.muted_foreground)
                                .ml(4.0),
                        ),
                )
                .child(tool_grid(app, theme, &entries, columns)),
        );
    }

    content = content.child(feedback_bar(lang, theme));

    col()
        .key("welcome-page")
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .w_full()
        .scroll(ScrollSpec::default())
        .child(content)
        .scroll_bar_styled(ui::scroll_style(kit, theme))
}

fn entries_count(category: Category) -> usize {
    catalog::by_category(category).count()
}

/// 英文大写、中文保持原样的分组标签（对应 GPUI 的 CSS `uppercase`）。
fn upper_label(label: &str, lang: Lang) -> String {
    if lang == Lang::EnUs {
        label.to_uppercase()
    } else {
        label.to_string()
    }
}

fn section_title(label: &str, lang: Lang, theme: &Theme) -> El {
    row().items_center().gap(6.0).mt(28.0).mb(12.0).child(
        rune::text(upper_label(label, lang))
            .font(TextStyle::new(11.0, 600.0))
            .color(theme.muted_foreground),
    )
}

/// 欢迎页工具网格：220px 最小列宽，与 Tauri `auto-fill` 一致。
fn tool_grid(
    app: &QraftApp,
    theme: &Theme,
    entries: &[&'static catalog::Entry],
    columns: usize,
) -> El {
    let mut grid = col().w_full().equal_columns(columns).gap(12.0);
    for entry in entries {
        grid = grid.child(tool_card(app, theme, entry));
    }
    grid
}

/// 底部反馈栏：GitHub 新建议题入口（与 GPUI/Tauri 欢迎页一致）。
fn feedback_bar(lang: Lang, theme: &Theme) -> El {
    row()
        .w_full()
        .mt(28.0)
        .items_center()
        .justify_between()
        .gap(16.0)
        .px(14.0)
        .py(14.0)
        .radius(12.0)
        .fill(theme.card)
        .border(1.0, theme.border)
        .child(
            row()
                .items_center()
                .gap(8.0)
                .child(glyph(&icons::Info, 14.0, theme.primary))
                .child(
                    rune::text(bi(
                        lang,
                        "找不到想要的东西？在 GitHub 上提出功能请求",
                        "Missing something? Request a feature on GitHub",
                    ))
                    .font(ui::label())
                    .color(theme.muted_foreground),
                ),
        )
        .child(
            rune::el()
                .role("button")
                .label(bi(lang, "提出想法", "Suggest an idea"))
                .focusable(true)
                .h(28.0)
                .px(12.0)
                .center()
                .radius(6.0)
                .border(1.0, theme.border)
                .cursor(rune::Cursor::Pointer)
                .hover(theme.muted)
                .on_press(|_app: &mut QraftApp, tx: &mut rune::Tx| {
                    let _ = tx.open_url("https://github.com/mecoren/qraft/issues/new");
                })
                .child(
                    rune::text(bi(lang, "提出想法", "Suggest an idea"))
                        .font(ui::label())
                        .color(theme.foreground),
                ),
        )
}

fn kpi_card(icon: &'static rune::Icon, value: usize, label: &str, lang: Lang, theme: &Theme) -> El {
    ui::card(theme, 12.0).h(76.0).child(
        row()
            .w_full()
            .h_full()
            .items_center()
            .gap(12.0)
            .px(14.0)
            .py(14.0)
            .child(ui::icon_box(
                icon,
                40.0,
                20.0,
                theme.primary.alpha(if theme.light { 0.1 } else { 0.18 }),
                theme.primary,
            ))
            .child(
                col()
                    .gap(4.0)
                    .child(
                        rune::text(value.to_string())
                            .font(TextStyle::new(24.0, 700.0))
                            .color(theme.primary),
                    )
                    .child(
                        rune::text(upper_label(label, lang))
                            .font(TextStyle::new(11.0, 400.0))
                            .color(theme.muted_foreground),
                    ),
            ),
    )
}

fn tool_card(app: &QraftApp, theme: &Theme, entry: &'static catalog::Entry) -> El {
    let lang = app.lang;
    let radius = 12.0;
    let hovered = app.hovered_card == Some(entry.id);
    // 光晕常驻、hover 时淡入（对齐 GPUI `group_hover` 的 0→1 透明度）。
    let glow = rune::el()
        .absolute(-38.0, -40.0)
        .w(120.0)
        .h(80.0)
        .radius(60.0)
        .radial_gradient(
            [0.1, 0.0],
            [120.0, 80.0],
            [(0.0, theme.card_glow), (0.7, rune::Color::TRANSPARENT)],
        )
        .opacity(if hovered { 1.0 } else { 0.0 })
        .opacity_motion(rune::Spring::new(0.12, 0.0));
    let icon = ui::icon_box(
        catalog::icon(entry),
        44.0,
        20.0,
        theme.primary.alpha(if theme.light { 0.1 } else { 0.18 }),
        theme.primary,
    )
    .scale(if hovered { 1.05 } else { 1.0 })
    .scale_motion(rune::Spring::new(0.12, 0.0));
    let mut card = rune::col()
        .radius(radius)
        .fill(theme.card.alpha(0.9))
        .border(1.0, theme.border)
        .clip_rounded(radius)
        .key(format!("tool-card-{}", entry.id))
        .role("button")
        .label(catalog::name(entry, lang).to_string())
        .focusable(true)
        .press_on_return()
        .h(72.0)
        .w_full()
        .min_w(0.0)
        .cursor(rune::Cursor::Pointer)
        .offset(0.0, if hovered { -2.0 } else { 0.0 })
        .offset_motion(rune::Spring::new(0.12, 0.0))
        .hover_border(theme.primary.alpha(0.3))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.18, 0.0))
        .press(theme.foreground.alpha(0.05))
        .on_hover_change(move |app: &mut QraftApp, enter, _tx| {
            if enter {
                app.hovered_card = Some(entry.id);
            } else if app.hovered_card == Some(entry.id) {
                app.hovered_card = None;
            }
        })
        .on_press(move |app: &mut QraftApp| app.open_tool(entry.id));
    // hover 阴影替换基础阴影，而不是叠加（GPUI hover 分支替换 shadow）。
    let shadows = if hovered {
        vec![theme.card_shadow_hover()]
    } else {
        theme.card_shadow()
    };
    for shadow in shadows {
        card = card.box_shadow(shadow);
    }
    card.child(glow).child(
        row()
            .w_full()
            .h_full()
            .items_center()
            .gap(12.0)
            .px(12.0)
            .py(12.0)
            .child(icon)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(2.0)
                    .child(
                        rune::text(catalog::name(entry, lang).to_string())
                            .font(TextStyle::new(13.0, 600.0))
                            .color(theme.foreground)
                            .truncate(),
                    )
                    .child(
                        rune::text(catalog::description(entry, lang).to_string())
                            .font(TextStyle::new(12.0, 400.0).lh(16.0))
                            .color(theme.muted_foreground)
                            .max_lines(2)
                            .wrap(),
                    ),
            ),
    )
}
