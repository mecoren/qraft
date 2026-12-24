//! 独立编辑器输入层：键盘命令、鼠标选区、滚动与 IME/剪贴板处理。

use std::ops::Range;

use gpui::{
    Bounds, ClipboardItem, Context, EntityInputHandler, KeyDownEvent, MouseDownEvent,
    MouseMoveEvent, Pixels, Point, ScrollDelta, ScrollEvent, UTF16Selection, Window,
};
use qraft_editor::{
    Position as ModelPosition, Selection, TextModel,
    indentation::{dedent_for_closing, indent_for_new_line},
    selection::{clamp_position, move_left, move_right, move_vertical, word_boundary},
};

use super::model::{column_at_visible, visible_column};
use super::{CodeEditorState, InputEvent, command_for_keystroke};

/// 处理非文本按键；字符输入走平台 `EntityInputHandler::replace_text_in_range`。
pub(crate) fn handle_key_down(
    state: &mut CodeEditorState,
    event: &KeyDownEvent,
    _window: &mut Window,
    cx: &mut Context<CodeEditorState>,
) {
    let keystroke = &event.keystroke;
    let key = keystroke.key.as_str();
    let modifiers = keystroke.modifiers;
    let cmd = modifiers.control || modifiers.platform;
    let shift = modifiers.shift;
    let alt = modifiers.alt;

    if state.find.open && state.find.input_focused {
        state.handle_find_key(event, _window, cx);
        return;
    }
    if state.find.open && key == "escape" {
        state.close_find(cx);
        return;
    }

    if key == "escape" {
        if state.completion.is_some() {
            state.close_completion(cx);
        }
        state.end_snippet();
        state.ime_marked = None;
        cx.notify();
        return;
    }

    if state.completion.is_some() {
        match key {
            "up" | "arrowup" => {
                state.completion_move(-1, cx);
                return;
            }
            "down" | "arrowdown" => {
                state.completion_move(1, cx);
                return;
            }
            "enter" | "return" | "tab" => {
                state.accept_completion(cx);
                reveal_caret(state, cx);
                return;
            }
            _ => {}
        }
    }

    if let Some(command) = command_for_keystroke(keystroke) {
        state.execute(command, _window, cx);
        return;
    }

    if cmd {
        match (key, shift) {
            ("a", _) => {
                state.select_all(cx);
                return;
            }
            ("c", _) if !state.selections.is_empty() => {
                let text = state.selected_text();
                if !text.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
                }
                return;
            }
            ("x", _) if !state.selections.is_empty() && state.editable() => {
                let text = state.selected_text();
                if !text.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
                }
                edit_with(state, cx, TextModel::backspace);
                return;
            }
            ("v", _) if state.editable() => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    state.insert_text(&text, cx);
                }
                return;
            }
            ("z", true) | ("y", _) => {
                state.redo(cx);
                return;
            }
            ("z", false) => {
                state.undo(cx);
                return;
            }
            ("home", _) => {
                let pos = ModelPosition::default();
                apply_movement(state, |_s, _p| pos, shift, cx);
                return;
            }
            ("end", _) => {
                let last = state.model.borrow().text.document().last_position();
                apply_movement(state, |_s, _p| last, shift, cx);
                return;
            }
            ("/", _) if state.editable() => {
                edit_with(state, cx, |model| model.toggle_line_comment());
                return;
            }
            _ => {}
        }
    }
    if alt && cmd {
        match key {
            "arrowup" | "up" => {
                add_vertical_cursor(state, false, cx);
                return;
            }
            "arrowdown" | "down" => {
                add_vertical_cursor(state, true, cx);
                return;
            }
            _ => {}
        }
    }
    if alt && !cmd {
        // Alt+Up/Down 移动行，Alt+Shift+Down 复制行。
        match key {
            "arrowup" | "up" => {
                if state.editable() {
                    move_lines(state, cx, false);
                }
                return;
            }
            "arrowdown" | "down" => {
                if state.editable() {
                    if shift {
                        duplicate_lines(state, cx);
                    } else {
                        move_lines(state, cx, true);
                    }
                }
                return;
            }
            _ => {}
        }
    }

    match key {
        "left" | "arrowleft" => {
            let by_word = cmd;
            apply_movement(
                state,
                |document, position| {
                    if by_word {
                        word_boundary(document, position, false)
                    } else {
                        move_left(document, position)
                    }
                },
                shift,
                cx,
            );
            return;
        }
        "right" | "arrowright" => {
            let by_word = cmd;
            apply_movement(
                state,
                |document, position| {
                    if by_word {
                        word_boundary(document, position, true)
                    } else {
                        move_right(document, position)
                    }
                },
                shift,
                cx,
            );
            return;
        }
        "up" | "arrowup" => {
            apply_movement(state, |d, p| move_vertical(d, p, false), shift, cx);
            return;
        }
        "down" | "arrowdown" => {
            apply_movement(state, |d, p| move_vertical(d, p, true), shift, cx);
            return;
        }
        "home" => {
            apply_movement(state, |_d, p| ModelPosition::new(p.line, 0), shift, cx);
            return;
        }
        "end" => {
            apply_movement(
                state,
                |d, p| ModelPosition::new(p.line, d.line_len(p.line)),
                shift,
                cx,
            );
            return;
        }
        "pageup" => {
            let page = page_lines(state);
            apply_movement(
                state,
                |d, p| {
                    let line = p.line.saturating_sub(page);
                    clamp_position(d, ModelPosition::new(line, p.column))
                },
                shift,
                cx,
            );
            return;
        }
        "pagedown" => {
            let page = page_lines(state);
            apply_movement(
                state,
                |d, p| {
                    let line = (p.line + page).min(d.line_count().saturating_sub(1));
                    clamp_position(d, ModelPosition::new(line, p.column))
                },
                shift,
                cx,
            );
            return;
        }
        "backspace" => {
            if state.editable() {
                if cmd {
                    delete_word(state, cx, false);
                } else if !try_delete_pair(state, cx) {
                    state.backspace(cx);
                }
                reveal_caret(state, cx);
            }
            return;
        }
        "delete" => {
            if state.editable() {
                if cmd {
                    delete_word(state, cx, true);
                } else {
                    state.delete_forward(cx);
                }
                reveal_caret(state, cx);
            }
            return;
        }
        "enter" | "return" => {
            if state.single_line {
                cx.emit(InputEvent::PressEnter {
                    secondary: cmd,
                    shift,
                });
            } else if state.editable() {
                insert_newline(state, shift, cx);
            }
            return;
        }
        "tab" => {
            if shift {
                if state.snippet_previous() {
                    reveal_caret(state, cx);
                    cx.notify();
                    return;
                }
                if state.editable() {
                    indent_lines(state, cx, false);
                }
            } else if state.snippet_next() {
                reveal_caret(state, cx);
                cx.notify();
            } else if state.editable() {
                insert_tab(state, cx);
            }
            return;
        }
        _ => {}
    }
    let _ = alt;
}

pub(crate) fn add_vertical_cursor(
    state: &mut CodeEditorState,
    down: bool,
    cx: &mut Context<CodeEditorState>,
) {
    let last = state
        .selections
        .last()
        .copied()
        .unwrap_or_else(|| Selection::caret(ModelPosition::default()));
    let line = if down {
        (last.head.line + 1).min(state.model.line_count().saturating_sub(1))
    } else {
        last.head.line.saturating_sub(1)
    };
    let line_len = state.model.line(line).chars().count();
    let position = ModelPosition::new(line, last.head.column.min(line_len));
    state.selections.push(Selection::caret(position));
    let mut selections = std::mem::take(&mut state.selections);
    let mut last_added = selections.len().saturating_sub(1);
    qraft_editor::normalize_selections(&mut selections, &mut last_added);
    state.selections = selections;
    cx.notify();
}

fn delete_word(state: &mut CodeEditorState, cx: &mut Context<CodeEditorState>, forward: bool) {
    let mut ranges = Vec::new();
    {
        let inner = state.model.borrow();
        let document = inner.text.document();
        for selection in &state.selections {
            if selection.is_empty() {
                let head = selection.head;
                let boundary = word_boundary(document, head, forward);
                if boundary == head {
                    continue;
                }
                let (start, end) = if forward {
                    (head, boundary)
                } else {
                    (boundary, head)
                };
                ranges.push(Selection {
                    anchor: start,
                    head: end,
                });
            } else {
                ranges.push(*selection);
            }
        }
    }
    if ranges.is_empty() {
        return;
    }
    state.selections = ranges;
    edit_with(state, cx, TextModel::backspace);
}

fn page_lines(state: &CodeEditorState) -> usize {
    let line_height = f32::from(state.frame.line_height).max(1.0);
    let rows = (f32::from(state.frame.viewport.height) / line_height).floor() as usize;
    rows.saturating_sub(1).max(1)
}

fn apply_movement(
    state: &mut CodeEditorState,
    movement: impl Fn(&qraft_editor::TextDocument, ModelPosition) -> ModelPosition,
    select: bool,
    cx: &mut Context<CodeEditorState>,
) {
    let inner = state.model.borrow();
    let document = inner.text.document();
    let mut next = Vec::with_capacity(state.selections.len());
    for selection in &state.selections {
        let head = movement(document, selection.head);
        next.push(if select {
            Selection {
                anchor: selection.anchor,
                head,
            }
        } else {
            Selection::caret(head)
        });
    }
    drop(inner);
    state.selections = next;
    reveal_caret(state, cx);
    cx.notify();
}

pub(crate) fn reveal_caret(state: &mut CodeEditorState, cx: &mut Context<CodeEditorState>) {
    let head = state.primary_selection().head;
    let view_line = state.view_line_for_position(head);
    let line_height = state.frame.line_height;
    let top = line_height * view_line as f32;
    let height = state.frame.viewport.height;
    if top < state.scroll_top {
        state.scroll_top = top;
    } else if top + line_height > state.scroll_top + height {
        state.scroll_top = top + line_height - height;
    }
    if state.soft_wrap {
        state.scroll_left = px(0.);
    } else {
        let tab_size = state.model.tab_size();
        let text = state.model.line(head.line);
        let char_width = state.frame.char_width;
        let vis = visible_column(&text, head.column, tab_size);
        let x = char_width * vis as f32;
        let width = state.frame.viewport.width;
        if x < state.scroll_left {
            state.scroll_left = x;
        } else if x + char_width > state.scroll_left + width {
            state.scroll_left = x + char_width - width;
        }
    }
    state.clamp_scroll();
    cx.notify();
}

pub(crate) fn edit_with(
    state: &mut CodeEditorState,
    cx: &mut Context<CodeEditorState>,
    edit: impl FnOnce(&mut TextModel),
) {
    let selections = {
        let mut inner = state.model.borrow_mut();
        inner.text.set_selections(state.selections.clone());
        edit(&mut inner.text);
        inner.text.selections().to_vec()
    };
    state.selections = selections;
    state.after_model_changed(cx, true);
}

fn matching_closing(open: char) -> Option<char> {
    match open {
        '{' => Some('}'),
        '[' => Some(']'),
        '(' => Some(')'),
        _ => None,
    }
}

pub(crate) fn insert_newline(
    state: &mut CodeEditorState,
    _shift: bool,
    cx: &mut Context<CodeEditorState>,
) {
    let indentation = state.model.borrow().text.indentation();
    if state.selections.len() == 1 {
        let selection = state.primary_selection();
        let start = selection.start();
        let end = selection.end();
        if start.line == end.line {
            let line = state.model.line(start.line);
            let prefix: String = line.chars().take(start.column).collect();
            let suffix: String = line.chars().skip(end.column).collect();
            let trimmed = prefix.trim_end();
            if let (Some(open), Some(close)) = (trimmed.chars().last(), suffix.chars().next())
                && matching_closing(open) == Some(close)
            {
                let base: String = line
                    .chars()
                    .take_while(|ch| *ch == ' ' || *ch == '\t')
                    .collect();
                let inner = format!("{base}{}", indentation.unit());
                let inserted = format!(
                    "
{inner}
{base}"
                );
                let caret = ModelPosition::new(start.line + 1, inner.chars().count());
                edit_with(state, cx, |model| {
                    model.apply_edits_selecting(
                        vec![qraft_editor::Replace::new(start, end, inserted)],
                        vec![Selection::caret(caret)],
                    );
                });
                reveal_caret(state, cx);
                return;
            }
        }
    }
    let mut texts = Vec::with_capacity(state.selections.len());
    for selection in &state.selections {
        let line = state.model.line(selection.head.line);
        let prefix: String = line.chars().take(selection.head.column).collect();
        let indent = if prefix.trim_end().ends_with(['}', ']', ')']) {
            dedent_for_closing(&prefix, indentation).unwrap_or_default()
        } else {
            indent_for_new_line(&prefix, indentation)
        };
        texts.push(format!("\n{indent}"));
    }
    edit_with(state, cx, |model| {
        model.insert_per_selection(&texts);
    });
    reveal_caret(state, cx);
}

fn insert_tab(state: &mut CodeEditorState, cx: &mut Context<CodeEditorState>) {
    let indentation = state.model.borrow().text.indentation();
    let unit = indentation.unit();
    let multiline = state
        .selections
        .iter()
        .any(|selection| selection.start().line != selection.end().line);
    if multiline {
        indent_lines(state, cx, true);
        return;
    }
    let texts = vec![unit; state.selections.len()];
    edit_with(state, cx, |model| {
        model.insert_per_selection(&texts);
    });
    reveal_caret(state, cx);
}

fn indent_lines(state: &mut CodeEditorState, cx: &mut Context<CodeEditorState>, indent: bool) {
    let indentation = state.model.borrow().text.indentation();
    let unit = indentation.unit();
    let mut starts: Vec<usize> = state
        .selections
        .iter()
        .flat_map(|selection| selection.start().line..=selection.end().line)
        .collect();
    starts.sort_unstable();
    starts.dedup();
    let mut edits = Vec::new();
    {
        let inner = state.model.borrow();
        for line in starts {
            let text = inner.text.document().line(line);
            if indent {
                edits.push(qraft_editor::Replace::new(
                    ModelPosition::new(line, 0),
                    ModelPosition::new(line, 0),
                    unit.clone(),
                ));
            } else {
                let leading = text
                    .chars()
                    .take_while(|ch| *ch == ' ' || *ch == '\t')
                    .count();
                if leading > 0 {
                    let remove = if text.starts_with('\t') {
                        1
                    } else {
                        leading.min(indentation.indent_size())
                    };
                    edits.push(qraft_editor::Replace::new(
                        ModelPosition::new(line, 0),
                        ModelPosition::new(line, remove),
                        String::new(),
                    ));
                }
            }
        }
    }
    if edits.is_empty() {
        return;
    }
    edit_with(state, cx, |model| {
        model.apply_edits(edits);
    });
    let _ = unit;
}

fn move_lines(state: &mut CodeEditorState, cx: &mut Context<CodeEditorState>, down: bool) {
    let Some((start, end)) = selected_line_range(state) else {
        return;
    };
    let line_count = state.model.line_count();
    if down && end + 1 >= line_count {
        return;
    }
    if !down && start == 0 {
        return;
    }
    let inner = state.model.borrow();
    let document = inner.text.document();
    let block: Vec<String> = (start..=end)
        .map(|line| document.line(line).to_string())
        .collect();
    let adjacent = if down {
        document.line(end + 1).to_string()
    } else {
        document.line(start - 1).to_string()
    };
    let mut edits = Vec::new();
    if down {
        edits.push(qraft_editor::Replace::new(
            ModelPosition::new(end + 1, 0),
            ModelPosition::new(end + 1, 0),
            format!("{}\n", block.join("\n")),
        ));
        edits.push(qraft_editor::Replace::new(
            ModelPosition::new(start, 0),
            ModelPosition::new(end + 1, 0),
            format!("{adjacent}\n"),
        ));
    } else {
        edits.push(qraft_editor::Replace::new(
            ModelPosition::new(start - 1, 0),
            ModelPosition::new(start - 1, 0),
            format!("{}\n", block.join("\n")),
        ));
        edits.push(qraft_editor::Replace::new(
            ModelPosition::new(start, 0),
            ModelPosition::new(end + 1, 0),
            format!("{adjacent}\n"),
        ));
    }
    drop(inner);
    edit_with(state, cx, |model| {
        model.apply_edits(edits);
    });
}

fn duplicate_lines(state: &mut CodeEditorState, cx: &mut Context<CodeEditorState>) {
    let Some((start, end)) = selected_line_range(state) else {
        return;
    };
    let text: String = {
        let inner = state.model.borrow();
        let document = inner.text.document();
        (start..=end)
            .map(|line| document.line(line).to_string())
            .collect::<Vec<_>>()
            .join("\n")
    };
    let line_len = state.model.borrow().text.document().line_len(end);
    edit_with(state, cx, |model| {
        model.apply_edits(vec![qraft_editor::Replace::new(
            ModelPosition::new(end, line_len),
            ModelPosition::new(end, line_len),
            format!("\n{text}"),
        )]);
    });
}

fn selected_line_range(state: &CodeEditorState) -> Option<(usize, usize)> {
    let selection = state.primary_selection();
    let start = selection.start().line;
    let mut end = selection.end().line;
    if end > start && selection.end().column == 0 {
        end -= 1;
    }
    if start > end {
        return None;
    }
    Some((start, end))
}

// ============================================================
// 鼠标与滚动
// ============================================================

fn position_for_point(state: &CodeEditorState, point: Point<Pixels>) -> ModelPosition {
    let frame = state.frame;
    let text_x = f32::from(point.x - frame.text_origin.x + state.scroll_left);
    let text_y = f32::from(point.y - frame.text_origin.y + state.scroll_top);
    let line_height = f32::from(frame.line_height).max(1.0);
    let char_width = f32::from(frame.char_width).max(1.0);
    let view_line = (text_y / line_height).floor().max(0.0) as usize;
    let target_col = (text_x / char_width).floor().max(0.0) as usize;
    let tab_size = state.model.tab_size();
    if state.soft_wrap {
        let width_cols = (f32::from(frame.viewport.width) / char_width.max(1.0))
            .floor()
            .max(1.0) as usize;
        let rows = state.wrap_rows(width_cols);
        let row_index = view_line.min(rows.len().saturating_sub(1));
        let Some(row) = rows.get(row_index) else {
            return ModelPosition::default();
        };
        let line = state.model.line(row.model_line);
        let base_col = visible_column(&line, row.start_col, tab_size);
        let column = column_at_visible(&line, base_col + target_col, tab_size)
            .clamp(row.start_col, row.end_col);
        return ModelPosition::new(row.model_line, column);
    }
    let view_line = view_line.min(state.folding.view_line_count().saturating_sub(1));
    let model_line = state.folding.model_line(view_line);
    let line = state.model.line(model_line);
    let column = column_at_visible(&line, target_col, tab_size);
    ModelPosition::new(model_line, column)
}

pub(crate) fn handle_mouse_down(
    state: &mut CodeEditorState,
    event: &MouseDownEvent,
    window: &mut Window,
    cx: &mut Context<CodeEditorState>,
) {
    state.focus_handle.focus(window, cx);
    if state.find.open && state.find.input_focused {
        state.set_find_input_focused(false, cx);
    }
    let position = position_for_point(state, event.position);
    let modifiers = event.modifiers;
    let extend = modifiers.shift;
    let add_cursor = modifiers.control || modifiers.platform;

    if modifiers.alt {
        state.column_anchor = Some(position);
        state.selections = vec![Selection::caret(position)];
        cx.notify();
        return;
    }
    state.column_anchor = None;

    if event.click_count >= 3 {
        // 三击选中整行。
        let line_len = state.model.borrow().text.document().line_len(position.line);
        let selection = Selection {
            anchor: ModelPosition::new(position.line, 0),
            head: ModelPosition::new(position.line, line_len),
        };
        state.selections = vec![selection];
    } else if event.click_count == 2 {
        // 双击选中单词/相邻字符。
        let selection = {
            let inner = state.model.borrow();
            match inner.text.document().word_at(position) {
                Some(range) => Selection {
                    anchor: ModelPosition::new(position.line, range.start),
                    head: ModelPosition::new(position.line, range.end),
                },
                None => Selection::caret(position),
            }
        };
        state.selections = vec![selection];
    } else if add_cursor {
        state.selections.push(Selection::caret(position));
    } else if extend {
        let anchor = state.primary_selection().anchor;
        state.selections = vec![Selection {
            anchor,
            head: position,
        }];
    } else {
        state.selections = vec![Selection::caret(position)];
    }
    state.drag_anchor = Some(state.primary_selection().anchor);
    cx.notify();
}

pub(crate) fn handle_mouse_move(
    state: &mut CodeEditorState,
    event: &MouseMoveEvent,
    cx: &mut Context<CodeEditorState>,
) {
    if event.pressed_button != Some(gpui::MouseButton::Left) {
        return;
    }
    let position = position_for_point(state, event.position);
    if state.column_anchor.is_some() {
        state.update_column_selection(position);
        reveal_caret(state, cx);
        cx.notify();
        return;
    }
    let Some(anchor) = state.drag_anchor else {
        return;
    };
    if let Some(primary) = state.selections.first_mut() {
        primary.anchor = anchor;
        primary.head = position;
    }
    reveal_caret(state, cx);
    cx.notify();
}

pub(crate) fn handle_scroll(
    state: &mut CodeEditorState,
    event: &ScrollEvent,
    cx: &mut Context<CodeEditorState>,
) {
    let line_height = f32::from(state.frame.line_height).max(1.0);
    let viewport_height = f32::from(state.frame.viewport.height);
    let (dy, dx) = match event.delta {
        ScrollDelta::Pixels(delta) => (f32::from(delta.y), f32::from(delta.x)),
        ScrollDelta::Lines(delta) => (delta.y * line_height, delta.x * line_height),
        ScrollDelta::Pages(delta) => (delta.y * viewport_height, delta.x * viewport_height),
    };
    let modifiers = event.modifiers;
    let fast = modifiers.shift;
    let scale = if fast { 4.0 } else { 1.0 };
    state.scroll_top = px((f32::from(state.scroll_top) - dy * scale).max(0.0));
    if state.soft_wrap {
        state.scroll_left = px(0.);
    } else {
        state.scroll_left = px((f32::from(state.scroll_left) - dx * scale).max(0.0));
    }
    state.clamp_scroll();
    cx.notify();
}

// ============================================================
// IME / 平台文本输入
// ============================================================

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

fn utf16_to_byte(text: &str, utf16_offset: usize) -> usize {
    let mut units = 0usize;
    for (byte, ch) in text.char_indices() {
        if units >= utf16_offset {
            return byte;
        }
        units += ch.len_utf16();
    }
    text.len()
}

fn utf16_range_to_positions(
    state: &CodeEditorState,
    range: Range<usize>,
) -> (ModelPosition, ModelPosition) {
    let value = state.model.value();
    let start_byte = utf16_to_byte(value.as_str(), range.start);
    let end_byte = utf16_to_byte(value.as_str(), range.end);
    let inner = state.model.borrow();
    let document = inner.text.document();
    let eol = inner.text.eol();
    (
        document.byte_offset_to_position_with_eol(start_byte, eol),
        document.byte_offset_to_position_with_eol(end_byte, eol),
    )
}

fn char_offset_utf16(state: &CodeEditorState, position: ModelPosition) -> usize {
    let inner = state.model.borrow();
    let document = inner.text.document();
    let eol = inner.text.eol();
    let byte = document.position_to_byte_with_eol(position, eol);
    let value = inner.text.text();
    let byte = byte.min(value.len());
    utf16_len(&value[..byte])
}

fn byte_of_char(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map_or(text.len(), |(byte, _)| byte)
}

impl CodeEditorState {
    fn replace_utf16_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        mark: bool,
        new_selected_range: Option<Range<usize>>,
        cx: &mut Context<Self>,
    ) {
        if !self.editable() {
            return;
        }
        let filtered;
        let text = if self.single_line && text.contains(['\n', '\r']) {
            filtered = text.replace(['\n', '\r'], "");
            filtered.as_str()
        } else {
            text
        };
        if text.is_empty() && range.is_none() {
            return;
        }
        if let Some(range) = range.clone() {
            let (start, end) = utf16_range_to_positions(self, range);
            self.selections = vec![Selection {
                anchor: start,
                head: end,
            }];
        }
        if text.is_empty() && range.is_none() && !self.selections.is_empty() {
            edit_with(self, cx, TextModel::backspace);
            self.ime_marked = None;
            return;
        }
        let insert_position = range
            .as_ref()
            .map(|range| utf16_range_to_positions(self, range.clone()).0);
        edit_with(self, cx, |model| {
            model.insert(text);
        });
        if mark {
            let head = self.primary_selection().head;
            let end_utf16 = char_offset_utf16(self, head);
            let start_utf16 = end_utf16.saturating_sub(utf16_len(text));
            self.ime_marked = Some(start_utf16..start_utf16 + utf16_len(text));
            if let Some(selected) = new_selected_range {
                let letter_offset = selected.end.min(utf16_len(text));
                let start = insert_position.unwrap_or_else(|| self.primary_selection().start());
                let base = char_offset_utf16(self, start);
                let target = base + letter_offset;
                let pos = {
                    let value = self.model.value();
                    let byte = utf16_to_byte(value.as_str(), target);
                    let inner = self.model.borrow();
                    inner
                        .text
                        .document()
                        .byte_offset_to_position_with_eol(byte, inner.text.eol())
                };
                if let Some(primary) = self.selections.first_mut() {
                    primary.anchor = pos;
                    primary.head = pos;
                }
            }
        } else {
            self.ime_marked = None;
        }
        reveal_caret(self, cx);
        cx.notify();
    }
}

/// 当前语言的自动闭合字符对：`(open, close, is_quote)`。
fn auto_close_pairs(state: &CodeEditorState) -> Vec<(char, char, bool)> {
    let language = state.model.language();
    let mut pairs: Vec<(char, char, bool)> = {
        let inner = state.model.borrow();
        inner
            .text
            .document()
            .language
            .bracket_pairs
            .iter()
            .filter_map(|pair| Some((pair.open.chars().next()?, pair.close.chars().next()?, false)))
            .collect()
    };
    let plaintext = matches!(language.as_str(), "text" | "plaintext" | "plain");
    if !plaintext {
        pairs.extend([('"', '"', true), ('\'', '\'', true), ('`', '`', true)]);
    }
    pairs
}

/// `CursorConfiguration.shouldAutoCloseBefore`：按引号/括号的默认前置字符集判断；
/// 行尾（EOF）始终允许自动闭合。
fn auto_close_before_allowed(quote: bool, next: Option<char>) -> bool {
    let Some(next) = next else {
        return true;
    };
    let allowed = if quote {
        ";:.,=}])> \n\t"
    } else {
        "'\"`;:.,=}])> \n\t"
    };
    allowed.contains(next)
}

/// 自动闭合：
/// - 输入开括号/引号自动补对并停在中间；
/// - 有选区时用该字符包裹选区（autoSurround）；
/// - 输入闭括号时跳过已存在的闭括号（type-over）；
/// - 多光标逐光标处理。
fn try_auto_close(
    state: &mut CodeEditorState,
    text: &str,
    cx: &mut Context<CodeEditorState>,
) -> bool {
    if !state.editable() {
        return false;
    }
    let mut chars = text.chars();
    let Some(ch) = chars.next() else {
        return false;
    };
    if chars.next().is_some() {
        return false;
    }
    let pairs = auto_close_pairs(state);
    if pairs.is_empty() {
        return false;
    }

    if state.selections.len() > 1 {
        if state
            .selections
            .iter()
            .any(|selection| !selection.is_empty())
        {
            return false;
        }
        let mut head_positions = Vec::with_capacity(state.selections.len());
        for selection in &state.selections {
            let head = selection.head;
            let line = state.model.line(head.line);
            let next = line.chars().nth(head.column);
            head_positions.push((head, next));
        }
        if let Some((_, close, _)) = pairs
            .iter()
            .find(|(open, close, _)| *open == ch && *close == ch)
            .or_else(|| pairs.iter().find(|(_, close, _)| *close == ch))
            && head_positions.iter().all(|(_, next)| *next == Some(*close))
        {
            let close = *close;
            for (head, _) in &mut head_positions {
                let line = state.model.line(head.line);
                if line.chars().nth(head.column) == Some(close) {
                    head.column += 1;
                }
            }
            state.selections = head_positions
                .into_iter()
                .map(|(head, _)| Selection::caret(head))
                .collect();
            cx.notify();
            return true;
        }
        let Some((open, close, quote)) = pairs.iter().find(|(open, _, _)| *open == ch).copied()
        else {
            return false;
        };
        if !head_positions
            .iter()
            .all(|(_, next)| auto_close_before_allowed(quote, *next))
        {
            return false;
        }
        let pair = format!("{open}{close}");
        let texts = vec![pair; state.selections.len()];
        edit_with(state, cx, |model| {
            model.insert_per_selection(&texts);
        });
        for selection in &mut state.selections {
            if selection.head.column > 0 {
                selection.head.column -= 1;
                selection.anchor = selection.head;
            }
        }
        cx.notify();
        return true;
    }

    let selection = state.primary_selection();
    let head = selection.head;
    let line = state.model.line(head.line);
    let next = line.chars().nth(head.column);

    if selection.is_empty()
        && let Some((_, close, _)) = pairs.iter().find(|(_, close, _)| *close == ch)
        && next == Some(*close)
    {
        let mut caret = head;
        caret.column += 1;
        state.selections = vec![Selection::caret(caret)];
        cx.notify();
        return true;
    }

    let Some((open, close, quote)) = pairs.iter().find(|(open, _, _)| *open == ch).copied() else {
        return false;
    };

    if !selection.is_empty() {
        let start = selection.start();
        let end = selection.end();
        let shifted_start = ModelPosition::new(start.line, start.column + 1);
        let shifted_end = if end.line == start.line {
            ModelPosition::new(end.line, end.column + 1)
        } else {
            end
        };
        let open_text = open.to_string();
        let close_text = close.to_string();
        edit_with(state, cx, |model| {
            model.apply_edits_selecting(
                vec![
                    qraft_editor::Replace::new(start, start, open_text),
                    qraft_editor::Replace::new(end, end, close_text),
                ],
                vec![Selection {
                    anchor: shifted_start,
                    head: shifted_end,
                }],
            );
        });
        reveal_caret(state, cx);
        return true;
    }

    if !auto_close_before_allowed(quote, next) {
        return false;
    }
    let inserted = format!("{open}{close}");
    edit_with(state, cx, |model| model.insert(&inserted));
    let mut caret = head;
    caret.column += 1;
    state.selections = vec![Selection::caret(caret)];
    cx.notify();
    true
}

/// 光标位于空括号/引号对中间时，Backspace 一次删除成对字符。
pub(crate) fn try_delete_pair(
    state: &mut CodeEditorState,
    cx: &mut Context<CodeEditorState>,
) -> bool {
    if !state.editable() || state.selections.is_empty() {
        return false;
    }
    if state
        .selections
        .iter()
        .any(|selection| !selection.is_empty())
    {
        return false;
    }
    let pairs = auto_close_pairs(state);
    let mut edits = Vec::with_capacity(state.selections.len());
    for selection in &state.selections {
        let head = selection.head;
        if head.column == 0 {
            return false;
        }
        let line = state.model.line(head.line);
        let chars: Vec<char> = line.chars().collect();
        let Some(previous) = head.column.checked_sub(1).and_then(|col| chars.get(col)) else {
            return false;
        };
        let Some(next) = chars.get(head.column) else {
            return false;
        };
        if !pairs
            .iter()
            .any(|(open, close, _)| open == previous && close == next)
        {
            return false;
        }
        edits.push(qraft_editor::Replace::new(
            ModelPosition::new(head.line, head.column - 1),
            ModelPosition::new(head.line, head.column + 1),
            String::new(),
        ));
    }
    if edits.is_empty() {
        return false;
    }
    edit_with(state, cx, |model| {
        model.apply_edits(edits);
    });
    true
}

impl EntityInputHandler for CodeEditorState {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let value = self.model.value();
        let units: Vec<u16> = value.encode_utf16().collect();
        let start = range.start.min(units.len());
        let end = range.end.min(units.len());
        let clamped = start..end;
        *adjusted_range = Some(clamped.clone());
        Some(String::from_utf16_lossy(&units[clamped]))
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let selection = self.primary_selection();
        let anchor = char_offset_utf16(self, selection.anchor);
        let head = char_offset_utf16(self, selection.head);
        Some(UTF16Selection {
            range: anchor.min(head)..anchor.max(head),
            reversed: head < anchor,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.ime_marked.clone()
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.ime_marked = None;
        self.find.ime_marked = None;
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.find.open && self.find.input_focused {
            self.insert_find_text(text, false, cx);
            return;
        }
        let previous_marked = self.ime_marked.take();
        let range = range.or(previous_marked);
        if range.is_none() && text.chars().count() == 1 && try_auto_close(self, text, cx) {
            reveal_caret(self, cx);
            return;
        }
        self.replace_utf16_range(range, text, false, None, cx);
        if text.chars().count() == 1 {
            self.request_completion(text, window, cx);
        } else {
            self.close_completion(cx);
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.find.open && self.find.input_focused {
            self.insert_find_text(new_text, true, cx);
            return;
        }
        let previous_marked = self.ime_marked.take();
        let range = range.or(previous_marked);
        self.replace_utf16_range(range, new_text, true, new_selected_range, cx);
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let (start, end) = utf16_range_to_positions(self, range_utf16);
        let frame = self.frame;
        let line = self.model.line(start.line);
        let tab_size = self.model.tab_size();
        let start_vis = visible_column(&line, start.column, tab_size);
        let end_vis = visible_column(&line, end.column, tab_size);
        let view_line = self.folding.view_line(start.line);
        let left = frame.text_origin.x + frame.char_width * start_vis as f32 - self.scroll_left;
        let top = frame.text_origin.y + frame.line_height * view_line as f32 - self.scroll_top;
        let width = if end.line == start.line {
            frame.char_width * end_vis.saturating_sub(start_vis) as f32
        } else {
            frame.char_width
        };
        let origin = frame.bounds.origin;
        let _ = element_bounds;
        let _ = origin;
        Some(Bounds::new(
            Point::new(left, top),
            gpui::size(width.max(px(1.)), frame.line_height),
        ))
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

use gpui::px;
