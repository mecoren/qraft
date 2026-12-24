//! Smart selection（Expand / Shrink Selection）：按词、括号、行、段、整文档逐级扩展。
//!
//! 参考 rscode `editor/smart_select.rs` 的选区层级（word → bracket → line → document），
//! 用文档级括号扫描替代扩展宿主提供的 selection range，不依赖语言服务。

use crate::document::TextDocument;
use crate::selection::{Position, Selection};

/// 返回从内到外逐级扩大的选区候选；首项为当前选区（或光标所在词）。
/// 调用方保存索引，连续执行 Expand 时前进、Shrink 时后退。
#[must_use]
pub fn selection_ranges(document: &TextDocument, selection: Selection) -> Vec<Selection> {
    let mut ranges: Vec<Selection> = Vec::new();
    let mut push = |candidate: Selection| {
        if !candidate.is_empty() && !ranges.contains(&candidate) {
            ranges.push(candidate);
        }
    };
    if !selection.is_empty() {
        push(selection);
    }

    let head = selection.head;
    if let Some(word) = word_range_at(document, head) {
        push(word);
    }
    push(selection);

    let start = selection.start();
    let end = selection.end();
    for (open, close) in enclosing_brackets(document, start, end) {
        // 先选括号内部内容，再选包含括号的范围。
        let inner_start = crate::selection::move_right(document, open);
        if inner_start < close {
            push(Selection {
                anchor: inner_start,
                head: close,
            });
        }
        let after_close = crate::selection::move_right(document, close);
        push(Selection {
            anchor: open,
            head: after_close,
        });
    }

    let line = start.line.min(document.line_count().saturating_sub(1));
    let line_len = document.line_len(line);
    push(Selection {
        anchor: Position::new(line, 0),
        head: Position::new(line, line_len),
    });
    if line + 1 < document.line_count() {
        push(Selection {
            anchor: Position::new(line, 0),
            head: Position::new(line + 1, 0),
        });
    }

    // 段落：上下扩展到空行边界，再包住相邻空行形成整块。
    let first = paragraph_start(document, line);
    let last = paragraph_end(document, line);
    push(Selection {
        anchor: Position::new(first, 0),
        head: Position::new(last, document.line_len(last)),
    });
    if first > 0 {
        push(Selection {
            anchor: Position::new(first - 1, 0),
            head: Position::new(last, document.line_len(last)),
        });
    }

    let last_line = document.line_count().saturating_sub(1);
    push(Selection {
        anchor: Position::default(),
        head: Position::new(last_line, document.line_len(last_line)),
    });
    ranges
}

/// 光标所在（或紧邻左侧）的标识符 / 词范围；空白或纯标点时返回单字符范围。
#[must_use]
pub fn word_range_at(document: &TextDocument, position: Position) -> Option<Selection> {
    let line_no = position.line.min(document.line_count().saturating_sub(1));
    let chars: Vec<char> = document.line(line_no).chars().collect();
    if chars.is_empty() {
        return None;
    }
    let column = position.column.min(chars.len());
    let is_word = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    let (seed, on_word) = if column < chars.len() && is_word(chars[column]) {
        (column, true)
    } else if column > 0 && is_word(chars[column - 1]) {
        (column - 1, true)
    } else if column < chars.len() {
        (column, false)
    } else {
        return None;
    };
    let mut start = seed;
    let mut end = seed + 1;
    if on_word {
        while start > 0 && is_word(chars[start - 1]) {
            start -= 1;
        }
        while end < chars.len() && is_word(chars[end]) {
            end += 1;
        }
    } else if chars[seed].is_whitespace() {
        while start > 0 && chars[start - 1].is_whitespace() {
            start -= 1;
        }
        while end < chars.len() && chars[end].is_whitespace() {
            end += 1;
        }
    }
    Some(Selection {
        anchor: Position::new(line_no, start),
        head: Position::new(line_no, end),
    })
}

fn paragraph_start(document: &TextDocument, line: usize) -> usize {
    let mut current = line;
    while current > 0 && !document.line(current - 1).trim().is_empty() {
        current -= 1;
    }
    while current > 0 && document.line(current).trim().is_empty() {
        current -= 1;
    }
    current
}

fn paragraph_end(document: &TextDocument, line: usize) -> usize {
    let last = document.line_count().saturating_sub(1);
    let mut current = line;
    while current < last && !document.line(current + 1).trim().is_empty() {
        current += 1;
    }
    while current < last && document.line(current).trim().is_empty() {
        current += 1;
    }
    current
}

/// 找到包围 `start..end` 的括号对（由内到外）。
///
/// 采用简化扫描：逐字符匹配 `()[]{}`，不解析字符串与注释；对编辑器扩选够用，
/// 且只在命令触发时运行一次。
fn enclosing_brackets(
    document: &TextDocument,
    start: Position,
    end: Position,
) -> Vec<(Position, Position)> {
    const PAIRS: [(char, char); 3] = [('(', ')'), ('[', ']'), ('{', '}')];
    let mut stack: Vec<(char, Position)> = Vec::new();
    let mut pairs: Vec<(Position, Position)> = Vec::new();
    for (line, text) in document.lines().iter().enumerate() {
        for (column, ch) in text.chars().enumerate() {
            let position = Position::new(line, column);
            if PAIRS.iter().any(|(open, _)| *open == ch) {
                stack.push((ch, position));
            } else if let Some((open, _)) = PAIRS.iter().find(|(_, close)| *close == ch)
                && let Some(index) = stack.iter().rposition(|(candidate, _)| candidate == open)
            {
                let (_, open_position) = stack.remove(index);
                pairs.push((open_position, position));
            }
        }
    }
    let mut enclosing: Vec<(Position, Position)> = pairs
        .into_iter()
        .filter(|(open, close)| *open <= start && *close >= end)
        .collect();
    enclosing.sort_by_key(|(open, close)| {
        (
            close.line - open.line,
            close.column.saturating_sub(open.column),
        )
    });
    enclosing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_from_word_to_brackets_to_document() {
        let document = TextDocument::from_text("fn main() {\n    call(bar);\n}");
        let caret = Selection::caret(Position::new(1, 10));
        let ranges = selection_ranges(&document, caret);
        assert!(ranges.len() >= 4);
        assert_eq!(
            ranges[0],
            Selection {
                anchor: Position::new(1, 9),
                head: Position::new(1, 12),
            }
        );
        assert!(
            ranges
                .iter()
                .any(|range| range.anchor == Position::new(1, 8)
                    && range.head == Position::new(1, 13))
        );
        let last = ranges.last().copied().unwrap();
        assert_eq!(last.anchor, Position::default());
        assert_eq!(last.end(), Position::new(2, 1));
    }

    #[test]
    fn empty_document_yields_no_ranges() {
        let document = TextDocument::from_text("");
        assert_eq!(
            selection_ranges(&document, Selection::caret(Position::default())).len(),
            0
        );
    }
}
