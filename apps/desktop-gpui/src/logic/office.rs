//! Office 只读解析（CAP-03 的 CAP-B 档）。
//!
//! - `.xlsx/.xlsm/.xlsb/.ods`：`calamine` 读取工作表，单元格转纯文本；
//! - `.docx/.docm`：解压 OOXML，按段落样式提取标题/正文/列表/表格；
//! - `.pptx/.pptm`：按幻灯片提取文本大纲；
//! - `.doc/.xls/.ppt`：旧二进制格式，返回转换指引。
//!
//! 不还原 docx 版式、不写回 xlsx/docx、不渲染 pptx 版式/动画（CAP-03 边界）。

use std::io::Cursor;

use calamine::{Data, Reader as _, open_workbook_auto_from_rs};
use quick_xml::Reader;
use quick_xml::events::Event;
use zip::ZipArchive;

/// 单文件读取上限（与 Tauri `OFFICE_FILE_MAX_BYTES` 一致）。
pub const MAX_OFFICE_BYTES: u64 = 100 * 1024 * 1024;
/// 单个工作表最多展示的行数。
pub const MAX_SHEET_ROWS: usize = 2000;
/// 单个工作表最多展示的列数。
pub const MAX_SHEET_COLS: usize = 100;
/// 最多读取的工作表数量。
pub const MAX_SHEETS: usize = 50;
/// 最多读取的幻灯片数量。
pub const MAX_SLIDES: usize = 200;
/// docx 最多保留的块数量。
pub const MAX_WORD_BLOCKS: usize = 5000;

/// 文件格式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfficeFormat {
    /// Word（docx/docm）。
    Word,
    /// 工作表（xlsx/xlsm/xlsb/ods）。
    Sheet,
    /// 幻灯片（pptx/pptm）。
    Slides,
    /// 旧二进制格式（doc/xls/ppt）。
    Legacy,
}

impl OfficeFormat {
    /// 扩展名小写 → 格式；未知扩展名返回 `None`。
    #[must_use]
    pub fn from_extension(extension: &str) -> Option<Self> {
        match extension.to_ascii_lowercase().as_str() {
            "docx" | "docm" => Some(Self::Word),
            "xlsx" | "xlsm" | "xlsb" | "ods" => Some(Self::Sheet),
            "pptx" | "pptm" => Some(Self::Slides),
            "doc" | "xls" | "ppt" => Some(Self::Legacy),
            _ => None,
        }
    }
}

/// docx 块。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WordBlock {
    /// 标题（1–6 级）。
    Heading {
        /// 级别。
        level: u8,
        /// 文本。
        text: String,
    },
    /// 正文段落。
    Paragraph(String),
    /// 列表项。
    ListItem(String),
    /// 表格。
    Table(Vec<Vec<String>>),
}

/// docx 文档。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WordDoc {
    /// 块序列。
    pub blocks: Vec<WordBlock>,
    /// 是否因上限截断。
    pub truncated: bool,
}

/// 单个工作表。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SheetData {
    /// 工作表名。
    pub name: String,
    /// 行数据（已截断到 `MAX_SHEET_ROWS`/`MAX_SHEET_COLS`）。
    pub rows: Vec<Vec<String>>,
    /// 原始行数。
    pub total_rows: usize,
    /// 原始列数。
    pub total_cols: usize,
    /// 是否截断。
    pub truncated: bool,
}

/// xlsx 工作簿。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Workbook {
    /// 工作表。
    pub sheets: Vec<SheetData>,
    /// 是否因工作表数量上限截断。
    pub truncated: bool,
}

/// 单张幻灯片。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Slide {
    /// 第一段文本（简易标题）。
    pub title: String,
    /// 其余文本行。
    pub lines: Vec<String>,
}

/// pptx 幻灯片集合。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SlidesDoc {
    /// 幻灯片。
    pub slides: Vec<Slide>,
    /// 是否因上限截断。
    pub truncated: bool,
}

/// 解析后的 Office 文档。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OfficeDoc {
    /// Word。
    Word(WordDoc),
    /// 工作表。
    Sheet(Workbook),
    /// 幻灯片。
    Slides(SlidesDoc),
    /// 旧二进制格式（原扩展名）。
    Legacy(String),
}

/// 打开 Office 文档。
///
/// # Errors
///
/// 扩展名不受支持、超过大小上限、压缩包/XML/工作簿解析失败时返回可读错误。
pub fn load_office(bytes: &[u8], extension: &str) -> Result<OfficeDoc, String> {
    if bytes.len() as u64 > MAX_OFFICE_BYTES {
        return Err("file too large".to_string());
    }
    let format = OfficeFormat::from_extension(extension)
        .ok_or_else(|| format!("unsupported extension: {extension}"))?;
    match format {
        OfficeFormat::Legacy => Ok(OfficeDoc::Legacy(extension.to_ascii_lowercase())),
        OfficeFormat::Sheet => load_workbook(bytes).map(OfficeDoc::Sheet),
        OfficeFormat::Word => load_docx(bytes).map(OfficeDoc::Word),
        OfficeFormat::Slides => load_pptx(bytes).map(OfficeDoc::Slides),
    }
}

fn load_workbook(bytes: &[u8]) -> Result<Workbook, String> {
    let mut workbook =
        open_workbook_auto_from_rs(Cursor::new(bytes)).map_err(|error| error.to_string())?;
    let names = workbook.sheet_names();
    let truncated_sheets = names.len() > MAX_SHEETS;
    let mut sheets = Vec::new();
    for name in names.iter().take(MAX_SHEETS) {
        let range = match workbook.worksheet_range(name) {
            Ok(range) => range,
            Err(error) => return Err(error.to_string()),
        };
        let total_rows = range.height();
        let total_cols = range.width();
        let mut rows = Vec::new();
        for row in range.rows().take(MAX_SHEET_ROWS) {
            let cells = row
                .iter()
                .take(MAX_SHEET_COLS)
                .map(cell_text)
                .collect::<Vec<_>>();
            rows.push(cells);
        }
        sheets.push(SheetData {
            name: name.clone(),
            rows,
            total_rows,
            total_cols,
            truncated: total_rows > MAX_SHEET_ROWS || total_cols > MAX_SHEET_COLS,
        });
    }
    Ok(Workbook {
        sheets,
        truncated: truncated_sheets,
    })
}

fn cell_text(cell: &Data) -> String {
    match cell {
        Data::Int(value) => value.to_string(),
        Data::Float(value) => value.to_string(),
        Data::String(value) | Data::DateTimeIso(value) | Data::DurationIso(value) => value.clone(),
        Data::Bool(value) => {
            if *value {
                "TRUE".to_string()
            } else {
                "FALSE".to_string()
            }
        }
        Data::DateTime(value) => value.to_string(),
        Data::Error(error) => format!("#{error:?}"),
        Data::Empty => String::new(),
    }
}

fn load_docx(bytes: &[u8]) -> Result<WordDoc, String> {
    let xml = read_zip_entry(bytes, "word/document.xml")?;
    Ok(parse_docx(&xml))
}

fn load_pptx(bytes: &[u8]) -> Result<SlidesDoc, String> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|error| error.to_string())?;
    let mut names = Vec::new();
    for index in 0..archive.len() {
        let file = archive.by_index(index).map_err(|error| error.to_string())?;
        let name = file.name().map_err(|error| error.to_string())?.into_owned();
        if let Some(number) = slide_number(&name) {
            names.push((number, name));
        }
    }
    names.sort_by_key(|(number, _)| *number);
    let truncated = names.len() > MAX_SLIDES;
    let mut slides = Vec::new();
    for (_, name) in names.into_iter().take(MAX_SLIDES) {
        let xml = read_zip_entry(bytes, &name)?;
        slides.push(parse_slide(&xml));
    }
    Ok(SlidesDoc { slides, truncated })
}

fn slide_number(name: &str) -> Option<u32> {
    let rest = name.strip_prefix("ppt/slides/slide")?;
    let number = rest.strip_suffix(".xml")?;
    number.parse().ok()
}

/// 解析 XML 实体引用（`&amp;` / `&#38;` / `&#x26;`），未知引用原样保留。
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

fn read_zip_entry(bytes: &[u8], name: &str) -> Result<Vec<u8>, String> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|error| error.to_string())?;
    let mut file = archive.by_name(name).map_err(|error| error.to_string())?;
    let mut buffer = Vec::new();
    std::io::Read::read_to_end(&mut file, &mut buffer).map_err(|error| error.to_string())?;
    Ok(buffer)
}

fn parse_docx(xml: &[u8]) -> WordDoc {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(false);
    let mut doc = WordDoc::default();
    let mut paragraph = String::new();
    let mut style = String::new();
    let mut in_text = false;
    let mut in_list = false;
    let mut in_cell = false;
    let mut cell = String::new();
    let mut row: Vec<String> = Vec::new();
    let mut table: Option<Vec<Vec<String>>> = None;
    let mut buf = Vec::new();
    loop {
        let event = reader.read_event_into(&mut buf);
        match event {
            Ok(Event::Start(element) | Event::Empty(element)) => {
                let name = element.name();
                match name.as_ref() {
                    b"w:tbl" => {
                        table = Some(Vec::new());
                    }
                    b"w:tr" => row.clear(),
                    b"w:tc" => {
                        in_cell = true;
                        cell.clear();
                    }
                    b"w:p" => {
                        paragraph.clear();
                        style.clear();
                    }
                    b"w:pStyle" => {
                        if let Some(value) = attribute(&reader, &element, b"w:val") {
                            style = value;
                        }
                    }
                    b"w:numPr" => in_list = true,
                    b"w:t" => in_text = true,
                    b"w:br" => paragraph.push('\n'),
                    b"w:tab" => paragraph.push('\t'),
                    _ => {}
                }
            }
            Ok(Event::End(element)) => match element.name().as_ref() {
                b"w:t" => in_text = false,
                b"w:p" => {
                    if in_cell {
                        if !paragraph.trim().is_empty() {
                            cell.push_str(paragraph.trim());
                            cell.push('\n');
                        }
                    } else {
                        push_word_paragraph(&mut doc, &paragraph, &style, in_list);
                    }
                    paragraph.clear();
                    in_list = false;
                }
                b"w:tc" => {
                    row.push(cell.trim_end().to_string());
                    cell.clear();
                    in_cell = false;
                }
                b"w:tr" => {
                    if !row.is_empty()
                        && let Some(table) = table.as_mut()
                    {
                        table.push(std::mem::take(&mut row));
                    }
                }
                b"w:tbl" => {
                    if let Some(rows) = table.take() {
                        doc.blocks.push(WordBlock::Table(rows));
                    }
                }
                _ => {}
            },
            Ok(Event::Text(text)) => {
                if in_text
                    && let Ok(decoded) = text.decode()
                    && let Ok(unescaped) = quick_xml::escape::unescape(&decoded)
                {
                    paragraph.push_str(&unescaped);
                }
            }
            Ok(Event::GeneralRef(reference)) => {
                if in_text && let Ok(name) = reference.decode() {
                    paragraph.push_str(&resolve_xml_reference(&name));
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    doc
}

fn push_word_paragraph(doc: &mut WordDoc, text: &str, style: &str, list: bool) {
    let text = text.trim();
    if text.is_empty() || doc.blocks.len() >= MAX_WORD_BLOCKS {
        doc.truncated |= doc.blocks.len() >= MAX_WORD_BLOCKS;
        return;
    }
    if let Some(level) = heading_level(style) {
        doc.blocks.push(WordBlock::Heading {
            level,
            text: text.to_string(),
        });
    } else if list {
        doc.blocks.push(WordBlock::ListItem(text.to_string()));
    } else {
        doc.blocks.push(WordBlock::Paragraph(text.to_string()));
    }
}

fn heading_level(style: &str) -> Option<u8> {
    let lower = style.to_ascii_lowercase();
    if lower == "title" {
        return Some(1);
    }
    let digits = lower.strip_prefix("heading").unwrap_or(&lower).trim();
    digits
        .chars()
        .next()
        .and_then(|first| first.to_digit(10))
        .map(|level| u8::try_from(level).unwrap_or(1))
        .filter(|level| (1..=6).contains(level))
}

fn attribute(
    reader: &Reader<&[u8]>,
    element: &quick_xml::events::BytesStart<'_>,
    key: &[u8],
) -> Option<String> {
    for attribute in element.attributes().flatten() {
        if attribute.key.as_ref() == key {
            return attribute
                .decode_and_unescape_value(reader.decoder())
                .ok()
                .map(std::borrow::Cow::into_owned);
        }
    }
    None
}

fn parse_slide(xml: &[u8]) -> Slide {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(true);
    let mut in_text = false;
    let mut current = String::new();
    let mut lines = Vec::new();
    let mut buf = Vec::new();
    loop {
        let event = reader.read_event_into(&mut buf);
        match event {
            Ok(Event::Start(element)) => match element.name().as_ref() {
                b"a:t" => in_text = true,
                b"a:br" => {
                    if !current.trim().is_empty() {
                        lines.push(current.trim().to_string());
                    }
                    current.clear();
                }
                _ => {}
            },
            Ok(Event::End(element)) => {
                if element.name().as_ref() == b"a:t" {
                    if !current.trim().is_empty() {
                        lines.push(current.trim().to_string());
                    }
                    current.clear();
                    in_text = false;
                }
            }
            Ok(Event::Text(text)) => {
                if in_text
                    && let Ok(decoded) = text.decode()
                    && let Ok(unescaped) = quick_xml::escape::unescape(&decoded)
                {
                    current.push_str(&unescaped);
                }
            }
            Ok(Event::GeneralRef(reference)) => {
                if in_text && let Ok(name) = reference.decode() {
                    current.push_str(&resolve_xml_reference(&name));
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    let title = lines.first().cloned().unwrap_or_default();
    let rest = lines.into_iter().skip(1).collect();
    Slide { title, lines: rest }
}

/// 文档级纯文本（复制/导出使用）。
#[must_use]
pub fn plain_text(doc: &OfficeDoc) -> String {
    let mut out = String::new();
    match doc {
        OfficeDoc::Word(word) => append_word(&word.blocks, &mut out),
        OfficeDoc::Sheet(workbook) => {
            for (index, sheet) in workbook.sheets.iter().enumerate() {
                if index > 0 {
                    out.push_str("\n\n");
                }
                out.push_str(&sheet.name);
                out.push('\n');
                for row in &sheet.rows {
                    out.push_str(&row.join("\t"));
                    out.push('\n');
                }
            }
        }
        OfficeDoc::Slides(slides) => {
            for (index, slide) in slides.slides.iter().enumerate() {
                if index > 0 {
                    out.push_str("\n\n");
                }
                let header = format!("## {}\n", index + 1);
                out.push_str(&header);
                if !slide.title.is_empty() {
                    out.push_str(&slide.title);
                    out.push('\n');
                }
                for line in &slide.lines {
                    out.push_str(line);
                    out.push('\n');
                }
            }
        }
        OfficeDoc::Legacy(extension) => {
            let marker = format!(".{extension}");
            out.push_str(&marker);
        }
    }
    out
}

fn append_word(blocks: &[WordBlock], out: &mut String) {
    for block in blocks {
        match block {
            WordBlock::Heading { level, text } => {
                out.push_str(&"#".repeat(usize::from(*level)));
                out.push(' ');
                out.push_str(text);
                out.push_str("\n\n");
            }
            WordBlock::Paragraph(text) | WordBlock::ListItem(text) => {
                out.push_str(text);
                out.push_str("\n\n");
            }
            WordBlock::Table(rows) => {
                for row in rows {
                    out.push_str(&row.join(" | "));
                    out.push('\n');
                }
                out.push('\n');
            }
        }
    }
}

/// 当前工作表转 CSV（简单引号转义）。
#[must_use]
pub fn sheet_csv(sheet: &SheetData) -> String {
    let mut out = String::new();
    for row in &sheet.rows {
        let cells = row
            .iter()
            .map(|cell| {
                if cell.contains(',') || cell.contains('"') || cell.contains('\n') {
                    format!("\"{}\"", cell.replace('"', "\"\""))
                } else {
                    cell.clone()
                }
            })
            .collect::<Vec<_>>();
        out.push_str(&cells.join(","));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{OfficeDoc, OfficeFormat, load_office, plain_text, sheet_csv};
    use std::io::Write as _;
    use zip::write::SimpleFileOptions;

    fn zip_bytes(files: &[(&str, &str)]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default();
        for (name, content) in files {
            writer.start_file(*name, options).expect("start zip entry");
            writer
                .write_all(content.as_bytes())
                .expect("write zip entry");
        }
        writer.finish().expect("finish zip").into_inner()
    }

    fn docx_bytes() -> Vec<u8> {
        zip_bytes(&[(
            "word/document.xml",
            r#"<?xml version="1.0"?>
<w:document xmlns:w="w">
  <w:body>
    <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>标题</w:t></w:r></w:p>
    <w:p><w:r><w:t>正文</w:t></w:r></w:p>
    <w:p><w:pPr><w:numPr/></w:pPr><w:r><w:t>列表项</w:t></w:r></w:p>
    <w:tbl><w:tr><w:tc><w:p><w:r><w:t>A</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>B</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
  </w:body>
</w:document>"#,
        )])
    }

    fn pptx_bytes() -> Vec<u8> {
        zip_bytes(&[
            (
                "ppt/slides/slide1.xml",
                r#"<p:sld xmlns:a="a"><a:t>第一页</a:t><a:t>要点一</a:t></p:sld>"#,
            ),
            (
                "ppt/slides/slide2.xml",
                r#"<p:sld xmlns:a="a"><a:t>第二页</a:t></p:sld>"#,
            ),
        ])
    }

    fn xlsx_bytes() -> Vec<u8> {
        zip_bytes(&[
            (
                "[Content_Types].xml",
                r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#,
            ),
            (
                "_rels/.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
            ),
            (
                "xl/workbook.xml",
                r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            (
                "xl/worksheets/sheet1.xml",
                r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Hello</t></is></c><c r="B1"><v>42</v></c></row></sheetData></worksheet>"#,
            ),
        ])
    }

    #[test]
    fn maps_extensions() {
        assert_eq!(
            OfficeFormat::from_extension("DOCX"),
            Some(OfficeFormat::Word)
        );
        assert_eq!(
            OfficeFormat::from_extension("xlsm"),
            Some(OfficeFormat::Sheet)
        );
        assert_eq!(
            OfficeFormat::from_extension("pptx"),
            Some(OfficeFormat::Slides)
        );
        assert_eq!(
            OfficeFormat::from_extension("doc"),
            Some(OfficeFormat::Legacy)
        );
        assert_eq!(OfficeFormat::from_extension("pdf"), None);
    }

    #[test]
    fn parses_docx_blocks() {
        let OfficeDoc::Word(word) = load_office(&docx_bytes(), "docx").expect("docx") else {
            panic!("word");
        };
        assert!(matches!(
            word.blocks[0],
            super::WordBlock::Heading { level: 1, .. }
        ));
        assert!(matches!(&word.blocks[1], super::WordBlock::Paragraph(text) if text == "正文"));
        assert!(matches!(&word.blocks[2], super::WordBlock::ListItem(text) if text == "列表项"));
        assert!(
            matches!(&word.blocks[3], super::WordBlock::Table(rows) if rows[0] == vec!["A", "B"])
        );
    }

    #[test]
    fn parses_pptx_outline() {
        let OfficeDoc::Slides(slides) = load_office(&pptx_bytes(), "pptx").expect("pptx") else {
            panic!("slides");
        };
        assert_eq!(slides.slides.len(), 2);
        assert_eq!(slides.slides[0].title, "第一页");
        assert_eq!(slides.slides[0].lines, vec!["要点一"]);
        assert_eq!(slides.slides[1].title, "第二页");
    }

    #[test]
    fn parses_xlsx_sheet() {
        let OfficeDoc::Sheet(workbook) = load_office(&xlsx_bytes(), "xlsx").expect("xlsx") else {
            panic!("sheet");
        };
        assert_eq!(workbook.sheets.len(), 1);
        assert_eq!(workbook.sheets[0].name, "Sheet1");
        assert_eq!(workbook.sheets[0].rows[0], vec!["Hello", "42"]);
        assert!(sheet_csv(&workbook.sheets[0]).contains("Hello,42"));
    }

    #[test]
    fn legacy_returns_conversion_hint() {
        let doc = load_office(b"old", "doc").expect("legacy");
        assert_eq!(doc, OfficeDoc::Legacy("doc".to_string()));
        assert!(plain_text(&doc).contains("doc"));
    }

    #[test]
    fn rejects_unsupported_and_oversized() {
        assert!(load_office(b"x", "pdf").is_err());
        let mut big = vec![0; usize::try_from(super::MAX_OFFICE_BYTES + 1).expect("fits")];
        big[0] = 1;
        assert!(load_office(&big, "docx").is_err());
    }
}
