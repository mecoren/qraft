//! 扩展页：内置扩展清单（按分类分组）+ 第三方扩展规划说明。
//!
//! 布局对齐 GPUI `ui/extensions.rs`：固定 68px 页头 + 底部边框，内容列居中、
//! 最大宽 768；内置卡片列出 8 个分类的工具数量，第三方卡片解释规划状态，
//! 不提供假开关。

use rune::{El, ScrollSpec, col, row};

use crate::app::QraftApp;
use crate::catalog::{self, Category, icons};
use crate::i18n::bi;
use crate::theme::Theme;
use crate::ui;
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
            .h(42.0)
            .items_center()
            .gap(10.0)
            .child(ui::icon_box(
                catalog::category_icon(*category),
                26.0,
                13.0,
                theme.surface_2,
                theme.ink_2,
            ))
            .child(
                rune::text(catalog::category_label(*category, lang).to_string())
                    .font(ui::body())
                    .color(theme.foreground)
                    .grow(1.0),
            )
            .child(
                rune::el()
                    .h(20.0)
                    .px(6.0)
                    .center()
                    .radius(5.0)
                    .fill(theme.surface_2)
                    .child(
                        rune::text(if lang.is_zh() {
                            format!("{count} 个工具")
                        } else {
                            format!("{count} tools")
                        })
                        .font(ui::small_medium())
                        .color(theme.ink_3),
                    ),
            );
        if index > 0 {
            item = item.border_sides([1.0, 0.0, 0.0, 0.0], theme.border);
        }
        category_rows = category_rows.child(item);
    }

    let builtin = ui::card(theme, 8.0)
        .key("extensions-builtin")
        .w_full()
        .px(16.0)
        .py(16.0)
        .gap(4.0)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(10.0)
                .child(ui::icon_box(
                    &icons::PackageOpen,
                    32.0,
                    16.0,
                    theme.primary.alpha(if theme.light { 0.08 } else { 0.14 }),
                    theme.primary,
                ))
                .child(
                    col()
                        .min_w(0.0)
                        .grow(1.0)
                        .gap(2.0)
                        .child(
                            rune::text(bi(lang, "内置扩展", "Built-in extensions"))
                                .font(ui::title())
                                .color(theme.foreground),
                        )
                        .child(
                            rune::text(if lang.is_zh() {
                                format!("{} 个工具，按分类分组如下：", catalog::TOOL_COUNT)
                            } else {
                                format!("{} tools, grouped by category:", catalog::TOOL_COUNT)
                            })
                            .font(ui::small())
                            .color(theme.muted_foreground),
                        ),
                ),
        )
        .child(col().w_full().mt(12.0).child(category_rows));

    let planned = row()
        .h(20.0)
        .px(6.0)
        .center()
        .radius(5.0)
        .fill(theme.surface_2)
        .border(1.0, theme.border)
        .child(
            rune::text(bi(lang, "规划中", "Planned"))
                .font(ui::small_medium())
                .color(theme.ink_3),
        );

    let third_party = ui::card(theme, 8.0)
        .key("extensions-third-party")
        .w_full()
        .px(16.0)
        .py(16.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(10.0)
                .child(ui::icon_box(
                    &icons::Sparkles,
                    32.0,
                    16.0,
                    theme.surface_2,
                    theme.ink_2,
                ))
                .child(
                    rune::text(bi(lang, "第三方扩展", "Third-party extensions"))
                        .font(ui::title())
                        .color(theme.foreground)
                        .grow(1.0),
                )
                .child(planned),
        )
        .child(
            rune::text(bi(
                lang,
                "第三方扩展机制（从磁盘加载自定义工具）正在规划中。当前版本仅提供内置工具，全部离线运行，不访问网络。",
                "The third-party extension mechanism (loading custom tools from disk) is being planned. This version ships built-in tools only; everything runs offline with no network access.",
            ))
            .font(ui::small().lh(18.0))
            .color(theme.muted_foreground)
            .wrap(),
        );

    let header = row()
        .key("extensions-header")
        .w_full()
        .h(68.0)
        .shrink()
        .items_center()
        .px(16.0)
        .py(8.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
        .child(ui::page_header(
            &icons::Puzzle,
            bi(lang, "管理扩展", "Manage extensions"),
            bi(
                lang,
                "在 Qraft 中添加和管理第三方扩展",
                "Add and manage third-party extensions in Qraft",
            ),
            theme,
        ));

    col()
        .key("extensions-page")
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .w_full()
        .child(header)
        .child(
            col()
                .key("extensions-scroll")
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(20.0)
                .child(
                    col().w_full().items_center().px(16.0).py(16.0).child(
                        col()
                            .w_full()
                            .max_w(768.0)
                            .gap(16.0)
                            .child(builtin)
                            .child(third_party),
                    ),
                )
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        )
}
