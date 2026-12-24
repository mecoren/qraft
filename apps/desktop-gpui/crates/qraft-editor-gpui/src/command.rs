//! 编辑器命令层：按键、菜单与外部 API 共用同一套 [`EditorCommand`]。
//!
//! 参考 rscode `editor/commands.rs` 与 VS Code 编辑器命令集，覆盖查找替换、行操作、
//! 多光标、扩选、评论、大小写、折叠与剪贴板；宿主可以调用 [`CodeEditorState::execute`]。

use gpui::{ClipboardItem, Context, Keystroke, Window};
use qraft_editor::search::{FindOptions, find_matches};
use qraft_editor::smart_select::word_range_at;
use qraft_editor::{CaseTransform, Position as ModelPosition, Selection, TextModel};

use super::CodeEditorState;

/// 编辑器命令。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorCommand {
    Undo,
    Redo,
    SelectAll,
    Copy,
    Cut,
    Paste,
    DeleteWordLeft,
    DeleteWordRight,
    MoveLinesUp,
    MoveLinesDown,
    DuplicateLines,
    DeleteLines,
    JoinLines,
    ToggleLineComment,
    SelectLine,
    AddCursorAbove,
    AddCursorBelow,
    SelectNextOccurrence,
    SelectAllOccurrences,
    ExpandSelection,
    ShrinkSelection,
    TransformUpper,
    TransformLower,
    TransformTitle,
    TransformSnake,
    TransformCamel,
    TransformPascal,
    TransformKebab,
    FoldAll,
    UnfoldAll,
    ToggleFold,
    ToggleWordWrap,
    Find,
    Replace,
    FindNext,
    FindPrevious,
    CloseFind,
    RemoveUnusualLineTerminators,
}

/// 根据按键解析命令；不认识的按键返回 `None`，交给文本输入处理。
#[must_use]
pub fn command_for_keystroke(keystroke: &Keystroke) -> Option<EditorCommand> {
    let key = keystroke.key.to_ascii_lowercase();
    let modifiers = keystroke.modifiers;
    let cmd = modifiers.control || modifiers.platform;
    let shift = modifiers.shift;
    let alt = modifiers.alt;
    match (key.as_str(), cmd, shift, alt) {
        ("f", true, false, false) => Some(EditorCommand::Find),
        ("h", true, false, false) => Some(EditorCommand::Replace),
        ("f3", _, true, _) => Some(EditorCommand::FindPrevious),
        ("f3", _, false, _) => Some(EditorCommand::FindNext),
        ("d", true, false, false) => Some(EditorCommand::SelectNextOccurrence),
        ("l", true, true, false) => Some(EditorCommand::SelectAllOccurrences),
        ("l", true, false, false) => Some(EditorCommand::SelectLine),
        ("k", true, true, false) => Some(EditorCommand::DeleteLines),
        ("/", true, _, _) => Some(EditorCommand::ToggleLineComment),
        ("z", false, _, true) => Some(EditorCommand::ToggleWordWrap),
        ("z", true, false, false) => Some(EditorCommand::Undo),
        ("z", true, true, false) | ("y", true, false, false) => Some(EditorCommand::Redo),
        ("a", true, false, false) => Some(EditorCommand::SelectAll),
        ("c", true, false, false) => Some(EditorCommand::Copy),
        ("x", true, false, false) => Some(EditorCommand::Cut),
        ("v", true, false, false) => Some(EditorCommand::Paste),
        ("backspace", true, false, false) => Some(EditorCommand::DeleteWordLeft),
        ("delete", true, false, false) => Some(EditorCommand::DeleteWordRight),
        ("arrowup" | "up", false, false, true) => Some(EditorCommand::MoveLinesUp),
        ("arrowdown" | "down", false, false, true) => Some(EditorCommand::MoveLinesDown),
        ("arrowdown" | "down", false, true, true) => Some(EditorCommand::DuplicateLines),
        ("arrowup" | "up", true, false, true) => Some(EditorCommand::AddCursorAbove),
        ("arrowdown" | "down", true, false, true) => Some(EditorCommand::AddCursorBelow),
        ("arrowright" | "right", false, true, true) => Some(EditorCommand::ExpandSelection),
        ("arrowleft" | "left", false, true, true) => Some(EditorCommand::ShrinkSelection),
        _ => None,
    }
}

/// 智能扩选状态：上下扩展时保留候选栈。
#[derive(Clone, Debug)]
pub(crate) struct SmartSelectState {
    pub(crate) ranges: Vec<Selection>,
    pub(crate) index: usize,
}

impl CodeEditorState {
    /// 执行命令；返回是否处理成功。
    pub fn execute(
        &mut self,
        command: EditorCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match command {
            EditorCommand::Undo => {
                self.undo(cx);
                true
            }
            EditorCommand::Redo => {
                self.redo(cx);
                true
            }
            EditorCommand::SelectAll => {
                self.select_all(cx);
                true
            }
            EditorCommand::Copy => {
                self.copy_selections(cx);
                true
            }
            EditorCommand::Cut => self.cut_selections(cx),
            EditorCommand::Paste => self.paste_clipboard(cx),
            EditorCommand::DeleteWordLeft => self.model_path(|m| m.delete_word_left(), cx),
            EditorCommand::DeleteWordRight => self.model_path(|m| m.delete_word_right(), cx),
            EditorCommand::MoveLinesUp => self.model_path(|m| m.move_lines(false), cx),
            EditorCommand::MoveLinesDown => self.model_path(|m| m.move_lines(true), cx),
            EditorCommand::DuplicateLines => self.model_path(TextModel::duplicate_lines, cx),
            EditorCommand::DeleteLines => self.model_path(TextModel::delete_lines, cx),
            EditorCommand::JoinLines => self.model_path(TextModel::join_lines, cx),
            EditorCommand::ToggleLineComment => self.toggle_comment(cx),
            EditorCommand::SelectLine => {
                self.select_lines(cx);
                true
            }
            EditorCommand::AddCursorAbove => {
                super::input::add_vertical_cursor(self, false, cx);
                true
            }
            EditorCommand::AddCursorBelow => {
                super::input::add_vertical_cursor(self, true, cx);
                true
            }
            EditorCommand::SelectNextOccurrence => {
                self.select_next_occurrence(cx);
                true
            }
            EditorCommand::SelectAllOccurrences => {
                self.select_all_occurrences(cx);
                true
            }
            EditorCommand::ExpandSelection => {
                self.smart_select(true, cx);
                true
            }
            EditorCommand::ShrinkSelection => {
                self.smart_select(false, cx);
                true
            }
            EditorCommand::TransformUpper => {
                self.model_path(|m| m.transform_case(CaseTransform::Upper), cx)
            }
            EditorCommand::TransformLower => {
                self.model_path(|m| m.transform_case(CaseTransform::Lower), cx)
            }
            EditorCommand::TransformTitle => {
                self.model_path(|m| m.transform_case(CaseTransform::Title), cx)
            }
            EditorCommand::TransformSnake => {
                self.model_path(|m| m.transform_case(CaseTransform::Snake), cx)
            }
            EditorCommand::TransformCamel => {
                self.model_path(|m| m.transform_case(CaseTransform::Camel), cx)
            }
            EditorCommand::TransformPascal => {
                self.model_path(|m| m.transform_case(CaseTransform::Pascal), cx)
            }
            EditorCommand::TransformKebab => {
                self.model_path(|m| m.transform_case(CaseTransform::Kebab), cx)
            }
            EditorCommand::FoldAll => {
                self.fold_all(cx);
                true
            }
            EditorCommand::UnfoldAll => {
                self.unfold_all(cx);
                true
            }
            EditorCommand::ToggleFold => {
                self.toggle_fold_at_cursor(cx);
                true
            }
            EditorCommand::ToggleWordWrap => {
                let wrap = !self.soft_wrap;
                self.set_soft_wrap(wrap, window, cx);
                true
            }
            EditorCommand::Find => {
                self.open_find(false, cx);
                true
            }
            EditorCommand::Replace => {
                self.open_find(true, cx);
                true
            }
            EditorCommand::FindNext => {
                self.find_step(true, cx);
                true
            }
            EditorCommand::FindPrevious => {
                self.find_step(false, cx);
                true
            }
            EditorCommand::CloseFind => {
                self.close_find(cx);
                true
            }
            EditorCommand::RemoveUnusualLineTerminators => self.remove_unusual_line_terminators(cx),
        }
    }

    fn model_path(
        &mut self,
        op: impl FnOnce(&mut TextModel) -> bool,
        cx: &mut Context<Self>,
    ) -> bool {
        self.model_op(cx, op)
    }

    fn copy_selections(&mut self, cx: &mut Context<Self>) {
        let text = self.selections_clipboard_text();
        if !text.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    fn cut_selections(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.editable() {
            return false;
        }
        self.copy_selections(cx);
        self.model_path(
            |model| {
                let before = model.text_lf();
                model.backspace();
                model.text_lf() != before
            },
            cx,
        )
    }

    fn paste_clipboard(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.editable() {
            return false;
        }
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return false;
        };
        let texts: Vec<String> = text
            .split('\n')
            .map(|line| line.trim_end_matches('\r').to_string())
            .collect();
        let changed = if self.selections.len() > 1 && texts.len() == self.selections.len() {
            self.model_op(cx, |model| model.insert_per_selection(&texts))
        } else {
            self.insert_text(&text, cx);
            true
        };
        if changed {
            self.reveal_caret_now(cx);
        }
        changed
    }

    fn selections_clipboard_text(&self) -> String {
        let inner = self.model.borrow();
        let document = inner.text.document();
        let text = document.text_lf();
        let mut parts = Vec::new();
        for selection in &self.selections {
            if selection.is_empty() {
                continue;
            }
            let start = document.position_to_offset(selection.start());
            let end = document.position_to_offset(selection.end());
            let start_byte = char_to_byte(&text, start);
            let end_byte = char_to_byte(&text, end);
            parts.push(text[start_byte..end_byte].to_string());
        }
        parts.join("\n")
    }

    fn toggle_comment(&mut self, cx: &mut Context<Self>) -> bool {
        self.model_op(cx, |model| {
            let before = model.text_lf();
            model.toggle_line_comment();
            model.text_lf() != before
        })
    }

    fn select_lines(&mut self, cx: &mut Context<Self>) {
        let selections: Vec<Selection> = {
            let inner = self.model.borrow();
            let document = inner.text.document();
            self.selections
                .iter()
                .map(|selection| {
                    let start_line = selection.start().line;
                    let end = selection.end();
                    let end_line = if end.column == 0 && end.line > start_line {
                        end.line - 1
                    } else {
                        end.line
                    };
                    Selection {
                        anchor: ModelPosition::new(start_line, 0),
                        head: ModelPosition::new(end_line, document.line_len(end_line)),
                    }
                })
                .collect()
        };
        self.selections = selections;
        self.normalize_state_selections();
        cx.notify();
    }

    fn select_next_occurrence(&mut self, cx: &mut Context<Self>) {
        let Some(selection) = self.selections.first().copied() else {
            return;
        };
        let (query, already_selected) = if selection.is_empty() {
            let word = {
                let inner = self.model.borrow();
                word_range_at(inner.text.document(), selection.head)
            };
            let Some(word) = word else {
                return;
            };
            self.selections = vec![word];
            self.normalize_state_selections();
            cx.notify();
            return;
        } else {
            let text = self.selection_text(selection);
            (text, true)
        };
        if !already_selected || query.is_empty() {
            return;
        }
        let matches = {
            let inner = self.model.borrow();
            find_matches(
                inner.text.document(),
                &query,
                FindOptions {
                    case_sensitive: true,
                    whole_word: false,
                    regex: false,
                },
            )
        };
        let Ok(matches) = matches else {
            return;
        };
        let current_end = selection.end();
        let next = matches
            .iter()
            .map(|matched| Selection {
                anchor: matched.start,
                head: matched.end,
            })
            .find(|candidate| {
                candidate.start() >= current_end
                    && !self.selections.iter().any(|existing| existing == candidate)
            })
            .or_else(|| {
                matches
                    .iter()
                    .map(|matched| Selection {
                        anchor: matched.start,
                        head: matched.end,
                    })
                    .find(|candidate| !self.selections.iter().any(|existing| existing == candidate))
            });
        if let Some(next) = next {
            self.selections.push(next);
            self.normalize_state_selections();
            cx.notify();
        }
    }

    fn select_all_occurrences(&mut self, cx: &mut Context<Self>) {
        let Some(selection) = self.selections.first().copied() else {
            return;
        };
        if selection.is_empty() {
            let word = {
                let inner = self.model.borrow();
                word_range_at(inner.text.document(), selection.head)
            };
            let Some(word) = word else {
                return;
            };
            self.selections = vec![word];
        }
        let query = self.selection_text(self.selections[0]);
        if query.is_empty() {
            cx.notify();
            return;
        }
        let matches = {
            let inner = self.model.borrow();
            find_matches(
                inner.text.document(),
                &query,
                FindOptions {
                    case_sensitive: true,
                    whole_word: true,
                    regex: false,
                },
            )
        };
        if let Ok(matches) = matches
            && !matches.is_empty()
        {
            self.selections = matches
                .into_iter()
                .map(|matched| Selection {
                    anchor: matched.start,
                    head: matched.end,
                })
                .collect();
            self.normalize_state_selections();
        }
        cx.notify();
    }

    fn smart_select(&mut self, forward: bool, cx: &mut Context<Self>) {
        let current = self.selections.clone();
        let valid = self
            .smart_select
            .as_ref()
            .is_some_and(|stack| stack.ranges.get(stack.index) == current.first());
        if valid {
            if let Some(stack) = self.smart_select.as_mut() {
                if forward {
                    if stack.index + 1 < stack.ranges.len() {
                        stack.index += 1;
                    }
                } else {
                    stack.index = stack.index.saturating_sub(1);
                }
                let selected = stack.ranges[stack.index];
                self.selections = vec![selected];
            }
        } else if forward {
            let ranges = {
                let inner = self.model.borrow();
                let Some(selection) = current.first().copied() else {
                    return;
                };
                qraft_editor::smart_select::selection_ranges(inner.text.document(), selection)
            };
            if ranges.is_empty() {
                return;
            }
            let index = if current[0].is_empty() || ranges[0] == current[0] {
                0
            } else if ranges.len() > 1 {
                1
            } else {
                0
            };
            self.smart_select = Some(SmartSelectState {
                ranges: ranges.clone(),
                index,
            });
            self.selections = vec![ranges[index]];
        }
        self.reveal_caret_now(cx);
        cx.notify();
    }

    fn toggle_fold_at_cursor(&mut self, cx: &mut Context<Self>) {
        let line = self.primary_selection().head.line;
        let folded = self
            .folding
            .fold_starting_at(line)
            .is_some_and(|index| self.folding.is_collapsed(index));
        self.set_folded(line, !folded, cx);
    }

    fn reveal_caret_now(&mut self, cx: &mut Context<Self>) {
        super::input::reveal_caret(self, cx);
    }
}

fn char_to_byte(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map_or(text.len(), |(byte, _)| byte)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Keystroke;

    #[test]
    fn keymap_resolves_editor_shortcuts() {
        let ctrl_f = Keystroke::parse("ctrl-f").unwrap();
        assert_eq!(command_for_keystroke(&ctrl_f), Some(EditorCommand::Find));
        let ctrl_d = Keystroke::parse("ctrl-d").unwrap();
        assert_eq!(
            command_for_keystroke(&ctrl_d),
            Some(EditorCommand::SelectNextOccurrence)
        );
        let alt_down = Keystroke::parse("alt-down").unwrap();
        assert_eq!(
            command_for_keystroke(&alt_down),
            Some(EditorCommand::MoveLinesDown)
        );
        let f3 = Keystroke::parse("f3").unwrap();
        assert_eq!(command_for_keystroke(&f3), Some(EditorCommand::FindNext));
    }
}
