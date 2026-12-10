//! 命令面板（Ctrl+P）：工具、页面、设置与操作的统一入口。

use rune::{Cx, El, ScrollSpec, TextStyle, col, row};
use rune_kit::{Kit, ScrollBar as _, TextInput};

use crate::app::QraftApp;
use crate::i18n::bi;
use crate::theme::Theme;
use crate::ui::search::{self, collect_hits, handle_list_key, run_hit};
use crate::ui::{self, glyph};

pub fn render(app: &QraftApp, theme: &Theme, kit: &Kit, cx: &Cx<QraftApp>) -> El {
    let lang = app.lang;
    let (window_width, window_height) = cx.window_size();
    let width = (window_width - 32.0).min(640.0);
    let height = (window_height - 32.0).min(480.0);

    let scrim = rune::el()
        .key("palette-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(ui::scrim(theme))
        .on_press(|app: &mut QraftApp| app.close_overlay());

    let query = app.palette_query.text.clone();
    let hits = collect_hits(app, &query, true);

    let input = TextInput::new(&app.palette_query)
        .width(None)
        .placeholder(bi(lang, "输入命令或搜索工具", "Type a command or search tools").to_string())
        .leading_icon(&crate::catalog::icons::Search)
        .on_edit(|app: &mut QraftApp| &mut app.palette_query)
        .on_change(|app: &mut QraftApp, _tx| app.palette_selected = None)
        .on_key(|app: &mut QraftApp, event, _tx| handle_list_key(app, event, false))
        .build(kit);

    let mut list = col().w_full().gap(1.0);
    if hits.is_empty() {
        list = list.child(
            col().w_full().h(140.0).center().child(
                rune::text(bi(lang, "没有匹配的命令", "No matching commands"))
                    .font(ui::BODY)
                    .color(theme.muted_foreground),
            ),
        );
    }
    for (index, hit) in hits.iter().take(12).enumerate() {
        let selected = app.palette_selected == Some(index);
        let mut row = row()
            .key(format!("palette-{index}"))
            .role("button")
            .label(hit.label.clone())
            .focusable(true)
            .w_full()
            .min_h(34.0)
            .items_center()
            .gap(10.0)
            .px(10.0)
            .radius(6.0)
            .cursor(rune::Cursor::Pointer)
            .child(glyph(hit.icon, 15.0, theme.muted_foreground))
            .child(
                rune::text(hit.label.clone())
                    .font(ui::BODY)
                    .color(theme.foreground)
                    .grow(1.0)
                    .truncate(),
            )
            .child(
                rune::text(hit.hint.clone())
                    .font(ui::SMALL)
                    .color(theme.muted_foreground),
            );
        if selected {
            row = row.fill(ui::active_fill(theme));
        }
        let action = hit.action;
        list = list.child(ui::interactive_row(row, theme, 6.0).on_press(
            move |app: &mut QraftApp| {
                run_hit(app, action);
            },
        ));
    }

    let mut surface = col()
        .key("palette")
        .w(width)
        .h(height)
        .radius(12.0)
        .fill(theme.popover)
        .border(1.0, theme.border);
    for shadow in Theme::palette_shadow() {
        surface = surface.box_shadow(shadow);
    }
    let surface = surface
        .on_press(|_: &mut QraftApp| {})
        .child(
            col()
                .w_full()
                .gap(6.0)
                .px(12.0)
                .pt(12.0)
                .pb(8.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
                .child(input)
                .child(
                    rune::text(bi(
                        lang,
                        "↑↓ 选择 · Enter 执行 · Esc 关闭",
                        "↑↓ select · Enter run · Esc close",
                    ))
                    .font(TextStyle::new(10.5, 400.0))
                    .color(theme.muted_foreground),
                ),
        )
        .child(
            col()
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .padding(8.0)
                .scroll(ScrollSpec::default())
                .child(list)
                .scroll_bar(kit),
        );

    let _ = search::default_hits(app);
    col()
        .key("palette-overlay")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .child(scrim)
        .child(surface)
}
