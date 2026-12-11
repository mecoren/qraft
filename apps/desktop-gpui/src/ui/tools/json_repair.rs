//! JSON 语法诊断与修复。
//!
//! 语义与 Tauri 侧 `src/tools/json-diagnostics.ts`、`src/tools/json-repair.ts`
//! 对齐：诊断用字符级状态机在 `serde_json` 解析失败后定位第一个语法错误的
//! 行列（1-based）与错误类别；修复只在「语法上唯一确定」时施加变换，修不动的
//! 类别如实交还用户，避免猜测原意。

use regex::Regex;
use serde_json::Value;

/// JSON 语法错误分类（键值同时是 i18n 键 `tools.json_formatter.diag_<kind>` 的后缀）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsonErrorKind {
    UnexpectedToken,
    MissingComma,
    MissingColon,
    TrailingComma,
    UnterminatedString,
    SingleQuotes,
    UnquotedKey,
    UnbalancedBrackets,
    UnclosedBrackets,
    DuplicateKey,
    BadEscape,
}

impl JsonErrorKind {
    /// 对应的 i18n key 后缀。
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::UnexpectedToken => "unexpected-token",
            Self::MissingComma => "missing-comma",
            Self::MissingColon => "missing-colon",
            Self::TrailingComma => "trailing-comma",
            Self::UnterminatedString => "unterminated-string",
            Self::SingleQuotes => "single-quotes",
            Self::UnquotedKey => "unquoted-key",
            Self::UnbalancedBrackets => "unbalanced-brackets",
            Self::UnclosedBrackets => "unclosed-brackets",
            Self::DuplicateKey => "duplicate-key",
            Self::BadEscape => "bad-escape",
        }
    }
}

/// 语法错误定位结果；`line` / `column` 均为 1-based。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JsonErrorLocation {
    pub line: u32,
    pub column: u32,
    pub kind: JsonErrorKind,
    pub detail: String,
}

/// 修复动作（键值同时是 i18n 键 `tools.json_formatter.repair_<kind>` 的后缀）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepairActionKind {
    StripFence,
    StripComment,
    SingleQuotes,
    UnquotedKey,
    Constants,
    TrailingComma,
    MissingComma,
    MissingColon,
    UnclosedBrackets,
    UnbalancedBrackets,
    Ndjson,
    WrapBare,
}

/// 修复动作记录；同轮同类多处只记一次，`count` 为累计次数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepairAction {
    pub kind: RepairActionKind,
    pub count: usize,
}

/// 修复结果：`text` 总是「最新可用文本」（未修复成功时为原文）。
#[derive(Clone, Debug)]
pub struct RepairResult {
    pub text: String,
    pub fixed: bool,
    pub actions: Vec<RepairAction>,
}

/// 每轮修复至少消一个错误，上限防病态输入死循环。
const MAX_ROUNDS: usize = 20;

/// 扫描器递归深度上限，与 Tauri 口径一致。
const MAX_SCAN_DEPTH: usize = 1000;

/// 定位 `text` 中第一个 JSON 语法错误；合法 JSON（含空文本）返回 `None`。
///
/// 重复键虽不违反 JSON 语法，也视为错误检出，因此恒走扫描器而不是只看解析成败。
#[must_use]
pub fn locate_json_error(text: &str) -> Option<JsonErrorLocation> {
    if text.trim().is_empty() {
        return None;
    }
    let chars: Vec<char> = text.chars().collect();
    let start = skip_whitespace(&chars, 0);
    if let Some(error) = scan_value(&chars, start, 0) {
        return Some(error);
    }
    let end = scan_value_at(&chars, start, 0).unwrap_or(chars.len());
    let tail = skip_whitespace(&chars, end);
    if tail < chars.len() {
        let kind = if chars[tail] == '}' || chars[tail] == ']' {
            JsonErrorKind::UnbalancedBrackets
        } else {
            JsonErrorKind::UnexpectedToken
        };
        return Some(locate(&chars, tail, kind, String::new()));
    }
    None
}

/// 修复 JSON 文本。已合法时原样返回；修不动时返回原文与已应用动作。
#[must_use]
pub fn repair_json(input: &str) -> RepairResult {
    let mut actions = Vec::new();
    let (mut text, pre_actions) = preprocess(input);
    actions.extend(pre_actions);

    if parses(&text) {
        return RepairResult {
            text,
            fixed: true,
            actions: merge_actions(&actions),
        };
    }

    for _ in 0..MAX_ROUNDS {
        let Some(error) = locate_json_error(&text) else {
            break;
        };
        let Some((next, kind)) = apply_fix(&text, error.kind) else {
            break;
        };
        text = next;
        actions.push(RepairAction { kind, count: 1 });
        if parses(&text) {
            break;
        }
    }

    let fixed = parses(&text);
    RepairResult {
        text: if fixed { text } else { input.to_string() },
        fixed,
        actions: merge_actions(&actions),
    }
}

// —— 字符级扫描器 ——

fn offset_to_line_column(chars: &[char], offset: usize) -> (u32, u32) {
    let safe_offset = offset.min(chars.len());
    let mut line = 1_u32;
    let mut column = 1_u32;
    for ch in &chars[..safe_offset] {
        if *ch == '\n' {
            line = line.saturating_add(1);
            column = 1;
        } else {
            column = column.saturating_add(1);
        }
    }
    (line, column)
}

fn locate(chars: &[char], offset: usize, kind: JsonErrorKind, detail: String) -> JsonErrorLocation {
    let (line, column) = offset_to_line_column(chars, offset);
    JsonErrorLocation {
        line,
        column,
        kind,
        detail,
    }
}

const fn is_json_whitespace(ch: char) -> bool {
    matches!(ch, ' ' | '\t' | '\n' | '\r')
}

const fn skip_whitespace(chars: &[char], offset: usize) -> usize {
    let mut i = offset;
    while i < chars.len() && is_json_whitespace(chars[i]) {
        i += 1;
    }
    i
}

const fn is_identifier_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_' || ch == '$'
}

fn scan_value(chars: &[char], offset: usize, depth: usize) -> Option<JsonErrorLocation> {
    if depth > MAX_SCAN_DEPTH {
        return Some(locate(
            chars,
            offset,
            JsonErrorKind::UnexpectedToken,
            String::new(),
        ));
    }
    let i = skip_whitespace(chars, offset);
    if i >= chars.len() {
        return Some(locate(
            chars,
            chars.len(),
            JsonErrorKind::UnclosedBrackets,
            String::new(),
        ));
    }
    match chars[i] {
        '{' => scan_container(chars, i, depth, true),
        '[' => scan_container(chars, i, depth, false),
        '"' => scan_string(chars, i).err(),
        '\'' => Some(locate(chars, i, JsonErrorKind::SingleQuotes, String::new())),
        _ => scan_literal(chars, i),
    }
}

/// 字符串扫描；成功时返回闭合引号后一位。
fn scan_string(chars: &[char], start: usize) -> Result<usize, JsonErrorLocation> {
    let mut i = start.saturating_add(1);
    while i < chars.len() {
        let ch = chars[i];
        if ch == '\\' {
            if i + 1 >= chars.len() {
                return Err(locate(
                    chars,
                    chars.len(),
                    JsonErrorKind::UnterminatedString,
                    String::new(),
                ));
            }
            let escape = chars[i + 1];
            if !matches!(escape, '"' | '\\' | '/' | 'b' | 'f' | 'n' | 'r' | 't' | 'u') {
                return Err(locate(chars, i, JsonErrorKind::BadEscape, String::new()));
            }
            i += 2;
            continue;
        }
        if ch == '"' {
            return Ok(i + 1);
        }
        if ch == '\r' || ch == '\n' {
            return Err(locate(
                chars,
                i,
                JsonErrorKind::UnterminatedString,
                String::new(),
            ));
        }
        if (ch as u32) < 0x20 {
            return Err(locate(chars, i, JsonErrorKind::BadEscape, String::new()));
        }
        i += 1;
    }
    Err(locate(
        chars,
        chars.len(),
        JsonErrorKind::UnterminatedString,
        String::new(),
    ))
}

const fn scan_number(chars: &[char], start: usize) -> Option<usize> {
    let mut i = start;
    if i < chars.len() && chars[i] == '-' {
        i += 1;
    }
    if i >= chars.len() {
        return None;
    }
    if chars[i] == '0' {
        i += 1;
    } else if chars[i].is_ascii_digit() {
        i += 1;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
    } else {
        return None;
    }
    if i < chars.len() && chars[i] == '.' {
        i += 1;
        let digits_start = i;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        if i == digits_start {
            return None;
        }
    }
    if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
        i += 1;
        if i < chars.len() && (chars[i] == '+' || chars[i] == '-') {
            i += 1;
        }
        let digits_start = i;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        if i == digits_start {
            return None;
        }
    }
    Some(i)
}

fn literal_end(chars: &[char], start: usize) -> Option<usize> {
    let rest: String = chars[start..].iter().collect();
    if rest.starts_with("true") {
        return Some(start + 4);
    }
    if rest.starts_with("false") {
        return Some(start + 5);
    }
    if rest.starts_with("null") {
        return Some(start + 4);
    }
    None
}

fn scan_literal(chars: &[char], start: usize) -> Option<JsonErrorLocation> {
    let rest: String = chars[start..].iter().collect();
    if rest.starts_with("true") || rest.starts_with("false") || rest.starts_with("null") {
        return None;
    }
    if let Some(end) = scan_number(chars, start) {
        if end < chars.len() && is_identifier_start(chars[end]) {
            return Some(locate(
                chars,
                end,
                JsonErrorKind::UnexpectedToken,
                String::new(),
            ));
        }
        return None;
    }
    Some(locate(
        chars,
        start,
        JsonErrorKind::UnexpectedToken,
        String::new(),
    ))
}

fn scan_container(
    chars: &[char],
    start: usize,
    depth: usize,
    object: bool,
) -> Option<JsonErrorLocation> {
    let close = if object { '}' } else { ']' };
    let mut own_keys: Vec<String> = Vec::new();
    let mut expect_key = object;
    let mut expect_value = !object;
    let mut expect_comma_or_close = false;
    let mut expect_colon = false;
    let mut member_count = 0_usize;
    let mut i = start.saturating_add(1);

    loop {
        i = skip_whitespace(chars, i);
        if i >= chars.len() {
            return Some(locate(
                chars,
                chars.len(),
                JsonErrorKind::UnclosedBrackets,
                String::new(),
            ));
        }
        let ch = chars[i];

        if ch == close {
            if member_count > 0 && (expect_key || expect_value) {
                return Some(locate(
                    chars,
                    i,
                    JsonErrorKind::TrailingComma,
                    String::new(),
                ));
            }
            return None;
        }

        if expect_key {
            if ch == '"' {
                let end = match scan_string(chars, i) {
                    Ok(end) => end,
                    Err(error) => return Some(error),
                };
                let key: String = chars[i + 1..end - 1].iter().collect();
                if own_keys.contains(&key) {
                    return Some(locate(chars, i, JsonErrorKind::DuplicateKey, key));
                }
                own_keys.push(key);
                i = end;
                expect_key = false;
                expect_colon = true;
                continue;
            }
            if ch == '\'' {
                return Some(locate(chars, i, JsonErrorKind::SingleQuotes, String::new()));
            }
            if is_identifier_start(ch) {
                return Some(locate(chars, i, JsonErrorKind::UnquotedKey, String::new()));
            }
            return Some(locate(
                chars,
                i,
                JsonErrorKind::UnexpectedToken,
                String::new(),
            ));
        }

        if expect_colon {
            if ch == ':' {
                expect_colon = false;
                expect_value = true;
                i += 1;
                continue;
            }
            return Some(locate(chars, i, JsonErrorKind::MissingColon, String::new()));
        }

        if expect_value {
            let end = match scan_value_at(chars, i, depth) {
                Ok(end) => end,
                Err(error) => return Some(error),
            };
            i = end;
            expect_value = false;
            expect_comma_or_close = true;
            member_count = member_count.saturating_add(1);
            continue;
        }

        if expect_comma_or_close {
            if ch == ',' {
                expect_comma_or_close = false;
                expect_key = object;
                expect_value = !object;
                i += 1;
                continue;
            }
            return Some(locate(chars, i, JsonErrorKind::MissingComma, String::new()));
        }
    }
}

fn scan_value_at(chars: &[char], offset: usize, depth: usize) -> Result<usize, JsonErrorLocation> {
    let i = skip_whitespace(chars, offset);
    if i >= chars.len() {
        return Err(locate(
            chars,
            chars.len(),
            JsonErrorKind::UnclosedBrackets,
            String::new(),
        ));
    }
    match chars[i] {
        '{' | '[' => {
            let object = chars[i] == '{';
            if let Some(error) = scan_container(chars, i, depth + 1, object) {
                return Err(error);
            }
            Ok(find_container_end(chars, i))
        }
        '"' => scan_string(chars, i),
        '\'' => Err(locate(chars, i, JsonErrorKind::SingleQuotes, String::new())),
        _ => {
            if let Some(error) = scan_literal(chars, i) {
                return Err(error);
            }
            Ok(literal_end(chars, i)
                .or_else(|| scan_number(chars, i))
                .unwrap_or(i + 1))
        }
    }
}

fn find_container_end(chars: &[char], open_offset: usize) -> usize {
    let open = chars[open_offset];
    let close = if open == '{' { '}' } else { ']' };
    let mut depth = 0_usize;
    let mut i = open_offset;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '"' {
            let Ok(end) = scan_string(chars, i) else {
                return chars.len();
            };
            i = end;
            continue;
        }
        if ch == open {
            depth = depth.saturating_add(1);
        } else if ch == close {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return i + 1;
            }
        }
        i += 1;
    }
    chars.len()
}

// —— 修复 ——

fn parses(text: &str) -> bool {
    serde_json::from_str::<Value>(text).is_ok()
}

fn merge_actions(actions: &[RepairAction]) -> Vec<RepairAction> {
    let mut merged: Vec<RepairAction> = Vec::new();
    for action in actions {
        if let Some(existing) = merged.iter_mut().find(|item| item.kind == action.kind) {
            existing.count = existing.count.saturating_add(action.count);
        } else {
            merged.push(action.clone());
        }
    }
    merged
}

fn preprocess(input: &str) -> (String, Vec<RepairAction>) {
    let mut actions = Vec::new();
    let mut text = input.to_string();

    if let Some(inner) = strip_fence(&text) {
        text = inner;
        actions.push(RepairAction {
            kind: RepairActionKind::StripFence,
            count: 1,
        });
    }

    let stripped = strip_comments(&text);
    if stripped != text {
        text = stripped;
        actions.push(RepairAction {
            kind: RepairActionKind::StripComment,
            count: 1,
        });
    }

    let constants = replace_constants(&text);
    if constants != text {
        text = constants;
        actions.push(RepairAction {
            kind: RepairActionKind::Constants,
            count: 1,
        });
    }

    if is_ndjson(&text) {
        let lines: Vec<&str> = text
            .split(['\r', '\n'])
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();
        let values: Vec<Value> = lines
            .iter()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .collect();
        text = serde_json::to_string(&Value::Array(values)).unwrap_or_default();
        actions.push(RepairAction {
            kind: RepairActionKind::Ndjson,
            count: 1,
        });
        return (text, actions);
    }

    let trimmed = text.trim();
    let has_json_structure = trimmed
        .chars()
        .any(|ch| matches!(ch, '{' | '}' | '[' | ']' | '"' | ',' | ':'));
    if !trimmed.is_empty() && !has_json_structure && !parses(trimmed) {
        text = serde_json::to_string(trimmed).unwrap_or_default();
        actions.push(RepairAction {
            kind: RepairActionKind::WrapBare,
            count: 1,
        });
    }

    (text, actions)
}

fn strip_fence(text: &str) -> Option<String> {
    let Ok(regex) = Regex::new(r"(?s)^```[a-zA-Z0-9]*\s*\n(.*?)\n?```\s*$") else {
        return None;
    };
    let trimmed = text.trim();
    regex
        .captures(trimmed)
        .and_then(|caps| caps.get(1))
        .map(|inner| inner.as_str().to_string())
}

fn strip_comments(text: &str) -> String {
    let Ok(block) = Regex::new(r"(?s)/\*.*?\*/") else {
        return text.to_string();
    };
    let Ok(line) = Regex::new(r"//[^\n]*") else {
        return text.to_string();
    };
    tokenize_strings(text, false)
        .into_iter()
        .map(|(segment, is_string)| {
            if is_string {
                segment
            } else {
                let without_block = block.replace_all(&segment, " ").into_owned();
                line.replace_all(&without_block, "").into_owned()
            }
        })
        .collect()
}

fn replace_constants(text: &str) -> String {
    let Ok(none) = Regex::new(r"\b(?:None|undefined)\b") else {
        return text.to_string();
    };
    let Ok(true_word) = Regex::new(r"\bTrue\b") else {
        return text.to_string();
    };
    let Ok(false_word) = Regex::new(r"\bFalse\b") else {
        return text.to_string();
    };
    tokenize_strings(text, false)
        .into_iter()
        .map(|(segment, is_string)| {
            if is_string {
                segment
            } else {
                let replaced = none.replace_all(&segment, "null").into_owned();
                let replaced = true_word.replace_all(&replaced, "true").into_owned();
                false_word.replace_all(&replaced, "false").into_owned()
            }
        })
        .collect()
}

fn is_ndjson(text: &str) -> bool {
    let lines: Vec<&str> = text
        .trim()
        .split(['\r', '\n'])
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    if lines.len() < 2 {
        return false;
    }
    lines.iter().all(|line| parses(line))
}

fn apply_fix(text: &str, kind: JsonErrorKind) -> Option<(String, RepairActionKind)> {
    let offset = locate_json_error(text).map_or(usize::MAX, |error| {
        line_column_to_offset(text, error.line, error.column)
    });
    match kind {
        JsonErrorKind::SingleQuotes => {
            let next = requote_single(text);
            if next == text {
                None
            } else {
                Some((next, RepairActionKind::SingleQuotes))
            }
        }
        JsonErrorKind::UnquotedKey => {
            let next = quote_bare_keys(text);
            if next == text {
                None
            } else {
                Some((next, RepairActionKind::UnquotedKey))
            }
        }
        JsonErrorKind::TrailingComma => {
            let Ok(regex) = Regex::new(r",(\s*)([}\]])") else {
                return None;
            };
            let next = regex.replace_all(text, "$1$2").into_owned();
            if next == text {
                None
            } else {
                Some((next, RepairActionKind::TrailingComma))
            }
        }
        JsonErrorKind::MissingComma => {
            if offset > text.len() {
                return None;
            }
            let mut next = text.to_string();
            next.insert(offset.min(next.len()), ',');
            Some((next, RepairActionKind::MissingComma))
        }
        JsonErrorKind::MissingColon => {
            if offset > text.len() {
                return None;
            }
            let mut next = text.to_string();
            next.insert_str(offset.min(next.len()), ": ");
            Some((next, RepairActionKind::MissingColon))
        }
        JsonErrorKind::UnclosedBrackets => {
            let stack = unclosed_stack(text)?;
            if stack.is_empty() {
                return None;
            }
            let closing: String = stack
                .iter()
                .rev()
                .map(|open| if *open == '{' { '}' } else { ']' })
                .collect();
            Some((
                format!("{text}{closing}"),
                RepairActionKind::UnclosedBrackets,
            ))
        }
        JsonErrorKind::UnbalancedBrackets => {
            let next = trim_trailing_garbage(text)?;
            if next == text {
                None
            } else {
                Some((next, RepairActionKind::UnbalancedBrackets))
            }
        }
        _ => None,
    }
}

fn requote_single(text: &str) -> String {
    let Ok(regex) = Regex::new(r"'(?:[^'\\\n]|\\.)*'") else {
        return text.to_string();
    };
    tokenize_strings(text, true)
        .into_iter()
        .map(|(segment, is_string)| {
            if is_string {
                segment
            } else {
                regex
                    .replace_all(&segment, |caps: &regex::Captures<'_>| {
                        let matched = caps.get(0).map_or("", |item| item.as_str());
                        if matched.len() < 2 {
                            return matched.to_string();
                        }
                        let inner = &matched[1..matched.len() - 1];
                        let inner = inner.replace("\\\"", "\"").replace("\\'", "'");
                        serde_json::to_string(&inner).unwrap_or_else(|_| format!("\"{inner}\""))
                    })
                    .into_owned()
            }
        })
        .collect()
}

fn quote_bare_keys(text: &str) -> String {
    let Ok(regex) = Regex::new(r"([{,]\s*)([A-Za-z_$][\w$]*)(\s*:)") else {
        return text.to_string();
    };
    tokenize_strings(text, false)
        .into_iter()
        .map(|(segment, is_string)| {
            if is_string {
                segment
            } else {
                regex
                    .replace_all(&segment, |caps: &regex::Captures<'_>| {
                        let pre = caps.get(1).map_or("", |item| item.as_str());
                        let ident = caps.get(2).map_or("", |item| item.as_str());
                        let post = caps.get(3).map_or("", |item| item.as_str());
                        let quoted =
                            serde_json::to_string(ident).unwrap_or_else(|_| format!("\"{ident}\""));
                        format!("{pre}{quoted}{post}")
                    })
                    .into_owned()
            }
        })
        .collect()
}

fn unclosed_stack(text: &str) -> Option<Vec<char>> {
    let chars: Vec<char> = text.chars().collect();
    let mut stack = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '"' {
            let mut k = i + 1;
            loop {
                if k >= chars.len() {
                    return None;
                }
                if chars[k] == '\\' {
                    k += 2;
                    continue;
                }
                if chars[k] == '"' {
                    break;
                }
                k += 1;
            }
            i = k + 1;
            continue;
        }
        if ch == '{' || ch == '[' {
            stack.push(ch);
        } else if ch == '}' || ch == ']' {
            if stack.is_empty() {
                return None;
            }
            stack.pop();
        }
        i += 1;
    }
    Some(stack)
}

fn trim_trailing_garbage(text: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let start = skip_ws(&chars, 0);
    let end = scan_value_end(&chars, start)?;
    Some(chars[..end].iter().collect())
}

const fn skip_ws(chars: &[char], offset: usize) -> usize {
    let mut i = offset;
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    i
}

const fn scan_value_end(chars: &[char], offset: usize) -> Option<usize> {
    let i = skip_ws(chars, offset);
    if i >= chars.len() {
        return None;
    }
    match chars[i] {
        '{' | '[' => {
            let open = chars[i];
            let close = if open == '{' { '}' } else { ']' };
            let mut depth = 0_usize;
            let mut j = i;
            while j < chars.len() {
                let ch = chars[j];
                if ch == '"' {
                    let mut k = j + 1;
                    loop {
                        if k >= chars.len() {
                            return None;
                        }
                        if chars[k] == '\\' {
                            k += 2;
                            continue;
                        }
                        if chars[k] == '"' {
                            break;
                        }
                        k += 1;
                    }
                    j = k + 1;
                    continue;
                }
                if ch == open {
                    depth = depth.saturating_add(1);
                } else if ch == close {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return Some(j + 1);
                    }
                }
                j += 1;
            }
            None
        }
        '"' => {
            let mut k = i + 1;
            while k < chars.len() {
                if chars[k] == '\\' {
                    k += 2;
                    continue;
                }
                if chars[k] == '"' {
                    return Some(k + 1);
                }
                k += 1;
            }
            None
        }
        _ => scan_number(chars, i),
    }
}

fn line_column_to_offset(text: &str, line: u32, column: u32) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let mut offset = 0_usize;
    let mut current_line = 1_u32;
    while current_line < line && offset < chars.len() {
        if chars[offset] == '\n' {
            current_line = current_line.saturating_add(1);
        }
        offset += 1;
    }
    offset.saturating_add(usize::try_from(column.saturating_sub(1)).unwrap_or(0))
}

fn tokenize_strings(text: &str, single_as_code: bool) -> Vec<(String, bool)> {
    let single_as_string = !single_as_code;
    let chars: Vec<char> = text.chars().collect();
    let mut segments: Vec<(String, bool)> = Vec::new();
    let mut code = String::new();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '"' || (ch == '\'' && single_as_string) {
            let quote = ch;
            let mut j = i + 1;
            let mut closed = false;
            while j < chars.len() {
                if chars[j] == '\\' {
                    j += 2;
                    continue;
                }
                if chars[j] == quote {
                    closed = true;
                    break;
                }
                if chars[j] == '\n' {
                    break;
                }
                j += 1;
            }
            if !code.is_empty() {
                segments.push((std::mem::take(&mut code), false));
            }
            if closed && j < chars.len() {
                segments.push((chars[i..=j].iter().collect(), true));
                i = j + 1;
            } else {
                segments.push((chars[i..].iter().collect(), true));
                i = chars.len();
            }
            continue;
        }
        code.push(ch);
        i += 1;
    }
    if !code.is_empty() {
        segments.push((code, false));
    }
    segments
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locate_trailing_comma() {
        let error = locate_json_error("{\"a\": 1,}").expect("should locate");
        assert_eq!(error.kind, JsonErrorKind::TrailingComma);
        assert_eq!((error.line, error.column), (1, 9));
    }

    #[test]
    fn locate_missing_comma_and_colon() {
        let error = locate_json_error("{\"a\": 1 \"b\": 2}").expect("should locate");
        assert_eq!(error.kind, JsonErrorKind::MissingComma);

        let error = locate_json_error("{\"a\" 1}").expect("should locate");
        assert_eq!(error.kind, JsonErrorKind::MissingColon);
    }

    #[test]
    fn locate_single_quotes_and_bare_key() {
        assert_eq!(
            locate_json_error("{'a': 1}").expect("should locate").kind,
            JsonErrorKind::SingleQuotes
        );
        assert_eq!(
            locate_json_error("{a: 1}").expect("should locate").kind,
            JsonErrorKind::UnquotedKey
        );
    }

    #[test]
    fn locate_unterminated_and_unclosed() {
        assert_eq!(
            locate_json_error("{\"a\": \"x}")
                .expect("should locate")
                .kind,
            JsonErrorKind::UnterminatedString
        );
        assert_eq!(
            locate_json_error("{\"a\": 1").expect("should locate").kind,
            JsonErrorKind::UnclosedBrackets
        );
    }

    #[test]
    fn locate_duplicate_key_reports_detail() {
        let error = locate_json_error("{\"a\": 1, \"a\": 2}").expect("should locate");
        assert_eq!(error.kind, JsonErrorKind::DuplicateKey);
        assert_eq!(error.detail, "a");
    }

    #[test]
    fn locate_valid_json_returns_none() {
        assert!(locate_json_error("").is_none());
        assert!(locate_json_error("  ").is_none());
        assert!(locate_json_error("{\"a\": [1, 2, {\"b\": null}]}").is_none());
    }

    #[test]
    fn repair_trailing_comma_and_missing_comma() {
        let result = repair_json("{\"a\": 1,}");
        assert!(result.fixed);
        assert_eq!(result.text, "{\"a\": 1}");

        let result = repair_json("{\"a\": 1 \"b\": 2}");
        assert!(result.fixed);
        let value: Value = serde_json::from_str(&result.text).expect("repaired JSON");
        assert_eq!(value, serde_json::json!({"a": 1, "b": 2}));
    }

    #[test]
    fn repair_comments_and_constants() {
        let result = repair_json("// note\n{\"a\": True, \"b\": None}");
        assert!(result.fixed);
        assert_eq!(result.text.trim(), "{\"a\": true, \"b\": null}");
        assert!(
            result
                .actions
                .iter()
                .any(|action| action.kind == RepairActionKind::StripComment)
        );
    }

    #[test]
    fn repair_code_fence_and_ndjson() {
        let result = repair_json("```json\n{\"a\": 1}\n```");
        assert!(result.fixed);
        assert_eq!(result.text, "{\"a\": 1}");
        assert!(
            result
                .actions
                .iter()
                .any(|action| action.kind == RepairActionKind::StripFence)
        );

        let result = repair_json("{\"a\": 1}\n{\"b\": 2}");
        assert!(result.fixed);
        assert_eq!(result.text, "[{\"a\":1},{\"b\":2}]");
    }

    #[test]
    fn repair_unclosed_and_unbalanced() {
        let result = repair_json("{\"a\": [1, 2");
        assert!(result.fixed);
        assert_eq!(result.text, "{\"a\": [1, 2]}");

        let result = repair_json("[1, 2]]");
        assert!(result.fixed);
        assert_eq!(result.text, "[1, 2]");
    }

    #[test]
    fn repair_single_quotes_and_bare_keys() {
        let result = repair_json("{'a': 1}");
        assert!(result.fixed);
        assert_eq!(result.text, "{\"a\": 1}");

        let result = repair_json("{a: 1}");
        assert!(result.fixed);
        assert_eq!(result.text, "{\"a\": 1}");
    }

    #[test]
    fn repair_gives_up_on_ambiguous_error() {
        let result = repair_json("{\"a\": tru}");
        assert!(!result.fixed);
        assert_eq!(result.text, "{\"a\": tru}");
    }

    #[test]
    fn repair_bare_scalar_wraps() {
        let result = repair_json("hello");
        assert!(result.fixed);
        assert_eq!(result.text, "\"hello\"");
        assert!(
            result
                .actions
                .iter()
                .any(|action| action.kind == RepairActionKind::WrapBare)
        );
    }
}
