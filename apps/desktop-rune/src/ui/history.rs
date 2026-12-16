//! 历史页：按时间倒序展示 `history.jsonl`，支持键盘选择与回到工具。
//!
//! 行数据在进入页面时读取一次（`QraftApp::refresh_history`），渲染不再读盘；
//! 行高 56、单条摘要等宽截断，布局对齐 GPUI `ui/history.rs`。

use rune::{El, ScrollSpec, TextStyle, col, row};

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
        let mut button = row()
            .key("history-clear")
            .role("button")
            .label(bi(lang, "清空历史", "Clear history").to_string())
            .focusable(enabled)
            .press_on_return()
            .h(26.0)
            .items_center()
            .gap(4.0)
            .px(6.0)
            .radius(4.0)
            .child(glyph(&icons::Trash2, 14.0, theme.muted_foreground))
            .child(
                rune::text(bi(lang, "清空历史", "Clear history"))
                    .font(TextStyle::new(12.0, 500.0))
                    .color(theme.muted_foreground),
            );
        if enabled {
            button = button
                .cursor(rune::Cursor::Pointer)
                .hover(theme.accent)
                .press(theme.accent_foreground.alpha(0.12))
                .on_press(|app: &mut QraftApp| {
                    crate::prefs::clear_history();
                    app.history_rows.clear();
                    app.history_selected = 0;
                    app.history_confirm = false;
                });
        } else {
            button = button.opacity(0.5);
        }
        button
    };

    let header = row()
        .w_full()
        .h(40.0)
        .shrink()
        .items_center()
        .justify_between()
        .px(16.0)
        .py(8.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
        .child(
            rune::text(bi(lang, "历史记录", "History"))
                .font(TextStyle::new(14.0, 600.0))
                .color(theme.foreground),
        )
        .child(clear);

    if rows.is_empty() {
        return col()
            .key("history-page")
            .on_key(handle_key)
            .grow(1.0)
            .min_h(0.0)
            .min_w(0.0)
            .w_full()
            .child(header)
            .child(
                col().grow(1.0).min_h(0.0).w_full().center().child(
                    rune::text(bi(lang, "暂无历史记录", "No history yet"))
                        .font(ui::body())
                        .color(theme.muted_foreground),
                ),
            );
    }

    let mut list = col().w_full().px(8.0).py(4.0);
    for (index, record) in rows.iter().enumerate() {
        let Some(entry) = catalog::by_id(&record.tool_id) else {
            continue;
        };
        let selected = index == app.history_selected;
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
            .w_full()
            .h(56.0)
            .items_center()
            .gap(2.0)
            .px(16.0)
            .radius(6.0)
            .cursor(rune::Cursor::Pointer)
            .on_press(move |app: &mut QraftApp| app.open_tool(entry.id))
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
                                rune::text(record.tool_id.clone())
                                    .font(TextStyle::new(13.0, 500.0))
                                    .color(theme.foreground),
                            )
                            .child(
                                rune::text(relative_time(app.lang, record.timestamp))
                                    .font(TextStyle::new(12.0, 400.0))
                                    .color(theme.muted_foreground),
                            ),
                    )
                    .child(
                        rune::text(if record.input_summary.is_empty() {
                            bi(lang, "(空输入)", "(empty input)").to_string()
                        } else {
                            record.input_summary.clone()
                        })
                        .font(TextStyle::new(12.0, 400.0).mono())
                        .color(theme.muted_foreground)
                        .truncate(),
                    ),
            );
        if selected {
            item = item.fill(theme.primary.alpha(0.1));
        } else {
            item = item.hover(theme.accent).press(theme.foreground.alpha(0.06));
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
                .child(list)
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        )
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
