//! JSON → 多语言实体类生成（TypeScript / Java / Go / Rust / Python / C#）。
//!
//! 与 Tauri `src/tools/json-entity.ts` 同语义：先把 JSON 规约为中间类型树
//! （标量 / 数组（元素类型合并）/ 对象（命名结构体）），再由各语言 emitter
//! 遍历输出声明。嵌套对象按「键名 `PascalCase` + 去重」分配类型名；同形对象
//! 不合并（字段集不同即生成独立类型）。字段名按各语言习惯转换，必要时输出
//! rename 注解（Go tag / Rust serde / C# `JsonPropertyName`）。

use std::collections::HashSet;

use serde_json::Value;

use crate::i18n::{self, Lang};

/// 支持的实体类语言。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntityLanguage {
    TypeScript,
    Java,
    Go,
    Rust,
    Python,
    CSharp,
}

impl EntityLanguage {
    /// 「转换为」菜单项标签的 i18n 键；Python 菜单文案是字面量，返回空串。
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::TypeScript => "tools.json_formatter.entity_lang_ts",
            Self::Java => "tools.json_formatter.entity_lang_java",
            Self::Go => "tools.json_formatter.entity_lang_go",
            Self::Rust => "tools.json_formatter.entity_lang_rust",
            Self::Python => "",
            Self::CSharp => "tools.json_formatter.entity_lang_csharp",
        }
    }

    /// 根不是对象时错误注释里使用的语言名（随界面语言）。
    const fn label(self, lang: Lang) -> &'static str {
        let zh = matches!(lang, Lang::ZhCn);
        match self {
            Self::TypeScript => "TypeScript",
            Self::Python => "Python dataclass",
            Self::Java => {
                if zh {
                    "Java 类"
                } else {
                    "Java class"
                }
            }
            Self::Go => {
                if zh {
                    "Go 结构体"
                } else {
                    "Go struct"
                }
            }
            Self::Rust => {
                if zh {
                    "Rust 结构体"
                } else {
                    "Rust struct"
                }
            }
            Self::CSharp => {
                if zh {
                    "C# 类"
                } else {
                    "C# class"
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScalarKind {
    String,
    Int,
    Float,
    Bool,
    Null,
}

#[derive(Clone, Debug)]
enum TypeNode {
    Scalar(ScalarKind),
    /// 元素类型：空数组或混合元素为 `None`（emitter 输出各语言的 any 列表）。
    Array(Option<Box<Self>>),
    Record(RecordNode),
}

#[derive(Clone, Debug)]
struct RecordField {
    key: String,
    node: TypeNode,
    nullable: bool,
}

#[derive(Clone, Debug)]
struct RecordNode {
    name: String,
    fields: Vec<RecordField>,
}

// ============================================================
// 名称工具
// ============================================================

/// 按非字母数字分段后做 PascalCase；数字开头补前缀。
fn to_pascal_case(input: &str) -> String {
    let parts: Vec<&str> = input
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect();
    let mut joined = String::new();
    for part in parts {
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            joined.extend(first.to_uppercase());
            joined.push_str(chars.as_str());
        }
    }
    if joined.starts_with(|ch: char| ch.is_ascii_digit()) {
        format!("_{joined}")
    } else if joined.is_empty() {
        "Field".to_string()
    } else {
        joined
    }
}

fn to_camel_case(input: &str) -> String {
    let pascal = to_pascal_case(input);
    let mut chars = pascal.chars();
    let Some(first) = chars.next() else {
        return pascal;
    };
    let mut out = String::new();
    out.extend(first.to_lowercase());
    out.push_str(chars.as_str());
    out
}

/// `snake_case`：分段后把驼峰再拆开，统一小写与下划线；数字开头补前缀。
fn to_snake_case(input: &str) -> String {
    let parts: Vec<&str> = input
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect();
    if parts.is_empty() {
        return "field".to_string();
    }
    let mut spaced = String::new();
    for part in parts {
        if !spaced.is_empty() {
            spaced.push(' ');
        }
        let chars: Vec<char> = part.chars().collect();
        for (index, ch) in chars.iter().enumerate() {
            if index > 0 && chars[index - 1].is_ascii_lowercase() && ch.is_ascii_uppercase() {
                spaced.push(' ');
            }
            spaced.push(*ch);
        }
    }
    let snake = spaced
        .split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join("_");
    if snake.starts_with(|ch: char| ch.is_ascii_digit()) {
        format!("_{snake}")
    } else if snake.is_empty() {
        "field".to_string()
    } else {
        snake
    }
}

/// 类型名分配器：同名追加数字序号去重。
#[derive(Default)]
struct NameScope {
    used: HashSet<String>,
}

impl NameScope {
    fn allocate(&mut self, base: &str) -> String {
        let clean = if base.is_empty() { "Field" } else { base };
        let mut name = clean.to_string();
        let mut index = 2;
        while self.used.contains(&name) {
            name = format!("{clean}{index}");
            index += 1;
        }
        self.used.insert(name.clone());
        name
    }
}

/// 由数组字段名推导元素类型名提示：常见英文复数转单数（orders→order），其余追加 Item。
fn singular_hint(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with("ies") {
        return format!("{}y", &name[..name.len() - 3]);
    }
    if lower.ends_with("ches")
        || lower.ends_with("shes")
        || lower.ends_with("sses")
        || lower.ends_with("xes")
        || lower.ends_with("zes")
    {
        return name[..name.len() - 2].to_string();
    }
    if lower.ends_with('s') && !lower.ends_with("ss") && !name.is_empty() {
        return name[..name.len() - 1].to_string();
    }
    format!("{name}Item")
}

// ============================================================
// JSON 值 → 类型树
// ============================================================

fn collect_type(value: &Value, name_hint: &str, scope: &mut NameScope) -> TypeNode {
    match value {
        Value::Null => TypeNode::Scalar(ScalarKind::Null),
        Value::String(_) => TypeNode::Scalar(ScalarKind::String),
        Value::Bool(_) => TypeNode::Scalar(ScalarKind::Bool),
        Value::Number(number) => {
            if number.is_i64() || number.is_u64() {
                TypeNode::Scalar(ScalarKind::Int)
            } else {
                TypeNode::Scalar(ScalarKind::Float)
            }
        }
        Value::Array(items) => {
            let mut item: Option<Box<TypeNode>> = None;
            let mut homogeneous = true;
            let hint = singular_hint(name_hint);
            for element in items {
                let node = collect_type(element, &hint, scope);
                match &item {
                    Some(existing) => {
                        if !same_type_shape(existing, &node) {
                            homogeneous = false;
                            break;
                        }
                    }
                    None => item = Some(Box::new(node)),
                }
            }
            TypeNode::Array(if homogeneous { item } else { None })
        }
        Value::Object(map) => {
            let name = scope.allocate(&to_pascal_case(name_hint));
            let mut fields = Vec::with_capacity(map.len());
            for (key, child) in map {
                let node = collect_type(child, key, scope);
                fields.push(RecordField {
                    key: key.clone(),
                    node,
                    nullable: child.is_null(),
                });
            }
            TypeNode::Record(RecordNode { name, fields })
        }
    }
}

/// 粗粒度形状比较（数组元素同型判断）：标量比种类（int/float 互通），记录比字段集。
fn same_type_shape(left: &TypeNode, right: &TypeNode) -> bool {
    match (left, right) {
        (TypeNode::Scalar(left), TypeNode::Scalar(right)) => {
            left == right
                || matches!(
                    (left, right),
                    (ScalarKind::Int, ScalarKind::Float) | (ScalarKind::Float, ScalarKind::Int)
                )
        }
        (TypeNode::Array(left), TypeNode::Array(right)) => match (left, right) {
            (None, None) => true,
            (Some(left), Some(right)) => same_type_shape(left, right),
            _ => false,
        },
        (TypeNode::Record(left), TypeNode::Record(right)) => {
            left.fields.len() == right.fields.len()
                && left
                    .fields
                    .iter()
                    .zip(&right.fields)
                    .all(|(left, right)| left.key == right.key)
        }
        _ => false,
    }
}

// ============================================================
// 各语言 emitter
// ============================================================

const IND: &str = "    ";

fn ts_field_key(key: &str) -> String {
    let mut chars = key.chars();
    let valid = chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || matches!(first, '_' | '$'))
        && chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '$'));
    if valid {
        key.to_string()
    } else {
        serde_json::to_string(key).unwrap_or_default()
    }
}

fn emit_typescript(root: &TypeNode, root_name: &str) -> String {
    fn emit_ts_type(node: &TypeNode, blocks: &mut Vec<String>) -> String {
        match node {
            TypeNode::Scalar(kind) => match kind {
                ScalarKind::String => "string".to_string(),
                ScalarKind::Bool => "boolean".to_string(),
                ScalarKind::Int | ScalarKind::Float => "number".to_string(),
                ScalarKind::Null => "null".to_string(),
            },
            TypeNode::Array(None) => "unknown[]".to_string(),
            TypeNode::Array(Some(item)) => format!("{}[]", emit_ts_type(item, blocks)),
            TypeNode::Record(record) => {
                let mut lines = Vec::new();
                for field in &record.fields {
                    let base = emit_ts_type(&field.node, blocks);
                    let suffix = if field.nullable && base != "null" {
                        " | null"
                    } else {
                        ""
                    };
                    lines.push(format!("  {}: {}{suffix};", ts_field_key(&field.key), base));
                }
                blocks.insert(
                    0,
                    format!(
                        "export interface {} {{\n{}\n}}",
                        record.name,
                        lines.join("\n")
                    ),
                );
                record.name.clone()
            }
        }
    }

    let mut blocks = Vec::new();
    if matches!(root, TypeNode::Record(_)) {
        emit_ts_type(root, &mut blocks);
    } else {
        let base = emit_ts_type(root, &mut blocks);
        blocks.insert(0, format!("export type {root_name} = {base};"));
    }
    blocks.join("\n\n")
}

fn java_base_type(node: &TypeNode) -> String {
    match node {
        TypeNode::Scalar(ScalarKind::String) => "String".to_string(),
        TypeNode::Scalar(ScalarKind::Bool) => "boolean".to_string(),
        TypeNode::Scalar(ScalarKind::Int) => "int".to_string(),
        TypeNode::Scalar(ScalarKind::Float) => "double".to_string(),
        TypeNode::Scalar(ScalarKind::Null) => "Object".to_string(),
        TypeNode::Array(None) => "List<Object>".to_string(),
        TypeNode::Array(Some(item)) => format!("List<{}>", java_base_type(item)),
        TypeNode::Record(record) => record.name.clone(),
    }
}

/// 首字符大写；空串原样返回。用于 Java getter/setter 名称。
fn capitalize_first(input: &str) -> String {
    let mut chars = input.chars();
    chars.next().map_or_else(
        || input.to_string(),
        |first| {
            let mut out = String::new();
            out.extend(first.to_uppercase());
            out.push_str(chars.as_str());
            out
        },
    )
}

fn is_primitive_java(name: &str) -> bool {
    matches!(name, "int" | "double" | "boolean")
}

fn box_primitive_java(name: &str) -> String {
    match name {
        "int" => "Integer".to_string(),
        "double" => "Double".to_string(),
        "boolean" => "Boolean".to_string(),
        other => other.to_string(),
    }
}

fn java_effective_type(field: &RecordField) -> String {
    let base = java_base_type(&field.node);
    if field.nullable && is_primitive_java(&base) {
        box_primitive_java(&base)
    } else {
        base
    }
}

fn walk_records<'a>(node: &'a TypeNode, out: &mut Vec<&'a RecordNode>) {
    match node {
        TypeNode::Record(record) => {
            out.push(record);
            for field in &record.fields {
                walk_records(&field.node, out);
            }
        }
        TypeNode::Array(Some(item)) => walk_records(item, out),
        _ => {}
    }
}

fn emit_java(root: &TypeNode, lang: Lang) -> String {
    let TypeNode::Record(root_record) = root else {
        return i18n::t_with(
            lang,
            "tools.json_formatter.entity_root_not_object_slash",
            &[
                ("lang", EntityLanguage::Java.label(lang)),
                ("base", &java_base_type(root)),
            ],
        );
    };
    let mut records: Vec<&RecordNode> = vec![root_record];
    for field in &root_record.fields {
        walk_records(&field.node, &mut records);
    }
    let needs_list = records.iter().any(|record| {
        record
            .fields
            .iter()
            .any(|field| java_base_type(&field.node).starts_with("List<"))
    });
    let mut output = String::new();
    if needs_list {
        output.push_str("import java.util.List;\n\n");
    }
    let classes: Vec<String> = records
        .iter()
        .map(|record| {
            let body = record
                .fields
                .iter()
                .map(|field| {
                    format!(
                        "{IND}private {} {};",
                        java_effective_type(field),
                        to_camel_case(&field.key)
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            let accessors = record
                .fields
                .iter()
                .map(|field| {
                    let raw = java_effective_type(field);
                    let name = to_camel_case(&field.key);
                    let cap = capitalize_first(&name);
                    format!(
                        "{IND}public {raw} get{cap}() {{ return {name}; }}\n{IND}public void set{cap}({raw} {name}) {{ this.{name} = {name}; }}"
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            format!(
                "public class {} {{\n{body}\n\n{accessors}\n}}",
                record.name
            )
        })
        .collect();
    output.push_str(&classes.join("\n\n"));
    output
}

const GO_KEYWORDS: [&str; 21] = [
    "break",
    "case",
    "chan",
    "const",
    "continue",
    "default",
    "defer",
    "else",
    "fallthrough",
    "for",
    "func",
    "go",
    "goto",
    "if",
    "import",
    "interface",
    "map",
    "package",
    "range",
    "return",
    "select",
];

fn go_field_name(key: &str) -> String {
    let name = to_pascal_case(key);
    if GO_KEYWORDS.contains(&name.to_ascii_lowercase().as_str()) {
        format!("{name}_")
    } else {
        name
    }
}

fn go_base_type(node: &TypeNode) -> String {
    match node {
        TypeNode::Scalar(ScalarKind::String) => "string".to_string(),
        TypeNode::Scalar(ScalarKind::Bool) => "bool".to_string(),
        TypeNode::Scalar(ScalarKind::Int) => "int64".to_string(),
        TypeNode::Scalar(ScalarKind::Float) => "float64".to_string(),
        TypeNode::Scalar(ScalarKind::Null) => "any".to_string(),
        TypeNode::Array(None) => "[]any".to_string(),
        TypeNode::Array(Some(item)) => format!("[]{}", go_base_type(item)),
        TypeNode::Record(record) => record.name.clone(),
    }
}

fn emit_go(root: &TypeNode, lang: Lang) -> String {
    let TypeNode::Record(root_record) = root else {
        return i18n::t_with(
            lang,
            "tools.json_formatter.entity_root_not_object_slash",
            &[
                ("lang", EntityLanguage::Go.label(lang)),
                ("base", &go_base_type(root)),
            ],
        );
    };
    let mut structs: Vec<String> = Vec::new();
    emit_go_struct(root_record, &mut structs);
    structs.join("\n\n")
}

fn emit_go_struct(record: &RecordNode, structs: &mut Vec<String>) {
    let width = record
        .fields
        .iter()
        .map(|field| go_field_name(&field.key).chars().count())
        .max()
        .unwrap_or(1)
        .max(1);
    let lines = record
        .fields
        .iter()
        .map(|field| {
            let name = go_field_name(&field.key);
            let padded = format!("{name:<width$}");
            format!(
                "\t{padded} {} `json:\"{}\"`",
                go_base_type(&field.node),
                field.key
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    structs.push(format!("type {} struct {{\n{lines}\n}}", record.name));
    for field in &record.fields {
        match &field.node {
            TypeNode::Record(child) => emit_go_struct(child, structs),
            TypeNode::Array(Some(item)) => {
                if let TypeNode::Record(child) = item.as_ref() {
                    emit_go_struct(child, structs);
                }
            }
            _ => {}
        }
    }
}

const RUST_KEYWORDS: [&str; 33] = [
    "as", "async", "await", "box", "break", "const", "continue", "crate", "dyn", "else", "enum",
    "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move",
    "mut", "pub", "ref", "return", "self", "static", "struct", "super", "trait", "true",
];

fn rust_field_name(key: &str) -> String {
    let raw = to_snake_case(key);
    if RUST_KEYWORDS.contains(&raw.as_str()) {
        format!("{raw}_")
    } else {
        raw
    }
}

fn rust_base_type(node: &TypeNode) -> String {
    match node {
        TypeNode::Scalar(ScalarKind::String) => "String".to_string(),
        TypeNode::Scalar(ScalarKind::Bool) => "bool".to_string(),
        TypeNode::Scalar(ScalarKind::Int) => "i64".to_string(),
        TypeNode::Scalar(ScalarKind::Float) => "f64".to_string(),
        TypeNode::Scalar(ScalarKind::Null) => "serde_json::Value".to_string(),
        TypeNode::Array(None) => "Vec<serde_json::Value>".to_string(),
        TypeNode::Array(Some(item)) => format!("Vec<{}>", rust_base_type(item)),
        TypeNode::Record(record) => record.name.clone(),
    }
}

fn emit_rust(root: &TypeNode, lang: Lang) -> String {
    let TypeNode::Record(root_record) = root else {
        return i18n::t_with(
            lang,
            "tools.json_formatter.entity_root_not_object_slash",
            &[
                ("lang", EntityLanguage::Rust.label(lang)),
                ("base", &rust_base_type(root)),
            ],
        );
    };
    let mut structs: Vec<String> = Vec::new();
    emit_rust_struct(root_record, &mut structs);
    format!(
        "use serde::{{Deserialize, Serialize}};\n\n{}",
        structs.join("\n\n")
    )
}

fn emit_rust_struct(record: &RecordNode, structs: &mut Vec<String>) {
    let fields = record
        .fields
        .iter()
        .map(|field| {
            let name = rust_field_name(&field.key);
            let base = rust_base_type(&field.node);
            let ty = if field.nullable {
                format!("Option<{base}>")
            } else {
                base
            };
            let rename = if field.key == name {
                String::new()
            } else {
                format!("    #[serde(rename = \"{}\")]\n", field.key)
            };
            format!("{rename}    pub {name}: {ty},")
        })
        .collect::<Vec<_>>()
        .join("\n");
    structs.push(format!(
        "#[derive(Debug, Clone, Default, Serialize, Deserialize)]\npub struct {} {{\n{fields}\n}}",
        record.name
    ));
    for field in &record.fields {
        match &field.node {
            TypeNode::Record(child) => emit_rust_struct(child, structs),
            TypeNode::Array(Some(item)) => {
                if let TypeNode::Record(child) = item.as_ref() {
                    emit_rust_struct(child, structs);
                }
            }
            _ => {}
        }
    }
}

const PY_KEYWORDS: [&str; 33] = [
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
];

fn py_field_name(key: &str) -> String {
    let raw = to_snake_case(key);
    if PY_KEYWORDS.contains(&raw.as_str()) {
        format!("{raw}_")
    } else {
        raw
    }
}

fn py_base_type(node: &TypeNode) -> String {
    match node {
        TypeNode::Scalar(ScalarKind::String) => "str".to_string(),
        TypeNode::Scalar(ScalarKind::Bool) => "bool".to_string(),
        TypeNode::Scalar(ScalarKind::Int) => "int".to_string(),
        TypeNode::Scalar(ScalarKind::Float) => "float".to_string(),
        TypeNode::Scalar(ScalarKind::Null) => "Any".to_string(),
        TypeNode::Array(None) => "List[Any]".to_string(),
        TypeNode::Array(Some(item)) => format!("List[{}]", py_base_type(item)),
        TypeNode::Record(record) => record.name.clone(),
    }
}

fn py_default(field: &RecordField) -> String {
    if field.nullable {
        return "None".to_string();
    }
    match &field.node {
        TypeNode::Scalar(ScalarKind::String) => "\"\"".to_string(),
        TypeNode::Scalar(ScalarKind::Bool) => "False".to_string(),
        TypeNode::Scalar(ScalarKind::Int | ScalarKind::Float) => "0".to_string(),
        TypeNode::Scalar(ScalarKind::Null) => "None".to_string(),
        TypeNode::Array(_) => "field(default_factory=list)".to_string(),
        TypeNode::Record(record) => format!("field(default_factory={})", record.name),
    }
}

fn emit_python(root: &TypeNode, lang: Lang) -> String {
    let TypeNode::Record(root_record) = root else {
        return i18n::t_with(
            lang,
            "tools.json_formatter.entity_root_not_object_hash",
            &[
                ("lang", EntityLanguage::Python.label(lang)),
                ("base", &py_base_type(root)),
            ],
        );
    };
    let mut uses_optional = false;
    let mut uses_any = false;
    let mut uses_list = false;
    for field in &root_record.fields {
        scan_py_field(field, &mut uses_optional, &mut uses_any, &mut uses_list);
    }

    let mut imports = vec!["from dataclasses import dataclass, field".to_string()];
    let mut typing_imports = Vec::new();
    if uses_any {
        typing_imports.push("Any");
    }
    if uses_list {
        typing_imports.push("List");
    }
    if uses_optional {
        typing_imports.push("Optional");
    }
    if !typing_imports.is_empty() {
        imports.push(format!("from typing import {}", typing_imports.join(", ")));
    }

    let mut classes: Vec<String> = Vec::new();
    emit_py_class(root_record, &mut classes);
    format!("{}\n\n\n{}", imports.join("\n"), classes.join("\n\n"))
}

fn scan_py_field(field: &RecordField, optional: &mut bool, any: &mut bool, list: &mut bool) {
    if field.nullable {
        *optional = true;
    }
    scan_py_node(&field.node, optional, any, list);
}

fn scan_py_node(node: &TypeNode, optional: &mut bool, any: &mut bool, list: &mut bool) {
    match node {
        TypeNode::Scalar(ScalarKind::Null) => *any = true,
        TypeNode::Array(None) => {
            *list = true;
            *any = true;
        }
        TypeNode::Array(Some(item)) => {
            *list = true;
            scan_py_node(item, optional, any, list);
        }
        TypeNode::Record(record) => {
            for field in &record.fields {
                scan_py_field(field, optional, any, list);
            }
        }
        TypeNode::Scalar(_) => {}
    }
}

fn emit_py_class(record: &RecordNode, classes: &mut Vec<String>) {
    let fields = record
        .fields
        .iter()
        .map(|field| {
            let name = py_field_name(&field.key);
            let base = py_base_type(&field.node);
            let ty = if field.nullable {
                format!("Optional[{base}]")
            } else {
                base
            };
            format!("{IND}{name}: {ty} = {}", py_default(field))
        })
        .collect::<Vec<_>>()
        .join("\n");
    classes.push(format!("@dataclass\nclass {}:\n{fields}", record.name));
    for field in &record.fields {
        match &field.node {
            TypeNode::Record(child) => emit_py_class(child, classes),
            TypeNode::Array(Some(item)) => {
                if let TypeNode::Record(child) = item.as_ref() {
                    emit_py_class(child, classes);
                }
            }
            _ => {}
        }
    }
}

const CS_KEYWORDS: [&str; 73] = [
    "abstract",
    "as",
    "base",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "checked",
    "class",
    "const",
    "decimal",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "event",
    "explicit",
    "extern",
    "false",
    "finally",
    "fixed",
    "float",
    "for",
    "foreach",
    "goto",
    "if",
    "implicit",
    "in",
    "interface",
    "internal",
    "is",
    "lock",
    "long",
    "namespace",
    "new",
    "null",
    "object",
    "operator",
    "out",
    "override",
    "params",
    "private",
    "protected",
    "public",
    "readonly",
    "ref",
    "return",
    "sbyte",
    "sealed",
    "short",
    "sizeof",
    "stackalloc",
    "static",
    "string",
    "struct",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "uint",
    "ulong",
    "unchecked",
    "unsafe",
    "ushort",
    "using",
    "virtual",
    "void",
    "volatile",
    "while",
];

fn cs_property_name(key: &str) -> String {
    let name = to_pascal_case(key);
    if CS_KEYWORDS.contains(&name.as_str()) {
        format!("@{name}")
    } else {
        name
    }
}

fn cs_base_type(node: &TypeNode) -> String {
    match node {
        TypeNode::Scalar(ScalarKind::String) => "string".to_string(),
        TypeNode::Scalar(ScalarKind::Bool) => "bool".to_string(),
        TypeNode::Scalar(ScalarKind::Int) => "int".to_string(),
        TypeNode::Scalar(ScalarKind::Float) => "double".to_string(),
        TypeNode::Scalar(ScalarKind::Null) => "object".to_string(),
        TypeNode::Array(None) => "List<object>".to_string(),
        TypeNode::Array(Some(item)) => format!("List<{}>", cs_base_type(item)),
        TypeNode::Record(record) => record.name.clone(),
    }
}

fn emit_csharp(root: &TypeNode, lang: Lang) -> String {
    let TypeNode::Record(root_record) = root else {
        return i18n::t_with(
            lang,
            "tools.json_formatter.entity_root_not_object_slash",
            &[
                ("lang", EntityLanguage::CSharp.label(lang)),
                ("base", &cs_base_type(root)),
            ],
        );
    };
    let mut classes: Vec<String> = Vec::new();
    emit_cs_class(root_record, &mut classes);
    classes.join("\n\n")
}

fn emit_cs_class(record: &RecordNode, classes: &mut Vec<String>) {
    let fields = record
        .fields
        .iter()
        .map(|field| {
            let name = cs_property_name(&field.key);
            let base = cs_base_type(&field.node);
            let ty = if field.nullable {
                format!("{base}?")
            } else {
                base
            };
            let rename = if name.replace('@', "") == field.key {
                String::new()
            } else {
                format!(
                    "    [System.Text.Json.Serialization.JsonPropertyName(\"{}\")]\n",
                    field.key
                )
            };
            format!("{rename}{IND}public {ty} {name} {{ get; set; }}")
        })
        .collect::<Vec<_>>()
        .join("\n");
    classes.push(format!("public class {}\n{{\n{fields}\n}}", record.name));
    for field in &record.fields {
        match &field.node {
            TypeNode::Record(child) => emit_cs_class(child, classes),
            TypeNode::Array(Some(item)) => {
                if let TypeNode::Record(child) = item.as_ref() {
                    emit_cs_class(child, classes);
                }
            }
            _ => {}
        }
    }
}

// ============================================================
// 入口
// ============================================================

/// 由 JSON 值生成目标语言的实体类代码；根不是对象时返回带注释的推断类型说明。
pub fn generate_entity_code(
    value: &Value,
    language: EntityLanguage,
    root_name: &str,
    lang: Lang,
) -> String {
    let mut scope = NameScope::default();
    let root = collect_type(value, root_name, &mut scope);
    match language {
        EntityLanguage::TypeScript => emit_typescript(&root, root_name),
        EntityLanguage::Java => emit_java(&root, lang),
        EntityLanguage::Go => emit_go(&root, lang),
        EntityLanguage::Rust => emit_rust(&root, lang),
        EntityLanguage::Python => emit_python(&root, lang),
        EntityLanguage::CSharp => emit_csharp(&root, lang),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Value {
        json!({
            "id": 42,
            "name": "qraft",
            "active": true,
            "score": 2.5,
            "tags": ["a", "b"],
            "owner": { "userId": 7, "nickname": "n" },
            "orders": [{ "orderId": 1, "total": 9.5 }],
            "remark": null
        })
    }

    #[test]
    fn language_labels_cover_six_languages() {
        for language in [
            EntityLanguage::TypeScript,
            EntityLanguage::Java,
            EntityLanguage::Go,
            EntityLanguage::Rust,
            EntityLanguage::Python,
            EntityLanguage::CSharp,
        ] {
            assert_ne!(language.label(Lang::ZhCn), "");
            assert_ne!(language.label(Lang::EnUs), "");
        }
    }

    #[test]
    fn root_not_object_comment_follows_language() {
        let english = generate_entity_code(&json!(42), EntityLanguage::Java, "Root", Lang::EnUs);
        assert!(english.contains("Java class"), "{english}");
        assert!(!english.contains("Java 类"), "{english}");
        let chinese = generate_entity_code(&json!(42), EntityLanguage::Java, "Root", Lang::ZhCn);
        assert!(chinese.contains("Java 类"), "{chinese}");
    }

    #[test]
    fn typescript_emits_interface_tree() {
        let code = generate_entity_code(&sample(), EntityLanguage::TypeScript, "Root", Lang::ZhCn);
        assert!(code.contains("export interface Root {"));
        assert!(code.contains("export interface Owner {"));
        assert!(code.contains("orders: Order[];"));
        assert!(code.contains("orderId: number;"));
        assert!(code.contains("remark: null;"));
    }

    #[test]
    fn java_emits_classes_with_accessors() {
        let code = generate_entity_code(&sample(), EntityLanguage::Java, "Root", Lang::ZhCn);
        assert!(code.contains("import java.util.List;"));
        assert!(code.contains("public class Root {"));
        assert!(code.contains("private int id;"));
        assert!(code.contains("private double score;"));
        assert!(code.contains("private List<Order> orders;"));
        assert!(code.contains("public int getId() { return id; }"));
        assert!(code.contains("public void setId(int id) { this.id = id; }"));
        assert!(code.contains("public class Owner {"));
    }

    #[test]
    fn go_emits_structs_with_json_tags() {
        let code = generate_entity_code(&sample(), EntityLanguage::Go, "Root", Lang::ZhCn);
        assert!(code.contains("type Root struct {"));
        assert!(code.contains("`json:\"name\"`"));
        assert!(code.contains("`json:\"userId\"`"));
        assert!(code.contains("Orders []Order `json:\"orders\"`"));
        assert!(code.contains("Remark any `json:\"remark\"`"));
        assert!(code.contains("type Owner struct {"));
        assert!(code.contains("type Order struct {"));
    }

    #[test]
    fn rust_emits_serde_structs_with_renames() {
        let code = generate_entity_code(&sample(), EntityLanguage::Rust, "Root", Lang::ZhCn);
        assert!(code.contains("use serde::{Deserialize, Serialize};"));
        assert!(code.contains("#[derive(Debug, Clone, Default, Serialize, Deserialize)]"));
        assert!(code.contains("pub struct Root {"));
        assert!(code.contains("#[serde(rename = \"userId\")]"));
        assert!(code.contains("pub user_id: i64,"));
        assert!(code.contains("pub remark: Option<serde_json::Value>,"));
    }

    #[test]
    fn python_emits_dataclasses_with_defaults() {
        let code = generate_entity_code(&sample(), EntityLanguage::Python, "Root", Lang::ZhCn);
        assert!(code.contains("from dataclasses import dataclass, field"));
        assert!(code.contains("from typing import Any, List, Optional"));
        assert!(code.contains("@dataclass\nclass Root:"));
        assert!(code.contains("id: int = 0"));
        assert!(code.contains("score: float = 0"));
        assert!(code.contains("remark: Optional[Any] = None"));
        assert!(code.contains("tags: List[str] = field(default_factory=list)"));
        assert!(code.contains("orders: List[Order] = field(default_factory=list)"));
    }

    #[test]
    fn csharp_emits_classes_with_property_names() {
        let code = generate_entity_code(&sample(), EntityLanguage::CSharp, "Root", Lang::ZhCn);
        assert!(code.contains("public class Root"));
        assert!(code.contains("public int Id { get; set; }"));
        assert!(code.contains("[System.Text.Json.Serialization.JsonPropertyName(\"userId\")]"));
        assert!(code.contains("public List<Order> Orders { get; set; }"));
        assert!(code.contains("public object? Remark { get; set; }"));
    }

    #[test]
    fn non_object_roots_return_comments() {
        for language in [
            EntityLanguage::Java,
            EntityLanguage::Go,
            EntityLanguage::Rust,
            EntityLanguage::Python,
            EntityLanguage::CSharp,
        ] {
            let code = generate_entity_code(&json!([1, 2]), language, "Root", Lang::ZhCn);
            assert!(
                code.contains("根节点不是 JSON 对象"),
                "{language:?}: {code}"
            );
        }
        let ts = generate_entity_code(
            &json!([1, 2]),
            EntityLanguage::TypeScript,
            "Root",
            Lang::ZhCn,
        );
        assert!(ts.contains("export type Root = number[];"));
    }

    #[test]
    fn nested_type_names_dedupe() {
        let value = json!({"a": {"x": 1}, "b": {"y": 2}});
        let code = generate_entity_code(&value, EntityLanguage::Go, "Root", Lang::ZhCn);
        assert!(code.contains("type A struct"));
        assert!(code.contains("type B struct"));
    }

    #[test]
    fn camel_case_keys_convert_to_snake() {
        assert_eq!(to_snake_case("userId"), "user_id");
        assert_eq!(to_snake_case("HTTPServer"), "httpserver");
        assert_eq!(to_camel_case("user_id"), "userId");
        assert_eq!(to_pascal_case("odd-key"), "OddKey");
        assert_eq!(to_pascal_case("2fa"), "_2fa");
    }
}
