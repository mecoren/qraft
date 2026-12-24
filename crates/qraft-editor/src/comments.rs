//! 行/块注释切换。
//!
//! 对应 rscode `editor/comment.rs` 的核心行为：多行选区按最小缩进插入行注释，
//! 全部已注释时移除；没有行注释的语言退回块注释包裹。

use crate::config::{Indentation, LanguageConfig};
use crate::selection::Selection;

/// 切换一段文本（`selection` 为字符位置范围）的注释。
#[must_use]
pub fn toggle_line_comments(
    text: &str,
    selection: Selection,
    language: &LanguageConfig,
    indentation: Indentation,
) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    if lines.is_empty() {
        return text.to_string();
    }
    let start = selection.start().line.min(lines.len() - 1);
    let mut end = selection.end().line.min(lines.len() - 1);
    if end > start && selection.end().column == 0 {
        end -= 1;
    }
    if end < start {
        return text.to_string();
    }

    let Some(token) = language.line_comment.as_deref() else {
        if let Some((block_start, block_end)) = language.block_comment.as_ref() {
            return wrap_block_comment(text, selection, block_start, block_end);
        }
        return text.to_string();
    };

    let range = start..=end;
    let non_empty: Vec<usize> = range
        .clone()
        .filter(|&line| !lines[line].trim().is_empty())
        .collect();
    if non_empty.is_empty() {
        return text.to_string();
    }
    let indentation_width = non_empty
        .iter()
        .map(|&line| leading_whitespace(lines[line]).len())
        .min()
        .unwrap_or(0);
    let all_commented = non_empty
        .iter()
        .all(|&line| lines[line].trim_start().starts_with(token));

    let mut out_lines: Vec<String> = lines.iter().map(|line| (*line).to_string()).collect();
    if all_commented {
        for &line in &non_empty {
            let text_line = &out_lines[line];
            let indent_len = leading_whitespace(text_line).len();
            let rest = &text_line[indent_len..];
            if let Some(after) = rest.strip_prefix(token) {
                let after = after.strip_prefix(' ').unwrap_or(after);
                out_lines[line] = format!("{}{}", &text_line[..indent_len], after);
            }
        }
    } else {
        for line in range {
            if lines[line].trim().is_empty() {
                continue;
            }
            let indent_len = leading_whitespace(lines[line]).len().min(indentation_width);
            let (indent, rest) = lines[line].split_at(indent_len);
            let rest = if rest.trim().is_empty() {
                rest
            } else {
                rest.trim_start_matches([' ', '\t'])
            };
            out_lines[line] = format!("{indent}{token} {rest}");
        }
    }
    let _ = indentation;
    out_lines.join("\n")
}

fn leading_whitespace(line: &str) -> &str {
    let end = line
        .find(|c: char| c != ' ' && c != '\t')
        .unwrap_or(line.len());
    &line[..end]
}

fn wrap_block_comment(text: &str, selection: Selection, start: &str, end: &str) -> String {
    let start_offset = text_offset(text, selection.start().line, selection.start().column);
    let end_offset = text_offset(text, selection.end().line, selection.end().column);
    let selected = &text[start_offset..end_offset];
    if selected.starts_with(start)
        && selected.ends_with(end)
        && selected.len() >= start.len() + end.len()
    {
        let inner = &selected[start.len()..selected.len() - end.len()];
        let mut out = String::with_capacity(text.len());
        out.push_str(&text[..start_offset]);
        out.push_str(inner);
        out.push_str(&text[end_offset..]);
        out
    } else {
        let mut out = String::with_capacity(text.len() + start.len() + end.len() + 2);
        out.push_str(&text[..start_offset]);
        out.push_str(start);
        out.push(' ');
        out.push_str(selected);
        out.push(' ');
        out.push_str(end);
        out.push_str(&text[end_offset..]);
        out
    }
}

fn text_offset(text: &str, line: usize, column: usize) -> usize {
    let mut current_line = 0usize;
    let mut current_column = 0usize;
    for (offset, ch) in text.char_indices() {
        if current_line == line && current_column == column {
            return offset;
        }
        if ch == '\n' {
            if current_line == line {
                return offset;
            }
            current_line += 1;
            current_column = 0;
        } else {
            current_column += 1;
        }
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selection::Position;

    fn language() -> LanguageConfig {
        LanguageConfig::for_id("rust")
    }

    #[test]
    fn comments_and_uncomments_lines() {
        let selection = Selection {
            anchor: Position::new(0, 0),
            head: Position::new(2, 10),
        };
        let text = "let a = 1;\nlet b = 2;\nlet c = 3;";
        let commented = toggle_line_comments(text, selection, &language(), Indentation::default());
        assert_eq!(commented, "// let a = 1;\n// let b = 2;\n// let c = 3;");
        let uncommented =
            toggle_line_comments(&commented, selection, &language(), Indentation::default());
        assert_eq!(uncommented, text);
    }

    #[test]
    fn comments_keep_indentation() {
        let selection = Selection {
            anchor: Position::new(0, 4),
            head: Position::new(1, 2),
        };
        let text = "    let a = 1;\n    let b = 2;";
        let commented = toggle_line_comments(text, selection, &language(), Indentation::default());
        assert_eq!(commented, "    // let a = 1;\n    // let b = 2;");
    }

    #[test]
    fn skips_empty_lines_and_falls_back_to_block_comment() {
        let selection = Selection {
            anchor: Position::new(0, 0),
            head: Position::new(0, 5),
        };
        let language = LanguageConfig::for_id("html");
        let commented = toggle_line_comments("<div>", selection, &language, Indentation::default());
        assert_eq!(commented, "<!-- <div> -->");
    }
}
