//! XML 格式化：quick-xml 事件往返；缩进 2/4 空格、Tab 或压缩，可选属性换行。
//!
//! 属性换行在格式化结果上做一次「只处理行首标签」的后处理：文本节点与
//! `CDATA` 不会被改写，`<?xml?>` / 注释 / DOCTYPE 也跳过。Tauri 版用
//! `DOMParser` + 递归序列化，输出语义一致（空白处理按 XML 规范等价）。

use quick_xml::events::Event;
use quick_xml::reader::Reader;
use quick_xml::writer::Writer;
use std::io::Cursor;

/// 缩进模式（与 Tauri `IndentMode` 一致）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndentMode {
    Two,
    Four,
    Tab,
    Minify,
}

impl IndentMode {
    /// 缩进单位（字节, 个数）；压缩模式返回 `None`。
    const fn unit(self) -> Option<(u8, usize)> {
        match self {
            Self::Two => Some((b' ', 2)),
            Self::Four => Some((b' ', 4)),
            Self::Tab => Some((b'\t', 1)),
            Self::Minify => None,
        }
    }
}

/// 格式化 XML；非法 XML 返回错误消息（默认 2 空格、不换行属性）。
#[cfg(test)]
pub fn format(text: &str) -> Result<String, String> {
    format_with(text, IndentMode::Two, false)
}

/// 按缩进模式与属性换行选项格式化 XML。
pub fn format_with(text: &str, mode: IndentMode, attr_newline: bool) -> Result<String, String> {
    if text.trim().is_empty() {
        return Ok(String::new());
    }
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(mode == IndentMode::Minify);
    let mut writer = match mode.unit() {
        Some((byte, count)) => Writer::new_with_indent(Cursor::new(Vec::new()), byte, count),
        None => Writer::new(Cursor::new(Vec::new())),
    };
    let mut root_closed = false;
    let mut depth = 0_i32;
    loop {
        match reader.read_event() {
            Ok(Event::Eof) => break,
            Ok(event) => {
                match &event {
                    Event::Start(_) => {
                        if depth == 0 && root_closed {
                            return Err("multiple root elements".to_string());
                        }
                        depth += 1;
                    }
                    Event::End(_) => {
                        depth -= 1;
                        if depth < 0 {
                            return Err("malformed XML".to_string());
                        }
                        if depth == 0 {
                            root_closed = true;
                        }
                    }
                    Event::Empty(_) => {
                        if depth == 0 {
                            if root_closed {
                                return Err("multiple root elements".to_string());
                            }
                            root_closed = true;
                        }
                    }
                    Event::Text(text) if depth == 0 => {
                        let decoded = text.decode().map_err(|error| error.to_string())?;
                        if !decoded.trim().is_empty() {
                            return Err("text outside root element".to_string());
                        }
                    }
                    Event::CData(_) if depth == 0 => {
                        return Err("text outside root element".to_string());
                    }
                    _ => {}
                }
                writer
                    .write_event(event)
                    .map_err(|error| error.to_string())?;
            }
            Err(error) => return Err(error.to_string()),
        }
    }
    if !root_closed || depth != 0 {
        return Err("malformed XML".to_string());
    }
    let bytes = writer.into_inner().into_inner();
    let formatted = String::from_utf8(bytes).map_err(|error| error.to_string())?;
    Ok(if attr_newline && mode != IndentMode::Minify {
        expand_attributes(&formatted, mode.unit().map_or("  ", indent_text))
    } else {
        formatted
    })
}

/// 缩进单位转字符串。
const fn indent_text(unit: (u8, usize)) -> &'static str {
    match unit {
        (b' ', 4) => "    ",
        (b'\t', _) => "\t",
        _ => "  ",
    }
}

/// 把行首标签的多个属性拆到独立行；只处理普通开始 / 自闭合标签。
fn expand_attributes(text: &str, attr_indent: &str) -> String {
    let mut output = String::with_capacity(text.len() + text.len() / 8);
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        let skipped =
            trimmed.starts_with("<?") || trimmed.starts_with("<!") || trimmed.starts_with("</");
        if skipped || !trimmed.starts_with('<') {
            output.push_str(line);
            continue;
        }
        let Some(rewritten) = split_tag_attributes(trimmed) else {
            output.push_str(line);
            continue;
        };
        let leading = &line[..line.len() - trimmed.len()];
        let newline = if line.ends_with('\n') { "\n" } else { "" };
        for (index, part) in rewritten.iter().enumerate() {
            if index > 0 {
                // 首行带原缩进；后续属性额外缩进一级。
                output.push('\n');
                output.push_str(leading);
                output.push_str(attr_indent);
            } else {
                output.push_str(leading);
            }
            output.push_str(part);
        }
        output.push_str(newline);
    }
    output
}

/// 拆分一个标签行的属性；属性数 ≤ 1 时返回 `None`（无需改写）。
fn split_tag_attributes(tag: &str) -> Option<Vec<String>> {
    let bytes = tag.as_bytes();
    if bytes.is_empty() || bytes[0] != b'<' {
        return None;
    }
    let mut quote = None;
    let mut parts: Vec<String> = Vec::new();
    let mut current_start = 0_usize;
    let mut index = 1_usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if let Some(active) = quote {
            if byte == active {
                quote = None;
            }
        } else if byte == b'"' || byte == b'\'' {
            quote = Some(byte);
        } else if (byte == b' ' || byte == b'\t') && current_start < index {
            parts.push(tag[current_start..index].to_string());
            current_start = index + 1;
        }
        index += 1;
    }
    if current_start < tag.len() {
        parts.push(tag[current_start..].to_string());
    }
    // parts[0] 是 `<name`，其余是属性；至少 2 个属性才改写。
    if parts.len() <= 2 {
        return None;
    }
    Some(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indents_nested_elements() {
        let output = format("<root><child>value</child></root>").unwrap();
        assert!(output.contains("  <child>"));
        assert!(output.contains("</root>"));
    }

    #[test]
    fn preserves_attributes_and_comments() {
        let output = format("<root a=\"1\"><!-- hi --></root>").unwrap();
        assert!(output.contains("a=\"1\""));
        assert!(output.contains("<!-- hi -->"));
    }

    #[test]
    fn rejects_empty_and_malformed() {
        assert_eq!(format("  ").unwrap(), "");
        assert!(format("<root>").is_err());
        assert!(format("no xml").is_err());
        assert!(format("<a/><b/>").is_err(), "multiple roots must fail");
        assert!(format("<a/>text").is_err(), "text after root must fail");
        assert!(format("text<a/>").is_err(), "text before root must fail");
        assert!(format("<a/><!-- trailing -->").is_ok());
    }

    #[test]
    fn supports_indent_modes() {
        let input = "<root><child>value</child></root>";
        assert!(
            format_with(input, IndentMode::Four, false)
                .unwrap()
                .contains("    <child>")
        );
        assert!(
            format_with(input, IndentMode::Tab, false)
                .unwrap()
                .contains("\t<child>")
        );
        assert!(
            !format_with(input, IndentMode::Minify, false)
                .unwrap()
                .contains('\n')
        );
    }

    #[test]
    fn attribute_newline_is_opt_in() {
        let input = "<root a=\"1\" b=\"2\"><child>value</child></root>";
        let plain = format_with(input, IndentMode::Two, false).unwrap();
        assert!(plain.contains("<root a=\"1\" b=\"2\">"));
        let wrapped = format_with(input, IndentMode::Two, true).unwrap();
        assert!(wrapped.contains("<root\n  a=\"1\"\n  b=\"2\">"));
    }
}
