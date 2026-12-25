//! 括号配对与匹配。
//!
//! 对应 rscode `brackets.rs` 与 `editor/bracket_matching.rs` 的纯模型部分；
//! 语法高亮内的 token 忽略由视图层处理。

use crate::document::TextDocument;
use crate::edit::{Replace, TextModel};
use crate::selection::{Position, Selection};

/// 一对括号字符。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BracketPair {
    pub open: String,
    pub close: String,
}

impl BracketPair {
    #[must_use]
    pub fn new(open: &str, close: &str) -> Self {
        Self {
            open: open.to_string(),
            close: close.to_string(),
        }
    }
}

/// 匹配到的一对括号位置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BracketMatch {
    pub open: Position,
    pub close: Position,
}

/// 在文档中匹配 `position` 处（或紧邻左侧）的括号。
///
/// 只做字符栈扫描，不解析字符串与注释；视图层有 token 时可先过滤。
#[must_use]
pub fn matching_bracket(
    document: &TextDocument,
    position: Position,
    pairs: &[BracketPair],
) -> Option<BracketMatch> {
    if document.line_count() == 0 {
        return None;
    }
    let line = position.line.min(document.line_count() - 1);
    let chars: Vec<char> = document.line(line).chars().collect();
    let column = position.column.min(chars.len());

    // 光标落在右括号上时优先匹配右括号，否则匹配左括号。
    let candidates = [
        chars.get(column).copied().map(|c| (c, column)),
        column
            .checked_sub(1)
            .and_then(|index| chars.get(index).copied().map(|c| (c, index))),
    ];

    for (ch, col) in candidates.into_iter().flatten() {
        for pair in pairs {
            let open = first_char(&pair.open)?;
            let close = first_char(&pair.close)?;
            if ch == open {
                if let Some(close_position) =
                    scan_forward(document, line, col + 1, open, close, pairs)
                {
                    return Some(BracketMatch {
                        open: Position::new(line, col),
                        close: close_position,
                    });
                }
            } else if ch == close
                && let Some(open_position) = scan_backward(document, line, col, open, close)
            {
                return Some(BracketMatch {
                    open: open_position,
                    close: Position::new(line, col),
                });
            }
        }
    }
    None
}

/// 多行括号对的垂直引导列（0 基可视列）。
///
/// 取开括号与闭括号位置的可视列较小值，全角字符与 Tab 由
/// [`crate::line_visible_column`] 换算；同一行或反序返回 `None`。
#[must_use]
pub fn bracket_guide_column(
    document: &TextDocument,
    pair: BracketMatch,
    tab_size: usize,
) -> Option<usize> {
    if pair.open.line >= pair.close.line {
        return None;
    }
    let open_column =
        crate::line_visible_column(document.line(pair.open.line), pair.open.column, tab_size);
    let close_column =
        crate::line_visible_column(document.line(pair.close.line), pair.close.column, tab_size);
    Some(open_column.min(close_column))
}

fn first_char(text: &str) -> Option<char> {
    text.chars().next()
}

fn last_char(text: &str) -> Option<char> {
    text.chars().last()
}

/// 光标位于 `bracket` 上或其紧邻右侧时视为命中该括号。
fn at_bracket(position: Position, bracket: Position) -> bool {
    position.line == bracket.line
        && (position.column == bracket.column || position.column == bracket.column + 1)
}

/// 从文档开头扫描到 `position`，返回最内层仍打开的括号位置。
fn enclosing_open(
    document: &TextDocument,
    position: Position,
    pairs: &[BracketPair],
) -> Option<Position> {
    let mut stack: Vec<(usize, Position)> = Vec::new();
    let line_count = document.line_count();
    let end_line = position.line.min(line_count.saturating_sub(1));
    for line in 0..=end_line {
        let chars: Vec<char> = document.line(line).chars().collect();
        let limit = if line == end_line {
            position.column.min(chars.len())
        } else {
            chars.len()
        };
        for (column, ch) in chars.iter().enumerate().take(limit) {
            if let Some(index) = pairs
                .iter()
                .position(|pair| first_char(&pair.open) == Some(*ch))
            {
                stack.push((index, Position::new(line, column)));
            } else if let Some(&(index, _)) = stack.last()
                && last_char(&pairs[index].close) == Some(*ch)
            {
                stack.pop();
            }
        }
    }
    stack.last().map(|&(_, position)| position)
}

/// 从 `position` 起向后找第一个括号字符。
fn next_bracket(
    document: &TextDocument,
    position: Position,
    pairs: &[BracketPair],
) -> Option<Position> {
    let line_count = document.line_count();
    for line in position.line.min(line_count.saturating_sub(1))..line_count {
        let chars: Vec<char> = document.line(line).chars().collect();
        let start = if line == position.line {
            position.column.min(chars.len())
        } else {
            0
        };
        for (column, ch) in chars.iter().enumerate().skip(start) {
            let is_bracket = pairs.iter().any(|pair| {
                first_char(&pair.open) == Some(*ch) || last_char(&pair.close) == Some(*ch)
            });
            if is_bracket {
                return Some(Position::new(line, column));
            }
        }
    }
    None
}

fn pair_at_or_around(
    document: &TextDocument,
    position: Position,
    pairs: &[BracketPair],
    include_next: bool,
) -> Option<BracketMatch> {
    if let Some(pair) = matching_bracket(document, position, pairs) {
        return Some(pair);
    }
    if let Some(open) = enclosing_open(document, position, pairs)
        && let Some(pair) = matching_bracket(document, open, pairs)
    {
        return Some(pair);
    }
    if include_next && let Some(next) = next_bracket(document, position, pairs) {
        return matching_bracket(document, next, pairs);
    }
    None
}

impl TextModel {
    /// 跳到光标处/外层/后续括号的配对括号；返回是否移动。
    pub fn jump_to_bracket(&mut self) -> bool {
        let pairs = self.document.language.bracket_pairs.clone();
        if pairs.is_empty() {
            return false;
        }
        let mut selections = Vec::with_capacity(self.selections.len());
        for &selection in &self.selections {
            let position = selection.start();
            let target = pair_at_or_around(&self.document, position, &pairs, true).map_or(
                position,
                |pair| {
                    if at_bracket(position, pair.open) {
                        pair.close
                    } else if at_bracket(position, pair.close) {
                        pair.open
                    } else {
                        pair.close
                    }
                },
            );
            selections.push(Selection::caret(target));
        }
        if selections == self.selections {
            return false;
        }
        self.set_selections(selections);
        true
    }

    /// 从当前括号（或外层/后续括号）选区到其配对括号。
    pub fn select_to_bracket(&mut self, select_brackets: bool) -> bool {
        let pairs = self.document.language.bracket_pairs.clone();
        if pairs.is_empty() {
            return false;
        }
        let mut selections = Vec::with_capacity(self.selections.len());
        for &selection in &self.selections {
            let position = selection.start();
            let Some(pair) = pair_at_or_around(&self.document, position, &pairs, true) else {
                selections.push(selection);
                continue;
            };
            let after_open = Position::new(pair.open.line, pair.open.column + 1);
            let after_close = Position::new(pair.close.line, pair.close.column + 1);
            let (mut from, mut to) = if select_brackets {
                (pair.open, after_close)
            } else {
                (after_open, pair.close)
            };
            if at_bracket(position, pair.close) && !at_bracket(position, pair.open) {
                std::mem::swap(&mut from, &mut to);
            }
            selections.push(Selection {
                anchor: from,
                head: to,
            });
        }
        if selections == self.selections {
            return false;
        }
        self.set_selections(selections);
        true
    }

    /// 删除光标处（或外层）括号对的左右括号；返回是否发生编辑。
    pub fn remove_brackets(&mut self) -> bool {
        let pairs = self.document.language.bracket_pairs.clone();
        if pairs.is_empty() {
            return false;
        }
        let mut edits = Vec::new();
        for &selection in &self.selections {
            let Some(pair) = pair_at_or_around(&self.document, selection.head, &pairs, false)
            else {
                continue;
            };
            for bracket in [pair.open, pair.close] {
                let line_len = self.document.line_len(bracket.line);
                if bracket.column < line_len {
                    edits.push(Replace::new(
                        bracket,
                        Position::new(bracket.line, bracket.column + 1),
                        String::new(),
                    ));
                }
            }
        }
        if edits.is_empty() {
            return false;
        }
        let applied = self.apply_edits_tracked(edits);
        !applied.is_empty()
    }
}

/// 括号匹配最多扫描的行数：避免在超长未闭合括号上每帧扫全文档。
const MAX_SCAN_LINES: usize = 2_000;

fn scan_forward(
    document: &TextDocument,
    line: usize,
    column: usize,
    open: char,
    close: char,
    _pairs: &[BracketPair],
) -> Option<Position> {
    let mut depth = 0usize;
    let end_line = document
        .line_count()
        .min(line.saturating_add(MAX_SCAN_LINES));
    for line_index in line..end_line {
        let chars: Vec<char> = document.line(line_index).chars().collect();
        let start = if line_index == line { column } else { 0 };
        for (index, ch) in chars.iter().enumerate().skip(start) {
            if *ch == open {
                depth += 1;
            } else if *ch == close {
                if depth == 0 {
                    return Some(Position::new(line_index, index));
                }
                depth -= 1;
            }
        }
    }
    None
}

fn scan_backward(
    document: &TextDocument,
    line: usize,
    column: usize,
    open: char,
    close: char,
) -> Option<Position> {
    let mut depth = 0usize;
    let start_line = line.saturating_sub(MAX_SCAN_LINES);
    for line_index in (start_line..=line).rev() {
        let chars: Vec<char> = document.line(line_index).chars().collect();
        let end = if line_index == line {
            column
        } else {
            chars.len()
        };
        for index in (0..end.min(chars.len())).rev() {
            let ch = chars[index];
            if ch == close {
                depth += 1;
            } else if ch == open {
                if depth == 0 {
                    return Some(Position::new(line_index, index));
                }
                depth -= 1;
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::LanguageConfig;

    #[test]
    fn matches_forward_and_backward() {
        let document = TextDocument::from_text("fn main() {\n  let x = (1 + 2);\n}");
        let pairs = LanguageConfig::for_id("rust").bracket_pairs;
        let matched = matching_bracket(&document, Position::new(0, 8), &pairs).unwrap();
        assert_eq!(matched.open, Position::new(0, 7));
        assert_eq!(matched.close, Position::new(0, 8));

        let matched = matching_bracket(&document, Position::new(2, 0), &pairs).unwrap();
        assert_eq!(matched.open, Position::new(0, 10));
        assert_eq!(matched.close, Position::new(2, 0));
    }

    #[test]
    fn scan_budget_bounds_unmatched_open_bracket() {
        let text = format!(
            "{{
{}",
            "x
"
            .repeat(3_000)
        );
        let document = TextDocument::from_text(&text);
        let pairs = LanguageConfig::for_id("rust").bracket_pairs;
        assert!(matching_bracket(&document, Position::new(0, 0), &pairs).is_none());
    }

    #[test]
    fn guide_column_follows_visual_columns_and_rejects_same_line_pairs() {
        let document = TextDocument::from_text("fn main() {\n\tif 汉 {\n\t}\n}");
        let outer = BracketMatch {
            open: Position::new(0, 10),
            close: Position::new(3, 0),
        };
        assert_eq!(bracket_guide_column(&document, outer, 4), Some(0));

        let inner = BracketMatch {
            open: Position::new(1, 6),
            close: Position::new(2, 1),
        };
        // open 前缀 "\tif 汉 " 可视列 10，close 前缀 "\t" 可视列 4。
        assert_eq!(bracket_guide_column(&document, inner, 4), Some(4));

        let same_line = BracketMatch {
            open: Position::new(0, 10),
            close: Position::new(0, 10),
        };
        assert_eq!(bracket_guide_column(&document, same_line, 4), None);
    }

    #[test]
    fn returns_none_when_unbalanced() {
        let document = TextDocument::from_text("fn main() {");
        let pairs = LanguageConfig::for_id("rust").bracket_pairs;
        assert!(matching_bracket(&document, Position::new(0, 10), &pairs).is_none());

        let mut model = TextModel::with_config(
            "fn main() {",
            LanguageConfig::for_id("rust"),
            crate::config::Indentation::default(),
            None,
        );
        model.set_selection(Selection::caret(Position::new(0, 10)));
        assert!(!model.jump_to_bracket());
    }

    fn bracket_model(text: &str) -> TextModel {
        TextModel::with_config(
            text,
            LanguageConfig::for_id("rust"),
            crate::config::Indentation::default(),
            None,
        )
    }

    #[test]
    fn jump_and_select_to_matching_or_enclosing_bracket() {
        let mut model = bracket_model("var x = (3 + (5-7)); y();");
        model.set_selection(Selection::caret(Position::new(0, 19)));
        assert!(model.jump_to_bracket());
        assert_eq!(model.primary_selection().head, Position::new(0, 8));
        assert!(model.jump_to_bracket());
        assert_eq!(model.primary_selection().head, Position::new(0, 18));

        let mut model = bracket_model("const x = {\n    a: [0, 1]\n};");
        model.set_selection(Selection::caret(Position::new(1, 4)));
        assert!(model.select_to_bracket(false));
        assert_eq!(
            model.primary_selection(),
            Selection {
                anchor: Position::new(0, 11),
                head: Position::new(2, 0),
            }
        );
    }

    #[test]
    fn removes_brackets_around_cursor_or_enclosing() {
        let mut model = bracket_model("var x = (3 + (5-7)); y();");
        model.set_selection(Selection::caret(Position::new(0, 8)));
        assert!(model.remove_brackets());
        assert_eq!(model.text(), "var x = 3 + (5-7); y();");
        model.set_selection(Selection::caret(Position::new(0, 15)));
        assert!(model.remove_brackets());
        assert_eq!(model.text(), "var x = 3 + 5-7; y();");
        assert!(!model.remove_brackets());
    }
}
