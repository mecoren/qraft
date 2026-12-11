//! 命令面板（Ctrl+P）：剪贴板建议、工具与操作分组入口。

use rune::{Cx, El, ScrollSpec, TextStyle, col, row};
use rune_kit::{Kit, ScrollBar as _, TextInput};

use crate::app::QraftApp;
use crate::i18n::bi;
use crate::theme::Theme;
use crate::ui;
use crate::ui::search::{HitKind, group_heading, handle_list_key, hit_row, palette_hits};

pub fn render(app: &QraftApp, theme: &Theme, kit: &Kit, cx: &Cx<QraftApp>) -> El {
    let lang = app.lang;
    let (window_width, window_height) = cx.window_size();
    let width = (window_width - 32.0).min(768.0);
    let height = (window_height - 32.0).min(560.0);

    let scrim = rune::el()
        .key("palette-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(ui::scrim(theme))
        .on_press(|app: &mut QraftApp| app.close_overlay());

    let query = app.palette_query.text.clone();
    let hits = palette_hits(app, &query);

    let input = TextInput::new(&app.palette_query)
        .width(None)
        .placeholder(bi(lang, "搜索工具或操作…", "Search tools or commands…").to_string())
        .leading_icon(&crate::catalog::icons::Search)
        .on_edit(|app: &mut QraftApp| &mut app.palette_query)
        .on_change(|app: &mut QraftApp, _tx| app.palette_selected = None)
        .on_key(|app: &mut QraftApp, event, _tx| handle_list_key(app, event, false))
        .build(kit);

    let mut list = col().w_full().gap(1.0).py(4.0);
    if hits.is_empty() {
        list = list.child(
            col().w_full().h(140.0).center().child(
                rune::text(bi(lang, "没有匹配的命令", "No matching commands"))
                    .font(ui::BODY)
                    .color(theme.muted_foreground),
            ),
        );
    } else {
        let mut current: Option<HitKind> = None;
        for (index, hit) in hits.iter().take(60).enumerate() {
            if current != Some(hit.kind) {
                current = Some(hit.kind);
                list = list.child(
                    row()
                        .w_full()
                        .px(8.0)
                        .child(group_heading(hit.kind.label(lang), theme)),
                );
            }
            list = list.child(hit_row(
                hit,
                index,
                app.palette_selected == Some(index),
                theme,
            ));
        }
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
                .px(12.0)
                .py(10.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
                .child(input),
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
        )
        .child(
            row()
                .w_full()
                .h(34.0)
                .shrink()
                .items_center()
                .gap(6.0)
                .px(12.0)
                .border_sides([1.0, 0.0, 0.0, 0.0], theme.border)
                .child(ui::keycap("↑", theme))
                .child(ui::keycap("↓", theme))
                .child(
                    rune::text(bi(lang, "导航", "Navigate"))
                        .font(TextStyle::new(10.5, 400.0))
                        .color(theme.muted_foreground),
                )
                .child(ui::keycap("Enter", theme))
                .child(
                    rune::text(bi(lang, "确认", "Confirm"))
                        .font(TextStyle::new(10.5, 400.0))
                        .color(theme.muted_foreground),
                )
                .child(ui::keycap("Esc", theme))
                .child(
                    rune::text(bi(lang, "关闭", "Close"))
                        .font(TextStyle::new(10.5, 400.0))
                        .color(theme.muted_foreground),
                )
                .child(rune::el().grow(1.0))
                .child(
                    rune::text(if lang.is_zh() {
                        format!("{} 条结果", hits.len())
                    } else {
                        format!("{} results", hits.len())
                    })
                    .font(TextStyle::new(10.5, 400.0))
                    .color(theme.muted_foreground),
                ),
        );

    col()
        .key("palette-overlay")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .child(scrim)
        .child(surface)
}
