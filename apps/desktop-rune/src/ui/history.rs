//! 历史页：按时间倒序展示 `history.jsonl`，可回到工具或清空。

use rune::{El, ScrollSpec, TextStyle, col, row};

use crate::app::QraftApp;
use crate::catalog::{self, icons};
use crate::i18n::bi;
use crate::prefs;
use crate::theme::Theme;
use crate::ui::{self, glyph};
use rune_kit::{Kit, ScrollBar as _};

pub fn render_page(app: &QraftApp, theme: &Theme, kit: &Kit) -> El {
    let lang = app.lang;
    let rows = prefs::load_history(200);

    let mut list = col().w_full().gap(4.0);
    if rows.is_empty() {
        list = list.child(
            col().w_full().h(240.0).center().child(
                rune::text(bi(lang, "暂无历史记录", "No history yet"))
                    .font(ui::BODY)
                    .color(theme.muted_foreground),
            ),
        );
    }
    for record in &rows {
        let Some(entry) = catalog::by_id(&record.tool_id) else {
            continue;
        };
        let time = format_timestamp(record.timestamp);
        let item = row()
            .key(format!("history-{}", record.timestamp))
            .role("button")
            .label(format!(
                "{} {}",
                catalog::name(entry, lang),
                record.input_summary
            ))
            .focusable(true)
            .w_full()
            .min_h(44.0)
            .items_center()
            .gap(12.0)
            .px(12.0)
            .py(6.0)
            .radius(6.0)
            .fill(theme.card)
            .border(1.0, theme.border)
            .cursor(rune::Cursor::Pointer)
            .hover(theme.foreground.alpha(0.04))
            .on_press(move |app: &mut QraftApp| app.open_tool(entry.id))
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
                        row()
                            .items_center()
                            .gap(8.0)
                            .child(
                                rune::text(catalog::name(entry, lang).to_string())
                                    .font(ui::BODY_MEDIUM)
                                    .color(theme.foreground),
                            )
                            .child(
                                rune::text(time)
                                    .font(ui::SMALL)
                                    .color(theme.muted_foreground),
                            ),
                    )
                    .child(
                        rune::text(if record.input_summary.is_empty() {
                            bi(lang, "(空输入)", "(empty input)").to_string()
                        } else {
                            record.input_summary.clone()
                        })
                        .font(ui::SMALL)
                        .color(theme.muted_foreground)
                        .truncate(),
                    ),
            )
            .child(
                rune::text(format!("{} ms", record.duration_ms))
                    .font(TextStyle::new(10.5, 400.0))
                    .color(theme.muted_foreground),
            );
        list = list.child(item);
    }

    let clear_label = if app.history_confirm {
        bi(lang, "确认清空", "Confirm clear")
    } else {
        bi(lang, "清空历史", "Clear history")
    };
    let header = row()
        .w_full()
        .items_center()
        .justify_between()
        .gap(12.0)
        .child(
            col()
                .gap(2.0)
                .child(
                    rune::text(bi(lang, "历史记录", "History"))
                        .font(TextStyle::new(20.0, 700.0))
                        .color(theme.foreground),
                )
                .child(
                    rune::text(bi(
                        lang,
                        "每次执行都会记录一行，点击可回到工具",
                        "Every run adds a row; press one to reopen its tool",
                    ))
                    .font(ui::SMALL)
                    .color(theme.muted_foreground),
                ),
        )
        .child(
            row()
                .h(28.0)
                .items_center()
                .gap(6.0)
                .px(10.0)
                .radius(6.0)
                .fill(if app.history_confirm {
                    theme.destructive.alpha(0.12)
                } else {
                    theme.muted
                })
                .border(1.0, theme.border)
                .cursor(rune::Cursor::Pointer)
                .hover(theme.foreground.alpha(0.05))
                .on_press(|app: &mut QraftApp| {
                    if app.history_confirm {
                        prefs::clear_history();
                        app.history_confirm = false;
                        app.notify(
                            bi(app.lang, "历史已清空", "History cleared").to_string(),
                            bi(app.lang, "history.jsonl 已删除", "history.jsonl removed")
                                .to_string(),
                        );
                    } else {
                        app.history_confirm = true;
                    }
                })
                .child(glyph(
                    &icons::Trash2,
                    13.0,
                    if app.history_confirm {
                        theme.destructive
                    } else {
                        theme.muted_foreground
                    },
                ))
                .child(
                    rune::text(clear_label)
                        .font(ui::SMALL)
                        .color(if app.history_confirm {
                            theme.destructive
                        } else {
                            theme.foreground
                        }),
                ),
        );

    col()
        .key("history-page")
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
                .child(header)
                .child(list),
        )
        .scroll_bar(kit)
}

fn format_timestamp(millis: u64) -> String {
    let seconds = (millis / 1000) as i64;
    chrono::DateTime::from_timestamp(seconds, 0).map_or_else(
        || "-".to_string(),
        |utc| {
            utc.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M:%S")
                .to_string()
        },
    )
}
