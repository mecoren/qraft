//! 文本处理工具纯函数（legacy toolId `json_minifier`）。
//!
//! 与 Tauri `TextProcessor.tsx` / GPUI `ui/tools/json_minifier.rs` 同语义：
//! 转换、查找替换、提取与统计全部是无 I/O 纯函数，视图只做绑定。

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use qraft_core::tools::folder_analyzer::search::{SearchOptions, build_matcher};
use rand::seq::SliceRandom as _;

// ============================================================
// 文本转换（纯函数；与 Tauri 版导出函数一一对应）
// ============================================================

/// 全部转换项；按钮分组与顺序对齐 Tauri `TRANSFORMS`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transform {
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
    /// 按钮文案（zh-CN 源 / en-US），与 Tauri `tools.json_minifier.label_*` 同词。
    pub const fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::Escape => ("转义", "Escape"),
            Self::Unescape => ("去除转义", "Unescape"),
            Self::StripWhitespace => ("去空格", "Strip whitespace"),
            Self::UrlEncode => ("URL 编码", "URL encode"),
            Self::UrlEncodeUri => ("URL 整体编码", "Encode URI"),
            Self::UrlDecode => ("URL 解码", "URL decode"),
            Self::UnicodeToChinese => ("Unicode 转中文", "Unicode → Chinese"),
            Self::ChineseToUnicode => ("中文转 Unicode", "Chinese → Unicode"),
            Self::ChineseSymbolToAscii => ("中文符号转英文", "CJK punctuation → ASCII"),
            Self::FullWidthToAscii => ("全角转半角", "Full-width → ASCII"),
            Self::Uppercase => ("大写", "UPPERCASE"),
            Self::Lowercase => ("小写", "lowercase"),
            Self::SwapCase => ("大小写互换", "Swap case"),
            Self::CapitalizeWords => ("词首大写", "Title Case"),
            Self::CapitalizeSentences => ("句首大写", "Sentence case"),
            Self::SnakeCase => ("snake_case", "snake_case"),
            Self::KebabCase => ("kebab-case", "kebab-case"),
            Self::CamelCase => ("camelCase", "camelCase"),
            Self::PascalCase => ("PascalCase", "PascalCase"),
            Self::ConstantCase => ("CONSTANT_CASE", "CONSTANT_CASE"),
            Self::SortLines => ("排序行", "Sort lines"),
            Self::SortLinesDesc => ("倒序行", "Sort lines (desc)"),
            Self::NaturalSort => ("自然排序", "Natural sort"),
            Self::ReverseLines => ("反转行序", "Reverse line order"),
            Self::ShuffleLines => ("打乱行", "Shuffle lines"),
            Self::UniqueLines => ("去重行", "Unique lines"),
            Self::RemoveConsecutiveDuplicates => ("删相邻重复行", "Remove adjacent dupes"),
            Self::RemoveEmptyLines => ("删空行", "Remove empty lines"),
            Self::TrimLines => ("去除行首尾空白", "Trim lines"),
            Self::RemoveLineBreaks => ("移除换行", "Remove line breaks"),
            Self::ToCrlf => ("LF→CRLF", "LF→CRLF"),
            Self::ToLf => ("CRLF→LF", "CRLF→LF"),
            Self::ReverseText => ("反转", "Reverse"),
        }
    }

    pub fn apply(self, input: &str) -> Result<String, String> {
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

/// 第一排按钮组（转换 / 符号类），与 Tauri `FIRST_ROW_GROUPS` 一致。
pub const FIRST_ROW_GROUPS: [&[Transform]; 4] = [
    &[
        Transform::Escape,
        Transform::Unescape,
        Transform::StripWhitespace,
    ],
    &[
        Transform::UrlEncode,
        Transform::UrlEncodeUri,
        Transform::UrlDecode,
    ],
    &[Transform::UnicodeToChinese, Transform::ChineseToUnicode],
    &[Transform::ChineseSymbolToAscii, Transform::FullWidthToAscii],
];

/// 第二排按钮组（大小写 / 行重组），与 Tauri `SECOND_ROW_GROUPS` 一致。
pub const SECOND_ROW_GROUPS: [&[Transform]; 3] = [
    &[
        Transform::Uppercase,
        Transform::Lowercase,
        Transform::CapitalizeSentences,
        Transform::CapitalizeWords,
    ],
    &[
        Transform::ReverseText,
        Transform::UniqueLines,
        Transform::SortLines,
    ],
    &[Transform::RemoveConsecutiveDuplicates],
];

/// 第三排按钮组（命名风格 / 行清理 / 排序与行序），与 Tauri `THIRD_ROW_GROUPS` 一致。
pub const THIRD_ROW_GROUPS: [&[Transform]; 3] = [
    &[
        Transform::CamelCase,
        Transform::PascalCase,
        Transform::SnakeCase,
        Transform::KebabCase,
        Transform::ConstantCase,
    ],
    &[
        Transform::TrimLines,
        Transform::RemoveEmptyLines,
        Transform::RemoveLineBreaks,
        Transform::ToCrlf,
        Transform::ToLf,
    ],
    &[
        Transform::SortLinesDesc,
        Transform::NaturalSort,
        Transform::ReverseLines,
        Transform::ShuffleLines,
        Transform::SwapCase,
    ],
];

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
                && let Ok(code) = u32::from_str_radix(&hex, 16)
            {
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
                && previous.is_some_and(|prev| prev.is_ascii_lowercase() || prev.is_ascii_digit())
            {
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
pub fn apply_find_replace(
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
                        && second.is_ascii_digit()
                    {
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
pub fn word_frequency(input: &str) -> Vec<(String, usize)> {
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
        right.1.cmp(&left.1).then_with(|| {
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
pub fn remove_lines_containing(input: &str, keyword: &str) -> String {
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
pub fn add_prefix(input: &str, prefix: &str) -> String {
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
pub fn number_lines(input: &str) -> String {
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
pub enum ExtractPreset {
    Url,
    Email,
    Ip,
    Date,
    Quoted,
}

impl ExtractPreset {
    pub const ALL: [Self; 5] = [Self::Url, Self::Email, Self::Ip, Self::Date, Self::Quoted];

    pub const fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::Url => ("URL", "URLs"),
            Self::Email => ("邮箱", "Emails"),
            Self::Ip => ("IP 地址", "IP addresses"),
            Self::Date => ("日期", "Dates"),
            Self::Quoted => ("引号内文本", "Quoted text"),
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
pub fn extract_pattern(input: &str, preset: ExtractPreset) -> Result<String, String> {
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
pub struct TextStats {
    pub chars: usize,
    pub chars_no_spaces: usize,
    pub words: usize,
    pub lines: usize,
    pub bytes: usize,
    pub sentences: usize,
    pub paragraphs: usize,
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

pub fn compute_stats(input: &str) -> TextStats {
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

#[cfg(test)]
mod tests {
    use super::{
        ExtractPreset, Transform, add_prefix, apply_find_replace, compute_stats, extract_pattern,
        number_lines, remove_lines_containing, word_frequency,
    };

    #[test]
    fn escape_roundtrips_control_and_quotes() {
        let source = "a\tb\n\"c\"\\d";
        let escaped = Transform::Escape.apply(source).expect("escape");
        assert_eq!(escaped, r#"a\tb\n\"c\"\\d"#);
        assert_eq!(
            Transform::Unescape.apply(&escaped).expect("unescape"),
            source
        );
    }

    #[test]
    fn url_component_and_uri_differ_on_separators() {
        let source = "a b/c?d=e";
        assert_eq!(
            Transform::UrlEncode.apply(source).expect("component"),
            "a%20b%2Fc%3Fd%3De"
        );
        assert_eq!(
            Transform::UrlEncodeUri.apply(source).expect("uri"),
            "a%20b/c?d=e"
        );
        let encoded = Transform::UrlEncode.apply("中文").expect("encode");
        assert_eq!(
            Transform::UrlDecode.apply(&encoded).expect("decode"),
            "中文"
        );
    }

    #[test]
    fn unicode_and_chinese_convert_both_ways() {
        let encoded = Transform::ChineseToUnicode.apply("你好A").expect("encode");
        assert_eq!(encoded, r"\u4f60\u597dA");
        assert_eq!(
            Transform::UnicodeToChinese.apply(&encoded).expect("decode"),
            "你好A"
        );
        assert_eq!(
            Transform::ChineseSymbolToAscii
                .apply("你好，世界！")
                .expect("punct"),
            "你好,世界!"
        );
        assert_eq!(
            Transform::FullWidthToAscii
                .apply("ＡＢＣ１２３")
                .expect("width"),
            "ABC123"
        );
    }

    #[test]
    fn case_and_naming_styles_match_tauri() {
        assert_eq!(
            Transform::CapitalizeWords
                .apply("hello world")
                .expect("title"),
            "Hello World"
        );
        assert_eq!(
            Transform::CapitalizeSentences
                .apply("hello. world")
                .expect("sentence"),
            "Hello. World"
        );
        assert_eq!(
            Transform::SnakeCase
                .apply("helloWorld-again")
                .expect("snake"),
            "hello_world_again"
        );
        assert_eq!(
            Transform::CamelCase
                .apply("hello_world-again")
                .expect("camel"),
            "helloWorldAgain"
        );
        assert_eq!(
            Transform::ConstantCase
                .apply("hello world")
                .expect("constant"),
            "HELLO_WORLD"
        );
        assert_eq!(Transform::SwapCase.apply("AbC").expect("swap"), "aBc");
    }

    #[test]
    fn line_operations_keep_line_shape() {
        assert_eq!(
            Transform::SortLines.apply("b\na\nb\n").expect("sort"),
            "a\nb\nb\n"
        );
        assert_eq!(
            Transform::UniqueLines.apply("a\nb\na\n").expect("unique"),
            "a\nb\n"
        );
        assert_eq!(
            Transform::RemoveConsecutiveDuplicates
                .apply("a\na\nb\n")
                .expect("adjacent"),
            "a\nb\n"
        );
        assert_eq!(
            Transform::TrimLines.apply(" a \n b \n").expect("trim"),
            "a\nb\n"
        );
        assert_eq!(
            Transform::RemoveEmptyLines
                .apply("a\n\nb\n")
                .expect("empty"),
            "a\nb\n"
        );
        assert_eq!(Transform::ToCrlf.apply("a\nb").expect("crlf"), "a\r\nb");
        assert_eq!(Transform::ToLf.apply("a\r\nb").expect("lf"), "a\nb");
    }

    #[test]
    fn find_replace_supports_regex_groups_and_literal_mode() {
        let out = apply_find_replace("key=value", r"(\w+)=(\w+)", "$2=$1", true, false)
            .expect("regex replace");
        assert_eq!(out, "value=key");
        // 非正则模式把 pattern 当字面量，`$` 无捕获组时按字面量处理。
        let literal = apply_find_replace("a.b", "a.b", "x", false, true).expect("literal");
        assert_eq!(literal, "x");
        assert!(apply_find_replace("text", "(", "", true, true).is_err());
    }

    #[test]
    fn extract_presets_dedupe_in_first_seen_order() {
        let input = "bob@example.com http://a.test bob@example.com https://b.test";
        assert_eq!(
            extract_pattern(input, ExtractPreset::Email).expect("email"),
            "bob@example.com"
        );
        assert_eq!(
            extract_pattern(input, ExtractPreset::Url).expect("url"),
            "http://a.test\nhttps://b.test"
        );
        let quoted =
            extract_pattern(r#"say "hi" and "bye""#, ExtractPreset::Quoted).expect("quoted");
        assert_eq!(quoted, "hi\nbye");
        let dates =
            extract_pattern("2026-12-13 and 2025/01/02", ExtractPreset::Date).expect("date");
        assert_eq!(dates, "2026-12-13\n2025/01/02");
    }

    #[test]
    fn stats_follow_tauri_compute_stats() {
        let stats = compute_stats("hello world\nsecond line");
        assert_eq!(stats.chars, 23);
        assert_eq!(stats.chars_no_spaces, 20);
        assert_eq!(stats.words, 4);
        assert_eq!(stats.lines, 2);
        assert_eq!(stats.bytes, 23);
        assert_eq!(stats.sentences, 0);
        assert_eq!(stats.paragraphs, 1);
        let empty = compute_stats("");
        assert_eq!(empty, super::TextStats::default());
    }

    #[test]
    fn word_frequency_orders_by_count_then_first_seen() {
        let rows = word_frequency("b a b c a b");
        assert_eq!(
            rows,
            vec![
                ("b".to_string(), 3),
                ("a".to_string(), 2),
                ("c".to_string(), 1),
            ]
        );
        assert_eq!(word_frequency("   ").len(), 0);
    }

    #[test]
    fn line_ops_preserve_trailing_newline_and_match_tauri() {
        assert_eq!(
            remove_lines_containing("keep\nDrop me\nalso keep\n", "drop"),
            "keep\nalso keep\n"
        );
        assert_eq!(remove_lines_containing("a\nb", ""), "a\nb");
        assert_eq!(add_prefix("a\nb\n", "> "), "> a\n> b\n");
        assert_eq!(add_prefix("a", "["), "[a");
        assert_eq!(number_lines("a\nb"), "1. a\n2. b");
        assert_eq!(number_lines("a\nb\n"), "1. a\n2. b\n");
        assert_eq!(number_lines(""), "");
        assert_eq!(remove_lines_containing("", "x"), "");
    }
}
