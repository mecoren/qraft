//! Office 写回：把解析后的工作表导出为最小 OOXML（xlsx）。
//!
//! Tauri 版 xlsx 走 `xlsxModel` 导出；GPUI 壳没有单元格编辑器，这里导出
//! 「当前解析模型」：工作表名 + 逐行单元格文本。手写 zip + XML，不引入额外
//! 格式库；Excel 可直接打开，`calamine` 可回读。

// XML 由定长片段拼接，`write!` 与 `format!` 分配次数相同，保留可读的 `format!` 追加。
#![allow(clippy::format_push_string)]

use std::io::{Cursor, Write as _};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::office::Workbook;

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

#[allow(clippy::cast_possible_truncation)] // value % 26 恒在 0..=25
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

/// 工作簿 → xlsx 字节（单元格使用 inlineStr，不建共享字符串表）。
///
/// # Errors
///
/// 工作簿没有工作表时返回错误；zip 写入失败时返回底层错误。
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
    let mut workbook_rels = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<Relationships xmlns=\"{RELS_NS}\">"
    );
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

    #[test]
    fn column_names_follow_excel_convention() {
        assert_eq!(column_name(0), "A");
        assert_eq!(column_name(25), "Z");
        assert_eq!(column_name(26), "AA");
        assert_eq!(column_name(27), "AB");
    }
}
