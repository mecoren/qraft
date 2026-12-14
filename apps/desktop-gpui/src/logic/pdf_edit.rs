//! PDF 页面重组（提取 / 合并）。
//!
//! 只复制页面对象图并重建 Pages/Catalog，不保留原文档的书签、表单与全局
//! 命名树；适合「导出选中页」与「合并多份文档」。加密文档与损坏输入返回
//! 可读错误，不 panic。渲染仍走 `logic::pdf_render`，两者互不依赖。

use std::collections::{BTreeMap, BTreeSet};

use lopdf::{Dictionary, Document, Object, ObjectId, Stream, dictionary};

/// 每页尺寸（pt，MediaBox 宽高）。
///
/// # Errors
///
/// 文档无法解析、加密或页面缺少有效 MediaBox 时返回错误。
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
/// # Errors
///
/// 页号为空、越界、文档加密或保存失败时返回错误。
pub fn extract_pages(bytes: &[u8], pages: &[u32]) -> Result<Vec<u8>, String> {
    let mut out = Document::with_version("1.5");
    let pages_root = out.add_object(Object::Null);
    let mut kids = Vec::new();
    let mut seen = BTreeSet::new();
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
///
/// # Errors
///
/// 文档列表为空、任一文档加密/损坏或保存失败时返回错误。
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
    let mut map = BTreeMap::new();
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
    map: &mut BTreeMap<ObjectId, ObjectId>,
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
    map: &mut BTreeMap<ObjectId, ObjectId>,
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
    map: &mut BTreeMap<ObjectId, ObjectId>,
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

/// 解析页码范围文本（1-based），支持 `1-3,5,8-`。
///
/// 空文本表示全部页；开放区间 `8-` 表示到末页。
///
/// # Errors
///
/// 页码为 0、超出总页数、区间反向或文本无法解析时返回错误。
pub fn parse_page_range(input: &str, page_count: usize) -> Result<Vec<u32>, String> {
    let text = input.trim();
    if text.is_empty() {
        return Ok((1..=u32::try_from(page_count).unwrap_or(0)).collect());
    }
    let mut pages = Vec::new();
    for part in text.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((start, end)) = part.split_once('-') {
            let start = if start.trim().is_empty() {
                1
            } else {
                start
                    .trim()
                    .parse::<u32>()
                    .map_err(|_| format!("invalid page: {part}"))?
            };
            let end = if end.trim().is_empty() {
                u32::try_from(page_count).unwrap_or(0)
            } else {
                end.trim()
                    .parse::<u32>()
                    .map_err(|_| format!("invalid page: {part}"))?
            };
            if start == 0 || end == 0 || start > end {
                return Err(format!("invalid range: {part}"));
            }
            for page in start..=end {
                if page as usize > page_count {
                    return Err(format!("page {page} out of range"));
                }
                pages.push(page);
            }
        } else {
            let page = part
                .parse::<u32>()
                .map_err(|_| format!("invalid page: {part}"))?;
            if page == 0 || page as usize > page_count {
                return Err(format!("page {page} out of range"));
            }
            pages.push(page);
        }
    }
    if pages.is_empty() {
        return Err("no pages selected".to_string());
    }
    Ok(pages)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::pdf::load_pdf;

    /// 两页 PDF（第二页文本不同），用于页数与顺序断言。
    fn fixture(pages: usize) -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let root_pages = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources = doc.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        });
        let mut kids = Vec::new();
        for index in 0..pages {
            let content = doc.add_object(Stream::new(
                dictionary! {},
                format!("BT /F1 18 Tf 72 720 Td (Page {}) Tj ET", index + 1).into_bytes(),
            ));
            let page = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => root_pages,
                "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
                "Contents" => content,
                "Resources" => Object::Reference(resources),
            });
            kids.push(Object::Reference(page));
        }
        doc.objects.insert(
            root_pages,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => kids,
                "Count" => pages as i64,
            }),
        );
        let catalog = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => root_pages,
        });
        doc.trailer.set("Root", catalog);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("save pdf");
        bytes
    }

    fn page_count(bytes: &[u8]) -> usize {
        load_pdf(bytes).expect("parse pdf").page_count
    }

    #[test]
    fn merge_and_split_preserve_page_counts() {
        let merged =
            merge_documents(&[fixture(2), fixture(3)]).expect("merge preserves both documents");
        assert_eq!(page_count(&merged), 5);

        let extracted = extract_pages(&fixture(4), &[2, 4]).expect("extract");
        assert_eq!(page_count(&extracted), 2);

        let reordered = extract_pages(&fixture(3), &[3, 1, 3]).expect("dedupe + order");
        assert_eq!(page_count(&reordered), 2);
    }

    #[test]
    fn extract_rejects_empty_or_out_of_range() {
        let fixture = fixture(2);
        assert!(extract_pages(&fixture, &[]).is_err());
        assert!(extract_pages(&fixture, &[3]).is_err());
        assert!(merge_documents(&[]).is_err());
    }

    #[test]
    fn page_sizes_follow_mediabox() {
        let sizes = page_sizes(&fixture(1)).expect("sizes");
        assert_eq!(sizes.len(), 1);
        assert!((sizes[0].0 - 612.0).abs() < 0.5);
        assert!((sizes[0].1 - 792.0).abs() < 0.5);
    }

    #[test]
    fn page_range_parses_lists_and_open_ranges() {
        assert_eq!(
            parse_page_range("1-3,5,8-", 10).expect("range"),
            vec![1, 2, 3, 5, 8, 9, 10]
        );
        assert_eq!(
            parse_page_range("  ", 3).expect("empty means all"),
            vec![1, 2, 3]
        );
        assert_eq!(parse_page_range("-2", 5).expect("open start"), vec![1, 2]);
    }

    #[test]
    fn page_range_rejects_zero_reversed_and_out_of_bounds() {
        assert!(parse_page_range("0", 3).is_err());
        assert!(parse_page_range("3-1", 3).is_err());
        assert!(parse_page_range("4", 3).is_err());
        assert!(parse_page_range("a", 3).is_err());
        assert!(parse_page_range(",", 3).is_err());
    }
}
