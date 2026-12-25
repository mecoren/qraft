//! 剪贴板模型：复制文本/行列状态、列块粘贴与富文本 HTML 片段（对齐 `clipboard.rs`）。

use crate::cursor;
use crate::edit::{Replace, TextModel, end_of};
use crate::selection::{Position, Selection};

/// `getPlainTextToCopy` 的结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CopiedText {
    pub text: String,
    pub from_empty_selection: bool,
    pub is_block: bool,
    pub multicursor_text: Option<Vec<String>>,
}

/// `TokenMetadata` 的字形位（1 italic / 2 bold / 4 underline / 8 strikethrough）。
pub const FONT_STYLE_ITALIC: i32 = 1;
pub const FONT_STYLE_BOLD: i32 = 2;
pub const FONT_STYLE_UNDERLINE: i32 = 4;
pub const FONT_STYLE_STRIKETHROUGH: i32 = 8;

/// 富文本复制用的行内 token：字符结束位置、前景色索引与字形位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HtmlToken {
    pub end: usize,
    pub foreground: usize,
    pub font_style: i32,
}

/// 富文本复制的字体信息。
#[derive(Clone, Debug, PartialEq)]
pub struct FontInfo {
    pub family: String,
    pub weight: String,
    pub size: f64,
    pub line_height: f64,
}

impl Default for FontInfo {
    fn default() -> Self {
        Self {
            family: "Menlo, Monaco, 'Courier New', monospace".to_string(),
            weight: "normal".to_string(),
            size: 12.0,
            line_height: 18.0,
        }
    }
}

fn overtype_end(lines: &[String], selection: Selection, text: &str) -> Position {
    let end = selection.end();
    let delta = (text.chars().count() + usize::from(selection.is_empty())).saturating_sub(1);
    let line_len = lines[end.line].chars().count();
    Position::new(end.line, (end.column + delta).min(line_len))
}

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

impl TextModel {
    /// `getPlainTextToCopy`：按文档顺序复制各选区；`emptySelectionClipboard` 时空光标复制整行。
    #[must_use]
    pub fn copy_text(&self, empty_selection_clipboard: bool) -> CopiedText {
        let document = self.document();
        let lines = document.lines();
        let eol = document.eol.as_str();
        let mut selections = self.selections().to_vec();
        selections.sort_by_key(|selection| (selection.start(), selection.end()));
        let whole_lines = empty_selection_clipboard && selections.iter().any(Selection::is_empty);
        let mut pieces = Vec::new();
        let mut previous_line = None;
        for selection in selections {
            let line = selection.start().line;
            if !selection.is_empty() {
                pieces.push(
                    text_between(lines, selection.start(), selection.end()).replace('\n', eol),
                );
            } else if whole_lines && previous_line != Some(line) {
                pieces.push(format!(
                    "{}{eol}",
                    lines.get(line).map_or("", String::as_str)
                ));
            }
            previous_line = Some(line);
        }
        let from_empty_selection = empty_selection_clipboard
            && self.selections().len() == 1
            && self.primary_selection().is_empty();
        let multicursor_text = (pieces.len() > 1).then(|| pieces.clone());
        CopiedText {
            text: pieces.join(eol),
            from_empty_selection,
            is_block: self.is_column_selection(),
            multicursor_text,
        }
    }

    /// `ColumnSelectionPasteCommand`：把多行文本按列块粘贴到选区下方，并按块宽度补空格。
    pub fn paste_column_block(&mut self, text: &str, tab_size: usize, overtype: bool) -> bool {
        if self.selections().is_empty() {
            return false;
        }
        let selection = self.primary_selection();
        let lines = self.document().lines().to_vec();
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        let source: Vec<String> = normalized.split('\n').map(str::to_string).collect();
        let start = selection.start();
        let column = cursor::visible_column_from_column(
            lines.get(start.line).map_or("", String::as_str),
            start.column,
            tab_size,
        );
        let padded = pad_to_block_width(&source, column, tab_size);
        let last_line = lines.len().saturating_sub(1);
        let mut edits = Vec::new();
        let mut cursor = selection.end();
        for (index, line_text) in padded.iter().enumerate() {
            let line = selection.end().line + index;
            if line > last_line {
                let end = Position::new(last_line, line_len(&lines, last_line));
                let padding = " ".repeat(column);
                let rest = padded[index..].join(&format!("\n{padding}"));
                let inserted = format!("\n{padding}{rest}");
                cursor = end_of(end, &inserted);
                edits.push(Replace::new(end, end, inserted));
                break;
            }
            let (range, line_text) = if index == 0 {
                (selection, line_text.clone())
            } else {
                let at = cursor::column_from_visible(&lines[line], column, tab_size);
                let mut padded_line = line_text.clone();
                if at == line_len(&lines, line) {
                    let end_column = cursor::visible_column_from_column(&lines[line], at, tab_size);
                    padded_line = " ".repeat(column.saturating_sub(end_column)) + &padded_line;
                }
                (Selection::caret(Position::new(line, at)), padded_line)
            };
            let end = if overtype {
                overtype_end(&lines, range, &line_text)
            } else {
                range.end()
            };
            cursor = end_of(range.start(), &line_text);
            edits.push(Replace::new(range.start(), end, line_text));
        }
        if edits.is_empty() {
            return false;
        }
        let selections = vec![Selection::caret(cursor)];
        self.apply_edits_selecting(edits, selections);
        true
    }
}

fn pad_to_block_width(text: &[String], column: usize, tab_size: usize) -> Vec<String> {
    let prefix = " ".repeat(column);
    let ends: Vec<usize> = text
        .iter()
        .map(|line| {
            let with_prefix = format!("{prefix}{line}");
            cursor::visible_column_from_column(&with_prefix, with_prefix.chars().count(), tab_size)
        })
        .collect();
    let block_end = ends.iter().copied().fold(column, usize::max);
    text.iter()
        .zip(ends)
        .map(|(line, end)| format!("{line}{}", " ".repeat(block_end - end)))
        .collect()
}

/// `tokenizeLineToHTML`：把一行字符范围转成带行内样式的 `<span>` 片段。
#[must_use]
pub fn tokenize_line_to_html(
    text: &str,
    tokens: &[HtmlToken],
    color_map: &[String],
    start_offset: usize,
    end_offset: usize,
    tab_size: usize,
    use_nbsp: bool,
) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut result = String::from("<div>");
    let mut char_index = 0;
    let mut width = 0;
    let mut prev_is_space = true;
    for token in tokens {
        let mut part = String::new();
        while char_index < token.end && char_index < end_offset {
            let c = chars.get(char_index).copied().unwrap_or(' ');
            width += if crate::word_wrap::is_full_width_character(c as u32) {
                2
            } else {
                usize::from(c != '\t')
            };
            if char_index < start_offset {
                if c == '\t' {
                    width += tab_size - width % tab_size;
                }
                char_index += 1;
                continue;
            }
            let mut space = |part: &mut String| {
                if use_nbsp && prev_is_space {
                    part.push_str("&#160;");
                    prev_is_space = false;
                } else {
                    part.push(' ');
                    prev_is_space = true;
                }
            };
            match c {
                '\t' => {
                    let spaces = tab_size - width % tab_size;
                    width += spaces;
                    for _ in 0..spaces {
                        space(&mut part);
                    }
                }
                ' ' => space(&mut part),
                _ => {
                    match c {
                        '<' => part.push_str("&lt;"),
                        '>' => part.push_str("&gt;"),
                        '&' => part.push_str("&amp;"),
                        '\0' => part.push_str("&#00;"),
                        '\u{feff}' | '\u{2028}' | '\u{2029}' | '\u{85}' => part.push('\u{fffd}'),
                        '\r' => part.push_str("&#8203"),
                        c => part.push(c),
                    }
                    prev_is_space = false;
                }
            }
            char_index += 1;
        }
        if token.end <= start_offset {
            continue;
        }
        result.push_str(&format!(
            "<span style=\"{}\">{part}</span>",
            inline_style(token, color_map)
        ));
        if token.end > end_offset || char_index >= end_offset || start_offset >= end_offset {
            break;
        }
    }
    result.push_str("</div>");
    result
}

fn inline_style(token: &HtmlToken, color_map: &[String]) -> String {
    let color = color_map
        .get(token.foreground)
        .map_or("inherit", String::as_str);
    let mut style = format!("color: {color};");
    if token.font_style & FONT_STYLE_ITALIC != 0 {
        style.push_str("font-style: italic;");
    }
    if token.font_style & FONT_STYLE_BOLD != 0 {
        style.push_str("font-weight: bold;");
    }
    let mut decoration = String::new();
    if token.font_style & FONT_STYLE_UNDERLINE != 0 {
        decoration.push_str(" underline");
    }
    if token.font_style & FONT_STYLE_STRIKETHROUGH != 0 {
        decoration.push_str(" line-through");
    }
    if !decoration.is_empty() {
        style.push_str(&format!("text-decoration:{decoration};"));
    }
    style
}

/// `_tokenizeToString`：把每行 token 转成 `mtk*` 类 span，行间 `<br/>`。
#[must_use]
pub fn tokenize_to_string(
    text: &str,
    line_tokens: impl Fn(&[String], usize) -> Vec<HtmlToken>,
) -> String {
    let mut lines = Vec::new();
    for line in text.split("\r\n") {
        lines.extend(line.split(['\r', '\n']).map(str::to_owned));
    }
    let mut result = String::from("<div class=\"monaco-tokenized-source\">");
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            result.push_str("<br/>");
        }
        let chars: Vec<char> = line.chars().collect();
        let mut start = 0;
        for token in line_tokens(&lines, index) {
            let mut class = format!("mtk{}", token.foreground);
            for (bit, name) in [
                (FONT_STYLE_ITALIC, " mtki"),
                (FONT_STYLE_BOLD, " mtkb"),
                (FONT_STYLE_UNDERLINE, " mtku"),
                (FONT_STYLE_STRIKETHROUGH, " mtks"),
            ] {
                if token.font_style & bit != 0 {
                    class.push_str(name);
                }
            }
            let part: String = chars[start.min(chars.len())..token.end.min(chars.len())]
                .iter()
                .collect();
            let escaped = part
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            result.push_str(&format!("<span class=\"{class}\">{escaped}</span>"));
            start = token.end;
        }
    }
    result.push_str("</div>");
    result
}

/// `getRichTextToCopy`：对整个选区生成带编辑器颜色与字体的 HTML。
#[must_use]
pub fn rich_text_to_copy(
    lines: &[String],
    language_id: &str,
    selections: &[Selection],
    empty_selection_clipboard: bool,
    font: &FontInfo,
    color_map: &[String],
    tab_size: usize,
    line_tokens: impl Fn(usize) -> Vec<HtmlToken>,
) -> Option<(String, String)> {
    if language_id == "plaintext" || selections.len() != 1 {
        return None;
    }
    let mut start = selections[0].start();
    let mut end = selections[0].end();
    if start == end {
        if !empty_selection_clipboard {
            return None;
        }
        start = Position::new(start.line, 0);
        end = Position::new(
            start.line,
            lines.get(start.line).map_or(0, |line| line.chars().count()),
        );
    }
    let foreground = color_map.get(1).map_or("#000000", String::as_str);
    let background = color_map.get(2).map_or("#ffffff", String::as_str);
    let mut html = format!(
        "<div style=\"color: {foreground};background-color: {background};font-family: {};font-weight: {};font-size: {}px;line-height: {}px;white-space: pre;\">",
        font.family, font.weight, font.size, font.line_height
    );
    for line in start.line..=end.line.min(lines.len().saturating_sub(1)) {
        let text = &lines[line];
        let start_offset = if line == start.line { start.column } else { 0 };
        let end_offset = if line == end.line {
            end.column.min(text.chars().count())
        } else {
            text.chars().count()
        };
        if text.is_empty() {
            html.push_str("<br>");
        } else {
            html.push_str(&tokenize_line_to_html(
                text,
                &line_tokens(line),
                color_map,
                start_offset,
                end_offset,
                tab_size,
                false,
            ));
        }
    }
    html.push_str("</div>");
    Some((html, language_id.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Indentation, LanguageConfig};

    #[test]
    fn copy_text_respects_selection_order_and_empty_line_clipboard() {
        let mut model = TextModel::new("ab\ncd\n");
        model.set_selection(Selection::caret(Position::new(1, 1)));
        let copied = model.copy_text(true);
        assert_eq!(copied.text, "cd\n");
        assert!(copied.from_empty_selection);
        assert_eq!(copied.multicursor_text, None);

        model.set_selections(vec![
            Selection {
                anchor: Position::new(1, 0),
                head: Position::new(1, 2),
            },
            Selection {
                anchor: Position::new(0, 0),
                head: Position::new(0, 1),
            },
        ]);
        let copied = model.copy_text(false);
        assert_eq!(copied.text, "a\ncd");
        assert_eq!(
            copied.multicursor_text,
            Some(vec!["a".to_string(), "cd".to_string()])
        );
    }

    #[test]
    fn column_block_paste_places_lines_at_visible_column() {
        let mut model = TextModel::with_config(
            "abcdef\nab\nabcdef",
            LanguageConfig::for_id("rust"),
            Indentation::default(),
            None,
        );
        model.set_selection(Selection {
            anchor: Position::new(0, 2),
            head: Position::new(0, 4),
        });
        assert!(model.paste_column_block("X\nY", 4, false));
        assert_eq!(model.text(), "abXef\nabY\nabcdef");
    }

    #[test]
    fn column_block_paste_appends_beyond_last_line() {
        let mut model = TextModel::new("abc");
        model.set_selection(Selection {
            anchor: Position::new(0, 1),
            head: Position::new(0, 2),
        });
        assert!(model.paste_column_block("X\nY", 4, false));
        assert_eq!(model.text(), "aXc\n Y");
    }

    #[test]
    fn html_token_helpers_escape_and_style() {
        let html = tokenize_line_to_html(
            "a<b\t",
            &[
                HtmlToken {
                    end: 2,
                    foreground: 1,
                    font_style: FONT_STYLE_BOLD,
                },
                HtmlToken {
                    end: 4,
                    foreground: 2,
                    font_style: 0,
                },
            ],
            &[
                "#000000".to_string(),
                "#ff0000".to_string(),
                "#00ff00".to_string(),
            ],
            0,
            4,
            4,
            false,
        );
        assert!(html.contains("color: #ff0000;font-weight: bold;"));
        assert!(html.contains("a&lt;"));
        let tokens = tokenize_to_string("a\nb", |lines, line| {
            vec![HtmlToken {
                end: lines[line].chars().count(),
                foreground: 0,
                font_style: 0,
            }]
        });
        assert!(tokens.contains("<br/>"));
    }

    #[test]
    fn rich_text_copy_returns_none_for_plaintext_or_multi_selection() {
        let lines = vec!["let x = 1;".to_string()];
        let selection = Selection::caret(Position::new(0, 0));
        assert!(
            rich_text_to_copy(
                &lines,
                "plaintext",
                &[selection],
                true,
                &FontInfo::default(),
                &["#000".into(), "#fff".into(), "#000".into()],
                4,
                |_| Vec::new()
            )
            .is_none()
        );
        assert!(
            rich_text_to_copy(
                &lines,
                "rust",
                &[selection, selection],
                true,
                &FontInfo::default(),
                &["#000".into(), "#fff".into(), "#000".into()],
                4,
                |_| Vec::new()
            )
            .is_none()
        );
        let (html, mode) = rich_text_to_copy(
            &lines,
            "rust",
            &[selection],
            true,
            &FontInfo::default(),
            &["#000".into(), "#fff".into(), "#000".into()],
            4,
            |_| {
                vec![HtmlToken {
                    end: 10,
                    foreground: 0,
                    font_style: 0,
                }]
            },
        )
        .unwrap();
        assert_eq!(mode, "rust");
        assert!(html.starts_with("<div style="));
    }
}
