//! 扩展页：内置工具清单（本壳无第三方插件运行时，只展示内置模块）。

use rune::{El, ScrollSpec, TextStyle, col, row};

use crate::app::QraftApp;
use crate::catalog::{self, Category, icons};
use crate::i18n::bi;
use crate::theme::Theme;
use crate::ui::{self, glyph};
use rune_kit::{Kit, ScrollBar as _};

pub fn render_page(app: &QraftApp, theme: &Theme, kit: &Kit) -> El {
    let lang = app.lang;
    let mut list = col().w_full().gap(16.0);
    for category in Category::ALL {
        let entries: Vec<_> = catalog::by_category(*category).collect();
        if entries.is_empty() {
            continue;
        }
        let mut rows = col().w_full().gap(4.0);
        for entry in entries {
            let item = row()
                .w_full()
                .min_h(44.0)
                .items_center()
                .gap(12.0)
                .px(12.0)
                .py(6.0)
                .radius(6.0)
                .fill(theme.card)
                .border(1.0, theme.border)
                .child(ui::icon_box(
                    catalog::icon(entry),
                    28.0,
                    14.0,
                    theme.primary.alpha(if theme.light { 0.1 } else { 0.18 }),
                    theme.primary,
                ))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            rune::text(catalog::name(entry, lang).to_string())
                                .font(ui::BODY_MEDIUM)
                                .color(theme.foreground),
                        )
                        .child(
                            rune::text(catalog::description(entry, lang).to_string())
                                .font(ui::SMALL)
                                .color(theme.muted_foreground)
                                .truncate(),
                        ),
                )
                .child(
                    row()
                        .h(20.0)
                        .center()
                        .px(6.0)
                        .gap(4.0)
                        .radius(4.0)
                        .fill(theme.muted)
                        .child(glyph(&icons::Package, 11.0, theme.muted_foreground))
                        .child(
                            rune::text(bi(lang, "内置", "Built-in"))
                                .font(TextStyle::new(10.5, 500.0))
                                .color(theme.muted_foreground),
                        ),
                );
            rows = rows.child(item);
        }
        list = list.child(
            col()
                .w_full()
                .gap(8.0)
                .child(ui::group_header(
                    catalog::category_icon(*category),
                    catalog::category_label(*category, lang),
                    catalog::by_category(*category).count(),
                    theme,
                    theme.muted_foreground,
                ))
                .child(rows),
        );
    }

    col()
        .key("extensions-page")
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .w_full()
        .scroll(ScrollSpec::default())
        .child(
            col()
                .w_full()
                .px(20.0)
                .pt(24.0)
                .pb(24.0)
                .gap(16.0)
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            rune::text(bi(lang, "扩展", "Extensions"))
                                .font(TextStyle::new(20.0, 700.0))
                                .color(theme.foreground),
                        )
                        .child(
                            rune::text(if lang.is_zh() {
                                format!(
                                    "全部 {} 个工具随应用内置，离线可用、无需下载",
                                    crate::catalog::TOOL_COUNT
                                )
                            } else {
                                format!(
                                    "All {} tools ship with the app; offline and install-free",
                                    crate::catalog::TOOL_COUNT
                                )
                            })
                            .font(ui::SMALL)
                            .color(theme.muted_foreground),
                        ),
                )
                .child(list),
        )
        .scroll_bar(kit)
}
