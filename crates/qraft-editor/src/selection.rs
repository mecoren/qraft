//! 光标位置、选区与多光标归一化。
//!
//! 前两个类型与 `normalize_selections` 直接对应 rscode `editor/cursor.rs`；
//! 移动与删除操作在 [`crate::TextModel`] 上以文档方法提供。

use std::ops::Range;

use crate::document::TextDocument;
use crate::graphemes;

/// 0 基的字符行列位置（列按 char 计数）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

impl Position {
    #[must_use]
    pub const fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }
}

/// `anchor` 是选区起点，`head` 是光标所在端。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub anchor: Position,
    pub head: Position,
}

impl Selection {
    #[must_use]
    pub const fn caret(position: Position) -> Self {
        Self {
            anchor: position,
            head: position,
        }
    }

    #[must_use]
    pub fn start(&self) -> Position {
        self.anchor.min(self.head)
    }

    #[must_use]
    pub fn end(&self) -> Position {
        self.anchor.max(self.head)
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.anchor.line == self.head.line && self.anchor.column == self.head.column
    }

    /// 光标移动到 `position`；`select` 为真保留 anchor，否则折叠为点。
    #[must_use]
    pub const fn moved(&self, position: Position, select: bool) -> Self {
        if select {
            Self {
                anchor: self.anchor,
                head: position,
            }
        } else {
            Self::caret(position)
        }
    }
}

/// `CursorCollection.normalize`：重叠或相接的选区合并，保留较旧光标的朝向。
///
/// 返回被移除光标的索引（按移除顺序）；`last_added` 会同步修正。
pub fn normalize_selections(selections: &mut Vec<Selection>, last_added: &mut usize) -> Vec<usize> {
    let mut removed = Vec::new();
    let mut sorted: Vec<usize> = (0..selections.len()).collect();
    sorted.sort_by_key(|&index| (selections[index].start(), selections[index].end()));
    let mut at = 0;
    while at + 1 < sorted.len() {
        let (current, next) = (selections[sorted[at]], selections[sorted[at + 1]]);
        let merge = if current.is_empty() || next.is_empty() {
            next.start() <= current.end()
        } else {
            next.start() < current.end()
        };
        if !merge {
            at += 1;
            continue;
        }
        let (winner_at, loser_at) = if sorted[at] < sorted[at + 1] {
            (at, at + 1)
        } else {
            (at + 1, at)
        };
        let (winner, loser) = (sorted[winner_at], sorted[loser_at]);
        let (winner_selection, loser_selection) = (selections[winner], selections[loser]);
        if winner_selection != loser_selection {
            let start = winner_selection.start().min(loser_selection.start());
            let end = winner_selection.end().max(loser_selection.end());
            let left_to_right = if loser == *last_added {
                *last_added = winner;
                loser_selection.anchor <= loser_selection.head
            } else {
                winner_selection.anchor <= winner_selection.head
            };
            selections[winner] = if left_to_right {
                Selection {
                    anchor: start,
                    head: end,
                }
            } else {
                Selection {
                    anchor: end,
                    head: start,
                }
            };
        }
        selections.remove(loser);
        removed.push(loser);
        sorted.remove(loser_at);
        for index in &mut sorted {
            if *index > loser {
                *index -= 1;
            }
        }
        if *last_added >= loser {
            *last_added -= 1;
        }
    }
    removed
}

/// 光标左移一个 grapheme cluster，可跨行。
#[must_use]
pub fn move_left(document: &TextDocument, position: Position) -> Position {
    if position.column == 0 {
        if position.line == 0 {
            return position;
        }
        let line = position.line - 1;
        return Position::new(line, document.line_len(line));
    }
    let chars: Vec<char> = document.line(position.line).chars().collect();
    let column = position.column.min(chars.len());
    Position::new(
        position.line,
        column.saturating_sub(graphemes::prev_char_length(&chars, column)),
    )
}

/// 光标右移一个 grapheme cluster，可跨行。
#[must_use]
pub fn move_right(document: &TextDocument, position: Position) -> Position {
    let chars: Vec<char> = document.line(position.line).chars().collect();
    let column = position.column.min(chars.len());
    if column < chars.len() {
        Position::new(
            position.line,
            column + graphemes::next_char_length(&chars, column),
        )
    } else if position.line + 1 < document.line_count() {
        Position::new(position.line + 1, 0)
    } else {
        position
    }
}

/// 上下移动，尽量保持列号；越界时夹到行尾。
#[must_use]
pub fn move_vertical(document: &TextDocument, position: Position, down: bool) -> Position {
    let line = if down {
        (position.line + 1).min(document.line_count().saturating_sub(1))
    } else {
        position.line.saturating_sub(1)
    };
    Position::new(line, position.column.min(document.line_len(line)))
}

/// 按空白与分词符找到左侧/右侧的词边界。
#[must_use]
pub fn word_boundary(document: &TextDocument, position: Position, forward: bool) -> Position {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let chars: Vec<char> = document.line(position.line).chars().collect();
    let mut column = position.column.min(chars.len());
    if forward {
        while column < chars.len() && is_word(chars[column]) {
            column += 1;
        }
        while column < chars.len() && !is_word(chars[column]) {
            column += 1;
        }
    } else {
        while column > 0 && !is_word(chars[column - 1]) {
            column -= 1;
        }
        while column > 0 && is_word(chars[column - 1]) {
            column -= 1;
        }
    }
    Position::new(position.line, column)
}

/// 将位置夹到文档合法范围。
#[must_use]
pub fn clamp_position(document: &TextDocument, position: Position) -> Position {
    let line = position.line.min(document.line_count().saturating_sub(1));
    Position::new(line, position.column.min(document.line_len(line)))
}

/// 文本范围（行/列）转字符偏移区间，便于作用在平坦文本上。
#[must_use]
pub fn range_to_offsets(document: &TextDocument, range: Range<Position>) -> Range<usize> {
    document.position_to_offset(range.start)..document.position_to_offset(range.end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_merges_overlapping_selections() {
        let mut selections = vec![
            Selection {
                anchor: Position::new(0, 0),
                head: Position::new(0, 3),
            },
            Selection {
                anchor: Position::new(0, 2),
                head: Position::new(0, 5),
            },
            Selection::caret(Position::new(1, 0)),
        ];
        let mut last_added = 0;
        let removed = normalize_selections(&mut selections, &mut last_added);
        assert_eq!(removed, [1]);
        assert_eq!(selections.len(), 2);
        assert_eq!(selections[0].start(), Position::new(0, 0));
        assert_eq!(selections[0].end(), Position::new(0, 5));
    }

    #[test]
    fn caret_touching_selection_merges() {
        let mut selections = vec![
            Selection {
                anchor: Position::new(0, 0),
                head: Position::new(0, 2),
            },
            Selection::caret(Position::new(0, 2)),
        ];
        let mut last_added = 1;
        normalize_selections(&mut selections, &mut last_added);
        assert_eq!(selections.len(), 1);
    }

    #[test]
    fn move_left_respects_grapheme_clusters() {
        let document = TextDocument::from_text("e\u{301}x");
        assert_eq!(
            move_left(&document, Position::new(0, 1)),
            Position::new(0, 0)
        );
        assert_eq!(
            move_right(&document, Position::new(0, 0)),
            Position::new(0, 2)
        );
        let family = TextDocument::from_text("👨‍👩‍👧");
        assert_eq!(move_left(&family, Position::new(0, 5)), Position::new(0, 0));
    }

    #[test]
    fn vertical_clamps_column_to_line_length() {
        let document = TextDocument::from_text("long line\nx\nlong line");
        let moved = move_vertical(&document, Position::new(0, 8), true);
        assert_eq!(moved, Position::new(1, 1));
    }
}
