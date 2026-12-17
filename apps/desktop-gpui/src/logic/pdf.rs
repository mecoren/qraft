//! PDF 解析（CAP-02）：页数、Info 元数据、逐页文本与页面尺寸。
//!
//! GPUI 不内嵌 pdfium/Chromium；页面位图由 `pdf_render` 的纯 Rust `hayro`
//! 栅格化，标注/表单写回在 `pdf_overlay` / `pdf_form`。
//!
//! 解析在后台线程执行；损坏、加密或内容炸弹返回结构化错误，不 panic。

use lopdf::{Document, Object, ObjectId, decode_text_string};

/// 单文件读取上限（与 Tauri `PDF_FILE_MAX_BYTES` 一致）。
pub const MAX_PDF_BYTES: u64 = 100 * 1024 * 1024;

/// Info 字典里展示的元数据。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PdfInfo {
    /// 标题。
    pub title: Option<String>,
    /// 作者。
    pub author: Option<String>,
    /// 主题。
    pub subject: Option<String>,
    /// 创建程序。
    pub creator: Option<String>,
    /// 生成程序。
    pub producer: Option<String>,
    /// 创建日期（PDF 原始格式）。
    pub creation_date: Option<String>,
    /// 修改日期（PDF 原始格式）。
    pub modification_date: Option<String>,
}

/// 打开后的 PDF 只读数据。
#[derive(Clone, Debug)]
pub struct PdfDoc {
    /// 页数。
    pub page_count: usize,
    /// 元数据。
    pub info: PdfInfo,
    /// 逐页文本；解析失败的页保留错误文案。
    pub pages: Vec<Result<String, String>>,
    /// 逐页 `MediaBox` 尺寸（宽, 高，单位 pt）；缺失时用 A4 兜底。
    pub page_sizes: Vec<(f32, f32)>,
}

/// 打开 PDF 字节。
///
/// # Errors
///
/// 超过大小上限、文件加密、语法损坏或页面树无法解析时返回可读错误。
pub fn load_pdf(bytes: &[u8]) -> Result<PdfDoc, String> {
    if bytes.len() as u64 > MAX_PDF_BYTES {
        return Err("file too large".to_string());
    }
    let doc = Document::load_mem(bytes).map_err(|error| error.to_string())?;
    if doc.is_encrypted() {
        return Err("encrypted".to_string());
    }
    let page_ids = doc.get_pages();
    let numbers: Vec<u32> = page_ids.keys().copied().collect();
    let page_sizes = numbers
        .iter()
        .map(|number| {
            page_ids
                .get(number)
                .and_then(|id| page_media_box(&doc, *id))
                .unwrap_or((595.0, 842.0))
        })
        .collect();
    // 按页抽取：`extract_text_chunks` 会把同页不同字体的文本拆成多个 chunk，
    // 直接当页用会让 `pages` 长度超过 `page_count`；这里逐页合并。
    let pages = numbers
        .iter()
        .map(|number| {
            doc.extract_text(&[*number])
                .map(|text| text.replace("\r\n", "\n").trim().to_string())
                .map_err(|error| error.to_string())
        })
        .collect();
    Ok(PdfDoc {
        page_count: numbers.len(),
        info: read_info(&doc),
        pages,
        page_sizes,
    })
}

/// 解析页面的 `MediaBox` 尺寸；沿 `/Parent` 链继承，宽高取正。
#[must_use]
pub fn page_media_box(doc: &Document, mut page_id: ObjectId) -> Option<(f32, f32)> {
    let mut visited = Vec::new();
    for _ in 0..32 {
        if visited.contains(&page_id) {
            return None;
        }
        visited.push(page_id);
        let dict = doc.get_object(page_id).ok()?.as_dict().ok()?;
        if let Ok(media_box) = dict.get(b"MediaBox") {
            let array = match media_box {
                Object::Reference(id) => doc.get_object(*id).ok()?.as_array().ok()?,
                other => other.as_array().ok()?,
            };
            if array.len() < 4 {
                return None;
            }
            let values: Vec<f32> = array
                .iter()
                .take(4)
                .filter_map(|entry| entry.as_float().ok())
                .collect();
            if values.len() < 4 {
                return None;
            }
            let width = (values[2] - values[0]).abs();
            let height = (values[3] - values[1]).abs();
            if width > 0.0 && height > 0.0 {
                return Some((width, height));
            }
            return None;
        }
        page_id = dict.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}

fn read_info(doc: &Document) -> PdfInfo {
    let Some(info) = doc.trailer.get(b"Info").ok() else {
        return PdfInfo::default();
    };
    let resolved = match info {
        Object::Reference(id) => doc.get_object(*id).ok(),
        other => Some(other),
    };
    let Some(dict) = resolved.and_then(|object| object.as_dict().ok()) else {
        return PdfInfo::default();
    };
    PdfInfo {
        title: field(dict, b"Title"),
        author: field(dict, b"Author"),
        subject: field(dict, b"Subject"),
        creator: field(dict, b"Creator"),
        producer: field(dict, b"Producer"),
        creation_date: field(dict, b"CreationDate"),
        modification_date: field(dict, b"ModDate"),
    }
}

fn field(dict: &lopdf::Dictionary, key: &[u8]) -> Option<String> {
    dict.get(key)
        .ok()
        .and_then(|object| decode_text_string(object).ok())
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

/// 全文导出：逐页文本用空行分隔，页内保留原始换行。
#[must_use]
pub fn export_text(doc: &PdfDoc) -> String {
    let mut out = String::new();
    for (index, page) in doc.pages.iter().enumerate() {
        if index > 0 {
            out.push_str("\n\n");
        }
        match page {
            Ok(text) => out.push_str(text),
            Err(error) => {
                let marker = format!("[page {}] {error}", index + 1);
                out.push_str(&marker);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{export_text, load_pdf};
    use lopdf::{Document, Object, Stream, dictionary};

    /// 构造一页最小 PDF（Helvetica，正文 `text`）。
    fn sample_pdf(text: &str) -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        });
        let content = format!("BT /F1 12 Tf 72 720 Td ({text}) Tj ET");
        let content_id = doc.add_object(Stream::new(dictionary! {}, content.into_bytes()));
        let leaf_page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Contents" => content_id,
            "Resources" => resources_id,
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![leaf_page_id.into()],
                "Count" => 1,
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);
        let info_id = doc.add_object(dictionary! {
            "Title" => lopdf::text_string("示例文档"),
            "Author" => lopdf::text_string("Qraft"),
        });
        doc.trailer.set("Info", info_id);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("save sample pdf");
        bytes
    }

    #[test]
    fn reads_page_count_text_and_info() {
        let doc = load_pdf(&sample_pdf("Hello PDF")).expect("load pdf");
        assert_eq!(doc.page_count, 1);
        assert_eq!(doc.info.title.as_deref(), Some("示例文档"));
        assert_eq!(doc.info.author.as_deref(), Some("Qraft"));
        let text = doc.pages[0].as_ref().expect("page text");
        assert!(text.contains("Hello PDF"), "{text}");
    }

    #[test]
    fn export_text_joins_pages() {
        let doc = load_pdf(&sample_pdf("A")).expect("load pdf");
        let text = export_text(&doc);
        assert_eq!(text, "A");
    }

    #[test]
    fn rejects_malformed_bytes() {
        let error = load_pdf(b"not a pdf").expect_err("must fail");
        assert_ne!(error.as_str(), "");
    }

    #[test]
    fn rejects_encrypted_flag() {
        let mut doc = Document::with_version("1.5");
        let encrypt_id = doc.add_object(dictionary! { "Filter" => "Standard" });
        doc.trailer.set("Encrypt", encrypt_id);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("save");
        let error = load_pdf(&bytes).expect_err("encrypted must fail");
        assert_eq!(error, "encrypted");
    }
}
