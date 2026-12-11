//! 欢迎页：Hero、KPI、最近使用、全部工具（按分类）。

use rune::{El, ScrollSpec, TextStyle, col, row};

use crate::app::QraftApp;
use crate::catalog::{self, Category, icons};
use crate::i18n::bi;
use crate::theme::Theme;
use crate::ui::{self, glyph};
use rune_kit::{Kit, ScrollBar as _};

pub fn render(app: &QraftApp, theme: &Theme, kit: &Kit, width: f32) -> El {
    let lang = app.lang;
    let columns = if width >= 880.0 { 4 } else { 2 };

    let hero = col()
        .w_full()
        .gap(6.0)
        .child(
            row()
                .items_center()
                .gap(12.0)
                .child(ui::icon_box(
                    &icons::CodeXml,
                    44.0,
                    24.0,
                    theme.primary.alpha(if theme.light { 0.1 } else { 0.18 }),
                    theme.primary,
                ))
                .child(
                    row()
                        .items_center()
                        .gap(8.0)
                        .child(
                            rune::text(bi(lang, "欢迎使用 Qraft", "Welcome to Qraft"))
                                .font(ui::HERO)
                                .color(theme.foreground),
                        )
                        .child(
                            rune::text(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .font(ui::LABEL)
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
            .font(ui::BODY)
            .color(theme.muted_foreground),
        );

    let recent_entries: Vec<_> = app
        .prefs
        .recents
        .iter()
        .filter_map(|id| catalog::by_id(id))
        .filter(|entry| catalog::is_available(entry.id))
        .take(8)
        .collect();

    let kpi = col()
        .w_full()
        .equal_columns(columns)
        .gap(12.0)
        .child(kpi_card(
            &icons::CodeXml,
            catalog::TOOL_COUNT,
            bi(lang, "工具总数", "Total tools"),
            theme,
        ))
        .child(kpi_card(
            &icons::Heart,
            app.prefs.favorites.len(),
            bi(lang, "收藏数", "Favorites"),
            theme,
        ))
        .child(kpi_card(
            &icons::Clock,
            app.prefs.recents.len(),
            bi(lang, "最近使用", "Recent"),
            theme,
        ))
        .child(kpi_card(
            &icons::LayoutGrid,
            Category::ALL.len(),
            bi(lang, "工具分类", "Categories"),
            theme,
        ));

    let mut content = col()
        .w_full()
        .gap(24.0)
        .px(20.0)
        .pt(24.0)
        .pb(24.0)
        .child(hero)
        .child(kpi);

    if !recent_entries.is_empty() {
        let mut grid = col().w_full().auto_fill_columns(220.0).gap(12.0);
        for entry in &recent_entries {
            grid = grid.child(tool_card(app, theme, entry));
        }
        content = content.child(
            col()
                .w_full()
                .gap(12.0)
                .child(ui::section_label(bi(lang, "最近使用", "Recent"), theme))
                .child(grid),
        );
    }

    content = content.child(ui::section_label(bi(lang, "所有工具", "All tools"), theme));

    for category in Category::ALL {
        let entries: Vec<_> = catalog::by_category(*category).collect();
        if entries.is_empty() {
            continue;
        }
        let mut grid = col().w_full().auto_fill_columns(220.0).gap(12.0);
        for entry in entries {
            grid = grid.child(tool_card(app, theme, entry));
        }
        content = content.child(
            col()
                .w_full()
                .gap(12.0)
                .child(
                    row()
                        .items_center()
                        .gap(6.0)
                        .child(glyph(
                            catalog::category_icon(*category),
                            14.0,
                            theme.muted_foreground,
                        ))
                        .child(
                            rune::text(catalog::category_label(*category, lang).to_string())
                                .font(TextStyle::new(12.5, 600.0))
                                .color(theme.foreground),
                        )
                        .child(
                            rune::text(entries_count(*category).to_string())
                                .font(ui::SMALL)
                                .color(theme.muted_foreground),
                        ),
                )
                .child(grid),
        );
    }

    col()
        .key("welcome-page")
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .w_full()
        .scroll(ScrollSpec::default())
        .child(content)
        .scroll_bar(kit)
}

fn entries_count(category: Category) -> usize {
    catalog::by_category(category).count()
}

fn kpi_card(icon: &'static rune::Icon, value: usize, label: &str, theme: &Theme) -> El {
    ui::card(theme, 8.0).h(76.0).child(
        row()
            .w_full()
            .h_full()
            .items_center()
            .gap(12.0)
            .px(16.0)
            .child(ui::icon_box(
                icon,
                36.0,
                18.0,
                theme.primary.alpha(if theme.light { 0.1 } else { 0.18 }),
                theme.primary,
            ))
            .child(
                col()
                    .gap(1.0)
                    .child(
                        rune::text(value.to_string())
                            .font(ui::NUMBER)
                            .color(theme.foreground),
                    )
                    .child(
                        rune::text(label.to_string())
                            .font(ui::LABEL)
                            .color(theme.muted_foreground),
                    ),
            ),
    )
}

fn tool_card(app: &QraftApp, theme: &Theme, entry: &'static catalog::Entry) -> El {
    let lang = app.lang;
    let radius = 8.0;
    let hovered = app.hovered_card == Some(entry.id);
    let glow = if hovered {
        rune::el()
            .absolute(0.0, 0.0)
            .w(120.0)
            .h(80.0)
            .radial_gradient(
                [0.1, 0.0],
                [120.0, 80.0],
                [(0.0, theme.card_glow), (0.7, rune::Color::TRANSPARENT)],
            )
    } else {
        rune::el()
    };
    let icon = ui::icon_box(
        catalog::icon(entry),
        36.0,
        18.0,
        theme.primary.alpha(if theme.light { 0.1 } else { 0.18 }),
        theme.primary,
    )
    .scale(if hovered { 1.05 } else { 1.0 })
    .scale_motion(rune::Spring::new(0.12, 0.0));
    let mut card = ui::card(theme, radius)
        .key(format!("tool-card-{}", entry.id))
        .role("button")
        .label(catalog::name(entry, lang).to_string())
        .focusable(true)
        .h(76.0)
        .w_full()
        .cursor(rune::Cursor::Pointer)
        .offset(0.0, if hovered { -2.0 } else { 0.0 })
        .offset_motion(rune::Spring::new(0.12, 0.0))
        .hover(theme.primary.alpha(if theme.light { 0.03 } else { 0.05 }))
        .hover_border(theme.primary.alpha(if theme.light { 0.22 } else { 0.3 }))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.18, 0.0))
        .on_hover_change(move |app: &mut QraftApp, enter, _tx| {
            if enter {
                app.hovered_card = Some(entry.id);
            } else if app.hovered_card == Some(entry.id) {
                app.hovered_card = None;
            }
        })
        .on_press(move |app: &mut QraftApp| app.open_tool(entry.id));
    if hovered {
        card = card.box_shadow(theme.card_shadow_hover());
    }
    card.child(glow).child(
        row()
            .w_full()
            .h_full()
            .items_center()
            .gap(12.0)
            .px(14.0)
            .child(icon)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(2.0)
                    .child(
                        rune::text(catalog::name(entry, lang).to_string())
                            .font(TextStyle::new(12.5, 600.0))
                            .color(theme.foreground)
                            .truncate(),
                    )
                    .child(
                        rune::text(catalog::description(entry, lang).to_string())
                            .font(ui::SMALL)
                            .color(theme.muted_foreground)
                            .max_lines(2)
                            .wrap(),
                    ),
            )
            .child(if app.prefs.is_favorite(entry.id) {
                glyph(&icons::Star, 12.0, theme.primary)
            } else {
                rune::el()
            }),
    )
}
