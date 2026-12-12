//! 关于页的数据驱动分区：更新日志 / 第三方许可 / 开源组件。
//!
//! 数据复用 `apps/desktop-gpui/src/about/generated.rs`（由 `Tauri` changelog 与
//! `AboutDialog` 生成），与 GPUI 版保持同一真相源；本模块只负责布局与交互。

use rune::{El, TextStyle, col, row};
use rune_kit::{Kit, SegmentedControl};

use crate::app::QraftApp;
use crate::catalog::icons;
use crate::i18n::{Lang, bi};
use crate::theme::Theme;
use crate::ui::{self, glyph};

#[path = "../../../desktop-gpui/src/about/generated.rs"]
mod generated;

/// 更新日志：版本卡可展开/折叠，分类用彩色徽标。
pub fn changelog(app: &QraftApp, theme: &Theme, lang: Lang) -> El {
    let mut list = col().w_full().gap(8.0);
    for (index, version) in generated::VERSIONS.iter().enumerate() {
        let open = app.about_version_open == Some(index);
        let chevron = if open {
            &icons::ChevronDown
        } else {
            &icons::ChevronRight
        };
        let summary = if lang.is_zh() {
            version.summary_zh
        } else {
            version.summary_en
        };
        let header = row()
            .w_full()
            .items_start()
            .gap(8.0)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(2.0)
                    .child(
                        row()
                            .items_center()
                            .gap(8.0)
                            .child(
                                rune::text(format!("v{}", version.version))
                                    .font(ui::title())
                                    .color(theme.foreground),
                            )
                            .child(
                                rune::text(version.date)
                                    .font(TextStyle::new(11.5, 400.0))
                                    .color(theme.muted_foreground),
                            ),
                    )
                    .child(
                        rune::text(summary)
                            .font(TextStyle::new(12.0, 400.0).lh(18.0))
                            .color(theme.muted_foreground)
                            .wrap(),
                    ),
            )
            .child(glyph(chevron, 14.0, theme.muted_foreground));
        let mut card = col()
            .w_full()
            .px(12.0)
            .py(10.0)
            .radius(8.0)
            .fill(theme.card)
            .border(1.0, theme.border)
            .cursor(rune::Cursor::Pointer)
            .hover(theme.accent)
            .on_press(move |app: &mut QraftApp| {
                app.about_version_open = if open { None } else { Some(index) };
            })
            .child(header);
        if open {
            let mut changes = col().w_full().gap(8.0).mt(8.0);
            for change in version.changes {
                let (label, color) = change_badge(change.category, theme, lang);
                let description = if lang.is_zh() {
                    change.description_zh
                } else {
                    change.description_en
                };
                changes = changes.child(
                    row()
                        .w_full()
                        .items_start()
                        .gap(8.0)
                        .child(
                            row()
                                .h(18.0)
                                .px(6.0)
                                .center()
                                .radius(4.0)
                                .fill(color.alpha(0.14))
                                .child(
                                    rune::text(label)
                                        .font(TextStyle::new(10.0, 500.0))
                                        .color(color),
                                ),
                        )
                        .child(
                            rune::text(description)
                                .font(TextStyle::new(12.0, 400.0).lh(18.0))
                                .color(theme.muted_foreground)
                                .grow(1.0)
                                .min_w(0.0)
                                .wrap(),
                        ),
                );
            }
            card = card.child(changes);
        }
        list = list.child(card);
    }
    col()
        .w_full()
        .gap(12.0)
        .child(
            rune::text(bi(lang, "更新日志", "Changelog"))
                .font(ui::h2())
                .color(theme.foreground),
        )
        .child(list)
}

fn change_badge(category: &str, theme: &Theme, lang: Lang) -> (&'static str, rune::Color) {
    match category {
        "feature" => (bi(lang, "新增", "Added"), theme.success),
        "fix" => (bi(lang, "修复", "Fixed"), theme.warning),
        "refactor" => (bi(lang, "变更", "Changed"), theme.primary),
        _ => (bi(lang, "杂项", "Chore"), theme.muted_foreground),
    }
}

/// 第三方许可：名称 + 许可类型 + 主页链接。
pub fn licenses(_app: &QraftApp, theme: &Theme, lang: Lang) -> El {
    let mut list = col().w_full().gap(0.0);
    for (index, license) in generated::LICENSES.iter().enumerate() {
        let mut item = row()
            .w_full()
            .items_center()
            .gap(12.0)
            .py(8.0)
            .child(
                rune::text(license.name)
                    .font(ui::body_medium())
                    .color(theme.foreground)
                    .grow(1.0),
            )
            .child(
                rune::text(license.license)
                    .font(TextStyle::new(11.5, 400.0))
                    .color(theme.muted_foreground),
            );
        if let Some(homepage) = license.homepage {
            item = item.child(link_button(homepage, bi(lang, "主页", "Homepage"), theme));
        }
        if index > 0 {
            item = item.border_sides([1.0, 0.0, 0.0, 0.0], theme.border);
        }
        list = list.child(item);
    }
    col()
        .w_full()
        .gap(12.0)
        .child(
            rune::text(bi(lang, "第三方许可", "Third-party licenses"))
                .font(ui::h2())
                .color(theme.foreground),
        )
        .child(
            rune::text(bi(
                lang,
                "全部依赖均为宽松许可。",
                "All dependencies use permissive licenses.",
            ))
            .font(ui::small())
            .color(theme.muted_foreground),
        )
        .child(list)
}

/// 开源组件：前端 / Rust 两页签，行内展示版本、许可与仓库入口。
pub fn components(app: &QraftApp, theme: &Theme, kit: &Kit, lang: Lang) -> El {
    let labels = [bi(lang, "前端", "Frontend"), bi(lang, "Rust", "Rust")];
    let current = app.about_component_tab.min(1);
    let picker = SegmentedControl::new(&labels, Some(current))
        .width(Some(220.0))
        .fit()
        .on_pick(|app: &mut QraftApp, index, _tx| {
            app.about_component_tab = index.min(1);
        })
        .build(kit);

    let source = if current == 0 { "frontend" } else { "rust" };
    let mut list = col().w_full().gap(0.0);
    for (index, component) in generated::COMPONENTS
        .iter()
        .filter(|component| component.source == source)
        .enumerate()
    {
        let description = if lang.is_zh() {
            component.description_zh
        } else {
            component.description_en
        };
        let mut item = row()
            .w_full()
            .min_h(36.0)
            .items_center()
            .gap(12.0)
            .py(6.0)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(
                        row()
                            .items_center()
                            .gap(8.0)
                            .child(
                                rune::text(component.name)
                                    .font(ui::body_medium())
                                    .color(theme.foreground),
                            )
                            .child(
                                rune::text(component.version)
                                    .font(TextStyle::new(11.0, 400.0))
                                    .color(theme.muted_foreground),
                            ),
                    )
                    .child(
                        rune::text(description)
                            .font(TextStyle::new(12.0, 400.0))
                            .color(theme.muted_foreground)
                            .truncate(),
                    ),
            )
            .child(
                rune::text(component.license)
                    .font(TextStyle::new(11.0, 400.0))
                    .color(theme.muted_foreground),
            );
        if let Some(url) = component.repository.or(component.homepage) {
            item = item.child(link_button(url, bi(lang, "仓库", "Repo"), theme));
        }
        if index > 0 {
            item = item.border_sides([1.0, 0.0, 0.0, 0.0], theme.border);
        }
        list = list.child(item);
    }
    col()
        .w_full()
        .gap(12.0)
        .child(
            rune::text(bi(lang, "开源组件", "Open-source components"))
                .font(ui::h2())
                .color(theme.foreground),
        )
        .child(
            rune::text(bi(
                lang,
                "全部依赖均为宽松许可，完整清单见 THIRD-PARTY-NOTICES。",
                "All dependencies use permissive licenses; see THIRD-PARTY-NOTICES.",
            ))
            .font(ui::small())
            .color(theme.muted_foreground),
        )
        .child(row().w_full().items_center().child(picker))
        .child(list)
}

fn link_button(url: &'static str, label: &'static str, theme: &Theme) -> El {
    row()
        .key(format!("about-link-{url}"))
        .role("link")
        .label(format!("{label}: {url}"))
        .focusable(true)
        .press_on_return()
        .items_center()
        .gap(4.0)
        .cursor(rune::Cursor::Pointer)
        .hover(theme.primary.alpha(0.12))
        .on_press(move |_app: &mut QraftApp, tx: &mut rune::Tx| {
            let _ = tx.open_url(url);
        })
        .child(
            rune::text(label)
                .font(TextStyle::new(11.5, 500.0))
                .color(theme.primary),
        )
        .child(glyph(&icons::ExternalLink, 11.0, theme.primary))
}
