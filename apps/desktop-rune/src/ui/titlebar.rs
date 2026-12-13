//! 32px 自绘标题栏：品牌、当前工具标题与窗控留白。
//!
//! 与 GPUI 版一致：标题栏只放品牌与居中工具名；侧栏开关与搜索框在侧栏
//! 52px 头部（见 `ui/sidebar.rs`）。中段标题绝对居中；Windows 窗控由 rune
//! 绘制，视图用 `chrome_insets` 让位。

use rune::{Cx, El, TextStyle, col, row};

use crate::app::{Page, QraftApp};
use crate::catalog;
use crate::catalog::icons;
use crate::theme::Theme;
use crate::ui::{CAPTION_INSET, TITLEBAR_HEIGHT, glyph};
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
                .font(TextStyle::new(12.0, 500.0))
                .color(theme.foreground),
        );

    let center = if app.page == Page::Tool {
        let entry = app.current_tool.and_then(catalog::by_id);
        let content = entry.map_or_else(row, |entry| {
            row()
                .items_center()
                .gap(8.0)
                .px(4.0)
                .child(glyph(catalog::icon(entry), 16.0, theme.muted_foreground))
                .child(
                    rune::text(catalog::name(entry, lang).to_string())
                        .font(TextStyle::new(13.0, 400.0))
                        .color(theme.muted_foreground)
                        .truncate(),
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

    let popout_label = crate::i18n::bi(app.lang, "在新窗口打开", "Open in new window");
    let popout = if app.page == Page::Tool && !app.popout {
        rune::el()
            .key("titlebar-popout")
            .role("button")
            .label(popout_label)
            .help(popout_label.to_string())
            .focusable(true)
            .press_on_return()
            .size(26.0, 24.0)
            .center()
            .radius(4.0)
            .hover(theme.foreground.alpha(0.08))
            .on_press(|app: &mut QraftApp| {
                if let Some(tool_id) = app.current_tool {
                    app.open_popout(tool_id);
                }
            })
            .child(glyph(&icons::ExternalLink, 13.0, theme.muted_foreground))
    } else {
        rune::el()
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
                .child(
                    row()
                        .h_full()
                        .items_center()
                        .gap(6.0)
                        .pl(12.0)
                        .pr(8.0)
                        .child(brand),
                )
                .child(rune::el().grow(1.0).h_full())
                .child(popout)
                .child(rune::el().w(trailing).h_full()),
        )
}
