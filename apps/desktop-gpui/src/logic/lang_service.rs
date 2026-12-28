//! 内建语言服务（不依赖外部 LSP 进程）：文档符号、转到定义、语义补全候选与基础诊断。
//!
//! 纯函数模块，可被编辑器 UI 与单测直接调用；面向 Rust / JS / TS / Python / Go /
//! Java / C / C++ / JSON / Markdown 等已支持语言族，未知语言回退为无符号/无补全。

use std::collections::HashSet;
use std::ops::Range;

/// 文档符号种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SymbolKind {
    Function,
    Type,
    Constant,
    Variable,
    Module,
    Heading,
    Key,
}

impl SymbolKind {
    /// 符号种类短标签（用于状态与测试）。
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Function => "fn",
            Self::Type => "type",
            Self::Constant => "const",
            Self::Variable => "var",
            Self::Module => "mod",
            Self::Heading => "heading",
            Self::Key => "key",
        }
    }
}

/// 文档内符号（行列均为 1-based；`column` 按字符计）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentSymbol {
    pub name: String,
    pub kind: SymbolKind,
    pub line: usize,
    pub column: usize,
}

/// 诊断严重级别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Error,
    Warning,
}

/// 单条诊断。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub line: usize,
    pub column: usize,
    pub message: String,
    pub severity: DiagnosticSeverity,
}

/// 把编辑器语言 id 归一为语言族（`jsts` 表示 JS/TS/JSX/TSX）。
#[must_use]
pub fn language_family(language: Option<&str>) -> &'static str {
    match language
        .unwrap_or("plaintext")
        .to_ascii_lowercase()
        .as_str()
    {
        "rust" => "rust",
        "javascript" | "js" | "jsx" | "typescript" | "ts" | "tsx" => "jsts",
        "python" | "py" => "python",
        "json" | "jsonc" => "json",
        "markdown" | "md" => "markdown",
        "go" | "golang" => "go",
        "java" => "java",
        "c" | "cpp" | "c++" | "h" | "hpp" => "c",
        "sql" => "sql",
        "css" | "scss" => "css",
        _ => "plaintext",
    }
}

fn is_ident_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn take_ident(rest: &str) -> Option<&str> {
    let start = rest.find(is_ident_char)?;
    let rest = &rest[start..];
    let end = rest
        .char_indices()
        .find(|(_, ch)| !is_ident_char(*ch))
        .map_or(rest.len(), |(index, _)| index);
    (end > 0).then_some(&rest[..end])
}

fn strip_rust_prefix(mut rest: &str) -> &str {
    'outer: loop {
        let trimmed = rest.trim_start();
        if let Some(after) = trimmed.strip_prefix("pub") {
            if after.starts_with('(') {
                if let Some(close) = after.find(')') {
                    rest = &after[close + 1..];
                    continue 'outer;
                }
            } else if after.is_empty() || after.chars().next().is_some_and(char::is_whitespace) {
                rest = after.trim_start();
                continue 'outer;
            }
        }
        for qualifier in ["async ", "unsafe ", "default "] {
            if let Some(after) = trimmed.strip_prefix(qualifier) {
                rest = after;
                continue 'outer;
            }
        }
        return trimmed;
    }
}

fn parse_rust(trimmed: &str, line: usize, column: usize) -> Option<DocumentSymbol> {
    if trimmed.starts_with("//") {
        return None;
    }
    let rest = strip_rust_prefix(trimmed);
    if let Some(after) = rest.strip_prefix("const fn ") {
        return take_ident(after).map(|name| DocumentSymbol {
            name: name.to_string(),
            kind: SymbolKind::Function,
            line,
            column,
        });
    }
    let keywords: [(&str, SymbolKind); 9] = [
        ("fn ", SymbolKind::Function),
        ("struct ", SymbolKind::Type),
        ("enum ", SymbolKind::Type),
        ("trait ", SymbolKind::Type),
        ("type ", SymbolKind::Type),
        ("mod ", SymbolKind::Module),
        ("const ", SymbolKind::Constant),
        ("static ", SymbolKind::Constant),
        ("macro_rules! ", SymbolKind::Function),
    ];
    for (keyword, kind) in keywords {
        if let Some(after) = rest.strip_prefix(keyword) {
            return take_ident(after).map(|name| DocumentSymbol {
                name: name.to_string(),
                kind,
                line,
                column,
            });
        }
    }
    None
}

fn parse_jsts(trimmed: &str, line: usize, column: usize) -> Option<DocumentSymbol> {
    if trimmed.starts_with("//") || trimmed.starts_with('*') {
        return None;
    }
    let mut rest = trimmed;
    loop {
        let next = ["export ", "default ", "declare ", "abstract ", "async "]
            .iter()
            .find_map(|prefix| rest.strip_prefix(prefix));
        match next {
            Some(after) => rest = after,
            None => break,
        }
    }
    for (keyword, kind) in [
        ("function ", SymbolKind::Function),
        ("class ", SymbolKind::Type),
        ("interface ", SymbolKind::Type),
        ("type ", SymbolKind::Type),
        ("enum ", SymbolKind::Type),
        ("namespace ", SymbolKind::Module),
    ] {
        if let Some(after) = rest.strip_prefix(keyword) {
            let after = after.trim_start_matches('*').trim_start();
            return take_ident(after).map(|name| DocumentSymbol {
                name: name.to_string(),
                kind,
                line,
                column,
            });
        }
    }
    for keyword in ["const ", "let ", "var "] {
        if let Some(after) = rest.strip_prefix(keyword)
            && let Some(name) = take_ident(after)
            && after[name.len()..].contains('=')
        {
            return Some(DocumentSymbol {
                name: name.to_string(),
                kind: SymbolKind::Variable,
                line,
                column,
            });
        }
    }
    None
}

fn parse_python(trimmed: &str, line: usize, column: usize) -> Option<DocumentSymbol> {
    let rest = trimmed.strip_prefix("async ").unwrap_or(trimmed);
    for (keyword, kind) in [("def ", SymbolKind::Function), ("class ", SymbolKind::Type)] {
        if let Some(after) = rest.strip_prefix(keyword) {
            return take_ident(after).map(|name| DocumentSymbol {
                name: name.to_string(),
                kind,
                line,
                column,
            });
        }
    }
    None
}

fn parse_go(trimmed: &str, line: usize, column: usize) -> Option<DocumentSymbol> {
    if let Some(after) = trimmed.strip_prefix("func ") {
        let after = after.trim_start();
        let after = if after.starts_with('(') {
            after
                .find(')')
                .map_or(after, |close| after[close + 1..].trim_start())
        } else {
            after
        };
        return take_ident(after).map(|name| DocumentSymbol {
            name: name.to_string(),
            kind: SymbolKind::Function,
            line,
            column,
        });
    }
    for (keyword, kind) in [
        ("type ", SymbolKind::Type),
        ("package ", SymbolKind::Module),
        ("const ", SymbolKind::Constant),
        ("var ", SymbolKind::Variable),
    ] {
        if let Some(after) = trimmed.strip_prefix(keyword) {
            return take_ident(after).map(|name| DocumentSymbol {
                name: name.to_string(),
                kind,
                line,
                column,
            });
        }
    }
    None
}

fn parse_markdown(trimmed: &str, line: usize, column: usize) -> Option<DocumentSymbol> {
    let hashes = trimmed.chars().take_while(|ch| *ch == '#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let rest = &trimmed[hashes..];
    if !rest.starts_with(' ') {
        return None;
    }
    let name = rest.trim().trim_end_matches('#').trim();
    (!name.is_empty()).then(|| DocumentSymbol {
        name: name.to_string(),
        kind: SymbolKind::Heading,
        line,
        column,
    })
}

fn parse_json_keys(line: &str, line_no: usize, out: &mut Vec<DocumentSymbol>) {
    let bytes = line.as_bytes();
    let mut index = 0_usize;
    while index < bytes.len() {
        if bytes[index] != b'"' {
            index += 1;
            continue;
        }
        let start = index + 1;
        let Some(rel_end) = line[start..].find('"') else {
            break;
        };
        let end = start + rel_end;
        let key = &line[start..end];
        let mut tail = end + 1;
        while tail < bytes.len() && bytes[tail].is_ascii_whitespace() {
            tail += 1;
        }
        if tail < bytes.len() && bytes[tail] == b':' && !key.is_empty() && !key.contains('\\') {
            out.push(DocumentSymbol {
                name: key.to_string(),
                kind: SymbolKind::Key,
                line: line_no,
                column: line[..index].chars().count() + 1,
            });
        }
        index = end + 1;
    }
}

fn parse_java(trimmed: &str, line: usize, column: usize) -> Option<DocumentSymbol> {
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    for (index, token) in tokens.iter().enumerate() {
        if matches!(*token, "class" | "interface" | "enum" | "record") {
            let name = tokens
                .get(index + 1)?
                .trim_end_matches(|ch: char| !is_ident_char(ch));
            return (!name.is_empty()).then(|| DocumentSymbol {
                name: name.to_string(),
                kind: SymbolKind::Type,
                line,
                column,
            });
        }
    }
    None
}

fn parse_c(trimmed: &str, line: usize, column: usize) -> Option<DocumentSymbol> {
    for (keyword, kind) in [
        ("struct ", SymbolKind::Type),
        ("enum ", SymbolKind::Type),
        ("union ", SymbolKind::Type),
        ("typedef ", SymbolKind::Type),
    ] {
        if let Some(after) = trimmed.strip_prefix(keyword) {
            return take_ident(after).map(|name| DocumentSymbol {
                name: name.to_string(),
                kind,
                line,
                column,
            });
        }
    }
    if trimmed.starts_with('#') {
        return None;
    }
    // `int name(` / `void name(` 形式：含 `(` 且不是控制流语句。
    let open = trimmed.find('(')?;
    let head = trimmed[..open].trim_end();
    if head.starts_with("if")
        || head.starts_with("for")
        || head.starts_with("while")
        || head.starts_with("switch")
        || head.starts_with("return")
    {
        return None;
    }
    let name = head
        .rsplit(|ch: char| !is_ident_char(ch))
        .next()
        .filter(|name| !name.is_empty())?;
    Some(DocumentSymbol {
        name: name.to_string(),
        kind: SymbolKind::Function,
        line,
        column,
    })
}

/// 提取文档符号（按行顺序，最多 500 个）。
#[must_use]
pub fn document_symbols(text: &str, language: Option<&str>) -> Vec<DocumentSymbol> {
    let family = language_family(language);
    let mut symbols = Vec::new();
    for (index, raw_line) in text.lines().enumerate() {
        if symbols.len() >= 500 {
            break;
        }
        let line_no = index + 1;
        if family == "json" {
            parse_json_keys(raw_line, line_no, &mut symbols);
            continue;
        }
        let trimmed_start = raw_line.trim_start_matches([' ', '\t']);
        let column = raw_line.chars().count() - trimmed_start.chars().count() + 1;
        let trimmed = trimmed_start.trim_end();
        let parsed = match family {
            "rust" => parse_rust(trimmed, line_no, column),
            "jsts" => parse_jsts(trimmed, line_no, column),
            "python" => parse_python(trimmed, line_no, column),
            "go" => parse_go(trimmed, line_no, column),
            "markdown" => parse_markdown(trimmed, line_no, column),
            "java" => parse_java(trimmed, line_no, column),
            "c" => parse_c(trimmed, line_no, column),
            _ => None,
        };
        if let Some(mut symbol) = parsed {
            let offset_chars = trimmed
                .find(&symbol.name)
                .map_or(0, |offset| trimmed[..offset].chars().count());
            symbol.column = column + offset_chars;
            symbols.push(symbol);
        }
    }
    symbols
}

/// 取 `byte` 处（或紧邻左侧）标识符的字节范围与文本。
#[must_use]
pub fn identifier_at(text: &str, byte: usize) -> Option<(usize, usize, &str)> {
    let mut end = byte.min(text.len());
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    let ch_at = text[end..].chars().next();
    let inside = ch_at.is_some_and(is_ident_char);
    if !inside {
        if end == 0 {
            return None;
        }
        let prev = text[..end].chars().next_back()?;
        if !is_ident_char(prev) {
            return None;
        }
        end -= prev.len_utf8();
    }
    let mut start = end;
    for (index, ch) in text[..end].char_indices().rev() {
        if !is_ident_char(ch) {
            break;
        }
        start = index;
    }
    if start == end {
        return None;
    }
    let tail = &text[end..];
    let tail_len = tail
        .char_indices()
        .find(|(_, ch)| !is_ident_char(*ch))
        .map_or(tail.len(), |(index, _)| index);
    let stop = end + tail_len;
    Some((start, stop, &text[start..stop]))
}

/// 光标处标识符的定义位置：优先取光标之前最近的同名声明，否则取首个声明。
#[must_use]
pub fn definition_for(text: &str, byte: usize, language: Option<&str>) -> Option<DocumentSymbol> {
    let (_, _, name) = identifier_at(text, byte)?;
    let caret_line = text[..byte.min(text.len())]
        .bytes()
        .filter(|b| *b == b'\n')
        .count()
        + 1;
    let symbols = document_symbols(text, language);
    let mut matches = symbols
        .into_iter()
        .filter(|symbol| symbol.name == name && symbol.line != caret_line);
    let mut chosen = matches.next()?;
    for symbol in matches {
        if symbol.line <= caret_line && symbol.line >= chosen.line {
            chosen = symbol;
        }
    }
    Some(chosen)
}

fn ident_prefix_at(text: &str, caret: usize) -> Option<&str> {
    let mut end = caret.min(text.len());
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    let before = &text[..end];
    let mut start = end;
    for (index, ch) in before.char_indices().rev() {
        if !is_ident_char(ch) {
            break;
        }
        start = index;
    }
    (start < end).then_some(&text[start..end])
}

const KEYWORDS: &[(&str, &[&str])] = &[
    (
        "rust",
        &[
            "fn", "let", "mut", "pub", "struct", "enum", "trait", "impl", "type", "const",
            "static", "mod", "use", "crate", "match", "if", "else", "for", "while", "loop",
            "return", "async", "await", "move", "where", "self", "Self", "Some", "None", "Ok",
            "Err", "Result", "Option", "Vec", "String",
        ],
    ),
    (
        "jsts",
        &[
            "function",
            "const",
            "let",
            "var",
            "class",
            "interface",
            "type",
            "enum",
            "import",
            "export",
            "return",
            "async",
            "await",
            "if",
            "else",
            "for",
            "while",
            "switch",
            "case",
            "new",
            "this",
            "typeof",
            "instanceof",
            "extends",
            "implements",
            "public",
            "private",
            "protected",
            "readonly",
        ],
    ),
    (
        "python",
        &[
            "def", "class", "return", "import", "from", "as", "if", "elif", "else", "for", "while",
            "with", "try", "except", "finally", "lambda", "yield", "async", "await", "pass",
            "None", "True", "False",
        ],
    ),
    (
        "go",
        &[
            "func",
            "package",
            "import",
            "type",
            "struct",
            "interface",
            "var",
            "const",
            "return",
            "if",
            "else",
            "for",
            "range",
            "go",
            "defer",
            "select",
            "chan",
            "map",
        ],
    ),
    (
        "java",
        &[
            "class",
            "interface",
            "enum",
            "public",
            "private",
            "protected",
            "static",
            "final",
            "void",
            "int",
            "long",
            "double",
            "boolean",
            "new",
            "return",
            "if",
            "else",
            "for",
            "while",
            "import",
            "package",
            "extends",
            "implements",
            "try",
            "catch",
        ],
    ),
    (
        "c",
        &[
            "int", "char", "void", "struct", "typedef", "enum", "union", "static", "const",
            "return", "if", "else", "for", "while", "switch", "case", "break", "continue",
            "sizeof", "unsigned", "signed", "float", "double",
        ],
    ),
    (
        "sql",
        &[
            "SELECT", "FROM", "WHERE", "JOIN", "LEFT", "RIGHT", "INNER", "GROUP", "ORDER", "BY",
            "INSERT", "INTO", "UPDATE", "DELETE", "CREATE", "TABLE", "INDEX", "LIMIT", "OFFSET",
            "HAVING", "DISTINCT", "AS", "ON", "AND", "OR", "NOT", "NULL", "VALUES", "SET",
        ],
    ),
];

const BUILTINS: &[(&str, &[&str])] = &[
    (
        "rust",
        &[
            "println",
            "format",
            "vec",
            "assert",
            "assert_eq",
            "todo",
            "unimplemented",
            "panic",
            "Some",
            "None",
            "Ok",
            "Err",
        ],
    ),
    (
        "jsts",
        &[
            "console",
            "JSON",
            "Object",
            "Array",
            "Promise",
            "Map",
            "Set",
            "Math",
            "String",
            "Number",
            "Boolean",
            "parseInt",
            "setTimeout",
            "document",
            "window",
            "require",
        ],
    ),
    (
        "python",
        &[
            "print",
            "len",
            "range",
            "str",
            "int",
            "float",
            "list",
            "dict",
            "set",
            "tuple",
            "enumerate",
            "zip",
            "open",
            "isinstance",
            "sorted",
            "sum",
            "min",
            "max",
            "abs",
        ],
    ),
    (
        "go",
        &[
            "fmt", "len", "cap", "make", "new", "append", "copy", "delete", "panic", "recover",
            "error", "string", "int",
        ],
    ),
    (
        "java",
        &[
            "System",
            "Math",
            "String",
            "Integer",
            "List",
            "Map",
            "ArrayList",
            "HashMap",
        ],
    ),
    (
        "c",
        &[
            "printf", "malloc", "free", "strlen", "memcpy", "memset", "std", "string", "vector",
        ],
    ),
];

fn list_for<'a>(table: &'a [(&'a str, &'a [&'a str])], family: &str) -> &'a [&'a str] {
    table
        .iter()
        .find(|(key, _)| *key == family)
        .map_or(&[], |(_, values)| values)
}

/// 语言关键字/内建 + 文档符号的语义补全候选（按符号 → 关键字 → 内建排序并去重）。
#[must_use]
pub fn semantic_completions(
    text: &str,
    caret: usize,
    language: Option<&str>,
    limit: usize,
) -> Vec<String> {
    let family = language_family(language);
    let Some(prefix) = ident_prefix_at(text, caret) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    let push = |name: &str, items: &mut Vec<String>, seen: &mut HashSet<String>| {
        if items.len() < limit
            && name.len() > prefix.len()
            && name.starts_with(prefix)
            && seen.insert(name.to_string())
        {
            items.push(name.to_string());
        }
    };
    let mut matching_symbols: Vec<DocumentSymbol> = document_symbols(text, language)
        .into_iter()
        .filter(|symbol| symbol.name.starts_with(prefix) && symbol.name != prefix)
        .collect();
    matching_symbols.sort_by(|left, right| {
        left.name
            .chars()
            .count()
            .cmp(&right.name.chars().count())
            .then_with(|| left.name.cmp(&right.name))
    });
    for symbol in &matching_symbols {
        push(&symbol.name, &mut items, &mut seen);
    }
    for keyword in list_for(KEYWORDS, family) {
        push(keyword, &mut items, &mut seen);
    }
    for builtin in list_for(BUILTINS, family) {
        push(builtin, &mut items, &mut seen);
    }
    items
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Quote {
    Single,
    Double,
    Backtick,
    TripleSingle,
    TripleDouble,
}

fn is_rust_lifetime(bytes: &[u8], quote_index: usize) -> bool {
    let Some(&next) = bytes.get(quote_index + 1) else {
        return false;
    };
    if !(next.is_ascii_alphabetic() || next == b'_') {
        return false;
    }
    bytes.get(quote_index + 2) != Some(&b'\'')
}

#[allow(clippy::too_many_lines)]
fn scan_delimiters(text: &str, family: &'static str) -> Vec<Diagnostic> {
    let bytes = text.as_bytes();
    let mut diagnostics = Vec::new();
    let mut stack: Vec<(u8, usize, usize)> = Vec::new();
    let mut quote: Option<Quote> = None;
    let mut line_comment = false;
    let mut block_comment = false;
    let mut line = 1_usize;
    let mut column = 1_usize;
    let mut index = 0_usize;

    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\n' {
            line += 1;
            column = 1;
            line_comment = false;
            if matches!(quote, Some(Quote::Single | Quote::Double)) {
                quote = None;
            }
            index += 1;
            continue;
        }
        if line_comment {
            index += 1;
            column += 1;
            continue;
        }
        if block_comment {
            if byte == b'*' && bytes.get(index + 1) == Some(&b'/') {
                block_comment = false;
                index += 2;
                column += 2;
            } else {
                index += 1;
                column += 1;
            }
            continue;
        }
        if let Some(active) = quote {
            if byte == b'\\' && !matches!(active, Quote::Backtick) {
                index += 2;
                column += 2;
                continue;
            }
            let closed = match active {
                Quote::Single => byte == b'\'',
                Quote::Double => byte == b'"',
                Quote::Backtick => byte == b'`',
                Quote::TripleSingle => {
                    byte == b'\''
                        && bytes.get(index + 1) == Some(&b'\'')
                        && bytes.get(index + 2) == Some(&b'\'')
                }
                Quote::TripleDouble => {
                    byte == b'"'
                        && bytes.get(index + 1) == Some(&b'"')
                        && bytes.get(index + 2) == Some(&b'"')
                }
            };
            if closed {
                let width = if matches!(active, Quote::TripleSingle | Quote::TripleDouble) {
                    3
                } else {
                    1
                };
                index += width;
                column += width;
                quote = None;
            } else {
                index += 1;
                column += 1;
            }
            continue;
        }

        // 注释与字符串入口
        if byte == b'/' && bytes.get(index + 1) == Some(&b'/') {
            line_comment = true;
            index += 2;
            column += 2;
            continue;
        }
        if family == "python" && byte == b'#' {
            line_comment = true;
            index += 1;
            column += 1;
            continue;
        }
        if byte == b'/' && bytes.get(index + 1) == Some(&b'*') {
            block_comment = true;
            index += 2;
            column += 2;
            continue;
        }
        if byte == b'"' || byte == b'\'' {
            if family == "python"
                && bytes.get(index + 1) == Some(&byte)
                && bytes.get(index + 2) == Some(&byte)
            {
                quote = Some(if byte == b'"' {
                    Quote::TripleDouble
                } else {
                    Quote::TripleSingle
                });
                index += 3;
                column += 3;
                continue;
            }
            if family == "rust" && byte == b'\'' && is_rust_lifetime(bytes, index) {
                index += 1;
                column += 1;
                continue;
            }
            quote = Some(if byte == b'"' {
                Quote::Double
            } else {
                Quote::Single
            });
            index += 1;
            column += 1;
            continue;
        }
        if byte == b'`' && matches!(family, "jsts" | "go") {
            quote = Some(Quote::Backtick);
            index += 1;
            column += 1;
            continue;
        }

        match byte {
            b'(' | b'[' | b'{' => stack.push((byte, line, column)),
            b')' | b']' | b'}' => {
                let expected = match byte {
                    b')' => b'(',
                    b']' => b'[',
                    _ => b'{',
                };
                if let Some((open, _, _)) = stack.last()
                    && *open == expected
                {
                    stack.pop();
                } else {
                    diagnostics.push(Diagnostic {
                        line,
                        column,
                        message: format!("unexpected '{}'", byte as char),
                        severity: DiagnosticSeverity::Error,
                    });
                    if diagnostics.len() >= 20 {
                        return diagnostics;
                    }
                }
            }
            _ => {}
        }
        index += 1;
        column += 1;
    }

    for (open, open_line, open_col) in stack.into_iter().rev().take(20) {
        diagnostics.push(Diagnostic {
            line: open_line,
            column: open_col,
            message: format!("unclosed '{}'", open as char),
            severity: DiagnosticSeverity::Error,
        });
    }
    diagnostics
}

fn diagnose_markdown(text: &str) -> Vec<Diagnostic> {
    let mut open: Option<(usize, char, usize)> = None;
    for (index, raw) in text.lines().enumerate() {
        let trimmed = raw.trim_start();
        let column = raw.chars().count() - trimmed.chars().count();
        let Some(first) = trimmed.chars().next() else {
            continue;
        };
        if !matches!(first, '`' | '~') || !trimmed.starts_with(&first.to_string().repeat(3)) {
            continue;
        }
        match open {
            Some((_, marker, _)) if marker == first => open = None,
            None => open = Some((index, first, column)),
            _ => {}
        }
    }
    open.map(|(line, _, column)| {
        vec![Diagnostic {
            line,
            column,
            message: "unclosed fenced code block".to_string(),
            severity: DiagnosticSeverity::Warning,
        }]
    })
    .unwrap_or_default()
}

/// 文本语言族关键字表查找。
fn is_keyword(family: &str, name: &str) -> bool {
    list_for(KEYWORDS, family).contains(&name)
}

const CONTROL_WORDS: &[&str] = &[
    "if", "else", "elif", "for", "while", "match", "switch", "catch", "with", "return", "new",
    "delete", "typeof", "sizeof", "case", "do", "try", "throw", "yield", "await", "in", "of",
];

fn valid_in_family(name: &str, family: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first == '_' || first.is_alphabetic())
        && chars.all(is_ident_char)
        && !is_keyword(family, name)
        && !CONTROL_WORDS.contains(&name)
        && !matches!(
            name,
            "true" | "false" | "null" | "undefined" | "nil" | "None" | "True" | "False"
        )
}

/// 是否是可用于重命名/调用的标识符（非关键字、非字面量、首字符合法）。
#[must_use]
pub fn valid_identifier(name: &str, language: Option<&str>) -> bool {
    valid_in_family(name, language_family(language))
}

/// 逐字节标记代码区域（`true`）；字符串与注释区域为 `false`。
#[allow(clippy::too_many_lines)] // 单遍引号/注释状态机，拆开反而难核对状态迁移
fn code_mask(text: &str, family: &str) -> Vec<bool> {
    let bytes = text.as_bytes();
    let mut mask = vec![false; bytes.len()];
    let mut index = 0;
    let mut quote: Option<Quote> = None;
    let mut line_comment = false;
    let mut block_comment = false;
    while index < bytes.len() {
        let byte = bytes[index];
        if line_comment {
            line_comment = byte != b'\n';
            index += 1;
            continue;
        }
        if block_comment {
            if byte == b'*' && bytes.get(index + 1) == Some(&b'/') {
                block_comment = false;
                index += 2;
            } else {
                index += 1;
            }
            continue;
        }
        if let Some(active) = quote {
            if byte == b'\\' && !matches!(active, Quote::Backtick) {
                index = (index + 2).min(bytes.len());
                continue;
            }
            let (closed, width) = match active {
                Quote::Single => (byte == b'\'', 1),
                Quote::Double => (byte == b'"', 1),
                Quote::Backtick => (byte == b'`', 1),
                Quote::TripleSingle => (
                    byte == b'\''
                        && bytes.get(index + 1) == Some(&b'\'')
                        && bytes.get(index + 2) == Some(&b'\''),
                    3,
                ),
                Quote::TripleDouble => (
                    byte == b'"'
                        && bytes.get(index + 1) == Some(&b'"')
                        && bytes.get(index + 2) == Some(&b'"'),
                    3,
                ),
            };
            if closed {
                index += width;
                quote = None;
            } else {
                index += 1;
            }
            continue;
        }
        if byte == b'/' && bytes.get(index + 1) == Some(&b'/') {
            line_comment = true;
            index += 2;
            continue;
        }
        if byte == b'/' && bytes.get(index + 1) == Some(&b'*') {
            block_comment = true;
            index += 2;
            continue;
        }
        if family == "python" && byte == b'#' {
            line_comment = true;
            index += 1;
            continue;
        }
        if family == "sql" && byte == b'-' && bytes.get(index + 1) == Some(&b'-') {
            line_comment = true;
            index += 2;
            continue;
        }
        if byte == b'"' {
            let triple = family == "python"
                && bytes.get(index + 1) == Some(&b'"')
                && bytes.get(index + 2) == Some(&b'"');
            quote = Some(if triple {
                Quote::TripleDouble
            } else {
                Quote::Double
            });
            index += if triple { 3 } else { 1 };
            continue;
        }
        if byte == b'\'' {
            if family == "rust" && is_rust_lifetime(bytes, index) {
                mask[index] = true;
                index += 1;
                continue;
            }
            let triple = family == "python"
                && bytes.get(index + 1) == Some(&b'\'')
                && bytes.get(index + 2) == Some(&b'\'');
            quote = Some(if triple {
                Quote::TripleSingle
            } else {
                Quote::Single
            });
            index += if triple { 3 } else { 1 };
            continue;
        }
        if byte == b'`' {
            quote = Some(Quote::Backtick);
            index += 1;
            continue;
        }
        mask[index] = true;
        index += 1;
    }
    mask
}

/// 扫描代码区域内与 `name` 完全一致的标识符字节区间。
fn identifier_occurrences(text: &str, name: &str, mask: &[bool]) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut offset = 0;
    while offset < text.len() {
        let Some(ch) = text[offset..].chars().next() else {
            break;
        };
        let in_code = mask.get(offset).copied().unwrap_or(false);
        if !is_ident_char(ch) || !in_code {
            offset += ch.len_utf8();
            continue;
        }
        let start = offset;
        offset += ch.len_utf8();
        while offset < text.len() {
            let Some(next) = text[offset..].chars().next() else {
                break;
            };
            if !is_ident_char(next) || !mask.get(offset).copied().unwrap_or(false) {
                break;
            }
            offset += next.len_utf8();
        }
        if &text[start..offset] == name {
            ranges.push(start..offset);
        }
    }
    ranges
}

/// 重命名计划：原标识符、光标处标识符范围与全文所有代码区出现区间（按字节递增）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenamePlan {
    pub name: String,
    pub start: usize,
    pub end: usize,
    pub occurrences: Vec<Range<usize>>,
}

/// 光标处符号的重命名计划；字符串/注释内、关键字或非法位置返回 `None`。
#[must_use]
pub fn rename_plan(text: &str, byte: usize, language: Option<&str>) -> Option<RenamePlan> {
    let family = language_family(language);
    let (start, end, name) = identifier_at(text, byte)?;
    if !valid_in_family(name, family) {
        return None;
    }
    let mask = code_mask(text, family);
    if !mask.get(start).copied().unwrap_or(false) {
        return None;
    }
    let occurrences = identifier_occurrences(text, name, &mask);
    if occurrences.is_empty() {
        return None;
    }
    Some(RenamePlan {
        name: name.to_string(),
        start,
        end,
        occurrences,
    })
}

/// 参数提示结果：被调符号名、括号前签名前缀、参数标签列表与活动参数序号（0 基）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignatureHelp {
    pub name: String,
    pub prefix: String,
    pub parameters: Vec<String>,
    pub active_parameter: usize,
}

/// 内建函数签名表（`(语言族, 名称, 参数)`）；文档内声明优先。
const BUILTIN_SIGNATURES: &[(&str, &str, &[&str])] = &[
    ("rust", "println!", &["format", "..."]),
    ("rust", "format!", &["format", "..."]),
    ("rust", "vec!", &["elements..."]),
    ("rust", "assert!", &["condition", "message"]),
    ("rust", "assert_eq!", &["left", "right"]),
    ("rust", "Some", &["value"]),
    ("rust", "Ok", &["value"]),
    ("rust", "Err", &["error"]),
    ("jsts", "parseInt", &["string", "radix"]),
    ("jsts", "parseFloat", &["string"]),
    ("jsts", "setTimeout", &["callback", "delay"]),
    ("jsts", "addEventListener", &["type", "listener"]),
    ("python", "print", &["values...", "sep", "end"]),
    ("python", "range", &["start", "stop", "step"]),
    ("python", "len", &["obj"]),
    ("go", "len", &["v"]),
    ("go", "append", &["slice", "elems..."]),
    ("go", "make", &["type", "len", "cap"]),
    ("java", "println", &["message"]),
    ("java", "printf", &["format", "args..."]),
    ("c", "printf", &["format", "..."]),
    ("c", "malloc", &["size"]),
    ("c", "memcpy", &["dest", "src", "n"]),
];

/// 归一化参数文本：折叠换行与连续空白。
fn normalize_param(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 按顶层逗号切分参数列表（尊重嵌套括号/尖括号与字符串）。
fn split_params(inner: &str) -> Vec<String> {
    let mut params = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (index, ch) in inner.char_indices() {
        if let Some(active) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == active {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' | '`' => quote = Some(ch),
            '(' | '[' | '{' | '<' => depth += 1,
            ')' | ']' | '}' => depth = (depth - 1).max(0),
            '>' => {
                let arrow = inner[..index].ends_with('-') || inner[..index].ends_with('=');
                if !arrow {
                    depth = (depth - 1).max(0);
                }
            }
            ',' if depth == 0 => {
                let param = normalize_param(&inner[start..index]);
                if !param.is_empty() {
                    params.push(param);
                }
                start = index + 1;
            }
            _ => {}
        }
    }
    let last = normalize_param(&inner[start..]);
    if !last.is_empty() {
        params.push(last);
    }
    params
}

/// 返回 `open` 处 `(` 的匹配 `)` 字节位置与括号内文本。
fn matching_parens(text: &str, open: usize) -> Option<(usize, &str)> {
    let mut depth = 0i32;
    for (offset, ch) in text[open..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    let close = open + offset;
                    return Some((close, &text[open + 1..close]));
                }
            }
            _ => {}
        }
    }
    None
}

/// 跳过 `name` 后的泛型参数 `<...>`，返回其后位置。
fn skip_generics(text: &str, mut cursor: usize) -> usize {
    loop {
        let rest = text[cursor..].trim_start();
        if !rest.starts_with('<') {
            return text.len() - rest.len();
        }
        let mut depth = 0i32;
        let mut close = None;
        for (offset, ch) in rest.char_indices() {
            match ch {
                '<' => depth += 1,
                '>' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(offset);
                        break;
                    }
                }
                '\n' => break,
                _ => {}
            }
        }
        let Some(close) = close else {
            return cursor;
        };
        cursor = text.len() - rest.len() + close + 1;
    }
}

/// 在文档中寻找 `name` 的函数声明，返回签名前缀与参数标签。
fn declared_signature(
    text: &str,
    name: &str,
    family: &str,
    mask: &[bool],
) -> Option<(String, Vec<String>)> {
    let keyword = match family {
        "rust" => "fn",
        "python" => "def",
        "go" => "func",
        _ => "",
    };
    let mut search_from = 0;
    while let Some(relative) = text[search_from..].find(name) {
        let start = search_from + relative;
        search_from = start + name.len();
        if text[..start].chars().next_back().is_some_and(is_ident_char)
            || text[start + name.len()..]
                .chars()
                .next()
                .is_some_and(is_ident_char)
        {
            continue;
        }
        if !mask.get(start).copied().unwrap_or(false) {
            continue;
        }
        let cursor = skip_generics(text, start + name.len());
        let rest = text[cursor..].trim_start();
        let open = text.len() - rest.len();
        if !rest.starts_with('(') {
            continue;
        }
        let Some((close, inner)) = matching_parens(text, open) else {
            continue;
        };
        let line_start = text[..start].rfind('\n').map_or(0, |index| index + 1);
        let before = text[line_start..start].trim_end();
        let tail = text[close + 1..].trim_start();
        let is_declaration = match family {
            "rust" => before.ends_with("fn"),
            "python" => before.ends_with("def"),
            "go" => {
                let line = text[line_start..start].trim_start();
                line.starts_with("func ")
                    && (before.ends_with("func") || before.ends_with(')') || before.ends_with(']'))
            }
            "jsts" | "java" => {
                before.ends_with("function")
                    || ((tail.starts_with('{') || tail.starts_with("=>"))
                        && !before.is_empty()
                        && !before
                            .chars()
                            .any(|ch| matches!(ch, '=' | '.' | '(' | ')' | ',' | '!' | ';')))
            }
            "c" => {
                tail.starts_with('{')
                    && !before.is_empty()
                    && !before
                        .chars()
                        .any(|ch| matches!(ch, '=' | '.' | '(' | ')' | ',' | '!' | ';'))
            }
            _ => false,
        };
        if !is_declaration {
            continue;
        }
        let prefix = if family == "jsts" && before.ends_with("function") {
            format!("function {name}")
        } else if keyword.is_empty() || (family == "go" && before.ends_with(')')) {
            name.to_string()
        } else {
            format!("{keyword} {name}")
        };
        return Some((prefix, split_params(inner)));
    }
    None
}

/// 从调用开括号向前解析被调标识符（跳过空白与 Rust 宏 `!`）。
fn callee_before<'a>(text: &'a str, open: usize, family: &str) -> Option<(&'a str, bool)> {
    let mut before = text[..open].trim_end();
    let macro_call = before.ends_with('!');
    if macro_call {
        before = before[..before.len() - 1].trim_end();
    }
    let mut start = before.len();
    for (index, ch) in before.char_indices().rev() {
        if !is_ident_char(ch) {
            break;
        }
        start = index;
    }
    if start == before.len() {
        return None;
    }
    let name = &before[start..];
    if !macro_call && !valid_in_family(name, family) {
        return None;
    }
    Some((name, macro_call))
}

/// 光标所在调用表达式的参数提示；不在调用参数上下文或找不到签名时返回 `None`。
#[must_use]
pub fn signature_help(text: &str, byte: usize, language: Option<&str>) -> Option<SignatureHelp> {
    let family = language_family(language);
    let end = byte.min(text.len());
    let mask = code_mask(text, family);
    let mut depth = 0i32;
    let mut open = None;
    for (offset, ch) in text[..end].char_indices().rev() {
        if !mask.get(offset).copied().unwrap_or(false) {
            continue;
        }
        match ch {
            ')' | ']' | '}' => depth += 1,
            '(' => {
                if depth == 0 {
                    open = Some(offset);
                    break;
                }
                depth -= 1;
            }
            '[' | '{' => {
                if depth == 0 {
                    return None;
                }
                depth -= 1;
            }
            ';' if depth == 0 => return None,
            _ => {}
        }
    }
    let open = open?;
    let (name, macro_call) = callee_before(text, open, family)?;
    let mut active = 0usize;
    let mut nested = 0i32;
    for (offset, ch) in text[open + 1..end].char_indices() {
        if !mask.get(open + 1 + offset).copied().unwrap_or(false) {
            continue;
        }
        match ch {
            '(' | '[' | '{' => nested += 1,
            ')' | ']' | '}' => nested = (nested - 1).max(0),
            ',' if nested == 0 => active += 1,
            _ => {}
        }
    }
    let builtin_key = if macro_call {
        format!("{name}!")
    } else {
        name.to_string()
    };
    let (prefix, parameters) = declared_signature(text, name, family, &mask).or_else(|| {
        BUILTIN_SIGNATURES
            .iter()
            .find(|(fam, item, _)| *fam == family && *item == builtin_key)
            .map(|(_, _, params)| {
                (
                    builtin_key.clone(),
                    params.iter().map(|param| (*param).to_string()).collect(),
                )
            })
    })?;
    let active_parameter = if parameters.is_empty() {
        0
    } else {
        active.min(parameters.len() - 1)
    };
    Some(SignatureHelp {
        name: name.to_string(),
        prefix,
        parameters,
        active_parameter,
    })
}

/// 当前文档诊断：JSON 语法错误、代码括号/引号配平（忽略注释与字符串）、Markdown 未闭合围栏。
#[must_use]
pub fn diagnostics(text: &str, language: Option<&str>) -> Vec<Diagnostic> {
    let family = language_family(language);
    match family {
        "json" => match serde_json::from_str::<serde_json::Value>(text) {
            Ok(_) => Vec::new(),
            Err(error) => vec![Diagnostic {
                line: error.line().saturating_sub(1),
                column: error.column().saturating_sub(1),
                message: format!("JSON: {error}"),
                severity: DiagnosticSeverity::Error,
            }],
        },
        "markdown" => diagnose_markdown(text),
        "rust" | "jsts" | "python" | "go" | "java" | "c" | "sql" | "css" => {
            scan_delimiters(text, family)
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn document_symbols_cover_rust_js_python_markdown_json() {
        let rust = "pub async fn run() {}\nstruct Item {}\nconst MAX: usize = 3;\nimpl Item { fn go(&self) {} }\n";
        let symbols = document_symbols(rust, Some("rust"));
        let names: Vec<(&str, SymbolKind)> = symbols
            .iter()
            .map(|symbol| (symbol.name.as_str(), symbol.kind))
            .collect();
        assert_eq!(
            names,
            vec![
                ("run", SymbolKind::Function),
                ("Item", SymbolKind::Type),
                ("MAX", SymbolKind::Constant),
            ]
        );
        let methods = document_symbols("impl Item {\n    fn go(&self) {}\n}\n", Some("rust"));
        assert_eq!(methods[0].name, "go");
        assert_eq!((symbols[0].line, symbols[0].column), (1, 14));

        let js = "export async function load() {}\nclass Store {}\nconst answer = 42;\n";
        let js_symbols = document_symbols(js, Some("typescript"));
        let names: Vec<&str> = js_symbols
            .iter()
            .map(|symbol| symbol.name.as_str())
            .collect();
        assert_eq!(names, vec!["load", "Store", "answer"]);

        let py = "async def fetch():\n    pass\nclass Client:\n    pass\n";
        let py_symbols = document_symbols(py, Some("python"));
        let names: Vec<&str> = py_symbols
            .iter()
            .map(|symbol| symbol.name.as_str())
            .collect();
        assert_eq!(names, vec!["fetch", "Client"]);

        let md = "# Title\n\ntext\n## Section ##\n";
        let symbols = document_symbols(md, Some("markdown"));
        assert_eq!(symbols[0].name, "Title");
        assert_eq!(symbols[1].name, "Section");

        let json = "{\n  \"alpha\": 1,\n  \"nested\": {\"beta\": [1]}\n}";
        let json_symbols = document_symbols(json, Some("json"));
        let names: Vec<&str> = json_symbols
            .iter()
            .map(|symbol| symbol.name.as_str())
            .collect();
        assert_eq!(names, vec!["alpha", "nested", "beta"]);
    }

    #[test]
    fn definition_resolves_identifier_and_prefers_nearest_declaration() {
        let rust = "fn first() {}\nfn caller() { first(); helper(); }\nfn helper() {}\n";
        let offset = rust.find("helper();").expect("call site");
        let def = definition_for(rust, offset + 2, Some("rust")).expect("definition");
        assert_eq!((def.name.as_str(), def.line), ("helper", 3));
        let offset = rust.rfind("first();").expect("first call") + 1;
        let def = definition_for(rust, offset, Some("rust")).expect("definition");
        assert_eq!(def.line, 1);
        assert!(definition_for(rust, offset, Some("plaintext")).is_none());
    }

    #[test]
    fn semantic_completion_ranks_symbols_before_keywords_before_words() {
        let rust = "fn format_json() {}\nlet formatter = 1;\nfn main() { fo";
        let caret = rust.len();
        let items = semantic_completions(rust, caret, Some("rust"), 20);
        assert_eq!(items[0], "format_json");
        assert!(items.contains(&"for".to_string()));
        assert!(!items.contains(&"formatter".to_string()));
    }

    #[test]
    fn diagnostics_report_json_error_and_unclosed_delimiters() {
        let json = "{\n  \"a\": [1, 2\n}";
        let found = diagnostics(json, Some("json"));
        assert_eq!(found.len(), 1);
        assert!(found[0].line >= 2);
        assert!(found[0].message.contains("JSON"));

        let broken = "fn main() {\n    let s = \"(\";\n    if (1 > 2 {\n}\n";
        let found = diagnostics(broken, Some("rust"));
        assert!(
            found
                .iter()
                .any(|diag| diag.message.contains("unclosed '('"))
        );
        assert!(found.iter().all(|diag| diag.line <= 4));

        let clean = "fn main() { let x = (1 + 2); let s = \"{\"; }\n// (";
        assert_eq!(diagnostics(clean, Some("rust")), Vec::new());

        let md = "# t\n```rust\nfn x() {}\n";
        let found = diagnostics(md, Some("markdown"));
        assert_eq!(found.len(), 1);
        assert!(found[0].message.contains("fenced"));
    }

    #[test]
    fn rename_plan_collects_code_occurrences_and_skips_strings_comments() {
        let rust = "fn total(a: i32) -> i32 {\n    let note = \"total\";\n    // total\n    total(a) + total(a)\n}\nfn total2() {}\n";
        let offset = rust.find("total(a)").expect("call") + 1;
        let plan = rename_plan(rust, offset, Some("rust")).expect("plan");
        assert_eq!(plan.name, "total");
        assert_eq!(
            plan.occurrences,
            vec![
                rust.find("fn total").expect("decl") + 3..rust.find("fn total").expect("decl") + 8,
                rust.find("total(a)").expect("call 1")..rust.find("total(a)").expect("call 1") + 5,
                rust.rfind("total(a)").expect("call 2")
                    ..rust.rfind("total(a)").expect("call 2") + 5,
            ]
        );

        let string_offset = rust.find("\"total\"").expect("string") + 1;
        assert!(rename_plan(rust, string_offset, Some("rust")).is_none());
        let let_offset = rust.find("let note").expect("let") + 1;
        assert!(rename_plan(rust, let_offset, Some("rust")).is_none());

        let js = "function greet(name) {\n  // greet name\n  return greet(name);\n}\n";
        let plan = rename_plan(js, js.find("name)").expect("param") + 1, Some("typescript"))
            .expect("js plan");
        assert_eq!(plan.name, "name");
        assert_eq!(plan.occurrences.len(), 2);
        assert!(
            rename_plan(
                js,
                js.find("// greet").expect("comment") + 5,
                Some("typescript")
            )
            .is_none()
        );
    }

    #[test]
    fn valid_identifier_rejects_keywords_and_invalid_shapes() {
        assert!(valid_identifier("hello_world", Some("rust")));
        assert!(valid_identifier("_tmp2", Some("python")));
        assert!(!valid_identifier("fn", Some("rust")));
        assert!(!valid_identifier("if", Some("typescript")));
        assert!(!valid_identifier("2bad", Some("rust")));
        assert!(!valid_identifier("foo-bar", Some("rust")));
        assert!(!valid_identifier("", Some("rust")));
        assert!(!valid_identifier("true", Some("typescript")));
    }

    #[test]
    fn signature_help_resolves_declared_functions_and_tracks_active_parameter() {
        let rust = "fn greet(name: &str, times: usize, prefix: Option<&str>) -> String {\n    todo!()\n}\nfn main() {\n    greet(\"a\", 2, );\n}\n";
        let caret = rust.find("2, )").expect("arg") + 3;
        let help = signature_help(rust, caret, Some("rust")).expect("signature");
        assert_eq!(help.name, "greet");
        assert_eq!(help.prefix, "fn greet");
        assert_eq!(
            help.parameters,
            vec!["name: &str", "times: usize", "prefix: Option<&str>"]
        );
        assert_eq!(help.active_parameter, 2);

        let first = rust.find("greet(\"a\"").expect("call") + 7;
        assert_eq!(
            signature_help(rust, first, Some("rust"))
                .expect("first param")
                .active_parameter,
            0
        );

        let nested = "fn add(a: i32, b: i32) -> i32 { a + b }\nfn main() { add(add(1, 2), 3); }";
        let inner = nested.find("2), 3").expect("inner") + 1;
        let help = signature_help(nested, inner, Some("rust")).expect("inner signature");
        assert_eq!((help.name.as_str(), help.active_parameter), ("add", 1));
        let outer = nested.find(", 3)").expect("outer") + 2;
        let help = signature_help(nested, outer, Some("rust")).expect("outer signature");
        assert_eq!((help.name.as_str(), help.active_parameter), ("add", 1));
    }

    #[test]
    fn signature_help_handles_builtins_and_other_language_families() {
        let rust = "fn main() {\n    println!(\"{}\", x);\n}";
        let caret = rust.find("x)").expect("arg");
        let help = signature_help(rust, caret, Some("rust")).expect("println signature");
        assert_eq!(help.name, "println");
        assert_eq!(help.prefix, "println!");
        assert_eq!(help.parameters, vec!["format", "..."]);
        assert_eq!(help.active_parameter, 1);

        let py = "def fetch(url, timeout=3):\n    pass\nfetch('x', ";
        let help = signature_help(py, py.len(), Some("python")).expect("python signature");
        assert_eq!(help.prefix, "def fetch");
        assert_eq!(help.parameters, vec!["url", "timeout=3"]);
        assert_eq!(help.active_parameter, 1);

        let go = "func sum(nums []int, scale int) int { return 0 }\nfunc main() { sum(nums, ";
        let help = signature_help(go, go.len(), Some("golang")).expect("go signature");
        assert_eq!(help.prefix, "func sum");
        assert_eq!(help.parameters, vec!["nums []int", "scale int"]);
        assert_eq!(help.active_parameter, 1);

        let c = "int add(int a, int b) {\n    return a + b;\n}\nint main() { return add(1, ";
        let help = signature_help(c, c.len(), Some("c")).expect("c signature");
        assert_eq!(help.prefix, "add");
        assert_eq!(help.parameters, vec!["int a", "int b"]);
        assert_eq!(help.active_parameter, 1);
    }

    #[test]
    fn signature_help_returns_none_outside_call_context_or_unknown_callee() {
        let rust = "fn main() {\n    let x = 1;\n    if (x > 0) {}\n    unknown(x);\n}\n";
        let let_caret = rust.find("1;").expect("literal") - 1;
        assert!(signature_help(rust, let_caret, Some("rust")).is_none());
        let if_caret = rust.find("x > 0").expect("condition") + 1;
        assert!(signature_help(rust, if_caret, Some("rust")).is_none());
        let unknown_caret = rust.find("x);").expect("unknown arg");
        assert!(signature_help(rust, unknown_caret, Some("rust")).is_none());
    }
}
