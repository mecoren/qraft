//! PDF 表单填写与标注叠加（rune 壳的写入路径）。
//!
//! - 表单：读取 `AcroForm` 文本 / 复选 / 单选 / 选择域，写回 `/V`（复选/单选同时写
//!   各 widget 的 `/AS`）并置 `NeedAppearances`，让阅读器重建外观流。
//! - 标注：把文本 / 便签 / 高亮 / 删除线直接画进页面内容流（与 Tauri pdf-lib
//!   `applyOverlays` 同语义：坐标按页尺寸换算、写盘后不可再编辑）。
//!
//! 解析与写入都在纯函数里完成，失败返回可读错误，不 panic。

use std::collections::BTreeMap;
use std::fmt::Write as _;

use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};

/// 表单域类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
    Text,
    Checkbox,
    Radio,
    Choice,
}

/// 一个可编辑表单域。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormField {
    pub name: String,
    pub kind: FieldKind,
    /// 文本 / 选择域当前值；复选与单选用选中项的 export value（未选为 `Off`）。
    pub value: String,
    pub read_only: bool,
    /// 单选 / 选择的候选项（export value）。
    pub options: Vec<String>,
}

/// 标注类型（与 Tauri `OverlayKind` 一致）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayKind {
    Text,
    Note,
    Highlight,
    Strike,
}

/// 一条待写入的标注；坐标是页内归一化比例（左上角，0..1，y 自页顶向下）。
#[derive(Clone, Debug, PartialEq)]
pub struct Overlay {
    pub kind: OverlayKind,
    /// 0-based 页下标。
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub text: String,
    /// `#rrggbb`（解析失败回退类型默认色）。
    pub color: String,
    /// 字号（pt），仅文本 / 便签使用。
    pub font_size: f32,
}

/// 默认颜色（对齐 Tauri）。
pub fn default_color(kind: OverlayKind) -> &'static str {
    match kind {
        OverlayKind::Text => "#1f2937",
        OverlayKind::Note => "#f59e0b",
        OverlayKind::Highlight => "#fde047",
        OverlayKind::Strike => "#ef4444",
    }
}

/// 每页尺寸（pt，MediaBox 宽高）。
pub fn page_sizes(bytes: &[u8]) -> Result<Vec<(f32, f32)>, String> {
    let doc = Document::load_mem(bytes).map_err(|error| error.to_string())?;
    if doc.is_encrypted() {
        return Err("encrypted".to_string());
    }
    doc.get_pages()
        .values()
        .map(|id| page_box(&doc, *id))
        .collect()
}

/// 提取指定 1-based 页为新 PDF；重复页号只保留首次出现。
///
/// 只复制页面对象图（跳过 `/Parent`，重建 Pages/Catalog），不保留原文档的
/// 书签、表单与全局命名树；适合「导出选中页」与「拆分」。
pub fn extract_pages(bytes: &[u8], pages: &[u32]) -> Result<Vec<u8>, String> {
    let mut out = Document::with_version("1.5");
    let pages_root = out.add_object(Object::Null);
    let mut kids = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let selected: Vec<u32> = pages
        .iter()
        .copied()
        .filter(|page| seen.insert(*page))
        .collect();
    if selected.is_empty() {
        return Err("no pages selected".to_string());
    }
    append_pages(bytes, &selected, &mut out, pages_root, &mut kids)?;
    finish_document(out, pages_root, &kids)
}

/// 按给定顺序合并多份 PDF；空列表报错。
pub fn merge_documents(documents: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    if documents.is_empty() {
        return Err("no documents to merge".to_string());
    }
    let mut out = Document::with_version("1.5");
    let pages_root = out.add_object(Object::Null);
    let mut kids = Vec::new();
    for bytes in documents {
        append_pages(bytes, &[], &mut out, pages_root, &mut kids)?;
    }
    finish_document(out, pages_root, &kids)
}

fn finish_document(
    mut out: Document,
    pages_root: ObjectId,
    kids: &[Object],
) -> Result<Vec<u8>, String> {
    out.set_object(
        pages_root,
        dictionary! {
            "Type" => "Pages",
            "Kids" => Object::Array(kids.to_vec()),
            "Count" => kids.len() as i64,
        },
    );
    let catalog = out.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_root,
    });
    out.trailer.set("Root", catalog);
    let mut bytes = Vec::new();
    out.save_to(&mut bytes).map_err(|error| error.to_string())?;
    Ok(bytes)
}

fn append_pages(
    bytes: &[u8],
    selected: &[u32],
    out: &mut Document,
    pages_root: ObjectId,
    kids: &mut Vec<Object>,
) -> Result<(), String> {
    let src = Document::load_mem(bytes).map_err(|error| error.to_string())?;
    if src.is_encrypted() {
        return Err("encrypted".to_string());
    }
    let pages = src.get_pages();
    let ids: Vec<ObjectId> = if selected.is_empty() {
        pages.values().copied().collect()
    } else {
        selected
            .iter()
            .map(|page| {
                pages
                    .get(page)
                    .copied()
                    .ok_or_else(|| format!("page {page} out of range"))
            })
            .collect::<Result<_, _>>()?
    };
    let mut map = std::collections::BTreeMap::new();
    for id in ids {
        let new_id = copy_reference(&src, out, id, &mut map);
        if let Ok(dict) = out.get_dictionary_mut(new_id) {
            dict.set("Type", Object::Name(b"Page".to_vec()));
            dict.set("Parent", Object::Reference(pages_root));
        }
        kids.push(Object::Reference(new_id));
    }
    Ok(())
}

fn copy_reference(
    src: &Document,
    out: &mut Document,
    id: ObjectId,
    map: &mut std::collections::BTreeMap<ObjectId, ObjectId>,
) -> ObjectId {
    if let Some(new_id) = map.get(&id) {
        return *new_id;
    }
    let new_id = out.add_object(Object::Null);
    map.insert(id, new_id);
    let copied = src
        .get_object(id)
        .map_or(Object::Null, |object| copy_object(src, out, object, map));
    out.set_object(new_id, copied);
    new_id
}

fn copy_object(
    src: &Document,
    out: &mut Document,
    object: &Object,
    map: &mut std::collections::BTreeMap<ObjectId, ObjectId>,
) -> Object {
    match object {
        Object::Reference(id) => Object::Reference(copy_reference(src, out, *id, map)),
        Object::Dictionary(dict) => Object::Dictionary(copy_dictionary(src, out, dict, map)),
        Object::Array(items) => Object::Array(
            items
                .iter()
                .map(|item| copy_object(src, out, item, map))
                .collect(),
        ),
        Object::Stream(stream) => Object::Stream(Stream::new(
            copy_dictionary(src, out, &stream.dict, map),
            stream.content.clone(),
        )),
        other => other.clone(),
    }
}

fn copy_dictionary(
    src: &Document,
    out: &mut Document,
    dict: &Dictionary,
    map: &mut std::collections::BTreeMap<ObjectId, ObjectId>,
) -> Dictionary {
    let mut copied = Dictionary::new();
    for (key, value) in dict {
        // 页面树由输出文档重建；跳过 Parent 避免把整棵原页面树复制进来。
        if key.as_slice() == b"Parent" {
            continue;
        }
        copied.set(key.clone(), copy_object(src, out, value, map));
    }
    copied
}

/// 读取全部表单域（无表单返回空表）。
pub fn extract_form_fields(bytes: &[u8]) -> Result<Vec<FormField>, String> {
    let doc = Document::load_mem(bytes).map_err(|error| error.to_string())?;
    if doc.is_encrypted() {
        return Err("encrypted".to_string());
    }
    let Some(acro) = acro_form(&doc) else {
        return Ok(Vec::new());
    };
    let mut fields = Vec::new();
    if let Some(array) = acro
        .get(b"Fields")
        .ok()
        .and_then(|object| object.as_array().ok())
    {
        for object in array {
            if let Ok(id) = object.as_reference() {
                collect_fields(&doc, id, None, &mut fields, 0);
            }
        }
    }
    Ok(fields)
}

/// 把表单值写回字节；未知域名忽略。
pub fn apply_form_values(
    bytes: &[u8],
    values: &BTreeMap<String, String>,
) -> Result<Vec<u8>, String> {
    let mut doc = Document::load_mem(bytes).map_err(|error| error.to_string())?;
    if doc.is_encrypted() {
        return Err("encrypted".to_string());
    }
    let Some(acro_id) = acro_form_id(&doc) else {
        return Ok(bytes.to_vec());
    };
    let field_ids = acro_field_ids(&doc, acro_id);
    let mut applied = 0_usize;
    for id in field_ids {
        let Some((name, kind, widget_ids)) = field_meta(&doc, id) else {
            continue;
        };
        let Some(new_value) = values.get(&name) else {
            continue;
        };
        if let Ok(dict) = doc.get_object_mut(id).and_then(Object::as_dict_mut) {
            if kind == FieldKind::Checkbox || kind == FieldKind::Radio {
                dict.set("V", Object::Name(new_value.as_bytes().to_vec()));
            } else {
                dict.set("V", Object::string_literal(new_value.as_str()));
            }
            applied += 1;
        }
        if matches!(kind, FieldKind::Checkbox | FieldKind::Radio) {
            for widget in widget_ids {
                if let Ok(dict) = doc.get_object_mut(widget).and_then(Object::as_dict_mut) {
                    dict.set("AS", Object::Name(new_value.as_bytes().to_vec()));
                }
            }
        }
        if kind == FieldKind::Radio {
            // 单选组：组值已写 /V，各 widget 的 /AS 必须与 export value 对得上。
            set_radio_appearances(&mut doc, id, new_value);
        }
    }
    if applied == 0 {
        return Ok(bytes.to_vec());
    }
    if let Ok(dict) = doc.get_object_mut(acro_id).and_then(Object::as_dict_mut) {
        dict.set("NeedAppearances", Object::Boolean(true));
    }
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(|error| error.to_string())?;
    Ok(out)
}

/// 把标注写入页面内容流；返回新字节。
pub fn apply_overlays(bytes: &[u8], overlays: &[Overlay]) -> Result<Vec<u8>, String> {
    let mut doc = Document::load_mem(bytes).map_err(|error| error.to_string())?;
    if doc.is_encrypted() {
        return Err("encrypted".to_string());
    }
    if overlays.is_empty() {
        return Ok(bytes.to_vec());
    }
    let pages: BTreeMap<u32, ObjectId> = doc.get_pages();
    let mut font_id: Option<ObjectId> = None;
    let mut written = 0_usize;
    for overlay in overlays {
        let Some(page_id) = pages.get(&(overlay.page as u32 + 1)).copied() else {
            continue;
        };
        let Ok((page_width, page_height)) = page_box(&doc, page_id) else {
            continue;
        };
        let color = parse_color(&overlay.color, overlay.kind);
        let mut ops = String::new();
        let x = overlay.x.clamp(0.0, 1.0) * page_width;
        let top = overlay.y.clamp(0.0, 1.0) * page_height;
        let width = (overlay.width.clamp(0.0, 1.0) * page_width).max(2.0);
        let height = (overlay.height.clamp(0.0, 1.0) * page_height).max(2.0);
        let bottom = page_height - top - height;
        match overlay.kind {
            OverlayKind::Highlight => {
                let _ = write!(
                    ops,
                    "q {:.3} {:.3} {:.3} rg {x:.3} {bottom:.3} {width:.3} {height:.3} re f Q\n",
                    color.0, color.1, color.2
                );
            }
            OverlayKind::Strike => {
                let line = (height * 0.12).clamp(0.6, 2.4);
                let mid = height.mul_add(0.5, bottom);
                let _ = write!(
                    ops,
                    "q {:.3} {:.3} {:.3} RG {line:.3} w {x:.3} {mid:.3} m {:.3} {mid:.3} l S Q\n",
                    color.0,
                    color.1,
                    color.2,
                    x + width
                );
            }
            OverlayKind::Text | OverlayKind::Note => {
                let font = font_id.map_or_else(
                    || {
                        let id = doc.add_object(dictionary! {
                            "Type" => "Font",
                            "Subtype" => "Type1",
                            "BaseFont" => "Helvetica",
                        });
                        font_id = Some(id);
                        attach_page_font(&mut doc, page_id, id);
                        id
                    },
                    |id| id,
                );
                let _ = font;
                if matches!(overlay.kind, OverlayKind::Note) {
                    let _ = write!(
                        ops,
                        "q {:.3} {:.3} {:.3} rg {x:.3} {bottom:.3} {width:.3} {height:.3} re f Q\n",
                        color.0, color.1, color.2
                    );
                }
                let size = overlay.font_size.clamp(4.0, 72.0);
                let text = escape_pdf_text(&overlay.text);
                if !text.is_empty() {
                    let baseline = height.mul_add(0.5, bottom);
                    let ink = if matches!(overlay.kind, OverlayKind::Note) {
                        (0.1, 0.1, 0.1)
                    } else {
                        (color.0, color.1, color.2)
                    };
                    let _ = write!(
                        ops,
                        "BT /QraftF1 {size:.2} Tf {:.3} {:.3} {:.3} rg 1 0 0 1 {x:.3} {baseline:.3} Tm ({text}) Tj ET\n",
                        ink.0, ink.1, ink.2
                    );
                }
            }
        }
        let stream_id = doc.add_object(Stream::new(dictionary! {}, ops.into_bytes()));
        append_page_content(&mut doc, page_id, stream_id);
        written += 1;
    }
    if written == 0 {
        return Ok(bytes.to_vec());
    }
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(|error| error.to_string())?;
    Ok(out)
}

/// 页面的 `MediaBox` 宽高（回退 A4）。
fn page_box(doc: &Document, page_id: ObjectId) -> Result<(f32, f32), String> {
    let object = inherited(doc, page_id, b"MediaBox").ok_or_else(|| "no MediaBox".to_string())?;
    let array = object.as_array().map_err(|error| error.to_string())?;
    if array.len() < 4 {
        return Err("bad MediaBox".to_string());
    }
    let value = |index: usize| -> Result<f32, String> {
        let number = array[index]
            .as_float()
            .or_else(|_| array[index].as_i64().map(|v| v as f32));
        number.map_err(|error| error.to_string())
    };
    let (x0, y0, x1, y1) = (value(0)?, value(1)?, value(2)?, value(3)?);
    Ok(((x1 - x0).abs().max(1.0), (y1 - y0).abs().max(1.0)))
}

/// 沿 /Parent 链查找页面继承属性。
fn inherited(doc: &Document, id: ObjectId, key: &[u8]) -> Option<Object> {
    let mut current = id;
    for _ in 0..32 {
        let dict = doc.get_object(current).ok()?.as_dict().ok()?;
        if let Ok(object) = dict.get(key) {
            return Some(object.clone());
        }
        let parent = dict.get(b"Parent").ok()?.as_reference().ok()?;
        current = parent;
    }
    None
}

fn acro_form_id(doc: &Document) -> Option<ObjectId> {
    let catalog = doc.catalog().ok()?;
    catalog.get(b"AcroForm").ok()?.as_reference().ok()
}

fn acro_form(doc: &Document) -> Option<Dictionary> {
    let id = acro_form_id(doc)?;
    doc.get_object(id).ok()?.as_dict().ok().cloned()
}

/// `AcroForm` 顶层域 id（含嵌套 `Kids` 中的命名域）。
fn acro_field_ids(doc: &Document, acro_id: ObjectId) -> Vec<ObjectId> {
    let mut ids = Vec::new();
    if let Some(acro) = doc.get_object(acro_id).ok().and_then(|o| o.as_dict().ok())
        && let Ok(array) = acro.get(b"Fields").and_then(Object::as_array)
    {
        for object in array {
            if let Ok(id) = object.as_reference() {
                descend_fields(doc, id, &mut ids, 0);
            }
        }
    }
    ids
}

fn descend_fields(doc: &Document, id: ObjectId, ids: &mut Vec<ObjectId>, depth: usize) {
    if depth > 16 {
        return;
    }
    let Ok(dict) = doc.get_object(id).and_then(Object::as_dict) else {
        return;
    };
    if dict.get(b"T").is_ok() {
        ids.push(id);
    }
    if let Ok(kids) = dict.get(b"Kids").and_then(Object::as_array) {
        for kid in kids {
            if let Ok(kid_id) = kid.as_reference() {
                descend_fields(doc, kid_id, ids, depth + 1);
            }
        }
    }
}

fn collect_fields(
    doc: &Document,
    id: ObjectId,
    inherited_type: Option<&str>,
    fields: &mut Vec<FormField>,
    depth: usize,
) {
    if depth > 16 {
        return;
    }
    let Ok(dict) = doc.get_object(id).and_then(Object::as_dict) else {
        return;
    };
    let field_type = dict
        .get(b"FT")
        .ok()
        .and_then(|object| object.as_name().ok())
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .or_else(|| inherited_type.map(ToString::to_string));
    let name = dict
        .get(b"T")
        .ok()
        .and_then(|object| object.as_str().ok())
        .map(|raw| String::from_utf8_lossy(raw).into_owned());
    if let Some(name) = name
        && field_type.is_some()
    {
        let flags = dict
            .get(b"Ff")
            .ok()
            .and_then(|object| object.as_i64().ok())
            .unwrap_or(0);
        let kind = match field_type.as_deref() {
            Some("Tx") => Some(FieldKind::Text),
            Some("Ch") => Some(FieldKind::Choice),
            Some("Btn") if flags & 0b1_0000_0000_0000_0000 != 0 => Some(FieldKind::Radio),
            Some("Btn") if flags & 0b100_0000 != 0 => None,
            Some("Btn") => Some(FieldKind::Checkbox),
            _ => None,
        };
        if let Some(kind) = kind {
            let value = dict
                .get(b"V")
                .ok()
                .and_then(object_text)
                .unwrap_or_else(|| "Off".to_string());
            let options = if matches!(kind, FieldKind::Radio | FieldKind::Choice) {
                field_options(doc, id)
            } else {
                Vec::new()
            };
            fields.push(FormField {
                name,
                kind,
                value,
                read_only: flags & 1 != 0,
                options,
            });
        }
    }
    if let Ok(kids) = dict.get(b"Kids").and_then(Object::as_array) {
        for kid in kids {
            if let Ok(kid_id) = kid.as_reference() {
                collect_fields(doc, kid_id, field_type.as_deref(), fields, depth + 1);
            }
        }
    }
}

/// 取值：字符串 / 名称 / 数字。
fn object_text(object: &Object) -> Option<String> {
    object
        .as_str()
        .ok()
        .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
        .or_else(|| {
            object
                .as_name()
                .ok()
                .map(|name| String::from_utf8_lossy(name).into_owned())
        })
}

/// 单选组取 widget 外观字典的键；选择域取 /Opt。
fn field_options(doc: &Document, id: ObjectId) -> Vec<String> {
    let Ok(dict) = doc.get_object(id).and_then(Object::as_dict) else {
        return Vec::new();
    };
    if let Ok(options) = dict.get(b"Opt").and_then(Object::as_array) {
        return options
            .iter()
            .filter_map(|option| match option {
                Object::Array(pair) => pair.first().and_then(object_text),
                other => object_text(other),
            })
            .collect();
    }
    let mut values = Vec::new();
    let kids: Vec<ObjectId> = dict
        .get(b"Kids")
        .ok()
        .and_then(|object| object.as_array().ok())
        .map(|kids| {
            kids.iter()
                .filter_map(|kid| kid.as_reference().ok())
                .collect()
        })
        .unwrap_or_default();
    for kid in kids {
        let Ok(kid_dict) = doc.get_object(kid).and_then(Object::as_dict) else {
            continue;
        };
        let Ok(ap) = kid_dict.get(b"AP").and_then(Object::as_dict) else {
            continue;
        };
        let Ok(normal) = ap.get(b"N").and_then(Object::as_dict) else {
            continue;
        };
        for key in normal.iter().map(|(key, _)| key) {
            let name = String::from_utf8_lossy(key).into_owned();
            if name != "Off" && !values.contains(&name) {
                values.push(name);
            }
        }
    }
    values
}

/// 域名 + 类型 + widget id（写回用）。
fn field_meta(doc: &Document, id: ObjectId) -> Option<(String, FieldKind, Vec<ObjectId>)> {
    let dict = doc.get_object(id).ok()?.as_dict().ok()?;
    let name = dict
        .get(b"T")
        .ok()?
        .as_str()
        .ok()
        .map(|raw| String::from_utf8_lossy(raw).into_owned())?;
    let field_type = dict
        .get(b"FT")
        .ok()
        .and_then(|object| object.as_name().ok())
        .map(|name| String::from_utf8_lossy(name).into_owned())?;
    let flags = dict
        .get(b"Ff")
        .ok()
        .and_then(|object| object.as_i64().ok())
        .unwrap_or(0);
    let kind = match field_type.as_str() {
        "Tx" => FieldKind::Text,
        "Ch" => FieldKind::Choice,
        "Btn" if flags & 0b1_0000_0000_0000_0000 != 0 => FieldKind::Radio,
        "Btn" if flags & 0b100_0000 != 0 => return None,
        "Btn" => FieldKind::Checkbox,
        _ => return None,
    };
    let widgets = dict.get(b"Kids").and_then(Object::as_array).map_or_else(
        |_| vec![id],
        |kids| {
            kids.iter()
                .filter_map(|kid| kid.as_reference().ok())
                .collect()
        },
    );
    Some((name, kind, widgets))
}

fn set_radio_appearances(doc: &mut Document, id: ObjectId, value: &str) {
    let Ok(dict) = doc.get_object(id).and_then(Object::as_dict) else {
        return;
    };
    let widgets: Vec<ObjectId> = dict
        .get(b"Kids")
        .ok()
        .and_then(|object| object.as_array().ok())
        .map(|kids| {
            kids.iter()
                .filter_map(|kid| kid.as_reference().ok())
                .collect()
        })
        .unwrap_or_default();
    for widget in widgets {
        let Ok(widget_dict) = doc.get_object(widget).and_then(Object::as_dict) else {
            continue;
        };
        let export = widget_dict
            .get(b"AP")
            .ok()
            .and_then(|object| object.as_dict().ok())
            .and_then(|ap| ap.get(b"N").ok())
            .and_then(|normal| normal.as_dict().ok())
            .map(|normal| {
                normal
                    .iter()
                    .map(|(key, _)| String::from_utf8_lossy(key).into_owned())
                    .find(|name| name != "Off")
            })
            .flatten();
        let Some(export) = export else {
            continue;
        };
        if export == value
            && let Ok(widget_dict) = doc.get_object_mut(widget).and_then(Object::as_dict_mut)
        {
            widget_dict.set("AS", Object::Name(export.into_bytes()));
        }
    }
}

fn parse_color(hex: &str, kind: OverlayKind) -> (f32, f32, f32) {
    let text = hex.trim().trim_start_matches('#');
    let fallback = default_color(kind);
    let value = if text.len() == 6 {
        u32::from_str_radix(text, 16).ok()
    } else {
        None
    };
    value.map_or_else(
        || parse_color(fallback, kind),
        |value| {
            (
                ((value >> 16) & 0xff) as f32 / 255.0,
                ((value >> 8) & 0xff) as f32 / 255.0,
                (value & 0xff) as f32 / 255.0,
            )
        },
    )
}

/// PDF 字符串转义；标准 Helvetica 不支持的非 ASCII 字符替换为 `?`。
fn escape_pdf_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\n' | '\r' => out.push(' '),
            ' '..='~' => out.push(ch),
            _ => out.push('?'),
        }
    }
    out
}

/// 确保页 `Resources/Font` 含 `/QraftF1`。
fn attach_page_font(doc: &mut Document, page_id: ObjectId, font_id: ObjectId) {
    let resource_object = doc
        .get_object(page_id)
        .ok()
        .and_then(|object| object.as_dict().ok())
        .and_then(|dict| dict.get(b"Resources").ok().cloned())
        .or_else(|| inherited(doc, page_id, b"Resources"));
    let mut resources = resource_object
        .and_then(|object| match object {
            Object::Reference(id) => doc
                .get_object(id)
                .ok()
                .and_then(|resolved| resolved.as_dict().ok())
                .cloned(),
            Object::Dictionary(dict) => Some(dict),
            _ => None,
        })
        .unwrap_or_default();
    let mut fonts = resources
        .get(b"Font")
        .ok()
        .and_then(|object| object.as_dict().ok().cloned())
        .unwrap_or_default();
    fonts.set("QraftF1", Object::Reference(font_id));
    resources.set("Font", Object::Dictionary(fonts));
    if let Ok(dict) = doc.get_object_mut(page_id).and_then(Object::as_dict_mut) {
        dict.set("Resources", Object::Dictionary(resources));
    }
}

/// 把新内容流追加到页面 /Contents（单流 → 数组）。
fn append_page_content(doc: &mut Document, page_id: ObjectId, stream_id: ObjectId) {
    let existing = doc
        .get_object(page_id)
        .ok()
        .and_then(|object| object.as_dict().ok())
        .and_then(|dict| dict.get(b"Contents").ok().cloned());
    let mut contents: Vec<Object> = match existing {
        Some(Object::Array(array)) => array,
        Some(object @ Object::Reference(_)) => vec![object],
        _ => Vec::new(),
    };
    contents.push(Object::Reference(stream_id));
    if let Ok(dict) = doc.get_object_mut(page_id).and_then(Object::as_dict_mut) {
        dict.set("Contents", Object::Array(contents));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 一页 PDF；可选带一个文本表单域和一个复选域。
    fn fixture(with_form: bool) -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let root_pages = doc.new_object_id();
        let content_id = doc.add_object(Stream::new(
            dictionary! {},
            b"BT /F1 18 Tf 72 720 Td (Hello) Tj ET".to_vec(),
        ));
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources = doc.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        });
        let page = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => root_pages,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Contents" => content_id,
            "Resources" => Object::Reference(resources),
        });
        doc.objects.insert(
            root_pages,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page.into()],
                "Count" => 1,
            }),
        );
        let mut catalog = dictionary! {
            "Type" => "Catalog",
            "Pages" => root_pages,
        };
        if with_form {
            let text_field = doc.add_object(dictionary! {
                "Type" => "Annot",
                "Subtype" => "Widget",
                "FT" => "Tx",
                "T" => Object::string_literal("name"),
                "V" => Object::string_literal("old"),
                "Ff" => 0,
                "Rect" => vec![0.into(), 0.into(), 100.into(), 20.into()],
            });
            let check_field = doc.add_object(dictionary! {
                "Type" => "Annot",
                "Subtype" => "Widget",
                "FT" => "Btn",
                "T" => Object::string_literal("agree"),
                "V" => "Off",
                "Ff" => 0,
                "Rect" => vec![0.into(), 0.into(), 10.into(), 10.into()],
            });
            let acro = doc.add_object(dictionary! {
                "Fields" => vec![Object::Reference(text_field), Object::Reference(check_field)],
                "NeedAppearances" => false,
            });
            catalog.set("AcroForm", Object::Reference(acro));
        }
        let catalog_id = doc.add_object(catalog);
        doc.trailer.set("Root", catalog_id);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("save pdf");
        bytes
    }

    #[test]
    fn form_fields_roundtrip() {
        let bytes = fixture(true);
        let fields = extract_form_fields(&bytes).expect("fields");
        assert_eq!(fields.len(), 2);
        assert_eq!(fields[0].name, "name");
        assert_eq!(fields[0].kind, FieldKind::Text);
        assert_eq!(fields[0].value, "old");
        assert_eq!(fields[1].kind, FieldKind::Checkbox);

        let mut values = BTreeMap::new();
        values.insert("name".to_string(), "Qraft".to_string());
        values.insert("agree".to_string(), "Yes".to_string());
        let updated = apply_form_values(&bytes, &values).expect("apply");
        let fields = extract_form_fields(&updated).expect("re-read");
        assert_eq!(fields[0].value, "Qraft");
        assert_eq!(fields[1].value, "Yes");
    }

    #[test]
    fn overlays_append_content_streams() {
        let bytes = fixture(false);
        assert_eq!(page_sizes(&bytes).expect("sizes"), vec![(612.0, 792.0)]);
        let overlays = vec![
            Overlay {
                kind: OverlayKind::Highlight,
                page: 0,
                x: 0.1,
                y: 0.1,
                width: 0.4,
                height: 0.05,
                text: String::new(),
                color: "#fde047".to_string(),
                font_size: 12.0,
            },
            Overlay {
                kind: OverlayKind::Text,
                page: 0,
                x: 0.2,
                y: 0.2,
                width: 0.3,
                height: 0.05,
                text: "Reviewed".to_string(),
                color: "#1f2937".to_string(),
                font_size: 14.0,
            },
        ];
        let updated = apply_overlays(&bytes, &overlays).expect("overlay");
        let doc = Document::load_mem(&updated).expect("reload");
        let page_id = *doc.get_pages().values().next().expect("page");
        let dict = doc
            .get_object(page_id)
            .and_then(Object::as_dict)
            .expect("dict");
        let contents = dict
            .get(b"Contents")
            .and_then(Object::as_array)
            .expect("array");
        assert_eq!(contents.len(), 3, "original + highlight + text streams");
        let font = doc
            .get_object(page_id)
            .and_then(Object::as_dict)
            .and_then(|dict| dict.get(b"Resources"))
            .and_then(Object::as_dict)
            .and_then(|resources| resources.get(b"Font"))
            .and_then(Object::as_dict)
            .expect("font resources");
        assert!(font.get(b"QraftF1").is_ok());
    }

    #[test]
    fn merge_and_split_preserve_page_counts() {
        let merged = merge_documents(&[fixture(false), fixture(false)]).expect("merge");
        assert_eq!(page_sizes(&merged).expect("sizes").len(), 2);

        let split = extract_pages(&merged, &[2]).expect("split page 2");
        assert_eq!(page_sizes(&split).expect("sizes").len(), 1);

        let remerged = merge_documents(&[split.clone(), split]).expect("remerge");
        assert_eq!(page_sizes(&remerged).expect("sizes").len(), 2);

        assert!(extract_pages(&merged, &[3]).is_err());
        assert!(extract_pages(&merged, &[]).is_err());
        assert!(merge_documents(&[]).is_err());
    }

    #[test]
    fn text_is_escaped_and_limited_to_ascii() {
        assert_eq!(escape_pdf_text("a(b)\\c"), "a\\(b\\)\\\\c");
        assert_eq!(escape_pdf_text("中文 ok"), "?? ok");
    }
}
