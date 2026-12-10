//! 32px 自绘标题栏：品牌、侧栏开关、全局搜索入口、工具标题与窗控留白。
//!
//! 与 Tauri/GPUI 版一致：标题栏与侧栏同底色，底部一条 hairline；中段工具
//! 标题绝对居中；Windows 窗控由 rune 绘制，视图用 `chrome_insets` 让位。

use rune::{Cx, El, TextStyle, col, row};

use crate::app::{Page, QraftApp};
use crate::catalog;
use crate::catalog::icons;
use crate::i18n::bi;
use crate::theme::Theme;
use crate::ui::{self, CAPTION_INSET, TITLEBAR_HEIGHT, glyph};
use rune_kit::Kit;

pub fn render(app: &QraftApp, theme: &Theme, _kit: &Kit, cx: &Cx<QraftApp>) -> El {
    let lang = app.lang;
    let insets = cx.chrome_insets();
    let trailing = insets
        .trailing
        .max(if cfg!(windows) { CAPTION_INSET } else { 0.0 });

    let brand = row()
        .h_full()
        .items_center()
        .gap(6.0)
        .child(glyph(&icons::CodeXml, 16.0, theme.foreground))
        .child(
            rune::text("Qraft")
                .font(TextStyle::new(12.0, 600.0))
                .color(theme.foreground),
        );

    let hamburger = rune::el()
        .key("hamburger")
        .role("button")
        .label(bi(lang, "切换侧栏", "Toggle sidebar"))
        .focusable(true)
        .size(28.0, 28.0)
        .radius(6.0)
        .center()
        .hover(theme.foreground.alpha(0.06))
        .press(theme.foreground.alpha(0.1))
        .on_press(|app: &mut QraftApp| app.toggle_sidebar())
        .child(glyph(&icons::Menu, 16.0, theme.foreground));

    let search = row()
        .key("titlebar-search")
        .role("button")
        .label(bi(lang, "搜索工具", "Search tools"))
        .focusable(true)
        .h(22.0)
        .w(if app.prefs.sidebar_collapsed {
            260.0
        } else {
            300.0
        })
        .items_center()
        .gap(6.0)
        .px(8.0)
        .radius(6.0)
        .fill(theme.muted)
        .border(1.0, theme.border)
        .hover(theme.foreground.alpha(0.04))
        .on_press_tx(|app: &mut QraftApp, tx| {
            app.open_overlay(crate::app::Overlay::Search);
            tx.focus_when_shown("input", true);
        })
        .child(glyph(&icons::Search, 13.0, theme.muted_foreground))
        .child(
            rune::text(bi(lang, "输入以搜索工具", "Search tools"))
                .font(ui::BODY)
                .color(theme.muted_foreground),
        );

    let left = row()
        .h_full()
        .items_center()
        .gap(8.0)
        .pl(12.0)
        .pr(12.0)
        .child(brand)
        .child(hamburger)
        .child(search);

    let center = if app.page == Page::Tool {
        let entry = app.current_tool.and_then(catalog::by_id);
        let content = entry.map_or_else(row, |entry| {
            row()
                .items_center()
                .gap(6.0)
                .child(glyph(catalog::icon(entry), 16.0, theme.muted_foreground))
                .child(
                    rune::text(catalog::name(entry, lang).to_string())
                        .font(TextStyle::new(13.0, 500.0))
                        .color(theme.muted_foreground),
                )
        });
        rune::el()
            .absolute(0.0, 0.0)
            .w_full()
            .h(TITLEBAR_HEIGHT)
            .center()
            .justify_center()
            .inert()
            .child(content)
    } else {
        rune::el().absolute(0.0, 0.0)
    };

    col()
        .key("titlebar")
        .w_full()
        .h(TITLEBAR_HEIGHT)
        .fill(theme.surface(theme.sidebar))
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
        .window_drag()
        .child(center)
        .child(
            row()
                .h_full()
                .items_center()
                .child(left)
                .child(rune::el().grow(1.0).h_full())
                .child(rune::el().w(trailing).h_full()),
        )
}
