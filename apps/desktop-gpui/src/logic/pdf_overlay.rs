//! PDF 叠加标注（对齐 Tauri `pdfOverlay.ts` 的增量语义）。
//!
//! 标注不重组页面、不改原内容流：按页追加一段内容流，在页面上方绘制
//! 文本 / 便签 / 高亮 / 删除线。坐标为页内归一化比例（x、宽度、字号相对
//! 页宽，y、高度相对页高），写回时乘以 `MediaBox` 尺寸换算为 PostScript pt。
//!
//! 文本使用标准 14 字体 Helvetica + WinAnsi：单个标注包含 U+00FF 以上字符
//! 时跳过该条并计入 errors（嵌入 CJK 字库体积不可接受），其余标注照常写入。
//! 高亮 / 删除线透明度分别 0.35 / 0.85，与 Tauri 版一致。
//!
//! 加密文档与损坏输入返回可读错误；单条标注失败不阻断整次保存。

use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};

use crate::logic::pdf::page_media_box;

/// 叠加对象类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayKind {
    /// 文本。
    Text,
    /// 便签（以文本形式落在页面上）。
    Note,
    /// 高亮矩形。
    Highlight,
    /// 删除线（窄条矩形）。
    Strike,
}

impl OverlayKind {
    /// 该类型的默认颜色（`#RRGGBB`），与 Tauri `DEFAULT_OVERLAY_COLORS` 一致。
    #[must_use]
    pub const fn default_color(self) -> &'static str {
        match self {
            Self::Text => "#1f2937",
            Self::Note => "#f59e0b",
            Self::Highlight => "#fde047",
            Self::Strike => "#ef4444",
        }
    }
}

/// 单个叠加对象（UI 状态；坐标为页内归一化比例 0~1）。
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayItem {
    /// 稳定 id（UI 选中/删除用）。
    pub id: String,
    /// 类型。
    pub kind: OverlayKind,
    /// 1-based 页号。
    pub page: u32,
    /// 左上角 x（相对页宽）。
    pub x: f32,
    /// 左上角 y（相对页高）。
    pub y: f32,
    /// text / note 的文本内容。
    pub text: String,
    /// 字号（相对页宽；缺省 0.02）。
    pub font_size: Option<f32>,
    /// 高亮 / 删除线宽度（相对页宽；缺省 0.2）。
    pub width: Option<f32>,
    /// 高亮 / 删除线高度（相对页高；缺省 0.03）。
    pub height: Option<f32>,
    /// 16 进制颜色；缺省按类型默认色。
    pub color: Option<String>,
}

impl OverlayItem {
    /// 新建一条带默认尺寸/颜色的标注。
    #[must_use]
    pub fn new(id: impl Into<String>, kind: OverlayKind, page: u32, x: f32, y: f32) -> Self {
        Self {
            id: id.into(),
            kind,
            page,
            x,
            y,
            text: String::new(),
            font_size: None,
            width: None,
            height: None,
            color: None,
        }
    }

    /// 该条标注实际使用的颜色。
    #[must_use]
    pub fn resolved_color(&self) -> Rgb {
        parse_hex_color(
            self.color
                .as_deref()
                .unwrap_or_else(|| self.kind.default_color()),
        )
    }
}

/// 写入结果：成功写出的字节与逐条失败信息。
#[derive(Clone, Debug)]
pub struct OverlayOutcome {
    /// 叠加后的 PDF 字节。
    pub bytes: Vec<u8>,
    /// 被跳过的标注（越界页 / 不可编码文本等）。
    pub errors: Vec<String>,
}

/// 简易 RGB（0~1）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb {
    /// 红。
    pub r: f32,
    /// 绿。
    pub g: f32,
    /// 蓝。
    pub b: f32,
}

/// `#RRGGBB` → RGB；非法输入回退黑色（与 Tauri `hexToRgb` 同语义）。
#[must_use]
pub fn parse_hex_color(hex: &str) -> Rgb {
    let trimmed = hex.trim().trim_start_matches('#');
    if trimmed.len() != 6 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Rgb {
            r: 0.0,
            g: 0.0,
            b: 0.0,
        };
    }
    let r = u8::from_str_radix(&trimmed[0..2], 16).unwrap_or(0);
    let g = u8::from_str_radix(&trimmed[2..4], 16).unwrap_or(0);
    let b = u8::from_str_radix(&trimmed[4..6], 16).unwrap_or(0);
    Rgb {
        r: f32::from(r) / 255.0,
        g: f32::from(g) / 255.0,
        b: f32::from(b) / 255.0,
    }
}

/// 把标注追加到页内容流。
///
/// # Errors
///
/// PDF 加密、无法解析或保存失败时返回错误；单条标注的问题写入
/// [`OverlayOutcome::errors`] 而不终止保存。
pub fn apply_overlays(bytes: &[u8], items: &[OverlayItem]) -> Result<OverlayOutcome, String> {
    if items.is_empty() {
        return Ok(OverlayOutcome {
            bytes: bytes.to_vec(),
            errors: Vec::new(),
        });
    }
    let mut doc = Document::load_mem(bytes).map_err(|error| error.to_string())?;
    if doc.is_encrypted() {
        return Err("encrypted".to_string());
    }
    let pages = doc.get_pages();

    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let gs_highlight = doc.add_object(dictionary! {
        "Type" => "ExtGState",
        "ca" => 0.35_f32,
        "CA" => 0.35_f32,
    });
    let gs_strike = doc.add_object(dictionary! {
        "Type" => "ExtGState",
        "ca" => 0.85_f32,
        "CA" => 0.85_f32,
    });

    let mut errors = Vec::new();
    // 按页聚合，保证同页只追加一段内容流（写入顺序与 items 顺序一致）。
    let mut by_page: Vec<(u32, Vec<&OverlayItem>)> = Vec::new();
    for item in items {
        if !pages.contains_key(&item.page) {
            errors.push(format!("page {}: 不存在", item.page));
            continue;
        }
        if let Some((_, list)) = by_page.iter_mut().find(|(page, _)| *page == item.page) {
            list.push(item);
        } else {
            by_page.push((item.page, vec![item]));
        }
    }

    for (page_no, list) in by_page {
        let Some(page_id) = pages.get(&page_no).copied() else {
            continue;
        };
        let Some((width, height)) = page_media_box(&doc, page_id) else {
            errors.push(format!("page {page_no}: 缺少 MediaBox"));
            continue;
        };
        let mut content = Vec::new();
        for item in list {
            match overlay_ops(item, width, height) {
                Ok(ops) => content.extend(ops),
                Err(error) => errors.push(format!("{}#{}: {error}", kind_name(item.kind), item.id)),
            }
        }
        if content.is_empty() {
            continue;
        }
        let stream_id = doc.add_object(Stream::new(dictionary! {}, content));
        append_contents(&mut doc, page_id, stream_id)?;
        install_resources(&mut doc, page_id, font_id, gs_highlight, gs_strike)?;
    }

    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(|error| error.to_string())?;
    Ok(OverlayOutcome { bytes: out, errors })
}

const fn kind_name(kind: OverlayKind) -> &'static str {
    match kind {
        OverlayKind::Text => "text",
        OverlayKind::Note => "note",
        OverlayKind::Highlight => "highlight",
        OverlayKind::Strike => "strike",
    }
}

/// 单条标注的内容流算子；文本不可编码时返回 `Err`。
fn overlay_ops(item: &OverlayItem, page_width: f32, page_height: f32) -> Result<Vec<u8>, String> {
    if page_width <= 0.0 || page_height <= 0.0 {
        return Err("页面尺寸无效".to_string());
    }
    let color = item.resolved_color();
    let x = item.x.clamp(0.0, 1.0) * page_width;
    let ratio_y = item.y.clamp(0.0, 1.0);

    if matches!(item.kind, OverlayKind::Text | OverlayKind::Note) {
        if item.text.chars().any(|ch| ch as u32 > 0xff) {
            return Err("文本包含 WinAnsi 不可编码字符，已跳过".to_string());
        }
        let font_size = (item.font_size.unwrap_or(0.02).clamp(0.001, 0.5) * page_width).max(1.0);
        let baseline_from_top = font_size.mul_add(0.8, ratio_y * page_height);
        let y = (page_height - baseline_from_top).max(0.0);
        let mut ops = Vec::new();
        push_ascii(
            &mut ops,
            &format!(
                "q\nBT\n/QraftHelv {font_size:.2} Tf\n{} {} {} rg\n1 0 0 1 {x:.2} {y:.2} Tm\n(",
                color.r, color.g, color.b
            ),
        );
        ops.extend(escape_winansi(&item.text));
        push_ascii(&mut ops, ") Tj\nET\nQ\n");
        return Ok(ops);
    }

    let width = item.width.unwrap_or(0.2).clamp(0.0, 1.0) * page_width;
    let height = item.height.unwrap_or(0.03).clamp(0.0, 1.0) * page_height;
    let op = if item.kind == OverlayKind::Highlight {
        let y = ratio_y.mul_add(-page_height, page_height) - height;
        format!(
            "q\n/QraftGS35 gs\n{} {} {} rg\n{x:.2} {y:.2} {width:.2} {height:.2} re\nf\nQ\n",
            color.r, color.g, color.b
        )
    } else {
        let strike_height = (height * 0.08).max(1.2);
        let y = ratio_y.mul_add(-page_height, page_height) - height / 2.0;
        format!(
            "q\n/QraftGS85 gs\n{} {} {} rg\n{x:.2} {y:.2} {width:.2} {strike_height:.2} re\nf\nQ\n",
            color.r, color.g, color.b
        )
    };
    Ok(op.into_bytes())
}

fn push_ascii(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(text.as_bytes());
}

/// `WinAnsi` 文本 → PDF 字面量字节（转义括号、反斜杠与控制字符）。
fn escape_winansi(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for ch in text.chars() {
        let byte = u8::try_from(u32::from(ch)).unwrap_or(b'?');
        match byte {
            b'\\' => out.extend_from_slice(b"\\\\"),
            b'(' => out.extend_from_slice(b"\\("),
            b')' => out.extend_from_slice(b"\\)"),
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'\t' => out.extend_from_slice(b"\\t"),
            0x20..=0x7e | 0x80..=0xff => out.push(byte),
            other => out.extend_from_slice(format!("\\{other:03o}").as_bytes()),
        }
    }
    out
}

/// 把新内容流追加到页 `/Contents`（展开已有数组，保留原流引用）。
fn append_contents(
    doc: &mut Document,
    page_id: ObjectId,
    stream_id: ObjectId,
) -> Result<(), String> {
    let existing = {
        let page = doc
            .get_object(page_id)
            .and_then(Object::as_dict)
            .map_err(|error| error.to_string())?;
        page.get(b"Contents").ok().cloned()
    };
    let mut elements = Vec::new();
    match existing {
        Some(Object::Array(array)) => elements.extend(array),
        Some(Object::Reference(id)) => {
            let expanded = doc
                .get_object(id)
                .ok()
                .and_then(|object| object.as_array().ok())
                .cloned();
            if let Some(array) = expanded {
                elements.extend(array);
            } else {
                elements.push(Object::Reference(id));
            }
        }
        Some(other) => elements.push(other),
        None => {}
    }
    elements.push(Object::Reference(stream_id));
    doc.get_object_mut(page_id)
        .and_then(Object::as_dict_mut)
        .map_err(|error| error.to_string())?
        .set("Contents", Object::Array(elements));
    Ok(())
}

/// 把字体与透明度状态写入页资源；继承的 /Resources 先克隆再展开，避免污染页树。
fn install_resources(
    doc: &mut Document,
    page_id: ObjectId,
    font_id: ObjectId,
    gs_highlight: ObjectId,
    gs_strike: ObjectId,
) -> Result<(), String> {
    let inherited = inherited_object(doc, page_id, b"Resources");
    let mut resources = resolve_dictionary(doc, inherited.as_ref(), 0);
    let font_object = resources.get(b"Font").ok().cloned();
    let mut fonts = resolve_dictionary(doc, font_object.as_ref(), 0);
    fonts.set("QraftHelv", font_id);
    resources.set("Font", Object::Dictionary(fonts));

    let gs_object = resources.get(b"ExtGState").ok().cloned();
    let mut states = resolve_dictionary(doc, gs_object.as_ref(), 0);
    states.set("QraftGS35", gs_highlight);
    states.set("QraftGS85", gs_strike);
    resources.set("ExtGState", Object::Dictionary(states));

    doc.get_object_mut(page_id)
        .and_then(Object::as_dict_mut)
        .map_err(|error| error.to_string())?
        .set("Resources", Object::Dictionary(resources));
    Ok(())
}

/// 沿 `/Parent` 链查找可继承对象（MediaBox / Resources 等）。
fn inherited_object(doc: &Document, mut id: ObjectId, key: &[u8]) -> Option<Object> {
    let mut visited = Vec::new();
    for _ in 0..32 {
        if visited.contains(&id) {
            return None;
        }
        visited.push(id);
        let dict = doc.get_object(id).ok()?.as_dict().ok()?;
        if let Ok(object) = dict.get(key) {
            return Some(object.clone());
        }
        id = dict.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}

/// 把字典或其引用解析成字典副本（浅拷贝；值仍保留引用）。
fn resolve_dictionary(doc: &Document, object: Option<&Object>, depth: u8) -> Dictionary {
    if depth > 16 {
        return Dictionary::new();
    }
    match object {
        Some(Object::Dictionary(dict)) => dict.clone(),
        Some(Object::Reference(id)) => doc
            .get_object(*id)
            .ok()
            .map_or_else(Dictionary::new, |resolved| {
                resolve_dictionary(doc, Some(resolved), depth + 1)
            }),
        _ => Dictionary::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::{OverlayItem, OverlayKind, apply_overlays, escape_winansi, parse_hex_color};
    use lopdf::{Document, Object, Stream, dictionary};

    /// 一页最小 PDF（Helvetica，正文 `Hello`）；`MediaBox` 放在 Pages 节点验证继承。
    fn sample_pdf(inherit_media_box: bool) -> Vec<u8> {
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
        let content_id = doc.add_object(Stream::new(
            dictionary! {},
            b"BT /F1 12 Tf 72 720 Td (Hello) Tj ET".to_vec(),
        ));
        let mut page = dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content_id,
            "Resources" => resources_id,
        };
        let mut pages = dictionary! {
            "Type" => "Pages",
            "Kids" => vec![],
            "Count" => 1,
        };
        if inherit_media_box {
            pages.set("MediaBox", vec![0.into(), 0.into(), 612.into(), 792.into()]);
        } else {
            page.set("MediaBox", vec![0.into(), 0.into(), 612.into(), 792.into()]);
        }
        let leaf_page_id = doc.add_object(page);
        pages.set("Kids", vec![leaf_page_id.into()]);
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("save sample pdf");
        bytes
    }

    fn page_content(doc: &Document) -> String {
        let pages = doc.get_pages();
        let page = doc
            .get_object(*pages.values().next().expect("page"))
            .expect("page object");
        let contents = page
            .as_dict()
            .expect("page dict")
            .get(b"Contents")
            .expect("contents");
        let mut out = Vec::new();
        match contents {
            Object::Reference(id) => {
                out.extend(
                    doc.get_object(*id)
                        .expect("content")
                        .as_stream()
                        .expect("stream")
                        .content
                        .clone(),
                );
            }
            Object::Array(array) => {
                for entry in array {
                    if let Object::Reference(id) = entry {
                        out.extend(
                            doc.get_object(*id)
                                .expect("content")
                                .as_stream()
                                .expect("stream")
                                .content
                                .clone(),
                        );
                    }
                }
            }
            other => out.extend(other.as_stream().expect("stream").content.clone()),
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    #[test]
    fn parses_colors_and_falls_back_to_black() {
        let rgb = parse_hex_color("#ff8000");
        assert!((rgb.r - 1.0).abs() < f32::EPSILON);
        assert!((rgb.g - 128.0 / 255.0).abs() < 0.001);
        assert!(rgb.b.abs() < f32::EPSILON);
        let fallback = parse_hex_color("nope");
        assert_eq!((fallback.r, fallback.g, fallback.b), (0.0, 0.0, 0.0));
    }

    #[test]
    fn escapes_pdf_literal_strings() {
        assert_eq!(escape_winansi("a(b)\\c\n"), b"a\\(b\\)\\\\c\\n");
        assert_eq!(escape_winansi("café"), b"caf\xe9");
    }

    #[test]
    fn appends_text_and_preserves_original_content() {
        let bytes = sample_pdf(false);
        let item = OverlayItem {
            text: "Note (1)".to_string(),
            ..OverlayItem::new("a1", OverlayKind::Text, 1, 0.1, 0.1)
        };
        let outcome = apply_overlays(&bytes, &[item]).expect("apply");
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        let doc = Document::load_mem(&outcome.bytes).expect("reload");
        assert_eq!(doc.get_pages().len(), 1);
        let content = page_content(&doc);
        assert!(content.contains("Hello"), "{content}");
        assert!(content.contains("/QraftHelv"), "{content}");
        assert!(content.contains("(Note \\(1\\)) Tj"), "{content}");
    }

    #[test]
    fn appends_highlight_with_transparency_and_resources() {
        let bytes = sample_pdf(false);
        let item = OverlayItem {
            width: Some(0.25),
            height: Some(0.05),
            ..OverlayItem::new("h1", OverlayKind::Highlight, 1, 0.2, 0.3)
        };
        let outcome = apply_overlays(&bytes, &[item]).expect("apply");
        let doc = Document::load_mem(&outcome.bytes).expect("reload");
        let content = page_content(&doc);
        assert!(content.contains("/QraftGS35 gs"), "{content}");
        assert!(content.contains(" re\nf"), "{content}");
        let pages = doc.get_pages();
        let page = doc
            .get_object(*pages.values().next().expect("page"))
            .expect("page");
        let resources = page
            .as_dict()
            .expect("dict")
            .get(b"Resources")
            .expect("resources");
        let resources = match resources {
            Object::Reference(id) => doc.get_object(*id).expect("resources"),
            other => other,
        };
        let resources = resources.as_dict().expect("resources dict");
        assert!(resources.get(b"ExtGState").is_ok());
    }

    #[test]
    fn inherited_media_box_is_used() {
        let bytes = sample_pdf(true);
        let item = OverlayItem::new("s1", OverlayKind::Strike, 1, 0.1, 0.5);
        let outcome = apply_overlays(&bytes, &[item]).expect("apply");
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
    }

    #[test]
    fn rejects_unencodable_text_per_item() {
        let bytes = sample_pdf(false);
        let items = vec![
            OverlayItem {
                text: "中文".to_string(),
                ..OverlayItem::new("bad", OverlayKind::Note, 1, 0.1, 0.1)
            },
            OverlayItem {
                text: "ok".to_string(),
                ..OverlayItem::new("good", OverlayKind::Text, 1, 0.1, 0.2)
            },
        ];
        let outcome = apply_overlays(&bytes, &items).expect("apply");
        assert_eq!(outcome.errors.len(), 1);
        assert!(outcome.errors[0].contains("bad"), "{:?}", outcome.errors);
        let doc = Document::load_mem(&outcome.bytes).expect("reload");
        let content = page_content(&doc);
        assert!(!content.contains("中文"));
        assert!(content.contains("(ok) Tj"), "{content}");
    }

    #[test]
    fn reports_missing_page_without_failing_save() {
        let bytes = sample_pdf(false);
        let item = OverlayItem::new("p9", OverlayKind::Highlight, 9, 0.1, 0.1);
        let outcome = apply_overlays(&bytes, &[item]).expect("apply");
        assert_eq!(outcome.errors.len(), 1);
        assert!(outcome.errors[0].contains("page 9"), "{:?}", outcome.errors);
        assert_ne!(outcome.bytes.len(), 0);
    }

    #[test]
    fn empty_items_return_input_unchanged() {
        let bytes = sample_pdf(false);
        let outcome = apply_overlays(&bytes, &[]).expect("apply");
        assert_eq!(outcome.bytes, bytes);
        assert_eq!(outcome.errors.len(), 0);
    }
}
