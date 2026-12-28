//! 历史页：按时间倒序展示 `history.jsonl`，支持键盘选择与回到工具。
//!
//! 行数据在进入页面时读取一次（`QraftApp::refresh_history`），渲染不再读盘；
//! 行高 56、单条摘要等宽截断，布局对齐 GPUI `ui/history.rs`。

use rune::{El, ScrollSpec, col, row};

use crate::app::{Page, QraftApp};
use crate::catalog::{self, icons};
use crate::i18n::{Lang, bi};
use crate::theme::Theme;
use crate::ui::{self, glyph};
use rune_kit::{Kit, ScrollBar as _};

pub fn render_page(app: &QraftApp, theme: &Theme, kit: &Kit) -> El {
    let lang = app.lang;
    let rows = &app.history_rows;

    let clear = {
        let enabled = !rows.is_empty();
        let confirming = enabled && app.history_confirm;
        let label = if confirming {
            bi(lang, "确认清空", "Confirm clear")
        } else {
            bi(lang, "清空历史", "Clear history")
        };
        let mut button = row()
            .key("history-clear")
            .role("button")
            .label(label.to_string())
            .focusable(enabled)
            .press_on_return()
            .h(26.0)
            .items_center()
            .gap(4.0)
            .px(6.0)
            .radius(6.0)
            .child(glyph(
                &icons::Trash2,
                14.0,
                if confirming {
                    theme.destructive
                } else {
                    theme.ink_3
                },
            ))
            .child(rune::text(label).font(ui::label()).color(if confirming {
                theme.destructive
            } else {
                theme.ink_2
            }));
        if enabled {
            if confirming {
                button = button.fill(theme.destructive.alpha(0.12));
            }
            button = button
                .cursor(rune::Cursor::Pointer)
                .hover(ui::hover_fill(theme))
                .press(ui::press_fill(theme))
                .on_press(|app: &mut QraftApp| {
                    if confirm_clear_history(app) {
                        crate::prefs::clear_history();
                        app.notify_info(
                            bi(app.lang, "历史已清空", "History cleared").to_string(),
                            bi(app.lang, "history.jsonl 已删除", "history.jsonl removed")
                                .to_string(),
                        );
                    }
                });
        } else {
            button = button.opacity(0.5);
        }
        button
    };

    let header = row()
        .w_full()
        .h(68.0)
        .shrink()
        .items_center()
        .justify_between()
        .px(16.0)
        .py(8.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
        .child(ui::page_header(
            &icons::Clock,
            bi(lang, "历史记录", "History"),
            bi(lang, "最近执行记录", "Recent runs"),
            theme,
        ))
        .child(clear);

    if rows.is_empty() {
        let browse = rune::el()
            .key("history-empty-browse")
            .role("button")
            .label(bi(lang, "浏览所有工具", "Browse all tools").to_string())
            .focusable(true)
            .press_on_return()
            .h(28.0)
            .px(12.0)
            .center()
            .radius(6.0)
            .fill(theme.primary)
            .cursor(rune::Cursor::Pointer)
            .hover(theme.primary.alpha(0.88))
            .press(theme.primary.alpha(0.78))
            .on_press(|app: &mut QraftApp| app.open_page(Page::Welcome))
            .child(
                rune::text(bi(lang, "浏览所有工具", "Browse all tools"))
                    .font(ui::small_medium())
                    .color(theme.primary_foreground),
            );
        return col()
            .key("history-page")
            .on_key(handle_key)
            .grow(1.0)
            .min_h(0.0)
            .min_w(0.0)
            .w_full()
            .child(header)
            .child(
                col()
                    .grow(1.0)
                    .min_h(0.0)
                    .w_full()
                    .items_center()
                    .justify_center()
                    .gap(10.0)
                    .child(ui::icon_box(
                        &icons::Clock,
                        44.0,
                        21.0,
                        theme.primary.alpha(if theme.light { 0.08 } else { 0.14 }),
                        theme.primary,
                    ))
                    .child(
                        rune::text(bi(lang, "暂无历史记录", "No history yet"))
                            .font(ui::body_medium())
                            .color(theme.foreground),
                    )
                    .child(
                        rune::text(bi(
                            lang,
                            "执行任一工具后，最近记录会显示在这里",
                            "Run any tool and its recent entries will show up here",
                        ))
                        .font(ui::small())
                        .color(theme.muted_foreground),
                    )
                    .child(
                        row().items_center().gap(8.0).child(browse).child(
                            rune::el()
                                .key("history-empty-palette")
                                .role("button")
                                .label(bi(lang, "打开命令面板", "Open command palette").to_string())
                                .focusable(true)
                                .press_on_return()
                                .h(28.0)
                                .px(12.0)
                                .center()
                                .radius(6.0)
                                .fill(theme.muted)
                                .cursor(rune::Cursor::Pointer)
                                .hover(ui::hover_fill(theme))
                                .press(ui::press_fill(theme))
                                .on_press(|app: &mut QraftApp| {
                                    app.open_overlay(crate::app::Overlay::Palette);
                                })
                                .child(
                                    rune::text(bi(lang, "打开命令面板", "Open command palette"))
                                        .font(ui::small_medium())
                                        .color(theme.foreground),
                                ),
                        ),
                    ),
            );
    }

    let mut list = col().w_full().max_w(1120.0).px(16.0).py(8.0).gap(2.0);
    for (index, record) in rows.iter().enumerate() {
        let Some(entry) = catalog::by_id(&record.tool_id) else {
            continue;
        };
        let selected = index == app.history_selected;
        let timestamp = record.timestamp;
        let mut item = row()
            .key(format!("history-row-{}", record.timestamp))
            .role("button")
            .label(format!(
                "{} {}",
                catalog::name(entry, lang),
                record.input_summary
            ))
            .focusable(true)
            .press_on_return()
            .checked(selected)
            .w_full()
            .h(64.0)
            .items_center()
            .gap(10.0)
            .px(8.0)
            .radius(7.0)
            .cursor(rune::Cursor::Pointer)
            .on_press(move |app: &mut QraftApp| app.open_tool(entry.id))
            .on_secondary_press(move |app: &mut QraftApp, press, _tx| {
                app.history_menu = Some((timestamp, press));
            })
            .child(ui::icon_box(
                catalog::icon(entry),
                28.0,
                15.0,
                theme.surface_2,
                theme.ink_2,
            ))
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .gap(6.0)
                            .child(
                                rune::text(catalog::name(entry, lang).to_string())
                                    .font(ui::title())
                                    .color(theme.foreground)
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .truncate(),
                            )
                            .child(
                                rune::text(relative_time(app.lang, record.timestamp))
                                    .font(ui::small())
                                    .color(theme.ink_3),
                            )
                            .child(if record.duration_ms > 0 {
                                rune::text(format!("{} ms", record.duration_ms))
                                    .font(ui::small())
                                    .color(theme.ink_3)
                            } else {
                                rune::text(String::new())
                            }),
                    )
                    .child({
                        let summary = if record.input_summary.is_empty() {
                            bi(lang, "(空输入)", "(empty input)").to_string()
                        } else {
                            record.input_summary.clone()
                        };
                        let tooltip = summary.clone();
                        rune::text(summary)
                            .font(ui::subtitle())
                            .color(theme.ink_2)
                            .truncate()
                            .help_when_truncated(tooltip)
                    })
                    .child(
                        rune::text(if record.output_summary.is_empty() {
                            bi(lang, "→ (无输出)", "→ (no output)").to_string()
                        } else {
                            format!("→ {}", record.output_summary)
                        })
                        .font(ui::small())
                        .color(theme.ink_3)
                        .truncate()
                        .help_when_truncated(record.output_summary.clone()),
                    ),
            );
        if selected {
            item = item
                .fill(ui::active_fill(theme))
                .border_sides([0.0, 0.0, 0.0, 2.0], theme.primary)
                .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0));
        } else {
            item = item
                .hover(ui::hover_fill(theme))
                .press(ui::press_fill(theme))
                .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0));
        }
        list = list.child(item);
    }

    col()
        .key("history-page")
        .on_key(handle_key)
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .w_full()
        .child(header)
        .child(
            col()
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(20.0)
                .child(col().w_full().items_center().child(list))
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        )
}

/// 清空历史的二段确认：首次只武装确认态，再次调用才清空内存列表并返回 `true`。
/// 调用方在返回 `true` 时负责删除持久化的 history.jsonl 与提示。
pub fn confirm_clear_history(app: &mut QraftApp) -> bool {
    if !app.prefs.confirm_clear_history || app.history_confirm {
        app.history_rows.clear();
        app.history_selected = 0;
        app.history_confirm = false;
        true
    } else {
        app.history_confirm = true;
        false
    }
}

/// 历史页方向键：Up/Down/Home/End/PageUp/PageDown 移动选中行并把焦点带给该行；
/// Enter 交给聚焦行的 `press_on_return` 激活（打开对应工具）。
pub fn handle_key(app: &mut QraftApp, event: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    if app.overlay.is_some() || app.page != Page::History || app.history_rows.is_empty() {
        return false;
    }
    let len = app.history_rows.len();
    let selected = match event.key {
        rune::Key::Up => app.history_selected.saturating_sub(1),
        rune::Key::Down => (app.history_selected + 1).min(len - 1),
        rune::Key::Home => 0,
        rune::Key::End => len - 1,
        rune::Key::PageUp => app.history_selected.saturating_sub(10),
        rune::Key::PageDown => (app.history_selected + 10).min(len - 1),
        _ => return false,
    };
    app.history_selected = selected;
    if let Some(record) = app.history_rows.get(selected) {
        tx.focus(format!("history-row-{}", record.timestamp), true);
    }
    true
}

/// 相对时间：刚刚 / N 分钟前 / N 小时前 / N 天前 / 日期。
fn relative_time(lang: Lang, timestamp_ms: u64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis() as u64);
    let delta_secs = now.saturating_sub(timestamp_ms) / 1000;
    if delta_secs < 60 {
        return bi(lang, "刚刚", "just now").to_string();
    }
    if delta_secs < 3600 {
        let minutes = delta_secs / 60;
        return if lang.is_zh() {
            format!("{minutes} 分钟前")
        } else {
            format!("{minutes}m ago")
        };
    }
    if delta_secs < 86_400 {
        let hours = delta_secs / 3600;
        return if lang.is_zh() {
            format!("{hours} 小时前")
        } else {
            format!("{hours}h ago")
        };
    }
    if delta_secs < 7 * 86_400 {
        let days = delta_secs / 86_400;
        return if lang.is_zh() {
            format!("{days} 天前")
        } else {
            format!("{days}d ago")
        };
    }
    chrono::DateTime::from_timestamp_millis(i64::try_from(timestamp_ms).unwrap_or(0))
        .map_or_else(String::new, |time| time.format("%Y-%m-%d").to_string())
}
