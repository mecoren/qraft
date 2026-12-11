//! JSON ↔ CSV（RFC 4180 口径，与 TS `json-csv-utils.ts` 同语义）。

use serde_json::{Map, Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delimiter {
    Comma,
    Semicolon,
    Tab,
    Pipe,
}

impl Delimiter {
    pub const fn as_char(self) -> char {
        match self {
            Self::Comma => ',',
            Self::Semicolon => ';',
            Self::Tab => '\t',
            Self::Pipe => '|',
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "semicolon" => Self::Semicolon,
            "tab" => Self::Tab,
            "pipe" => Self::Pipe,
            _ => Self::Comma,
        }
    }
}

fn field(value: &Value, delimiter: char) -> String {
    let text = match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Object(_) | Value::Array(_) => serde_json::to_string(value).unwrap_or_default(),
        other => other.to_string(),
    };
    if text.contains(delimiter) || text.contains('"') || text.contains('\r') || text.contains('\n')
    {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}

/// 对象数组 → CSV；列取键并集，空数组返回空串。
pub fn json_to_csv(items: &[Value], delimiter: Delimiter) -> String {
    let delimiter = delimiter.as_char();
    let mut columns: Vec<String> = Vec::new();
    for item in items {
        if let Value::Object(map) = item {
            for key in map.keys() {
                if !columns.contains(key) {
                    columns.push(key.clone());
                }
            }
        }
    }
    if columns.is_empty() {
        return String::new();
    }
    let mut lines = Vec::with_capacity(items.len() + 1);
    lines.push(
        columns
            .iter()
            .map(|column| field(&Value::String(column.clone()), delimiter))
            .collect::<Vec<_>>()
            .join(&delimiter.to_string()),
    );
    for item in items {
        let map = item.as_object();
        let row = columns
            .iter()
            .map(|column| {
                map.and_then(|map| map.get(column))
                    .map_or_else(String::new, |value| field(value, delimiter))
            })
            .collect::<Vec<_>>()
            .join(&delimiter.to_string());
        lines.push(row);
    }
    lines.join("\r\n")
}

/// CSV → 二维字符串数组（状态机，过滤纯空行）。
pub fn rows(text: &str, delimiter: char) -> Vec<Vec<String>> {
    let chars: Vec<char> = text.chars().collect();
    let mut result = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut saw_anything = false;
    let mut index = 0;

    while index < chars.len() {
        let ch = chars[index];
        if in_quotes {
            if ch == '"' {
                if chars.get(index + 1) == Some(&'"') {
                    field.push('"');
                    index += 2;
                    continue;
                }
                in_quotes = false;
            } else {
                field.push(ch);
            }
        } else if ch == '"' && field.is_empty() {
            in_quotes = true;
            saw_anything = true;
        } else if ch == delimiter {
            row.push(std::mem::take(&mut field));
            saw_anything = true;
        } else if ch == '\n' || ch == '\r' {
            if ch == '\r' && chars.get(index + 1) == Some(&'\n') {
                index += 1;
            }
            row.push(std::mem::take(&mut field));
            result.push(std::mem::take(&mut row));
            saw_anything = false;
        } else {
            field.push(ch);
            saw_anything = true;
        }
        index += 1;
    }
    if !field.is_empty() || saw_anything || result.is_empty() {
        row.push(field);
        result.push(row);
    }
    result
        .into_iter()
        .filter(|row| !(row.len() == 1 && row[0].is_empty()))
        .collect()
}

/// 单单元格类型推断（整数/浮点/布尔/null）。
pub fn infer_scalar(text: &str) -> Value {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Value::String(String::new());
    }
    if trimmed == "true" {
        return Value::Bool(true);
    }
    if trimmed == "false" {
        return Value::Bool(false);
    }
    if trimmed == "null" {
        return Value::Null;
    }
    if (trimmed.starts_with('-') && trimmed.len() <= 16
        || !trimmed.starts_with('-') && trimmed.len() <= 15)
        && trimmed.parse::<i64>().is_ok()
    {
        return json!(trimmed.parse::<i64>().unwrap_or_default());
    }
    if let Ok(number) = trimmed.parse::<f64>()
        && trimmed.contains('.')
    {
        return json!(number);
    }
    Value::String(text.to_string())
}

/// CSV → JSON；`header=true` 输出对象数组，否则二维数组。
pub fn csv_to_json(text: &str, delimiter: Delimiter, header: bool, infer: bool) -> Value {
    let rows = rows(text, delimiter.as_char());
    if !header {
        return Value::Array(
            rows.into_iter()
                .map(|row| Value::Array(row.into_iter().map(Value::String).collect()))
                .collect(),
        );
    }
    if rows.is_empty() {
        return Value::Array(Vec::new());
    }
    let mut iter = rows.into_iter();
    let Some(head) = iter.next() else {
        return Value::Array(Vec::new());
    };
    let body = iter.map(|row| {
        let mut map = Map::new();
        for (index, key) in head.iter().enumerate() {
            let raw = row.get(index).map_or("", String::as_str);
            map.insert(
                key.clone(),
                if infer {
                    infer_scalar(raw)
                } else {
                    Value::String(raw.to_string())
                },
            );
        }
        Value::Object(map)
    });
    Value::Array(body.collect())
}

/// 深展平：嵌套对象递归为 dot path；数组/标量按值处理。
pub fn flatten(value: &Value, deep: bool) -> Value {
    let Value::Object(map) = value else {
        return json!({ "value": value });
    };
    let mut output = Map::new();
    walk(map, "", deep, &mut output);
    Value::Object(output)
}

fn walk(map: &Map<String, Value>, prefix: &str, deep: bool, output: &mut Map<String, Value>) {
    for (key, value) in map {
        let path = if prefix.is_empty() {
            key.clone()
        } else {
            format!("{prefix}.{key}")
        };
        if deep && let Value::Object(nested) = value {
            walk(nested, &path, deep, output);
        } else {
            output.insert(path, value.clone());
        }
    }
}

/// JSON 文本 → CSV 文本；支持对象或对象数组，按 `deep` 决定展平深度。
pub fn convert_json_to_csv(text: &str, delimiter: Delimiter, deep: bool) -> Result<String, String> {
    if text.trim().is_empty() {
        return Ok(String::new());
    }
    let parsed: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let items: Vec<Value> = match parsed {
        Value::Array(values) => values.iter().map(|value| flatten(value, deep)).collect(),
        other => vec![flatten(&other, deep)],
    };
    Ok(json_to_csv(&items, delimiter))
}

/// CSV 文本 → 美化 JSON 文本。
pub fn convert_csv_to_json(
    text: &str,
    delimiter: Delimiter,
    header: bool,
    infer: bool,
) -> Result<String, String> {
    if text.trim().is_empty() {
        return Ok(String::new());
    }
    let value = csv_to_json(text, delimiter, header, infer);
    serde_json::to_string_pretty(&value).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_to_csv_uses_key_union_and_crlf() {
        let items = vec![json!({"a": 1, "b": "x"}), json!({"b": "y", "c": null})];
        assert_eq!(
            json_to_csv(&items, Delimiter::Comma),
            "a,b,c\r\n1,x,\r\n,y,"
        );
        assert_eq!(json_to_csv(&[], Delimiter::Comma), "");
    }

    #[test]
    fn csv_roundtrips_quotes_and_delimiters() {
        let items = vec![json!({"a": "x;y", "b": 1})];
        let csv = json_to_csv(&items, Delimiter::Semicolon);
        assert!(csv.contains("\"x;y\""));
        let back = csv_to_json(&csv, Delimiter::Semicolon, true, false);
        assert_eq!(back[0]["a"], "x;y");
    }

    #[test]
    fn parses_rows_and_filters_empty_lines() {
        let parsed = csv_to_json("name,age\r\nli,18\r\nwang", Delimiter::Comma, true, false);
        assert_eq!(parsed[0]["age"], "18");
        assert_eq!(
            csv_to_json("1,2", Delimiter::Comma, false, false),
            json!([["1", "2"]])
        );
        assert_eq!(csv_to_json("", Delimiter::Comma, false, false), json!([]));
    }

    #[test]
    fn infers_scalars() {
        assert_eq!(infer_scalar("42"), json!(42));
        assert_eq!(infer_scalar("3.5"), json!(3.5));
        assert_eq!(infer_scalar("true"), json!(true));
        assert_eq!(infer_scalar("null"), Value::Null);
        assert_eq!(infer_scalar("hello"), json!("hello"));
    }

    #[test]

    fn flattens_nested_objects() {
        let value = json!({"a": {"b": 1}, "c": [1, 2]});
        assert_eq!(flatten(&value, true), json!({"a.b": 1, "c": [1, 2]}));
        assert_eq!(flatten(&value, false), json!({"a": {"b": 1}, "c": [1, 2]}));
    }

    #[test]
    fn converts_text_and_flattens_single_object() {
        let csv = convert_json_to_csv(r#"{"a":{"b":1}}"#, Delimiter::Comma, true).unwrap();
        assert_eq!(csv, "a.b\r\n1");
        let json = convert_csv_to_json("a,b\r\n1,2", Delimiter::Comma, true, true).unwrap();
        assert!(json.contains("\"a\": 1"));
    }
}
