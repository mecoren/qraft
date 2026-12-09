//! YAML 格式化：多文档往返 + 可选递归键排序 + 注释重挂。
//!
//! `serde_yaml` 只保留语义，不保留注释与锚点。这里在其输出上按「键名 +
//! 出现顺序」把整行注释与行尾注释重挂回去：
//! - 支持块映射与序列项的整行注释、行尾注释；
//! - 注释缩进跟随格式化后的行缩进；
//! - 锚点/别名与引号风格仍无法保留（记为已知差异）。
//!
//! 多文档用 `---` 分隔；每个文档独立格式化并重挂注释。

use serde::Deserialize;
use serde_yaml::{Mapping, Value};

/// 输出缩进模式（与 Tauri 的 2/4/压缩一致）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Indent {
    Two,
    Four,
    Minify,
}

/// 解析统计（仅成功格式化后展示）：文档数、键总数、最大嵌套深度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stats {
    pub documents: usize,
    pub keys: usize,
    pub depth: usize,
}

/// 格式化错误：保留 `serde_yaml` 的行列定位（序列化错误通常没有）。
#[derive(Clone, Debug)]
pub struct FormatError {
    pub message: String,
    pub line: Option<usize>,
    pub column: Option<usize>,
}

impl From<serde_yaml::Error> for FormatError {
    fn from(error: serde_yaml::Error) -> Self {
        let location = error.location();
        let line = location.as_ref().map(serde_yaml::Location::line);
        let column = location.as_ref().map(serde_yaml::Location::column);
        Self {
            message: error.to_string(),
            line,
            column,
        }
    }
}

impl From<serde_json::Error> for FormatError {
    fn from(error: serde_json::Error) -> Self {
        Self {
            message: error.to_string(),
            line: None,
            column: None,
        }
    }
}

/// 格式化 YAML；空输入返回空串（默认 2 空格缩进）。
#[cfg(test)]
pub fn format(text: &str, sort_keys: bool) -> Result<String, FormatError> {
    format_with(text, sort_keys, Indent::Two)
}

/// 解析统计；空输入返回全零，任一文档解析失败返回 `None`。
pub fn inspect(text: &str) -> Option<Stats> {
    if text.trim().is_empty() {
        return Some(Stats {
            documents: 0,
            keys: 0,
            depth: 0,
        });
    }

    let mut stats = Stats {
        documents: 0,
        keys: 0,
        depth: 0,
    };
    for document in split_documents(text) {
        stats.documents += 1;
        if document.trim().is_empty() {
            continue;
        }
        let deserializer = serde_yaml::Deserializer::from_str(document).next()?;
        let value = Value::deserialize(deserializer).ok()?;
        walk(&value, 0, &mut stats);
    }
    Some(stats)
}

fn walk(value: &Value, level: usize, stats: &mut Stats) {
    stats.depth = stats.depth.max(level);
    match value {
        Value::Mapping(mapping) => {
            stats.keys += mapping.len();
            for value in mapping.values() {
                walk(value, level + 1, stats);
            }
        }
        Value::Sequence(sequence) => {
            for value in sequence {
                walk(value, level + 1, stats);
            }
        }
        _ => {}
    }
}

/// 格式化 YAML，并按缩进模式输出。
pub fn format_with(text: &str, sort_keys: bool, indent: Indent) -> Result<String, FormatError> {
    if text.trim().is_empty() {
        return Ok(String::new());
    }
    let mut output = String::new();
    for (index, document) in split_documents(text).iter().enumerate() {
        if index > 0 {
            output.push_str("---\n");
        }
        if document.trim().is_empty() {
            continue;
        }
        let mut value = Value::deserialize(
            serde_yaml::Deserializer::from_str(document)
                .next()
                .ok_or_else(|| FormatError {
                    message: "empty document".to_string(),
                    line: None,
                    column: None,
                })?,
        )?;
        if sort_keys {
            sort_mapping(&mut value);
        }
        match indent {
            Indent::Minify => {
                // JSON 是 YAML 的子集，单行输出即最简形式；注释与锚点丢失同 Tauri 压缩档。
                output.push_str(&serde_json::to_string(&value)?);
                output.push('\n');
            }
            Indent::Two => {
                let formatted = serde_yaml::to_string(&value)?;
                output.push_str(&reattach_comments(document, &formatted));
            }
            Indent::Four => {
                let formatted = serde_yaml::to_string(&value)?;
                let spaced = reindent_two_to_four(&formatted);
                output.push_str(&reattach_comments(document, &spaced));
            }
        }
    }
    Ok(output)
}

/// 把 `serde_yaml` 的 2 空格缩进扩成 4 空格；块标量（`|` / `>`）内容保持原样。
fn reindent_two_to_four(text: &str) -> String {
    let mut output = String::with_capacity(text.len() * 2);
    let mut block_parent: Option<usize> = None;
    for line in text.split_inclusive('\n') {
        let leading = line.len() - line.trim_start_matches(' ').len();
        let content = line.trim_start_matches(' ');
        if let Some(parent) = block_parent {
            if content.trim().is_empty() || leading > parent {
                output.push_str(line);
                continue;
            }
            block_parent = None;
        }
        if content.ends_with(": |")
            || content.ends_with(": >")
            || content.ends_with(": |-")
            || content.ends_with(": >-")
            || content.ends_with(": |+")
            || content.ends_with(": >+")
        {
            block_parent = Some(leading);
        }
        for _ in 0..leading {
            output.push_str("  ");
        }
        output.push_str(content);
    }
    output
}

/// 按顶层 `---` 行切分文档（行首/行尾空白容忍）。
fn split_documents(text: &str) -> Vec<&str> {
    let mut documents = Vec::new();
    let mut start = 0usize;
    let mut offset = 0usize;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.trim() == "---" {
            documents.push(&text[start..offset]);
            start = offset + line.len();
        }
        offset += line.len();
    }
    documents.push(&text[start..]);
    documents
}

fn sort_mapping(value: &mut Value) {
    match value {
        Value::Mapping(mapping) => {
            let mut entries: Vec<(Value, Value)> = std::mem::take(mapping).into_iter().collect();
            for (_, value) in &mut entries {
                sort_mapping(value);
            }
            entries.sort_by(|(left, _), (right, _)| {
                left.as_str()
                    .unwrap_or_default()
                    .cmp(right.as_str().unwrap_or_default())
            });
            let mut sorted = Mapping::new();
            for (key, value) in entries {
                sorted.insert(key, value);
            }
            *mapping = sorted;
        }
        Value::Sequence(sequence) => {
            for item in sequence {
                sort_mapping(item);
            }
        }
        _ => {}
    }
}

#[derive(Debug, Default)]
struct CommentEntry {
    /// 行前的整行注释（已去掉行首空白）。
    lines: Vec<String>,
    /// 行尾注释（含 `#`）。
    inline: Option<String>,
}

#[derive(Debug)]
struct Anchor {
    key: Option<String>,
    entry: CommentEntry,
}

/// 从 `line` 提取用于对齐的键：映射键或序列项文本；纯注释/空行返回 `None`。
fn line_key(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    let body = trimmed.strip_prefix("- ").unwrap_or(trimmed);
    let body = body.trim_start();
    if body.starts_with('#') {
        return None;
    }
    if let Some((key, _)) = body.split_once(':') {
        let key = key.trim();
        if !key.is_empty() && !key.contains('#') {
            return Some(format!("key:{key}"));
        }
    }
    // 序列项：用去除行尾注释后的文本作为锚点。
    let (content, _) = split_inline_comment(body);
    let content = content.trim();
    if content.is_empty() {
        None
    } else {
        Some(format!("item:{content}"))
    }
}

/// 拆分行尾注释；引号内的 `#` 不算注释。
fn split_inline_comment(line: &str) -> (&str, Option<String>) {
    let mut single = false;
    let mut double = false;
    for (index, ch) in line.char_indices() {
        match ch {
            '\'' if !double => single = !single,
            '"' if !single => double = !double,
            '#' if !single && !double => {
                let before = &line[..index];
                if before.ends_with(char::is_whitespace) || before.trim().is_empty() {
                    return (
                        before.trim_end(),
                        Some(line[index..].trim_end().to_string()),
                    );
                }
            }
            _ => {}
        }
    }
    (line.trim_end(), None)
}

/// 收集原始文档中每一行的注释锚点。
fn collect_comments(document: &str) -> Vec<Anchor> {
    let mut anchors = Vec::new();
    let mut pending = Vec::new();
    for line in document.lines() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('#') {
            pending.push(trimmed.to_string());
            continue;
        }
        let (content, inline) = split_inline_comment(line);
        let key = line_key(content);
        anchors.push(Anchor {
            key,
            entry: CommentEntry {
                lines: std::mem::take(&mut pending),
                inline,
            },
        });
    }
    // 文末注释挂到最后一个锚点之后；没有锚点时作为独立条目。
    if !pending.is_empty() {
        anchors.push(Anchor {
            key: None,
            entry: CommentEntry {
                lines: pending,
                inline: None,
            },
        });
    }
    anchors
}

/// 把注释按「键名 + 出现顺序」重挂到格式化输出上。
fn reattach_comments(document: &str, formatted: &str) -> String {
    let anchors = collect_comments(document);
    let mut used = vec![false; anchors.len()];
    let mut output = String::new();
    let mut emitted = 0usize;

    for line in formatted.lines() {
        let key = line_key(line);
        let (content, _) = split_inline_comment(line);
        let indent = line.len() - line.trim_start().len();
        let mut matched = None;
        if emitted < anchors.len()
            && let Some(key_name) = key.as_ref()
        {
            for (index, anchor) in anchors.iter().enumerate().skip(emitted) {
                if used[index] {
                    continue;
                }
                if anchor.key.as_ref() == Some(key_name) {
                    matched = Some(index);
                    break;
                }
            }
        }
        if let Some(index) = matched {
            used[index] = true;
            let anchor = &anchors[index];
            for comment in &anchor.entry.lines {
                output.push_str(&" ".repeat(indent));
                output.push_str(comment);
                output.push('\n');
            }
            output.push_str(content);
            if let Some(inline) = anchor.entry.inline.as_ref() {
                output.push(' ');
                output.push_str(inline);
            }
            output.push('\n');
            while emitted < used.len() && used[emitted] {
                emitted += 1;
            }
        } else {
            output.push_str(line);
            output.push('\n');
        }
    }

    // 未匹配到的整行注释（例如格式化丢掉的结构）追加在文末。
    let mut trailing = Vec::new();
    for (index, anchor) in anchors.iter().enumerate() {
        if !used[index] {
            trailing.extend(anchor.entry.lines.iter().cloned());
        }
    }
    for comment in trailing {
        output.push_str(&comment);
        output.push('\n');
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_mapping_and_sorts_keys() {
        let output = format("b: 1\na: 2\n", true).unwrap();
        let a = output.find("a:").unwrap();
        let b = output.find("b:").unwrap();
        assert!(a < b);
        assert!(output.contains("a: 2"));
    }

    #[test]
    fn keeps_multiple_documents() {
        let output = format("a: 1\n---\nb: 2\n", false).unwrap();
        assert!(output.contains("---"));
        assert!(output.contains("a: 1"));
        assert!(output.contains("b: 2"));
    }

    #[test]
    fn rejects_invalid_yaml() {
        assert!(format("a: [1,", false).is_err());
        assert_eq!(format("   ", false).unwrap(), "");
    }

    #[test]
    fn error_reports_line_and_column() {
        let error = format("a: 1\nb: [1,\n", false).unwrap_err();
        assert!(error.line.is_some(), "expected a line number");
        assert!(error.column.is_some(), "expected a column number");
    }

    #[test]
    fn stats_count_documents_keys_and_depth() {
        let stats = inspect("a:\n  b:\n    - c: 1\n      d: 2\nz: 3\n").unwrap();
        assert_eq!(stats.documents, 1);
        assert_eq!(stats.keys, 5);
        assert_eq!(stats.depth, 4);

        let docs = inspect("a: 1\n---\nb: 2\n").unwrap();
        assert_eq!(docs.documents, 2);
        assert_eq!(docs.keys, 2);
        assert_eq!(docs.depth, 1);
    }

    #[test]
    fn stats_reject_invalid_and_accept_empty() {
        assert!(inspect("a: [unclosed\n").is_none());
        assert_eq!(
            inspect(""),
            Some(Stats {
                documents: 0,
                keys: 0,
                depth: 0,
            })
        );
    }

    #[test]
    fn keeps_full_line_and_inline_comments() {
        let source = "# header\na: 1 # inline\n# before b\nb:\n  c: 2 # c-inline\n";
        let output = format(source, false).unwrap();
        assert!(output.contains("# header"), "missing header: {output}");
        assert!(output.contains("# inline"), "missing inline: {output}");
        assert!(output.contains("# before b"), "missing before b: {output}");
        assert!(output.contains("# c-inline"), "missing c-inline: {output}");
    }

    #[test]
    fn comments_follow_sorted_keys() {
        let source = "# about b\nb: 2\n# about a\na: 1\n";
        let output = format(source, true).unwrap();
        let about_a = output.find("# about a").unwrap();
        let key_a = output.find("a:").unwrap();
        assert!(about_a < key_a);
        assert!(output.find("# about b").unwrap() < output.find("b:").unwrap());
    }
}
