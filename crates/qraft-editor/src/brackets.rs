//! 括号配对与匹配。
//!
//! 对应 rscode `brackets.rs` 与 `editor/bracket_matching.rs` 的纯模型部分；
//! 语法高亮内的 token 忽略由视图层处理。

use crate::document::TextDocument;
use crate::selection::Position;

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

fn first_char(text: &str) -> Option<char> {
    text.chars().next()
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
    fn returns_none_when_unbalanced() {
        let document = TextDocument::from_text("fn main() {");
        let pairs = LanguageConfig::for_id("rust").bracket_pairs;
        assert!(matching_bracket(&document, Position::new(0, 10), &pairs).is_none());
    }
}
