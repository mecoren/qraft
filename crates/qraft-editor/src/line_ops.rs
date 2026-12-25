//! 行操作：复制、排序、去重、反转、插行与字符转置（对齐 `lines_operations.rs`）。

use std::collections::HashSet;

use crate::edit::{Replace, TextModel};
use crate::indentation::indent_for_new_line;
use crate::selection::{Position, Selection};

fn line_len(lines: &[String], line: usize) -> usize {
    lines[line].chars().count()
}

fn text_between(lines: &[String], start: Position, end: Position) -> String {
    let mut out = String::new();
    for line in start.line..=end.line.min(lines.len().saturating_sub(1)) {
        let text = &lines[line];
        let chars: Vec<char> = text.chars().collect();
        if line == start.line && line == end.line {
            out.extend(
                &chars[start.column.min(chars.len())
                    ..end
                        .column
                        .min(chars.len())
                        .max(start.column.min(chars.len()))],
            );
            break;
        }
        if line == start.line {
            out.extend(&chars[start.column.min(chars.len())..]);
            out.push('\n');
        } else if line == end.line {
            out.extend(&chars[..end.column.min(chars.len())]);
        } else {
            out.push_str(text);
            out.push('\n');
        }
    }
    out
}

fn with_end(selection: Selection, end: Position) -> Selection {
    let start = selection.start();
    if selection.head < selection.anchor {
        Selection {
            anchor: end,
            head: start,
        }
    } else {
        Selection {
            anchor: start,
            head: end,
        }
    }
}

fn whole_document_for_one_line(lines: &[String], selections: &[Selection]) -> Vec<Selection> {
    if selections.len() == 1 && selections[0].start().line == selections[0].end().line {
        let last = lines.len() - 1;
        return vec![Selection {
            anchor: Position::new(0, 0),
            head: Position::new(last, line_len(lines, last)),
        }];
    }
    selections.to_vec()
}

fn lines_to_remove(selections: &[Selection]) -> Vec<(usize, usize, usize)> {
    let mut operations: Vec<(usize, usize, usize)> = selections
        .iter()
        .map(|selection| {
            let (start, end) = (selection.start(), selection.end());
            let last = if start.line < end.line && end.column == 0 {
                end.line - 1
            } else {
                end.line
            };
            (start.line, last, selection.head.column)
        })
        .collect();
    operations.sort_by_key(|&(first, last, _)| (first, last));
    let mut merged = Vec::new();
    let mut previous = operations[0];
    for &operation in &operations[1..] {
        if previous.1 + 1 >= operation.0 {
            previous.1 = previous.1.max(operation.1);
        } else {
            merged.push(previous);
            previous = operation;
        }
    }
    merged.push(previous);
    merged
}

impl TextModel {
    /// `copyLinesUp` / `copyLinesDown`：把选区覆盖的行复制到上方或下方，光标保持在原文本上。
    pub fn copy_lines(&mut self, down: bool) -> bool {
        let lines = self.document().lines.clone();
        let selections = self.selections().to_vec();
        if selections.is_empty() {
            return false;
        }
        let mut order: Vec<usize> = (0..selections.len()).collect();
        order.sort_by_key(|&index| (selections[index].start(), selections[index].end()));
        let mut ignored = vec![false; selections.len()];
        let mut previous = order[0];
        for &current in &order[1..] {
            if selections[previous].end().line != selections[current].start().line {
                continue;
            }
            if previous < current {
                ignored[current] = true;
            } else {
                ignored[previous] = true;
                previous = current;
            }
        }
        let mut edits: Vec<(Replace, usize, usize)> = Vec::new(); // (edit, insertion line count, source start line)
        for &index in &order {
            if ignored[index] {
                continue;
            }
            let mut s = selections[index];
            if s.start().line < s.end().line && s.end().column == 0 {
                let above = s.end().line - 1;
                s = with_end(s, Position::new(above, line_len(&lines, above)));
            }
            let source: String = lines[s.start().line..=s.end().line].join("\n");
            if down {
                let insert = format!("{source}\n");
                let inserted_lines = insert.chars().filter(|&c| c == '\n').count().max(1);
                let at = Position::new(s.start().line, 0);
                edits.push((Replace::new(at, at, insert), inserted_lines, s.start().line));
            } else {
                let insert = format!("\n{source}");
                let inserted_lines = insert.chars().filter(|&c| c == '\n').count().max(1);
                let at = Position::new(s.end().line, line_len(&lines, s.end().line));
                edits.push((Replace::new(at, at, insert), inserted_lines, s.end().line));
            }
        }
        if edits.is_empty() {
            return false;
        }
        let mut new_selections = selections;
        if down {
            for selection in &mut new_selections {
                let shift: usize = edits
                    .iter()
                    .filter(|(edit, _, _)| edit.start.line <= selection.start().line)
                    .map(|(_, count, _)| *count)
                    .sum();
                selection.anchor.line += shift;
                selection.head.line += shift;
            }
        } else {
            for selection in &mut new_selections {
                let shift: usize = edits
                    .iter()
                    .filter(|(edit, _, _)| selection.start().line > edit.start.line)
                    .map(|(_, count, _)| *count)
                    .sum();
                selection.anchor.line += shift;
                selection.head.line += shift;
            }
        }
        let replace_edits: Vec<Replace> = edits.into_iter().map(|(edit, _, _)| edit).collect();
        self.apply_edits_selecting(replace_edits, new_selections);
        true
    }

    /// `duplicateSelection`：空选区复制当前行到下方；非空选区把文本复制到选区之后并选中副本。
    pub fn duplicate_selection(&mut self) -> bool {
        if self.selections().iter().any(Selection::is_empty) {
            return self.copy_lines(true);
        }
        let lines = self.document().lines.clone();
        let selections = self.selections().to_vec();
        let mut edits = Vec::new();
        let mut next_selections = Vec::with_capacity(selections.len());
        for selection in &selections {
            let text = text_between(&lines, selection.start(), selection.end());
            let end = selection.end();
            let inserted_end = crate::edit::end_of(end, &text);
            edits.push(Replace::new(end, end, text));
            next_selections.push(Selection {
                anchor: end,
                head: inserted_end,
            });
        }
        self.apply_edits_selecting(edits, next_selections);
        true
    }

    /// `sortLinesAscending` / `sortLinesDescending`。
    pub fn sort_lines(&mut self, descending: bool) -> bool {
        let lines = self.document().lines.clone();
        let selections = whole_document_for_one_line(&lines, self.selections());
        let mut edits = Vec::new();
        for &selection in &selections {
            let start = selection.start().line;
            let end = match selection.end().column {
                0 => match selection.end().line.checked_sub(1) {
                    Some(end) => end,
                    None => return false,
                },
                _ => selection.end().line,
            };
            if start >= end {
                return false;
            }
            let before: Vec<String> = lines[start..=end].to_vec();
            let mut after = before.clone();
            after.sort_by(|a, b| {
                let (a, b) = (a.to_lowercase(), b.to_lowercase());
                a.cmp(&b).then_with(|| a.cmp(&b))
            });
            if descending {
                after.reverse();
            }
            if before == after {
                return false;
            }
            edits.push(Replace::new(
                Position::new(start, 0),
                Position::new(end, line_len(&lines, end)),
                after.join("\n"),
            ));
        }
        if edits.is_empty() {
            return false;
        }
        self.apply_edits_tracked(edits);
        true
    }

    /// `deleteDuplicateLines`：每个选区内相同行只保留第一行。
    pub fn delete_duplicate_lines(&mut self) -> bool {
        let lines = self.document().lines.clone();
        if lines.len() == 1 && lines[0].is_empty() {
            return false;
        }
        let selections = whole_document_for_one_line(&lines, self.selections());
        let mut edits = Vec::new();
        for &selection in &selections {
            let start = selection.start().line;
            let mut end = selection.end().line;
            if start < end && selection.end().column == 0 {
                end -= 1;
            }
            let mut seen = HashSet::new();
            let kept: Vec<&str> = lines[start..=end]
                .iter()
                .map(String::as_str)
                .filter(|line| seen.insert(*line))
                .collect();
            let replacement = kept.join("\n");
            let current = lines[start..=end].join("\n");
            if replacement != current {
                edits.push(Replace::new(
                    Position::new(start, 0),
                    Position::new(end, line_len(&lines, end)),
                    replacement,
                ));
            }
        }
        if edits.is_empty() {
            return false;
        }
        self.apply_edits_tracked(edits);
        true
    }

    /// `reverseLines`：每个选区内的行逆序，光标随所在行移动。
    pub fn reverse_lines(&mut self) -> bool {
        let lines = self.document().lines.clone();
        let original = self.selections().to_vec();
        let selections = whole_document_for_one_line(&lines, &original);
        let mut edits = Vec::new();
        let mut next_selections = Vec::with_capacity(original.len());
        for (selection, original_sel) in selections.into_iter().zip(original.iter()) {
            let start_line = selection.start().line;
            let mut end_line = selection.end().line;
            if start_line < end_line && selection.end().column == 0 {
                end_line -= 1;
            }
            if end_line == lines.len() - 1 && start_line < end_line && lines[end_line].is_empty() {
                end_line -= 1;
            }
            if start_line >= end_line {
                next_selections.push(*original_sel);
                continue;
            }
            let reversed: Vec<&str> = lines[start_line..=end_line]
                .iter()
                .rev()
                .map(String::as_str)
                .collect();
            edits.push(Replace::new(
                Position::new(start_line, 0),
                Position::new(end_line, line_len(&lines, end_line)),
                reversed.join("\n"),
            ));
            let moved_line = |line: usize| {
                if line <= end_line {
                    end_line + start_line - line
                } else {
                    line
                }
            };
            next_selections.push(if original_sel.is_empty() {
                Selection::caret(Position::new(
                    moved_line(original_sel.head.line),
                    original_sel.head.column,
                ))
            } else {
                Selection {
                    anchor: Position::new(
                        moved_line(original_sel.anchor.line),
                        original_sel.anchor.column,
                    ),
                    head: Position::new(
                        moved_line(original_sel.head.line),
                        original_sel.head.column,
                    ),
                }
            });
        }
        if edits.is_empty() {
            return false;
        }
        self.apply_edits_selecting(edits, next_selections);
        true
    }

    /// 在每行上方插入新行（Enter at the end of the line above）。
    pub fn insert_line_before(&mut self) -> bool {
        let indentation = self.document().indentation;
        let lines = self.document().lines.clone();
        let selections = self.selections().to_vec();
        let mut edits = Vec::new();
        for selection in &selections {
            let line = selection.head.line.min(lines.len().saturating_sub(1));
            if line == 0 {
                edits.push(Replace::new(Position::new(0, 0), Position::new(0, 0), "\n"));
            } else {
                let previous = &lines[line - 1];
                let indent = indent_for_new_line(previous, indentation);
                let at = Position::new(line - 1, line_len(&lines, line - 1));
                edits.push(Replace::new(at, at, format!("\n{indent}")));
            }
        }
        if edits.is_empty() {
            return false;
        }
        self.apply_edits(edits);
        true
    }

    /// 在每行下方插入新行（Enter at line end）。
    pub fn insert_line_after(&mut self) -> bool {
        let indentation = self.document().indentation;
        let lines = self.document().lines.clone();
        let selections = self.selections().to_vec();
        let mut edits = Vec::new();
        for selection in &selections {
            let line = selection.head.line.min(lines.len().saturating_sub(1));
            let indent = indent_for_new_line(&lines[line], indentation);
            let at = Position::new(line, line_len(&lines, line));
            edits.push(Replace::new(at, at, format!("\n{indent}")));
        }
        if edits.is_empty() {
            return false;
        }
        self.apply_edits(edits);
        true
    }

    /// `transpose`：交换光标两侧字符；行尾时交换最后一个字符与换行符。
    pub fn transpose(&mut self) -> bool {
        let lines = self.document().lines.clone();
        let mut edits = Vec::new();
        for &selection in self.selections() {
            if !selection.is_empty() {
                continue;
            }
            let at = selection.head;
            let len = line_len(&lines, at.line);
            let start = Position::new(at.line, at.column.saturating_sub(1));
            if at.column >= len {
                if at.line + 1 >= lines.len() || at.column == 0 {
                    continue;
                }
                let end = Position::new(at.line + 1, 0);
                let swapped: String = text_between(&lines, start, end).chars().rev().collect();
                edits.push(Replace::new(start, end, swapped));
            } else if at.column > 0 {
                let end = Position::new(at.line, at.column + 1);
                let swapped: String = text_between(&lines, start, end).chars().rev().collect();
                edits.push(Replace::new(start, end, swapped));
            }
        }
        if edits.is_empty() {
            return false;
        }
        self.apply_edits(edits);
        true
    }
}

/// 供 `delete_lines` 使用的多选区版本（在 `text_ops` 之外保留旧实现的可测试行为）。
pub(crate) fn delete_lines_multi(model: &mut TextModel) -> bool {
    let lines = model.document().lines.clone();
    if lines.len() == 1 && lines[0].is_empty() {
        return false;
    }
    let selections = model.selections().to_vec();
    if selections.is_empty() {
        return false;
    }
    let mut edits = Vec::new();
    let mut carets = Vec::new();
    let mut lines_deleted = 0;
    for (first, last, column) in lines_to_remove(&selections) {
        let (mut start, mut end) = (
            Position::new(first, 0),
            Position::new(last, line_len(&lines, last)),
        );
        if last < lines.len() - 1 {
            end = Position::new(last + 1, 0);
        } else if first > 0 {
            start = Position::new(first - 1, line_len(&lines, first - 1));
        }
        edits.push(Replace::new(start, end, String::new()));
        let replaced_line = start.line.saturating_sub(lines_deleted);
        carets.push(Selection::caret(Position::new(
            replaced_line,
            column.min(model.document().line_len(replaced_line)),
        )));
        lines_deleted += last - first + 1;
    }
    if edits.is_empty() {
        return false;
    }
    model.apply_edits_selecting(edits, carets);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Indentation, LanguageConfig};

    fn model(text: &str) -> TextModel {
        TextModel::new(text)
    }

    #[test]
    fn copy_lines_moves_original_selection_with_text() {
        let mut m = model("a\nb\nc");
        m.set_selection(Selection::caret(Position::new(1, 1)));
        assert!(m.copy_lines(true));
        assert_eq!(m.text(), "a\nb\nb\nc");
        assert_eq!(m.primary_selection().head.line, 2);
        assert!(m.copy_lines(false));
        assert_eq!(m.text(), "a\nb\nb\nb\nc");
        assert_eq!(m.primary_selection().head.line, 2);
    }

    #[test]
    fn duplicate_selection_copies_selected_text_after_itself() {
        let mut m = model("abc def");
        m.set_selections(vec![Selection {
            anchor: Position::new(0, 0),
            head: Position::new(0, 3),
        }]);
        assert!(m.duplicate_selection());
        assert_eq!(m.text(), "abcabc def");
    }

    #[test]
    fn sort_and_reverse_and_dedupe_lines() {
        let mut m = model("b\na\nc");
        m.set_selection(Selection::caret(Position::new(1, 0)));
        assert!(m.sort_lines(false));
        assert_eq!(m.text(), "a\nb\nc");
        assert!(!m.sort_lines(false));
        assert!(m.sort_lines(true));
        assert_eq!(m.text(), "c\nb\na");
        assert!(m.reverse_lines());
        assert_eq!(m.text(), "a\nb\nc");

        let mut m = model("a\nb\na\nc\nb");
        m.set_selection(Selection {
            anchor: Position::new(0, 0),
            head: Position::new(4, 1),
        });
        assert!(m.delete_duplicate_lines());
        assert_eq!(m.text(), "a\nb\nc");
    }

    #[test]
    fn insert_line_before_and_after_with_indent() {
        let mut m = TextModel::with_config(
            "if a {",
            LanguageConfig::for_id("rust"),
            Indentation::default(),
            None,
        );
        m.set_selection(Selection::caret(Position::new(0, 3)));
        assert!(m.insert_line_after());
        assert_eq!(m.text(), "if a {\n    ");
        assert_eq!(m.primary_selection().head, Position::new(1, 4));
        let mut m = model("one\ntwo");
        m.set_selection(Selection::caret(Position::new(1, 1)));
        assert!(m.insert_line_before());
        assert_eq!(m.text(), "one\n\ntwo");
        assert_eq!(m.primary_selection().head, Position::new(1, 0));
    }

    #[test]
    fn insert_final_new_line_appends_eol_and_keeps_selection() {
        let mut m = TextModel::new("a\nbc");
        m.set_selections(vec![Selection {
            anchor: Position::new(0, 0),
            head: Position::new(1, 2),
        }]);
        assert!(m.insert_final_new_line());
        assert_eq!(m.text(), "a\nbc\n");
        assert_eq!(
            m.primary_selection(),
            Selection {
                anchor: Position::new(0, 0),
                head: Position::new(1, 2),
            }
        );
        m.set_eol(crate::config::Eol::Crlf);
        assert!(m.insert_final_new_line());
        assert_eq!(m.text(), "a\r\nbc\r\n\r\n");
    }

    #[test]
    fn transpose_swaps_characters_and_line_break() {
        let mut m = model("ab");
        m.set_selection(Selection::caret(Position::new(0, 1)));
        assert!(m.transpose());
        assert_eq!(m.text(), "ba");
        assert_eq!(m.primary_selection().head, Position::new(0, 2));
        let mut m = model("ab\ncd");
        m.set_selection(Selection::caret(Position::new(0, 2)));
        assert!(m.transpose());
        assert_eq!(m.text(), "a\nbcd");
    }

    #[test]
    fn delete_lines_removes_all_selected_spans_and_keeps_column() {
        let mut m = model("one\ntwo\nthree\nfour");
        m.set_selections(vec![
            Selection::caret(Position::new(1, 1)),
            Selection::caret(Position::new(3, 2)),
        ]);
        assert!(delete_lines_multi(&mut m));
        assert_eq!(m.text(), "one\nthree");
    }
}
