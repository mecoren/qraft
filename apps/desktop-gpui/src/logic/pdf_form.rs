//! PDF `AcroForm` 表单域读写（对齐 Tauri `pdfForm.ts`）。
//!
//! 递归遍历 `/AcroForm /Fields`：支持文本、复选、单选组、下拉与选项列表；
//! 域名取 fully-qualified name（父域 `/T` 以 `.` 连接），可继承 `/FT`、`/Ff`。
//! 写回只设置 `/V` 与 `NeedAppearances`（不自建外观流），由阅读器在打开时
//! 排版——与 Tauri 版「不可编码值」分支同口径；值本身可被所有标准阅读器回读。
//!
//! 加密/损坏输入返回可读错误；单个域写入失败计入 errors，不阻断其余域。

use std::collections::BTreeMap;

use lopdf::{Dictionary, Document, Object, ObjectId, StringFormat, decode_text_string};

/// 表单域类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
    /// 文本。
    Text,
    /// 复选框。
    Checkbox,
    /// 单选组。
    Radio,
    /// 下拉框。
    Dropdown,
    /// 选项列表。
    OptionList,
    /// 按钮（无值，仅展示）。
    Button,
    /// 签名域（只读识别，不写入）。
    Signature,
}

/// 单个表单域的 UI 描述。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormField {
    /// fully-qualified 域名（唯一键）。
    pub name: String,
    /// 展示名：层级最后一段；短名冲突时回退全名。
    pub label: String,
    /// 类型。
    pub kind: FieldKind,
    /// 只读域（签名/计算域等）。
    pub read_only: bool,
    /// 文本值 / 复选 `Yes`|`Off` / 单选与下拉的已选 export value。
    pub value: String,
    /// 复选当前是否选中。
    pub checked: Option<bool>,
    /// 单选 / 下拉 / 选项列表的可选项（单选为 export values）。
    pub options: Vec<String>,
}

/// 表单写回结果。
#[derive(Clone, Debug)]
pub struct FormOutcome {
    /// 写回后的 PDF 字节。
    pub bytes: Vec<u8>,
    /// 被跳过的域（名称 + 原因）。
    pub errors: Vec<String>,
}

/// 表单面板初始值：复选存 `true`/`false`，按钮域不参与。
#[must_use]
pub fn initial_values(fields: &[FormField]) -> BTreeMap<String, String> {
    let mut values = BTreeMap::new();
    for field in fields {
        match field.kind {
            FieldKind::Button | FieldKind::Signature => {}
            FieldKind::Checkbox => {
                values.insert(
                    field.name.clone(),
                    if field.checked == Some(true) {
                        "true".to_string()
                    } else {
                        "false".to_string()
                    },
                );
            }
            _ => {
                values.insert(field.name.clone(), field.value.clone());
            }
        }
    }
    values
}

/// 表单值是否有别于初始值。
#[must_use]
pub fn has_changed(fields: &[FormField], values: &BTreeMap<String, String>) -> bool {
    let initial = initial_values(fields);
    initial
        .iter()
        .any(|(key, value)| values.get(key).is_some_and(|current| current != value))
}

/// 枚举 `AcroForm` 域；无表单返回空列表。
///
/// # Errors
///
/// PDF 加密、解析失败或对象结构损坏时返回错误。
pub fn extract_fields(bytes: &[u8]) -> Result<Vec<FormField>, String> {
    let doc = Document::load_mem(bytes).map_err(|error| error.to_string())?;
    if doc.is_encrypted() {
        return Err("encrypted".to_string());
    }
    let entries = collect_entries(&doc);
    let mut fields: Vec<FormField> = entries
        .into_iter()
        .map(|entry| FormField {
            name: entry.name,
            label: entry.short_label,
            kind: entry.kind,
            read_only: entry.read_only,
            value: entry.value,
            checked: entry.checked,
            options: entry.options,
        })
        .collect();
    dedupe_labels(&mut fields);
    Ok(fields)
}

/// 把表单值写回 PDF 字节；未知域忽略，非法选项逐域报错。
///
/// # Errors
///
/// PDF 加密、解析失败或保存失败时返回错误。
pub fn apply_values(
    bytes: &[u8],
    values: &BTreeMap<String, String>,
) -> Result<FormOutcome, String> {
    if values.is_empty() {
        return Ok(FormOutcome {
            bytes: bytes.to_vec(),
            errors: Vec::new(),
        });
    }
    let mut doc = Document::load_mem(bytes).map_err(|error| error.to_string())?;
    if doc.is_encrypted() {
        return Err("encrypted".to_string());
    }
    let entries = collect_entries(&doc);
    let mut errors = Vec::new();
    let mut wrote = false;
    for entry in entries {
        let Some(value) = values.get(&entry.name) else {
            continue;
        };
        if entry.kind == FieldKind::Signature {
            continue;
        }
        match apply_entry(&mut doc, &entry, value) {
            Ok(changed) => wrote |= changed,
            Err(error) => errors.push(format!("{}: {error}", entry.name)),
        }
    }
    if wrote {
        mark_need_appearances(&mut doc);
    }
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(|error| error.to_string())?;
    Ok(FormOutcome { bytes: out, errors })
}

/// 内部域条目（比公开描述多出对象 id 与复选 on-state）。
#[derive(Clone, Debug)]
struct Entry {
    id: ObjectId,
    name: String,
    short_label: String,
    kind: FieldKind,
    read_only: bool,
    value: String,
    checked: Option<bool>,
    options: Vec<String>,
    on_state: Option<String>,
}

/// 短名冲突消解：短名已占用时回退全名。
fn dedupe_labels(fields: &mut [FormField]) {
    let mut seen: Vec<String> = Vec::new();
    for field in fields {
        if field.label == field.name {
            continue;
        }
        if seen.contains(&field.label) {
            field.label = field.name.clone();
        } else {
            seen.push(field.label.clone());
        }
    }
}

fn collect_entries(doc: &Document) -> Vec<Entry> {
    let mut out = Vec::new();
    let Some(fields) = acro_form_fields(doc) else {
        return out;
    };
    for field in &fields {
        walk_field(doc, field, "", None, 0, &mut out);
    }
    out
}

fn acro_form_fields(doc: &Document) -> Option<Vec<Object>> {
    let catalog = doc.catalog().ok()?;
    let acro = catalog.get(b"AcroForm").ok()?;
    let acro = resolve_dictionary(doc, Some(acro), 0)?;
    let fields = acro.get(b"Fields").ok()?;
    array_objects(doc, fields).cloned()
}

fn walk_field(
    doc: &Document,
    object: &Object,
    parent: &str,
    inherited_ft: Option<&[u8]>,
    inherited_flags: i64,
    out: &mut Vec<Entry>,
) {
    let Object::Reference(id) = object else {
        return;
    };
    let Some(dict) = doc.get_object(*id).ok().and_then(|o| o.as_dict().ok()) else {
        return;
    };
    let partial = dict.get(b"T").ok().and_then(object_text);
    let name = match (parent.is_empty(), partial) {
        (true, Some(partial)) => partial,
        (false, Some(partial)) => format!("{parent}.{partial}"),
        (_, None) => parent.to_string(),
    };
    let ft = dict
        .get(b"FT")
        .ok()
        .and_then(|value| value.as_name().ok())
        .map(<[u8]>::to_vec)
        .or_else(|| inherited_ft.map(<[u8]>::to_vec));
    let ff = dict
        .get(b"Ff")
        .ok()
        .and_then(|value| value.as_i64().ok())
        .unwrap_or(inherited_flags);
    let kids = dict
        .get(b"Kids")
        .ok()
        .and_then(|value| array_objects(doc, value))
        .cloned()
        .unwrap_or_default();
    let named_kids: Vec<Object> = kids
        .iter()
        .filter(|kid| {
            resolve_dictionary(doc, Some(kid), 0).is_some_and(|kid| kid.get(b"T").is_ok())
        })
        .cloned()
        .collect();
    if !named_kids.is_empty() {
        for kid in &named_kids {
            walk_field(doc, kid, &name, ft.as_deref(), ff, out);
        }
        return;
    }
    let Some(ft) = ft else {
        return;
    };
    if name.is_empty() {
        return;
    }
    let Some(kind) = field_kind(&ft, ff) else {
        return;
    };
    let value = dict.get(b"V").ok().map_or_else(String::new, object_value);
    let (checked, value, options, on_state) = match kind {
        FieldKind::Checkbox => {
            let options = ap_keys(doc, dict, &kids);
            let on_state = options.first().cloned();
            let checked = !value.is_empty() && value != "Off";
            let value = if checked { "Yes" } else { "Off" }.to_string();
            (Some(checked), value, Vec::new(), on_state)
        }
        FieldKind::Radio => {
            let options = ap_keys(doc, dict, &kids);
            (None, value, options, None)
        }
        FieldKind::Dropdown | FieldKind::OptionList => (None, value, opt_values(doc, dict), None),
        _ => (None, value, Vec::new(), None),
    };
    out.push(Entry {
        id: *id,
        short_label: name.rsplit('.').next().unwrap_or(&name).to_string(),
        name,
        kind,
        read_only: ff & 1 != 0 || kind == FieldKind::Signature,
        value,
        checked,
        options,
        on_state,
    });
}

const fn field_kind(ft: &[u8], ff: i64) -> Option<FieldKind> {
    match ft {
        b"Tx" => Some(FieldKind::Text),
        b"Ch" => Some(if ff & (1 << 17) != 0 {
            FieldKind::Dropdown
        } else {
            FieldKind::OptionList
        }),
        b"Btn" => {
            if ff & (1 << 16) != 0 {
                Some(FieldKind::Button)
            } else if ff & (1 << 15) != 0 {
                Some(FieldKind::Radio)
            } else {
                Some(FieldKind::Checkbox)
            }
        }
        b"Sig" => Some(FieldKind::Signature),
        _ => None,
    }
}

fn object_text(object: &Object) -> Option<String> {
    decode_text_string(object)
        .ok()
        .filter(|text| !text.is_empty())
}

fn object_value(object: &Object) -> String {
    if let Ok(name) = object.as_name() {
        return String::from_utf8_lossy(name).into_owned();
    }
    object_text(object).unwrap_or_default()
}

fn resolve_dictionary(doc: &Document, object: Option<&Object>, depth: u8) -> Option<Dictionary> {
    if depth > 16 {
        return None;
    }
    match object? {
        Object::Dictionary(dict) => Some(dict.clone()),
        Object::Reference(id) => doc
            .get_object(*id)
            .ok()
            .and_then(|resolved| resolve_dictionary(doc, Some(resolved), depth + 1)),
        _ => None,
    }
}

fn array_objects<'a>(doc: &'a Document, object: &'a Object) -> Option<&'a Vec<Object>> {
    match object {
        Object::Array(array) => Some(array),
        Object::Reference(id) => doc.get_object(*id).ok()?.as_array().ok(),
        _ => None,
    }
}

/// 复选/单选的导出值：收集 `/AP /N` 的键（排除 `Off`，保持出现顺序）。
fn ap_keys(doc: &Document, dict: &Dictionary, kids: &[Object]) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    let dictionaries: Vec<Dictionary> = if kids.is_empty() {
        vec![dict.clone()]
    } else {
        kids.iter()
            .filter_map(|kid| resolve_dictionary(doc, Some(kid), 0))
            .collect()
    };
    for widget in dictionaries {
        let Some(ap) = widget
            .get(b"AP")
            .ok()
            .and_then(|value| resolve_dictionary(doc, Some(value), 0))
        else {
            continue;
        };
        let Some(normal) = ap
            .get(b"N")
            .ok()
            .and_then(|value| resolve_dictionary(doc, Some(value), 0))
        else {
            continue;
        };
        for key in normal.as_hashmap().keys() {
            if key == b"Off" {
                continue;
            }
            let key = String::from_utf8_lossy(key).into_owned();
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
    }
    keys
}

/// `/Opt` 的 export values（数组项可为字符串或 `[export, display]`）。
fn opt_values(doc: &Document, dict: &Dictionary) -> Vec<String> {
    let Some(array) = dict
        .get(b"Opt")
        .ok()
        .and_then(|value| array_objects(doc, value))
    else {
        return Vec::new();
    };
    array
        .iter()
        .filter_map(|item| match item {
            Object::Array(pair) => pair.first().and_then(object_text),
            other => object_text(other),
        })
        .collect()
}

fn apply_entry(doc: &mut Document, entry: &Entry, value: &str) -> Result<bool, String> {
    let dict = doc
        .get_object_mut(entry.id)
        .and_then(Object::as_dict_mut)
        .map_err(|error| error.to_string())?;
    match entry.kind {
        FieldKind::Button | FieldKind::Signature => Ok(false),
        FieldKind::Text => {
            dict.set("V", text_object(value));
            Ok(true)
        }
        FieldKind::Checkbox => {
            let checked = value == "true";
            let state = if checked {
                entry.on_state.clone().unwrap_or_else(|| "Yes".to_string())
            } else {
                "Off".to_string()
            };
            dict.set("V", Object::Name(state.into_bytes()));
            Ok(true)
        }
        FieldKind::Radio => {
            if value.is_empty() {
                return Ok(false);
            }
            if !entry.options.is_empty() && !entry.options.iter().any(|option| option == value) {
                return Err("选项不存在".to_string());
            }
            dict.set("V", Object::Name(value.as_bytes().to_vec()));
            Ok(true)
        }
        FieldKind::Dropdown | FieldKind::OptionList => {
            if value.is_empty() {
                dict.remove(b"V");
                return Ok(true);
            }
            if !entry.options.is_empty() && !entry.options.iter().any(|option| option == value) {
                return Err("选项不存在".to_string());
            }
            dict.set("V", text_object(value));
            Ok(true)
        }
    }
}

/// 文本值 → PDF 文本字符串：ASCII 用字面量，非 ASCII 用 UTF-16BE + BOM。
fn text_object(value: &str) -> Object {
    if value.is_ascii() {
        return Object::String(value.as_bytes().to_vec(), StringFormat::Literal);
    }
    let mut bytes = vec![0xFE, 0xFF];
    for unit in value.encode_utf16() {
        bytes.extend_from_slice(&unit.to_be_bytes());
    }
    Object::String(bytes, StringFormat::Hexadecimal)
}

/// 表单值变化后由阅读器自行排版（本实现不生成外观流）。
fn mark_need_appearances(doc: &mut Document) {
    let Ok(root) = doc.trailer.get(b"Root").and_then(Object::as_reference) else {
        return;
    };
    let acro = doc
        .get_dictionary(root)
        .ok()
        .and_then(|catalog| catalog.get(b"AcroForm").ok().cloned());
    match acro {
        Some(Object::Reference(id)) => {
            if let Ok(dict) = doc.get_object_mut(id).and_then(Object::as_dict_mut) {
                dict.set("NeedAppearances", true);
            }
        }
        Some(Object::Dictionary(mut dict)) => {
            dict.set("NeedAppearances", true);
            if let Ok(catalog) = doc.get_dictionary_mut(root) {
                catalog.set("AcroForm", Object::Dictionary(dict));
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use lopdf::{Document, Object, dictionary};

    use super::{FieldKind, apply_values, extract_fields, has_changed, initial_values};

    /// 含文本/复选/单选/下拉/选项列表/按钮/只读文本的最小 `AcroForm`。
    #[allow(clippy::too_many_lines)] // 单页表单夹具
    fn form_pdf() -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();

        let text_id = doc.add_object(dictionary! {
            "Type" => "Annot",
            "Subtype" => "Widget",
            "FT" => "Tx",
            "T" => lopdf::text_string("name"),
            "V" => lopdf::text_string("Alice"),
            "Rect" => vec![0.into(), 0.into(), 100.into(), 20.into()],
        });
        let read_only_id = doc.add_object(dictionary! {
            "FT" => "Tx",
            "T" => lopdf::text_string("serial"),
            "Ff" => 1,
            "V" => lopdf::text_string("ABC"),
        });
        let on_id = doc.add_object(dictionary! { "Type" => "XObject" });
        let off_id = doc.add_object(dictionary! { "Type" => "XObject" });
        let checkbox_id = doc.add_object(dictionary! {
            "FT" => "Btn",
            "T" => lopdf::text_string("agree"),
            "V" => "Yes",
            "AP" => dictionary! {
                "N" => dictionary! { "Yes" => on_id, "Off" => off_id },
            },
        });
        let red_id = doc.add_object(dictionary! { "Type" => "XObject" });
        let blue_id = doc.add_object(dictionary! { "Type" => "XObject" });
        let off_widget = doc.add_object(dictionary! { "Type" => "XObject" });
        let red_widget = doc.add_object(dictionary! {
            "Type" => "Annot",
            "Subtype" => "Widget",
            "Parent" => pages_id,
            "AP" => dictionary! {
                "N" => dictionary! { "Red" => red_id, "Off" => off_widget },
            },
        });
        let blue_widget = doc.add_object(dictionary! {
            "Type" => "Annot",
            "Subtype" => "Widget",
            "Parent" => pages_id,
            "AP" => dictionary! {
                "N" => dictionary! { "Blue" => blue_id, "Off" => off_widget },
            },
        });
        let radio_id = doc.add_object(dictionary! {
            "FT" => "Btn",
            "Ff" => 32768,
            "T" => lopdf::text_string("color"),
            "V" => "Red",
            "Kids" => vec![red_widget.into(), blue_widget.into()],
        });
        let dropdown_id = doc.add_object(dictionary! {
            "FT" => "Ch",
            "Ff" => 131_072,
            "T" => lopdf::text_string("city"),
            "V" => lopdf::text_string("Paris"),
            "Opt" => vec![lopdf::text_string("Paris"), lopdf::text_string("Berlin")],
        });
        let list_id = doc.add_object(dictionary! {
            "FT" => "Ch",
            "T" => lopdf::text_string("tags"),
            "Opt" => vec![
                Object::Array(vec![lopdf::text_string("a"), lopdf::text_string("A")]),
                Object::Array(vec![lopdf::text_string("b"), lopdf::text_string("B")]),
            ],
        });
        let button_id = doc.add_object(dictionary! {
            "FT" => "Btn",
            "Ff" => 65536,
            "T" => lopdf::text_string("submit"),
        });
        let signature_id = doc.add_object(dictionary! {
            "FT" => "Sig",
            "T" => lopdf::text_string("signature"),
        });

        let acro_id = doc.add_object(dictionary! {
            "Fields" => vec![
                text_id.into(),
                read_only_id.into(),
                checkbox_id.into(),
                radio_id.into(),
                dropdown_id.into(),
                list_id.into(),
                button_id.into(),
                signature_id.into(),
            ],
        });
        let leaf_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![leaf_id.into()],
                "Count" => 1,
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
            "AcroForm" => acro_id,
        });
        doc.trailer.set("Root", catalog_id);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("save form pdf");
        bytes
    }

    #[test]
    fn extracts_fields_with_inheritance_and_options() {
        let fields = extract_fields(&form_pdf()).expect("extract");
        assert_eq!(fields.len(), 8);
        let by_name = |name: &str| fields.iter().find(|field| field.name == name).expect(name);
        assert_eq!(by_name("name").kind, FieldKind::Text);
        assert_eq!(by_name("name").value, "Alice");
        assert!(by_name("serial").read_only);
        assert_eq!(by_name("agree").checked, Some(true));
        assert_eq!(by_name("color").options, vec!["Red", "Blue"]);
        assert_eq!(by_name("color").value, "Red");
        assert_eq!(by_name("city").kind, FieldKind::Dropdown);
        assert_eq!(by_name("city").options, vec!["Paris", "Berlin"]);
        assert_eq!(by_name("tags").kind, FieldKind::OptionList);
        assert_eq!(by_name("tags").options, vec!["a", "b"]);
        assert_eq!(by_name("submit").kind, FieldKind::Button);
        assert_eq!(by_name("signature").kind, FieldKind::Signature);
        assert!(by_name("signature").read_only, "签名域必须只读");
        assert!(!initial_values(&fields).contains_key("signature"));
        assert!(!has_changed(&fields, &initial_values(&fields)));
    }

    #[test]
    fn applies_values_and_reloads_them() {
        let bytes = form_pdf();
        let mut values = initial_values(&extract_fields(&bytes).expect("extract"));
        values.insert("name".to_string(), "张三".to_string());
        values.insert("agree".to_string(), "false".to_string());
        values.insert("color".to_string(), "Blue".to_string());
        values.insert("city".to_string(), "Berlin".to_string());
        values.insert("tags".to_string(), "b".to_string());
        values.insert("signature".to_string(), "forged".to_string());
        let outcome = apply_values(&bytes, &values).expect("apply");
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);

        let fields = extract_fields(&outcome.bytes).expect("re-extract");
        let by_name = |name: &str| fields.iter().find(|field| field.name == name).expect(name);
        assert_eq!(by_name("name").value, "张三");
        assert_eq!(by_name("agree").checked, Some(false));
        assert_eq!(by_name("color").value, "Blue");
        assert_eq!(by_name("city").value, "Berlin");
        assert_eq!(by_name("tags").value, "b");
        // 未修改的域保持原值；签名域不参与写回。
        assert_eq!(by_name("serial").value, "ABC");
        assert_eq!(by_name("signature").value, "");
    }

    #[test]
    fn rejects_unknown_choices_per_field() {
        let bytes = form_pdf();
        let mut values = BTreeMap::new();
        values.insert("color".to_string(), "Green".to_string());
        values.insert("name".to_string(), "Bob".to_string());
        let outcome = apply_values(&bytes, &values).expect("apply");
        assert_eq!(outcome.errors.len(), 1);
        assert!(outcome.errors[0].contains("color"), "{:?}", outcome.errors);
        let fields = extract_fields(&outcome.bytes).expect("re-extract");
        let name = fields.iter().find(|field| field.name == "name").unwrap();
        assert_eq!(name.value, "Bob", "其余域仍应写入");
        let color = fields.iter().find(|field| field.name == "color").unwrap();
        assert_eq!(color.value, "Red");
    }

    #[test]
    fn empty_values_keep_bytes_unchanged() {
        let bytes = form_pdf();
        let outcome = apply_values(&bytes, &BTreeMap::new()).expect("apply");
        assert_eq!(outcome.bytes, bytes);
        assert_eq!(outcome.errors.len(), 0);
    }

    #[test]
    fn document_without_form_yields_empty_fields() {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let leaf_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![leaf_id.into()],
                "Count" => 1,
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("save");
        assert_eq!(extract_fields(&bytes).expect("extract").len(), 0);
    }
}
