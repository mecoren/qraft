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
