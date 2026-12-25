//! Smart selection（Expand / Shrink Selection）：按子词、词、括号、行、段、整文档逐级扩展。
//!
//! 对齐 rscode `editor/smart_select.rs` 的层级模型：括号扫描忽略字符串与注释，
//! 词边界使用 `WordClassifier`，并支持语言服务提供的额外层级。

use crate::config::LanguageConfig;
use crate::document::TextDocument;
use crate::selection::{Position, Selection};
use crate::word_operations::{DEFAULT_WORD_SEPARATORS, WordClassifier, word_at_position};

/// 返回从内到外逐级扩大的选区候选；首项为当前选区（或光标所在子词/词）。
#[must_use]
pub fn selection_ranges(document: &TextDocument, selection: Selection) -> Vec<Selection> {
    selection_ranges_with_provided(document, selection, &[])
}

/// 合并语言服务提供的额外选区层级。
#[must_use]
pub fn selection_ranges_with_provided(
    document: &TextDocument,
    selection: Selection,
    provided: &[Selection],
) -> Vec<Selection> {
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
    if let Some(subword) = subword_range_at(document, head) {
        push(subword);
    }
    if let Some(word) = word_range_at(document, head) {
        push(word);
    }
    push(selection);

    if !provided.is_empty() {
        let mut extra: Vec<Selection> = provided
            .iter()
            .copied()
            .filter(|candidate| {
                !candidate.is_empty()
                    && candidate.start() <= selection.start()
                    && candidate.end() >= selection.end()
            })
            .collect();
        extra.sort_by_key(|candidate| {
            let start = document.position_to_offset(candidate.start());
            let end = document.position_to_offset(candidate.end());
            end.saturating_sub(start)
        });
        for candidate in extra {
            push(candidate);
        }
    }

    let start = selection.start();
    let end = selection.end();
    for (open, close) in enclosing_brackets(document, start, end) {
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

/// 光标所在（或紧邻左侧）的完整词范围，使用默认词分隔符。
#[must_use]
pub fn word_range_at(document: &TextDocument, position: Position) -> Option<Selection> {
    let line_no = position.line.min(document.line_count().saturating_sub(1));
    let line = document.line(line_no);
    let chars: Vec<char> = line.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let classifier = WordClassifier::default();
    if let Some(range) = word_at_position(&classifier, line, position.column) {
        return Some(Selection {
            anchor: Position::new(line_no, range.start),
            head: Position::new(line_no, range.end),
        });
    }
    let column = position.column.min(chars.len());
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

fn is_word(c: char) -> bool {
    !c.is_whitespace() && !DEFAULT_WORD_SEPARATORS.contains(c)
}

/// 光标所在的 camelCase / snake_case 子词范围（`selectSubwords`）。
#[must_use]
pub fn subword_range_at(document: &TextDocument, position: Position) -> Option<Selection> {
    let word = word_range_at(document, position)?;
    let line = word.start().line;
    let chars: Vec<char> = document.line(line).chars().collect();
    let start = word.start().column;
    let end = word.end().column;
    let column = position.column.clamp(start, end);
    let mut segments: Vec<(usize, usize)> = Vec::new();
    let mut current_start = start;
    let mut index = start;
    while index < end {
        let ch = chars[index];
        let boundary_before = index > current_start
            && (ch == '_'
                || ch == '-'
                || ((chars[index - 1].is_lowercase() || chars[index - 1].is_numeric())
                    && ch.is_uppercase())
                || (chars[index - 1].is_uppercase()
                    && ch.is_uppercase()
                    && chars.get(index + 1).is_some_and(|next| next.is_lowercase())));
        if boundary_before {
            if current_start < index {
                segments.push((current_start, index));
            }
            if matches!(ch, '_' | '-') {
                index += 1;
                current_start = index;
                continue;
            }
            current_start = index;
        }
        index += 1;
    }
    if current_start < end {
        segments.push((current_start, end));
    }
    if segments.len() < 2 {
        return None;
    }
    let chosen = segments
        .iter()
        .find(|&&(seg_start, seg_end)| seg_start <= column && column < seg_end)
        .or_else(|| {
            column
                .checked_sub(1)
                .and_then(|before| segments.iter().find(|&&(s, e)| s <= before && before < e))
        })
        .copied()?;
    Some(Selection {
        anchor: Position::new(line, chosen.0),
        head: Position::new(line, chosen.1),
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

#[derive(Default)]
struct ScanState {
    string: Option<char>,
    line_comment: bool,
    block_comment: bool,
    escape: bool,
}

/// 找到包围 `start..end` 的括号对（由内到外），跳过字符串与注释中的括号。
fn enclosing_brackets(
    document: &TextDocument,
    start: Position,
    end: Position,
) -> Vec<(Position, Position)> {
    const PAIRS: [(char, char); 3] = [('(', ')'), ('[', ']'), ('{', '}')];
    let language: &LanguageConfig = &document.language;
    let line_comment: Vec<char> = language
        .line_comment
        .as_deref()
        .unwrap_or("")
        .chars()
        .collect();
    let block_comment: Option<(Vec<char>, Vec<char>)> =
        language.block_comment.as_ref().map(|(s, e)| {
            (
                s.chars().collect::<Vec<char>>(),
                e.chars().collect::<Vec<char>>(),
            )
        });
    let mut stack: Vec<(char, Position)> = Vec::new();
    let mut pairs: Vec<(Position, Position)> = Vec::new();
    let mut state = ScanState::default();
    for (line, text) in document.lines().iter().enumerate() {
        let chars: Vec<char> = text.chars().collect();
        state.line_comment = false;
        let mut index = 0;
        while index < chars.len() {
            let ch = chars[index];
            let position = Position::new(line, index);
            if state.block_comment {
                if let Some((_, close)) = &block_comment
                    && chars[index..].starts_with(close)
                {
                    state.block_comment = false;
                    index += close.len();
                    continue;
                }
                index += 1;
                continue;
            }
            if let Some(quote) = state.string {
                if state.escape {
                    state.escape = false;
                } else if ch == '\\' {
                    state.escape = true;
                } else if ch == quote {
                    state.string = None;
                }
                index += 1;
                continue;
            }
            if !line_comment.is_empty() && chars[index..].starts_with(&line_comment) {
                break;
            }
            if let Some((open, _close)) = &block_comment
                && chars[index..].starts_with(open)
            {
                state.block_comment = true;
                index += open.len();
                continue;
            }
            if matches!(ch, '"' | '\'' | '`') {
                state.string = Some(ch);
                index += 1;
                continue;
            }
            if PAIRS.iter().any(|(open, _)| *open == ch) {
                stack.push((ch, position));
            } else if let Some((open, _)) = PAIRS.iter().find(|(_, close)| *close == ch)
                && let Some(pos) = stack.iter().rposition(|(candidate, _)| candidate == open)
            {
                let (_, open_position) = stack.remove(pos);
                pairs.push((open_position, position));
            }
            index += 1;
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

    #[test]
    fn subword_expands_before_whole_word() {
        let document = TextDocument::from_text("let fooBarBaz = 1;");
        let caret = Selection::caret(Position::new(0, 8));
        let ranges = selection_ranges(&document, caret);
        assert_eq!(
            ranges[0],
            Selection {
                anchor: Position::new(0, 7),
                head: Position::new(0, 10),
            }
        );
        assert_eq!(
            ranges[1],
            Selection {
                anchor: Position::new(0, 4),
                head: Position::new(0, 13),
            }
        );
    }

    #[test]
    fn brackets_inside_strings_and_comments_are_ignored() {
        let mut document = TextDocument::from_text("let s = \"(\";\ncall(x);");
        document.language = LanguageConfig::for_id("rust");
        let caret = Selection::caret(Position::new(1, 5));
        let ranges = selection_ranges(&document, caret);
        assert!(ranges.iter().any(|range| {
            range.anchor == Position::new(1, 4) && range.head == Position::new(1, 7)
        }));
        assert!(!ranges.iter().any(|range| {
            range.anchor == Position::new(0, 9) || range.end() == Position::new(0, 9)
        }));
    }

    #[test]
    fn provided_ranges_extend_the_chain() {
        let document = TextDocument::from_text("alpha beta gamma");
        let selection = Selection::caret(Position::new(0, 2));
        let provided = vec![
            Selection {
                anchor: Position::new(0, 0),
                head: Position::new(0, 5),
            },
            Selection {
                anchor: Position::new(0, 0),
                head: Position::new(0, 10),
            },
        ];
        let ranges = selection_ranges_with_provided(&document, selection, &provided);
        assert!(ranges.contains(&provided[1]));
        let pos0 = ranges
            .iter()
            .position(|range| *range == provided[0])
            .unwrap();
        let pos1 = ranges
            .iter()
            .position(|range| *range == provided[1])
            .unwrap();
        assert!(pos0 < pos1);
    }
}
