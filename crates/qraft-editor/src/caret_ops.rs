//! 光标相关编辑命令：`moveSelectedText`（左右移动选区）与 `transposeLetters`。
//!
//! 移植自 rscode `editor/caret_operations.rs`（Apache-2.0）。

use crate::cursor::{left, right};
use crate::edit::{Replace, TextModel, text_between};
use crate::{Position, Selection};

impl TextModel {
    /// 把单行选区与相邻字符交换（向左或向右移动一列）。
    pub fn move_selected_text(&mut self, left: bool) -> bool {
        let mut edits = Vec::new();
        let mut selections = Vec::with_capacity(self.selections.len());
        for &selection in &self.selections {
            let (start, end) = (selection.start(), selection.end());
            if start.line != end.line || selection.is_empty() {
                selections.push(selection);
                continue;
            }
            let line = start.line;
            let line_len = self.document.line_len(line);
            if (left && start.column == 0) || (!left && end.column == line_len) {
                selections.push(selection);
                continue;
            }
            if left {
                let before =
                    text_between(&self.document, Position::new(line, start.column - 1), start);
                edits.push(Replace::new(
                    Position::new(line, start.column - 1),
                    start,
                    String::new(),
                ));
                edits.push(Replace::new(end, end, before));
            } else {
                let after = text_between(&self.document, end, Position::new(line, end.column + 1));
                edits.push(Replace::new(
                    end,
                    Position::new(line, end.column + 1),
                    String::new(),
                ));
                edits.push(Replace::new(start, start, after));
            }
            let shift = |position: Position| {
                Position::new(
                    line,
                    if left {
                        position.column.saturating_sub(1)
                    } else {
                        position.column + 1
                    },
                )
            };
            selections.push(Selection {
                anchor: shift(start),
                head: shift(end),
            });
        }
        if edits.is_empty() {
            return false;
        }
        let applied = self.apply_edits_selecting(edits, selections);
        !applied.is_empty()
    }

    /// 空光标交换左右字符；行尾时交换光标前两个字符，跨行时包含换行。
    pub fn transpose_letters(&mut self) -> bool {
        let lines = self.document.lines.clone();
        let mut edits = Vec::new();
        let mut selections = Vec::with_capacity(self.selections.len());
        for &selection in &self.selections {
            if !selection.is_empty() {
                selections.push(selection);
                continue;
            }
            let position = selection.head;
            let line_len = self.document.line_len(position.line);
            if position.line == 0
                && (position.column == 0 || (position.column == 1 && line_len == 1))
            {
                selections.push(selection);
                continue;
            }
            let end = if position.column == line_len {
                position
            } else {
                right(&lines, position)
            };
            let middle = left(&lines, end);
            let begin = left(&lines, middle);
            let swapped = format!(
                "{}{}",
                text_between(&self.document, middle, end),
                text_between(&self.document, begin, middle)
            );
            let after = crate::edit::end_of(begin, &swapped);
            edits.push(Replace::new(begin, end, swapped));
            selections.push(Selection::caret(after));
        }
        if edits.is_empty() {
            return false;
        }
        let applied = self.apply_edits_selecting(edits, selections);
        !applied.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selection(
        (anchor_line, anchor_column, head_line, head_column): (usize, usize, usize, usize),
    ) -> Selection {
        Selection {
            anchor: Position::new(anchor_line - 1, anchor_column - 1),
            head: Position::new(head_line - 1, head_column - 1),
        }
    }

    fn move_caret(
        left: bool,
        given: (usize, usize, usize, usize),
        expected_line: &str,
        expected: (usize, usize, usize, usize),
    ) {
        let mut model = TextModel::new("012345");
        model.set_selections(vec![selection(given)]);
        assert!(model.move_selected_text(left));
        assert_eq!(model.text(), expected_line);
        assert_eq!(model.selections(), &[selection(expected)]);
    }

    #[test]
    fn move_selected_text_swaps_it_with_the_char_beside_it() {
        move_caret(true, (1, 3, 1, 5), "023145", (1, 2, 1, 4));
        move_caret(false, (1, 3, 1, 5), "014235", (1, 4, 1, 6));
    }

    #[test]
    fn move_selected_text_stops_at_line_edges() {
        let mut model = TextModel::new("012345");
        model.set_selections(vec![selection((1, 1, 1, 1))]);
        assert!(!model.move_selected_text(true));
        model.set_selections(vec![selection((1, 5, 1, 7))]);
        assert!(!model.move_selected_text(false));
    }

    fn transpose(text: &str, at: (usize, usize)) -> (String, (usize, usize)) {
        let mut model = TextModel::new(text);
        model.set_selections(vec![selection((at.0, at.1, at.0, at.1))]);
        let changed = model.transpose_letters();
        let head = model.primary_selection().head;
        (
            if changed {
                model.text()
            } else {
                text.to_string()
            },
            (head.line + 1, head.column + 1),
        )
    }

    #[test]
    fn transpose_letters_swaps_around_cursor_or_before_line_end() {
        assert_eq!(transpose("abc", (1, 2)), ("bac".into(), (1, 3)));
        assert_eq!(transpose("abc", (1, 4)), ("acb".into(), (1, 4)));
        assert_eq!(transpose("abc", (1, 1)), ("abc".into(), (1, 1)));
        assert_eq!(transpose("a", (1, 2)), ("a".into(), (1, 2)));
        assert_eq!(transpose("ab\ncd", (2, 1)), ("abc\nd".into(), (2, 1)));
    }
}
