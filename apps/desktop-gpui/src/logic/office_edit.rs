//! DOCX 段落文本写回（保留原段落/首个 run 样式）。
//!
//! 只改 `word/document.xml` 里每个 `<w:p>` 的文本：保留 `<w:pPr>` 与首个
//! `<w:rPr>`，把其余 run 收敛为一个 `<w:r><w:t>`。表格单元格里的段落同样
//! 按文档顺序处理；不重建版式、不新增/删除段落。与 Tauri `docxEdit.ts` 同语义。

use std::io::{Cursor, Read as _, Write as _};

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const DOCUMENT_XML: &str = "word/document.xml";

/// 提取按文档顺序排列的段落文本（表格内段落也计入）。
///
/// # Errors
///
/// zip 损坏、缺少 `word/document.xml` 或 XML 不是 UTF-8 时返回可读错误。
pub fn extract_docx_paragraphs(bytes: &[u8]) -> Result<Vec<String>, String> {
    let xml = read_document_xml(bytes)?;
    Ok(paragraphs(&xml)
        .into_iter()
        .map(|paragraph| paragraph.text)
        .collect())
}

/// 按段落顺序写回文本；文本与原文相同的段落原样保留（不压平多 run 样式），
/// `texts` 少于段落数时其余段落保持不变。
///
/// # Errors
///
/// zip/XML 读写失败时返回可读错误。
pub fn rewrite_docx_paragraphs(bytes: &[u8], texts: &[String]) -> Result<Vec<u8>, String> {
    let xml = read_document_xml(bytes)?;
    let found = paragraphs(&xml);
    if found.is_empty() {
        return Err("docx has no paragraphs".to_string());
    }
    let mut out = String::with_capacity(xml.len());
    let mut cursor = 0;
    for (index, paragraph) in found.iter().enumerate() {
        out.push_str(&xml[cursor..paragraph.start]);
        match texts.get(index) {
            Some(text) if text != &paragraph.text => {
                out.push_str(&render_paragraph(
                    &xml[paragraph.start..paragraph.end],
                    text,
                ));
            }
            _ => out.push_str(&xml[paragraph.start..paragraph.end]),
        }
        cursor = paragraph.end;
    }
    out.push_str(&xml[cursor..]);
    replace_document_xml(bytes, &out)
}

struct Paragraph {
    start: usize,
    end: usize,
    text: String,
}

/// 扫描 `<w:p>` 块；跳过自闭合 `<w:p/>`，返回含起止标签的字节区间。
fn paragraphs(xml: &str) -> Vec<Paragraph> {
    let mut result = Vec::new();
    let mut cursor = 0;
    while let Some(offset) = xml[cursor..].find("<w:p") {
        let start = cursor + offset;
        let after = xml[start + 4..].chars().next();
        if !matches!(after, Some(' ' | '\t' | '\r' | '\n' | '>')) {
            cursor = start + 4;
            continue;
        }
        let Some(tag_end_offset) = xml[start..].find('>') else {
            break;
        };
        let tag_end = start + tag_end_offset + 1;
        if xml[start..tag_end].trim_end().ends_with("/>") {
            cursor = tag_end;
            continue;
        }
        let Some(close_offset) = xml[tag_end..].find("</w:p>") else {
            break;
        };
        let end = tag_end + close_offset + "</w:p>".len();
        result.push(Paragraph {
            start,
            end,
            text: paragraph_text(&xml[tag_end..tag_end + close_offset]),
        });
        cursor = end;
    }
    result
}

/// 段落内部文本：按顺序拼接 `<w:t>` 文本节点。
fn paragraph_text(inner: &str) -> String {
    let mut out = String::new();
    let mut cursor = 0;
    while let Some(offset) = inner[cursor..].find("<w:t") {
        let start = cursor + offset;
        let Some(open_end_offset) = inner[start..].find('>') else {
            break;
        };
        let open_end = start + open_end_offset + 1;
        let Some(close_offset) = inner[open_end..].find("</w:t>") else {
            break;
        };
        out.push_str(&decode_entities(&inner[open_end..open_end + close_offset]));
        cursor = open_end + close_offset + "</w:t>".len();
    }
    out
}

/// 保留 pPr/首个 rPr，其余 run 收敛为单 run。
fn render_paragraph(original: &str, text: &str) -> String {
    let Some(open_end_offset) = original.find('>') else {
        return original.to_string();
    };
    let open_end = open_end_offset + 1;
    let open_tag = &original[..open_end];
    let inner = original
        .strip_suffix("</w:p>")
        .map_or("", |body| &body[open_end..]);

    let p_pr = extract_element(inner, "w:pPr").unwrap_or_default();
    let r_pr = extract_element(inner, "w:rPr").unwrap_or_default();
    let escaped = xml_escape(text);
    format!("{open_tag}{p_pr}<w:r>{r_pr}<w:t xml:space=\"preserve\">{escaped}</w:t></w:r></w:p>")
}

/// 取第一个完整 `<name>...</name>` 元素；自闭合返回空串。
fn extract_element(inner: &str, name: &str) -> Option<String> {
    let open = format!("<{name}");
    let start = inner.find(&open)?;
    let open_end = start + inner[start..].find('>')? + 1;
    if inner[start..open_end].trim_end().ends_with("/>") {
        return Some(String::new());
    }
    let close = format!("</{name}>");
    let close_offset = inner[open_end..].find(&close)?;
    Some(inner[start..open_end + close_offset + close.len()].to_string())
}

fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn decode_entities(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn read_document_xml(bytes: &[u8]) -> Result<String, String> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|error| error.to_string())?;
    let mut entry = archive
        .by_name(DOCUMENT_XML)
        .map_err(|_| format!("missing {DOCUMENT_XML}"))?;
    let mut xml = String::new();
    entry
        .read_to_string(&mut xml)
        .map_err(|error| error.to_string())?;
    Ok(xml)
}

fn replace_document_xml(bytes: &[u8], xml: &str) -> Result<Vec<u8>, String> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|error| error.to_string())?;
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| error.to_string())?;
        let name = entry.name().map_err(|error| error.to_string())?.to_string();
        let options = SimpleFileOptions::default().compression_method(entry.compression());
        writer
            .start_file(&name, options)
            .map_err(|error| error.to_string())?;
        if name == DOCUMENT_XML {
            writer
                .write_all(xml.as_bytes())
                .map_err(|error| error.to_string())?;
        } else {
            let mut content = Vec::new();
            entry
                .read_to_end(&mut content)
                .map_err(|error| error.to_string())?;
            writer
                .write_all(&content)
                .map_err(|error| error.to_string())?;
        }
    }
    let cursor = writer.finish().map_err(|error| error.to_string())?;
    Ok(cursor.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:rPr><w:b/></w:rPr><w:t>Hello</w:t></w:r></w:p>
<w:p><w:r><w:t>World</w:t></w:r></w:p>
<w:p/>
</w:body></w:document>"#;
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file(DOCUMENT_XML, SimpleFileOptions::default())
            .expect("start");
        writer.write_all(xml.as_bytes()).expect("write");
        writer.finish().expect("finish").into_inner()
    }

    #[test]
    fn extracts_and_rewrites_paragraph_text() {
        let bytes = fixture();
        assert_eq!(
            extract_docx_paragraphs(&bytes).expect("extract"),
            vec!["Hello".to_string(), "World".to_string()]
        );
        let rewritten = rewrite_docx_paragraphs(&bytes, &["你好".to_string(), "There".to_string()])
            .expect("rewrite");
        assert_eq!(
            extract_docx_paragraphs(&rewritten).expect("extract rewritten"),
            vec!["你好".to_string(), "There".to_string()]
        );
        let xml = read_document_xml(&rewritten).expect("xml");
        assert!(xml.contains("<w:jc w:val=\"center\"/>"), "pPr preserved");
        assert!(xml.contains("<w:b/>"), "rPr preserved");
    }

    #[test]
    fn unchanged_paragraph_keeps_all_runs_and_links() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Bold</w:t></w:r><w:r><w:t xml:space="preserve"> plain </w:t></w:r><w:hyperlink r:id="rId1"><w:r><w:rPr><w:u w:val="single"/></w:rPr><w:t>link</w:t></w:r></w:hyperlink></w:p>
<w:p><w:r><w:t>Keep me</w:t></w:r></w:p>
</w:body></w:document>"#;
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file(DOCUMENT_XML, SimpleFileOptions::default())
            .expect("start");
        writer.write_all(xml.as_bytes()).expect("write");
        let original = writer.finish().expect("finish").into_inner();

        let rewritten = rewrite_docx_paragraphs(
            &original,
            &["Bold plain link".to_string(), "Edited".to_string()],
        )
        .expect("rewrite");
        let next = read_document_xml(&rewritten).expect("xml");
        assert!(
            next.contains("<w:hyperlink r:id=\"rId1\">"),
            "unchanged paragraph must keep rich runs and links: {next}"
        );
        assert!(next.contains("<w:b/>"), "unchanged run style preserved");
        assert!(next.contains(">Edited<"), "edited paragraph rewritten");
        assert!(!next.contains("Keep me"), "edited paragraph replaced");
    }
}
