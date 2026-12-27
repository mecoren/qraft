//! JSON 格式化器的纯函数辅助：智能解析、转义 / 去除转义、嵌套展开。
//!
//! 语义与 Tauri 侧 `src/tools/json-utils.ts`、`src/tools/json-nested.ts`
//! 对齐：转义结果带外层引号；去除转义接受「整段带引号」或裸转义文本；
//! 嵌套展开只展开「字符串叶子且解析为对象 / 数组」的节点，深度上限 10。

use std::cmp::Ordering;

use rand::seq::SliceRandom as _;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 展开嵌套时的最大递归深度，防止病态输入炸栈。
const MAX_EXPAND_DEPTH: usize = 10;

/// 判定「这段文本像被 JSON.stringify 转义过」的长度上限（字节）。
const ESCAPED_HINT_MAX_LEN: usize = 64 * 1024;

/// 嗅探到的输入格式（与 Tauri `InputFormatId` 的非 JSON 部分对齐）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InputFormat {
    Xml,
    UrlParams,
    Properties,
    Toml,
}

/// 输入格式提示：非严格 JSON 时返回可展示的格式名（Tauri 输入栏「识别为 …」）。
pub fn detected_format_label(input: &str) -> Option<&'static str> {
    let trimmed = input.trim();
    if trimmed.is_empty() || serde_json::from_str::<Value>(trimmed).is_ok() {
        return None;
    }
    match sniff_input_format(trimmed) {
        Some(InputFormat::Xml) => Some("XML"),
        Some(InputFormat::UrlParams) => Some("URL"),
        Some(InputFormat::Properties) => Some("Properties"),
        Some(InputFormat::Toml) => Some("TOML"),
        None if trimmed.starts_with('{') || trimmed.starts_with('[') => {
            parse_json5(trimmed).ok().map(|_| "JSON5")
        }
        None => {
            if parse_yaml(trimmed).is_ok() {
                Some("YAML")
            } else {
                parse_json5(trimmed).ok().map(|_| "JSON5")
            }
        }
    }
}

/// 是否为「JSON 输入」：XML / URL 参数 / Properties / TOML 视为其他格式，
/// 其余（含含 `{}` 的待修复 JSON5 形态）一律按 JSON 处理。
///
/// 与 Tauri `sniffInputFormat`（`isJsonLike = null | 'json'`）同口径：JSON 修复
/// 只对 JSON 语义的输入成立，其他格式的语法错误不归修复管。
#[must_use]
pub fn is_json_like(input: &str) -> bool {
    sniff_input_format(input).is_none()
}

/// 智能解析：任意支持格式（XML / YAML / TOML / JSON5 / Properties / URL 参数）
/// 自动转为 JSON 值；无法嗅探的按 JSON 解析，失败后回退 YAML / JSON5。
///
/// # Errors
/// 所有格式都解析失败时返回原始 JSON 错误，保证「破损 JSON」不会被静默吞掉。
pub fn parse_smart(input: &str) -> Result<Value, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Unexpected end of JSON input".to_string());
    }
    match sniff_input_format(trimmed) {
        Some(InputFormat::Xml) => return parse_xml_to_json(trimmed),
        Some(InputFormat::UrlParams) => return parse_url_params_to_json(trimmed),
        Some(InputFormat::Properties) => return parse_properties_to_json(trimmed),
        Some(InputFormat::Toml) => return parse_toml_to_json(trimmed),
        None => {}
    }

    match serde_json::from_str::<Value>(trimmed) {
        Ok(value) => Ok(value),
        Err(json_error) => {
            // 类 JSON 轮廓只回退 JSON5：YAML 的流式语法会把 `{bad json}`
            // 静默吞成映射。
            if trimmed.starts_with('{') || trimmed.starts_with('[') {
                return parse_json5(trimmed).map_err(|_| json_error.to_string());
            }
            if let Ok(value) = parse_yaml(trimmed) {
                return Ok(value);
            }
            if let Ok(value) = parse_json5(trimmed) {
                return Ok(value);
            }
            if looks_like_escaped_json(trimmed)
                && let Ok(raw) = unescape_json_string(trimmed)
                && let Ok(value) = serde_json::from_str::<Value>(&raw)
            {
                return Ok(value);
            }
            Err(json_error.to_string())
        }
    }
}

/// 轻量格式嗅探；特征不明确时返回 `None`（按 JSON 处理）。
fn sniff_input_format(text: &str) -> Option<InputFormat> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with('<') {
        return Some(InputFormat::Xml);
    }
    if trimmed.starts_with('?') || trimmed.starts_with('#') {
        return Some(InputFormat::UrlParams);
    }
    if !trimmed.chars().any(char::is_whitespace)
        && (trimmed.contains('=') || trimmed.contains('&'))
        && !trimmed.starts_with('[')
        && !trimmed.starts_with('{')
    {
        return Some(InputFormat::UrlParams);
    }

    // {} 结构符、YAML 文档符、锚点/引用/标签都不进入 Properties / TOML 判定。
    let has_structure = trimmed.contains('{')
        || trimmed.contains('}')
        || trimmed.lines().any(|line| {
            line.trim_start().starts_with("---") || line.trim_start().starts_with("...")
        })
        || has_yaml_anchor_token(trimmed);
    if has_structure {
        return None;
    }

    let normalized = trimmed.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized
        .split('\n')
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with('!'))
        .collect();
    if lines.is_empty() {
        return None;
    }
    if lines
        .iter()
        .any(|line| line.starts_with("- ") || *line == "-")
    {
        return None;
    }

    let has_table_header = lines.iter().any(|line| is_table_header(line));
    let has_toml_kv = lines.iter().any(|line| has_spaced_eq(line));
    if has_table_header || has_toml_kv {
        let is_toml = lines
            .iter()
            .all(|line| is_table_header(line) || has_unescaped(line, '='));
        return is_toml.then_some(InputFormat::Toml);
    }

    let every_has_separator = lines.iter().all(|line| {
        has_unescaped(line, '=')
            || has_unescaped(line, ':')
            || line.chars().any(|ch| ch == ' ' || ch == '\t')
    });
    if every_has_separator && lines.iter().any(|line| has_unescaped(line, '=')) {
        return Some(InputFormat::Properties);
    }
    None
}

/// `[&*!]\S* `（YAML 锚点/引用/标签）：符号后跟非空白与一个字面空格。
fn has_yaml_anchor_token(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    for (index, ch) in chars.iter().enumerate() {
        if !matches!(ch, '&' | '*' | '!') {
            continue;
        }
        let mut end = index + 1;
        while end < chars.len() && !chars[end].is_whitespace() {
            end += 1;
        }
        if end < chars.len() && chars[end] == ' ' {
            return true;
        }
    }
    false
}

/// 行内是否存在未被反斜杠转义的指定字符。
fn has_unescaped(line: &str, needle: char) -> bool {
    let mut previous = '\0';
    for ch in line.chars() {
        if ch == needle && previous != '\\' {
            return true;
        }
        previous = ch;
    }
    false
}

/// TOML 惯例键值行：`key = value`（`=` 两侧留空）。
fn has_spaced_eq(line: &str) -> bool {
    let chars: Vec<char> = line.chars().collect();
    if chars.len() < 3 {
        return false;
    }
    for index in 0..=chars.len() - 3 {
        if chars[index] != ' ' || chars[index + 1] != '=' || chars[index + 2] != ' ' {
            continue;
        }
        if index == 0 {
            return true;
        }
        let previous = chars[index - 1];
        if previous != '\\' && !previous.is_whitespace() {
            return true;
        }
    }
    false
}

/// `[table]` / `[[array of tables]]` 头。
fn is_table_header(line: &str) -> bool {
    if let Some(inner) = line
        .strip_prefix("[[")
        .and_then(|rest| rest.strip_suffix("]]"))
    {
        return !inner.is_empty();
    }
    if let Some(inner) = line
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    {
        return !inner.is_empty();
    }
    false
}

/// XML → JSON：根元素作为键，属性以 `@` 前缀，文本为 `#text`。
fn parse_xml_to_json(input: &str) -> Result<Value, String> {
    use quick_xml::events::Event;

    let mut reader = quick_xml::Reader::from_str(input);
    let mut stack: Vec<XmlNode> = Vec::new();
    let mut root: Option<XmlNode> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(start)) => {
                stack.push(xml_node(&reader, &start)?);
            }
            Ok(Event::Empty(start)) => {
                let node = xml_node(&reader, &start)?;
                append_xml_node(&mut stack, &mut root, node)?;
            }
            Ok(Event::End(_)) => {
                let Some(node) = stack.pop() else {
                    return Err("XML parse failed: unmatched closing tag".to_string());
                };
                append_xml_node(&mut stack, &mut root, node)?;
            }
            Ok(Event::Text(text)) => {
                let decoded = text.decode().map_err(|error| error.to_string())?;
                let unescaped =
                    quick_xml::escape::unescape(&decoded).map_err(|error| error.to_string())?;
                if let Some(node) = stack.last_mut() {
                    node.text.push_str(&unescaped);
                }
            }
            Ok(Event::CData(data)) => {
                let decoded = String::from_utf8_lossy(&data);
                if let Some(node) = stack.last_mut() {
                    node.text.push_str(&decoded);
                }
            }
            Ok(Event::GeneralRef(reference)) => {
                if let Some(node) = stack.last_mut() {
                    let name = reference.decode().map_err(|error| error.to_string())?;
                    node.text.push_str(&resolve_xml_reference(&name));
                }
            }
            Ok(Event::Decl(_) | Event::Comment(_) | Event::PI(_) | Event::DocType(_)) => {}
            Ok(Event::Eof) => break,
            Err(error) => return Err(error.to_string()),
        }
    }

    if !stack.is_empty() {
        return Err("XML parse failed: unclosed element".to_string());
    }
    let root = root.ok_or_else(|| "XML parse failed".to_string())?;
    let mut object = serde_json::Map::new();
    object.insert(root.name.clone(), xml_node_to_json(root));
    Ok(Value::Object(object))
}

struct XmlNode {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<Self>,
    text: String,
}

fn xml_node(
    reader: &quick_xml::Reader<&[u8]>,
    start: &quick_xml::events::BytesStart<'_>,
) -> Result<XmlNode, String> {
    let name = String::from_utf8_lossy(start.name().as_ref()).into_owned();
    let mut attributes = Vec::new();
    for attribute in start.attributes() {
        let attribute = attribute.map_err(|error| error.to_string())?;
        let key = String::from_utf8_lossy(attribute.key.as_ref()).into_owned();
        let value = attribute
            .decode_and_unescape_value(reader.decoder())
            .map_err(|error| error.to_string())?
            .into_owned();
        attributes.push((key, value));
    }
    Ok(XmlNode {
        name,
        attributes,
        children: Vec::new(),
        text: String::new(),
    })
}

fn append_xml_node(
    stack: &mut [XmlNode],
    root: &mut Option<XmlNode>,
    node: XmlNode,
) -> Result<(), String> {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(node);
        return Ok(());
    }
    if root.is_some() {
        return Err("XML parse failed: multiple root elements".to_string());
    }
    *root = Some(node);
    Ok(())
}

fn resolve_xml_reference(name: &str) -> String {
    if let Some(hex) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
        return u32::from_str_radix(hex, 16)
            .ok()
            .and_then(char::from_u32)
            .map_or_else(|| format!("&{name};"), String::from);
    }
    if let Some(decimal) = name.strip_prefix('#') {
        return decimal
            .parse::<u32>()
            .ok()
            .and_then(char::from_u32)
            .map_or_else(|| format!("&{name};"), String::from);
    }
    quick_xml::escape::resolve_predefined_entity(name)
        .map_or_else(|| format!("&{name};"), ToString::to_string)
}

fn xml_node_to_json(node: XmlNode) -> Value {
    let text = node.text.trim().to_string();
    let mut object = serde_json::Map::new();
    for (key, value) in node.attributes {
        object.insert(format!("@{key}"), Value::String(value));
    }
    if node.children.is_empty() {
        if object.is_empty() {
            return Value::String(text);
        }
        if !text.is_empty() {
            object.insert("#text".to_string(), Value::String(text));
        }
        return Value::Object(object);
    }
    for child in node.children {
        let name = child.name.clone();
        let converted = xml_node_to_json(child);
        match object.get_mut(&name) {
            None => {
                object.insert(name, converted);
            }
            Some(Value::Array(items)) => items.push(converted),
            Some(existing) => {
                let first = std::mem::replace(existing, Value::Null);
                *existing = Value::Array(vec![first, converted]);
            }
        }
    }
    if !text.is_empty() {
        object.insert("#text".to_string(), Value::String(text));
    }
    Value::Object(object)
}

/// YAML → JSON；多文档按数组返回，空文档为 null。
fn parse_yaml(input: &str) -> Result<Value, String> {
    let mut documents = Vec::new();
    for document in serde_yaml::Deserializer::from_str(input) {
        let value = serde_yaml::Value::deserialize(document).map_err(|error| error.to_string())?;
        documents.push(yaml_to_json(value)?);
    }
    if documents.len() <= 1 {
        Ok(documents.pop().unwrap_or(Value::Null))
    } else {
        Ok(Value::Array(documents))
    }
}

#[allow(clippy::option_if_let_else)] // 先 i64 再 u64 再 f64 的保真顺序比链式 map_or_else 更直观
fn yaml_to_json(value: serde_yaml::Value) -> Result<Value, String> {
    Ok(match value {
        serde_yaml::Value::Null => Value::Null,
        serde_yaml::Value::Bool(value) => Value::Bool(value),
        serde_yaml::Value::Number(number) => {
            if let Some(value) = number.as_i64() {
                Value::Number(value.into())
            } else if let Some(value) = number.as_u64() {
                Value::Number(value.into())
            } else {
                number
                    .as_f64()
                    .and_then(serde_json::Number::from_f64)
                    .map_or(Value::Null, Value::Number)
            }
        }
        serde_yaml::Value::String(value) => Value::String(value),
        serde_yaml::Value::Sequence(items) => Value::Array(
            items
                .into_iter()
                .map(yaml_to_json)
                .collect::<Result<Vec<_>, _>>()?,
        ),
        serde_yaml::Value::Mapping(mapping) => {
            let mut object = serde_json::Map::new();
            for (key, value) in mapping {
                object.insert(yaml_key_to_string(key)?, yaml_to_json(value)?);
            }
            Value::Object(object)
        }
        serde_yaml::Value::Tagged(tagged) => yaml_to_json(tagged.value)?,
    })
}

fn yaml_key_to_string(value: serde_yaml::Value) -> Result<String, String> {
    Ok(match value {
        serde_yaml::Value::String(value) => value,
        serde_yaml::Value::Bool(value) => value.to_string(),
        serde_yaml::Value::Number(value) => value.to_string(),
        serde_yaml::Value::Null => "null".to_string(),
        other => serde_yaml::to_string(&other)
            .map_err(|error| error.to_string())?
            .trim()
            .to_string(),
    })
}

/// TOML → JSON；日期时间按 RFC 3339 字符串输出。
fn parse_toml_to_json(input: &str) -> Result<Value, String> {
    let value: toml::Value = toml::from_str(input).map_err(|error| error.to_string())?;
    Ok(toml_to_json(&value))
}

fn toml_to_json(value: &toml::Value) -> Value {
    match value {
        toml::Value::String(value) => Value::String(value.clone()),
        toml::Value::Integer(value) => Value::Number((*value).into()),
        toml::Value::Float(value) => {
            serde_json::Number::from_f64(*value).map_or(Value::Null, Value::Number)
        }
        toml::Value::Boolean(value) => Value::Bool(*value),
        toml::Value::Datetime(value) => Value::String(value.to_string()),
        toml::Value::Array(items) => Value::Array(items.iter().map(toml_to_json).collect()),
        toml::Value::Table(table) => Value::Object(
            table
                .iter()
                .map(|(key, value)| (key.clone(), toml_to_json(value)))
                .collect(),
        ),
    }
}

/// JSON5 → JSON 的轻量递归下降解析器（非 eval）。
fn parse_json5(input: &str) -> Result<Value, String> {
    let mut parser = Json5Parser {
        chars: input.chars().collect(),
        pos: 0,
    };
    let value = parser.parse_value()?;
    parser.skip_whitespace()?;
    if parser.pos < parser.chars.len() {
        return Err(format!(
            "JSON5: unexpected trailing content at offset {}",
            parser.pos
        ));
    }
    Ok(value)
}

struct Json5Parser {
    chars: Vec<char>,
    pos: usize,
}

impl Json5Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += 1;
        Some(ch)
    }

    fn skip_whitespace(&mut self) -> Result<(), String> {
        loop {
            match self.peek() {
                Some(' ' | '\t' | '\n' | '\r') => self.pos += 1,
                Some('/') if self.peek_at(1) == Some('/') => {
                    self.pos += 2;
                    while let Some(ch) = self.bump() {
                        if ch == '\n' {
                            break;
                        }
                    }
                }
                Some('/') if self.peek_at(1) == Some('*') => {
                    self.pos += 2;
                    let mut closed = false;
                    while let Some(ch) = self.bump() {
                        if ch == '*' && self.peek() == Some('/') {
                            self.pos += 1;
                            closed = true;
                            break;
                        }
                    }
                    if !closed {
                        return Err("JSON5: unterminated comment".to_string());
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    fn parse_value(&mut self) -> Result<Value, String> {
        self.skip_whitespace()?;
        let Some(ch) = self.peek() else {
            return Err("JSON5: unexpected end of input".to_string());
        };
        match ch {
            '"' | '\'' => Ok(Value::String(self.parse_string(ch)?)),
            '[' => self.parse_array(),
            '{' => self.parse_object(),
            _ => self.parse_literal_or_number(),
        }
    }

    fn parse_string(&mut self, quote: char) -> Result<String, String> {
        self.pos += 1;
        let mut output = String::new();
        while let Some(ch) = self.bump() {
            if ch == quote {
                return Ok(output);
            }
            if ch == '\n' {
                output.push('\n');
                continue;
            }
            if ch != '\\' {
                output.push(ch);
                continue;
            }
            let Some(escaped) = self.bump() else {
                return Err("JSON5: unterminated escape".to_string());
            };
            match escaped {
                'n' | '\n' => output.push('\n'),
                't' => output.push('\t'),
                'r' => output.push('\r'),
                'b' => output.push('\u{0008}'),
                'f' => output.push('\u{000C}'),
                'v' => output.push('\u{000B}'),
                '0' => output.push('\0'),
                '\r' => {
                    if self.peek() == Some('\n') {
                        self.pos += 1;
                    }
                    output.push('\r');
                }
                'x' => {
                    let code = self.parse_hex(2)?;
                    output.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                }
                'u' => output.push(self.parse_unicode_escape()?),
                other => output.push(other),
            }
        }
        Err("JSON5: unterminated string".to_string())
    }

    fn parse_hex(&mut self, digits: usize) -> Result<u32, String> {
        let mut value = 0u32;
        for _ in 0..digits {
            let Some(ch) = self.bump() else {
                return Err("JSON5: invalid hex escape".to_string());
            };
            let Some(digit) = ch.to_digit(16) else {
                return Err("JSON5: invalid hex escape".to_string());
            };
            value = value * 16 + digit;
        }
        Ok(value)
    }

    fn parse_unicode_escape(&mut self) -> Result<char, String> {
        if self.peek() == Some('{') {
            self.pos += 1;
            let mut value = 0u32;
            let mut digits = 0usize;
            while let Some(ch) = self.bump() {
                if ch == '}' {
                    if digits == 0 {
                        return Err("JSON5: invalid \\u{...} escape".to_string());
                    }
                    return char::from_u32(value)
                        .ok_or_else(|| "JSON5: invalid code point".to_string());
                }
                let Some(digit) = ch.to_digit(16) else {
                    return Err("JSON5: invalid \\u{...} escape".to_string());
                };
                value = value.saturating_mul(16).saturating_add(digit);
                digits += 1;
            }
            return Err("JSON5: invalid \\u{...} escape".to_string());
        }
        let first = self.parse_hex(4)?;
        // 代理对：\uD83D\uDE00 → 单个码点。
        if (0xD800..=0xDBFF).contains(&first)
            && self.peek() == Some('\\')
            && self.peek_at(1) == Some('u')
        {
            let saved = self.pos;
            self.pos += 2;
            if let Ok(second) = self.parse_hex(4)
                && (0xDC00..=0xDFFF).contains(&second)
            {
                let code = 0x1_0000 + ((first - 0xD800) << 10) + (second - 0xDC00);
                return char::from_u32(code)
                    .ok_or_else(|| "JSON5: invalid surrogate pair".to_string());
            }
            self.pos = saved;
        }
        char::from_u32(first).ok_or_else(|| "JSON5: invalid \\u escape".to_string())
    }

    fn parse_array(&mut self) -> Result<Value, String> {
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_whitespace()?;
        if self.peek() == Some(']') {
            self.pos += 1;
            return Ok(Value::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_whitespace()?;
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                    self.skip_whitespace()?;
                    if self.peek() == Some(']') {
                        self.pos += 1;
                        return Ok(Value::Array(items));
                    }
                }
                Some(']') => {
                    self.pos += 1;
                    return Ok(Value::Array(items));
                }
                _ => return Err("JSON5: invalid array".to_string()),
            }
        }
    }

    fn parse_object(&mut self) -> Result<Value, String> {
        self.pos += 1;
        let mut object = serde_json::Map::new();
        self.skip_whitespace()?;
        if self.peek() == Some('}') {
            self.pos += 1;
            return Ok(Value::Object(object));
        }
        loop {
            self.skip_whitespace()?;
            let key = match self.peek() {
                Some(quote @ ('"' | '\'')) => self.parse_string(quote)?,
                Some(ch) if is_json5_id_start(ch) => {
                    let start = self.pos;
                    self.pos += 1;
                    while self.peek().is_some_and(is_json5_id_continue) {
                        self.pos += 1;
                    }
                    self.chars[start..self.pos].iter().collect()
                }
                _ => return Err("JSON5: invalid object key".to_string()),
            };
            self.skip_whitespace()?;
            if self.bump() != Some(':') {
                return Err("JSON5: expected ':'".to_string());
            }
            object.insert(key, self.parse_value()?);
            self.skip_whitespace()?;
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                    self.skip_whitespace()?;
                    if self.peek() == Some('}') {
                        self.pos += 1;
                        return Ok(Value::Object(object));
                    }
                }
                Some('}') => {
                    self.pos += 1;
                    return Ok(Value::Object(object));
                }
                _ => return Err("JSON5: invalid object".to_string()),
            }
        }
    }

    /// 零分配判断当前位置是否以 ASCII 字面量开头（避免为每个字面量复制余下全文）。
    fn starts_with_ascii(&self, token: &str) -> bool {
        let bytes = token.as_bytes();
        let Some(slice) = self.chars.get(self.pos..self.pos + bytes.len()) else {
            return false;
        };
        slice
            .iter()
            .zip(bytes)
            .all(|(ch, byte)| *ch == char::from(*byte))
    }

    fn parse_literal_or_number(&mut self) -> Result<Value, String> {
        for (token, value) in [
            ("Infinity", Value::Null),
            ("NaN", Value::Null),
            ("-Infinity", Value::Null),
            ("-NaN", Value::Null),
            ("true", Value::Bool(true)),
            ("false", Value::Bool(false)),
            ("null", Value::Null),
        ] {
            if self.starts_with_ascii(token) {
                self.pos += token.len();
                return Ok(value);
            }
        }
        self.parse_number()
    }

    #[allow(clippy::cast_precision_loss)] // 超出 i64 的十六进制字面量按 JS Number 语义降精度
    fn parse_number(&mut self) -> Result<Value, String> {
        let start = self.pos;
        if matches!(self.peek(), Some('+' | '-')) {
            self.pos += 1;
        }
        let mut is_hex = false;
        if self.peek() == Some('0') && matches!(self.peek_at(1), Some('x' | 'X')) {
            is_hex = true;
            self.pos += 2;
            let digits_start = self.pos;
            while self.peek().is_some_and(|ch| ch.is_ascii_hexdigit()) {
                self.pos += 1;
            }
            if self.pos == digits_start {
                self.pos = start;
                return Err("JSON5: invalid number".to_string());
            }
        } else {
            let mut has_digits = false;
            while self.peek().is_some_and(|ch| ch.is_ascii_digit()) {
                self.pos += 1;
                has_digits = true;
            }
            if self.peek() == Some('.') {
                self.pos += 1;
                while self.peek().is_some_and(|ch| ch.is_ascii_digit()) {
                    self.pos += 1;
                    has_digits = true;
                }
            }
            if !has_digits {
                self.pos = start;
                return Err("JSON5: invalid number".to_string());
            }
            if matches!(self.peek(), Some('e' | 'E')) {
                let exponent_start = self.pos;
                self.pos += 1;
                if matches!(self.peek(), Some('+' | '-')) {
                    self.pos += 1;
                }
                let digits_start = self.pos;
                while self.peek().is_some_and(|ch| ch.is_ascii_digit()) {
                    self.pos += 1;
                }
                if self.pos == digits_start {
                    self.pos = exponent_start;
                    return Err("JSON5: invalid number".to_string());
                }
            }
        }
        if self.peek().is_some_and(is_json5_id_continue) {
            return Err("JSON5: invalid number".to_string());
        }
        let token: String = self.chars[start..self.pos].iter().collect();
        if is_hex {
            let unsigned = token
                .strip_prefix('-')
                .or_else(|| token.strip_prefix('+'))
                .unwrap_or(&token);
            let digits = unsigned
                .strip_prefix("0x")
                .or_else(|| unsigned.strip_prefix("0X"))
                .unwrap_or(unsigned);
            let magnitude = u64::from_str_radix(digits, 16).map_err(|error| error.to_string())?;
            if let Ok(magnitude) = i64::try_from(magnitude) {
                let value = if token.starts_with('-') {
                    -magnitude
                } else {
                    magnitude
                };
                return Ok(Value::Number(value.into()));
            }
            let value = if token.starts_with('-') {
                -(magnitude as f64)
            } else {
                magnitude as f64
            };
            return Ok(serde_json::Number::from_f64(value).map_or(Value::Null, Value::Number));
        }
        let integer = !token.contains('.') && !token.contains('e') && !token.contains('E');
        if integer && let Ok(value) = token.parse::<i64>() {
            return Ok(Value::Number(value.into()));
        }
        let value = token.parse::<f64>().map_err(|error| error.to_string())?;
        Ok(serde_json::Number::from_f64(value).map_or(Value::Null, Value::Number))
    }
}

const fn is_json5_id_start(ch: char) -> bool {
    let code = ch as u32;
    matches!(
        code,
        0x41..=0x5A
            | 0x61..=0x7A
            | 0x24
            | 0x5F
            | 0xC0..=0x2FF
            | 0x370..=0x1FFF
            | 0x3040..=0xD7FF
            | 0xF900..=0xFDCF
            | 0xFDF0..=0xFFFD
    )
}

const fn is_json5_id_continue(ch: char) -> bool {
    let code = ch as u32;
    matches!(code, 0x30..=0x39 | 0x300..=0x36F | 0x203F..=0x2040) || is_json5_id_start(ch)
}

/// Properties → JSON：`=` / `:` / 空白分隔，支持续行、转义与点号嵌套。
fn parse_properties_to_json(input: &str) -> Result<Value, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let physical: Vec<&str> = normalized.split('\n').collect();
    let mut entries: Vec<(String, String)> = Vec::new();
    let mut index = 0usize;
    while index < physical.len() {
        let mut raw = physical[index].to_string();
        index += 1;
        while has_line_continuation(&raw) && index < physical.len() {
            raw.pop();
            raw.push_str(physical[index].trim_start_matches([' ', '\t']));
            index += 1;
        }
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        let Some((key, value)) = split_property_entry(line) else {
            continue;
        };
        let key = key.trim();
        if key.is_empty() {
            continue;
        }
        entries.push((key.to_string(), unescape_properties(value.trim())));
    }
    if entries.is_empty() {
        return Err("properties: no entries found".to_string());
    }
    let mut result = serde_json::Map::new();
    for (key, value) in entries {
        let path = split_properties_path(&key);
        insert_nested_property(&mut result, &path, Value::String(value));
    }
    Ok(Value::Object(result))
}

fn has_line_continuation(line: &str) -> bool {
    if !line.ends_with('\\') {
        return false;
    }
    let mut chars = line.chars().rev();
    chars.next();
    chars.next().is_none_or(|previous| previous != '\\')
}

fn split_property_entry(line: &str) -> Option<(&str, &str)> {
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    for (position, (byte, ch)) in chars.iter().enumerate() {
        if (*ch == '=' || *ch == ':') && (position == 0 || chars[position - 1].1 != '\\') {
            let separator = *byte + ch.len_utf8();
            return Some((&line[..*byte], &line[separator..]));
        }
    }
    for (position, (byte, ch)) in chars.iter().enumerate() {
        if (*ch == ' ' || *ch == '\t') && (position == 0 || chars[position - 1].1 != '\\') {
            let mut end = *byte;
            while end < line.len() && line.as_bytes()[end].is_ascii_whitespace() {
                end += 1;
            }
            return Some((&line[..*byte], &line[end..]));
        }
    }
    None
}

fn unescape_properties(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut output = String::new();
    let mut index = 0usize;
    while index < chars.len() {
        let ch = chars[index];
        if ch != '\\' || index + 1 >= chars.len() {
            output.push(ch);
            index += 1;
            continue;
        }
        let next = chars[index + 1];
        index += 2;
        match next {
            'n' => output.push('\n'),
            't' => output.push('\t'),
            'r' => output.push('\r'),
            'f' => output.push('\u{000C}'),
            'u' => {
                if index + 4 <= chars.len() {
                    let hex: String = chars[index..index + 4].iter().collect();
                    if let Ok(code) = u32::from_str_radix(&hex, 16) {
                        output.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                        index += 4;
                        continue;
                    }
                }
                output.push(next);
            }
            other => output.push(other),
        }
    }
    output
}

fn split_properties_path(key: &str) -> Vec<String> {
    let chars: Vec<char> = key.chars().collect();
    let mut segments = Vec::new();
    let mut current = String::new();
    let mut index = 0usize;
    while index < chars.len() {
        let ch = chars[index];
        if ch == '\\' && index + 1 < chars.len() {
            let pair: String = chars[index..index + 2].iter().collect();
            current.push_str(&unescape_properties(&pair));
            index += 2;
            continue;
        }
        if ch == '.' {
            segments.push(std::mem::take(&mut current));
            index += 1;
            continue;
        }
        current.push(ch);
        index += 1;
    }
    segments.push(current);
    segments
}

/// URL 查询串 → JSON；同名键变数组，点号键还原嵌套对象。
fn parse_url_params_to_json(input: &str) -> Result<Value, String> {
    let mut query = input.trim();
    if let Some(hash) = query.find('#') {
        query = &query[..hash];
    }
    if let Some(question) = query.find('?') {
        query = &query[question + 1..];
    }
    if query.is_empty() {
        return Err("urlparams: no query string found".to_string());
    }

    let mut result = serde_json::Map::new();
    let mut count = 0usize;
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (raw_key, raw_value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = decode_url_component(raw_key);
        if key.is_empty() {
            continue;
        }
        count += 1;
        let value = decode_url_component(raw_value);
        let path: Vec<String> = key.split('.').map(ToString::to_string).collect();
        insert_nested_value(&mut result, &path, Value::String(value), true);
    }
    if count == 0 {
        return Err("urlparams: no query parameters found".to_string());
    }
    Ok(Value::Object(result))
}

fn decode_url_component(value: &str) -> String {
    let mut bytes = Vec::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch == '+' {
            bytes.push(b' ');
            continue;
        }
        if ch != '%' {
            let mut buffer = [0u8; 4];
            bytes.extend_from_slice(ch.encode_utf8(&mut buffer).as_bytes());
            continue;
        }
        let Some(high) = chars.next().and_then(|ch| ch.to_digit(16)) else {
            return value.to_string();
        };
        let Some(low) = chars.next().and_then(|ch| ch.to_digit(16)) else {
            return value.to_string();
        };
        let byte = u8::try_from(high * 16 + low).unwrap_or(0);
        bytes.push(byte);
    }
    String::from_utf8(bytes).unwrap_or_else(|_| value.to_string())
}

fn insert_nested_value(
    root: &mut serde_json::Map<String, Value>,
    path: &[String],
    value: Value,
    merge_arrays: bool,
) {
    let Some((last, parents)) = path.split_last() else {
        return;
    };
    let mut node = root;
    for segment in parents {
        let next = node
            .entry(segment.clone())
            .or_insert_with(|| Value::Object(serde_json::Map::new()));
        if !next.is_object() {
            *next = Value::Object(serde_json::Map::new());
        }
        let Value::Object(map) = next else {
            return;
        };
        node = map;
    }
    match node.get_mut(last) {
        None => {
            node.insert(last.clone(), value);
        }
        Some(Value::Array(items)) if merge_arrays => items.push(value),
        Some(existing) if merge_arrays => {
            let first = std::mem::replace(existing, Value::Null);
            *existing = Value::Array(vec![first, value]);
        }
        Some(existing) => {
            *existing = value;
        }
    }
}

fn insert_nested_property(
    root: &mut serde_json::Map<String, Value>,
    path: &[String],
    value: Value,
) {
    insert_nested_value(root, path, value, false);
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

// ============================================================
// 文档历史（tool_prefs.json_formatter_history_v1）
// ============================================================

/// 历史最大条数（与 Tauri `MAX_HISTORY_ITEMS` 一致，超出淘汰最旧未固定条目）。
pub const MAX_HISTORY_ITEMS: usize = 50;

/// 单条历史最大字符数（与 Tauri `MAX_HISTORY_ITEM_CHARS` 一致，避免配置文件膨胀）。
pub const MAX_HISTORY_ITEM_CHARS: usize = 256 * 1024;

/// 同一编辑会话的合并窗口（毫秒，与 Tauri `COALESCE_WINDOW_MS` 一致）。
pub const HISTORY_COALESCE_WINDOW_MS: i64 = 8000;

/// 历史标题最大显示长度（等价 Tauri `TITLE_MAX`）。
const HISTORY_TITLE_MAX: usize = 32;

/// 内容派生标题的门槛（首个非空行需超过该字符数才派生）。
const HISTORY_TITLE_MIN: usize = 3;

/// 一条工具本地历史（完整输入快照，可还原）。
///
/// 字段名与 `config.json` 的 `tool_prefs.json_formatter_history_v1` 对齐：
/// 毫秒时间戳字段名沿用 Tauri 端的 `timestamp`（GPUI 内部名为 `saved_at_ms`），
/// 旧 GPUI 构建写下的 `savedAtMs` 经 `alias` 仍可读；两个壳共用同一槽位，
/// 写侧必须保持 Tauri 可读。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsonHistoryEntry {
    pub id: String,
    pub title: String,
    pub content: String,
    #[serde(default, rename = "timestamp", alias = "savedAtMs")]
    pub saved_at_ms: i64,
    #[serde(default)]
    pub pinned: bool,
}

/// 由内容推导标题：取首个非空行并去除首尾空白，超长截断加省略号。
///
/// 首个非空行未超过 3 个字符时返回 `None`，避免输入一个 `{` 就把标题
/// 换成碎片文本（与 Tauri `deriveTitleFromContent` 同口径）。
#[must_use]
pub fn derive_title_from_content(content: &str) -> Option<String> {
    for line in content.split('\n') {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let count = trimmed.chars().count();
        if count <= HISTORY_TITLE_MIN {
            return None;
        }
        return Some(if count > HISTORY_TITLE_MAX {
            let mut title: String = trimmed.chars().take(HISTORY_TITLE_MAX).collect();
            title.push('…');
            title
        } else {
            trimmed.to_string()
        });
    }
    None
}

/// 记录一条历史：空内容 / 超大内容跳过。
///
/// 顺序与 Tauri 一致——先按完整内容去重（命中提升到最前并刷新时间），
/// 再把最新一条未固定且处于 8s 合并窗口内的记录原位覆盖，最后追加新条目
/// 并按条数上限淘汰最旧未固定条目（全固定时淘汰最旧）。
///
/// 返回是否真的写入了历史（供调用方决定是否触发持久化）。
pub fn record_history(
    entries: &mut Vec<JsonHistoryEntry>,
    content: &str,
    now_ms: i64,
    new_id: String,
) -> bool {
    if content.trim().is_empty() || content.chars().count() > MAX_HISTORY_ITEM_CHARS {
        return false;
    }

    if let Some(index) = entries.iter().position(|entry| entry.content == content) {
        let mut entry = entries.remove(index);
        entry.saved_at_ms = now_ms;
        entries.insert(0, entry);
        return true;
    }

    if let Some(newest) = entries.first_mut()
        && !newest.pinned
        && now_ms.saturating_sub(newest.saved_at_ms) <= HISTORY_COALESCE_WINDOW_MS
    {
        if let Some(title) = derive_title_from_content(content) {
            newest.title = title;
        }
        newest.content = content.to_string();
        newest.saved_at_ms = now_ms;
        return true;
    }

    entries.insert(
        0,
        JsonHistoryEntry {
            id: new_id,
            title: derive_title_from_content(content).unwrap_or_else(|| String::from("json")),
            content: content.to_string(),
            saved_at_ms: now_ms,
            pinned: false,
        },
    );
    cap_history(entries);
    true
}

/// 条数上限裁剪：从最旧端淘汰首个未固定条目；全固定时淘汰最旧条目。
fn cap_history(entries: &mut Vec<JsonHistoryEntry>) {
    while entries.len() > MAX_HISTORY_ITEMS {
        let victim = entries
            .iter()
            .rposition(|entry| !entry.pinned)
            .unwrap_or(entries.len() - 1);
        entries.remove(victim);
    }
}

/// 把持久化读出的任意形状规整为合法历史数组；坏条目逐条丢弃。
#[must_use]
pub fn normalize_history(raw: Option<&Value>) -> Vec<JsonHistoryEntry> {
    let Some(Value::Array(items)) = raw else {
        return Vec::new();
    };
    items.iter().filter_map(normalize_history_item).collect()
}

fn normalize_history_item(value: &Value) -> Option<JsonHistoryEntry> {
    let id = value.get("id").and_then(Value::as_str)?;
    if id.is_empty() {
        return None;
    }
    let content = value.get("content").and_then(Value::as_str)?.to_string();
    let title = value
        .get("title")
        .and_then(Value::as_str)
        .filter(|title| !title.is_empty())
        .map_or_else(
            || derive_title_from_content(&content).unwrap_or_else(|| String::from("json")),
            ToString::to_string,
        );
    let saved_at_ms = value
        .get("savedAtMs")
        .or_else(|| value.get("timestamp"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let pinned = value
        .get("pinned")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    Some(JsonHistoryEntry {
        id: id.to_string(),
        title,
        content,
        saved_at_ms,
        pinned,
    })
}

/// 相对时间短标签（`12s` / `3m` / `2h` / `4d`）。
///
/// 不引入新 i18n 文案：单位后缀与仓库既有的 `L:C` / `ms` 一样属于
/// 技术性只读展示，不随语言翻译。
#[must_use]
pub fn relative_time_label(saved_at_ms: i64, now_ms: i64) -> String {
    let seconds = now_ms.saturating_sub(saved_at_ms).max(0) / 1000;
    if seconds < 60 {
        format!("{seconds}s")
    } else if seconds < 3_600 {
        format!("{}m", seconds / 60)
    } else if seconds < 86_400 {
        format!("{}h", seconds / 3_600)
    } else {
        format!("{}d", seconds / 86_400)
    }
}

// ============================================================
// 缩进档位（tool_prefs.json_formatter）
// ============================================================

/// 缩进选择：空格数 + 是否使用 Tab（与 Tauri `JsonIndent` 同形）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndentChoice {
    pub size: u32,
    pub use_tabs: bool,
}

impl Default for IndentChoice {
    fn default() -> Self {
        Self {
            size: 2,
            use_tabs: false,
        }
    }
}

/// 合法空格数档位 1..=8；越界回退 2（与设置页读侧上限一致）。
fn sanitize_indent_size(value: u64) -> u32 {
    if (1..=8).contains(&value) {
        u32::try_from(value).unwrap_or(2)
    } else {
        2
    }
}

/// 从 `tool_prefs.json_formatter` 整槽解析缩进。
///
/// 兼容两种历史形状：数字（旧版只存空格数）与 `{ useTabs, size }` 对象；
/// 缺失或非法一律回退 2 空格。
#[must_use]
pub fn indent_choice_from_prefs(slot: Option<&Value>) -> IndentChoice {
    let Some(indent) = slot
        .and_then(|slot| slot.get("values"))
        .and_then(|values| values.get("indent"))
    else {
        return IndentChoice::default();
    };
    match indent {
        Value::Number(number) => IndentChoice {
            size: sanitize_indent_size(number.as_u64().unwrap_or(2)),
            use_tabs: false,
        },
        Value::Object(map) => IndentChoice {
            size: sanitize_indent_size(map.get("size").and_then(Value::as_u64).unwrap_or(2)),
            use_tabs: map.get("useTabs").and_then(Value::as_bool).unwrap_or(false),
        },
        _ => IndentChoice::default(),
    }
}

/// 解析配置栏缩进选项（`2` / `4` / `8` / `Tab`）；未知识别回退 2 空格。
#[must_use]
pub fn parse_indent_option(option: Option<&str>) -> IndentChoice {
    match option {
        Some("4") => IndentChoice {
            size: 4,
            use_tabs: false,
        },
        Some("8") => IndentChoice {
            size: 8,
            use_tabs: false,
        },
        Some("Tab") => IndentChoice {
            size: 2,
            use_tabs: true,
        },
        _ => IndentChoice::default(),
    }
}

/// 缩进选项在 `["2", "4", "8", "Tab"]` 中的下标。
#[must_use]
pub const fn indent_option_index(choice: IndentChoice) -> usize {
    if choice.use_tabs {
        3
    } else {
        match choice.size {
            4 => 1,
            8 => 2,
            _ => 0,
        }
    }
}

// ============================================================
// 大数字精度扫描（json-precision.ts 的 Rust 移植）
// ============================================================

/// 报告条数上限：警示用，枚举全量无意义。
const MAX_PRECISION_ISSUES: usize = 20;

/// f64 十进制有效数字精度上限（15~17 位，17 保守判定）。
const F64_SIGNIFICANT_DIGITS: usize = 17;

/// `Number.MAX_SAFE_INTEGER`（2^53 - 1）。
const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// 精度问题分类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrecisionKind {
    /// 超出安全整数 / 溢出指数。
    BigInt,
    /// 有效数字超出 f64 十进制精度。
    Decimal,
}

/// 一处可能被解析器改写的大数字。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrecisionIssue {
    /// 原始数字字面量。
    pub raw: String,
    pub kind: PrecisionKind,
    /// 1 基行号。
    pub line: usize,
    /// 1 基列号。
    pub column: usize,
}

/// 扫描 JSON 源文本，检出会丢精度的大数字。
///
/// 字符串字面量之外的数字 token 才识别；不依赖解析后的值（解析时精度已丢，
/// 源文本才是唯一真相）。非数字文本 / 空文本返回空数组。
#[must_use]
pub fn find_json_precision_issues(text: &str) -> Vec<PrecisionIssue> {
    let mut issues = Vec::new();
    let mut index = 0;
    let mut line = 1;
    let mut column = 1;

    while index < text.len() {
        let Some(ch) = text.get(index..).and_then(|rest| rest.chars().next()) else {
            break;
        };

        // 字符串字面量整体跳过：内容里的数字不算
        if ch == '"' {
            index += ch.len_utf8();
            advance_position('"', &mut line, &mut column);
            while index < text.len() {
                let Some(inner) = text.get(index..).and_then(|rest| rest.chars().next()) else {
                    break;
                };
                if inner == '\\' {
                    index += inner.len_utf8();
                    advance_position('\\', &mut line, &mut column);
                    if let Some(escaped) = text.get(index..).and_then(|rest| rest.chars().next()) {
                        index += escaped.len_utf8();
                        advance_position(escaped, &mut line, &mut column);
                    }
                    continue;
                }
                if inner == '"' {
                    index += inner.len_utf8();
                    advance_position('"', &mut line, &mut column);
                    break;
                }
                index += inner.len_utf8();
                advance_position(inner, &mut line, &mut column);
            }
            continue;
        }

        // 数字 token 起点：JSON 数字必以 - 或 0-9 开头（不存在前导 +）
        if ch == '-' || ch.is_ascii_digit() {
            let start_line = line;
            let start_column = column;
            let mut end = index;
            if next_char(text, end) == Some('-') {
                end += 1;
            }
            while next_char(text, end).is_some_and(|c| c.is_ascii_digit()) {
                end += 1;
            }
            if next_char(text, end) == Some('.') {
                end += 1;
                while next_char(text, end).is_some_and(|c| c.is_ascii_digit()) {
                    end += 1;
                }
            }
            if matches!(next_char(text, end), Some('e' | 'E')) {
                end += 1;
                if matches!(next_char(text, end), Some('+' | '-')) {
                    end += 1;
                }
                while next_char(text, end).is_some_and(|c| c.is_ascii_digit()) {
                    end += 1;
                }
            }
            let raw = &text[index..end];
            if issues.len() < MAX_PRECISION_ISSUES
                && let Some(issue) = classify_number(raw, start_line, start_column)
            {
                issues.push(issue);
            }
            for token_char in raw.chars() {
                advance_position(token_char, &mut line, &mut column);
            }
            index = end;
            continue;
        }

        index += ch.len_utf8();
        advance_position(ch, &mut line, &mut column);
    }

    issues
}

fn next_char(text: &str, index: usize) -> Option<char> {
    text.get(index..).and_then(|rest| rest.chars().next())
}

#[allow(clippy::missing_const_for_fn)] // 与 const 调用方无收益，保持普通辅助函数
fn advance_position(ch: char, line: &mut usize, column: &mut usize) {
    if ch == '\n' {
        *line += 1;
        *column = 1;
    } else {
        *column += 1;
    }
}

/// 判定单个数字字面量的精度风险；安全数字返回 `None`。
fn classify_number(raw: &str, line: usize, column: usize) -> Option<PrecisionIssue> {
    let body = raw.strip_prefix('-').unwrap_or(raw);
    let (mantissa, exponent) = body
        .find('e')
        .or_else(|| body.find('E'))
        .map_or((body, None), |position| {
            (&body[..position], Some(&body[position + 1..]))
        });

    let bigint = |kind| {
        Some(PrecisionIssue {
            raw: raw.to_string(),
            kind,
            line,
            column,
        })
    };

    // 指数值（解析后的数量级）：超出 f64 最大值约 1.8e308 即溢出
    if let Some(exponent) = exponent {
        let digits = exponent.strip_prefix('+').unwrap_or(exponent);
        let overflow = digits.parse::<i64>().map_or_else(
            // 指数位数已经多到无法解析，必然溢出
            |_| digits.trim_start_matches('-').len() > 3,
            |value| value.abs() > 308,
        );
        if overflow {
            return bigint(PrecisionKind::BigInt);
        }
    }

    // 整数：超出 MAX_SAFE_INTEGER 判丢精度（负号不影响量级）
    let is_integer = !mantissa.contains('.') && exponent.is_none();
    if is_integer {
        return mantissa
            .parse::<f64>()
            .ok()
            .filter(|number| number.abs() > MAX_SAFE_INTEGER)
            .map(|_| PrecisionIssue {
                raw: raw.to_string(),
                kind: PrecisionKind::BigInt,
                line,
                column,
            });
    }

    // 小数：有效数字位数（去小数点与小数前导零）超 f64 精度即存在舍入
    let digits: String = mantissa.chars().filter(|ch| *ch != '.').collect();
    let significant = digits.trim_start_matches('0');
    let significant_len = significant.chars().count().max(1);
    if significant_len > F64_SIGNIFICANT_DIGITS {
        return bigint(PrecisionKind::Decimal);
    }
    None
}

/// 本构建是否提供 `JMESPath` 引擎。
///
/// `jmespath` 已加入 `qraft-gpui` 依赖（Cargo.lock 同步），查询视图可启用
/// 双引擎；保留函数而不是散落 `true` 常量，方便未来 capability 降级时
/// 只改这一处。
#[must_use]
pub const fn jmespath_available() -> bool {
    true
}

#[cfg(test)]
mod tests {
    #![allow(clippy::assert_is_empty)] // 断言集合为空比 len()==0 更直观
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
        // 非 JSON 轮廓按 YAML 回退，纯文本成为 YAML 标量（与 Tauri 一致）。
        assert_eq!(
            parse_smart("not json").expect("yaml scalar"),
            serde_json::json!("not json")
        );
        assert!(parse_smart("{bad json}").is_err());
        assert!(parse_smart("").is_err());
    }

    #[test]
    fn parse_smart_sniffs_yaml_toml_json5_properties_url() {
        assert_eq!(
            parse_smart("a: 1\nb:\n  - x\n  - y").expect("yaml"),
            serde_json::json!({"a": 1, "b": ["x", "y"]})
        );
        assert_eq!(
            parse_smart("title = \"demo\"\n[owner]\nname = \"qraft\"").expect("toml"),
            serde_json::json!({"title": "demo", "owner": {"name": "qraft"}})
        );
        assert_eq!(
            parse_smart("{ a: 1, b: [1, 2,] }").expect("json5"),
            serde_json::json!({"a": 1, "b": [1, 2]})
        );
        assert_eq!(
            parse_smart("db.host=localhost\ndb.port=5432").expect("properties"),
            serde_json::json!({"db": {"host": "localhost", "port": "5432"}})
        );
        assert_eq!(
            parse_smart("page=1&q=hello").expect("url"),
            serde_json::json!({"page": "1", "q": "hello"})
        );
    }

    #[test]
    fn parse_smart_sniffs_xml_attributes_and_repeated_children() {
        assert_eq!(
            parse_smart("<root id=\"1\"><item>a</item><item>b</item></root>").expect("xml"),
            serde_json::json!({"root": {"@id": "1", "item": ["a", "b"]}})
        );
        assert_eq!(
            parse_smart("<root>a&amp;b&#65;<![CDATA[<raw>]]></root>").expect("xml entities"),
            serde_json::json!({"root": "a&bA<raw>"})
        );
    }

    #[test]
    fn parse_json5_accepts_leading_and_trailing_decimal_points() {
        assert_eq!(
            parse_smart("{ a: .5, b: 5., c: +5, d: 1e3 }").expect("json5 numbers"),
            serde_json::json!({"a": 0.5, "b": 5.0, "c": 5, "d": 1000.0})
        );
    }

    #[test]
    fn parse_smart_handles_json5_literals_and_comments() {
        assert_eq!(
            parse_smart("// leading\n{ key: 'v', neg: -0x10, trailing: [1,], }")
                .expect("json5 extended"),
            serde_json::json!({"key": "v", "neg": -16, "trailing": [1]})
        );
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
    fn derive_title_uses_first_non_empty_line() {
        assert_eq!(
            derive_title_from_content("\n\n  {\"name\": \"Alice\"}\n"),
            Some(String::from("{\"name\": \"Alice\"}"))
        );
        assert_eq!(derive_title_from_content("   \n\t"), None);
        // 首行未超过 3 个字符不派生
        assert_eq!(derive_title_from_content("{"), None);
        assert_eq!(derive_title_from_content("abc"), None);
        assert_eq!(
            derive_title_from_content("[1, 2]"),
            Some(String::from("[1, 2]"))
        );
    }

    #[test]
    fn derive_title_truncates_long_lines() {
        let line = "x".repeat(40);
        let title = derive_title_from_content(&line).expect("title");
        assert_eq!(title.chars().count(), 33);
        assert!(title.ends_with('…'));
    }

    fn history_entry(id: &str, content: &str, saved_at_ms: i64, pinned: bool) -> JsonHistoryEntry {
        JsonHistoryEntry {
            id: id.to_string(),
            title: derive_title_from_content(content).unwrap_or_else(|| String::from("json")),
            content: content.to_string(),
            saved_at_ms,
            pinned,
        }
    }

    #[test]
    fn record_history_dedupes_identical_content() {
        let mut history = vec![
            history_entry("b", "{\"b\": 1}", 1_000, false),
            history_entry("a", "{\"a\": 1}", 2_000, false),
        ];
        assert!(record_history(
            &mut history,
            "{\"b\": 1}",
            3_000,
            "c".into()
        ));
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].id, "b");
        assert_eq!(history[0].saved_at_ms, 3_000);
        assert_eq!(history[1].id, "a");
    }

    #[test]
    fn record_history_coalesces_within_window() {
        let mut history = vec![history_entry("a", "{\"a\": 1}", 1_000, false)];
        assert!(record_history(
            &mut history,
            "{\"a\": 2}",
            1_000 + HISTORY_COALESCE_WINDOW_MS,
            "b".into()
        ));
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].id, "a");
        assert_eq!(history[0].content, "{\"a\": 2}");
    }

    #[test]
    fn record_history_adds_after_window() {
        let mut history = vec![history_entry("a", "{\"a\": 1}", 1_000, false)];
        assert!(record_history(
            &mut history,
            "{\"a\": 2}",
            1_000 + HISTORY_COALESCE_WINDOW_MS + 1,
            "b".into()
        ));
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].id, "b");
        assert_eq!(history[1].id, "a");
    }

    #[test]
    fn record_history_never_overwrites_pinned_newest() {
        let mut history = vec![history_entry("a", "{\"a\": 1}", 1_000, true)];
        assert!(record_history(
            &mut history,
            "{\"a\": 2}",
            2_000,
            "b".into()
        ));
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].id, "b");
        assert_eq!(history[1].content, "{\"a\": 1}");
    }

    #[test]
    fn record_history_caps_unpinned_entries() {
        // 列表按「最新在前」存储：index 0 是 id-49，末尾 id-0 是最旧条目。
        let mut history: Vec<JsonHistoryEntry> = (0..MAX_HISTORY_ITEMS)
            .rev()
            .map(|index| {
                history_entry(
                    &format!("id-{index}"),
                    &format!("{{\"index\": {index}}}"),
                    i64::try_from(index).unwrap_or(0),
                    false,
                )
            })
            .collect();
        assert!(record_history(
            &mut history,
            "{\"new\": true}",
            10_000,
            "new".into()
        ));
        assert_eq!(history.len(), MAX_HISTORY_ITEMS);
        assert_eq!(history[0].id, "new");
        // 最旧的未固定条目（末尾）被淘汰
        assert!(!history.iter().any(|entry| entry.id == "id-0"));
    }

    #[test]
    fn record_history_cap_keeps_pinned_entries() {
        let mut history: Vec<JsonHistoryEntry> = (0..MAX_HISTORY_ITEMS)
            .rev()
            .map(|index| {
                // 最旧条目固定：裁剪应跳过它，淘汰 id-1
                history_entry(
                    &format!("id-{index}"),
                    &format!("{{\"index\": {index}}}"),
                    i64::try_from(index).unwrap_or(0),
                    index == 0,
                )
            })
            .collect();
        assert!(record_history(
            &mut history,
            "{\"new\": true}",
            10_000,
            "new".into()
        ));
        assert_eq!(history.len(), MAX_HISTORY_ITEMS);
        assert!(history.iter().any(|entry| entry.id == "id-0"));
        assert!(!history.iter().any(|entry| entry.id == "id-1"));
    }

    #[test]
    fn record_history_skips_empty_and_oversized_content() {
        let mut history = Vec::new();
        assert!(!record_history(&mut history, "   \n", 1, "a".into()));
        let oversized = format!("\"{}\"", "x".repeat(MAX_HISTORY_ITEM_CHARS));
        assert!(!record_history(&mut history, &oversized, 1, "a".into()));
        assert!(history.is_empty());
    }

    #[test]
    fn normalize_history_filters_invalid_items() {
        let raw = serde_json::json!([
            {"id": "a", "content": "{\"a\": 1}", "savedAtMs": 42, "pinned": true},
            {"id": "b", "content": "{\"b\": 2}", "timestamp": 7},
            {"id": "", "content": "x"},
            {"id": "c"},
            "not-an-object",
        ]);
        let history = normalize_history(Some(&raw));
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].id, "a");
        assert_eq!(history[0].saved_at_ms, 42);
        assert!(history[0].pinned);
        assert_eq!(history[1].id, "b");
        assert_eq!(history[1].saved_at_ms, 7);
        assert!(!history[1].pinned);
        // 缺标题时由内容派生
        assert_eq!(history[1].title, "{\"b\": 2}");
        assert!(normalize_history(Some(&serde_json::json!({"id": "a"}))).is_empty());
        assert!(normalize_history(None).is_empty());
    }

    #[test]
    fn relative_time_labels_switch_units() {
        assert_eq!(relative_time_label(1_000, 13_000), "12s");
        assert_eq!(relative_time_label(1_000, 181_000), "3m");
        assert_eq!(relative_time_label(1_000, 7_201_000), "2h");
        assert_eq!(relative_time_label(1_000, 259_201_000), "3d");
        assert_eq!(relative_time_label(5_000, 1_000), "0s");
    }

    #[test]
    fn indent_choice_reads_number_and_object_shapes() {
        let numeric = serde_json::json!({"values": {"indent": 4}});
        assert_eq!(
            indent_choice_from_prefs(Some(&numeric)),
            IndentChoice {
                size: 4,
                use_tabs: false
            }
        );

        let object = serde_json::json!({
            "values": {"indent": {"useTabs": true, "size": 8}}
        });
        assert_eq!(
            indent_choice_from_prefs(Some(&object)),
            IndentChoice {
                size: 8,
                use_tabs: true
            }
        );

        let invalid = serde_json::json!({"values": {"indent": {"useTabs": "yes", "size": 99}}});
        assert_eq!(
            indent_choice_from_prefs(Some(&invalid)),
            IndentChoice::default()
        );
        assert_eq!(indent_choice_from_prefs(None), IndentChoice::default());
    }

    #[test]
    fn indent_option_round_trips_through_index() {
        for option in ["2", "4", "8", "Tab"] {
            let choice = parse_indent_option(Some(option));
            let index = indent_option_index(choice);
            let labels = ["2", "4", "8", "Tab"];
            assert_eq!(labels[index], option);
        }
        assert_eq!(parse_indent_option(Some("7")), IndentChoice::default());
        assert_eq!(parse_indent_option(None), IndentChoice::default());
    }

    #[test]
    fn precision_scan_flags_large_integers() {
        let issues = find_json_precision_issues("{\"a\": 9007199254740993}");
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].raw, "9007199254740993");
        assert_eq!(issues[0].kind, PrecisionKind::BigInt);
        assert_eq!((issues[0].line, issues[0].column), (1, 7));

        // 2^53 - 1 是安全整数，不告警
        assert!(find_json_precision_issues("{\"a\": 9007199254740991}").is_empty());
    }

    #[test]
    fn precision_scan_flags_long_decimals_and_exponents() {
        let decimals = find_json_precision_issues("[0.123456789012345678]");
        assert_eq!(decimals.len(), 1);
        assert_eq!(decimals[0].kind, PrecisionKind::Decimal);

        // 17 位有效数字仍在 f64 精度内
        assert!(find_json_precision_issues("[1.2345678901234567]").is_empty());

        let exponent = find_json_precision_issues("[1e400, 1E-400]");
        assert_eq!(exponent.len(), 2);
        assert!(
            exponent
                .iter()
                .all(|issue| issue.kind == PrecisionKind::BigInt)
        );
        assert!(find_json_precision_issues("[1e308]").is_empty());
    }

    #[test]
    fn precision_scan_skips_string_contents_and_tracks_positions() {
        let issues = find_json_precision_issues(
            "{\n  \"text\": \"9007199254740993\",\n  \"n\": 9007199254740993\n}",
        );
        assert_eq!(issues.len(), 1);
        assert_eq!((issues[0].line, issues[0].column), (3, 8));
    }

    #[test]
    fn precision_scan_caps_reported_issues() {
        let content = serde_json::Value::Array(
            (0..25)
                .map(|_| serde_json::json!(9_007_199_254_740_993_i64))
                .collect(),
        );
        let issues = find_json_precision_issues(&content.to_string());
        assert_eq!(issues.len(), MAX_PRECISION_ISSUES);
    }

    #[test]
    fn jmespath_engine_is_available_in_this_build() {
        // jmespath 已在 Cargo.toml / Cargo.lock 中，查询视图启用双引擎。
        assert!(jmespath_available());

        let data = serde_json::json!({"store": {"book": [{"title": "A"}, {"title": "B"}]}});
        let expression = jmespath::compile("store.book[0].title").expect("compile jmespath");
        let found = expression.search(&data).expect("run jmespath");
        let value = serde_json::to_value(&*found).expect("serialize jmespath result");
        assert_eq!(value, serde_json::json!("A"));
    }

    #[test]
    #[ignore = "perf probe: 手动运行记录前后耗时"]
    fn json5_large_array_parse_probe() {
        let count = 20_000;
        let mut input = String::with_capacity(count * 6 + 2);
        input.push('[');
        for index in 0..count {
            if index > 0 {
                input.push(',');
            }
            input.push_str(&index.to_string());
        }
        input.push(']');
        let start = std::time::Instant::now();
        let value = parse_json5(&input).expect("json5 array");
        let elapsed = start.elapsed();
        assert_eq!(value.as_array().map(Vec::len), Some(count));
        eprintln!("json5_large_array_parse_probe: {count} elements in {elapsed:?}");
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
