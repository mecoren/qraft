//! Office 写回：把解析后的内容导出为最小 OOXML（xlsx / docx）。
//!
//! Tauri 版 docx 走 contenteditable + 导出、xlsx 走 `xlsxModel` 导出；rune 壳没有富文本
//! 编辑器，这里导出「当前解析模型」：工作表逐行单元格、Word 标题/段落/列表/表格。
//! 手写 zip + XML，不引入额外格式库；Excel / Word 均可直接打开。

// XML 由定长片段拼接，`write!` 与 `format!` 分配次数相同，保留可读的 `format!` 追加。
#![allow(clippy::format_push_string)]

use std::collections::BTreeMap;
use std::io::{Cursor, Write as _};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::office::{SheetData, WordBlock, Workbook};

/// 把单元格编辑覆盖层合并进工作簿副本；未编辑的工作表保持原样。
#[must_use]
pub fn merged_workbook(workbook: &Workbook, edits: &BTreeMap<usize, Vec<Vec<String>>>) -> Workbook {
    let mut merged = workbook.clone();
    for (index, rows) in edits {
        if let Some(sheet) = merged.sheets.get_mut(*index) {
            sheet.rows.clone_from(rows);
        }
    }
    merged
}

/// 写入一个单元格：首次编辑时从原表复制行，短行按需补空串。
pub fn set_sheet_cell(
    edits: &mut BTreeMap<usize, Vec<Vec<String>>>,
    sheet: &SheetData,
    sheet_index: usize,
    row: usize,
    column: usize,
    value: String,
) {
    let rows = edits
        .entry(sheet_index)
        .or_insert_with(|| sheet.rows.clone());
    if rows.len() <= row {
        rows.resize(row + 1, Vec::new());
    }
    let cells = &mut rows[row];
    if cells.len() <= column {
        cells.resize(column + 1, String::new());
    }
    cells[column] = value;
}

fn zip_files(files: &[(&str, String)]) -> Result<Vec<u8>, String> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, content) in files {
        writer
            .start_file(*name, options)
            .map_err(|error| error.to_string())?;
        writer
            .write_all(content.as_bytes())
            .map_err(|error| error.to_string())?;
    }
    let cursor = writer.finish().map_err(|error| error.to_string())?;
    Ok(cursor.into_inner())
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

fn column_name(index: usize) -> String {
    let mut name = String::new();
    let mut value = index;
    loop {
        let digit = (value % 26) as u8;
        name.insert(0, char::from(b'A' + digit));
        if value < 26 {
            break;
        }
        value = value / 26 - 1;
    }
    name
}

const RELS_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const OFFICE_DOCUMENT_REL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";
const WORKSHEET_REL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet";
const STYLES_REL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles";

/// 工作簿 → xlsx 字节（单元格使用 inlineStr，不建共享字符串表）。
pub fn workbook_to_xlsx(workbook: &Workbook) -> Result<Vec<u8>, String> {
    if workbook.sheets.is_empty() {
        return Err("workbook has no sheets".to_string());
    }
    let mut content_types = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
<Default Extension=\"xml\" ContentType=\"application/xml\"/>\
<Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>",
    );
    for index in 1..=workbook.sheets.len() {
        content_types.push_str(&format!(
            "<Override PartName=\"/xl/worksheets/sheet{index}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"
        ));
    }
    content_types.push_str("</Types>");

    let mut sheets_xml = String::new();
    let mut workbook_rels = String::from(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<Relationships xmlns=\"{RELS_NS}\">"
    ));
    for (index, sheet) in workbook.sheets.iter().enumerate() {
        let id = index + 1;
        let name = if sheet.name.trim().is_empty() {
            format!("Sheet{id}")
        } else {
            sheet.name.clone()
        };
        sheets_xml.push_str(&format!(
            "<sheet name=\"{}\" sheetId=\"{id}\" r:id=\"rId{id}\"/>",
            xml_escape(&name)
        ));
        workbook_rels.push_str(&format!(
            "<Relationship Id=\"rId{id}\" Type=\"{WORKSHEET_REL}\" Target=\"worksheets/sheet{id}.xml\"/>"
        ));
    }
    workbook_rels.push_str("</Relationships>");

    let workbook_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" \
xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">\
<sheets>{sheets_xml}</sheets></workbook>"
    );
    let root_rels = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<Relationships xmlns=\"{RELS_NS}\">\
<Relationship Id=\"rId1\" Type=\"{OFFICE_DOCUMENT_REL}\" Target=\"xl/workbook.xml\"/>\
</Relationships>"
    );

    let mut files: Vec<(&str, String)> = vec![
        ("[Content_Types].xml", content_types),
        ("_rels/.rels", root_rels),
        ("xl/workbook.xml", workbook_xml),
        ("xl/_rels/workbook.xml.rels", workbook_rels),
    ];
    // sheet 名称需要与临时字符串同生命周期：先把名字与内容配好再借用。
    let mut sheet_files: Vec<(String, String)> = Vec::new();
    for (index, sheet) in workbook.sheets.iter().enumerate() {
        let mut rows = String::new();
        for (row_index, row) in sheet.rows.iter().enumerate() {
            let number = row_index + 1;
            rows.push_str(&format!("<row r=\"{number}\">"));
            for (column, cell) in row.iter().enumerate() {
                if cell.is_empty() {
                    continue;
                }
                let reference = format!("{}{number}", column_name(column));
                rows.push_str(&format!(
                    "<c r=\"{reference}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
                    xml_escape(cell)
                ));
            }
            rows.push_str("</row>");
        }
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\
<sheetData>{rows}</sheetData></worksheet>"
        );
        sheet_files.push((format!("xl/worksheets/sheet{}.xml", index + 1), xml));
    }
    for (name, content) in &sheet_files {
        files.push((name.as_str(), content.clone()));
    }
    zip_files(&files)
}

/// Word 块 → docx 字节。
pub fn word_to_docx(blocks: &[WordBlock]) -> Result<Vec<u8>, String> {
    let mut body = String::new();
    for block in blocks {
        match block {
            WordBlock::Heading { level, text } => {
                let style = format!("Heading{}", (*level).clamp(1, 3));
                body.push_str(&format!(
                    "<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                    xml_escape(text)
                ));
            }
            WordBlock::Paragraph(text) => {
                body.push_str(&format!(
                    "<w:p><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                    xml_escape(text)
                ));
            }
            WordBlock::ListItem(text) => {
                body.push_str(&format!(
                    "<w:p><w:pPr><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"1\"/></w:numPr></w:pPr><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                    xml_escape(text)
                ));
            }
            WordBlock::Table(rows) => {
                body.push_str("<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/></w:tblPr>");
                for row in rows {
                    body.push_str("<w:tr>");
                    for cell in row {
                        body.push_str(&format!(
                            "<w:tc><w:tcPr><w:tcW w:w=\"0\" w:type=\"auto\"/></w:tcPr>\
<w:p><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p></w:tc>",
                            xml_escape(cell)
                        ));
                    }
                    body.push_str("</w:tr>");
                }
                body.push_str("</w:tbl>");
            }
        }
    }
    let document_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:body>{body}<w:sectPr/></w:body></w:document>"
    );
    let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
<Default Extension=\"xml\" ContentType=\"application/xml\"/>\
<Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
<Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
</Types>";
    let root_rels = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<Relationships xmlns=\"{RELS_NS}\">\
<Relationship Id=\"rId1\" Type=\"{OFFICE_DOCUMENT_REL}\" Target=\"word/document.xml\"/>\
</Relationships>"
    );
    let document_rels = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<Relationships xmlns=\"{RELS_NS}\">\
<Relationship Id=\"rId1\" Type=\"{STYLES_REL}\" Target=\"styles.xml\"/>\
</Relationships>"
    );
    let mut styles = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>",
    );
    for (level, size) in [(1_u32, 32_u32), (2, 28), (3, 26)] {
        styles.push_str(&format!(
            "<w:style w:type=\"paragraph\" w:styleId=\"Heading{level}\">\
<w:name w:val=\"heading {level}\"/><w:basedOn w:val=\"Normal\"/>\
<w:pPr><w:outlineLvl w:val=\"{}\"/></w:pPr>\
<w:rPr><w:b/><w:sz w:val=\"{size}\"/></w:rPr></w:style>",
            level - 1
        ));
    }
    styles.push_str("</w:styles>");
    let numbering = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>
<w:numbering xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:abstractNum w:abstractNumId=\"0\"><w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"bullet\"/><w:lvlText w:val=\"•\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"720\" w:hanging=\"360\"/></w:pPr></w:lvl></w:abstractNum><w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num></w:numbering>";
    zip_files(&[
        ("[Content_Types].xml", content_types.to_string()),
        ("_rels/.rels", root_rels),
        ("word/document.xml", document_xml),
        ("word/_rels/document.xml.rels", document_rels),
        ("word/styles.xml", styles),
        ("word/numbering.xml", numbering.to_string()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::office::{OfficeDoc, SheetData, load_office};

    #[test]
    fn xlsx_export_roundtrips_through_calamine() {
        let workbook = Workbook {
            sheets: vec![SheetData {
                name: "Data".to_string(),
                rows: vec![
                    vec!["name".to_string(), "value".to_string()],
                    vec!["Qraft".to_string(), "42".to_string()],
                ],
                total_rows: 2,
                total_cols: 2,
                truncated: false,
            }],
            truncated: false,
        };
        let bytes = workbook_to_xlsx(&workbook).expect("xlsx");
        let parsed = load_office(&bytes, "xlsx").expect("reload xlsx");
        let OfficeDoc::Sheet(restored) = parsed else {
            panic!("not a sheet");
        };
        assert_eq!(restored.sheets.len(), 1);
        assert_eq!(restored.sheets[0].name, "Data");
        assert_eq!(restored.sheets[0].rows[0], vec!["name", "value"]);
        assert_eq!(restored.sheets[0].rows[1], vec!["Qraft", "42"]);
    }

    fn two_sheet_workbook() -> Workbook {
        Workbook {
            sheets: vec![
                SheetData {
                    name: "Data".to_string(),
                    rows: vec![vec!["a".to_string(), "b".to_string()]],
                    total_rows: 1,
                    total_cols: 2,
                    truncated: false,
                },
                SheetData {
                    name: "Keep".to_string(),
                    rows: vec![vec!["keep".to_string()]],
                    total_rows: 1,
                    total_cols: 1,
                    truncated: false,
                },
            ],
            truncated: false,
        }
    }

    #[test]
    fn sheet_edits_merge_only_touched_sheet_and_roundtrip() {
        let original = two_sheet_workbook();
        let mut edits = BTreeMap::new();
        edits.insert(0, vec![vec!["edited".to_string(), "2".to_string()]]);

        let merged = merged_workbook(&original, &edits);
        assert_eq!(merged.sheets[0].rows[0], vec!["edited", "2"]);
        assert_eq!(merged.sheets[1].rows[0], vec!["keep"]);
        assert_eq!(original.sheets[0].rows[0], vec!["a", "b"]);

        let bytes = workbook_to_xlsx(&merged).expect("xlsx");
        let OfficeDoc::Sheet(restored) = load_office(&bytes, "xlsx").expect("reload xlsx") else {
            panic!("not a sheet");
        };
        assert_eq!(restored.sheets.len(), 2, "导出保留全部工作表");
        assert_eq!(restored.sheets[0].rows[0], vec!["edited", "2"]);
        assert_eq!(restored.sheets[1].rows[0], vec!["keep"]);
    }

    #[test]
    fn set_sheet_cell_extends_short_rows_without_losing_neighbors() {
        let workbook = two_sheet_workbook();
        let sheet = &workbook.sheets[0];
        let mut edits = BTreeMap::new();
        set_sheet_cell(&mut edits, sheet, 0, 0, 1, "changed".to_string());
        assert_eq!(edits[&0][0], vec!["a", "changed"]);

        set_sheet_cell(&mut edits, sheet, 0, 0, 3, "tail".to_string());
        assert_eq!(edits[&0][0], vec!["a", "changed", "", "tail"]);
    }

    #[test]
    fn docx_export_roundtrips_through_parser() {
        let blocks = vec![
            WordBlock::Heading {
                level: 1,
                text: "Report".to_string(),
            },
            WordBlock::Paragraph("Hello <World> & Qraft".to_string()),
            WordBlock::ListItem("first".to_string()),
            WordBlock::Table(vec![vec!["a".to_string(), "b".to_string()]]),
        ];
        let bytes = word_to_docx(&blocks).expect("docx");
        let parsed = load_office(&bytes, "docx").expect("reload docx");
        let OfficeDoc::Word(word) = parsed else {
            panic!("not a word document");
        };
        assert!(matches!(
            &word.blocks[0],
            WordBlock::Heading { level: 1, text } if text == "Report"
        ));
        assert!(
            matches!(
                &word.blocks[1],
                WordBlock::Paragraph(text) if text == "Hello <World> & Qraft"
            ),
            "{:?}",
            word.blocks
        );
        assert!(matches!(&word.blocks[2], WordBlock::ListItem(text) if text == "first"));
        assert!(matches!(&word.blocks[3], WordBlock::Table(rows) if rows[0][0] == "a"));
    }

    #[test]
    fn column_names_follow_excel_convention() {
        assert_eq!(column_name(0), "A");
        assert_eq!(column_name(25), "Z");
        assert_eq!(column_name(26), "AA");
        assert_eq!(column_name(27), "AB");
    }
}
