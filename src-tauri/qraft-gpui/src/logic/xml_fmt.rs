//! XML 格式化：quick-xml 事件往返 + 2 空格缩进。

use quick_xml::events::Event;
use quick_xml::reader::Reader;
use quick_xml::writer::Writer;
use std::io::Cursor;

/// 格式化 XML；非法 XML 返回错误消息。
pub fn format(text: &str) -> Result<String, String> {
    if text.trim().is_empty() {
        return Ok(String::new());
    }
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(false);
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2);
    let mut saw_root = false;
    let mut depth = 0_i32;
    loop {
        match reader.read_event() {
            Ok(Event::Eof) => break,
            Ok(event) => {
                match event {
                    Event::Start(_) => {
                        saw_root = true;
                        depth += 1;
                    }
                    Event::End(_) => depth -= 1,
                    _ => {}
                }
                writer
                    .write_event(event)
                    .map_err(|error| error.to_string())?;
            }
            Err(error) => return Err(error.to_string()),
        }
    }
    if !saw_root || depth != 0 {
        return Err("malformed XML".to_string());
    }
    let bytes = writer.into_inner().into_inner();
    String::from_utf8(bytes).map_err(|error| error.to_string())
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
    }
}
