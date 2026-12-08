//! XSD 校验：`xsd-schema` 纯 Rust 实现，替代 Tauri 侧 libxml2 WASM。
//!
//! 流程与 Tauri 版一致：
//! 1. 先对 XML 与 XSD 各做一次良构性预检（quick-xml 可解析性），
//!    语法错误直接归类到对应输入侧并带行号；
//! 2. XSD 交给 `SchemaSetBuilder` 编译成 `SchemaSet`；
//! 3. 用 `SchemaValidator` + `CollectingValidationSink` 驱动 `quick-xml`
//!    事件流，收集全部校验错误。
//!
//! 单侧输入为空时只检查另一侧的良构性；两侧都为空返回 [`ValidateOutcome::Idle`]。

use quick_xml::Reader;
use quick_xml::events::Event;
use xsd_schema::SchemaSetBuilder;
use xsd_schema::validation::{
    CollectingValidationSink, DriveError, SchemaValidator, SchemaValidity, ValidationError,
    ValidationFlags, drive_quick_xml,
};

/// 一条校验问题：消息 + 可选 1 基行号。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub message: String,
    pub line: Option<usize>,
}

/// 逻辑层校验结论（UI 的 running 状态由视图自己维护）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ValidateOutcome {
    /// 输入不足以校验（两侧都为空，或单侧为空且非空侧良构）。
    Idle,
    /// XML 不是良构文档。
    XmlInvalid(Issue),
    /// XSD 不是良构文档，或模式编译失败。
    XsdInvalid(Issue),
    /// XML 通过 XSD 校验。
    Valid,
    /// XML 违反 XSD 约束；列出全部可收集的错误。
    Invalid(Vec<Issue>),
}

/// 执行一次完整校验；单侧为空时只做良构性检查。
pub fn validate(xsd: &str, xml: &str) -> ValidateOutcome {
    let xsd_empty = xsd.trim().is_empty();
    let xml_empty = xml.trim().is_empty();

    if xsd_empty && xml_empty {
        return ValidateOutcome::Idle;
    }
    if xml_empty {
        return match check_well_formed(xsd) {
            Ok(()) => ValidateOutcome::Idle,
            Err(issue) => ValidateOutcome::XsdInvalid(issue),
        };
    }
    if xsd_empty {
        return match check_well_formed(xml) {
            Ok(()) => ValidateOutcome::Idle,
            Err(issue) => ValidateOutcome::XmlInvalid(issue),
        };
    }

    if let Err(issue) = check_well_formed(xml) {
        return ValidateOutcome::XmlInvalid(issue);
    }
    if let Err(issue) = check_well_formed(xsd) {
        return ValidateOutcome::XsdInvalid(issue);
    }

    // XSD 1.1 语义：xs:assert / type alternatives 参与校验（XSD 1.0 模式是其子集）。
    let schema_set = match SchemaSetBuilder::xsd11()
        .add_source(xsd, "schema.xsd")
        .and_then(xsd_schema::SchemaSetBuilder::compile)
    {
        Ok(compiled) => compiled.into_schema_set(),
        Err(error) => {
            return ValidateOutcome::XsdInvalid(issue_from_message(&error.to_string()));
        }
    };

    let validator = SchemaValidator::new(
        &schema_set,
        ValidationFlags::default() | ValidationFlags::PROCESS_ASSERTIONS,
    );
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut runtime = validator.start_run(CollectingValidationSink {
        errors: &mut errors,
        warnings: &mut warnings,
    });
    let drive = drive_quick_xml(xml.as_bytes(), &mut runtime, &schema_set);
    // 先释放 runtime 对 errors 的可变借用，再读取收集结果。
    drop(runtime);

    let issues: Vec<Issue> = errors
        .iter()
        .map(|error| issue_from_error(error, xml))
        .collect();
    // 模式组件解析错误（未知类型 / 非法组合）属于 XSD 侧失败，与 libxml2 的
    // 分类一致；xsd-schema 把它们和实例校验错误一起收集，这里按前缀区分。
    if let Some(issue) = issues.iter().find(|issue| {
        issue.message.starts_with("[src-resolve]") || issue.message.starts_with("[s4s-")
    }) {
        return ValidateOutcome::XsdInvalid(issue.clone());
    }
    match drive {
        Ok(outcome) => match outcome.root_validity {
            Some(SchemaValidity::Invalid) => {
                if issues.is_empty() {
                    ValidateOutcome::Invalid(vec![Issue {
                        message: "document is not valid against the XSD".to_string(),
                        line: None,
                    }])
                } else {
                    ValidateOutcome::Invalid(issues)
                }
            }
            _ if !issues.is_empty() => ValidateOutcome::Invalid(issues),
            _ => ValidateOutcome::Valid,
        },
        Err(error @ (DriveError::NotWellFormed(_) | DriveError::LimitExceeded(_))) => {
            ValidateOutcome::XmlInvalid(issue_from_drive_message(&error.to_string(), xml))
        }
        Err(DriveError::Io(error)) => ValidateOutcome::XmlInvalid(Issue {
            message: format!("I/O error: {error}"),
            line: None,
        }),
        Err(DriveError::Validation(error)) => {
            if issues.is_empty() {
                ValidateOutcome::Invalid(vec![issue_from_error(&error, xml)])
            } else {
                ValidateOutcome::Invalid(issues)
            }
        }
        Err(other) => {
            ValidateOutcome::XmlInvalid(issue_from_drive_message(&other.to_string(), xml))
        }
    }
}

/// quick-xml 良构性预检：标签配对、单一根元素、根外不得有非空白文本。
fn check_well_formed(text: &str) -> Result<(), Issue> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(false);

    let mut depth = 0usize;
    let mut roots = 0usize;

    loop {
        match reader.read_event() {
            Ok(Event::Start(_)) => {
                if depth == 0 {
                    roots += 1;
                }
                depth += 1;
            }
            Ok(Event::Empty(_)) => {
                if depth == 0 {
                    roots += 1;
                }
            }
            Ok(Event::End(_)) => {
                depth = depth.saturating_sub(1);
            }
            Ok(Event::Text(content)) => {
                if depth == 0 && !String::from_utf8_lossy(content.as_ref()).trim().is_empty() {
                    return Err(Issue {
                        message: "text outside the root element".to_string(),
                        line: Some(line_at_byte(
                            text,
                            usize::try_from(reader.buffer_position()).unwrap_or(usize::MAX),
                        )),
                    });
                }
            }
            Ok(Event::Eof) => {
                if depth > 0 {
                    return Err(Issue {
                        message: "unexpected end of input: unclosed element".to_string(),
                        line: Some(line_at_byte(text, text.len())),
                    });
                }
                if roots == 0 {
                    return Err(Issue {
                        message: "no root element".to_string(),
                        line: None,
                    });
                }
                if roots > 1 {
                    return Err(Issue {
                        message: "multiple root elements".to_string(),
                        line: None,
                    });
                }
                return Ok(());
            }
            Ok(_) => {}
            Err(error) => {
                return Err(Issue {
                    message: error.to_string(),
                    line: Some(line_at_byte(
                        text,
                        usize::try_from(reader.error_position()).unwrap_or(usize::MAX),
                    )),
                });
            }
        }
    }
}

/// 优先使用结构化 `location` 的行号，缺失时从 `Display` 文本提取。
fn issue_from_error(error: &ValidationError, xml: &str) -> Issue {
    let message = error.to_string();
    let line = error
        .location
        .as_ref()
        .map(|location| location.line)
        .or_else(|| extract_line(&message))
        .or_else(|| {
            error
                .instance_path()
                .and_then(|path| line_from_instance_path(&path.to_string(), xml))
        });
    Issue { message, line }
}

/// 由 PSVI 实例路径（如 `/Q{}qty[1]`）在 XML 原文中定位首个同名元素行。
fn line_from_instance_path(path: &str, xml: &str) -> Option<usize> {
    let segment = path.rsplit('/').next()?.split('[').next()?;
    let name = segment.rsplit('}').next().unwrap_or(segment);
    if name.is_empty() {
        return None;
    }
    let needle = format!("<{name}");
    let offset = xml.find(&needle)?;
    Some(line_at_byte(xml, offset))
}

/// `drive_quick_xml` 的错误消息通常带 `at byte N`，据此换算行号。
fn issue_from_drive_message(message: &str, xml: &str) -> Issue {
    let line = extract_byte_offset(message)
        .map(|offset| line_at_byte(xml, offset))
        .or_else(|| extract_line(message));
    Issue {
        message: message.to_string(),
        line,
    }
}

/// 模式编译错误：错误文本形如 `... at schema.xsd:2:5: ...`。
fn issue_from_message(message: &str) -> Issue {
    Issue {
        message: message.to_string(),
        line: extract_line(message),
    }
}

/// 1 基行号；偏移落在 UTF-8 字符中间时回退到最近的字符边界。
fn line_at_byte(text: &str, byte: usize) -> usize {
    let mut boundary = byte.min(text.len());
    while boundary > 0 && !text.is_char_boundary(boundary) {
        boundary -= 1;
    }
    text[..boundary].matches('\n').count() + 1
}

fn extract_byte_offset(message: &str) -> Option<usize> {
    let lower = message.to_ascii_lowercase();
    let start = lower.find("byte ")? + "byte ".len();
    lower[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .ok()
}

/// 从错误文本提取行号：先找 `line N`，再找 `uri:line:column`。
fn extract_line(message: &str) -> Option<usize> {
    let lower = message.to_ascii_lowercase();
    let mut search_from = 0;
    while let Some(found) = lower[search_from..].find("line") {
        let after = search_from + found + "line".len();
        let rest = lower[after..].trim_start_matches([' ', ':']);
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if let Ok(line) = digits.parse::<usize>() {
            return Some(line);
        }
        search_from = after;
    }
    extract_colon_line(&lower)
}

/// 解析 `uri:line:column` 形式（`SourceLocation` 的 `Display` 输出）。
fn extract_colon_line(message: &str) -> Option<usize> {
    for token in message.split_whitespace() {
        let segments: Vec<&str> = token.split(':').collect();
        for pair in segments.windows(2) {
            if let (Ok(line), Ok(_column)) = (pair[0].parse::<usize>(), pair[1].parse::<usize>()) {
                return Some(line);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const QTY_XSD: &str = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
      <xs:element name="qty" type="xs:positiveInteger"/>
    </xs:schema>"#;

    const BOOK_XSD: &str = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
      <xs:element name="book">
        <xs:complexType>
          <xs:sequence>
            <xs:element name="title" type="xs:string"/>
            <xs:element name="year" type="xs:int"/>
          </xs:sequence>
        </xs:complexType>
      </xs:element>
    </xs:schema>"#;

    #[test]
    fn accepts_valid_instance() {
        assert_eq!(validate(QTY_XSD, "<qty>5</qty>"), ValidateOutcome::Valid);
    }

    #[test]
    fn rejects_positive_integer_out_of_range() {
        assert!(matches!(
            validate(QTY_XSD, "<qty>0</qty>"),
            ValidateOutcome::Invalid(issues) if !issues.is_empty()
        ));
    }

    #[test]
    fn rejects_missing_required_element() {
        assert!(matches!(
            validate(BOOK_XSD, "<book><title>Rust</title></book>"),
            ValidateOutcome::Invalid(issues) if !issues.is_empty()
        ));
    }

    #[test]
    fn rejects_type_mismatch() {
        assert!(matches!(
            validate(
                BOOK_XSD,
                "<book><title>Rust</title><year>abc</year></book>"
            ),
            ValidateOutcome::Invalid(issues) if !issues.is_empty()
        ));
    }

    #[test]
    fn accepts_well_formed_book() {
        assert_eq!(
            validate(
                BOOK_XSD,
                "<book><title>Rust</title><year>2024</year></book>"
            ),
            ValidateOutcome::Valid
        );
    }

    #[test]
    fn reports_xml_syntax_error() {
        assert!(matches!(
            validate(QTY_XSD, "<qty>5</other>"),
            ValidateOutcome::XmlInvalid(issue) if issue.line.is_some()
        ));
    }

    #[test]
    fn reports_xsd_syntax_error() {
        assert!(matches!(
            validate("<xs:schema>", "<qty>5</qty>"),
            ValidateOutcome::XsdInvalid(_)
        ));

        let bad_type = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
          <xs:element name="qty" type="xs:not-a-real-type"/>
        </xs:schema>"#;
        assert!(matches!(
            validate(bad_type, "<qty>5</qty>"),
            ValidateOutcome::XsdInvalid(_)
        ));
    }

    #[test]
    fn xsd11_assertions_are_enforced() {
        let schema = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" version="1.1">
          <xs:element name="person">
            <xs:complexType>
              <xs:attribute name="age" type="xs:int"/>
              <xs:assert test="@age >= 18"/>
            </xs:complexType>
          </xs:element>
        </xs:schema>"#;
        assert_eq!(
            validate(schema, r#"<person age="21"/>"#),
            ValidateOutcome::Valid
        );
        assert!(matches!(
            validate(schema, r#"<person age="7"/>"#),
            ValidateOutcome::Invalid(issues) if !issues.is_empty()
        ));
    }

    #[test]
    fn empty_sides_stay_idle() {
        assert_eq!(validate("", ""), ValidateOutcome::Idle);
        assert_eq!(validate("   ", "<qty>5</qty>"), ValidateOutcome::Idle);
    }

    #[test]
    fn extracts_line_numbers_from_error_text() {
        assert_eq!(extract_line("error at line 12: bad value"), Some(12));
        assert_eq!(extract_line("schema.xsd:3:10: bad type"), Some(3));
        assert_eq!(extract_line("no location here"), None);
    }
}
