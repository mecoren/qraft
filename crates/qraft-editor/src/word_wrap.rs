//! 按显示宽度折行：Tab、全角字符、组合字符与词边界感知。
//!
//! 行为移植并简化自 rscode `editor/word_wrap.rs`（Apache-2.0）：保留
//! `BREAK_BEFORE` / `BREAK_AFTER` 断行字符表、全角字符计两列、Tab 按制表位
//! 展开；不依赖 GPUI，供渲染层与模型层共用。

use std::ops::Range;

/// 在这些字符之前允许断行（rscode `wordWrapBreakBeforeCharacters`）。
pub const BREAK_BEFORE: &str = "([{\u{2018}\u{201C}\u{3008}\u{300A}\u{300C}\u{300E}\u{3010}\u{3014}\u{FF08}\u{FF3B}\u{FF5B}\u{FF62}\u{A3}\u{A5}\u{FF04}\u{FFE1}\u{FFE5}+\u{FF0B}";

/// 在这些字符之后允许断行（rscode `wordWrapBreakAfterCharacters`）。
pub const BREAK_AFTER: &str = " \t})]?|/&.,;\u{A2}\u{B0}\u{2032}\u{2033}\u{2030}\u{2103}\u{3001}\u{3002}\u{FF61}\u{FF64}\u{FFE0}\u{FF0C}\u{FF0E}\u{FF1A}\u{FF1B}\u{FF1F}\u{FF01}\u{FF05}\u{30FB}\u{FF65}\u{309D}\u{309E}\u{30FD}\u{30FE}\u{30FC}\u{30A1}\u{30A3}\u{30A5}\u{30A7}\u{30A9}\u{30C3}\u{30E3}\u{30E5}\u{30E7}\u{30EE}\u{30F5}\u{30F6}\u{3041}\u{3043}\u{3045}\u{3047}\u{3049}\u{3063}\u{3083}\u{3085}\u{3087}\u{308E}\u{3095}\u{3096}\u{31F0}\u{31F1}\u{31F2}\u{31F3}\u{31F4}\u{31F5}\u{31F6}\u{31F7}\u{31F8}\u{31F9}\u{31FA}\u{31FB}\u{31FC}\u{31FD}\u{31FE}\u{31FF}\u{3005}\u{303B}\u{FF67}\u{FF68}\u{FF69}\u{FF6A}\u{FF6B}\u{FF6C}\u{FF6D}\u{FF6E}\u{FF6F}\u{FF70}\u{201D}\u{3009}\u{300B}\u{300D}\u{300F}\u{3011}\u{3015}\u{FF09}\u{FF3D}\u{FF5D}\u{FF63}";

/// rscode `minimap::is_full_width_character`：东亚宽字符与全角符号占两列。
#[must_use]
pub const fn is_full_width_character(code: u32) -> bool {
    (code >= 0x2E80 && code <= 0xD7AF)
        || (code >= 0xF900 && code <= 0xFAFF)
        || (code >= 0xFF01 && code <= 0xFF5E)
        || (code >= 0xFFE0 && code <= 0xFFE6)
}

/// 组合字符与零宽连接符不占显示列。
#[must_use]
pub const fn is_zero_width_character(code: u32) -> bool {
    (code >= 0x0300 && code <= 0x036F)
        || (code >= 0x1AB0 && code <= 0x1AFF)
        || (code >= 0x1DC0 && code <= 0x1DFF)
        || (code >= 0x20D0 && code <= 0x20FF)
        || (code >= 0xFE00 && code <= 0xFE0F)
        || (code >= 0xFE20 && code <= 0xFE2F)
        || code == 0x200D
        || code == 0xFEFF
}

/// 单个字符在可见列上的宽度；`column` 为字符之前的可见列（Tab 对齐用）。
#[must_use]
pub fn char_width(ch: char, column: usize, tab_size: usize) -> usize {
    let tab_size = tab_size.max(1);
    if ch == '\t' {
        return tab_size - column % tab_size;
    }
    let code = ch as u32;
    if is_zero_width_character(code) || code < 0x20 {
        0
    } else if is_full_width_character(code) || crate::graphemes::is_emoji_imprecise(ch) {
        2
    } else {
        1
    }
}

/// 软换行续行缩进（对齐 `WrappingIndent`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WrappingIndent {
    None,
    #[default]
    Same,
    Indent,
    DeepIndent,
}

impl WrappingIndent {
    #[must_use]
    pub fn from_setting(value: Option<&str>) -> Self {
        match value {
            Some("none") => Self::None,
            Some("indent") => Self::Indent,
            Some("deepIndent") => Self::DeepIndent,
            _ => Self::Same,
        }
    }

    /// 续行缩进列数：按前导空白计算，`Indent`/`DeepIndent` 额外增加 Tab 宽度。
    #[must_use]
    pub fn continuation_columns(self, tab_size: usize, line: &str) -> usize {
        let tab_size = tab_size.max(1);
        let base_indent: usize = line
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .fold(0, |col, c| col + char_width(c, col, tab_size));
        match self {
            Self::None => 0,
            Self::Same => base_indent,
            Self::Indent => base_indent + tab_size,
            Self::DeepIndent => base_indent + tab_size * 2,
        }
    }
}

/// 带续行缩进的折行；每段仍为原行的字符列区间。
#[must_use]
pub fn wrap_line_with_indent(
    line: &str,
    width_cols: usize,
    tab_size: usize,
    continuation_cols: usize,
) -> Vec<Range<usize>> {
    wrap_line_impl(line, width_cols, tab_size, continuation_cols)
}

/// 一行按显示宽度折行后的各段（字符列半开区间）。
///
/// 优先在空白、`BREAK_AFTER`、`BREAK_BEFORE` 与表意文字之间断行；找不到断点
/// 时在超宽处硬断。空行返回 `0..0`，保证每个模型行至少一段。
#[must_use]
pub fn wrap_line(line: &str, width_cols: usize, tab_size: usize) -> Vec<Range<usize>> {
    wrap_line_impl(line, width_cols, tab_size, 0)
}

fn wrap_line_impl(
    line: &str,
    width_cols: usize,
    tab_size: usize,
    continuation_cols: usize,
) -> Vec<Range<usize>> {
    let width_cols = width_cols.max(1);
    let tab_size = tab_size.max(1);
    // 常见代码行：可打印 ASCII 且无需折行时，字符列等于字节列，直接零分配返回。
    if line.len() <= width_cols && line.bytes().all(|byte| (0x20..=0x7e).contains(&byte)) {
        return vec![0..line.len()];
    }
    let chars: Vec<char> = line.chars().collect();
    if chars.is_empty() {
        return std::iter::once(0..0).collect();
    }
    let mut segments = Vec::new();
    let mut start = 0usize;
    let mut column = 0usize;
    let mut width = 0usize;
    // 最近一个可以断行的字符列（断在该字符之后）。
    let mut last_break: Option<usize> = None;
    let mut index = 0usize;
    while index < chars.len() {
        let ch = chars[index];
        let ch_width = char_width(ch, column, tab_size);
        let next_index = index + 1;
        let next_ch = chars.get(next_index).copied();
        let limit = if segments.is_empty() {
            width_cols
        } else {
            width_cols.saturating_sub(continuation_cols).max(1)
        };
        if width > 0 && width + ch_width > limit {
            let break_at = last_break
                .filter(|&candidate| candidate > start && candidate <= index)
                .unwrap_or_else(|| index.max(start + 1));
            segments.push(start..break_at);
            start = break_at;
            column = 0;
            width = 0;
            last_break = None;
            // 回退到断点重新计算列宽。
            index = break_at;
            continue;
        }
        if index > start && BREAK_BEFORE.contains(ch) {
            last_break = Some(index);
        }
        column += ch_width;
        width += ch_width;
        index += 1;
        if break_after(ch, next_ch) {
            last_break = Some(index);
        }
    }
    if start < chars.len() || segments.is_empty() {
        segments.push(start..chars.len());
    }
    segments
}

/// 在 `ch` 之后是否允许断行（rscode `can_break` 的简化版）。
fn break_after(ch: char, next: Option<char>) -> bool {
    if BREAK_AFTER.contains(ch) {
        return true;
    }
    if next.is_some_and(|next| BREAK_BEFORE.contains(next)) {
        return true;
    }
    is_full_width_character(ch as u32)
        && next.is_some_and(|next| is_full_width_character(next as u32))
}

/// 字符列转可见列。
#[must_use]
pub fn visible_column(line: &str, column: usize, tab_size: usize) -> usize {
    let mut visible = 0usize;
    for ch in line.chars().take(column) {
        visible += char_width(ch, visible, tab_size);
    }
    visible
}

/// 可见列转字符列；落在宽字符中间时取更近的一侧（平局取右侧）。
#[must_use]
pub fn column_at_visible(line: &str, target: usize, tab_size: usize) -> usize {
    let tab_size = tab_size.max(1);
    let mut visible = 0usize;
    let mut count = 0usize;
    for ch in line.chars() {
        let width = char_width(ch, visible, tab_size);
        if width > 0 && target < visible + width {
            return if target.saturating_sub(visible) * 2 >= width {
                count + 1
            } else {
                count
            };
        }
        visible += width;
        count += 1;
    }
    count
}

/// 把 Tab 展开为空格，使等宽渲染的列号与可见列一致。
#[must_use]
pub fn expand_tabs(line: &str, tab_size: usize) -> String {
    let tab_size = tab_size.max(1);
    if !line.contains('\t') {
        return line.to_string();
    }
    let mut out = String::with_capacity(line.len() + 8);
    let mut column = 0usize;
    for ch in line.chars() {
        if ch == '\t' {
            let spaces = tab_size - column % tab_size;
            out.extend(std::iter::repeat_n(' ', spaces));
            column += spaces;
        } else {
            out.push(ch);
            column += char_width(ch, column, tab_size);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_wraps_at_width() {
        assert_eq!(wrap_line("abcdef", 4, 4), vec![0..4, 4..6]);
        assert_eq!(wrap_line("", 4, 4), vec![0..0]);
    }

    #[test]
    fn wide_and_combining_characters_count_by_display_width() {
        // 4 个汉字 = 8 列，宽度 5 时在表意文字边界断开。
        assert_eq!(wrap_line("汉字字符", 5, 4), vec![0..2, 2..4]);
        // 组合音标不占列，2 个列宽放下两个 e + 组合符。
        assert_eq!(
            wrap_line("e\u{301}e\u{301}e\u{301}", 2, 4),
            vec![0..4, 4..6]
        );
    }

    #[test]
    fn tab_expands_to_next_tab_stop() {
        assert_eq!(expand_tabs("a\tb", 4), "a   b");
        assert_eq!(visible_column("a\tb", 2, 4), 4);
        assert_eq!(column_at_visible("a\tb", 3, 4), 2);
        // 全角字符占两列，后续 Tab 对齐到下一个制表位。
        assert_eq!(expand_tabs("汉\tb", 4), "汉  b");
        assert_eq!(visible_column("汉a", 2, 4), 3);
        assert_eq!(column_at_visible("汉a", 2, 4), 1);
    }

    #[test]
    fn prefers_breaking_after_whitespace() {
        // 宽度 6：在空格后断行，不把 word 拆开。
        assert_eq!(wrap_line("abc def", 6, 4), vec![0..4, 4..7]);
        // 括号前允许断行。
        assert_eq!(wrap_line("foo(bar)", 4, 4), vec![0..3, 3..7, 7..8]);
    }

    #[test]
    fn emoji_is_two_columns_and_continuation_indent_narrows_wrapped_rows() {
        assert_eq!(char_width('😀', 0, 4), 2);
        assert_eq!(
            wrap_line_with_indent("abcdefgh", 4, 4, 2),
            vec![0..4, 4..6, 6..8]
        );
        assert_eq!(WrappingIndent::Indent.continuation_columns(4, "  x"), 6);
    }
}
