//! 就地取值替换（`inPlaceReplace`）：数字与布尔/访问修饰符的上一/下一取值。
//!
//! 移植自 rscode `editor/in_place_replace.rs`（Apache-2.0），以默认词分隔规则
//! 近似 `DEFAULT_WORD_REGEXP` 的「数字小数或非分隔符串」匹配。

use crate::edit::{Replace, TextModel, text_between};
use crate::selection::{Position, Selection};
use crate::word_operations::{WordClassifier, word_at_position};

/// 编辑器默认词分隔符集合（`editor.wordSeparators` 默认值）。
const SEPARATORS: &str = "`~!@#$%^&*()-=+[{]}\\|;:'\",.<>/?";

/// 取值集合（布尔与常见访问修饰符）。
const VALUE_SETS: [&[&str]; 4] = [
    &["true", "false"],
    &["True", "False"],
    &[
        "Private",
        "Public",
        "Friend",
        "ReadOnly",
        "Partial",
        "Protected",
        "WriteOnly",
    ],
    &["public", "protected", "private"],
];

/// 数字或取值集合的下一篇/上一项；无法识别时返回 `None`。
pub fn next_value(text: &str, up: bool) -> Option<String> {
    number_replace(text, up).or_else(|| text_replace(text, up))
}

fn number_replace(value: &str, up: bool) -> Option<String> {
    let number = js_number(value)?;
    if number == 0.0 && !up {
        return None;
    }
    let decimals = value.len() as f64 - value.rfind('.').map_or(0., |dot| dot as f64 + 1.);
    let precision = 10f64.powf(decimals);
    let stepped = (number * precision).floor() + if up { precision } else { -precision };
    Some(format_js_number(stepped / precision))
}

fn js_number(value: &str) -> Option<f64> {
    let unsigned = value.strip_prefix(['+', '-']).unwrap_or(value);
    if unsigned == "Infinity" {
        return Some(if value.starts_with('-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        });
    }
    if !value
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'))
    {
        return None;
    }
    value.parse().ok()
}

/// 近似 JS `Number.prototype.toString()` 的常见输出（整数不带 `.0`）。
fn format_js_number(value: f64) -> String {
    if value.is_infinite() {
        return if value.is_sign_negative() {
            "-Infinity".to_string()
        } else {
            "Infinity".to_string()
        };
    }
    if value == 0.0 {
        return "0".to_string();
    }
    let abs = value.abs();
    if abs >= 1e21 || (abs < 1e-6 && value.fract() != 0.0) {
        return format!("{value:e}");
    }
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        let mut text = format!("{value}");
        if text.contains('e') {
            text = format!("{value}");
        }
        text
    }
}

fn text_replace(value: &str, up: bool) -> Option<String> {
    for set in VALUE_SETS {
        if let Some(index) = set.iter().position(|item| *item == value) {
            let next = if up {
                (index + 1) % set.len()
            } else {
                (index + set.len() - 1) % set.len()
            };
            return Some(set[next].to_string());
        }
    }
    None
}

fn is_word_char(ch: char) -> bool {
    !ch.is_whitespace() && !SEPARATORS.contains(ch)
}

/// 在 `line` 的 `column` 处或周围取词（数字小数或非分隔符连续串）。
fn word_at(line: &str, column: usize) -> Option<(usize, usize, String)> {
    let chars: Vec<char> = line.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let column = column.min(chars.len().saturating_sub(1));
    // 优先数字小数（可带负号与指数/后缀字母）。
    let mut start = column;
    if chars[start].is_ascii_digit()
        || (chars[start] == '-' && chars.get(start + 1).is_some_and(char::is_ascii_digit))
    {
        if chars[start] == '-' {
            start += 1;
        }
        for index in (0..start).rev() {
            let ch = chars[index];
            if ch.is_ascii_digit() || ch == '.' {
                start = index;
            } else if ch == '-' && chars.get(index + 1).is_some_and(char::is_ascii_digit) {
                start = index;
                break;
            } else {
                break;
            }
        }
        let mut end = start;
        while end < chars.len()
            && (chars[end].is_ascii_alphanumeric() || matches!(chars[end], '.' | '+' | '-'))
        {
            end += 1;
        }
        let text: String = chars[start..end].iter().collect();
        if js_number(&text).is_some() {
            return Some((start, end, text));
        }
    }
    let mut start = column;
    while start > 0 && is_word_char(chars[start - 1]) {
        start -= 1;
    }
    let mut end = column;
    if end < chars.len() && is_word_char(chars[end]) {
        while end < chars.len() && is_word_char(chars[end]) {
            end += 1;
        }
    }
    (start < end).then(|| (start, end, chars[start..end].iter().collect()))
}

impl TextModel {
    /// 对主选区或光标处取词执行上一/下一取值替换。
    pub fn in_place_replace(&mut self, up: bool) -> bool {
        let selection = self.primary_selection();
        if selection.start().line != selection.end().line {
            return false;
        }
        let line_index = selection.start().line;
        let line = self.document.line(line_index).to_string();
        let line_total = self.document.line_len(line_index);
        let (start_col, end_col) = (
            selection.start().column.min(line_total),
            selection.end().column.min(line_total),
        );
        let mut target: Option<(Position, Position, String)> = None;
        if start_col == end_col {
            let next_col = (end_col + 1).min(line_total);
            let one = text_between(
                &self.document,
                Position::new(line_index, start_col),
                Position::new(line_index, next_col),
            );
            if let Some(value) = next_value(&one, up) {
                target = Some((
                    Position::new(line_index, start_col),
                    Position::new(line_index, next_col),
                    value,
                ));
            }
        } else {
            let selected = text_between(
                &self.document,
                Position::new(line_index, start_col),
                Position::new(line_index, end_col),
            );
            if let Some(value) = next_value(&selected, up) {
                target = Some((
                    Position::new(line_index, start_col),
                    Position::new(line_index, end_col),
                    value,
                ));
            }
        }
        if target.is_none() {
            let classifier = WordClassifier::default();
            let caret = selection.start().column;
            let range = word_at_position(&classifier, &line, caret)
                .or_else(|| word_at(&line, caret).map(|(start, end, _)| start..end));
            if let Some(range) = range {
                let word: String = line
                    .chars()
                    .skip(range.start)
                    .take(range.end.saturating_sub(range.start))
                    .collect();
                if let Some(value) = next_value(&word, up) {
                    target = Some((
                        Position::new(line_index, range.start),
                        Position::new(line_index, range.end),
                        value,
                    ));
                }
            }
        }
        let Some((start, end, value)) = target else {
            return false;
        };
        let value_len = value.chars().count();
        let selection_len = selection
            .end()
            .column
            .saturating_sub(selection.start().column);
        let grow = value_len > selection_len + 1;
        let inserted_end_column = start.column + value_len;
        let result_selection = if !selection.is_empty() || grow {
            Selection {
                anchor: Position::new(start.line, inserted_end_column.saturating_sub(value_len)),
                head: Position::new(start.line, inserted_end_column),
            }
        } else {
            Selection::caret(Position::new(
                start.line,
                selection.head.column.min(inserted_end_column),
            ))
        };
        let applied = self.apply_edits_selecting(
            vec![Replace::new(start, end, value)],
            vec![result_selection],
        );
        !applied.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn replace(text: &str, anchor: usize, head: usize, up: bool) -> (String, Selection) {
        let mut model = TextModel::new(text);
        model.set_selections(vec![Selection {
            anchor: Position::new(0, anchor),
            head: Position::new(0, head),
        }]);
        model.in_place_replace(up);
        (model.text(), model.primary_selection())
    }

    #[test]
    fn numbers_step_their_last_digit_and_value_sets_wrap() {
        assert_eq!(next_value("1", true).as_deref(), Some("2"));
        assert_eq!(next_value("1", false).as_deref(), Some("0"));
        assert_eq!(next_value("0", false), None);
        assert_eq!(next_value("1.5", true).as_deref(), Some("2.5"));
        assert_eq!(next_value("0.1", false).as_deref(), Some("-0.9"));
        assert_eq!(next_value("-1.25", true).as_deref(), Some("-0.25"));
        assert_eq!(next_value("9", true).as_deref(), Some("10"));
        assert_eq!(next_value("0x10", true), None);
        assert_eq!(next_value("true", true).as_deref(), Some("false"));
        assert_eq!(next_value("false", true).as_deref(), Some("true"));
        assert_eq!(next_value("Private", false).as_deref(), Some("WriteOnly"));
        assert_eq!(next_value("protected", true).as_deref(), Some("private"));
        assert_eq!(next_value("maybe", true), None);
    }

    #[test]
    fn caret_replaces_its_word_and_selection_its_text() {
        let range = |anchor, head| Selection {
            anchor: Position::new(0, anchor),
            head: Position::new(0, head),
        };
        assert_eq!(
            replace("x = true;", 5, 5, true),
            ("x = false;".into(), range(4, 9))
        );
        assert_eq!(
            replace("x = 41;", 4, 4, true),
            ("x = 51;".into(), range(4, 4))
        );
        assert_eq!(
            replace("x = 41;", 4, 6, true),
            ("x = 42;".into(), range(4, 6))
        );
        assert_eq!(
            replace("x = 1.5;", 4, 7, false),
            ("x = 0.5;".into(), range(4, 7))
        );
        assert_eq!(
            replace("x = y;", 4, 4, true),
            ("x = y;".into(), range(4, 4))
        );
    }
}
