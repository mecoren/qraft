//! 编辑器本地历史弹窗：列出覆盖保存前快照，支持恢复、对比与清空。
//!
//! 状态在 `EditorWorkspace::history`，本模块只渲染与转发动作。

use rune::{Curve, Easing, El, ScrollSpec, Transition, col, row};
use rune_kit::{Kit, ScrollBar as _};

use crate::app::QraftApp;
use crate::catalog::icons;
use crate::i18n::{Lang, bi};
use crate::theme::Theme;
use crate::ui::{self, glyph};

/// 渲染历史弹窗；未打开时返回 `None`。
pub fn render(app: &QraftApp, theme: &Theme, kit: &Kit, lang: Lang) -> Option<El> {
    let dialog = app.editor.history.as_ref()?;
    let name = dialog.path.file_name().map_or_else(
        || dialog.path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let has_selection = dialog.selected.is_some();
    let has_items = !dialog.items.is_empty();
    let confirm_clear = dialog.confirm_clear;

    let mut list = col().w_full().gap(2.0);
    if dialog.items.is_empty() {
        list = list.child(
            col()
                .w_full()
                .py(26.0)
                .center()
                .gap(8.0)
                .child(ui::icon_box(
                    &icons::Clock,
                    32.0,
                    16.0,
                    theme.surface_2,
                    theme.ink_3,
                ))
                .child(
                    rune::text(bi(
                        lang,
                        "暂无历史版本（保存覆盖后会自动记录）",
                        "No history yet (saving over the file records versions)",
                    ))
                    .font(ui::small())
                    .color(theme.muted_foreground),
                ),
        );
    } else {
        for (index, item) in dialog.items.iter().enumerate() {
            let selected = dialog.selected.as_deref() == Some(item.id.as_str());
            let id = item.id.clone();
            let time = crate::tools::editor::format_history_time(item.saved_at_ms);
            let size = crate::tools::media::format_bytes(item.original_bytes);
            let nth = dialog.items.len() - index;
            let mut row_el = row()
                .key(format!("history-item-{index}"))
                .role("button")
                .label(format!("{time} #{nth}"))
                .focusable(true)
                .press_on_return()
                .w_full()
                .min_h(44.0)
                .items_center()
                .justify_between()
                .gap(10.0)
                .px(10.0)
                .py(6.0)
                .radius(6.0)
                .cursor(rune::Cursor::Pointer)
                .child(
                    col().min_w(0.0).gap(2.0).child(
                        rune::text(time)
                            .font(ui::small_medium())
                            .color(theme.foreground)
                            .truncate(),
                    ),
                )
                .child(
                    rune::text(format!("{size} · #{nth}"))
                        .font(ui::small())
                        .color(theme.muted_foreground),
                );
            if selected {
                row_el = row_el
                    .fill(ui::active_fill(theme))
                    .border_sides([0.0, 0.0, 0.0, 2.0], theme.primary);
            } else {
                row_el = ui::interactive_row(row_el, theme, 5.0);
            }
            list = list.child(row_el.on_press(move |app: &mut QraftApp| {
                crate::tools::editor::select_history(app, id.clone());
            }));
        }
    }
    let list_scroll = col()
        .w_full()
        .max_h(260.0)
        .padding(4.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .child(list)
        .scroll_bar_styled(ui::scroll_style(kit, theme))
        .border(1.0, theme.input)
        .radius(8.0);

    let clear_enabled = has_items;
    let clear = row()
        .key("history-clear")
        .role("button")
        .label(if confirm_clear {
            bi(lang, "确认清空？", "Confirm clear?").to_string()
        } else {
            bi(lang, "清空历史", "Clear history").to_string()
        })
        .focusable(clear_enabled)
        .press_on_return()
        .h(28.0)
        .px(10.0)
        .items_center()
        .radius(6.0)
        .child(glyph(
            &icons::Trash2,
            12.0,
            if confirm_clear {
                theme.destructive
            } else {
                theme.muted_foreground
            },
        ))
        .child(
            rune::text(if confirm_clear {
                bi(lang, "确认清空？", "Confirm clear?")
            } else {
                bi(lang, "清空历史", "Clear history")
            })
            .font(ui::small_medium())
            .color(if confirm_clear {
                theme.destructive
            } else {
                theme.muted_foreground
            }),
        );
    let clear = if clear_enabled {
        clear
            .cursor(rune::Cursor::Pointer)
            .hover(ui::hover_fill(theme))
            .press(ui::press_fill(theme))
            .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
            .on_press(|app: &mut QraftApp| crate::tools::editor::request_clear_history(app))
    } else {
        clear.opacity(0.45)
    };

    let cancel = dialog_button(
        "history-cancel",
        bi(lang, "取消", "Cancel"),
        false,
        true,
        theme,
        crate::tools::editor::close_history,
    );
    let compare = dialog_button(
        "history-compare",
        bi(lang, "对比当前", "Compare with current"),
        !has_selection,
        false,
        theme,
        crate::tools::editor::compare_history,
    );
    let restore = dialog_button(
        "history-restore",
        bi(lang, "恢复内容", "Restore"),
        !has_selection,
        false,
        theme,
        crate::tools::editor::restore_history,
    );

    let count = dialog.items.len();
    let summary = if lang.is_zh() {
        format!("{name} · 共 {count} 个版本")
    } else {
        format!("{name} · {count} versions")
    };
    let body = col()
        .w_full()
        .gap(10.0)
        .child(
            rune::text(summary)
                .font(ui::small())
                .color(theme.muted_foreground)
                .wrap(),
        )
        .child(list_scroll)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .gap(8.0)
                .child(clear)
                .child(
                    row()
                        .items_center()
                        .gap(6.0)
                        .child(cancel)
                        .child(compare)
                        .child(restore),
                ),
        );

    let scrim = rune::el()
        .key("editor-history-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(ui::scrim(theme))
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.167, Easing::LINEAR),
            Curve::tween(0.167, Easing::LINEAR),
        )
        .on_press(|app: &mut QraftApp| crate::tools::editor::close_history(app));
    let surface = col()
        .key("editor-history-modal")
        .w(520.0)
        .radius(14.0)
        .fill(theme.background)
        .border(1.0, theme.border)
        .box_shadow(theme.overlay_shadow())
        .transition(Transition::scale(0.96).combined(Transition::opacity()))
        .transition_motion(
            Curve::tween(0.25, Easing::cubic(0.0, 0.0, 0.0, 1.0)),
            Curve::tween(0.167, Easing::cubic(0.0, 0.0, 0.0, 1.0)),
        )
        .transition_opacity_motion(
            Curve::tween(0.083, Easing::LINEAR),
            Curve::tween(0.1, Easing::LINEAR),
        )
        .on_press(|_: &mut QraftApp| {})
        .child(
            row()
                .w_full()
                .h(44.0)
                .items_center()
                .justify_between()
                .px(16.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
                .child(
                    rune::text(bi(lang, "历史版本", "File history"))
                        .font(ui::body_medium())
                        .color(theme.foreground),
                )
                .child(
                    rune::el()
                        .key("editor-history-close")
                        .role("button")
                        .label(bi(lang, "关闭", "Close"))
                        .focusable(true)
                        .press_on_return()
                        .help(bi(lang, "关闭", "Close"))
                        .size(24.0, 24.0)
                        .center()
                        .radius(6.0)
                        .hover(theme.foreground.alpha(0.08))
                        .press(theme.foreground.alpha(0.14))
                        .on_press(|app: &mut QraftApp| crate::tools::editor::close_history(app))
                        .child(glyph(&icons::X, 13.0, theme.muted_foreground)),
                ),
        )
        .child(col().w_full().padding(16.0).child(body));
    Some(
        col()
            .key("editor-history-overlay")
            .role("dialog")
            .label(bi(lang, "历史版本", "File history").to_string())
            .modal(false, |app: &mut QraftApp| {
                crate::tools::editor::close_history(app);
            })
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .center()
            .child(scrim)
            .child(surface),
    )
}

fn dialog_button(
    key: &'static str,
    label: &'static str,
    disabled: bool,
    primary_action: bool,
    theme: &Theme,
    on_press: impl Fn(&mut QraftApp) + 'static,
) -> El {
    let fill = if primary_action {
        theme.primary
    } else {
        theme.muted
    };
    let ink = if primary_action {
        theme.primary_foreground
    } else {
        theme.foreground
    };
    let hover = if primary_action {
        fill.alpha(0.88)
    } else {
        ui::hover_fill(theme)
    };
    let press = if primary_action {
        fill.alpha(0.78)
    } else {
        ui::press_fill(theme)
    };
    let button = row()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(!disabled)
        .press_on_return()
        .h(28.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(fill)
        .child(rune::text(label).font(ui::small_medium()).color(ink));
    if disabled {
        button.opacity(0.45)
    } else {
        button
            .cursor(rune::Cursor::Pointer)
            .hover(hover)
            .press(press)
            .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
            .on_press(on_press)
    }
}
