//! 文本处理工具（GPUI 视图，legacy toolId `json_minifier`）。
//!
//! 与 Tauri 版 `TextProcessor.tsx` 同语义：上方配置区选择转换 / 查找替换 /
//! 提取，下方左右分栏为输入与只读输出；点击按钮才把结果写入输出框，
//! 输入保持不变，输出可回填为下一次输入。输出框底部展示与 Tauri
//! `computeStats` 一致的统计口径。
//!
//! 全部转换逻辑是本文件上半部分的纯函数（不依赖 GPUI），可直接单测。
//! 查找替换与提取复用 `qraft-core` 已公开的 `build_matcher` 获得 Rust
//! `regex` 语义——`qraft-gpui` 本身没有 `regex` 依赖，也不新增依赖。

// gpui 事件处理器统一使用 `&mut Context` 签名（与仓库现有工具一致），
// 即便个别分支只读；视图分支用 `if let/else` 表达错误/正常两态更直观。
#![allow(clippy::needless_pass_by_ref_mut, clippy::option_if_let_else)]


use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use gpui::component::input::{Input, InputState, Editor, EditorState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectState};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    App, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window,
    div, px,
};
use rand::seq::SliceRandom as _;

use qraft_core::tools::folder_analyzer::search::{SearchOptions, build_matcher};

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 单次处理允许的最大输入字节数，超过即拒绝换算，避免 UI 卡死。
const MAX_INPUT_BYTES: usize = 5 * 1024 * 1024;

// ============================================================
// 文本转换（纯函数；与 Tauri 版导出函数一一对应）
// ============================================================

/// 全部转换项；顺序即 Select 中的展示顺序。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Transform {
    Escape,
    Unescape,
    StripWhitespace,
    UrlEncode,
    UrlEncodeUri,
    UrlDecode,
    UnicodeToChinese,
    ChineseToUnicode,
    ChineseSymbolToAscii,
    FullWidthToAscii,
    Uppercase,
    Lowercase,
    SwapCase,
    CapitalizeWords,
    CapitalizeSentences,
    SnakeCase,
    KebabCase,
    CamelCase,
    PascalCase,
    ConstantCase,
    SortLines,
    SortLinesDesc,
    NaturalSort,
    ReverseLines,
    ShuffleLines,
    UniqueLines,
    RemoveConsecutiveDuplicates,
    RemoveEmptyLines,
    TrimLines,
    RemoveLineBreaks,
    ToCrlf,
    ToLf,
    ReverseText,
}

impl Transform {
    const ALL: [Self; 33] = [
        Self::Escape,
        Self::Unescape,
        Self::StripWhitespace,
        Self::UrlEncode,
        Self::UrlEncodeUri,
        Self::UrlDecode,
        Self::UnicodeToChinese,
        Self::ChineseToUnicode,
        Self::ChineseSymbolToAscii,
        Self::FullWidthToAscii,
        Self::Uppercase,
        Self::Lowercase,
        Self::SwapCase,
        Self::CapitalizeWords,
        Self::CapitalizeSentences,
        Self::SnakeCase,
        Self::KebabCase,
        Self::CamelCase,
        Self::PascalCase,
        Self::ConstantCase,
        Self::SortLines,
        Self::SortLinesDesc,
        Self::NaturalSort,
        Self::ReverseLines,
        Self::ShuffleLines,
        Self::UniqueLines,
        Self::RemoveConsecutiveDuplicates,
        Self::RemoveEmptyLines,
        Self::TrimLines,
        Self::RemoveLineBreaks,
        Self::ToCrlf,
        Self::ToLf,
        Self::ReverseText,
    ];

    const fn label_key(self) -> &'static str {
        match self {
            Self::Escape => "tools.json_minifier.label_escape",
            Self::Unescape => "tools.json_minifier.label_unescape",
            Self::StripWhitespace => "tools.json_minifier.label_strip_whitespace",
            Self::UrlEncode => "tools.json_minifier.label_url_encode",
            Self::UrlEncodeUri => "tools.json_minifier.label_url_encode_uri",
            Self::UrlDecode => "tools.json_minifier.label_url_decode",
            Self::UnicodeToChinese => "tools.json_minifier.label_unicode_to_chinese",
            Self::ChineseToUnicode => "tools.json_minifier.label_chinese_to_unicode",
            Self::ChineseSymbolToAscii => "tools.json_minifier.label_cn_symbol_to_ascii",
            Self::FullWidthToAscii => "tools.json_minifier.label_fullwidth_to_ascii",
            Self::Uppercase => "tools.json_minifier.label_uppercase",
            Self::Lowercase => "tools.json_minifier.label_lowercase",
            Self::SwapCase => "tools.json_minifier.label_swap_case",
            Self::CapitalizeWords => "tools.json_minifier.label_capitalize_words",
            Self::CapitalizeSentences => "tools.json_minifier.label_capitalize_sentences",
            Self::SnakeCase => "tools.json_minifier.label_snake_case",
            Self::KebabCase => "tools.json_minifier.label_kebab_case",
            Self::CamelCase => "tools.json_minifier.label_camel_case",
            Self::PascalCase => "tools.json_minifier.label_pascal_case",
            Self::ConstantCase => "tools.json_minifier.label_constant_case",
            Self::SortLines => "tools.json_minifier.label_sort_lines",
            Self::SortLinesDesc => "tools.json_minifier.label_sort_lines_desc",
            Self::NaturalSort => "tools.json_minifier.label_natural_sort",
            Self::ReverseLines => "tools.json_minifier.label_reverse_lines",
            Self::ShuffleLines => "tools.json_minifier.label_shuffle_lines",
            Self::UniqueLines => "tools.json_minifier.label_unique_lines",
            Self::RemoveConsecutiveDuplicates => "tools.json_minifier.label_remove_consecutive_dup",
            Self::RemoveEmptyLines => "tools.json_minifier.label_remove_empty_lines",
            Self::TrimLines => "tools.json_minifier.label_trim_lines",
            Self::RemoveLineBreaks => "tools.json_minifier.label_remove_line_breaks",
            Self::ToCrlf => "tools.json_minifier.label_to_crlf",
            Self::ToLf => "tools.json_minifier.label_to_lf",
            Self::ReverseText => "tools.json_minifier.label_reverse",
        }
    }

    fn apply(self, input: &str) -> Result<String, String> {
        match self {
            Self::Escape => Ok(escape_text(input)),
            Self::Unescape => Ok(unescape_text(input)),
            Self::StripWhitespace => Ok(strip_whitespace(input)),
            Self::UrlEncode => Ok(url_encode_component(input)),
            Self::UrlEncodeUri => Ok(url_encode_uri(input)),
            Self::UrlDecode => url_decode(input),
            Self::UnicodeToChinese => Ok(unicode_to_chinese(input)),
            Self::ChineseToUnicode => Ok(chinese_to_unicode(input)),
            Self::ChineseSymbolToAscii => Ok(chinese_symbol_to_ascii(input)),
            Self::FullWidthToAscii => Ok(fullwidth_to_ascii(input)),
            Self::Uppercase => Ok(input.to_uppercase()),
            Self::Lowercase => Ok(input.to_lowercase()),
            Self::SwapCase => Ok(swap_case(input)),
            Self::CapitalizeWords => Ok(capitalize_words(input)),
            Self::CapitalizeSentences => Ok(capitalize_sentences(input)),
            Self::SnakeCase => Ok(convert_naming(input, NamingStyle::Snake)),
            Self::KebabCase => Ok(convert_naming(input, NamingStyle::Kebab)),
            Self::CamelCase => Ok(convert_naming(input, NamingStyle::Camel)),
            Self::PascalCase => Ok(convert_naming(input, NamingStyle::Pascal)),
            Self::ConstantCase => Ok(convert_naming(input, NamingStyle::Constant)),
            Self::SortLines => Ok(sort_lines(input)),
            Self::SortLinesDesc => Ok(sort_lines_desc(input)),
            Self::NaturalSort => Ok(natural_sort_lines(input)),
            Self::ReverseLines => Ok(reverse_lines(input)),
            Self::ShuffleLines => Ok(shuffle_lines(input)),
            Self::UniqueLines => Ok(unique_lines(input)),
            Self::RemoveConsecutiveDuplicates => Ok(remove_consecutive_duplicate_lines(input)),
            Self::RemoveEmptyLines => Ok(remove_empty_lines(input)),
            Self::TrimLines => Ok(trim_lines(input)),
            Self::RemoveLineBreaks => Ok(remove_line_breaks(input)),
            Self::ToCrlf => Ok(to_crlf(input)),
            Self::ToLf => Ok(to_lf(input)),
            Self::ReverseText => Ok(reverse_text(input)),
        }
    }
}

/// 转义控制字符（反斜杠、引号、换行、回车、制表符等）为可见序列。
fn escape_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\'' => out.push_str("\\'"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{000C}' => out.push_str("\\f"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000B}' => out.push_str("\\v"),
            '\0' => out.push_str("\\0"),
            _ => out.push(ch),
        }
    }
    out
}

/// 单字符转义序列 → 真实字符（另支持 JSON 常见的 `\/`）。
const fn simple_unescape(ch: char) -> Option<char> {
    match ch {
        'n' => Some('\n'),
        'r' => Some('\r'),
        't' => Some('\t'),
        'f' => Some('\u{000C}'),
        'b' => Some('\u{0008}'),
        'v' => Some('\u{000B}'),
        '0' => Some('\0'),
        '"' => Some('"'),
        '\'' => Some('\''),
        '\\' => Some('\\'),
        '/' => Some('/'),
        _ => None,
    }
}

/// 从 `chars[start..start+width]` 读取十六进制串；位数不足或含非十六进制字符时返回 `None`。
fn hex_slice(chars: &[char], start: usize, width: usize) -> Option<String> {
    let slice = chars.get(start..start.checked_add(width)?)?;
    if !slice.iter().all(char::is_ascii_hexdigit) {
        return None;
    }
    Some(slice.iter().collect())
}

/// 读取 `\uXXXX` 低代理项（`start` 指向反斜杠）。
fn low_surrogate_at(chars: &[char], start: usize) -> Option<u32> {
    if chars.get(start) != Some(&'\\') || chars.get(start.checked_add(1)?) != Some(&'u') {
        return None;
    }
    let hex = hex_slice(chars, start.checked_add(2)?, 4)?;
    let code = u32::from_str_radix(&hex, 16).ok()?;
    (0xDC00..=0xDFFF).contains(&code).then_some(code)
}

/// 去除转义：`escape_text` 的逆操作，另支持 `\xNN`、`\uXXXX` 与代理对。
fn unescape_text(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut index = 0;

    while index < chars.len() {
        let ch = chars[index];
        if ch != '\\' {
            out.push(ch);
            index += 1;
            continue;
        }

        let Some(&next) = chars.get(index + 1) else {
            out.push('\\');
            break;
        };

        if next == 'u' || next == 'x' {
            let width = if next == 'u' { 4 } else { 2 };
            if let Some(hex) = hex_slice(&chars, index + 2, width)
                && let Ok(code) = u32::from_str_radix(&hex, 16) {
                    if width == 4 && (0xD800..=0xDBFF).contains(&code) {
                        if let Some(low) = low_surrogate_at(&chars, index + 2 + width) {
                            let combined = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                            out.extend(char::from_u32(combined));
                            index += 2 + width + 2 + 4;
                            continue;
                        }
                        out.push('\u{FFFD}');
                        index += 2 + width;
                        continue;
                    }
                    if let Some(decoded) = char::from_u32(code) {
                        out.push(decoded);
                        index += 2 + width;
                        continue;
                    }
                }
            out.push('\\');
            out.push(next);
            index += 2;
            continue;
        }

        if let Some(mapped) = simple_unescape(next) {
            out.push(mapped);
        } else {
            out.push('\\');
            out.push(next);
        }
        index += 2;
    }

    out
}

/// 移除全部空白（空格、Tab、换行、回车等）。
fn strip_whitespace(input: &str) -> String {
    input.chars().filter(|ch| !ch.is_whitespace()).collect()
}

/// `encodeURIComponent` 的不保留字符集。
const fn is_component_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
        || matches!(
            byte,
            b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')'
        )
}

/// `encodeURI` 额外保留的 URI 结构字符。
const fn is_uri_reserved(byte: u8) -> bool {
    matches!(
        byte,
        b';' | b',' | b'/' | b'?' | b':' | b'@' | b'&' | b'=' | b'+' | b'$' | b'#'
    )
}

fn push_percent_encoded(out: &mut String, byte: u8) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    out.push('%');
    out.push(char::from(HEX[usize::from(byte >> 4)]));
    out.push(char::from(HEX[usize::from(byte & 0x0F)]));
}

/// URL 组件编码（`encodeURIComponent` 语义，覆盖 `: / ? #` 等保留字符）。
fn url_encode_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        if is_component_unreserved(byte) {
            out.push(char::from(byte));
        } else {
            push_percent_encoded(&mut out, byte);
        }
    }
    out
}

/// 整 URL 编码（`encodeURI` 语义），保留 `: / ? # & = @` 等结构字符。
fn url_encode_uri(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        if is_component_unreserved(byte) || is_uri_reserved(byte) {
            out.push(char::from(byte));
        } else {
            push_percent_encoded(&mut out, byte);
        }
    }
    out
}

const fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// percent 解码为 UTF-8；畸形 `%` 序列或非法字节序列返回错误（对应 `URIError`）。
fn percent_decode(input: &str) -> Result<String, String> {
    let bytes = input.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        if bytes[index] != b'%' {
            decoded.push(bytes[index]);
            index += 1;
            continue;
        }
        let Some(high) = bytes.get(index + 1).copied().and_then(hex_value) else {
            return Err("URI malformed".to_string());
        };
        let Some(low) = bytes.get(index + 2).copied().and_then(hex_value) else {
            return Err("URI malformed".to_string());
        };
        decoded.push((high << 4) | low);
        index += 3;
    }

    String::from_utf8(decoded).map_err(|_| "URI malformed".to_string())
}

/// URL 解码：`?` 之后（无 `?` 时全文）的 `+` 先还原为空格，再 percent 解码。
fn url_decode(input: &str) -> Result<String, String> {
    let (head, tail) = input.find('?').map_or(("", input), |position| {
        (&input[..=position], &input[position + 1..])
    });
    let mut source = String::with_capacity(input.len());
    source.push_str(head);
    source.push_str(&tail.replace('+', " "));
    percent_decode(&source)
}

/// `\uXXXX` 转义序列 → 实际字符（支持代理对）。
fn unicode_to_chinese(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut index = 0;

    while index < chars.len() {
        if chars[index] != '\\' || chars.get(index + 1) != Some(&'u') {
            out.push(chars[index]);
            index += 1;
            continue;
        }
        let Some(hex) = hex_slice(&chars, index + 2, 4) else {
            out.push(chars[index]);
            index += 1;
            continue;
        };
        let Ok(code) = u32::from_str_radix(&hex, 16) else {
            out.push(chars[index]);
            index += 1;
            continue;
        };

        if (0xD800..=0xDBFF).contains(&code) {
            if let Some(low) = low_surrogate_at(&chars, index + 6) {
                let combined = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                out.extend(char::from_u32(combined));
                index += 12;
                continue;
            }
            out.push('\u{FFFD}');
            index += 6;
            continue;
        }

        if let Some(decoded) = char::from_u32(code) {
            out.push(decoded);
        } else {
            out.push('\u{FFFD}');
        }
        index += 6;
    }

    out
}

fn push_unicode_escape(out: &mut String, code: u32) {
    use std::fmt::Write as _;

    // String 的 write 不会失败。
    let _ = write!(out, "\\u{code:04x}");
}

/// 非 ASCII 字符（中文 / 全角等）→ `\uXXXX`；BMP 外字符拆成代理对。
fn chinese_to_unicode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 6);
    for ch in input.chars() {
        let code = u32::from(ch);
        if code <= 127 {
            out.push(ch);
            continue;
        }
        if code <= 0xFFFF {
            push_unicode_escape(&mut out, code);
            continue;
        }
        let adjusted = code - 0x10000;
        push_unicode_escape(&mut out, 0xD800 + (adjusted >> 10));
        push_unicode_escape(&mut out, 0xDC00 + (adjusted & 0x3FF));
    }
    out
}

/// 全角中文标点 → 半角英文符号；未列出的字符保持原样。
fn chinese_symbol_to_ascii(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '，' | '、' => out.push(','),
            '。' | '·' => out.push('.'),
            '；' => out.push(';'),
            '：' => out.push(':'),
            '！' => out.push('!'),
            '？' => out.push('?'),
            '（' => out.push('('),
            '）' => out.push(')'),
            '【' | '「' | '『' => out.push('['),
            '】' | '」' | '』' => out.push(']'),
            '《' | '〈' => out.push('<'),
            '》' | '〉' => out.push('>'),
            '“' | '”' => out.push('"'),
            '‘' | '’' => out.push('\''),
            '…' => out.push_str("..."),
            '—' => out.push('-'),
            '～' => out.push('~'),
            '\u{3000}' => out.push(' '),
            _ => out.push(ch),
        }
    }
    out
}

/// 全角 ASCII（U+FF01..U+FF5E）与全角空格转半角，其余字符保留。
fn fullwidth_to_ascii(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch == '\u{3000}' {
            out.push(' ');
            continue;
        }
        let code = u32::from(ch);
        if (0xFF01..=0xFF5E).contains(&code) {
            out.extend(char::from_u32(code - 0xFEE0));
        } else {
            out.push(ch);
        }
    }
    out
}

/// 大小写互换（仅字母；与 Sublime / N++ 的 Swap Case 对齐）。
fn swap_case(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if !ch.is_alphabetic() {
            out.push(ch);
            continue;
        }
        let lower: String = ch.to_lowercase().collect();
        if lower == ch.to_string() {
            out.extend(ch.to_uppercase());
        } else {
            out.push_str(&lower);
        }
    }
    out
}

/// JS `\w` 口径的单词字符（ASCII 字母 / 数字 / 下划线）。
const fn is_js_word_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

/// `capitalizeWords`：把每个词（小写 ASCII / Latin-1 片段）首字母大写。
fn capitalize_words(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut index = 0;

    while index < chars.len() {
        let ch = chars[index];
        let is_word_lower = ch.is_ascii_lowercase() || ('\u{00DF}'..='\u{00FF}').contains(&ch);
        if !is_word_lower {
            out.push(ch);
            index += 1;
            continue;
        }

        let start = index;
        while index < chars.len() {
            let candidate = chars[index];
            if candidate.is_ascii_lowercase() || ('\u{00DF}'..='\u{00FF}').contains(&candidate) {
                index += 1;
            } else {
                break;
            }
        }

        let leading_boundary = start == 0 || !is_js_word_char(chars[start - 1]);
        let trailing_boundary = index == chars.len() || !is_js_word_char(chars[index]);
        if leading_boundary && trailing_boundary {
            out.extend(chars[start].to_uppercase());
            out.extend(chars[start + 1..index].iter());
        } else {
            out.extend(chars[start..index].iter());
        }
    }

    out
}

/// `capitalizeSentences`：段首 / 句首（`.!?。！？` 后）的小写字母转大写。
fn capitalize_sentences(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut sentence_start = true;

    for ch in input.chars() {
        let is_lower_latin = ch.is_ascii_lowercase() || ('\u{00DF}'..='\u{00FF}').contains(&ch);
        if sentence_start && is_lower_latin {
            out.extend(ch.to_uppercase());
        } else {
            out.push(ch);
        }

        if matches!(ch, '.' | '!' | '?' | '。' | '！' | '？') {
            sentence_start = true;
        } else if !ch.is_whitespace() {
            sentence_start = false;
        }
    }

    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NamingStyle {
    Camel,
    Pascal,
    Snake,
    Kebab,
    Constant,
}

/// 按显式分隔符与驼峰边界拆词（等价 Tauri `splitWords`）。
fn split_words(input: &str) -> Vec<String> {
    let mut words = Vec::new();

    for segment in input.split(|ch: char| ch.is_whitespace() || ch == '_' || ch == '-') {
        if segment.is_empty() {
            continue;
        }

        // 小写/数字与后继大写之间插入空格。
        let mut spaced = String::with_capacity(segment.len() + 4);
        let mut previous: Option<char> = None;
        for ch in segment.chars() {
            if ch.is_ascii_uppercase()
                && previous.is_some_and(|prev| prev.is_ascii_lowercase() || prev.is_ascii_digit()) {
                    spaced.push(' ');
                }
            spaced.push(ch);
            previous = Some(ch);
        }

        // 连续大写后接「大写+小写/数字」时，在最后一个大写前插入空格。
        let chars: Vec<char> = spaced.chars().collect();
        let mut with_boundaries = String::with_capacity(spaced.len() + 4);
        for (index, ch) in chars.iter().enumerate() {
            if index > 0
                && ch.is_ascii_uppercase()
                && chars[index - 1].is_ascii_uppercase()
                && chars
                    .get(index + 1)
                    .is_some_and(|next| next.is_ascii_lowercase() || next.is_ascii_digit())
            {
                with_boundaries.push(' ');
            }
            with_boundaries.push(*ch);
        }

        words.extend(
            with_boundaries
                .split(' ')
                .filter(|word| !word.is_empty())
                .map(str::to_string),
        );
    }

    words
}

/// 首字母大写、其余小写。
fn capitalize_word(word: &str) -> String {
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out: String = first.to_uppercase().collect();
    out.push_str(&chars.as_str().to_lowercase());
    out
}

fn convert_naming(input: &str, style: NamingStyle) -> String {
    let words = split_words(input);
    if words.is_empty() {
        return input.to_string();
    }

    match style {
        NamingStyle::Camel => words
            .iter()
            .enumerate()
            .map(|(index, word)| {
                if index == 0 {
                    word.to_lowercase()
                } else {
                    capitalize_word(word)
                }
            })
            .collect(),
        NamingStyle::Pascal => words.iter().map(|word| capitalize_word(word)).collect(),
        NamingStyle::Snake => words
            .iter()
            .map(|word| word.to_lowercase())
            .collect::<Vec<_>>()
            .join("_"),
        NamingStyle::Kebab => words
            .iter()
            .map(|word| word.to_lowercase())
            .collect::<Vec<_>>()
            .join("-"),
        NamingStyle::Constant => words
            .iter()
            .map(|word| word.to_uppercase())
            .collect::<Vec<_>>()
            .join("_"),
    }
}

/// 按 LF 拆行并保留「是否以换行结尾」形状（CRLF 先归一）。
fn split_lines_keep_shape(text: &str) -> (Vec<String>, bool) {
    if text.is_empty() {
        return (Vec::new(), false);
    }
    let normalized = text.replace("\r\n", "\n");
    let mut lines: Vec<String> = normalized.split('\n').map(str::to_string).collect();
    let ends_with_newline = lines.last().is_some_and(std::string::String::is_empty);
    if ends_with_newline {
        lines.pop();
    }
    (lines, ends_with_newline)
}

fn join_lines(lines: &[String], ends_with_newline: bool) -> String {
    let joined = lines.join("\n");
    if ends_with_newline {
        joined + "\n"
    } else {
        joined
    }
}

/// 直接按 `\n` 拆行（不归一 CRLF，与 Tauri 的 `sortLines` 族同口径）。
fn split_plain_lines(input: &str) -> (Vec<String>, bool) {
    let mut lines: Vec<String> = input.split('\n').map(str::to_string).collect();
    let ends_with_newline = lines.last().is_some_and(std::string::String::is_empty);
    if ends_with_newline {
        lines.pop();
    }
    (lines, ends_with_newline)
}

fn trim_lines(input: &str) -> String {
    let (lines, ends_with_newline) = split_lines_keep_shape(input);
    let trimmed: Vec<String> = lines.iter().map(|line| line.trim().to_string()).collect();
    join_lines(&trimmed, ends_with_newline)
}

fn remove_empty_lines(input: &str) -> String {
    let (lines, ends_with_newline) = split_lines_keep_shape(input);
    let kept: Vec<String> = lines
        .into_iter()
        .filter(|line| !line.trim().is_empty())
        .collect();
    join_lines(&kept, ends_with_newline)
}

/// 换行（含 CRLF）替换为单个空格，连续换行合并，最后 trim。
fn remove_line_breaks(input: &str) -> String {
    let normalized = input.replace("\r\n", "\n");
    let mut out = String::with_capacity(normalized.len());
    let mut pending_space = false;
    for ch in normalized.chars() {
        if ch == '\n' {
            if !pending_space {
                out.push(' ');
                pending_space = true;
            }
        } else {
            out.push(ch);
            pending_space = false;
        }
    }
    out.trim().to_string()
}

fn to_crlf(input: &str) -> String {
    input.replace("\r\n", "\n").replace('\n', "\r\n")
}

fn to_lf(input: &str) -> String {
    input.replace("\r\n", "\n")
}

fn reverse_lines(input: &str) -> String {
    let (mut lines, ends_with_newline) = split_lines_keep_shape(input);
    lines.reverse();
    join_lines(&lines, ends_with_newline)
}

fn sort_lines(input: &str) -> String {
    let (mut lines, ends_with_newline) = split_plain_lines(input);
    lines.sort();
    join_lines(&lines, ends_with_newline)
}

fn sort_lines_desc(input: &str) -> String {
    let (mut lines, ends_with_newline) = split_lines_keep_shape(input);
    lines.sort_by(|left, right| right.cmp(left));
    join_lines(&lines, ends_with_newline)
}

/// 自然排序：数字块按数值比较（file2 < file10），其余按字典序。
fn natural_sort_lines(input: &str) -> String {
    let (mut lines, ends_with_newline) = split_lines_keep_shape(input);
    lines.sort_by(|left, right| natural_cmp(left, right));
    join_lines(&lines, ends_with_newline)
}

fn natural_cmp(left: &str, right: &str) -> Ordering {
    let left_chunks = natural_chunks(left);
    let right_chunks = natural_chunks(right);

    for (left_chunk, right_chunk) in left_chunks.iter().zip(right_chunks.iter()) {
        let ordering = compare_chunk(left_chunk, right_chunk);
        if ordering != Ordering::Equal {
            return ordering;
        }
    }

    left_chunks.len().cmp(&right_chunks.len())
}

/// 按「数字块 / 非数字块」切分；数字只认 ASCII 数字（与 JS `\d` 一致）。
fn natural_chunks(text: &str) -> Vec<&str> {
    let mut chunks = Vec::new();
    let mut start = 0;
    let mut in_digits = false;

    for (offset, ch) in text.char_indices() {
        let is_digit = ch.is_ascii_digit();
        if offset > start && is_digit != in_digits {
            chunks.push(&text[start..offset]);
            start = offset;
        }
        in_digits = is_digit;
    }
    if start < text.len() {
        chunks.push(&text[start..]);
    }

    chunks
}

fn compare_chunk(left: &str, right: &str) -> Ordering {
    if left.bytes().all(|byte| byte.is_ascii_digit())
        && right.bytes().all(|byte| byte.is_ascii_digit())
    {
        let left_trimmed = left.trim_start_matches('0');
        let right_trimmed = right.trim_start_matches('0');
        return left_trimmed
            .len()
            .cmp(&right_trimmed.len())
            .then_with(|| left_trimmed.cmp(right_trimmed))
            .then_with(|| left.cmp(right));
    }
    left.cmp(right)
}

fn shuffle_lines(input: &str) -> String {
    let (mut lines, ends_with_newline) = split_lines_keep_shape(input);
    let mut rng = rand::thread_rng();
    lines.shuffle(&mut rng);
    join_lines(&lines, ends_with_newline)
}

fn unique_lines(input: &str) -> String {
    let mut seen = HashSet::new();
    let mut out = Vec::new();

    for line in input.split('\n') {
        let key = line.trim();
        if key.is_empty() || seen.insert(key) {
            out.push(line);
        }
    }

    out.join("\n")
}

fn remove_consecutive_duplicate_lines(input: &str) -> String {
    let (lines, ends_with_newline) = split_plain_lines(input);
    let mut kept: Vec<String> = Vec::with_capacity(lines.len());
    for line in lines {
        if kept
            .last()
            .is_none_or(|previous| previous.as_str() != line.as_str())
        {
            kept.push(line);
        }
    }
    join_lines(&kept, ends_with_newline)
}

fn reverse_text(input: &str) -> String {
    input.chars().rev().collect()
}

// ============================================================
// 查找替换 / 提取（Rust regex；`$1` 捕获组引用与 Tauri 版一致）
// ============================================================

fn matcher_options(pattern: &str, is_regex: bool, case_insensitive: bool) -> SearchOptions {
    SearchOptions {
        pattern: pattern.to_string(),
        is_regex,
        case_insensitive,
        ..SearchOptions::default()
    }
}

/// `$n` 模板里的字符数字 → 十进制值；非数字回退 0（调用方已限定为数字）。
const fn digit_index(ch: char) -> usize {
    match ch {
        '1' => 1,
        '2' => 2,
        '3' => 3,
        '4' => 4,
        '5' => 5,
        '6' => 6,
        '7' => 7,
        '8' => 8,
        '9' => 9,
        _ => 0,
    }
}

/// 查找替换；空 pattern 原样返回，非法正则返回编译错误。
/// 替换串支持 `$$`、`$&` 与 `$1`..`$99` 捕获组引用。
fn apply_find_replace(
    input: &str,
    pattern: &str,
    replacement: &str,
    regex_mode: bool,
    case_sensitive: bool,
) -> Result<String, String> {
    if pattern.is_empty() {
        return Ok(input.to_string());
    }
    let options = matcher_options(pattern, regex_mode, !case_sensitive);
    let matcher = build_matcher(&options).map_err(|error| error.to_string())?;
    let template: Vec<char> = replacement.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut last_end = 0;

    for captures in matcher.captures_iter(input) {
        let Some(whole) = captures.get(0) else {
            continue;
        };
        out.push_str(&input[last_end..whole.start()]);

        let mut index = 0;
        while index < template.len() {
            let ch = template[index];
            if ch != '$' {
                out.push(ch);
                index += 1;
                continue;
            }
            let Some(&next) = template.get(index + 1) else {
                out.push('$');
                index += 1;
                continue;
            };
            match next {
                '$' => {
                    out.push('$');
                    index += 2;
                }
                '&' => {
                    out.push_str(whole.as_str());
                    index += 2;
                }
                '1'..='9' => {
                    let first = digit_index(next);
                    let mut group = first;
                    let mut consumed = 2;
                    if let Some(&second) = template.get(index + 2)
                        && second.is_ascii_digit() {
                            let two = first * 10 + digit_index(second);
                            if two < captures.len() {
                                group = two;
                                consumed = 3;
                            }
                        }
                    if group < captures.len() {
                        if let Some(matched) = captures.get(group) {
                            out.push_str(matched.as_str());
                        }
                        index += consumed;
                    } else {
                        out.push('$');
                        out.push(next);
                        index += 2;
                    }
                }
                _ => {
                    out.push('$');
                    index += 1;
                }
            }
        }

        last_end = whole.end();
    }

    out.push_str(&input[last_end..]);
    Ok(out)
}

/// 词频：按空白分词，保留首次出现顺序；按次数降序、同频按首次出现排序。
fn word_frequency(input: &str) -> Vec<(String, usize)> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for word in input.split_whitespace() {
        if word.is_empty() {
            continue;
        }
        if let Some(count) = counts.get_mut(word) {
            *count += 1;
        } else {
            counts.insert(word.to_string(), 1);
            order.push(word.to_string());
        }
    }
    let positions: HashMap<&str, usize> = order
        .iter()
        .enumerate()
        .map(|(index, word)| (word.as_str(), index))
        .collect();
    let mut rows: Vec<(String, usize)> = order
        .iter()
        .map(|word| {
            let count = counts.get(word).copied().unwrap_or(0);
            (word.clone(), count)
        })
        .collect();
    rows.sort_by(|left, right| {
        right
            .1
            .cmp(&left.1)
            .then_with(|| {
                positions
                    .get(left.0.as_str())
                    .copied()
                    .unwrap_or(0)
                    .cmp(&positions.get(right.0.as_str()).copied().unwrap_or(0))
            })
    });
    rows
}

/// 删除包含关键字的行（大小写不敏感），保留结尾换行形态。
fn remove_lines_containing(input: &str, keyword: &str) -> String {
    if keyword.is_empty() {
        return input.to_string();
    }
    let keyword = keyword.to_lowercase();
    let (lines, ends_with_newline) = split_lines_keep_shape(input);
    let kept: Vec<String> = lines
        .into_iter()
        .filter(|line| !line.to_lowercase().contains(&keyword))
        .collect();
    join_lines(&kept, ends_with_newline)
}

/// 给每行加前缀，保留结尾换行形态。
fn add_prefix(input: &str, prefix: &str) -> String {
    if prefix.is_empty() {
        return input.to_string();
    }
    let (lines, ends_with_newline) = split_lines_keep_shape(input);
    let out: Vec<String> = lines
        .into_iter()
        .map(|line| format!("{prefix}{line}"))
        .collect();
    join_lines(&out, ends_with_newline)
}

/// 每行加 `1. ` 形式行号，保留结尾换行形态。
fn number_lines(input: &str) -> String {
    let (lines, ends_with_newline) = split_lines_keep_shape(input);
    let out: Vec<String> = lines
        .into_iter()
        .enumerate()
        .map(|(index, line)| format!("{}. {line}", index + 1))
        .collect();
    join_lines(&out, ends_with_newline)
}

/// 提取预设；`source` 与 Tauri `EXTRACT_PRESETS` 相同（Rust regex 语法兼容）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExtractPreset {
    Url,
    Email,
    Ip,
    Date,
    Quoted,
}

impl ExtractPreset {
    const ALL: [Self; 5] = [Self::Url, Self::Email, Self::Ip, Self::Date, Self::Quoted];

    const fn label_key(self) -> &'static str {
        match self {
            Self::Url => "tools.json_minifier.extract_url",
            Self::Email => "tools.json_minifier.extract_email",
            Self::Ip => "tools.json_minifier.extract_ip",
            Self::Date => "tools.json_minifier.extract_date",
            Self::Quoted => "tools.json_minifier.extract_quoted",
        }
    }

    const fn source(self) -> &'static str {
        match self {
            Self::Url => r"https?://[A-Za-z0-9._~:/?#@!$&()*+,;=%-]+[A-Za-z0-9_~:/?#@!$&*+,;=%-]",
            Self::Email => r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}",
            Self::Ip => r"\b(?:\d{1,3}\.){3}\d{1,3}\b",
            Self::Date => r"\b\d{4}[-/]\d{2}[-/]\d{2}\b",
            Self::Quoted => r#""([^"\n]*)""#,
        }
    }
}

/// 按预设提取，每项一行并按首次出现顺序去重；quoted 取引号内内容。
fn extract_pattern(input: &str, preset: ExtractPreset) -> Result<String, String> {
    if input.is_empty() {
        return Ok(String::new());
    }
    let options = matcher_options(preset.source(), true, false);
    let matcher = build_matcher(&options).map_err(|error| error.to_string())?;
    let mut seen = HashSet::new();
    let mut values = Vec::new();

    for captures in matcher.captures_iter(input) {
        let capture_option = if preset == ExtractPreset::Quoted {
            captures.get(1)
        } else {
            captures.get(0)
        };
        let Some(capture) = capture_option else {
            continue;
        };
        let value = capture.as_str();
        if !value.is_empty() && seen.insert(value) {
            values.push(value);
        }
    }

    Ok(values.join("\n"))
}

// ============================================================
// 统计（与 Tauri `computeStats` 同口径）
// ============================================================

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct TextStats {
    chars: usize,
    chars_no_spaces: usize,
    words: usize,
    lines: usize,
    bytes: usize,
    sentences: usize,
    paragraphs: usize,
}

fn count_sentences(input: &str) -> usize {
    let mut count = 0;
    let mut has_content = false;

    for ch in input.chars() {
        if matches!(ch, '.' | '!' | '?' | '。' | '！' | '？') {
            if has_content {
                count += 1;
                has_content = false;
            }
        } else {
            has_content = true;
        }
    }

    count
}

fn compute_stats(input: &str) -> TextStats {
    if input.is_empty() {
        return TextStats::default();
    }

    TextStats {
        chars: input.chars().count(),
        chars_no_spaces: input.chars().filter(|ch| !ch.is_whitespace()).count(),
        words: input.split_whitespace().count(),
        lines: input.split('\n').count(),
        bytes: input.len(),
        sentences: count_sentences(input),
        paragraphs: input
            .split("\n\n")
            .filter(|paragraph| !paragraph.trim().is_empty())
            .count(),
    }
}

fn stats_line(lang: Lang, stats: &TextStats) -> String {
    let chars = stats.chars.to_string();
    let chars_no_spaces = stats.chars_no_spaces.to_string();
    let words = stats.words.to_string();
    let lines = stats.lines.to_string();
    let bytes = stats.bytes.to_string();
    let sentences = stats.sentences.to_string();
    let paragraphs = stats.paragraphs.to_string();

    i18n::t_with(
        lang,
        "tools.json_minifier.stats_tooltip",
        &[
            ("chars", chars.as_str()),
            ("charsNoSpaces", chars_no_spaces.as_str()),
            ("words", words.as_str()),
            ("lines", lines.as_str()),
            ("bytes", bytes.as_str()),
            ("sentences", sentences.as_str()),
            ("paragraphs", paragraphs.as_str()),
        ],
    )
}

// ============================================================
// 视图
// ============================================================

pub struct TextProcessorView {
    transform: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    extract: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    find: gpui::Entity<InputState>,
    replace: gpui::Entity<InputState>,
    keyword: gpui::Entity<InputState>,
    prefix: gpui::Entity<InputState>,
    input: gpui::Entity<EditorState>,
    output: gpui::Entity<EditorState>,
    regex_mode: bool,
    case_sensitive: bool,
    error: Option<String>,
    status: Option<String>,
}

fn input_too_large_message(lang: Lang, label: &str, size: usize) -> String {
    let size_text = size.to_string();
    let max_text = MAX_INPUT_BYTES.to_string();
    let unit = i18n::t(lang, "tools.json_minifier.stat_bytes");
    let message = format!("{size_text} / {max_text} {unit}");
    i18n::t_with(
        lang,
        "tools.json_minifier.toast_failed",
        &[("label", label), ("message", &message)],
    )
}

impl TextProcessorView {
    /// 跨工具 handoff：写入待处理文本。
    pub fn set_handoff_text(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.input
            .update(cx, |state, cx| state.set_value(text, window, cx));
        self.output
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.error = None;
        self.status = None;
        cx.notify();
    }

    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let transform_labels: Vec<&'static str> = Transform::ALL
            .iter()
            .map(|transform| i18n::t(lang, transform.label_key()))
            .collect();
        let transform = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(transform_labels),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });

        let extract_labels: Vec<&'static str> = ExtractPreset::ALL
            .iter()
            .map(|preset| i18n::t(lang, preset.label_key()))
            .collect();
        let extract = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(extract_labels),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });

        let find = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.json_minifier.find_placeholder"))
        });
        let replace = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.json_minifier.replace_placeholder"))
        });
        let keyword = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.json_minifier.keyword_placeholder"))
        });
        let prefix = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.json_minifier.prefix_placeholder"))
        });
        let input = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true).language("json")
                .placeholder(i18n::t(lang, "tools.json_minifier.input_title"))
        });
        let output = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true).language("json")
                .placeholder(i18n::t(lang, "tools.json_minifier.output_title"))
        });

        Self {
            transform,
            extract,
            find,
            replace,
            keyword,
            prefix,
            input,
            output,
            regex_mode: true,
            case_sensitive: false,
            error: None,
            status: None,
        }
    }

    fn selected_transform(&self, cx: &App) -> Transform {
        let row = self
            .transform
            .read(cx)
            .selected_index(cx)
            .map_or(0, |index| index.row);
        Transform::ALL
            .get(row)
            .copied()
            .unwrap_or(Transform::Escape)
    }

    fn selected_extract(&self, cx: &App) -> ExtractPreset {
        let row = self
            .extract
            .read(cx)
            .selected_index(cx)
            .map_or(0, |index| index.row);
        ExtractPreset::ALL
            .get(row)
            .copied()
            .unwrap_or(ExtractPreset::Url)
    }

    fn input_text(&self, cx: &App) -> String {
        self.input.read(cx).value().to_string()
    }

    fn output_text(&self, cx: &App) -> String {
        self.output.read(cx).value().to_string()
    }

    fn set_output(&mut self, value: String, window: &mut Window, cx: &mut Context<ToolView>) {
        self.output
            .update(cx, |state, cx| state.set_value(value, window, cx));
    }

    pub fn run_transform(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        self.error = None;
        self.status = None;
        let text = self.input_text(cx);
        if text.is_empty() {
            cx.notify();
            return;
        }

        let transform = self.selected_transform(cx);
        let label = i18n::t(lang, transform.label_key());
        if text.len() > MAX_INPUT_BYTES {
            self.error = Some(input_too_large_message(lang, label, text.len()));
            cx.notify();
            return;
        }

        match transform.apply(&text) {
            Ok(next) => {
                if next == text {
                    self.status = Some(i18n::t_with(
                        lang,
                        "tools.json_minifier.toast_no_change",
                        &[("label", label)],
                    ));
                } else {
                    self.set_output(next, window, cx);
                }
            }
            Err(message) => {
                self.error = Some(i18n::t_with(
                    lang,
                    "tools.json_minifier.toast_failed",
                    &[("label", label), ("message", &message)],
                ));
            }
        }
        cx.notify();
    }

    pub fn run_find_replace(
        &mut self,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.error = None;
        self.status = None;
        let text = self.input_text(cx);
        if text.is_empty() {
            cx.notify();
            return;
        }

        let label = i18n::t(lang, "tools.json_minifier.row_find_replace");
        let pattern = self.find.read(cx).value().to_string();
        if pattern.is_empty() {
            self.status = Some(i18n::t(lang, "tools.json_minifier.toast_find_empty").to_string());
            cx.notify();
            return;
        }
        if text.len() > MAX_INPUT_BYTES {
            self.error = Some(input_too_large_message(lang, label, text.len()));
            cx.notify();
            return;
        }

        let replacement = self.replace.read(cx).value().to_string();
        match apply_find_replace(
            &text,
            &pattern,
            &replacement,
            self.regex_mode,
            self.case_sensitive,
        ) {
            Ok(next) => self.set_output(next, window, cx),
            Err(message) => {
                self.error = Some(i18n::t_with(
                    lang,
                    "tools.json_minifier.toast_failed",
                    &[("label", label), ("message", &message)],
                ));
            }
        }
        cx.notify();
    }

    pub fn run_extract(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        self.error = None;
        self.status = None;
        let text = self.input_text(cx);
        if text.is_empty() {
            cx.notify();
            return;
        }

        let label = i18n::t(lang, "tools.json_minifier.row_extract");
        if text.len() > MAX_INPUT_BYTES {
            self.error = Some(input_too_large_message(lang, label, text.len()));
            cx.notify();
            return;
        }

        match extract_pattern(&text, self.selected_extract(cx)) {
            Ok(next) => self.set_output(next, window, cx),
            Err(message) => {
                self.error = Some(i18n::t_with(
                    lang,
                    "tools.json_minifier.toast_failed",
                    &[("label", label), ("message", &message)],
                ));
            }
        }
        cx.notify();
    }

    /// 词频统计：`值\t次数` 逐行写入输出。
    pub fn run_word_frequency(
        &mut self,
        _lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.error = None;
        self.status = None;
        let text = self.input_text(cx);
        if text.is_empty() {
            cx.notify();
            return;
        }
        let output = word_frequency(&text)
            .into_iter()
            .map(|(word, count)| format!("{word}\t{count}"))
            .collect::<Vec<_>>()
            .join("\n");
        self.set_output(output, window, cx);
        cx.notify();
    }

    /// 删除包含关键字的行（大小写不敏感）。
    pub fn run_remove_lines_containing(
        &mut self,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.error = None;
        self.status = None;
        let text = self.input_text(cx);
        if text.is_empty() {
            cx.notify();
            return;
        }
        let keyword = self.keyword.read(cx).value().to_string();
        if keyword.is_empty() {
            self.status = Some(
                i18n::t(lang, "tools.json_minifier.toast_keyword_empty").to_string(),
            );
            cx.notify();
            return;
        }
        self.set_output(remove_lines_containing(&text, &keyword), window, cx);
        cx.notify();
    }

    /// 给每行加前缀（空前缀不执行）。
    pub fn run_add_prefix(
        &mut self,
        _lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.error = None;
        self.status = None;
        let text = self.input_text(cx);
        let prefix = self.prefix.read(cx).value().to_string();
        if text.is_empty() || prefix.is_empty() {
            cx.notify();
            return;
        }
        self.set_output(add_prefix(&text, &prefix), window, cx);
        cx.notify();
    }

    /// 每行加 `1. ` 形式行号。
    pub fn run_number_lines(
        &mut self,
        _lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.error = None;
        self.status = None;
        let text = self.input_text(cx);
        if text.is_empty() {
            cx.notify();
            return;
        }
        self.set_output(number_lines(&text), window, cx);
        cx.notify();
    }

    pub fn use_output_as_input(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let output = self.output_text(cx);
        if output.is_empty() {
            return;
        }
        self.input
            .update(cx, |state, cx| state.set_value(output, window, cx));
        self.output
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.error = None;
        self.status = None;
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();

        let transform_control = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(8.))
            .gap_y(px(6.))
            .child(
                Select::new(&self.transform)
                    .small()
                    .w(px(220.))
                    .into_any_element(),
            )
            .child(
                config::header_action_disabled("textproc-run", i18n::t(lang, "tools.json_minifier.row_transform"), Some("play"), false, cx, cx.listener(move |this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.text_processor_mut() {
                            view.run_transform(lang, window, cx);
                        }
                    })),
                
            );

        let find_control = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(8.))
            .gap_y(px(6.))
            .child(
                Input::new(&self.find)
                    .small()
                    .w(px(150.))
                    .into_any_element(),
            )
            .child(
                Input::new(&self.replace)
                    .small()
                    .w(px(150.))
                    .into_any_element(),
            )
            .child(
                config::header_action("textproc-replace", i18n::t(lang, "tools.json_minifier.btn_replace"), None, cx, cx.listener(move |this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.text_processor_mut() {
                            view.run_find_replace(lang, window, cx);
                        }
                    })),
                
            )
            .child(
                Switch::new("textproc-regex")
                    .checked(self.regex_mode)
                    .label(i18n::t(lang, "tools.json_minifier.regex_mode"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.text_processor_mut() {
                            view.regex_mode = *checked;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
            )
            .child(
                Switch::new("textproc-case")
                    .checked(self.case_sensitive)
                    .label(i18n::t(lang, "tools.json_minifier.case_sensitive"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.text_processor_mut() {
                            view.case_sensitive = *checked;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
            );

        let extract_control = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(8.))
            .gap_y(px(6.))
            .child(
                Select::new(&self.extract)
                    .small()
                    .w(px(150.))
                    .into_any_element(),
            )
            .child(
                config::header_action("textproc-extract", i18n::t(lang, "tools.json_minifier.btn_extract"), None, cx, cx.listener(move |this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.text_processor_mut() {
                            view.run_extract(lang, window, cx);
                        }
                    })),
                
            );

        let input_empty = self.input_text(cx).is_empty();
        let keyword_empty = self.keyword.read(cx).value().is_empty();
        let prefix_empty = self.prefix.read(cx).value().is_empty();
        let advanced_control = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(8.))
            .gap_y(px(6.))
            .child(config::header_action_disabled(
                "textproc-wordfreq",
                i18n::t(lang, "tools.json_minifier.btn_wordfreq"),
                Some("chart-bar"),
                input_empty,
                cx,
                cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_processor_mut() {
                        view.run_word_frequency(lang, window, cx);
                    }
                }),
            ))
            .child(Input::new(&self.keyword).small().w(px(120.)))
            .child(config::header_action_disabled(
                "textproc-remove-containing",
                i18n::t(lang, "tools.json_minifier.btn_remove_containing"),
                Some("eraser"),
                input_empty || keyword_empty,
                cx,
                cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_processor_mut() {
                        view.run_remove_lines_containing(lang, window, cx);
                    }
                }),
            ))
            .child(Input::new(&self.prefix).small().w(px(100.)))
            .child(config::header_action_disabled(
                "textproc-add-prefix",
                i18n::t(lang, "tools.json_minifier.btn_add_prefix"),
                Some("replace"),
                input_empty || prefix_empty,
                cx,
                cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_processor_mut() {
                        view.run_add_prefix(lang, window, cx);
                    }
                }),
            ))
            .child(config::header_action_disabled(
                "textproc-number-lines",
                i18n::t(lang, "tools.json_minifier.btn_number_lines"),
                Some("list-ordered"),
                input_empty,
                cx,
                cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_processor_mut() {
                        view.run_number_lines(lang, window, cx);
                    }
                }),
            ));

        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.json_minifier.row_transform"),
                Some(i18n::t(lang, "tools.json_minifier.row_transform_hint")),
                transform_control.into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.json_minifier.row_find_replace"),
                Some(i18n::t(lang, "tools.json_minifier.row_find_replace_hint")),
                find_control.into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.json_minifier.row_extract"),
                Some(i18n::t(lang, "tools.json_minifier.row_extract_hint")),
                extract_control.into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.json_minifier.row_advanced"),
                Some(i18n::t(lang, "tools.json_minifier.row_advanced_hint")),
                advanced_control.into_any_element(),
                cx,
            ),
        ];

        let input_pane = config::text_pane(
            i18n::t(lang, "tools.json_minifier.input_title").to_string(),
            Vec::new(),
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(Editor::new(&self.input).h_full().w_full())
                .into_any_element(),
            cx,
        );

        let mut actions = vec![
            config::header_action("textproc-use-output", i18n::t(
                    lang,
                    "tools.json_minifier.use_output_as_input_short",
                ), None, cx, cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_processor_mut() {
                        view.use_output_as_input(window, cx);
                    }
                })),
            
            config::header_action("textproc-copy", i18n::t(lang, "chrome.copy"), Some("copy"), cx, cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.text_processor_mut() {
                        let value = view.output_text(cx);
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                })),
            
        ];

        let output_text = self.output_text(cx);
        if let Some(send) =
            config::send_to_menu("textproc-send", &output_text, "json_minifier", cx)
        {
            actions.push(send);
        }
        let stats = compute_stats(&output_text);
        let stats_footer = div()
            .flex_shrink_0()
            .border_t_1()
            .border_color(theme.border)
            .px(px(8.))
            .py(px(2.))
            .text_size(px(11.))
            .text_color(theme.muted_foreground)
            .child(stats_line(lang, &stats));

        let mut output_body = div().flex().flex_col().flex_1().min_h_0().w_full().child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(Editor::new(&self.output).readonly(true).h_full().w_full()),
        );
        if let Some(error) = self.error.as_ref() {
            output_body = output_body.child(config::error_banner(error, cx));
        }
        if let Some(status) = self.status.as_ref() {
            output_body = output_body.child(
                div()
                    .flex_shrink_0()
                    .border_t_1()
                    .border_color(theme.border)
                    .px(px(8.))
                    .py(px(2.))
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(status.clone()),
            );
        }
        let output_body = output_body.child(stats_footer);

        let output_pane = config::text_pane(
            i18n::t(lang, "tools.json_minifier.output_title").to_string(),
            actions,
            output_body.into_any_element(),
            cx,
        );

        let split = config::split_half(
            "json-minifier-split",
            crate::ui::tools::config::viewport_size(window).0,
            input_pane,
            output_pane,
            cx,
        );

        div()
            .id("json-minifier")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.json_minifier.section_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_and_unescape_roundtrip() {
        let input = "a\\b\"c'\n\r\t\u{0008}\u{000B}\u{000C}\0";
        let escaped = escape_text(input);
        assert_eq!(escaped, "a\\\\b\\\"c\\'\\n\\r\\t\\b\\v\\f\\0");
        assert_eq!(unescape_text(&escaped), input);
    }

    #[test]
    fn unescape_supports_hex_unicode_and_unknown_sequences() {
        assert_eq!(unescape_text(r"\x41\u0042\u4e2d"), "AB中");
        assert_eq!(unescape_text(r"\uD83D\uDE00"), "😀");
        assert_eq!(unescape_text(r"\d\q"), r"\d\q");
        assert_eq!(unescape_text("tail\\"), "tail\\");
    }

    #[test]
    fn url_encoders_match_js_semantics() {
        assert_eq!(url_encode_component("a b/c?中"), "a%20b%2Fc%3F%E4%B8%AD");
        assert_eq!(
            url_encode_uri("https://a.com/中?q=1&x=2"),
            "https://a.com/%E4%B8%AD?q=1&x=2"
        );
    }

    #[test]
    fn url_decode_handles_form_plus_and_percent_sequences() {
        assert_eq!(url_decode("a+b%20c").unwrap(), "a b c");
        assert_eq!(
            url_decode("http://x/c++/faq?a+b").unwrap(),
            "http://x/c++/faq?a b"
        );
        assert_eq!(url_decode("%E4%B8%AD").unwrap(), "中");
        assert!(url_decode("%ZZ").is_err());
        assert!(url_decode("%E4").is_err());
    }

    #[test]
    fn unicode_escape_roundtrips_bmp_and_supplementary_chars() {
        assert_eq!(chinese_to_unicode("中"), r"\u4e2d");
        assert_eq!(chinese_to_unicode("😀"), r"\ud83d\ude00");
        assert_eq!(unicode_to_chinese(r"\u4e2d\u6587"), "中文");
        assert_eq!(unicode_to_chinese(r"\ud83d\ude00"), "😀");
        assert_eq!(
            unicode_to_chinese(&chinese_to_unicode("中文😀abc")),
            "中文😀abc"
        );
    }

    #[test]
    fn fullwidth_and_chinese_symbols_convert_to_ascii() {
        assert_eq!(fullwidth_to_ascii("ＡＢＣ　１２"), "ABC 12");
        assert_eq!(
            chinese_symbol_to_ascii("你好，世界！“引号”……"),
            "你好,世界!\"引号\"......"
        );
    }

    #[test]
    fn case_transforms_match_expected_behavior() {
        assert_eq!(swap_case("AbC"), "aBc");
        assert_eq!(capitalize_words("hello world fooBar"), "Hello World fooBar");
        assert_eq!(
            capitalize_sentences("hello. world! 再见。ok"),
            "Hello. World! 再见。Ok"
        );
    }

    #[test]
    fn naming_styles_split_words_and_convert() {
        assert_eq!(
            convert_naming("hello world", NamingStyle::Camel),
            "helloWorld"
        );
        assert_eq!(
            convert_naming("hello-world", NamingStyle::Pascal),
            "HelloWorld"
        );
        assert_eq!(
            convert_naming("Hello World", NamingStyle::Snake),
            "hello_world"
        );
        assert_eq!(convert_naming("Foo Bar", NamingStyle::Kebab), "foo-bar");
        assert_eq!(
            convert_naming("hello world", NamingStyle::Constant),
            "HELLO_WORLD"
        );
        assert_eq!(
            convert_naming("XMLHttpRequest", NamingStyle::Camel),
            "xmlHttpRequest"
        );
    }

    #[test]
    fn line_sort_keeps_trailing_newline() {
        assert_eq!(sort_lines("b\na\nc\n"), "a\nb\nc\n");
        assert_eq!(sort_lines_desc("a\nc\nb"), "c\nb\na");
        assert_eq!(
            natural_sort_lines("file10\nfile2\nfile1\n"),
            "file1\nfile2\nfile10\n"
        );
        assert_eq!(reverse_lines("a\nb\n"), "b\na\n");
    }

    #[test]
    fn line_cleanup_operations() {
        assert_eq!(unique_lines("a\na\nb"), "a\nb");
        assert_eq!(remove_consecutive_duplicate_lines("a\na\nb\na"), "a\nb\na");
        assert_eq!(remove_empty_lines("a\n\n  \nb\n"), "a\nb\n");
        assert_eq!(trim_lines("  a  \n\tb\t\n"), "a\nb\n");
        assert_eq!(remove_line_breaks("a\n\nb\r\nc"), "a b c");
        assert_eq!(to_crlf("a\nb"), "a\r\nb");
        assert_eq!(to_lf("a\r\nb"), "a\nb");
        assert_eq!(strip_whitespace(" a\tb\n c "), "abc");
    }

    #[test]
    fn find_replace_supports_literal_case_and_regex_groups() {
        assert_eq!(
            apply_find_replace("Hello hello", "hello", "HI", false, false).unwrap(),
            "HI HI"
        );
        assert_eq!(
            apply_find_replace("Hello hello", "hello", "HI", false, true).unwrap(),
            "Hello HI"
        );
        assert_eq!(
            apply_find_replace("a1 b2", r"(\w)(\d)", "$2$1", true, true).unwrap(),
            "1a 2b"
        );
        assert_eq!(
            apply_find_replace("abc", "b", "[$&$$]", false, true).unwrap(),
            "a[b$]c"
        );
    }

    #[test]
    fn find_replace_reports_invalid_regex_and_keeps_empty_pattern() {
        assert!(apply_find_replace("x", "(", "", true, true).is_err());
        assert_eq!(apply_find_replace("x", "", "y", true, true).unwrap(), "x");
    }

    #[test]
    fn extract_presets_find_and_deduplicate_values() {
        assert_eq!(
            extract_pattern(
                "联系 a.b+c@example.com 和 x@y.co 再写一次 a.b+c@example.com。",
                ExtractPreset::Email
            )
            .unwrap(),
            "a.b+c@example.com\nx@y.co"
        );
        assert_eq!(
            extract_pattern(
                "see https://a.com/x?q=1, and http://b.cn.",
                ExtractPreset::Url
            )
            .unwrap(),
            // 与 TS 的 URL 正则一致：路径内的逗号属于合法字符，句末的 `.` 被末尾字符类排除。
            "https://a.com/x?q=1,\nhttp://b.cn"
        );
        assert_eq!(
            extract_pattern("ip 10.0.0.1 x10.0.0.2y", ExtractPreset::Ip).unwrap(),
            "10.0.0.1"
        );
        assert_eq!(
            extract_pattern("2024-01-02 / 2024/03/04", ExtractPreset::Date).unwrap(),
            "2024-01-02\n2024/03/04"
        );
        assert_eq!(
            extract_pattern("\"hello\" and \"world\"", ExtractPreset::Quoted).unwrap(),
            "hello\nworld"
        );
    }

    #[test]
    fn advanced_line_operations_match_tauri() {
        assert_eq!(number_lines("a\nb\n"), "1. a\n2. b\n");
        assert_eq!(add_prefix("a\nb", "> "), "> a\n> b");
        assert_eq!(
            remove_lines_containing("keep\nDrop me\ndrop too\nkeep2\n", "DROP"),
            "keep\nkeep2\n"
        );
        assert_eq!(
            word_frequency("b a b c a b"),
            vec![
                ("b".to_string(), 3),
                ("a".to_string(), 2),
                ("c".to_string(), 1),
            ]
        );
        assert_eq!(word_frequency("  "), Vec::new());
    }

    #[test]
    fn stats_match_tauri_counting() {
        let stats = compute_stats("Hello world!\n\n你好世界。再见！");
        assert_eq!(stats.chars, 22);
        assert_eq!(stats.chars_no_spaces, 19);
        assert_eq!(stats.words, 3);
        assert_eq!(stats.lines, 3);
        assert_eq!(stats.bytes, 38);
        assert_eq!(stats.sentences, 3);
        assert_eq!(stats.paragraphs, 2);

        assert_eq!(compute_stats("").lines, 0);
        assert_eq!(compute_stats("你好世界").words, 1);
        assert_eq!(compute_stats("你好 世界").words, 2);
    }
}
