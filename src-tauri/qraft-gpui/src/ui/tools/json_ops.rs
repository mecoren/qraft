//! JSON 格式化器的纯函数辅助：智能解析、转义 / 去除转义、嵌套展开。
//!
//! 语义与 Tauri 侧 `src/tools/json-utils.ts`、`src/tools/json-nested.ts`
//! 对齐：转义结果带外层引号；去除转义接受「整段带引号」或裸转义文本；
//! 嵌套展开只展开「字符串叶子且解析为对象 / 数组」的节点，深度上限 10。

use std::cmp::Ordering;

use rand::seq::SliceRandom as _;
use serde_json::Value;

/// 展开嵌套时的最大递归深度，防止病态输入炸栈。
const MAX_EXPAND_DEPTH: usize = 10;

/// 判定「这段文本像被 JSON.stringify 转义过」的长度上限（字节）。
const ESCAPED_HINT_MAX_LEN: usize = 64 * 1024;

/// 智能解析：先按 JSON 解析；失败且看起来是转义字符串时，先去除转义再解析。
///
/// # Errors
/// 两种方式都解析失败时返回最后一次 `serde_json` 错误文本。
pub fn parse_smart(input: &str) -> Result<Value, String> {
    let trimmed = input.trim();
    match serde_json::from_str::<Value>(trimmed) {
        Ok(value) => Ok(value),
        Err(first_error) => {
            if !looks_like_escaped_json(trimmed) {
                return Err(first_error.to_string());
            }
            unescape_json_string(trimmed).and_then(|raw| {
                serde_json::from_str::<Value>(&raw).map_err(|error| error.to_string())
            })
        }
    }
}

/// 转义为 JSON 字符串字面量（含外层引号），等价于 `JSON.stringify(text)`。
pub fn escape_json_string(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| String::from("\"\""))
}

/// 去除一层 JSON 字符串转义：带外层引号时直接解析，否则补引号后再解析。
///
/// # Errors
/// 反向转义序列非法（如 `\x`、孤立代理项）时返回错误文本。
pub fn unescape_json_string(text: &str) -> Result<String, String> {
    let trimmed = text.trim();
    let candidate = if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2 {
        trimmed.to_string()
    } else {
        format!("\"{trimmed}\"")
    };
    serde_json::from_str::<String>(&candidate).map_err(|error| error.to_string())
}

/// 输入是否像一段被转义的 JSON 文本（用于展示「去除转义」提示入口）。
pub fn looks_like_escaped_json(input: &str) -> bool {
    let trimmed = input.trim();
    if trimmed.len() < 2 || trimmed.len() > ESCAPED_HINT_MAX_LEN {
        return false;
    }
    if !trimmed.starts_with('"') || !trimmed.ends_with('"') {
        return false;
    }
    if !contains_escape_sequence(trimmed) {
        return false;
    }
    serde_json::from_str::<String>(trimmed).is_ok()
}

const fn contains_escape_sequence(text: &str) -> bool {
    bytes_contain_escape(text.as_bytes())
}

const fn bytes_contain_escape(bytes: &[u8]) -> bool {
    let mut index = 0;
    while index + 1 < bytes.len() {
        if bytes[index] == b'\\' {
            match bytes[index + 1] {
                b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' | b'u' => return true,
                _ => {}
            }
        }
        index += 1;
    }
    false
}

/// 原地展开字符串叶子里的 JSON 文本，返回展开后的值与展开次数。
pub fn expand_nested_json(value: &Value) -> (Value, usize) {
    let mut count = 0;
    let expanded = expand_value(value, 0, &mut count);
    (expanded, count)
}

fn expand_value(value: &Value, depth: usize, count: &mut usize) -> Value {
    if depth >= MAX_EXPAND_DEPTH {
        return value.clone();
    }
    match value {
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| expand_value(item, depth + 1, count))
                .collect(),
        ),
        Value::Object(map) => {
            let mut expanded = serde_json::Map::with_capacity(map.len());
            for (key, item) in map {
                expanded.insert(key.clone(), expand_value(item, depth + 1, count));
            }
            Value::Object(expanded)
        }
        Value::String(text) => {
            let trimmed = text.trim();
            let looks_nested = (trimmed.starts_with('{') && trimmed.ends_with('}'))
                || (trimmed.starts_with('[') && trimmed.ends_with(']'));
            if !looks_nested {
                return value.clone();
            }
            match serde_json::from_str::<Value>(trimmed) {
                Ok(parsed @ (Value::Object(_) | Value::Array(_))) => {
                    *count += 1;
                    expand_value(&parsed, depth + 1, count)
                }
                _ => value.clone(),
            }
        }
        _ => value.clone(),
    }
}

/// 键排序模式，与 Tauri `JsonKeySortMode` 一一对应。
///
/// `Reverse` 与 `Random` 不是比较器：前者直接反转键序，后者做一次洗牌，
/// 因此 `descending` 对两者无意义（与前端语义一致）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortMode {
    /// 大小写敏感字典序（默认）。
    Alpha,
    /// 忽略大小写字典序；同序时回落到大小写敏感序。
    AlphaInsensitive,
    /// 自然排序：数字段按数值比较。
    Natural,
    /// 先按键长度，再按字典序。
    Length,
    /// 从键中提取十六进制数段并按数值比较；无数段的键排在后面。
    Hex,
    /// 反转当前键序（不比较）。
    Reverse,
    /// 随机洗牌（`descending` 忽略）。
    Random,
}

/// 自然排序分段：连续 ASCII 数字为一段，其余为一段。
fn natural_segments(text: &str) -> Vec<(bool, &str)> {
    let mut segments = Vec::new();
    let mut start = 0;
    let mut digits: Option<bool> = None;
    for (index, ch) in text.char_indices() {
        let is_digit = ch.is_ascii_digit();
        match digits {
            None => {
                digits = Some(is_digit);
                start = index;
            }
            Some(current) if current != is_digit => {
                segments.push((current, &text[start..index]));
                digits = Some(is_digit);
                start = index;
            }
            Some(_) => {}
        }
    }
    if let Some(current) = digits {
        segments.push((current, &text[start..]));
    }
    segments
}

/// 比较两段自然排序分段：同为数字段按数值，其余按字典序。
fn natural_compare(left: &str, right: &str) -> Ordering {
    let left_segments = natural_segments(left);
    let right_segments = natural_segments(right);
    let count = left_segments.len().min(right_segments.len());
    for index in 0..count {
        let (left_digits, left_text) = left_segments[index];
        let (right_digits, right_text) = right_segments[index];
        if left_text == right_text {
            continue;
        }
        if left_digits && right_digits {
            let left_value: i128 = left_text.parse().unwrap_or_default();
            let right_value: i128 = right_text.parse().unwrap_or_default();
            return match left_value.cmp(&right_value) {
                Ordering::Equal => left_text.len().cmp(&right_text.len()),
                other => other,
            };
        }
        return left_text.cmp(right_text);
    }
    left_segments.len().cmp(&right_segments.len())
}

/// 从键中提取首个十六进制数字串并解析为数值（语义对齐 Tauri `hexValueOf`）。
fn hex_value_of(key: &str) -> Option<u64> {
    let bytes = key.as_bytes();
    let is_hex = |byte: u8| byte.is_ascii_hexdigit();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'0'
            && index + 2 < bytes.len()
            && (bytes[index + 1] == b'x' || bytes[index + 1] == b'X')
            && is_hex(bytes[index + 2])
        {
            let mut end = index + 2;
            while end < bytes.len() && is_hex(bytes[end]) {
                end += 1;
            }
            let digits = std::str::from_utf8(&bytes[index + 2..end]).ok()?;
            return u64::from_str_radix(digits, 16).ok();
        }
        if is_hex(bytes[index]) && index + 1 < bytes.len() && is_hex(bytes[index + 1]) {
            let mut end = index + 1;
            while end < bytes.len() && is_hex(bytes[end]) {
                end += 1;
            }
            let digits = std::str::from_utf8(&bytes[index..end]).ok()?;
            return u64::from_str_radix(digits, 16).ok();
        }
        index += 1;
    }
    None
}

/// 单个键比较器（不含降序翻转；`Reverse` / `Random` 走单独分支）。
fn compare_keys(mode: SortMode, left: &str, right: &str) -> Ordering {
    match mode {
        SortMode::Alpha | SortMode::Reverse | SortMode::Random => left.cmp(right),
        SortMode::AlphaInsensitive => {
            let left_lower = left.to_lowercase();
            let right_lower = right.to_lowercase();
            left_lower.cmp(&right_lower).then_with(|| left.cmp(right))
        }
        SortMode::Natural => natural_compare(left, right).then_with(|| left.cmp(right)),
        SortMode::Length => left
            .chars()
            .count()
            .cmp(&right.chars().count())
            .then_with(|| left.cmp(right)),
        SortMode::Hex => match (hex_value_of(left), hex_value_of(right)) {
            (Some(left_value), Some(right_value)) if left_value != right_value => {
                left_value.cmp(&right_value)
            }
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            _ => left.cmp(right),
        },
    }
}

/// 按指定模式与方向递归排序对象键；数组顺序保持不变，元素内对象同样递归。
pub fn sort_json_keys_by(value: &Value, mode: SortMode, descending: bool) -> Value {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            match mode {
                SortMode::Reverse => keys.reverse(),
                SortMode::Random => keys.shuffle(&mut rand::thread_rng()),
                _ => keys.sort_by(|left, right| {
                    let ordering = compare_keys(mode, left, right);
                    if descending {
                        ordering.reverse()
                    } else {
                        ordering
                    }
                }),
            }
            let mut out = serde_json::Map::new();
            for key in keys {
                if let Some(child) = map.get(key) {
                    out.insert(key.clone(), sort_json_keys_by(child, mode, descending));
                }
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| sort_json_keys_by(item, mode, descending))
                .collect(),
        ),
        _ => value.clone(),
    }
}

/// 时间戳区间下限（秒，2001-09-09）。
const MIN_TIMESTAMP: i64 = 1_000_000_000;

/// 时间戳区间上限（毫秒，约 2286 年）。
const MAX_TIMESTAMP: i64 = 10_000_000_000_000;

/// 超过该值按毫秒解释，否则按秒。
const MILLIS_THRESHOLD: i64 = 1_000_000_000_000;

/// 判定 `YYYY-MM-DD[ T]HH:mm(:ss)?` 形态。
fn is_datetime_text(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() != 16 && bytes.len() != 19 {
        return false;
    }
    let digit_positions = [0, 1, 2, 3, 5, 6, 8, 9, 11, 12];
    if !digit_positions
        .iter()
        .all(|index| bytes.get(*index).is_some_and(u8::is_ascii_digit))
    {
        return false;
    }
    if bytes[4] != b'-' || bytes[7] != b'-' || bytes[13] != b':' {
        return false;
    }
    if bytes[10] != b' ' && bytes[10] != b'T' {
        return false;
    }
    if bytes.len() == 19
        && (bytes[16] != b':'
            || ![14, 15, 17, 18]
                .iter()
                .all(|index| bytes.get(*index).is_some_and(u8::is_ascii_digit)))
    {
        return false;
    }
    true
}

/// 判定 `YYYY-MM-DDT…` 的 ISO 8601 前缀。
fn has_iso_prefix(text: &str) -> bool {
    text.len() >= 16
        && text.as_bytes().get(4) == Some(&b'-')
        && text.as_bytes().get(7) == Some(&b'-')
        && text.as_bytes().get(10) == Some(&b'T')
        && text.as_bytes().get(13) == Some(&b':')
}

/// 纯数字字符串（10~13 位，可带负号）。
fn is_digit_timestamp(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    (10..=13).contains(&digits.len()) && digits.bytes().all(|byte| byte.is_ascii_digit())
}

/// 数值转毫秒；区间外返回 `None`（视为普通数字）。
const fn to_millis(value: i64) -> Option<i64> {
    let absolute = value.unsigned_abs();
    if absolute < MIN_TIMESTAMP.unsigned_abs() || absolute >= MAX_TIMESTAMP.unsigned_abs() {
        return None;
    }
    if absolute >= MILLIS_THRESHOLD.unsigned_abs() {
        Some(value)
    } else {
        value.checked_mul(1000)
    }
}

/// 本地时区 `YYYY-MM-DD HH:mm:ss`。
fn format_local(millis: i64) -> Option<String> {
    use chrono::{Local, TimeZone as _};
    let datetime = Local.timestamp_millis_opt(millis).single()?;
    Some(datetime.format("%Y-%m-%d %H:%M:%S").to_string())
}

/// 时间文本 → 毫秒；只认确凿形态，避免误转普通文本。
fn parse_datetime(text: &str) -> Option<i64> {
    use chrono::{Local, NaiveDateTime, TimeZone as _};
    let trimmed = text.trim();
    if is_datetime_text(trimmed) {
        let pattern = if trimmed.len() == 16 {
            "%Y-%m-%d %H:%M"
        } else if trimmed.as_bytes().get(10) == Some(&b'T') {
            "%Y-%m-%dT%H:%M:%S"
        } else {
            "%Y-%m-%d %H:%M:%S"
        };
        let naive = NaiveDateTime::parse_from_str(trimmed, pattern).ok()?;
        return Local
            .from_local_datetime(&naive)
            .earliest()
            .map(|value| value.timestamp_millis());
    }
    if has_iso_prefix(trimmed) {
        if let Ok(value) = chrono::DateTime::parse_from_rfc3339(trimmed) {
            return Some(value.timestamp_millis());
        }
        for pattern in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M"] {
            if let Ok(naive) = NaiveDateTime::parse_from_str(trimmed, pattern) {
                return Local
                    .from_local_datetime(&naive)
                    .earliest()
                    .map(|value| value.timestamp_millis());
            }
        }
    }
    None
}

/// 时间戳 → 可读时间（本地时区）；区间外数值与非时间文本原样保留。
pub fn timestamps_to_dates(value: &Value) -> (Value, usize) {
    let mut count = 0;
    let converted = convert_nodes(value, &mut count, &|leaf| match leaf {
        Value::Number(number) => number
            .as_i64()
            .and_then(to_millis)
            .and_then(format_local)
            .map(Value::String),
        Value::String(text) => {
            let trimmed = text.trim();
            if !is_digit_timestamp(trimmed) {
                return None;
            }
            trimmed
                .parse::<i64>()
                .ok()
                .and_then(to_millis)
                .and_then(format_local)
                .map(Value::String)
        }
        _ => None,
    });
    (converted, count)
}

/// 可读时间 → 毫秒时间戳；仅转换确凿时间形态。
pub fn dates_to_timestamps(value: &Value) -> (Value, usize) {
    let mut count = 0;
    let converted = convert_nodes(value, &mut count, &|leaf| match leaf {
        Value::String(text) => parse_datetime(text)
            .map(serde_json::Number::from)
            .map(Value::Number),
        _ => None,
    });
    (converted, count)
}

/// 递归搬运叶子：命中 `convert` 的叶子替换为新值并累加计数。
fn convert_nodes(
    value: &Value,
    count: &mut usize,
    convert: &dyn Fn(&Value) -> Option<Value>,
) -> Value {
    match value {
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| convert_nodes(item, count, convert))
                .collect(),
        ),
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (key, child) in map {
                out.insert(key.clone(), convert_nodes(child, count, convert));
            }
            Value::Object(out)
        }
        leaf => convert(leaf).map_or_else(
            || leaf.clone(),
            |converted| {
                *count += 1;
                converted
            },
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_wraps_and_quotes() {
        assert_eq!(escape_json_string("a\"b\n"), "\"a\\\"b\\n\"");
        assert_eq!(escape_json_string("纯文本"), "\"纯文本\"");
    }

    #[test]
    fn unescape_accepts_quoted_and_bare() {
        assert_eq!(
            unescape_json_string("\"a\\\"b\\n\""),
            Ok(String::from("a\"b\n"))
        );
        assert_eq!(unescape_json_string("a\\\"b"), Ok(String::from("a\"b")));
        assert!(unescape_json_string("\\x").is_err());
    }

    #[test]
    fn escaped_hint_detects_stringified_json() {
        let escaped = escape_json_string("{\n  \"a\": 1\n}");
        assert!(looks_like_escaped_json(&escaped));
        assert!(!looks_like_escaped_json("{\"a\": 1}"));
        assert!(!looks_like_escaped_json("\"plain\""));
    }

    #[test]
    fn expand_nested_unwraps_string_leaves() {
        let value = serde_json::json!({
            "payload": "{\"a\": [1, {\"b\": \"[2,3]\"}]}",
            "plain": "text",
            "n": 1
        });
        let (expanded, count) = expand_nested_json(&value);
        assert_eq!(count, 2);
        assert_eq!(expanded["payload"]["a"][0], 1);
        assert_eq!(expanded["payload"]["a"][1]["b"][1], 3);
        assert_eq!(expanded["plain"], "text");
    }

    #[test]
    fn expand_nested_counts_only_objects_and_arrays() {
        let value = serde_json::json!({"a": "{\"k\": 1}", "b": "\"quoted\"", "c": "42"});
        let (_, count) = expand_nested_json(&value);
        assert_eq!(count, 1);
    }

    #[test]
    fn parse_smart_handles_escaped_payload() {
        let escaped = escape_json_string("{\"a\": 1}");
        // 首轮 JSON.parse 成功时保持原样（与 Tauri parseSmart 一致），
        // 故转义串解析为字符串值而非对象。
        let value = parse_smart(&escaped).expect("escaped json parses");
        assert_eq!(value.as_str(), Some("{\"a\": 1}"));
        assert!(parse_smart("not json").is_err());
    }

    #[test]
    fn sort_alpha_and_descending() {
        let value = serde_json::json!({"b": 1, "a": 2, "c": {"d": 1, "c": 2}});
        let sorted = sort_json_keys_by(&value, SortMode::Alpha, false);
        let keys: Vec<&String> = sorted.as_object().expect("object").keys().collect();
        assert_eq!(keys, ["a", "b", "c"]);
        let descending = sort_json_keys_by(&value, SortMode::Alpha, true);
        let keys: Vec<&String> = descending.as_object().expect("object").keys().collect();
        assert_eq!(keys, ["c", "b", "a"]);
        assert_eq!(sorted["c"]["c"], 2);
    }

    #[test]
    fn sort_natural_orders_numbers() {
        let value = serde_json::json!({"item10": 1, "item2": 2, "item1": 3});
        let sorted = sort_json_keys_by(&value, SortMode::Natural, false);
        let keys: Vec<&String> = sorted.as_object().expect("object").keys().collect();
        assert_eq!(keys, ["item1", "item2", "item10"]);
    }

    #[test]
    fn sort_length_and_hex() {
        let value = serde_json::json!({"bbb": 1, "a": 2, "cc": 3});
        let sorted = sort_json_keys_by(&value, SortMode::Length, false);
        let keys: Vec<&String> = sorted.as_object().expect("object").keys().collect();
        assert_eq!(keys, ["a", "cc", "bbb"]);

        let value = serde_json::json!({"ff": 1, "0x10": 2, "name": 3, "0a": 4});
        let sorted = sort_json_keys_by(&value, SortMode::Hex, false);
        let keys: Vec<&String> = sorted.as_object().expect("object").keys().collect();
        assert_eq!(keys, ["0a", "0x10", "ff", "name"]);
    }

    #[test]
    fn sort_reverse_keeps_arrays() {
        let value = serde_json::json!({"a": [{"y": 1, "x": 2}], "b": 3});
        let sorted = sort_json_keys_by(&value, SortMode::Reverse, false);
        let keys: Vec<&String> = sorted.as_object().expect("object").keys().collect();
        assert_eq!(keys, ["b", "a"]);
        let item = sorted["a"][0].as_object().expect("object");
        let item_keys: Vec<&String> = item.keys().collect();
        assert_eq!(item_keys, ["x", "y"]);
    }

    #[test]
    fn timestamps_to_dates_converts_seconds_and_millis() {
        let value = serde_json::json!({
            "a": 1_700_000_000_i64,
            "b": "1700000000000",
            "c": 42,
            "d": "text"
        });
        let (converted, count) = timestamps_to_dates(&value);
        assert_eq!(count, 2);
        assert!(converted["a"].as_str().expect("date").starts_with("2023-"));
        assert!(converted["b"].as_str().expect("date").starts_with("2023-"));
        assert_eq!(converted["c"], 42);
        assert_eq!(converted["d"], "text");
    }

    #[test]
    fn dates_to_timestamps_ignores_plain_text() {
        let value = serde_json::json!({
            "a": "2023-11-14 22:13:20",
            "b": "2023-11-14",
            "c": 5,
            "d": "Mar 15 2020"
        });
        let (converted, count) = dates_to_timestamps(&value);
        assert_eq!(count, 1);
        let millis = converted["a"].as_i64().expect("timestamp");
        let (round_trip, _) = timestamps_to_dates(&Value::Number(millis.into()));
        assert_eq!(round_trip, "2023-11-14 22:13:20");
        assert_eq!(converted["b"], "2023-11-14");
        assert_eq!(converted["d"], "Mar 15 2020");
    }
}
