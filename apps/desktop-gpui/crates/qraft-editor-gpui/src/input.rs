//! 独立编辑器输入层：键盘命令、鼠标选区、滚动与 IME/剪贴板处理。

use std::collections::HashMap;
use std::ops::Range;

use gpui::{
    Bounds, ClipboardItem, Context, EntityInputHandler, KeyDownEvent, MouseDownEvent,
    MouseMoveEvent, Pixels, Point, ScrollDelta, ScrollEvent, UTF16Selection, Window,
};
use qraft_editor::{Position as ModelPosition, Selection, TextModel, selection::word_boundary};

use super::model::{column_at_visible, visible_column};
use super::{CodeEditorState, InputEvent, MultiCursorModifier, command_for_keystroke};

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
    state.restart_cursor_blink(cx);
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
        state.clear_hover(cx);
        state.clear_signature_help(cx);
        if state.completion.is_some() {
            state.close_completion(cx);
            state.end_snippet();
            state.ime_marked = None;
            cx.notify();
            return;
        }
        if state.cursor_model_op(cx, |model| {
            model.remove_secondary_cursors();
        }) {
            return;
        }
        if state.ghost_text.is_some() {
            state.clear_ghost_text(cx);
            return;
        }
        if state.cursor_model_op(cx, |model| {
            model.cancel_selection();
        }) {
            return;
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

    if matches!(
        key,
        "up" | "arrowup"
            | "down"
            | "arrowdown"
            | "left"
            | "arrowleft"
            | "right"
            | "arrowright"
            | "home"
            | "end"
            | "pageup"
            | "pagedown"
            | "tab"
    ) {
        state.clear_signature_help(cx);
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
                state.cursor_model_op(cx, |model| model.move_to_document_edge(false, shift));
                return;
            }
            ("end", _) => {
                state.cursor_model_op(cx, |model| model.move_to_document_edge(true, shift));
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
        let classifier = qraft_editor::WordClassifier::default();
        match key {
            "arrowleft" | "left" => {
                state.cursor_model_op(cx, |model| {
                    model.move_word_part(&classifier, false, shift);
                });
                return;
            }
            "arrowright" | "right" => {
                state.cursor_model_op(cx, |model| {
                    model.move_word_part(&classifier, true, shift);
                });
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
            if cmd {
                let classifier = qraft_editor::WordClassifier::default();
                state.cursor_model_op(cx, |model| {
                    model.move_word(
                        &classifier,
                        qraft_editor::WordNavigation::WordStartFast,
                        false,
                        shift,
                    );
                });
            } else {
                state.cursor_model_op(cx, |model| model.move_horizontally(false, shift));
            }
            return;
        }
        "right" | "arrowright" => {
            if cmd {
                let classifier = qraft_editor::WordClassifier::default();
                state.cursor_model_op(cx, |model| {
                    model.move_word(
                        &classifier,
                        qraft_editor::WordNavigation::WordEnd,
                        true,
                        shift,
                    );
                });
            } else {
                state.cursor_model_op(cx, |model| model.move_horizontally(true, shift));
            }
            return;
        }
        "up" | "arrowup" => {
            state.cursor_model_op(cx, |model| model.move_vertically(false, shift, 1));
            return;
        }
        "down" | "arrowdown" => {
            state.cursor_model_op(cx, |model| model.move_vertically(true, shift, 1));
            return;
        }
        "home" => {
            state.cursor_model_op(cx, |model| model.move_to_line_edge(false, shift));
            return;
        }
        "end" => {
            state.cursor_model_op(cx, |model| model.move_to_line_edge(true, shift));
            return;
        }
        "pageup" => {
            let page = page_lines(state);
            state.cursor_model_op(cx, |model| model.move_vertically(false, shift, page));
            return;
        }
        "pagedown" => {
            let page = page_lines(state);
            state.cursor_model_op(cx, |model| model.move_vertically(true, shift, page));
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
                    state.model_op(cx, |model| model.indent_lines(true));
                }
            } else if state.accept_ghost_text(cx) || state.snippet_next() {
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
    let top = line_height * view_line as f32 + px(state.view_zones.offset_before_line(head.line));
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
    if !state.editable() {
        return;
    }
    state.model_op(cx, |model| {
        model.insert_newline_auto(qraft_editor::AutoIndentStrategy::Full)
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
        state.model_op(cx, |model| model.indent_lines(false));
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

/// 把文本区 x 映射为模型列：计入整行前缀与列前 `before` 内容盒；
/// 点中内容盒本身时落在其锚定列之前。
fn column_for_text_x(
    line: &str,
    tab_size: usize,
    char_width: f32,
    text_x: f32,
    layout: &super::RowShiftLayout,
    row_start: usize,
    row_end: usize,
) -> usize {
    let x = (text_x - layout.whole_line).max(0.0);
    let row_start_vis = visible_column(line, row_start, tab_size);
    let mut cursor = row_start;
    let mut prior_width = 0.0_f32;
    for &(column, width) in &layout.atoms {
        if column < row_start {
            continue;
        }
        if column > row_end {
            break;
        }
        let vis = visible_column(line, column, tab_size);
        let atom_x = (vis.saturating_sub(row_start_vis)) as f32 * char_width + prior_width;
        if x < atom_x {
            let target = row_start_vis + ((x - prior_width).max(0.0) / char_width).floor() as usize;
            return column_at_visible(line, target, tab_size).clamp(cursor, column);
        }
        if x < atom_x + width {
            return column;
        }
        prior_width += width;
        cursor = column;
    }
    let target = row_start_vis + ((x - prior_width).max(0.0) / char_width).floor() as usize;
    column_at_visible(line, target, tab_size).clamp(cursor, row_end)
}

pub(crate) fn position_for_point(state: &CodeEditorState, point: Point<Pixels>) -> ModelPosition {
    let frame = state.frame;
    let text_x = f32::from(point.x - frame.text_origin.x + state.scroll_left);
    let text_y = f32::from(point.y - frame.text_origin.y + state.scroll_top);
    let line_height = f32::from(frame.line_height).max(1.0);
    let char_width = f32::from(frame.char_width).max(1.0);
    let view_line = if state.view_zones.zones().is_empty() {
        (text_y / line_height).floor().max(0.0) as usize
    } else {
        state.view_zones.view_line_at(text_y, line_height)
    };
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
        let layout = state.row_shift_layout(row.model_line, row.first);
        let column = column_for_text_x(
            &line,
            tab_size,
            char_width,
            text_x,
            &layout,
            row.start_col,
            row.end_col,
        );
        return ModelPosition::new(row.model_line, column);
    }
    let view_line = view_line.min(state.folding.view_line_count().saturating_sub(1));
    let model_line = state.folding.model_line(view_line);
    let line = state.model.line(model_line);
    let layout = state.row_shift_layout(model_line, true);
    let column = column_for_text_x(
        &line,
        tab_size,
        char_width,
        text_x,
        &layout,
        0,
        line.chars().count(),
    );
    ModelPosition::new(model_line, column)
}

fn compute_selection(start: (ModelPosition, ModelPosition), head: ModelPosition) -> Selection {
    if start.0 != start.1 && head <= start.0 {
        Selection {
            anchor: start.1,
            head,
        }
    } else {
        Selection {
            anchor: start.0,
            head,
        }
    }
}

fn line_selection(
    state: &CodeEditorState,
    line: usize,
) -> ((ModelPosition, ModelPosition), ModelPosition) {
    let inner = state.model.borrow();
    let document = inner.text.document();
    let line = line.min(document.line_count().saturating_sub(1));
    let end = if line + 1 < document.line_count() {
        ModelPosition::new(line + 1, 0)
    } else {
        ModelPosition::new(line, document.line_len(line))
    };
    ((ModelPosition::new(line, 0), end), end)
}

fn word_selection(
    state: &CodeEditorState,
    selection_start: Option<(ModelPosition, ModelPosition)>,
    position: ModelPosition,
) -> ((ModelPosition, ModelPosition), ModelPosition) {
    let classifier = qraft_editor::WordClassifier::default();
    let inner = state.model.borrow();
    qraft_editor::word_operations::word(
        &classifier,
        inner.text.document().lines(),
        selection_start,
        position,
    )
}

fn visible_column_for_point(state: &CodeEditorState, point: Point<Pixels>) -> usize {
    let frame = state.frame;
    let text_x = f32::from(point.x - frame.text_origin.x + state.scroll_left).max(0.0);
    let char_width = f32::from(frame.char_width).max(1.0);
    (text_x / char_width).floor() as usize
}

/// 鼠标松开：清除所有拖拽选区状态。
pub(crate) fn clear_mouse_drag(state: &mut CodeEditorState) {
    state.drag_anchor = None;
    state.word_select_start = None;
    state.line_select_start = None;
    state.column_anchor = None;
    state.drag_text_selection = None;
    state.drag_text_origin = None;
    state.drag_text_moved = false;
    state.gutter_select_start = None;
}

/// 行号槽按下：普通点击选中整行，Shift 从当前选区扩到该行，Alt 追加整行选区。
pub(crate) fn handle_gutter_mouse_down(
    state: &mut CodeEditorState,
    line: usize,
    event: &MouseDownEvent,
    window: &mut Window,
    cx: &mut Context<CodeEditorState>,
) {
    state.focus_handle.focus(window, cx);
    clear_mouse_drag(state);
    let modifiers = event.modifiers;
    if modifiers.alt {
        let ((start, end), _) = line_selection(state, line);
        state.cursor_model_op(cx, |model| {
            let mut selections = model.selections().to_vec();
            selections.push(Selection {
                anchor: start,
                head: end,
            });
            model.set_selections(selections);
        });
        state.gutter_select_start = Some(line);
        return;
    }
    apply_gutter_line_range(state, line, modifiers.shift, cx);
    state.gutter_select_start = Some(line);
}

fn apply_gutter_line_range(
    state: &mut CodeEditorState,
    line: usize,
    extend: bool,
    cx: &mut Context<CodeEditorState>,
) {
    let ((start, end), _) = line_selection(state, line);
    let selection = if extend {
        let primary = state.primary_selection();
        if line < primary.start().line {
            Selection {
                anchor: primary.end(),
                head: start,
            }
        } else {
            Selection {
                anchor: primary.start(),
                head: end,
            }
        }
    } else {
        Selection {
            anchor: start,
            head: end,
        }
    };
    state.cursor_model_op(cx, |model| {
        model.set_selections(vec![selection]);
    });
}

/// 指针所在且唯一包含它的非空选区（用于开始拖放）。
fn dragged_selection_at(state: &CodeEditorState, position: ModelPosition) -> Option<Selection> {
    let mut containing = state.selections.iter().filter(|selection| {
        !selection.is_empty() && qraft_editor::drag_drop::contains(**selection, position)
    });
    let first = containing.next().copied()?;
    if containing.next().is_some() {
        return None;
    }
    Some(first)
}

/// Ctrl/Cmd+单击链接时打开目标（http(s) 或 `mailto:`）；返回是否已消费该点击。
pub(crate) fn open_link_at(
    state: &CodeEditorState,
    position: ModelPosition,
    ctrl: bool,
    alt: bool,
    click_count: usize,
) -> bool {
    if !ctrl || alt || click_count != 1 {
        return false;
    }
    let Some(link) = state.link_at(position.line, position.column) else {
        return false;
    };
    let Some(target) = link.open_target() else {
        return false;
    };
    state.open_link(&target);
    true
}

pub(crate) fn handle_mouse_down(
    state: &mut CodeEditorState,
    event: &MouseDownEvent,
    window: &mut Window,
    cx: &mut Context<CodeEditorState>,
) {
    state.focus_handle.focus(window, cx);
    state.restart_cursor_blink(cx);
    state.end_middle_scroll(cx);
    state.clear_signature_help(cx);
    if state.find.open && state.find.input_focused {
        state.set_find_input_focused(false, cx);
    }
    let position = position_for_point(state, event.position);
    let visible = visible_column_for_point(state, event.position);
    let modifiers = event.modifiers;
    let shift = modifiers.shift;
    let alt = modifiers.alt;
    let ctrl = modifiers.control || modifiers.platform;
    if state.link_modifier_down != ctrl {
        state.link_modifier_down = ctrl;
        cx.notify();
    }
    if open_link_at(state, position, ctrl, alt, event.click_count) {
        return;
    }
    clear_mouse_drag(state);

    // `editor.multiCursorModifier` 默认 alt：Alt+点击增删光标，Shift+Alt 点击/拖拽列选择。
    let multi = match state.multi_cursor_modifier {
        MultiCursorModifier::Alt => alt,
        MultiCursorModifier::CtrlCmd => ctrl,
    };
    if multi && event.click_count < 4 {
        if event.click_count == 1 && ctrl && state.multi_cursor_modifier == MultiCursorModifier::Alt
        {
            return;
        }
        if event.click_count == 2 {
            let existing = state.selections.last().copied();
            let start = existing
                .filter(|selection| !selection.is_empty())
                .map(|selection| (selection.anchor, selection.anchor));
            let (range, head) = word_selection(state, start, position);
            let selection = compute_selection(range, head);
            state.cursor_model_op(cx, |model| {
                let mut selections = model.selections().to_vec();
                if let Some(slot) = selections.last_mut() {
                    *slot = selection;
                }
                model.set_selections(selections);
            });
            return;
        }
        if event.click_count == 3 {
            let (range, head) = line_selection(state, position.line);
            let selection = compute_selection(range, head);
            state.cursor_model_op(cx, |model| {
                let mut selections = model.selections().to_vec();
                if let Some(slot) = selections.last_mut() {
                    *slot = selection;
                }
                model.set_selections(selections);
            });
            return;
        }
        if shift {
            state.column_anchor = Some(position);
            state.cursor_model_op(cx, |model| {
                model.column_select_to_pointer(position.line, visible, true);
            });
            return;
        }
        state.cursor_model_op(cx, |model| model.toggle_cursor(position));
        return;
    }

    match event.click_count {
        4.. => {
            state.cursor_model_op(cx, |model| model.select_all());
        }
        3 => {
            let (range, head) = line_selection(state, position.line);
            let selection = compute_selection(range, head);
            state.line_select_start = Some((range, selection));
            state.cursor_model_op(cx, |model| model.set_selections(vec![selection]));
        }
        2 => {
            let primary = state.primary_selection();
            let start = shift.then_some((primary.anchor, primary.anchor));
            let (range, head) = word_selection(state, start, position);
            let selection = compute_selection(range, head);
            state.word_select_start = Some((range, selection));
            state.cursor_model_op(cx, |model| model.set_selections(vec![selection]));
        }
        _ if shift => {
            let anchor = state.primary_selection().anchor;
            state.drag_anchor = Some(anchor);
            state.cursor_model_op(cx, |model| {
                model.set_selections(vec![Selection {
                    anchor,
                    head: position,
                }]);
            });
        }
        _ => {
            if state.drag_and_drop
                && let Some(selection) = dragged_selection_at(state, position)
            {
                state.drag_text_selection = Some(selection);
                state.drag_text_origin = Some(position);
                state.drag_text_moved = false;
                return;
            }
            state.drag_anchor = Some(position);
            state.cursor_model_op(cx, |model| {
                model.set_selections(vec![Selection::caret(position)]);
            });
        }
    }
}

/// 鼠标松开：完成文本拖放，或把选区上的点击折叠为光标。
pub(crate) fn handle_mouse_up(
    state: &mut CodeEditorState,
    event: &gpui::MouseUpEvent,
    cx: &mut Context<CodeEditorState>,
) {
    if state.gutter_select_start.is_some() {
        clear_mouse_drag(state);
        return;
    }
    if let Some(dragged) = state.drag_text_selection.take() {
        let target = position_for_point(state, event.position);
        let copy = event.modifiers.control || event.modifiers.platform;
        if state.drag_text_moved {
            if state.model_op(cx, |model| model.drop_dragged_text(dragged, target, copy)) {
                reveal_caret(state, cx);
            }
        } else {
            state.cursor_model_op(cx, |model| {
                model.release_press_on_selection(target, event.modifiers.shift);
            });
        }
        state.drag_text_origin = None;
        state.drag_text_moved = false;
        return;
    }
    clear_mouse_drag(state);
}

pub(crate) fn handle_mouse_move(
    state: &mut CodeEditorState,
    event: &MouseMoveEvent,
    window: &mut Window,
    cx: &mut Context<CodeEditorState>,
) {
    if state.middle_scroll.is_some() {
        state.update_middle_scroll_mouse(event.position);
        if event.pressed_button != Some(gpui::MouseButton::Left) {
            return;
        }
    }
    if event.pressed_button != Some(gpui::MouseButton::Left) {
        let position = position_for_point(state, event.position);
        let ctrl = event.modifiers.control || event.modifiers.platform;
        if state.link_modifier_down != ctrl {
            state.link_modifier_down = ctrl;
            cx.notify();
        }
        state.request_hover_at(position, window, cx);
        return;
    }
    let position = position_for_point(state, event.position);
    if state.gutter_select_start.is_some() {
        apply_gutter_line_range(state, position.line, true, cx);
        return;
    }
    if state.drag_text_selection.is_some() {
        if state.drag_text_origin != Some(position) {
            state.drag_text_moved = true;
        }
        return;
    }
    if state.column_anchor.is_some() {
        let visible = visible_column_for_point(state, event.position);
        state.cursor_model_op(cx, |model| {
            model.column_select_to_pointer(position.line, visible, true);
        });
        reveal_caret(state, cx);
        return;
    }
    if let Some((start, made)) = state.word_select_start
        && state.primary_selection() == made
    {
        let (range, head) = word_selection(state, Some(start), position);
        let selection = compute_selection(range, head);
        state.cursor_model_op(cx, |model| model.set_selections(vec![selection]));
        reveal_caret(state, cx);
        return;
    }
    if let Some((start, made)) = state.line_select_start
        && state.primary_selection() == made
    {
        let head = if position.line < start.0.line {
            ModelPosition::new(position.line, 0)
        } else if position.line + 1 < state.model.line_count() {
            ModelPosition::new(position.line + 1, 0)
        } else {
            ModelPosition::new(
                position.line,
                state.model.line(position.line).chars().count(),
            )
        };
        let selection = compute_selection(start, head);
        state.cursor_model_op(cx, |model| model.set_selections(vec![selection]));
        reveal_caret(state, cx);
        return;
    }
    let Some(anchor) = state.drag_anchor else {
        return;
    };
    state.cursor_model_op(cx, |model| {
        model.set_selections(vec![Selection {
            anchor,
            head: position,
        }]);
    });
    reveal_caret(state, cx);
}

pub(crate) fn handle_scroll(
    state: &mut CodeEditorState,
    event: &ScrollEvent,
    cx: &mut Context<CodeEditorState>,
) {
    let line_height = f32::from(state.frame.line_height).max(1.0);
    let viewport_height = f32::from(state.frame.viewport.height);
    let modifiers = event.modifiers;
    if state.mouse_wheel_zoom {
        let (delta_y, physical) = match event.delta {
            ScrollDelta::Pixels(delta) => (f32::from(delta.y) / 100.0, false),
            ScrollDelta::Lines(delta) => {
                let whole_notch = delta.y.abs() >= 1.0 && delta.y.fract() == 0.0;
                (delta.y, whole_notch)
            }
            ScrollDelta::Pages(delta) => (delta.y * 10.0, false),
        };
        if state.zoom_wheel(
            delta_y,
            physical,
            modifiers.control || modifiers.platform,
            std::time::Instant::now(),
            cx,
        ) {
            return;
        }
    }
    let (dy, dx) = match event.delta {
        ScrollDelta::Pixels(delta) => (f32::from(delta.y), f32::from(delta.x)),
        ScrollDelta::Lines(delta) => (delta.y * line_height, delta.x * line_height),
        ScrollDelta::Pages(delta) => (delta.y * viewport_height, delta.x * viewport_height),
    };
    let fast = modifiers.shift;
    let scale = if fast { 4.0 } else { 1.0 };
    let target_top = (f32::from(state.scroll_top) - dy * scale).max(0.0);
    let target_left = if state.soft_wrap {
        0.0
    } else {
        (f32::from(state.scroll_left) - dx * scale).max(0.0)
    };
    state.scroll_to_smooth(target_top, target_left, cx);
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
    let language = state.model.borrow().text.document().language.clone();
    let pairs = qraft_editor::CharacterPairs::for_language(&language);
    if pairs.pairs.is_empty() {
        return false;
    }
    let options = qraft_editor::AutoClosingOptions::default();
    if state
        .selections
        .iter()
        .any(|selection| !selection.is_empty())
    {
        let changed = state.model_op(cx, |model| model.surround_selection(ch, &options, &pairs));
        if changed {
            reveal_caret(state, cx);
        }
        return changed;
    }
    let mut tokens = HashMap::new();
    for selection in &state.selections {
        let position = selection.head;
        if position.column > 0 {
            let class = match state
                .model
                .token_kind_at(position.line, position.column - 1)
            {
                qraft_editor::TokenKind::String => qraft_editor::AutoClosingTokenClass::String,
                qraft_editor::TokenKind::Comment => qraft_editor::AutoClosingTokenClass::Comment,
                _ => qraft_editor::AutoClosingTokenClass::Other,
            };
            tokens.insert((position.line, position.column - 1), class);
        }
    }
    if state.cursor_model_op(cx, |model| {
        model.auto_closing_overtype(ch, &options, &pairs);
    }) {
        reveal_caret(state, cx);
        return true;
    }
    let changed = state.model_op(cx, |model| {
        model.auto_closing_open_type(ch, &options, &pairs, |position| {
            tokens
                .get(&(position.line, position.column))
                .copied()
                .unwrap_or(qraft_editor::AutoClosingTokenClass::Other)
        })
    });
    if changed {
        reveal_caret(state, cx);
    }
    changed
}

/// 光标位于空括号/引号对中间时，Backspace 一次删除成对字符。
pub(crate) fn try_delete_pair(
    state: &mut CodeEditorState,
    cx: &mut Context<CodeEditorState>,
) -> bool {
    if !state.editable() {
        return false;
    }
    state.model_op(cx, TextModel::delete_auto_closed_pair)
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
        self.ime_active_session = None;
        self.ime_change_session = None;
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
        let had_marked = previous_marked.is_some();
        let range = range.or(previous_marked);
        if range.is_none() && text.chars().count() == 1 && try_auto_close(self, text, cx) {
            reveal_caret(self, cx);
            return;
        }
        if range.is_none()
            && matches!(text, "}" | "]" | ")")
            && self.editable()
            && self.selections.len() == 1
            && self.primary_selection().is_empty()
        {
            let head = self.primary_selection().head;
            let line = self.model.line(head.line);
            let prefix: String = line.chars().take(head.column).collect();
            if !prefix.is_empty() && prefix.chars().all(|ch| ch == ' ' || ch == '\t') {
                self.model_op(cx, |model| model.dedent_current_line());
            }
        }
        if had_marked || self.ime_active_session.is_some() {
            let session = self.ime_active_session.take().unwrap_or_else(|| {
                self.ime_session_counter = self.ime_session_counter.wrapping_add(1).max(1);
                self.ime_session_counter
            });
            self.ime_change_session = Some(session);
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
        if self.ime_active_session.is_none() {
            self.ime_session_counter = self.ime_session_counter.wrapping_add(1).max(1);
            self.ime_active_session = Some(self.ime_session_counter);
        }
        self.ime_change_session = self.ime_active_session;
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
        let top = frame.text_origin.y
            + frame.line_height * view_line as f32
            + px(self.view_zones.offset_before_line(start.line))
            - self.scroll_top;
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
