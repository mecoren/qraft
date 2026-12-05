//! JSON 格式化器的纯函数辅助：智能解析、转义 / 去除转义、嵌套展开。
//!
//! 语义与 Tauri 侧 `src/tools/json-utils.ts`、`src/tools/json-nested.ts`
//! 对齐：转义结果带外层引号；去除转义接受「整段带引号」或裸转义文本；
//! 嵌套展开只展开「字符串叶子且解析为对象 / 数组」的节点，深度上限 10。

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
}
