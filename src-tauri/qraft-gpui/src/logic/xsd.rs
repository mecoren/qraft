//! XSD 子集校验：良构性 + 元素/属性/出现次数/基础类型。
//!
//! 完整 XSD（`libxml2`）语义校验不在纯 Rust 范围内；GPUI 壳实现一个确定性
//! 子集，覆盖 `DevToys` 类工具最常见的结构校验：
//! - `xs:element` 顶层根声明与 `xs:complexType`/`xs:simpleType` 命名类型；
//! - `xs:sequence` / `xs:all` / `xs:choice`（基础顺序/出现次数）；
//! - 属性必填（`use="required"`）与基础类型；
//! - 基础类型 string / int / decimal / boolean / date / dateTime 与 `xs:enumeration`。
//!
//! 未支持的 XSD 特性（`substitutionGroup`、`key/keyref`、复杂内容模型等）按
//! 「忽略该约束」处理，不误报为合法/非法；UI 文案保持「结构校验」定位。

use std::collections::HashMap;

use quick_xml::events::Event;
use quick_xml::reader::Reader;

/// 校验结果：成功时返回根元素名。
///
/// # Errors
///
/// XSD/XML 非良构、根元素未声明或结构/类型/属性不满足时返回可读错误。
pub fn validate(xsd: &str, xml: &str) -> Result<String, String> {
    if xsd.trim().is_empty() || xml.trim().is_empty() {
        return Err("empty input".to_string());
    }
    let schema_xml = parse_xml(xsd)?;
    let schema = Schema::from_root(&schema_xml)?;
    let root = parse_xml(xml)?;
    let Some(def) = schema.roots.get(&root.name) else {
        return Err(format!(
            "root element <{}> is not declared in XSD",
            root.name
        ));
    };
    validate_element(&root, def, &schema, &format!("/{}", root.name))?;
    Ok(root.name)
}

// ---------------------------------------------------------------------------
// XML 树
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
struct XNode {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<Self>,
    text: String,
}

impl XNode {
    fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

/// 解析 XML 为节点树；元素名去命名空间前缀。
fn parse_xml(text: &str) -> Result<XNode, String> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(false);
    let mut stack: Vec<XNode> = Vec::new();
    let mut root: Option<XNode> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Eof) => break,
            Ok(Event::Start(element)) => {
                stack.push(node_from_start(&element)?);
            }
            Ok(Event::Empty(element)) => {
                let node = node_from_start(&element)?;
                attach(&mut stack, &mut root, node);
            }
            Ok(Event::End(_)) => {
                let Some(node) = stack.pop() else {
                    return Err("unexpected closing tag".to_string());
                };
                attach(&mut stack, &mut root, node);
            }
            Ok(Event::Text(content)) => {
                let raw = String::from_utf8_lossy(content.as_ref());
                let value = quick_xml::escape::unescape(&raw).map_err(|error| error.to_string())?;
                if let Some(node) = stack.last_mut() {
                    node.text.push_str(value.as_ref());
                }
            }
            Ok(Event::CData(content)) => {
                let value = String::from_utf8_lossy(content.as_ref());
                if let Some(node) = stack.last_mut() {
                    node.text.push_str(value.as_ref());
                }
            }
            Ok(_) => {}
            Err(error) => return Err(error.to_string()),
        }
    }

    if !stack.is_empty() {
        return Err("malformed XML".to_string());
    }
    root.ok_or_else(|| "no root element".to_string())
}

fn node_from_start(element: &quick_xml::events::BytesStart<'_>) -> Result<XNode, String> {
    let mut node = XNode {
        name: local_name(element.name().as_ref()),
        ..XNode::default()
    };
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|error| error.to_string())?;
        let key = local_name(attribute.key.as_ref());
        let value = attribute
            .unescape_value()
            .map_err(|error| error.to_string())?
            .into_owned();
        node.attributes.push((key, value));
    }
    Ok(node)
}

fn attach(stack: &mut [XNode], root: &mut Option<XNode>, node: XNode) {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(node);
    } else if root.is_none() {
        *root = Some(node);
    }
}

fn local_name(name: &[u8]) -> String {
    let full = String::from_utf8_lossy(name);
    full.rsplit(':').next().unwrap_or(&full).to_string()
}

// ---------------------------------------------------------------------------
// XSD 模式
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
struct Schema {
    roots: HashMap<String, ElementDef>,
    complex_types: HashMap<String, ElementDef>,
    simple_types: HashMap<String, SimpleType>,
}

#[derive(Debug, Clone, Default)]
struct ElementDef {
    type_name: Option<String>,
    complex: Option<ComplexDef>,
    simple: Option<SimpleType>,
}

#[derive(Debug, Clone, Default)]
struct ComplexDef {
    sequence: Vec<Child>,
    all: Vec<Child>,
    choice: Vec<Child>,
    attributes: Vec<Attr>,
}

#[derive(Debug, Clone, Default)]
struct Child {
    name: String,
    type_name: Option<String>,
    min: usize,
    max: Option<usize>,
    inline: Option<Box<ElementDef>>,
}

#[derive(Debug, Clone, Default)]
struct Attr {
    name: String,
    type_name: Option<String>,
    required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum SimpleType {
    Any,
    String,
    Integer,
    Decimal,
    Boolean,
    Date,
    Enum(Vec<String>),
    Unknown,
}

impl Schema {
    fn from_root(root: &XNode) -> Result<Self, String> {
        if root.name != "schema" {
            return Err("XSD root must be <xs:schema>".to_string());
        }
        let mut schema = Self::default();
        for node in &root.children {
            match node.name.as_str() {
                "element" => {
                    if let Some(name) = node.attribute("name") {
                        schema.roots.insert(name.to_string(), element_def(node));
                    }
                }
                "complexType" => {
                    if let Some(name) = node.attribute("name") {
                        schema.complex_types.insert(
                            name.to_string(),
                            ElementDef {
                                complex: Some(parse_complex(node)),
                                ..ElementDef::default()
                            },
                        );
                    }
                }
                "simpleType" => {
                    if let Some(name) = node.attribute("name") {
                        schema
                            .simple_types
                            .insert(name.to_string(), parse_simple(node));
                    }
                }
                _ => {}
            }
        }
        if schema.roots.is_empty() {
            return Err("no xs:element declarations found in XSD".to_string());
        }
        Ok(schema)
    }
}

fn element_def(node: &XNode) -> ElementDef {
    let mut def = ElementDef {
        type_name: node.attribute("type").map(ToString::to_string),
        ..ElementDef::default()
    };
    for child in &node.children {
        match child.name.as_str() {
            "complexType" => def.complex = Some(parse_complex(child)),
            "simpleType" => def.simple = Some(parse_simple(child)),
            _ => {}
        }
    }
    def
}

fn parse_complex(node: &XNode) -> ComplexDef {
    let mut complex = ComplexDef::default();
    for child in &node.children {
        match child.name.as_str() {
            "sequence" => complex.sequence = parse_children(child),
            "all" => complex.all = parse_children(child),
            "choice" => complex.choice = parse_children(child),
            "attribute" => complex.attributes.push(parse_attr(child)),
            _ => {}
        }
    }
    complex
}

fn parse_children(node: &XNode) -> Vec<Child> {
    node.children
        .iter()
        .filter(|child| child.name == "element")
        .filter_map(|child| {
            let name = child.attribute("name")?.to_string();
            let min = child
                .attribute("minOccurs")
                .and_then(|value| value.parse().ok())
                .unwrap_or(1);
            let max = match child.attribute("maxOccurs") {
                Some("unbounded") => None,
                Some(value) => Some(value.parse().ok()?),
                None => Some(1),
            };
            let inline = if child
                .children
                .iter()
                .any(|nested| nested.name == "complexType" || nested.name == "simpleType")
            {
                Some(Box::new(element_def(child)))
            } else {
                None
            };
            Some(Child {
                name,
                type_name: child.attribute("type").map(ToString::to_string),
                min,
                max,
                inline,
            })
        })
        .collect()
}

fn parse_attr(node: &XNode) -> Attr {
    Attr {
        name: node.attribute("name").unwrap_or_default().to_string(),
        type_name: node.attribute("type").map(ToString::to_string),
        required: node.attribute("use") == Some("required"),
    }
}

fn parse_simple(node: &XNode) -> SimpleType {
    let Some(restriction) = node
        .children
        .iter()
        .find(|child| child.name == "restriction")
    else {
        return SimpleType::Unknown;
    };
    let enum_values: Vec<String> = restriction
        .children
        .iter()
        .filter(|child| child.name == "enumeration")
        .filter_map(|child| child.attribute("value").map(ToString::to_string))
        .collect();
    if !enum_values.is_empty() {
        return SimpleType::Enum(enum_values);
    }
    restriction
        .attribute("base")
        .map_or(SimpleType::Unknown, simple_type)
}

fn simple_type(name: &str) -> SimpleType {
    match name.rsplit(':').next().unwrap_or(name) {
        "string" | "normalizedString" | "token" | "anyURI" | "NMTOKEN" | "Name" => {
            SimpleType::String
        }
        "int" | "integer" | "long" | "short" | "byte" | "unsignedInt" | "unsignedLong"
        | "nonNegativeInteger" | "positiveInteger" => SimpleType::Integer,
        "decimal" | "double" | "float" => SimpleType::Decimal,
        "boolean" => SimpleType::Boolean,
        "date" | "dateTime" | "time" => SimpleType::Date,
        "anyType" => SimpleType::Any,
        _ => SimpleType::Unknown,
    }
}

// ---------------------------------------------------------------------------
// 校验
// ---------------------------------------------------------------------------

fn validate_element(
    node: &XNode,
    def: &ElementDef,
    schema: &Schema,
    path: &str,
) -> Result<(), String> {
    // 命名类型解析：复杂类型优先于简单类型。
    if let Some(type_name) = def.type_name.as_deref() {
        if let Some(named) = schema.complex_types.get(local_type(type_name)) {
            return validate_element(node, named, schema, path);
        }
        if let Some(simple) = schema.simple_types.get(local_type(type_name)) {
            return validate_text(node, simple, path);
        }
        let simple = simple_type(type_name);
        if simple != SimpleType::Unknown {
            return validate_text(node, &simple, path);
        }
    }

    if let Some(simple) = def.simple.as_ref() {
        return validate_text(node, simple, path);
    }

    let Some(complex) = def.complex.as_ref() else {
        return Ok(());
    };

    for attr in &complex.attributes {
        match node.attribute(&attr.name) {
            Some(value) => {
                if let Some(type_name) = attr.type_name.as_deref() {
                    let simple = schema
                        .simple_types
                        .get(local_type(type_name))
                        .cloned()
                        .unwrap_or_else(|| simple_type(type_name));
                    validate_scalar(value, &simple, &format!("{path}@{}", attr.name))?;
                }
            }
            None if attr.required => {
                return Err(format!(
                    "{path}: missing required attribute `{}`",
                    attr.name
                ));
            }
            None => {}
        }
    }

    if !complex.sequence.is_empty() {
        validate_sequence(node, &complex.sequence, schema, path)?;
    } else if !complex.all.is_empty() {
        validate_all(node, &complex.all, schema, path)?;
    } else if !complex.choice.is_empty() {
        validate_choice(node, &complex.choice, schema, path)?;
    }
    Ok(())
}

fn validate_sequence(
    node: &XNode,
    expected: &[Child],
    schema: &Schema,
    path: &str,
) -> Result<(), String> {
    let mut index = 0;
    for child in expected {
        let mut count = 0;
        while index < node.children.len() && node.children[index].name == child.name {
            validate_child(&node.children[index], child, schema, path)?;
            count += 1;
            index += 1;
            if child.max.is_some_and(|max| count >= max) {
                break;
            }
        }
        if count < child.min {
            return Err(format!(
                "{path}: expected at least {} <{}>, found {count}",
                child.min, child.name
            ));
        }
        if child.max.is_some_and(|max| count > max) {
            return Err(format!(
                "{path}: <{}> occurs more than {} times",
                child.name,
                child.max.unwrap_or_default()
            ));
        }
    }
    if index < node.children.len() {
        return Err(format!(
            "{path}: unexpected element <{}>",
            node.children[index].name
        ));
    }
    Ok(())
}

fn validate_all(
    node: &XNode,
    expected: &[Child],
    schema: &Schema,
    path: &str,
) -> Result<(), String> {
    let mut counts = vec![0usize; expected.len()];
    for actual in &node.children {
        let Some(position) = expected.iter().position(|child| child.name == actual.name) else {
            return Err(format!("{path}: unexpected element <{}>", actual.name));
        };
        validate_child(actual, &expected[position], schema, path)?;
        counts[position] += 1;
        if expected[position]
            .max
            .is_some_and(|max| counts[position] > max)
        {
            return Err(format!(
                "{path}: <{}> occurs more than {} times",
                actual.name,
                expected[position].max.unwrap_or(1)
            ));
        }
    }
    for (position, child) in expected.iter().enumerate() {
        if counts[position] < child.min {
            return Err(format!(
                "{path}: expected at least {} <{}>, found {}",
                child.min, child.name, counts[position]
            ));
        }
    }
    Ok(())
}

fn validate_choice(
    node: &XNode,
    options: &[Child],
    schema: &Schema,
    path: &str,
) -> Result<(), String> {
    let mut matched = 0;
    for actual in &node.children {
        let Some(option) = options.iter().find(|child| child.name == actual.name) else {
            return Err(format!("{path}: unexpected element <{}>", actual.name));
        };
        validate_child(actual, option, schema, path)?;
        matched += 1;
    }
    if matched == 0 {
        return Err(format!("{path}: none of the choice elements were found"));
    }
    Ok(())
}

fn validate_child(node: &XNode, child: &Child, schema: &Schema, path: &str) -> Result<(), String> {
    let child_path = format!("{path}/{}", child.name);
    if let Some(inline) = child.inline.as_deref() {
        return validate_element(node, inline, schema, &child_path);
    }
    let def = ElementDef {
        type_name: child.type_name.clone(),
        ..ElementDef::default()
    };
    validate_element(node, &def, schema, &child_path)
}

fn validate_text(node: &XNode, simple: &SimpleType, path: &str) -> Result<(), String> {
    if !node.children.is_empty() {
        return Err(format!("{path}: simple type cannot contain child elements"));
    }
    validate_scalar(node.text.trim(), simple, path)
}

fn validate_scalar(value: &str, simple: &SimpleType, path: &str) -> Result<(), String> {
    let valid = match simple {
        SimpleType::Any | SimpleType::String | SimpleType::Unknown => true,
        SimpleType::Integer => value.parse::<i64>().is_ok(),
        SimpleType::Decimal => value.parse::<f64>().is_ok(),
        SimpleType::Boolean => matches!(value, "true" | "false" | "1" | "0"),
        SimpleType::Date => looks_like_date(value),
        SimpleType::Enum(values) => values.iter().any(|item| item == value),
    };
    if valid {
        Ok(())
    } else {
        Err(format!("{path}: invalid value `{value}` for expected type"))
    }
}

fn looks_like_date(value: &str) -> bool {
    let date = value.split('T').next().unwrap_or(value);
    let mut parts = date.split('-');
    let (Some(year), Some(month), Some(day), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    year.len() == 4
        && year.chars().all(|ch| ch.is_ascii_digit())
        && month.len() == 2
        && day.len() == 2
        && month.parse::<u8>().is_ok()
        && day.parse::<u8>().is_ok()
}

fn local_type(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const XSD: &str = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
      <xs:element name="note" type="xs:string"/>
    </xs:schema>"#;

    #[test]
    fn accepts_declared_root() {
        assert_eq!(validate(XSD, "<note>hi</note>").unwrap(), "note");
    }

    #[test]
    fn rejects_undeclared_root() {
        assert!(validate(XSD, "<other/>").is_err());
    }

    #[test]
    fn rejects_malformed_inputs() {
        assert!(validate("<xs:schema>", "<note/>").is_err());
        assert!(validate(XSD, "<note>").is_err());
        assert!(validate("", "<note/>").is_err());
    }

    const SHAPE_XSD: &str = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
      <xs:element name="book">
        <xs:complexType>
          <xs:sequence>
            <xs:element name="title" type="xs:string"/>
            <xs:element name="year" type="xs:int"/>
            <xs:element name="tag" type="xs:string" minOccurs="0" maxOccurs="unbounded"/>
          </xs:sequence>
          <xs:attribute name="id" type="xs:int" use="required"/>
        </xs:complexType>
      </xs:element>
    </xs:schema>"#;

    #[test]
    fn validates_sequence_and_attributes() {
        let xml =
            r#"<book id="7"><title>Rust</title><year>2024</year><tag>a</tag><tag>b</tag></book>"#;
        assert_eq!(validate(SHAPE_XSD, xml).unwrap(), "book");
    }

    #[test]
    fn rejects_missing_required_attribute() {
        let xml = "<book><title>Rust</title><year>2024</year></book>";
        assert!(validate(SHAPE_XSD, xml).is_err());
    }

    #[test]
    fn rejects_wrong_child_order() {
        let xml = r#"<book id="1"><year>2024</year><title>Rust</title></book>"#;
        assert!(validate(SHAPE_XSD, xml).is_err());
    }

    #[test]
    fn rejects_invalid_integer() {
        let xml = r#"<book id="1"><title>Rust</title><year>abc</year></book>"#;
        assert!(validate(SHAPE_XSD, xml).is_err());
    }

    #[test]
    fn validates_enumeration() {
        let xsd = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
          <xs:element name="color">
            <xs:simpleType>
              <xs:restriction base="xs:string">
                <xs:enumeration value="red"/>
                <xs:enumeration value="blue"/>
              </xs:restriction>
            </xs:simpleType>
          </xs:element>
        </xs:schema>"#;
        assert!(validate(xsd, "<color>blue</color>").is_ok());
        assert!(validate(xsd, "<color>green</color>").is_err());
    }

    #[test]
    fn validates_all_and_min_occurs() {
        let xsd = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
          <xs:element name="config">
            <xs:complexType>
              <xs:all>
                <xs:element name="a" type="xs:string" minOccurs="1"/>
                <xs:element name="b" type="xs:int" minOccurs="0"/>
              </xs:all>
            </xs:complexType>
          </xs:element>
        </xs:schema>"#;
        assert!(validate(xsd, "<config><b>2</b><a>x</a></config>").is_ok());
        assert!(validate(xsd, "<config><b>2</b></config>").is_err());
    }
}
