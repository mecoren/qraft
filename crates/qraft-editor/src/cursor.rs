//! 光标列换算与行/删除范围（`cursor.rs` / `cursorColumns.ts` / `moveOperations.ts`）。
//!
//! 与 rscode `editor/cursor.rs` 对齐：可见列按 grapheme 聚类、Tab 制表位、
//! 全角字符与 emoji 占两列计算；上下移动保留目标列（`leftover`）。

use crate::config::Indentation;
use crate::document::TextDocument;
use crate::folding;
use crate::graphemes;
use crate::selection::{Position, Selection};

fn chars(lines: &[String], line: usize) -> Vec<char> {
    lines[line].chars().collect()
}

/// 按行左移一个 grapheme；列 0 时移到上一行行尾。
#[must_use]
pub fn left(lines: &[String], position: Position) -> Position {
    match position {
        Position { column: 0, line: 0 } => position,
        Position { column: 0, line } => Position::new(line - 1, chars(lines, line - 1).len()),
        Position { line, column } => {
            let text = chars(lines, line);
            let column = column.min(text.len());
            Position::new(
                line,
                column.saturating_sub(graphemes::prev_char_length(&text, column)),
            )
        }
    }
}

/// 按行右移一个 grapheme；行尾时移到下一行列 0。
#[must_use]
pub fn right(lines: &[String], position: Position) -> Position {
    let text = chars(lines, position.line);
    if position.column < text.len() {
        Position::new(
            position.line,
            position.column + graphemes::next_char_length(&text, position.column),
        )
    } else if position.line + 1 < lines.len() {
        Position::new(position.line + 1, 0)
    } else {
        position
    }
}

/// `CursorColumns.visibleColumnFromColumn`：按 grapheme 聚类、Tab 制表位、宽字符/emoji
/// 占两列计算可见列。`column` 是字符列。
#[must_use]
pub fn visible_column_from_column(line: &str, column: usize, tab_size: usize) -> usize {
    let end = TextDocument::char_to_byte(line, column);
    let tab_size = tab_size.max(1);
    grapheme_columns(&line[..end]).fold(0, |visible, (_, c)| {
        next_visible_column(c, visible, tab_size)
    })
}

/// `CursorColumns.columnFromVisibleColumn`：最接近 `visible` 的 grapheme 边界，平局取左侧。
#[must_use]
pub fn column_from_visible(line: &str, visible: usize, tab_size: usize) -> usize {
    if visible == 0 {
        return 0;
    }
    let tab_size = tab_size.max(1);
    let (mut before_visible, mut before_column) = (0, 0);
    for (after_column, c) in grapheme_columns(line) {
        let after_visible = next_visible_column(c, before_visible, tab_size);
        if after_visible >= visible {
            return if after_visible - visible < visible - before_visible {
                after_column
            } else {
                before_column
            };
        }
        (before_visible, before_column) = (after_visible, after_column);
    }
    before_column
}

fn grapheme_columns(line: &str) -> impl Iterator<Item = (usize, char)> {
    let chars: Vec<char> = line.chars().collect();
    let mut offset = 0usize;
    let mut column = 0usize;
    std::iter::from_fn(move || {
        if offset >= chars.len() {
            return None;
        }
        let len = graphemes::next_char_length(&chars, offset);
        let first = chars[offset];
        offset += len;
        column += len;
        Some((column, first))
    })
}

fn next_visible_column(c: char, visible: usize, tab_size: usize) -> usize {
    match c {
        '\t' => visible + tab_size - visible % tab_size,
        c if crate::word_wrap::is_full_width_character(c as u32)
            || graphemes::is_emoji_imprecise(c) =>
        {
            visible + 2
        }
        _ => visible + 1,
    }
}

fn first_non_whitespace(line: &[char]) -> Option<usize> {
    line.iter().position(|&c| c != ' ' && c != '\t')
}

/// `moveToBeginningOfLine`：第一个非空白列；已经在第一非空白列时回退到 0。
#[must_use]
pub fn line_start(lines: &[String], position: Position) -> Position {
    let text = chars(lines, position.line);
    let first = first_non_whitespace(&text).unwrap_or(0);
    Position::new(
        position.line,
        if position.column == first { 0 } else { first },
    )
}

/// 行尾位置。
#[must_use]
pub fn line_end(lines: &[String], position: Position) -> Position {
    Position::new(position.line, chars(lines, position.line).len())
}

/// 向上/向下移动一行并保留目标可见列（`leftover`），跳过折叠隐藏行。
#[must_use]
pub fn vertical(
    lines: &[String],
    hidden: &[std::ops::Range<usize>],
    position: Position,
    leftover: isize,
    down: bool,
    tab_size: usize,
) -> (Position, isize) {
    let target = folding::shown_neighbour(lines.len(), hidden, position.line, down);
    let visible = visible_column_from_column(&lines[position.line], position.column, tab_size)
        as isize
        + leftover;
    let (moved, moved_visible) = match target {
        None if down => {
            let last_line = folding::last_shown_line(lines.len(), hidden);
            let last = Position::new(last_line, chars(lines, last_line).len());
            (
                last,
                visible_column_from_column(&lines[last_line], last.column, tab_size) as isize,
            )
        }
        None => (Position::default(), 0),
        Some(line) => {
            let text = &lines[line];
            let column = column_from_visible(text, visible.max(0) as usize, tab_size);
            (
                Position::new(line, column),
                visible_column_from_column(text, column, tab_size) as isize,
            )
        }
    };
    let leftover = if moved == position {
        0
    } else {
        visible - moved_visible
    };
    (moved, leftover)
}

/// `MoveOperations.translateUp`/`translateDown`：位于首/尾行时留在原位。
#[must_use]
pub fn translate(
    lines: &[String],
    hidden: &[std::ops::Range<usize>],
    position: Position,
    leftover: isize,
    down: bool,
    tab_size: usize,
) -> (Position, isize) {
    let last_line = folding::last_shown_line(lines.len(), hidden);
    let on_edge_line = if down {
        position.line == last_line
    } else {
        position.line == 0
    };
    if !on_edge_line {
        return vertical(lines, hidden, position, leftover, down, tab_size);
    }
    let was_at_edge = if down {
        position == Position::new(last_line, chars(lines, last_line).len())
    } else {
        position == Position::default()
    };
    (position, if was_at_edge { 0 } else { leftover })
}

/// `deleteLeft`：选区，或在缩进内退到上一个缩进档位，否则删最后一个 emoji 组件或一个字符。
#[must_use]
pub fn delete_left_range(
    lines: &[String],
    selection: Selection,
    indentation: Indentation,
) -> (Position, Position) {
    if !selection.is_empty() {
        return (selection.start(), selection.end());
    }
    let position = selection.head;
    let text = &lines[position.line];
    let text_chars = chars(lines, position.line);
    let indent_end = first_non_whitespace(&text_chars).unwrap_or(text_chars.len());
    if position.column > 0 && position.column <= indent_end {
        let from = visible_column_from_column(text, position.column, indentation.tab_size);
        let to = (from - 1) - (from - 1) % indentation.indent_size();
        return (
            Position::new(
                position.line,
                column_from_visible(text, to, indentation.tab_size),
            ),
            position,
        );
    }
    if position.column == 0 {
        return (left(lines, position), position);
    }
    let column = graphemes::left_delete_offset(position.column, &text_chars);
    (Position::new(position.line, column), position)
}

/// `deleteRight`。
#[must_use]
pub fn delete_right_range(lines: &[String], selection: Selection) -> (Position, Position) {
    if !selection.is_empty() {
        return (selection.start(), selection.end());
    }
    let position = selection.head;
    (position, right(lines, position))
}

/// `deleteAllLeft`：删到行首，列 0 时删前一行行尾；选区扩张到首行行首。
#[must_use]
pub fn delete_all_left_range(lines: &[String], selection: Selection) -> (Position, Position) {
    let (start, end) = (selection.start(), selection.end());
    if !selection.is_empty() {
        return (Position::new(start.line, 0), end);
    }
    if start.column == 0 {
        if start.line == 0 {
            return (start, start);
        }
        return (
            Position::new(start.line - 1, chars(lines, start.line - 1).len()),
            start,
        );
    }
    (Position::new(start.line, 0), start)
}

/// `deleteAllRight`：删到行尾，行尾时删下一行行首。
#[must_use]
pub fn delete_all_right_range(lines: &[String], selection: Selection) -> (Position, Position) {
    if !selection.is_empty() {
        return (selection.start(), selection.end());
    }
    let position = selection.head;
    let line_len = chars(lines, position.line).len();
    if position.column >= line_len {
        if position.line + 1 < lines.len() {
            return (position, Position::new(position.line + 1, 0));
        }
        return (position, position);
    }
    (position, Position::new(position.line, line_len))
}

/// `normalizeIndentation`：把前导空白重写成缩进单位。
#[must_use]
pub fn normalize_indentation(text: &str, indentation: Indentation) -> String {
    let rest = text.trim_start_matches([' ', '\t']);
    let indent = &text[..text.len() - rest.len()];
    let size = indentation.indent_size();
    let width = visible_column_from_column(indent, indent.chars().count(), size);
    if indentation.insert_spaces {
        return " ".repeat(width) + rest;
    }
    "\t".repeat(width / size) + &" ".repeat(width % size) + rest
}

/// `_replaceJumpToNextIndent`：到下一个缩进档位的空格或一个 Tab。
#[must_use]
pub fn tab_text(line: &str, column: usize, indentation: Indentation) -> String {
    if !indentation.insert_spaces {
        return "\t".into();
    }
    let visible = visible_column_from_column(line, column, indentation.tab_size);
    " ".repeat(indentation.indent_size() - visible % indentation.indent_size())
}

/// `ShiftCommand.shiftIndent`/`unshiftIndent`：把可见列为 `visible` 的缩进移动一档。
#[must_use]
pub fn shifted_indent(visible: usize, indentation: Indentation, unshift: bool) -> String {
    let size = if indentation.insert_spaces {
        indentation.indent_size()
    } else {
        indentation.tab_size
    };
    let stop = match unshift {
        true if visible == 0 => 0,
        true => (visible - 1) - (visible - 1) % size,
        false => visible + size - visible % size,
    };
    if indentation.insert_spaces {
        " ".repeat(stop)
    } else {
        "\t".repeat(stop / size)
    }
}

/// Tab / Shift+Tab 影响的行范围；选区结束在列 0 时不包含最后一行。
#[must_use]
pub fn shift_lines(selection: Selection) -> std::ops::RangeInclusive<usize> {
    let (start, end) = (selection.start(), selection.end());
    let last = if end.column == 0 && end.line > start.line {
        end.line - 1
    } else {
        end.line
    };
    start.line..=last
}

/// 单行的缩进调整编辑；`None` 表示该行不变。
#[must_use]
pub fn shift_line_edit(
    line: &str,
    indentation: Indentation,
    unshift: bool,
    indent_empty: bool,
    extra_spaces: usize,
) -> Option<(usize, String)> {
    let text: Vec<char> = line.chars().collect();
    let mut indent_end = first_non_whitespace(&text).unwrap_or(text.len());
    if unshift && indent_end == 0 {
        return None;
    }
    if !unshift && text.is_empty() && !indent_empty {
        return None;
    }
    for _ in 0..extra_spaces {
        if indent_end == 0 || text[indent_end - 1] != ' ' {
            break;
        }
        indent_end -= 1;
    }
    if unshift && indent_end == 0 {
        return None;
    }
    let visible = visible_column_from_column(line, indent_end, indentation.tab_size);
    Some((indent_end, shifted_indent(visible, indentation, unshift)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.split('\n').map(str::to_string).collect()
    }

    #[test]
    fn visible_columns_count_graphemes_tabs_and_wide_characters() {
        assert_eq!(visible_column_from_column("a\tb", 2, 4), 4);
        assert_eq!(visible_column_from_column("汉a", 2, 4), 3);
        assert_eq!(visible_column_from_column("e\u{301}x", 3, 4), 2);
        assert_eq!(column_from_visible("a\tb", 3, 4), 2);
        assert_eq!(column_from_visible("汉a", 2, 4), 1);
    }

    #[test]
    fn vertical_keeps_desired_column_across_short_lines() {
        let text = lines("abcdef\nab\nabcdef");
        let (moved, leftover) = vertical(&text, &[], Position::new(0, 5), 0, true, 4);
        assert_eq!(moved, Position::new(1, 2));
        assert_eq!(leftover, 3);
        let (moved, leftover) = vertical(&text, &[], moved, leftover, true, 4);
        assert_eq!(moved, Position::new(2, 5));
        assert_eq!(leftover, 0);
    }

    #[test]
    fn vertical_skips_hidden_folded_lines() {
        let text = lines("a\nb\nc\nd\ne");
        let hidden = vec![1..3];
        let (moved, _) = vertical(&text, &hidden, Position::new(0, 0), 0, true, 4);
        assert_eq!(moved, Position::new(3, 0));
        let (moved, _) = vertical(&text, &hidden, Position::new(3, 0), 0, false, 4);
        assert_eq!(moved, Position::new(0, 0));
    }

    #[test]
    fn smart_home_toggles_between_indent_and_column_zero() {
        let text = lines("    let x = 1;");
        assert_eq!(line_start(&text, Position::new(0, 9)), Position::new(0, 4));
        assert_eq!(line_start(&text, Position::new(0, 4)), Position::new(0, 0));
    }

    #[test]
    fn delete_left_steps_indentation_by_indent_size() {
        let indentation = Indentation {
            tab_size: 4,
            indent_size: None,
            insert_spaces: true,
        };
        let text = lines("        x");
        let (start, end) =
            delete_left_range(&text, Selection::caret(Position::new(0, 6)), indentation);
        assert_eq!((start, end), (Position::new(0, 4), Position::new(0, 6)));
    }

    #[test]
    fn delete_all_ranges_cover_line_and_boundary() {
        let text = lines("ab\ncd");
        assert_eq!(
            delete_all_left_range(&text, Selection::caret(Position::new(1, 1))),
            (Position::new(1, 0), Position::new(1, 1))
        );
        assert_eq!(
            delete_all_left_range(&text, Selection::caret(Position::new(1, 0))),
            (Position::new(0, 2), Position::new(1, 0))
        );
        assert_eq!(
            delete_all_right_range(&text, Selection::caret(Position::new(0, 1))),
            (Position::new(0, 1), Position::new(0, 2))
        );
        assert_eq!(
            delete_all_right_range(&text, Selection::caret(Position::new(0, 2))),
            (Position::new(0, 2), Position::new(1, 0))
        );
    }

    #[test]
    fn shift_indent_uses_tab_stops_and_keeps_extra_spaces() {
        let indentation = Indentation {
            tab_size: 4,
            indent_size: None,
            insert_spaces: true,
        };
        assert_eq!(
            shift_line_edit("  x", indentation, false, false, 0),
            Some((2, "    ".to_string()))
        );
        assert_eq!(
            shift_line_edit("    x", indentation, true, false, 0),
            Some((4, String::new()))
        );
        assert_eq!(shift_line_edit("", indentation, false, false, 0), None);
    }
}
