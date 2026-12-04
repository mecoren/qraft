//! XSD 校验（降级）：良构性 + 根元素声明检查。
//!
//! 完整 XSD 语义校验（类型、出现次数、约束）需要 libxml2；GPUI 壳当前不引入
//! 该依赖，这里只做两件确定性检查，并在 UI 明确标注降级：
//! 1. XSD 与 XML 均可被 XML 解析器完整读取（良构）；
//! 2. XML 根元素名出现在 XSD 的 `xs:element`/`xsd:element` 声明中（若可提取）。

use quick_xml::events::Event;
use quick_xml::reader::Reader;
use std::collections::HashSet;

pub fn validate(xsd: &str, xml: &str) -> Result<String, String> {
    if xsd.trim().is_empty() || xml.trim().is_empty() {
        return Err("empty input".to_string());
    }
    let declared = declared_elements(xsd)?;
    let root = read_root(xml)?;
    if !declared.is_empty() && !declared.contains(&root) {
        return Err(format!("root element <{root}> is not declared in XSD"));
    }
    Ok(root)
}

fn declared_elements(text: &str) -> Result<HashSet<String>, String> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(true);
    let mut names = HashSet::new();
    let mut depth = 0_i32;
    loop {
        match reader.read_event() {
            Ok(Event::Eof) => break,
            Ok(Event::Start(element)) => {
                depth += 1;
                for attribute in element.attributes() {
                    let attribute = attribute.map_err(|error| error.to_string())?;
                    if attribute.key.as_ref() == b"name" {
                        names.insert(String::from_utf8_lossy(&attribute.value).to_string());
                    }
                }
            }
            Ok(Event::Empty(element)) => {
                for attribute in element.attributes() {
                    let attribute = attribute.map_err(|error| error.to_string())?;
                    if attribute.key.as_ref() == b"name" {
                        names.insert(String::from_utf8_lossy(&attribute.value).to_string());
                    }
                }
            }
            Ok(Event::End(_)) => depth -= 1,
            Ok(_) => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    if depth != 0 {
        return Err("malformed XSD".to_string());
    }
    Ok(names)
}

fn read_root(text: &str) -> Result<String, String> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(true);
    let mut depth = 0_i32;
    let mut root: Option<String> = None;
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                if root.is_none() {
                    root = Some(String::from_utf8_lossy(element.name().as_ref()).to_string());
                }
                depth += 1;
            }
            Ok(Event::Empty(element)) => {
                if root.is_none() {
                    root = Some(String::from_utf8_lossy(element.name().as_ref()).to_string());
                }
            }
            Ok(Event::End(_)) => depth -= 1,
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    if depth != 0 {
        return Err("malformed XML".to_string());
    }
    root.ok_or_else(|| "no root element".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const XSD: &str = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
      <xs:element name="note" type="xs:string"/>
    </xs:schema>"#;

    #[test]
    fn accepts_declared_root() {
        assert_eq!(validate(XSD, "<note>hi</note>").unwrap(), "note");
    }

    #[test]
    fn rejects_undeclared_root() {
        assert!(validate(XSD, "<other/>").is_err());
    }

    #[test]
    fn rejects_malformed_inputs() {
        assert!(validate("<xs:schema>", "<note/>").is_err());
        assert!(validate(XSD, "<note>").is_err());
        assert!(validate("", "<note/>").is_err());
    }
}
