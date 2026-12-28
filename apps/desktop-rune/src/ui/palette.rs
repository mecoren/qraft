//! 命令面板（Ctrl+P）：剪贴板建议、工具与操作分组入口。

use rune::{Curve, Cx, Easing, El, ScrollSpec, Transition, col, row};
use rune_kit::{Kit, ScrollBar as _, TextInput};

use crate::app::QraftApp;
use crate::i18n::bi;
use crate::theme::Theme;
use crate::ui;
use crate::ui::search::{HitKind, group_heading, handle_list_key, hit_row, palette_hits};

pub fn render(app: &QraftApp, theme: &Theme, kit: &Kit, cx: &Cx<QraftApp>) -> El {
    let lang = app.lang;
    let (window_width, window_height) = cx.window_size();
    let max_width = (window_width - 32.0).max(0.0);
    let max_height = ui::overlay_max_height(window_height);
    let width = max_width.min(768.0).max(520.0_f32.min(max_width));
    let height = max_height.min(560.0).max(400.0_f32.min(max_height));

    let scrim = rune::el()
        .key("palette-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(ui::scrim(theme))
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.167, Easing::LINEAR),
            Curve::tween(0.167, Easing::LINEAR),
        )
        .on_press(|app: &mut QraftApp| app.close_overlay());

    let query = app.palette_query.text.clone();
    let hits = palette_hits(app, &query);

    let input = TextInput::new(&app.palette_query)
        .width(None)
        .label(bi(lang, "搜索命令", "Search commands").to_string())
        .placeholder(bi(lang, "搜索工具或操作…", "Search tools or commands…").to_string())
        .leading_icon(&crate::catalog::icons::Search)
        .on_edit(|app: &mut QraftApp| &mut app.palette_query)
        .on_change(|app: &mut QraftApp, _tx| app.palette_selected = None)
        .on_key(|app: &mut QraftApp, event, tx| handle_list_key(app, event, false, tx))
        .build(kit);

    let mut list = col().w_full().gap(1.0).py(4.0);
    if hits.is_empty() {
        list = list.child(
            col()
                .w_full()
                .h(160.0)
                .items_center()
                .justify_center()
                .gap(6.0)
                .child(ui::icon_box(
                    &crate::catalog::icons::Search,
                    36.0,
                    18.0,
                    theme.primary.alpha(if theme.light { 0.08 } else { 0.14 }),
                    theme.primary,
                ))
                .child(
                    rune::text(bi(lang, "没有匹配的命令", "No matching commands"))
                        .font(ui::body_medium())
                        .color(theme.foreground),
                )
                .child(
                    rune::text(bi(
                        lang,
                        "试试工具名、动作或关键词",
                        "Try a tool name, action or keyword",
                    ))
                    .font(ui::small())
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
        .radius(14.0)
        .fill(theme.popover)
        .border(1.0, theme.border)
        .transition(Transition::scale(0.96).combined(Transition::opacity()))
        .transition_motion(
            Curve::tween(0.25, Easing::cubic(0.0, 0.0, 0.0, 1.0)),
            Curve::tween(0.167, Easing::cubic(0.0, 0.0, 0.0, 1.0)),
        )
        .transition_opacity_motion(
            Curve::tween(0.083, Easing::LINEAR),
            Curve::tween(0.1, Easing::LINEAR),
        );
    for shadow in theme.palette_shadow() {
        surface = surface.box_shadow(shadow);
    }
    let surface = surface
        .on_press(|_: &mut QraftApp| {})
        .child(
            col()
                .w_full()
                .h(48.0)
                .justify_center()
                .px(12.0)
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
                .scroll_edge_fade(16.0)
                .child(list)
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        )
        .child(
            row()
                .w_full()
                .shrink()
                .items_center()
                .gap(8.0)
                .px(16.0)
                .py(8.0)
                .border_sides([1.0, 0.0, 0.0, 0.0], theme.border)
                .child(ui::keycap("↑", theme))
                .child(ui::keycap("↓", theme))
                .child(
                    rune::text(bi(lang, "导航", "Navigate"))
                        .font(ui::small())
                        .color(theme.muted_foreground),
                )
                .child(ui::keycap("Enter", theme))
                .child(
                    rune::text(bi(lang, "确认", "Confirm"))
                        .font(ui::small())
                        .color(theme.muted_foreground),
                )
                .child(ui::keycap("Esc", theme))
                .child(
                    rune::text(bi(lang, "关闭", "Close"))
                        .font(ui::small())
                        .color(theme.muted_foreground),
                )
                .child(rune::el().grow(1.0))
                .child(
                    rune::text(if lang.is_zh() {
                        format!("{} 条结果", hits.len())
                    } else {
                        format!("{} results", hits.len())
                    })
                    .font(ui::small())
                    .color(theme.muted_foreground),
                ),
        );

    col()
        .key("palette-overlay")
        .role("dialog")
        .label(bi(lang, "命令面板", "Command palette").to_string())
        .modal(false, |app: &mut QraftApp| app.close_overlay())
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .pt(ui::TITLEBAR_HEIGHT)
        .center()
        .child(scrim)
        .child(surface)
}
