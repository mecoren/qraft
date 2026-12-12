//! 扩展页：内置扩展清单（按分类分组）+ 第三方扩展规划说明。
//!
//! 布局对齐 GPUI `ui/extensions.rs`：内容列居中、最大宽 768；内置卡片
//! 列出 8 个分类的工具数量，第三方卡片为虚线/弱边框说明，不提供假开关。

use rune::{El, ScrollSpec, TextStyle, col, row};

use crate::app::QraftApp;
use crate::catalog::{self, Category, icons};
use crate::i18n::bi;
use crate::theme::Theme;
use crate::ui::{self, glyph};
use rune_kit::{Kit, ScrollBar as _};

pub fn render_page(app: &QraftApp, theme: &Theme, kit: &Kit) -> El {
    let lang = app.lang;

    let mut category_rows = col().w_full().gap(0.0);
    for (index, category) in Category::ALL.iter().enumerate() {
        let count = catalog::by_category(*category).count();
        if count == 0 {
            continue;
        }
        let mut item = row()
            .w_full()
            .items_center()
            .gap(12.0)
            .py(10.0)
            .child(glyph(
                catalog::category_icon(*category),
                16.0,
                theme.muted_foreground,
            ))
            .child(
                rune::text(catalog::category_label(*category, lang).to_string())
                    .font(ui::body())
                    .color(theme.foreground)
                    .grow(1.0),
            )
            .child(
                rune::text(if lang.is_zh() {
                    format!("{count} 个工具")
                } else {
                    format!("{count} tools")
                })
                .font(TextStyle::new(12.0, 400.0))
                .color(theme.muted_foreground),
            );
        if index > 0 {
            item = item.border_sides([1.0, 0.0, 0.0, 0.0], theme.border);
        }
        category_rows = category_rows.child(item);
    }

    let builtin = col()
        .w_full()
        .mt(8.0)
        .px(16.0)
        .py(16.0)
        .gap(4.0)
        .radius(8.0)
        .fill(theme.card)
        .border(1.0, theme.border)
        .child(
            rune::text(bi(lang, "内置扩展", "Built-in extensions"))
                .font(TextStyle::new(14.0, 600.0))
                .color(theme.foreground),
        )
        .child(
            rune::text(if lang.is_zh() {
                format!("{} 个工具，按分类分组如下：", crate::catalog::TOOL_COUNT)
            } else {
                format!("{} tools, grouped by category:", crate::catalog::TOOL_COUNT)
            })
            .font(TextStyle::new(12.0, 400.0))
            .color(theme.muted_foreground),
        )
        .child(col().w_full().mt(12.0).child(category_rows));

    let third_party = col()
        .w_full()
        .px(16.0)
        .py(16.0)
        .gap(4.0)
        .radius(8.0)
        .border(1.0, theme.border.alpha(0.6))
        .child(
            rune::text(bi(lang, "第三方扩展", "Third-party extensions"))
                .font(TextStyle::new(14.0, 600.0))
                .color(theme.foreground),
        )
        .child(
            rune::text(bi(
                lang,
                "第三方扩展机制（从磁盘加载自定义工具）正在规划中。当前版本仅提供内置工具，全部离线运行，不访问网络。",
                "The third-party extension mechanism (loading custom tools from disk) is being planned. This version ships built-in tools only; everything runs offline with no network access.",
            ))
            .font(TextStyle::new(12.0, 400.0).lh(18.0))
            .color(theme.muted_foreground)
            .wrap(),
        );

    let header = row()
        .w_full()
        .items_center()
        .gap(12.0)
        .child(
            rune::el()
                .size(40.0, 40.0)
                .radius(8.0)
                .center()
                .fill(theme.card)
                .border(1.0, theme.border)
                .child(glyph(&icons::Puzzle, 20.0, theme.foreground)),
        )
        .child(
            col()
                .gap(2.0)
                .child(
                    rune::text(bi(lang, "管理扩展", "Manage extensions"))
                        .font(TextStyle::new(20.0, 600.0))
                        .color(theme.foreground),
                )
                .child(
                    rune::text(bi(
                        lang,
                        "在 Qraft 中添加和管理第三方扩展",
                        "Add and manage third-party extensions in Qraft",
                    ))
                    .font(ui::body())
                    .color(theme.muted_foreground),
                ),
        );

    col()
        .key("extensions-page")
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .w_full()
        .scroll(ScrollSpec::default())
        .child(
            col().w_full().items_center().px(16.0).py(16.0).child(
                col()
                    .w_full()
                    .max_w(768.0)
                    .gap(16.0)
                    .child(header)
                    .child(builtin)
                    .child(third_party),
            ),
        )
        .scroll_bar_styled(ui::scroll_style(kit, theme))
}
