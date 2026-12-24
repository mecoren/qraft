//! 列选择（矩形选择）与多光标辅助。
//!
//! 对应 rscode 列选择模型：按显示列在起始行与结束行之间为每行生成一个选区。

use crate::document::TextDocument;
use crate::selection::{Position, Selection};

/// 在 `start_line..=end_line` 间按显示列 `left..=right` 生成每行一个选区。
///
/// `tab_size` 用于把显示列还原为字符列；越界行与空行按行尾截断。
#[must_use]
pub fn column_selections(
    document: &TextDocument,
    start: Position,
    end: Position,
    tab_size: usize,
) -> Vec<Selection> {
    let (start, end) = if start <= end {
        (start, end)
    } else {
        (end, start)
    };
    let left = start.column;
    let right = end.column;
    let last_line = end.line.min(document.line_count().saturating_sub(1));
    let mut selections = Vec::with_capacity(last_line.saturating_sub(start.line) + 1);
    for line in start.line.min(last_line)..=last_line {
        let text = document.line(line);
        let left_col = column_at_visible(text, left, tab_size);
        let right_col = column_at_visible(text, right, tab_size);
        selections.push(Selection {
            anchor: Position::new(line, left_col),
            head: Position::new(line, right_col.max(left_col)),
        });
    }
    selections
}

/// 显示列 → 字符列（Tab 按制表位计算）。
fn column_at_visible(line: &str, target: usize, tab_size: usize) -> usize {
    let tab_size = tab_size.max(1);
    let mut visible = 0usize;
    for (index, ch) in line.chars().enumerate() {
        if visible >= target {
            return index;
        }
        let width = if ch == '\t' {
            tab_size - visible % tab_size
        } else {
            1
        };
        if visible + width > target {
            return index;
        }
        visible += width;
    }
    line.chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_rectangular_columns_per_line() {
        let document = TextDocument::from_text("abcdef\nab\nabcdef");
        let selections = column_selections(&document, Position::new(0, 1), Position::new(2, 4), 4);
        assert_eq!(selections.len(), 3);
        assert_eq!(
            selections[0],
            Selection {
                anchor: Position::new(0, 1),
                head: Position::new(0, 4),
            }
        );
        assert_eq!(
            selections[1],
            Selection {
                anchor: Position::new(1, 1),
                head: Position::new(1, 2),
            }
        );
    }

    #[test]
    fn wayland_reversed_range_is_normalized() {
        let document = TextDocument::from_text("abcdef");
        let selections = column_selections(&document, Position::new(0, 4), Position::new(0, 1), 4);
        assert_eq!(selections.len(), 1);
        assert_eq!(selections[0].start(), Position::new(0, 1));
        assert_eq!(selections[0].end(), Position::new(0, 4));
    }

    #[test]
    fn expanded_columns_account_for_tabs() {
        let document = TextDocument::from_text("a\tbc");
        let selections = column_selections(&document, Position::new(0, 4), Position::new(0, 5), 4);
        assert_eq!(
            selections[0],
            Selection {
                anchor: Position::new(0, 2),
                head: Position::new(0, 3),
            }
        );
    }
}
