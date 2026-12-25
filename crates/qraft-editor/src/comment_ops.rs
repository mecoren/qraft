//! 注释命令：多光标行注释与块注释（对齐 rscode `editor/comment.rs`）。

use std::collections::HashSet;

use crate::cursor;
use crate::edit::{Replace, TextModel, map_offset};
use crate::selection::{Position, Selection};

/// `lineCommentCommand.ts` 的三种模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineCommentKind {
    Toggle,
    ForceAdd,
    ForceRemove,
}

#[derive(Clone, Copy, Debug)]
struct Preflight {
    ignore: bool,
    offset: usize,
    length: usize,
}

fn first_non_whitespace_index(line: &[char]) -> Option<usize> {
    line.iter().position(|&c| c != ' ' && c != '\t')
}

fn index_of(haystack: &[char], needle: &[char], from: isize) -> Option<usize> {
    let last = haystack.len().checked_sub(needle.len())?;
    (from.max(0) as usize..=last).find(|&index| haystack[index..].starts_with(needle))
}

fn last_index_of(haystack: &[char], needle: &[char], from: isize) -> Option<usize> {
    let last = haystack.len().checked_sub(needle.len())?;
    (0..=(from.max(0) as usize).min(last))
        .rev()
        .find(|&index| haystack[index..].starts_with(needle))
}

/// `_haystackHasNeedleAtOffset`：ASCII 字母忽略大小写。
fn has_needle_at_offset(haystack: &[char], needle: &str, offset: usize) -> bool {
    let needle: Vec<char> = needle.chars().collect();
    offset + needle.len() <= haystack.len()
        && haystack[offset..offset + needle.len()]
            .iter()
            .zip(&needle)
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
}

impl TextModel {
    /// 切换主选区及各光标所在行的注释（Ctrl+/）。
    pub fn toggle_line_comment(&mut self) {
        let _ = self.comment_lines(LineCommentKind::Toggle, true, true);
    }

    /// 行注释命令：`Toggle` / `ForceAdd` / `ForceRemove`，支持多光标。
    pub fn comment_lines(
        &mut self,
        kind: LineCommentKind,
        insert_space: bool,
        ignore_empty_lines: bool,
    ) -> bool {
        let language = self.document().language.clone();
        if let Some(token) = language.line_comment.as_deref() {
            let lines = self.document().lines.clone();
            let indent_size = self.document().indentation.indent_size().max(1);
            let mut seen = HashSet::new();
            let mut edits = Vec::new();
            for &selection in self.selections() {
                edits.extend(line_comment_edits(
                    &lines,
                    selection,
                    kind,
                    insert_space,
                    ignore_empty_lines,
                    token,
                    indent_size,
                    &mut seen,
                ));
            }
            if edits.is_empty() {
                return false;
            }
            self.apply_edits_tracked(edits);
            true
        } else if kind == LineCommentKind::Toggle && language.block_comment.is_some() {
            self.block_comment(insert_space)
        } else {
            false
        }
    }

    /// 块注释命令：去掉选区两侧的块注释标记，否则用块注释包裹选区。
    pub fn block_comment(&mut self, insert_space: bool) -> bool {
        let language = self.document().language.clone();
        let Some((start_token, end_token)) = language.block_comment else {
            return false;
        };
        let lines = self.document().lines.clone();
        let selections = self.selections().to_vec();
        let start_chars: Vec<char> = start_token.chars().collect();
        let end_chars: Vec<char> = end_token.chars().collect();
        let _ = &end_token;

        let mut position_edits: Vec<Replace> = Vec::new();
        let mut modes: Vec<SelectionMode> = Vec::new();
        for &selection in &selections {
            let (edits, mode) = block_comment_for_selection(
                &lines,
                selection,
                &start_chars,
                &end_chars,
                insert_space,
            );
            position_edits.extend(edits);
            modes.push(mode);
        }
        if position_edits.is_empty() {
            return false;
        }
        // 定位映射用偏移编辑表（按原始坐标排序）。
        let document = self.document().clone();
        let mut offset_edits: Vec<(usize, usize, usize)> = position_edits
            .iter()
            .map(|edit| {
                let start = document.position_to_offset(edit.start);
                let end = document.position_to_offset(edit.end);
                let inserted = edit.text.replace("\r\n", "\n").replace('\r', "\n");
                (start, end.max(start), inserted.chars().count())
            })
            .collect();
        offset_edits.sort_by_key(|(start, end, _)| (*start, *end));
        let selection_offsets: Vec<(usize, usize)> = modes
            .iter()
            .map(|mode| match mode {
                SelectionMode::Preserve(selection) => {
                    let anchor = document.position_to_offset(selection.anchor);
                    let head = document.position_to_offset(selection.head);
                    (
                        map_offset(anchor, &offset_edits, true),
                        map_offset(head, &offset_edits, true),
                    )
                }
                SelectionMode::AddNonEmpty { start, end } => {
                    let start = document.position_to_offset(*start);
                    let end = document.position_to_offset(*end);
                    (
                        map_offset(start, &offset_edits, false),
                        map_offset(end, &offset_edits, true),
                    )
                }
                SelectionMode::EmptyAdd { at, open_len } => {
                    let at = document.position_to_offset(*at);
                    let mapped = map_offset(at, &offset_edits, true);
                    (mapped + open_len + 1, mapped + open_len + 1)
                }
            })
            .collect();
        self.apply_edits_with_offsets(position_edits, selection_offsets);
        true
    }
}

enum SelectionMode {
    Preserve(Selection),
    AddNonEmpty { start: Position, end: Position },
    EmptyAdd { at: Position, open_len: usize },
}

fn line_comment_edits(
    lines: &[String],
    selection: Selection,
    kind: LineCommentKind,
    insert_space: bool,
    ignore_empty_lines: bool,
    token: &str,
    indent_size: usize,
    seen: &mut HashSet<usize>,
) -> Vec<Replace> {
    let line_count = lines.len();
    let start_line = selection.start().line.min(line_count.saturating_sub(1));
    let mut end_line = selection.end().line.min(line_count.saturating_sub(1));
    if start_line < end_line && selection.end().column == 0 {
        end_line -= 1;
    }
    if end_line < start_line {
        return Vec::new();
    }
    let token_chars: Vec<char> = token.chars().collect();
    let mut preflight: Vec<Preflight> = (start_line..=end_line)
        .map(|_| Preflight {
            ignore: false,
            offset: 0,
            length: token_chars.len(),
        })
        .collect();
    let mut should_remove = kind != LineCommentKind::ForceAdd;
    let mut only_whitespace_lines = true;
    for (index, data) in preflight.iter_mut().enumerate() {
        let line = start_line + index;
        if !seen.insert(line) {
            data.ignore = true;
            continue;
        }
        let content: Vec<char> = lines[line].chars().collect();
        let Some(content_start) = first_non_whitespace_index(&content) else {
            data.offset = content.len();
            data.ignore = ignore_empty_lines;
            continue;
        };
        only_whitespace_lines = false;
        data.offset = content_start;
        data.ignore = false;
        data.length = token_chars.len();
        if should_remove && !has_needle_at_offset(&content, token, content_start) {
            match kind {
                LineCommentKind::Toggle => should_remove = false,
                LineCommentKind::ForceAdd => {}
                LineCommentKind::ForceRemove => data.ignore = true,
            }
        }
        if should_remove && insert_space && !token.ends_with(' ') {
            let comment_end = content_start + data.length;
            if comment_end < content.len() && content[comment_end] == ' ' {
                data.length += 1;
            }
        }
    }
    if kind == LineCommentKind::Toggle && only_whitespace_lines {
        should_remove = false;
        for data in &mut preflight {
            data.ignore = false;
        }
    }
    if preflight.iter().all(|data| data.ignore) {
        return Vec::new();
    }
    if should_remove {
        return preflight
            .iter()
            .enumerate()
            .filter(|(_, data)| !data.ignore)
            .map(|(index, data)| {
                Replace::new(
                    Position::new(start_line + index, data.offset),
                    Position::new(start_line + index, data.offset + data.length),
                    String::new(),
                )
            })
            .collect();
    }
    normalize_insertion_point(lines, &mut preflight, start_line, indent_size);
    let space = if insert_space && !token.ends_with(' ') {
        " "
    } else {
        ""
    };
    preflight
        .iter()
        .enumerate()
        .filter(|(_, data)| !data.ignore)
        .map(|(index, data)| {
            Replace::new(
                Position::new(start_line + index, data.offset),
                Position::new(start_line + index, data.offset),
                format!("{token}{space}"),
            )
        })
        .collect()
}

fn normalize_insertion_point(
    lines: &[String],
    preflight: &mut [Preflight],
    start_line: usize,
    indent_size: usize,
) {
    let indent_size = indent_size.max(1);
    let mut min_visible = usize::MAX;
    for (index, data) in preflight.iter().enumerate() {
        if data.ignore {
            continue;
        }
        let visible = cursor::visible_column_from_column(
            &lines[start_line + index],
            data.offset,
            indent_size,
        );
        min_visible = min_visible.min(visible);
    }
    if min_visible == usize::MAX {
        return;
    }
    let min_visible = min_visible / indent_size * indent_size;
    for (index, data) in preflight.iter_mut().enumerate() {
        if data.ignore {
            continue;
        }
        while data.offset > 0
            && cursor::visible_column_from_column(
                &lines[start_line + index],
                data.offset,
                indent_size,
            ) > min_visible
        {
            data.offset -= 1;
        }
    }
}

fn block_comment_for_selection(
    lines: &[String],
    selection: Selection,
    start_chars: &[char],
    end_chars: &[char],
    insert_space: bool,
) -> (Vec<Replace>, SelectionMode) {
    let (start, end) = (selection.start(), selection.end());
    if let Some(edits) =
        remove_block_comment_around(lines, selection, start_chars, end_chars, insert_space)
    {
        return (edits, SelectionMode::Preserve(selection));
    }
    let start_token: String = start_chars.iter().collect();
    let end_token: String = end_chars.iter().collect();
    let space = if insert_space { " " } else { "" };
    if start == end {
        let edits = vec![Replace::new(
            start,
            end,
            format!("{start_token}  {end_token}"),
        )];
        return (
            edits,
            SelectionMode::EmptyAdd {
                at: start,
                open_len: start_chars.len(),
            },
        );
    }
    let edits = vec![
        Replace::new(start, start, format!("{start_token}{space}")),
        Replace::new(end, end, format!("{space}{end_token}")),
    ];
    (edits, SelectionMode::AddNonEmpty { start, end })
}

fn remove_block_comment_around(
    lines: &[String],
    selection: Selection,
    start_chars: &[char],
    end_chars: &[char],
    insert_space: bool,
) -> Option<Vec<Replace>> {
    let (start, end) = (selection.start(), selection.end());
    let (mut start_line, mut end_line) = (start.line, end.line);
    let line = |line: usize| -> Vec<char> { lines[line].chars().collect() };
    let first_non_whitespace_column =
        first_non_whitespace_index(&line(start.line)).map_or(0, |index| index + 1);
    let allowed_before = end_chars.len() + first_non_whitespace_column.max(start.column + 1);
    let mut start_index =
        last_index_of(&line(start_line), start_chars, allowed_before as isize - 1);
    let mut end_index = index_of(
        &line(end_line),
        end_chars,
        end.column as isize - start_chars.len() as isize,
    );
    if let (Some(found), None) = (start_index, end_index) {
        end_index = index_of(
            &line(start_line),
            end_chars,
            (found + start_chars.len()) as isize,
        );
        end_line = start_line;
    }
    if let (None, Some(found)) = (start_index, end_index) {
        start_index = last_index_of(&line(end_line), start_chars, found as isize);
        start_line = end_line;
    }
    if selection.is_empty() && (start_index.is_none() || end_index.is_none()) {
        start_index = index_of(&line(start_line), start_chars, 0);
        if let Some(found) = start_index {
            end_index = index_of(
                &line(start_line),
                end_chars,
                (found + start_chars.len()) as isize,
            );
        }
    }
    let (mut start_length, mut end_length) = (start_chars.len(), end_chars.len());
    if let Some(found) = start_index
        && insert_space
        && line(start_line).get(found + start_length) == Some(&' ')
    {
        start_length += 1;
    }
    if let Some(found) = end_index
        && insert_space
        && found > 0
        && line(end_line)[found - 1] == ' '
    {
        end_length += 1;
        end_index = Some(found - 1);
    }
    let (start_index, end_index) = (start_index?, end_index?);
    let before = Position::new(start_line, start_index + start_length);
    let after = Position::new(end_line, end_index);
    if before == after {
        return Some(vec![Replace::new(
            Position::new(start_line, start_index),
            Position::new(end_line, end_index + end_length),
            String::new(),
        )]);
    }
    Some(vec![
        Replace::new(
            Position::new(start_line, start_index),
            Position::new(start_line, start_index + start_length),
            String::new(),
        ),
        Replace::new(
            Position::new(end_line, end_index),
            Position::new(end_line, end_index + end_length),
            String::new(),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Indentation, LanguageConfig};

    fn rust_model(text: &str) -> TextModel {
        TextModel::with_config(
            text,
            LanguageConfig::for_id("rust"),
            Indentation::default(),
            None,
        )
    }

    #[test]
    fn line_comment_adds_and_removes_at_minimal_indent() {
        let mut model = rust_model("    a\n  b");
        model.set_selection(Selection {
            anchor: Position::new(0, 0),
            head: Position::new(1, 3),
        });
        assert!(model.comment_lines(LineCommentKind::ForceAdd, true, true));
        assert_eq!(model.text(), "//     a\n//   b");
        assert!(model.comment_lines(LineCommentKind::ForceRemove, true, true));
        assert_eq!(model.text(), "    a\n  b");
    }

    #[test]
    fn line_comment_toggles_all_selections_and_skips_empty_lines() {
        let mut model = rust_model("a\n\nb");
        model.set_selections(vec![
            Selection::caret(Position::new(0, 1)),
            Selection::caret(Position::new(2, 1)),
        ]);
        assert!(model.comment_lines(LineCommentKind::Toggle, true, true));
        assert_eq!(model.text(), "// a\n\n// b");
        assert!(model.comment_lines(LineCommentKind::Toggle, true, true));
        assert_eq!(model.text(), "a\n\nb");
    }

    #[test]
    fn block_comment_wraps_and_unwraps_selection() {
        let mut model = rust_model("let x = 1;");
        model.set_selection(Selection {
            anchor: Position::new(0, 0),
            head: Position::new(0, 10),
        });
        assert!(model.block_comment(true));
        assert_eq!(model.text(), "/* let x = 1; */");
        assert!(model.block_comment(true));
        assert_eq!(model.text(), "let x = 1;");
    }

    #[test]
    fn block_comment_at_empty_cursor_places_caret_between_tokens() {
        let mut model = rust_model("ab");
        model.set_selection(Selection::caret(Position::new(0, 1)));
        assert!(model.block_comment(true));
        assert_eq!(model.text(), "a/*  */b");
        assert_eq!(model.primary_selection().head, Position::new(0, 4));
        assert!(model.block_comment(true));
        assert_eq!(model.text(), "ab");
    }
}
