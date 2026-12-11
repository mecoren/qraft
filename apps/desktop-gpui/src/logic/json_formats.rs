//! JSON → 数据格式转换（YAML / XML / TOML / JSON5 / Properties / URL 参数 / CSV）。
//!
//! Tauri 侧由 `src/tools/json-formats.ts` 承担（YAML 走 `yaml` 包，其余自研），
//! 这里保持同语义，便于 JSON 格式化器「转换为」菜单与 Tauri 输出一致：
//! - YAML: 块式风格、2 空格缩进、数组项缩进在键下 2 空格（对齐 `yaml` 包默认输出）；
//!   键与字符串按 YAML 安全规则决定是否加双引号。
//! - XML: 与 `xmlToJson` 约定互逆（`@` 键 → 属性、`#text` → 文本），数组输出同名兄弟元素。
//! - TOML: 顶层标量在前，对象 → `[table]`，对象数组 → `[[array of tables]]`，标量数组行内。
//! - JSON5: 合法 ES5 标识符的键省略引号。
//! - Properties: 点号扁平化，标量数组逗号合并，对象数组按下标展开。
//! - URL 参数: form-urlencoded，嵌套点号路径，数组重复同名键。
//! - CSV: 根须为对象数组（与 Tauri 相同，不满足时返回 i18n 键由调用方翻译）。

use std::fmt::Write as _;

use crate::logic::json_csv::{Delimiter, json_to_csv};
use serde_json::Value;

/// 「转换为」菜单支持的目标数据格式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataFormat {
    Xml,
    Yaml,
    Toml,
    Json5,
    Properties,
    UrlParams,
    Csv,
}

/// 转换 JSON 值为目标格式；失败时返回 i18n 键（由 UI 层翻译后展示）。
pub fn convert(value: &Value, format: DataFormat) -> Result<String, String> {
    match format {
        DataFormat::Xml => Ok(json_to_xml(value)),
        DataFormat::Yaml => Ok(json_to_yaml(value)),
        DataFormat::Toml => json_to_toml(value)
            .ok_or_else(|| "tools.json_formatter.toml_root_not_object".to_string()),
        DataFormat::Json5 => Ok(to_json5(value)),
        DataFormat::Properties => json_to_properties(value)
            .ok_or_else(|| "tools.json_formatter.properties_root_not_object".to_string()),
        DataFormat::UrlParams => Ok(json_to_url_params(value)),
        DataFormat::Csv => json_to_csv_format(value),
    }
}

// ============================================================
// YAML
// ============================================================

/// 由 JSON 值生成 YAML 文本（块式，2 空格缩进）。
pub fn json_to_yaml(value: &Value) -> String {
    let mut out = String::new();
    match value {
        Value::Object(_) | Value::Array(_) => emit_yaml(value, 0, &mut out),
        _ => {
            out.push_str(&yaml_scalar(value));
            out.push('\n');
        }
    }
    out
}

fn emit_yaml(value: &Value, indent: usize, out: &mut String) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                push_indent(out, indent);
                out.push_str(&yaml_key(key));
                out.push(':');
                emit_yaml_entry(child, indent, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                emit_yaml_sequence_item(item, indent, out);
            }
        }
        _ => {
            push_indent(out, indent);
            out.push_str(&yaml_scalar(value));
            out.push('\n');
        }
    }
}

/// 映射条目在 `key:` 之后的续写；`indent` 为键所在缩进。
fn emit_yaml_entry(child: &Value, indent: usize, out: &mut String) {
    match child {
        Value::Object(map) if !map.is_empty() => {
            out.push('\n');
            emit_yaml(child, indent + 2, out);
        }
        Value::Array(items) if !items.is_empty() => {
            out.push('\n');
            emit_yaml(child, indent + 2, out);
        }
        Value::Object(_) => out.push_str(" {}\n"),
        Value::Array(_) => out.push_str(" []\n"),
        _ => {
            out.push(' ');
            out.push_str(&yaml_scalar(child));
            out.push('\n');
        }
    }
}

/// 序列项：标量写 `- v`；对象首个键写 `- k: v`、其余键缩进 2；嵌套结构另起行。
fn emit_yaml_sequence_item(item: &Value, indent: usize, out: &mut String) {
    push_indent(out, indent);
    out.push('-');
    match item {
        Value::Object(map) if !map.is_empty() => {
            out.push(' ');
            let mut first = true;
            for (key, child) in map {
                if first {
                    first = false;
                } else {
                    push_indent(out, indent + 2);
                }
                out.push_str(&yaml_key(key));
                out.push(':');
                emit_yaml_entry(child, indent + 2, out);
            }
        }
        Value::Object(_) => out.push_str(" {}\n"),
        Value::Array(items) if !items.is_empty() => {
            out.push('\n');
            emit_yaml(item, indent + 2, out);
        }
        Value::Array(_) => out.push_str(" []\n"),
        _ => {
            out.push(' ');
            out.push_str(&yaml_scalar(item));
            out.push('\n');
        }
    }
}

fn push_indent(out: &mut String, indent: usize) {
    for _ in 0..indent {
        out.push(' ');
    }
}

/// 标量文本：`null` / 布尔 / 数字（整数值浮点归一为整数，对齐 JS 数值语义）/ 字符串。
fn yaml_scalar(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => yaml_number(number),
        Value::String(text) => yaml_string(text),
        Value::Array(_) | Value::Object(_) => "[object]".to_string(),
    }
}

fn yaml_number(number: &serde_json::Number) -> String {
    if let Some(int) = number.as_i64() {
        return int.to_string();
    }
    if let Some(unsigned) = number.as_u64() {
        return unsigned.to_string();
    }
    match number.as_f64() {
        Some(float) if float.fract() == 0.0 && float.abs() < 1e15 => format!("{float:.0}"),
        Some(float) => format!("{float}"),
        None => number.to_string(),
    }
}

/// 键与字符串的引号策略：可能被 YAML 误读（布尔/null/数字）或含特殊开头/字符时加双引号。
fn yaml_string(text: &str) -> String {
    if yaml_needs_quotes(text) {
        serde_json::to_string(text).unwrap_or_default()
    } else {
        text.to_string()
    }
}

fn yaml_key(key: &str) -> String {
    yaml_string(key)
}

fn yaml_needs_quotes(text: &str) -> bool {
    if text.is_empty() {
        return true;
    }
    let lower = text.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "true" | "false" | "null" | "~" | "yes" | "no" | "on" | "off"
    ) {
        return true;
    }
    if text.parse::<f64>().is_ok() || text.parse::<i64>().is_ok() {
        return true;
    }
    let Some(first) = text.chars().next() else {
        return true;
    };
    if matches!(
        first,
        '-' | '?'
            | ':'
            | ','
            | '['
            | ']'
            | '{'
            | '}'
            | '#'
            | '&'
            | '*'
            | '!'
            | '|'
            | '>'
            | '\''
            | '"'
            | '%'
            | '@'
            | '`'
            | ' '
    ) {
        return true;
    }
    if text.ends_with(' ') || text.ends_with(':') {
        return true;
    }
    if text.contains(": ") || text.contains(" #") {
        return true;
    }
    text.chars().any(char::is_control)
}

// ============================================================
// XML
// ============================================================

fn escape_xml_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn escape_xml_attribute(text: &str) -> String {
    escape_xml_text(text).replace('"', "&quot;")
}

/// 键名清洗出合法 XML 标签名（非法字符 → `_`，数字/符号开头补前缀，空回退 `item`）。
fn xml_tag_name(key: &str) -> String {
    let cleaned: String = key
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '-') {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let starts_invalid = cleaned
        .chars()
        .next()
        .is_none_or(|ch| matches!(ch, '.' | '0'..='9' | '-'));
    if !starts_invalid {
        return cleaned;
    }
    let prefixed = format!("_{cleaned}");
    let trimmed = prefixed.trim_start_matches(['.', '_', '-']);
    if trimmed.is_empty() {
        "item".to_string()
    } else {
        format!("_{trimmed}")
    }
}

/// 值 → 文本（对齐 JS `String(value)`，空值输出空串）。
fn xml_text_of(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => yaml_number(number),
        other => other.to_string(),
    }
}

struct XmlEmitState {
    lines: Vec<String>,
    indent: usize,
}

fn emit_xml_element(state: &mut XmlEmitState, tag: &str, value: &Value) {
    let pad = "  ".repeat(state.indent);
    match value {
        Value::Null => state.lines.push(format!("{pad}<{tag}/>")),
        Value::String(_) | Value::Bool(_) | Value::Number(_) => {
            let text = escape_xml_text(&xml_text_of(value));
            state.lines.push(format!("{pad}<{tag}>{text}</{tag}>"));
        }
        Value::Array(items) => {
            for item in items {
                emit_xml_element(state, tag, item);
            }
        }
        Value::Object(map) => {
            let mut attributes = Vec::new();
            let mut children: Vec<(&String, &Value)> = Vec::new();
            let mut text_entry: Option<&Value> = None;
            for (key, child) in map {
                if let Some(name) = key.strip_prefix('@') {
                    attributes.push(format!(
                        " {}=\"{}\"",
                        xml_tag_name(name),
                        escape_xml_attribute(&xml_text_of(child))
                    ));
                } else if key == "#text" {
                    text_entry = Some(child);
                } else {
                    children.push((key, child));
                }
            }
            let attr_part = attributes.concat();
            let inner_text = text_entry
                .map(|entry| escape_xml_text(&xml_text_of(entry)))
                .unwrap_or_default();

            if children.is_empty() && inner_text.is_empty() {
                state.lines.push(format!("{pad}<{tag}{attr_part}/>"));
                return;
            }
            if children.is_empty() {
                state
                    .lines
                    .push(format!("{pad}<{tag}{attr_part}>{inner_text}</{tag}>"));
                return;
            }
            state.lines.push(format!("{pad}<{tag}{attr_part}>"));
            if !inner_text.is_empty() {
                state
                    .lines
                    .push(format!("{}{inner_text}", "  ".repeat(state.indent + 1)));
            }
            let child_indent = state.indent + 1;
            for (child_tag, child_value) in children {
                let mut child_state = XmlEmitState {
                    lines: std::mem::take(&mut state.lines),
                    indent: child_indent,
                };
                emit_xml_element(&mut child_state, &xml_tag_name(child_tag), child_value);
                state.lines = child_state.lines;
            }
            state.lines.push(format!("{pad}</{tag}>"));
        }
    }
}

/// 由 JSON 值生成 XML 文本（带声明头）。
///
/// 对象根逐键输出顶层元素；数组根包裹 `<root>`；标量/空对象根包裹 `<root>`。
pub fn json_to_xml(value: &Value) -> String {
    let mut state = XmlEmitState {
        lines: Vec::new(),
        indent: 0,
    };
    let non_empty_object = matches!(value, Value::Object(map) if !map.is_empty());
    if non_empty_object {
        if let Value::Object(map) = value {
            for (key, child) in map {
                emit_xml_element(&mut state, &xml_tag_name(key), child);
            }
        }
    } else if let Value::Array(items) = value {
        state.lines.push("<root>".to_string());
        let mut child_state = XmlEmitState {
            lines: std::mem::take(&mut state.lines),
            indent: 1,
        };
        for item in items {
            emit_xml_element(&mut child_state, "item", item);
        }
        state.lines = child_state.lines;
        state.lines.push("</root>".to_string());
    } else {
        let scalar = match value {
            Value::Null => Value::String(String::new()),
            other => other.clone(),
        };
        emit_xml_element(&mut state, "root", &scalar);
    }
    let mut lines = vec!["<?xml version=\"1.0\" encoding=\"UTF-8\"?>".to_string()];
    lines.extend(state.lines);
    lines.join("\n")
}

// ============================================================
// TOML
// ============================================================

/// TOML 裸键仅允许 `A-Za-z0-9_-`；其余加引号。
fn toml_key(key: &str) -> String {
    let plain = !key.is_empty()
        && key
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'));
    if plain {
        key.to_string()
    } else {
        serde_json::to_string(key).unwrap_or_default()
    }
}

fn toml_scalar(value: &Value) -> String {
    match value {
        Value::Null => "\"\"".to_string(),
        Value::String(text) => serde_json::to_string(text).unwrap_or_default(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => yaml_number(number),
        other => {
            let inner = other.to_string();
            serde_json::to_string(&inner).unwrap_or_default()
        }
    }
}

/// 行内数组（仅当元素全为标量）；含对象/数组返回 `None` 表示需展开。
fn toml_inline_array(value: &Value) -> Option<String> {
    let Value::Array(items) = value else {
        return None;
    };
    if items
        .iter()
        .any(|item| matches!(item, Value::Object(_) | Value::Array(_)))
    {
        return None;
    }
    let parts: Vec<String> = items.iter().map(toml_scalar).collect();
    Some(format!("[{}]", parts.join(", ")))
}

fn toml_entry_line(key: &str, value: &Value) -> String {
    let text = match value {
        Value::Array(_) => toml_inline_array(value).unwrap_or_default(),
        other => toml_scalar(other),
    };
    format!("{} = {}", toml_key(key), text)
}

fn emit_toml_table(lines: &mut Vec<String>, path: &[String], map: &serde_json::Map<String, Value>) {
    let header = if path.is_empty() {
        String::new()
    } else {
        let keys: Vec<String> = path.iter().map(|key| toml_key(key)).collect();
        format!("[{}]", keys.join("."))
    };
    let mut inline = Vec::new();
    let mut array_of_tables: Vec<(&String, &Vec<Value>)> = Vec::new();
    let mut tables: Vec<(&String, &serde_json::Map<String, Value>)> = Vec::new();
    for (key, value) in map {
        match value {
            Value::Object(child) => tables.push((key, child)),
            Value::Array(items) => {
                if toml_inline_array(value).is_some() {
                    inline.push((key, value));
                } else {
                    array_of_tables.push((key, items));
                }
            }
            _ => inline.push((key, value)),
        }
    }
    if !header.is_empty() {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.push(header);
    }
    for (key, value) in inline {
        lines.push(toml_entry_line(key, value));
    }
    for (key, items) in array_of_tables {
        let mut child_path = path.to_vec();
        child_path.push(key.clone());
        emit_toml_array_of_tables(lines, &child_path, items);
    }
    for (key, child) in tables {
        let mut child_path = path.to_vec();
        child_path.push(key.clone());
        emit_toml_table(lines, &child_path, child);
    }
}

fn emit_toml_array_of_tables(lines: &mut Vec<String>, path: &[String], items: &[Value]) {
    let keys: Vec<String> = path.iter().map(|key| toml_key(key)).collect();
    let header = format!("[[{}]]", keys.join("."));
    for item in items {
        let Value::Object(map) = item else {
            continue;
        };
        let mut inline = Vec::new();
        let mut array_of_tables: Vec<(&String, &Vec<Value>)> = Vec::new();
        let mut tables: Vec<(&String, &serde_json::Map<String, Value>)> = Vec::new();
        for (key, value) in map {
            match value {
                Value::Object(child) => tables.push((key, child)),
                Value::Array(children) => {
                    if toml_inline_array(value).is_some() {
                        inline.push((key, value));
                    } else {
                        array_of_tables.push((key, children));
                    }
                }
                _ => inline.push((key, value)),
            }
        }
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.push(header.clone());
        for (key, value) in inline {
            lines.push(toml_entry_line(key, value));
        }
        for (key, children) in array_of_tables {
            let mut child_path = path.to_vec();
            child_path.push(key.clone());
            emit_toml_array_of_tables(lines, &child_path, children);
        }
        for (key, child) in tables {
            let mut child_path = path.to_vec();
            child_path.push(key.clone());
            emit_toml_table(lines, &child_path, child);
        }
    }
}

/// 由 JSON 值生成 TOML；根不是对象时返回 `None`（调用方翻译根错误提示）。
pub fn json_to_toml(value: &Value) -> Option<String> {
    let Value::Object(map) = value else {
        return None;
    };
    let mut lines = Vec::new();
    emit_toml_table(&mut lines, &[], map);
    Some(lines.join("\n"))
}

// ============================================================
// JSON5
// ============================================================

/// 合法 ES5 标识符的键可省略引号。
fn json5_key(key: &str) -> String {
    let mut chars = key.chars();
    let valid = chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || matches!(first, '_' | '$'))
        && chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '$'));
    if valid {
        key.to_string()
    } else {
        serde_json::to_string(key).unwrap_or_default()
    }
}

fn json5_value(value: &Value, indent: usize) -> String {
    let pad = "  ".repeat(indent);
    let inner_pad = "  ".repeat(indent + 1);
    match value {
        Value::Null => "null".to_string(),
        Value::String(text) => serde_json::to_string(text).unwrap_or_default(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => yaml_number(number),
        Value::Array(items) => {
            if items.is_empty() {
                return "[]".to_string();
            }
            let body = items
                .iter()
                .map(|item| format!("{inner_pad}{}", json5_value(item, indent + 1)))
                .collect::<Vec<_>>()
                .join(",\n");
            format!("[\n{body}\n{pad}]")
        }
        Value::Object(map) => {
            if map.is_empty() {
                return "{}".to_string();
            }
            let body = map
                .iter()
                .map(|(key, child)| {
                    format!(
                        "{inner_pad}{}: {}",
                        json5_key(key),
                        json5_value(child, indent + 1)
                    )
                })
                .collect::<Vec<_>>()
                .join(",\n");
            format!("{{\n{body}\n{pad}}}")
        }
    }
}

/// 由 JSON 值生成 JSON5 文本（标识符键免引号）。
pub fn to_json5(value: &Value) -> String {
    json5_value(value, 0)
}

// ============================================================
// Properties
// ============================================================

fn escape_properties_key(key: &str) -> String {
    let mut out = String::with_capacity(key.len());
    for ch in key.chars() {
        if matches!(ch, '=' | ':' | '#' | '!' | '\\') || ch.is_whitespace() {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn escape_properties_value(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "")
}

fn flatten_properties(value: &Value, prefix: &str, out: &mut Vec<(String, String)>) {
    match value {
        Value::Object(map) => {
            if map.is_empty() {
                out.push((prefix.to_string(), String::new()));
                return;
            }
            for (key, child) in map {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                flatten_properties(child, &path, out);
            }
        }
        Value::Array(items) => {
            let all_scalar = items
                .iter()
                .all(|item| !matches!(item, Value::Object(_) | Value::Array(_)));
            if all_scalar {
                let joined: Vec<String> = items
                    .iter()
                    .map(|item| match item {
                        Value::Null => String::new(),
                        other => xml_text_of(other),
                    })
                    .collect();
                out.push((prefix.to_string(), joined.join(", ")));
                return;
            }
            for (index, child) in items.iter().enumerate() {
                let path = format!("{prefix}.{index}");
                flatten_properties(child, &path, out);
            }
        }
        _ => {
            let text = if matches!(value, Value::Null) {
                String::new()
            } else {
                escape_properties_value(&xml_text_of(value))
            };
            out.push((prefix.to_string(), text));
        }
    }
}

/// 由 JSON 值生成 `.properties` 文本；根不是对象时返回 `None`。
pub fn json_to_properties(value: &Value) -> Option<String> {
    let Value::Object(map) = value else {
        return None;
    };
    let mut entries = Vec::new();
    for (key, child) in map {
        flatten_properties(child, key, &mut entries);
    }
    if entries.is_empty() && !map.is_empty() {
        return Some(String::new());
    }
    Some(
        entries
            .iter()
            .map(|(key, value)| format!("{}={}", escape_properties_key(key), value))
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

// ============================================================
// URL 参数
// ============================================================

fn form_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        let keep = byte.is_ascii_alphanumeric() || matches!(byte, b'*' | b'-' | b'.' | b'_');
        if keep {
            out.push(byte as char);
        } else if byte == b' ' {
            out.push('+');
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

fn url_param_scalar(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        other => xml_text_of(other),
    }
}

fn walk_url_params(value: &Value, prefix: &str, out: &mut Vec<(String, String)>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                walk_url_params(child, &path, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                walk_url_params(item, prefix, out);
            }
        }
        scalar => out.push((prefix.to_string(), url_param_scalar(scalar))),
    }
}

/// 由 JSON 值生成 URL 查询字符串（form-urlencoded）。
pub fn json_to_url_params(value: &Value) -> String {
    let mut pairs = Vec::new();
    walk_url_params(value, "", &mut pairs);
    pairs
        .iter()
        .map(|(key, value)| format!("{}={}", form_encode(key), form_encode(value)))
        .collect::<Vec<_>>()
        .join("&")
}

// ============================================================
// CSV
// ============================================================

fn json_to_csv_format(value: &Value) -> Result<String, String> {
    let Value::Array(items) = value else {
        return Err("tools.json_formatter.csv_root_not_object_array".to_string());
    };
    if items.iter().any(|item| !item.is_object()) {
        return Err("tools.json_formatter.csv_root_not_object_array".to_string());
    }
    Ok(json_to_csv(items, Delimiter::Comma))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn yaml_serializes_scalars_arrays_and_objects() {
        let value = json!({"a": 1, "b": ["x", "y"], "c": {"d": true}});
        assert_eq!(
            json_to_yaml(&value),
            "a: 1\nb:\n  - x\n  - y\nc:\n  d: true\n"
        );
    }

    #[test]
    fn yaml_quotes_conflicting_scalars() {
        assert_eq!(json_to_yaml(&json!("1")), "\"1\"\n");
        assert_eq!(json_to_yaml(&json!("true")), "\"true\"\n");
        assert_eq!(json_to_yaml(&json!("plain text")), "plain text\n");
    }

    #[test]
    fn xml_converts_objects_arrays_and_scalars() {
        let xml = json_to_xml(&json!({
            "name": "qraft",
            "tags": ["a", "b"],
            "count": 2,
            "active": true
        }));
        assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
        assert!(xml.contains("<name>qraft</name>"));
        assert!(xml.contains("<tags>a</tags>"));
        assert!(xml.contains("<tags>b</tags>"));
        assert!(xml.contains("<count>2</count>"));
        assert!(xml.contains("<active>true</active>"));
    }

    #[test]
    fn xml_escapes_text_and_attributes() {
        let xml = json_to_xml(&json!({"note": "a<b & c"}));
        assert!(xml.contains("<note>a&lt;b &amp; c</note>"));
        let with_attr = json_to_xml(&json!({"el": {"@title": "say \"hi\" <now>", "v": 1}}));
        assert!(with_attr.contains("<el title=\"say &quot;hi&quot; &lt;now&gt;\">"));
    }

    #[test]
    fn xml_wraps_array_roots_and_self_closes_null() {
        let xml = json_to_xml(&json!([1, 2]));
        assert!(xml.contains("<root>"));
        assert!(xml.contains("<item>1</item>"));
        assert!(xml.trim_end().ends_with("</root>"));
        assert!(json_to_xml(&json!({"missing": null})).contains("<missing/>"));
    }

    #[test]
    fn toml_puts_scalars_before_tables() {
        let toml = json_to_toml(&json!({
            "title": "demo",
            "count": 3,
            "owner": {"name": "qraft", "active": true},
            "deep": {"inner": {"x": 1}}
        }))
        .unwrap();
        let lines: Vec<&str> = toml.lines().filter(|line| !line.is_empty()).collect();
        assert_eq!(lines[0], "title = \"demo\"");
        assert_eq!(lines[1], "count = 3");
        let owner = lines.iter().position(|line| *line == "[owner]").unwrap();
        let deep = lines
            .iter()
            .position(|line| *line == "[deep.inner]")
            .unwrap();
        assert!(owner < deep);
        assert!(toml.contains("name = \"qraft\""));
        assert!(toml.contains("x = 1"));
    }

    #[test]
    fn toml_expands_array_of_tables_and_inline_arrays() {
        let toml = json_to_toml(&json!({"name": "t", "products": [{"id": 1}, {"id": 2}]})).unwrap();
        assert_eq!(toml.lines().next(), Some("name = \"t\""));
        assert_eq!(toml.matches("[[products]]").count(), 2);
        let inline = json_to_toml(&json!({"ports": [8000, 8001], "my key": "v"})).unwrap();
        assert!(inline.contains("ports = [8000, 8001]"));
        assert!(inline.contains("\"my key\" = \"v\""));
    }

    #[test]
    fn toml_renders_null_and_rejects_non_object_root() {
        assert!(
            json_to_toml(&json!({"a": null}))
                .unwrap()
                .contains("a = \"\"")
        );
        assert!(json_to_toml(&json!([1])).is_none());
    }

    #[test]
    fn json5_unquotes_identifier_keys() {
        let text = to_json5(&json!({"name": "x", "odd-key": 1, "nested": {"ok": [1, 2]}}));
        assert!(text.contains("name: \"x\""));
        assert!(text.contains("\"odd-key\": 1"));
        assert!(text.contains("nested: {"));
        assert!(text.contains("ok: ["));
        assert_eq!(to_json5(&json!({})), "{}");
        assert_eq!(to_json5(&json!([])), "[]");
        assert_eq!(to_json5(&json!({"a": null})), "{\n  a: null\n}");
    }

    #[test]
    fn properties_flatten_arrays_and_escape() {
        let props =
            json_to_properties(&json!({"db": {"host": "localhost", "port": 5432}})).unwrap();
        assert!(props.contains("db.host=localhost"));
        assert!(props.contains("db.port=5432"));
        let mixed = json_to_properties(&json!({"tags": ["a", "b"], "items": [{"k": 1}]})).unwrap();
        assert!(mixed.contains("tags=a, b"));
        assert!(mixed.contains("items.0.k=1"));
        let escaped = json_to_properties(&json!({"my key=x": "line1\nline2"})).unwrap();
        assert!(escaped.contains("my\\ key\\=x=line1\\nline2"));
        assert!(json_to_properties(&json!("str")).is_none());
    }

    #[test]
    fn url_params_encode_flat_and_nested() {
        assert_eq!(
            json_to_url_params(&json!({"page": 1, "q": "hello world"})),
            "page=1&q=hello+world"
        );
        let nested = json_to_url_params(&json!({"filter": {"tag": ["a", "b"]}, "size": 10}));
        assert!(nested.contains("filter.tag=a&filter.tag=b"));
        assert!(nested.contains("size=10"));
        let encoded = json_to_url_params(&json!({"kw": "中文", "sym": "a&b"}));
        assert_eq!(encoded, "kw=%E4%B8%AD%E6%96%87&sym=a%26b");
        assert_eq!(json_to_url_params(&json!({"x": null})), "x=");
    }

    #[test]
    fn csv_requires_object_array_root() {
        let csv = json_to_csv_format(&json!([{"a": 1}, {"a": 2}])).unwrap();
        assert!(csv.starts_with("a\r\n"));
        assert!(json_to_csv_format(&json!({"a": 1})).is_err());
        assert!(json_to_csv_format(&json!([1, 2])).is_err());
    }

    #[test]
    fn convert_dispatches_by_format() {
        let value = json!({"a": 1});
        assert_eq!(convert(&value, DataFormat::Yaml).unwrap(), "a: 1\n");
        assert!(convert(&json!([1]), DataFormat::Toml).is_err());
        assert_eq!(
            convert(&json!({"a": "b"}), DataFormat::UrlParams).unwrap(),
            "a=b"
        );
    }
}
