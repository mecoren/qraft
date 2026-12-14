//! 大文件只读视图：扫描进度、虚拟行、搜索命中、转到行与复制。
//!
//! 行内容来自 `tools::large_file` 的单窗口缓存；`on_visible_rows` 在滚动时
//! 按锚点补载，渲染闭包只读已缓存行，不在每帧读盘。

use rune::{El, GrowthSpec, Key, ScrollSpec, TextStyle, Tx, col, row};
use rune_kit::{Kit, ScrollBar as _, TextInput};

use crate::app::QraftApp;
use crate::catalog::icons;
use crate::i18n::{Lang, bi};
use crate::theme::Theme;
use crate::tools::editor::ENCODING_OPTIONS;
use crate::tools::large_file::{self, LargeFileState};
use crate::ui::{self, glyph};

/// 渲染大文件只读视图（含自身状态栏；高度由编辑器卡片分配）。
pub fn render(
    app: &QraftApp,
    state: &LargeFileState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    height: f32,
) -> El {
    let mut root = col()
        .key("large-file-view")
        .w_full()
        .h(height.max(160.0))
        .min_h(0.0)
        .radius(0.0)
        .fill(theme.card);

    // 标题栏：文件名 + 只读徽标 + 搜索/复制动作。
    let name = app
        .editor
        .active_tab()
        .map_or_else(String::new, |tab| tab.name.clone());
    let mut header = row()
        .w_full()
        .h(26.0)
        .items_center()
        .gap(6.0)
        .px(8.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
        .child(
            rune::text(name)
                .font(ui::small_medium())
                .color(theme.foreground)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(badge(
            bi(lang, "只读", "Read-only").to_string(),
            theme.primary,
            theme.primary_foreground,
        ))
        .child(text_action_tx(
            bi(lang, "复制当前行", "Copy line"),
            state.selected_line.is_some(),
            theme,
            large_file::copy_selected,
        ))
        .child(text_action(
            bi(lang, "搜索", "Search"),
            state.search_open,
            theme,
            |app: &mut QraftApp| {
                if let Some(state) = active_state_mut(app) {
                    state.search_open = true;
                }
            },
        ));
    if state.scanning {
        header = header.child(
            badge(
                format!("{}%", state.progress),
                theme.muted,
                theme.muted_foreground,
            )
            .key("large-scan-progress"),
        );
    }
    root = root.child(header);

    if state.search_open {
        root = root.child(search_bar(state, theme, kit, lang));
    }
    if state.show_hits && !state.search_hits.is_empty() {
        root = root.child(hits_panel(state, theme, lang));
    }

    let content =
        state.error.as_ref().map_or_else(
            || {
                if state.scanning {
                    let bar_width = 240.0 * f32::from(state.progress.min(100)) / 100.0;
                    centered(
                        col()
                            .items_center()
                            .gap(10.0)
                            .child(
                                rune::text(format!(
                                    "{} {progress}%",
                                    bi(lang, "正在建立行索引", "Indexing lines"),
                                    progress = state.progress
                                ))
                                .font(ui::small())
                                .color(theme.muted_foreground),
                            )
                            .child(
                                col().w(240.0).h(6.0).radius(3.0).fill(theme.accent).child(
                                    col().w(bar_width).h(6.0).radius(3.0).fill(theme.primary),
                                ),
                            ),
                        theme,
                    )
                } else {
                    state
                        .info
                        .as_ref()
                        .map_or_else(col, |info| lines_panel(app, state, theme, kit, lang, info))
                }
            },
            |error| {
                centered(
                    rune::text(format!(
                        "{}: {error}",
                        bi(lang, "大文件索引失败", "Failed to index the large file")
                    ))
                    .font(ui::small())
                    .color(theme.destructive)
                    .wrap(),
                    theme,
                )
            },
        );

    root = root.child(content);
    root.child(footer(state, theme, kit, lang))
}

fn centered(content: El, theme: &Theme) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .fill(theme.card)
        .child(content)
}

fn badge(label: String, fill: rune::Color, ink: rune::Color) -> El {
    row().h(18.0).px(5.0).center().radius(3.0).fill(fill).child(
        rune::text(label)
            .font(TextStyle::new(10.0, 500.0))
            .color(ink),
    )
}

fn text_action(
    label: &'static str,
    active: bool,
    theme: &Theme,
    action: impl Fn(&mut QraftApp) + 'static,
) -> El {
    text_action_shell(label, active, theme).on_press(action)
}

fn text_action_tx(
    label: &'static str,
    active: bool,
    theme: &Theme,
    action: impl Fn(&mut QraftApp, &mut Tx) + 'static,
) -> El {
    text_action_shell(label, active, theme).on_press(action)
}

fn text_action_shell(label: &'static str, active: bool, theme: &Theme) -> El {
    row()
        .key(format!("large-action-{label}"))
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .h(20.0)
        .px(8.0)
        .center()
        .radius(4.0)
        .fill(if active { theme.accent } else { theme.muted })
        .cursor(rune::Cursor::Pointer)
        .child(
            rune::text(label.to_string())
                .font(TextStyle::new(11.0, 500.0))
                .color(if active {
                    theme.accent_foreground
                } else {
                    theme.foreground
                }),
        )
}

fn search_bar(state: &LargeFileState, theme: &Theme, kit: &Kit, lang: Lang) -> El {
    let input = TextInput::new(&state.search)
        .width(None)
        .height(22.0)
        .placeholder(bi(lang, "在文件中搜索", "Search in file").to_string())
        .on_edit(|app: &mut QraftApp| {
            let index = app.editor.active;
            if app
                .editor
                .tabs
                .get(index)
                .is_some_and(|tab| tab.large.is_some())
                && let Some(state) = app.editor.tabs[index].large.as_mut()
            {
                return &mut state.search;
            }
            &mut app.editor.large_input_fallback
        })
        .on_key(
            |app: &mut QraftApp, event: &rune::KeyEvent, _tx: &mut Tx| match &event.key {
                Key::Enter => {
                    large_file::start_search(app);
                    true
                }
                Key::Escape => {
                    if let Some(state) = active_state_mut(app) {
                        state.search_open = false;
                        state.show_hits = false;
                    }
                    true
                }
                _ => false,
            },
        )
        .build(kit)
        .key("large-search-input")
        .grow(1.0);

    let case =
        row()
            .key("large-search-case")
            .role("button")
            .label(bi(lang, "区分大小写", "Match case").to_string())
            .focusable(true)
            .press_on_return()
            .h(20.0)
            .px(6.0)
            .center()
            .radius(4.0)
            .fill(if state.search_case {
                theme.accent
            } else {
                theme.muted
            })
            .cursor(rune::Cursor::Pointer)
            .on_press(|app: &mut QraftApp| {
                if let Some(state) = active_state_mut(app) {
                    state.search_case = !state.search_case;
                }
            })
            .child(rune::text("Aa").font(TextStyle::new(10.5, 500.0)).color(
                if state.search_case {
                    theme.accent_foreground
                } else {
                    theme.muted_foreground
                },
            ));

    let status = if state.search_running {
        format!("{}%", state.search_progress)
    } else if !state.search_hits.is_empty() {
        format!("{} {}", state.search_hits.len(), bi(lang, "条命中", "hits"))
    } else {
        String::new()
    };

    let mut bar = row()
        .w_full()
        .h(32.0)
        .items_center()
        .gap(6.0)
        .px(8.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
        .child(input)
        .child(case)
        .child(text_action(
            bi(lang, "搜索", "Search"),
            false,
            theme,
            large_file::start_search,
        ));
    if state.search_running {
        bar = bar.child(glyph(&icons::LoaderCircle, 12.0, theme.muted_foreground));
    }
    bar.child(
        rune::text(status)
            .font(TextStyle::new(11.0, 400.0))
            .color(theme.muted_foreground),
    )
}

fn hits_panel(state: &LargeFileState, theme: &Theme, lang: Lang) -> El {
    let header = if state.search_truncated { 18.0 } else { 0.0 };
    let rows = state.search_hits.len() as f32 * 20.0;
    let height = (rows + header).min(160.0);
    let mut hits = col()
        .key("large-search-hits")
        .w_full()
        .h(height)
        .min_h(0.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
        .fill(theme.popover)
        .scroll(ScrollSpec::default());
    if state.search_truncated {
        hits = hits.child(
            row().w_full().px(8.0).py(2.0).child(
                rune::text(format!(
                    "{} {}",
                    bi(lang, "仅显示前", "Showing first"),
                    state.search_hits.len()
                ))
                .font(TextStyle::new(10.5, 400.0))
                .color(theme.muted_foreground),
            ),
        );
    }
    for hit in &state.search_hits {
        let line = hit.line;
        hits = hits.child(
            row()
                .w_full()
                .key(format!("large-hit-{line}"))
                .role("button")
                .label(format!("line {line}"))
                .focusable(true)
                .press_on_return()
                .h(20.0)
                .items_center()
                .gap(8.0)
                .px(8.0)
                .hover(theme.accent)
                .cursor(rune::Cursor::Pointer)
                .on_press(move |app: &mut QraftApp, tx: &mut Tx| jump_to(app, tx, line))
                .child(
                    row().w(48.0).justify_end().child(
                        rune::text(line.to_string())
                            .font(TextStyle::new(10.5, 400.0).mono())
                            .color(theme.muted_foreground),
                    ),
                )
                .child(
                    rune::text(hit.preview.clone())
                        .font(TextStyle::new(11.0, 400.0).mono())
                        .color(theme.foreground)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                ),
        );
    }
    hits
}

fn lines_panel(
    app: &QraftApp,
    state: &LargeFileState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    info: &qraft_runtime::media::large_file::LargeFileInfo,
) -> El {
    let group = large_file::row_group(info.line_count);
    let count = large_file::row_count(info.line_count, group);
    let group_usize = usize::try_from(group).unwrap_or(1);
    let tab_index = app.editor.active;
    let theme_copy = *theme;
    let selected = state.selected_line;
    let mono = ui::body().mono();
    let version = (
        app.editor.active_tab().map_or(0, |tab| tab.id),
        group,
        info.line_count,
    );
    let list = col()
        .key("large-file-rows")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows(
            count,
            large_file::ROW_HEIGHT,
            |_: &QraftApp, index| std::borrow::Cow::Owned(format!("large-line-{index}")),
            move |app: &QraftApp, index| {
                let line = index as u64 * group + 1;
                let source0 = index.saturating_mul(group_usize);
                let state = app
                    .editor
                    .tabs
                    .get(tab_index)
                    .and_then(|tab| tab.large.as_ref());
                let text = state
                    .and_then(|state| state.line(source0))
                    .map_or_else(String::new, ToString::to_string);
                let truncated = state.is_some_and(|state| state.truncated_at(source0));
                let is_selected = selected.is_some_and(|sel| sel >= line && sel < line + group);
                let mut line_row = row()
                    .key(format!("large-row-{index}"))
                    .w_full()
                    .h(large_file::ROW_HEIGHT)
                    .items_center()
                    .hover(theme_copy.accent.alpha(0.5))
                    .cursor(rune::Cursor::Pointer)
                    .on_press(move |app: &mut QraftApp| {
                        if let Some(state) = active_state_mut(app) {
                            state.selected_line = Some(line);
                        }
                    });
                if is_selected {
                    line_row = line_row.fill(theme_copy.accent);
                }
                line_row = line_row.child(
                    row().w(56.0).pr(8.0).justify_end().child(
                        rune::text(if group > 1 {
                            format!("{line}+{}", group - 1)
                        } else {
                            line.to_string()
                        })
                        .font(TextStyle::new(11.0, 400.0).mono())
                        .color(theme_copy.muted_foreground),
                    ),
                );
                line_row = line_row.child(
                    rune::text(text)
                        .font(mono)
                        .color(theme_copy.foreground)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                );
                if truncated {
                    line_row = line_row.child(
                        rune::text(bi(lang, "已截断", "truncated"))
                            .font(TextStyle::new(10.0, 400.0))
                            .color(theme_copy.muted_foreground)
                            .pr(6.0),
                    );
                }
                line_row
            },
        )
        .virtual_rows_version(version)
        .virtual_overscan(1.0, 0.5)
        .on_visible_rows(|app: &mut QraftApp, range| large_file::ensure_window(app, range));

    let scroll = col()
        .key("large-file-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(list)
        .scroll_bar(kit);
    col().w_full().grow(1.0).min_h(0.0).child(scroll)
}

fn footer(state: &LargeFileState, theme: &Theme, kit: &Kit, lang: Lang) -> El {
    let mut status = row()
        .w_full()
        .h(24.0)
        .items_center()
        .gap(10.0)
        .px(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.input);
    if let Some(line) = state.selected_line {
        status = status.child(
            rune::text(format!("{} {line}", bi(lang, "第", "line")))
                .font(TextStyle::new(10.5, 400.0))
                .color(theme.foreground),
        );
    }
    status = status.child(rune::el().grow(1.0));
    let goto = TextInput::new(&state.goto)
        .width(Some(72.0))
        .height(20.0)
        .placeholder(bi(lang, "行号", "Line").to_string())
        .on_edit(|app: &mut QraftApp| {
            let index = app.editor.active;
            if app
                .editor
                .tabs
                .get(index)
                .is_some_and(|tab| tab.large.is_some())
                && let Some(state) = app.editor.tabs[index].large.as_mut()
            {
                return &mut state.goto;
            }
            &mut app.editor.large_input_fallback
        })
        .on_key(
            |app: &mut QraftApp, event: &rune::KeyEvent, tx: &mut Tx| match &event.key {
                Key::Enter => {
                    let line = active_state(app)
                        .and_then(|state| state.goto.text.trim().parse::<u64>().ok());
                    if let Some(line) = line {
                        jump_to(app, tx, line);
                    }
                    true
                }
                _ => false,
            },
        )
        .build(kit)
        .key("large-goto-input");
    status = status.child(goto).child(text_action_tx(
        bi(lang, "转到", "Go"),
        false,
        theme,
        |app: &mut QraftApp, tx: &mut Tx| {
            let line =
                active_state(app).and_then(|state| state.goto.text.trim().parse::<u64>().ok());
            if let Some(line) = line {
                jump_to(app, tx, line);
            }
        },
    ));
    if let Some(info) = state.info.as_ref() {
        for (id, zh, en) in ENCODING_OPTIONS {
            if *id == info.encoding {
                status = status.child(
                    rune::text(bi(lang, zh, en))
                        .font(TextStyle::new(10.5, 400.0))
                        .color(theme.muted_foreground),
                );
                break;
            }
        }
        status = status.child(
            rune::text(info.eol.to_uppercase())
                .font(TextStyle::new(10.5, 400.0))
                .color(theme.muted_foreground),
        );
        status = status.child(
            rune::text(format!("{} {}", info.line_count, bi(lang, "行", "lines")))
                .font(TextStyle::new(10.5, 400.0))
                .color(theme.muted_foreground),
        );
        status = status.child(
            rune::text(crate::tools::media::format_bytes(info.size))
                .font(TextStyle::new(10.5, 400.0).mono())
                .color(theme.muted_foreground),
        );
    }
    status
}

/// 跳到指定行并选中；滚动偏移按分组行高计算（f64 保留大文件精度）。
pub fn jump_to(app: &mut QraftApp, tx: &mut Tx, line: u64) {
    let Some(info) = active_state(app).and_then(|state| state.info.as_ref()) else {
        return;
    };
    let line = line.clamp(1, info.line_count.max(1));
    let group = large_file::row_group(info.line_count);
    if let Some(state) = active_state_mut(app) {
        state.selected_line = Some(line);
    }
    tx.scroll_to_y_f64("large-file-scroll", large_file::jump_offset(line, group));
}

fn active_state(app: &QraftApp) -> Option<&LargeFileState> {
    app.editor.active_tab().and_then(|tab| tab.large.as_ref())
}

fn active_state_mut(app: &mut QraftApp) -> Option<&mut LargeFileState> {
    let index = app.editor.active;
    app.editor
        .tabs
        .get_mut(index)
        .and_then(|tab| tab.large.as_mut())
}
