//! 文本编辑器工作区：纯数据模型与纯逻辑。
//!
//! 这里只放可以脱离 GPUI 单测的部分：语言表、编码/EOL/缩进转换、查找匹配、
//! 位置历史、工作区持久化结构。视图状态与实体持有放在 `mod.rs`。

use std::ops::Range;

use serde::{Deserialize, Serialize};

/// 编辑器整读上限（与 Tauri `EDITOR_FILE_MAX_BYTES` 对齐）：超过该大小进入
/// 大文件只读窗口，不把内容整体读进内存。
pub const MAX_EDIT_BYTES: u64 = 20 * 1024 * 1024;

/// 工作区持久化时每个 Tab 保留的最大字符数（与 Tauri 200k 截断一致）。
pub const WORKSPACE_MAX_CHARS: usize = 200_000;

/// 每 Tab 缩进设置；`None` 覆盖表示跟随全局设置。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndentStyle {
    pub insert_spaces: bool,
    pub tab_size: usize,
}

impl Default for IndentStyle {
    fn default() -> Self {
        Self {
            insert_spaces: true,
            tab_size: 2,
        }
    }
}

/// 支持的编码标识与显示名（与 `lib/text-encodings.ts` 对齐）。
pub const ENCODINGS: &[(&str, &str)] = &[
    ("utf-8", "UTF-8"),
    ("utf-8-bom", "UTF-8 BOM"),
    ("gb18030", "GB18030"),
    ("big5", "Big5"),
    ("shift_jis", "Shift-JIS"),
    ("euc-kr", "EUC-KR"),
    ("windows-1252", "Windows-1252"),
    ("utf-16le", "UTF-16 LE"),
    ("utf-16be", "UTF-16 BE"),
];

/// 编码标识的显示名；未知标识回退 UTF-8。
#[must_use]
pub fn encoding_label(id: &str) -> &'static str {
    ENCODINGS
        .iter()
        .find(|(known, _)| *known == id)
        .map_or("UTF-8", |(_, label)| *label)
}

/// 行尾序列。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eol {
    Lf,
    Crlf,
}

impl Eol {
    /// 状态栏短标签。
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Lf => "LF",
            Self::Crlf => "CRLF",
        }
    }

    /// 内容中的首个换行是否 CRLF（与 Tauri 的 `includes('\r\n')` 口径一致）。
    #[must_use]
    pub fn of(content: &str) -> Self {
        if content.contains("\r\n") {
            Self::Crlf
        } else {
            Self::Lf
        }
    }

    /// 从编辑器内核行尾转换（避免为读 EOL 复制整篇文本）。
    #[must_use]
    pub const fn from_editor(eol: qraft_editor::Eol) -> Self {
        match eol {
            qraft_editor::Eol::Lf => Self::Lf,
            qraft_editor::Eol::Crlf => Self::Crlf,
        }
    }
}

/// 切换行尾序列；只做文本转换，不落盘。
#[must_use]
pub fn convert_eol(content: &str, target: Eol) -> String {
    match target {
        Eol::Lf => content.replace("\r\n", "\n"),
        Eol::Crlf => {
            let mut out = String::with_capacity(content.len() + content.len() / 16);
            let mut chars = content.chars().peekable();
            while let Some(ch) = chars.next() {
                if ch == '\r' && chars.peek() == Some(&'\n') {
                    continue;
                }
                if ch == '\n' {
                    out.push('\r');
                }
                out.push(ch);
            }
            out
        }
    }
}

/// 语言定义（名称、显示标签、扩展名/特殊文件名）。
pub struct LanguageSpec {
    pub id: &'static str,
    pub label: &'static str,
    /// 不带点的扩展名。
    pub extensions: &'static [&'static str],
    /// 无扩展名时的特殊文件名（小写）。
    pub filenames: &'static [&'static str],
    /// gpui-component/syntect 高亮语言名（别名见 highlighter 注册表）。
    pub highlight: &'static str,
}

/// 语言选择器过滤：`query` 由调用方转小写并 trim。
#[must_use]
pub fn language_matches(spec: &LanguageSpec, query: &str) -> bool {
    query.is_empty()
        || spec.id.to_lowercase().contains(query)
        || spec.label.to_lowercase().contains(query)
}

pub const LANGUAGES: &[LanguageSpec] = &[
    LanguageSpec { id: "plaintext", label: "纯文本", extensions: &[], filenames: &[], highlight: "text" },
    LanguageSpec { id: "json", label: "JSON", extensions: &["json", "jsonc", "json5"], filenames: &[], highlight: "json" },
    LanguageSpec { id: "yaml", label: "YAML", extensions: &["yaml", "yml"], filenames: &[], highlight: "yaml" },
    LanguageSpec { id: "sql", label: "SQL", extensions: &["sql"], filenames: &[], highlight: "sql" },
    LanguageSpec { id: "html", label: "HTML", extensions: &["html", "htm"], filenames: &[], highlight: "html" },
    LanguageSpec { id: "css", label: "CSS", extensions: &["css", "scss", "less"], filenames: &[], highlight: "css" },
    LanguageSpec { id: "javascript", label: "JavaScript", extensions: &["js", "jsx", "mjs", "cjs"], filenames: &[], highlight: "js" },
    LanguageSpec { id: "typescript", label: "TypeScript", extensions: &["ts", "tsx", "mts", "cts"], filenames: &[], highlight: "ts" },
    LanguageSpec { id: "markdown", label: "Markdown", extensions: &["md", "markdown"], filenames: &[], highlight: "md" },
    LanguageSpec { id: "xml", label: "XML", extensions: &["xml", "svg", "xsd", "xsl"], filenames: &[], highlight: "xml" },
    LanguageSpec { id: "ini", label: "INI", extensions: &["ini", "conf", "cfg", "properties"], filenames: &[], highlight: "ini" },
    LanguageSpec { id: "shell", label: "Shell", extensions: &["sh", "bash", "zsh"], filenames: &["makefile", "cmakelists.txt", "justfile"], highlight: "sh" },
    LanguageSpec { id: "diff", label: "Diff", extensions: &["diff", "patch"], filenames: &[], highlight: "diff" },
    LanguageSpec { id: "rust", label: "Rust", extensions: &["rs"], filenames: &[], highlight: "rust" },
    LanguageSpec { id: "go", label: "Go", extensions: &["go"], filenames: &[], highlight: "go" },
    LanguageSpec { id: "python", label: "Python", extensions: &["py", "pyw"], filenames: &[], highlight: "py" },
    LanguageSpec { id: "java", label: "Java", extensions: &["java"], filenames: &[], highlight: "java" },
    LanguageSpec { id: "c", label: "C", extensions: &["c", "h"], filenames: &[], highlight: "c" },
    LanguageSpec { id: "cpp", label: "C++", extensions: &["cpp", "cc", "cxx", "hpp", "hh", "hxx"], filenames: &[], highlight: "cpp" },
    LanguageSpec { id: "csharp", label: "C#", extensions: &["cs", "csx", "cake"], filenames: &[], highlight: "csharp" },
    LanguageSpec { id: "php", label: "PHP", extensions: &["php", "php4", "php5", "phtml"], filenames: &[], highlight: "php" },
    LanguageSpec { id: "swift", label: "Swift", extensions: &["swift"], filenames: &[], highlight: "swift" },
    LanguageSpec { id: "kotlin", label: "Kotlin", extensions: &["kt", "kts"], filenames: &[], highlight: "kotlin" },
    LanguageSpec { id: "dart", label: "Dart", extensions: &["dart"], filenames: &[], highlight: "dart" },
    LanguageSpec { id: "ruby", label: "Ruby", extensions: &["rb", "rbx", "rjs", "gemspec"], filenames: &["gemfile", "rakefile"], highlight: "rb" },
    LanguageSpec { id: "lua", label: "Lua", extensions: &["lua"], filenames: &[], highlight: "lua" },
    LanguageSpec { id: "r", label: "R", extensions: &["r", "rmd", "rhistory", "rprofile"], filenames: &[], highlight: "r" },
    LanguageSpec { id: "perl", label: "Perl", extensions: &["pl", "pm"], filenames: &[], highlight: "perl" },
    LanguageSpec { id: "scala", label: "Scala", extensions: &["scala", "sc", "sbt"], filenames: &[], highlight: "scala" },
    LanguageSpec { id: "objective-c", label: "Objective-C", extensions: &["m"], filenames: &[], highlight: "objc" },
    LanguageSpec { id: "powershell", label: "PowerShell", extensions: &["ps1", "psm1", "psd1"], filenames: &[], highlight: "powershell" },
    LanguageSpec { id: "dockerfile", label: "Dockerfile", extensions: &["dockerfile"], filenames: &["dockerfile"], highlight: "dockerfile" },
    LanguageSpec { id: "graphql", label: "GraphQL", extensions: &["graphql", "gql"], filenames: &[], highlight: "graphql" },
    LanguageSpec { id: "hcl", label: "Terraform", extensions: &["tf", "tfvars", "hcl"], filenames: &[], highlight: "hcl" },
    LanguageSpec { id: "bat", label: "Batch", extensions: &["bat", "cmd"], filenames: &[], highlight: "bat" },
    LanguageSpec { id: "fsharp", label: "F#", extensions: &["fs", "fsi", "fsx", "ml", "mli"], filenames: &[], highlight: "fsharp" },
    LanguageSpec { id: "julia", label: "Julia", extensions: &["jl"], filenames: &[], highlight: "julia" },
    LanguageSpec { id: "proto", label: "Protocol Buffers", extensions: &["proto"], filenames: &[], highlight: "proto" },
    LanguageSpec { id: "pascal", label: "Pascal", extensions: &["pas", "p"], filenames: &[], highlight: "pascal" },
    LanguageSpec { id: "vb", label: "Visual Basic", extensions: &["vb"], filenames: &[], highlight: "vb" },
    LanguageSpec { id: "clojure", label: "Clojure", extensions: &["clj", "cljs", "cljc", "edn"], filenames: &[], highlight: "clojure" },
    LanguageSpec { id: "elixir", label: "Elixir", extensions: &["ex", "exs"], filenames: &[], highlight: "elixir" },
    LanguageSpec { id: "toml", label: "TOML", extensions: &["toml"], filenames: &[], highlight: "toml" },
];

/// 按 id 查语言定义。
#[must_use]
pub fn language_spec(id: &str) -> Option<&'static LanguageSpec> {
    LANGUAGES.iter().find(|spec| spec.id == id)
}

/// 语言显示名；未知 id 原样返回。
#[must_use]
pub fn language_label(id: &str) -> &str {
    language_spec(id).map_or(id, |spec| spec.label)
}

/// 高亮语言名；未知回退纯文本。
#[must_use]
pub fn highlight_language(id: &str) -> &'static str {
    language_spec(id).map_or("text", |spec| spec.highlight)
}

/// 按路径推断语言；未知回退纯文本。
#[must_use]
pub fn infer_language_from_path(path: &std::path::Path) -> &'static str {
    let filename = path
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if let Some(spec) = LANGUAGES
        .iter()
        .find(|spec| spec.filenames.iter().any(|name| *name == filename))
    {
        return spec.id;
    }
    let extension = path
        .extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    LANGUAGES
        .iter()
        .find(|spec| spec.extensions.iter().any(|ext| *ext == extension))
        .map_or("plaintext", |spec| spec.id)
}

/// 按内容特征嗅探语言（自动检测时无路径 Tab 的兜底）。
#[must_use]
pub fn detect_language_from_content(content: &str) -> Option<&'static str> {
    let head: &str = content.get(..content.len().min(2000)).unwrap_or(content);
    let head = head.trim_start();
    if head.is_empty() {
        return None;
    }
    let first_line = head.lines().next().unwrap_or_default();
    if let Some(rest) = first_line.strip_prefix("#!") {
        let lower = rest.to_ascii_lowercase();
        if lower.contains("pwsh") || lower.contains("powershell") {
            return Some("powershell");
        }
        if lower.contains("python") {
            return Some("python");
        }
        if lower.contains("perl") {
            return Some("perl");
        }
        if lower.contains("node") {
            return Some("javascript");
        }
        return Some("shell");
    }
    if (head.starts_with('{') || head.starts_with('['))
        && serde_json::from_str::<serde_json::Value>(head).is_ok()
    {
        return Some("json");
    }
    if head.starts_with("<?xml") || head.starts_with("<svg") {
        return Some("xml");
    }
    if head.starts_with("<!DOCTYPE html") || head.starts_with("<html") || head.starts_with("<div") {
        return Some("html");
    }
    if head.starts_with("diff ") || head.starts_with("--- ") {
        return Some("diff");
    }
    if first_line.starts_with("FROM ") || first_line.starts_with("RUN ") {
        return Some("dockerfile");
    }
    if head.starts_with("fn ") || head.contains("\nfn main(") {
        return Some("rust");
    }
    if head.starts_with("use ") && head.contains("::") {
        return Some("rust");
    }
    if head.starts_with("import ") && head.contains(" from ") {
        return Some("typescript");
    }
    if head.starts_with("def ") || head.starts_with("class ") && head.contains(":\n") {
        return Some("python");
    }
    if head.starts_with("SELECT ") || head.starts_with("select ") || head.contains(" FROM ") {
        return Some("sql");
    }
    None
}

/// 查找选项：大小写 / 全词 / 正则（仅测试模型查找助手时使用）。
#[cfg(test)]
#[derive(Debug, Clone, Copy)]
pub struct FindOptions {
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub regex: bool,
}

/// 返回所有匹配的字节区间；正则在编译失败时返回 `Err(错误文案)`。
#[cfg(test)]
pub fn find_ranges(
    content: &str,
    needle: &str,
    options: FindOptions,
) -> Result<Vec<Range<usize>>, String> {
    qraft_editor::find_byte_ranges(
        content,
        needle,
        qraft_editor::FindOptions {
            case_sensitive: options.case_sensitive,
            whole_word: options.whole_word,
            regex: options.regex,
        },
    )
}

/// 把指定区间替换为替换串（纯字面量）。
#[cfg(test)]
#[must_use]
pub fn replace_ranges(content: &str, ranges: &[Range<usize>], replacement: &str) -> String {
    let mut out = String::with_capacity(content.len());
    let mut cursor = 0usize;
    for range in ranges {
        if range.start < cursor || range.end > content.len() {
            continue;
        }
        out.push_str(&content[cursor..range.start]);
        out.push_str(replacement);
        cursor = range.end;
    }
    out.push_str(&content[cursor..]);
    out
}

/// 从内容检测缩进方式（最多采样 1000 行）。
#[must_use]
pub fn detect_indent(content: &str) -> Option<IndentStyle> {
    qraft_editor_gpui::detect_indentation(content).map(|indent| IndentStyle {
        insert_spaces: indent.insert_spaces,
        tab_size: indent.tab_size,
    })
}

/// 把前导 Tab 转成空格（每层 `tab_size` 个）。
#[must_use]
pub fn convert_indent_to_spaces(content: &str, tab_size: usize) -> String {
    let mut out = String::with_capacity(content.len() + content.len() / 8);
    for (index, line) in content.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
        }
        let leading = line.len() - line.trim_start_matches([' ', '\t']).len();
        let (prefix, rest) = line.split_at(leading);
        let mut column = 0usize;
        for ch in prefix.chars() {
            if ch == '\t' {
                let next = (column / tab_size + 1) * tab_size;
                out.push_str(&" ".repeat(next - column));
                column = next;
            } else {
                out.push(' ');
                column += 1;
            }
        }
        out.push_str(rest);
    }
    out
}

/// 把前导空格按 `tab_size` 转成 Tab。
#[must_use]
pub fn convert_indent_to_tabs(content: &str, tab_size: usize) -> String {
    let mut out = String::with_capacity(content.len());
    for (index, line) in content.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
        }
        let leading = line.len() - line.trim_start_matches([' ', '\t']).len();
        let (prefix, rest) = line.split_at(leading);
        let mut column = 0usize;
        for ch in prefix.chars() {
            if ch == '\t' {
                column += tab_size;
            } else {
                column += 1;
            }
        }
        out.push_str(&"\t".repeat(column / tab_size));
        out.push_str(&" ".repeat(column % tab_size));
        out.push_str(rest);
    }
    out
}

/// 删除行尾空白（保留换行）。
#[must_use]
pub fn trim_trailing_whitespace(content: &str) -> String {
    let mut out = String::with_capacity(content.len());
    for (index, line) in content.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
        }
        out.push_str(line.trim_end());
    }
    out
}

/// 把字节偏移夹到合法 UTF-8 字符边界（向前回退）。
fn char_boundary(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

#[cfg(test)]
fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}
/// 光标所在单词的字节区间（Unicode 字母 / 数字 / 下划线）。
///
/// 光标落在单词尾部时选左侧单词；落在非单词字符上时选中该字符。
/// 与 Zed `SelectNext` 第一次按下时选当前词的语义一致。
#[cfg(test)]
#[must_use]
pub fn word_range_at(text: &str, offset: usize) -> Range<usize> {
    let offset = char_boundary(text, offset);
    let after = text[offset..].chars().next();
    let before = text[..offset].chars().next_back();

    if after.is_some_and(is_word_char) || before.is_some_and(is_word_char) {
        let mut start = offset;
        while let Some(ch) = text[..start].chars().next_back() {
            if !is_word_char(ch) {
                break;
            }
            start -= ch.len_utf8();
        }
        let mut end = offset;
        while let Some(ch) = text[end..].chars().next() {
            if !is_word_char(ch) {
                break;
            }
            end += ch.len_utf8();
        }
        return start..end;
    }

    match (after, before) {
        (Some(ch), _) => offset..offset + ch.len_utf8(),
        (None, Some(ch)) => offset - ch.len_utf8()..offset,
        (None, None) => offset..offset,
    }
}

/// 活动选区之后的下一个匹配；到达文本末尾后从开头绕回，最多绕一圈。
///
/// `active` 是当前活动选区，用来避免重复选中同一处；返回值与活动选区
/// 不重叠，交给 `add_selection` 追加为多光标。
#[cfg(test)]
#[must_use]
pub fn next_occurrence(
    text: &str,
    needle: &str,
    after: usize,
    active: Range<usize>,
) -> Option<Range<usize>> {
    if needle.is_empty() {
        return None;
    }
    let mut wrapped = None;
    for (start, _) in text.match_indices(needle) {
        let range = start..start + needle.len();
        if range == active {
            continue;
        }
        if start >= after {
            return Some(range);
        }
        if wrapped.is_none() && range.end <= active.start {
            wrapped = Some(range);
        }
    }
    wrapped
}

/// 全部匹配区间（非重叠），最多 `limit` 条。
#[cfg(test)]
#[must_use]
pub fn occurrence_ranges(text: &str, needle: &str, limit: usize) -> Vec<Range<usize>> {
    if needle.is_empty() || limit == 0 {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    for (start, _) in text.match_indices(needle) {
        ranges.push(start..start + needle.len());
        if ranges.len() >= limit {
            break;
        }
    }
    ranges
}

/// 包含 `start..end` 中所有字符的整行区间（行尾换行符一并包含）。
///
/// 选区结束在下一行行首时，不把下一行算进来；最后一行没有换行时区间到
/// 文本末尾。行操作（删除 / 复制 / 移动 / 注释）共用这一口径。
#[must_use]
pub fn line_block_range(text: &str, start: usize, end: usize) -> Range<usize> {
    let start = char_boundary(text, start);
    let end = char_boundary(text, end.max(start));
    let block_start = text[..start].rfind('\n').map_or(0, |index| index + 1);
    let last = if end > start { end - 1 } else { end };
    let block_end = text[last..]
        .find('\n')
        .map_or(text.len(), |index| last + index + 1);
    block_start..block_end
}

/// 把活动行块与上一行 / 下一行交换。
///
/// 返回 `(被替换区间, 替换文本, 交换后光标在替换文本内的偏移)`。最后一行
/// 没有换行时按“交换行内容”补一个换行，避免把两行粘成一行。
#[cfg(test)]
#[must_use]
pub fn move_line_block(
    text: &str,
    offset: usize,
    up: bool,
) -> Option<(Range<usize>, String, usize)> {
    let offset = char_boundary(text, offset);
    let block = line_block_range(text, offset, offset);
    if block.is_empty() {
        return None;
    }
    let block_text = &text[block.clone()];
    let relative = offset - block.start;

    if up {
        if block.start == 0 {
            return None;
        }
        let prev_start = text[..block.start - 1].rfind('\n').map_or(0, |index| index + 1);
        let prev_text = &text[prev_start..block.start];
        let swapped = if block_text.ends_with('\n') {
            format!("{block_text}{prev_text}")
        } else {
            let prev_body = prev_text.strip_suffix('\n').unwrap_or(prev_text);
            format!("{block_text}\n{prev_body}")
        };
        Some((prev_start..block.end, swapped, relative))
    } else {
        if block.end >= text.len() {
            return None;
        }
        let next_end = text[block.end..]
            .find('\n')
            .map_or(text.len(), |index| block.end + index + 1);
        let next_text = &text[block.end..next_end];
        let (swapped, cursor) = if next_text.ends_with('\n') {
            (format!("{next_text}{block_text}"), next_text.len() + relative)
        } else {
            let block_body = block_text.strip_suffix('\n')?;
            (
                format!("{next_text}\n{block_body}"),
                next_text.len() + 1 + relative,
            )
        };
        Some((block.start..next_end, swapped, cursor))
    }
}

/// 行注释 token（按编辑器语言 id）；没有行注释语法的语言返回 `None`。
#[must_use]
pub fn line_comment_token(language: &str) -> Option<&'static str> {
    Some(match language {
        "rust" | "javascript" | "typescript" | "c" | "cpp" | "csharp" | "java" | "go" | "swift"
        | "kotlin" | "dart" | "php" | "scala" | "objective-c" | "fsharp" | "proto" | "pascal"
        | "graphql" | "hcl" => "//",
        "python" | "ruby" | "shell" | "perl" | "r" | "toml" | "yaml" | "dockerfile"
        | "powershell" | "julia" | "elixir" => "#",
        "sql" | "lua" => "--",
        "ini" | "clojure" => ";",
        "vb" => "'",
        "bat" => "REM",
        _ => return None,
    })
}

/// 缩进折叠候选：返回 `(start_line, end_line)`，0-based、闭区间。
///
/// 语言无关：某行之后的连续非空行缩进更深时，折叠到最后一个更深行。
/// 空白行不结束候选（避免 JSON/YAML 中空行打断整块），遇到同级/更浅缩进即停。
#[cfg(test)]
#[must_use]
pub fn fold_ranges(text: &str) -> Vec<(usize, usize)> {
    const MAX_CANDIDATES: usize = 20_000;

    let document = qraft_editor::TextDocument::from_text(text);
    qraft_editor::compute_fold_ranges(document.lines(), 4, Some(MAX_CANDIDATES))
        .into_iter()
        .map(|range| (range.start, range.end))
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScanState {
    Normal,
    SingleQuote,
    DoubleQuote,
    Backtick,
    LineComment,
    BlockComment,
}

const fn is_opener(byte: u8) -> bool {
    matches!(byte, b'(' | b'[' | b'{')
}

const fn is_closer(byte: u8) -> bool {
    matches!(byte, b')' | b']' | b'}')
}

const fn closer_for(opener: u8) -> u8 {
    match opener {
        b'(' => b')',
        b'[' => b']',
        b'{' => b'}',
        other => other,
    }
}

/// 括号配对高亮的最大扫描字节数；超过则不扫描，避免大文件每次按键线性遍历。
pub const BRACKET_SCAN_MAX_BYTES: usize = 1_000_000;

/// 光标处括号的配对区间（两个 1-byte 区间字符的字节下标）。
///
/// 只处理光标前/后的 ASCII 括号；跳过字符串与 `//`、`#`、`/* */` 注释。
/// 超过 [`BRACKET_SCAN_MAX_BYTES`] 的文本直接返回 `None`。
#[must_use]
pub fn matching_bracket(text: &str, cursor: usize) -> Option<(usize, usize)> {
    if text.len() > BRACKET_SCAN_MAX_BYTES {
        return None;
    }
    let bytes = text.as_bytes();
    let candidates = [cursor.checked_sub(1), Some(cursor)];
    for position in candidates.into_iter().flatten() {
        let Some(&byte) = bytes.get(position) else {
            continue;
        };
        if is_opener(byte) {
            if let Some(close) = scan_forward(bytes, position, byte) {
                return Some((position, close));
            }
        } else if is_closer(byte)
            && let Some(open) = scan_backward(bytes, position, byte)
        {
            return Some((open, position));
        }
    }
    None
}

fn scan_forward(bytes: &[u8], start: usize, opener: u8) -> Option<usize> {
    let closer = closer_for(opener);
    let mut depth = 0usize;
    let mut state = ScanState::Normal;
    let mut index = start;
    while index < bytes.len() {
        let byte = bytes[index];
        match state {
            ScanState::Normal => {
                if byte == b'/' && bytes.get(index + 1) == Some(&b'/') {
                    state = ScanState::LineComment;
                    index += 2;
                    continue;
                }
                if byte == b'/' && bytes.get(index + 1) == Some(&b'*') {
                    state = ScanState::BlockComment;
                    index += 2;
                    continue;
                }
                match byte {
                    b'#' => state = ScanState::LineComment,
                    b'\'' => state = ScanState::SingleQuote,
                    b'"' => state = ScanState::DoubleQuote,
                    b'`' => state = ScanState::Backtick,
                    _ if byte == opener => depth += 1,
                    _ if byte == closer => {
                        depth = depth.checked_sub(1)?;
                        if depth == 0 {
                            return Some(index);
                        }
                    }
                    _ => {}
                }
            }
            ScanState::SingleQuote | ScanState::DoubleQuote | ScanState::Backtick => {
                let quote = match state {
                    ScanState::SingleQuote => b'\'',
                    ScanState::DoubleQuote => b'"',
                    _ => b'`',
                };
                if byte == b'\\' {
                    index += 1;
                } else if byte == quote {
                    state = ScanState::Normal;
                }
            }
            ScanState::LineComment => {
                if byte == b'\n' {
                    state = ScanState::Normal;
                }
            }
            ScanState::BlockComment => {
                if byte == b'*' && bytes.get(index + 1) == Some(&b'/') {
                    state = ScanState::Normal;
                    index += 1;
                }
            }
        }
        index += 1;
    }
    None
}

fn scan_backward(bytes: &[u8], target: usize, closer: u8) -> Option<usize> {
    let mut stack: Vec<(u8, usize)> = Vec::new();
    let mut state = ScanState::Normal;
    let mut index = 0;
    while index <= target {
        let byte = bytes[index];
        match state {
            ScanState::Normal => {
                if byte == b'/' && bytes.get(index + 1) == Some(&b'/') {
                    state = ScanState::LineComment;
                    index += 2;
                    continue;
                }
                if byte == b'/' && bytes.get(index + 1) == Some(&b'*') {
                    state = ScanState::BlockComment;
                    index += 2;
                    continue;
                }
                match byte {
                    b'#' => state = ScanState::LineComment,
                    b'\'' => state = ScanState::SingleQuote,
                    b'"' => state = ScanState::DoubleQuote,
                    b'`' => state = ScanState::Backtick,
                    _ if is_opener(byte) => stack.push((byte, index)),
                    _ if is_closer(byte) => match stack.pop() {
                        Some((opener, open)) if closer_for(opener) == byte => {
                            if index == target && byte == closer {
                                return Some(open);
                            }
                        }
                        _ => stack.clear(),
                    },
                    _ => {}
                }
            }
            ScanState::SingleQuote | ScanState::DoubleQuote | ScanState::Backtick => {
                let quote = match state {
                    ScanState::SingleQuote => b'\'',
                    ScanState::DoubleQuote => b'"',
                    _ => b'`',
                };
                if byte == b'\\' {
                    index += 1;
                } else if byte == quote {
                    state = ScanState::Normal;
                }
            }
            ScanState::LineComment => {
                if byte == b'\n' {
                    state = ScanState::Normal;
                }
            }
            ScanState::BlockComment => {
                if byte == b'*' && bytes.get(index + 1) == Some(&b'/') {
                    state = ScanState::Normal;
                    index += 1;
                }
            }
        }
        index += 1;
    }
    None
}

/// 切换整行注释：全部已注释时去掉 token，否则给每个非空行加 token。
///
/// 返回 `(原行块区间, 替换文本)`；替换后调用方按新文本长度重设选区。
#[must_use]
pub fn toggle_line_comments(
    text: &str,
    start: usize,
    end: usize,
    token: &str,
) -> Option<(Range<usize>, String)> {
    if token.is_empty() {
        return None;
    }
    let block = line_block_range(text, start, end);
    let block_text = &text[block.clone()];
    if block_text.trim().is_empty() {
        return None;
    }

    let mut all_commented = true;
    for line in block_text.split_inclusive('\n') {
        let body = line.strip_suffix('\n').unwrap_or(line);
        let rest = body.trim_start();
        if rest.trim().is_empty() {
            continue;
        }
        if !rest.starts_with(token) {
            all_commented = false;
            break;
        }
    }

    let mut out = String::with_capacity(block_text.len() + 8);
    for line in block_text.split_inclusive('\n') {
        let (body, newline) = match line.strip_suffix('\n') {
            Some(body) => (body, "\n"),
            None => (line, ""),
        };
        let leading = body.len() - body.trim_start().len();
        if body.trim().is_empty() {
            out.push_str(line);
        } else if all_commented {
            let rest = &body[leading..];
            if let Some(after_token) = rest.strip_prefix(token) {
                out.push_str(&body[..leading]);
                out.push_str(after_token.strip_prefix(' ').unwrap_or(after_token));
            } else {
                out.push_str(body);
            }
            out.push_str(newline);
        } else {
            out.push_str(&body[..leading]);
            out.push_str(token);
            out.push(' ');
            out.push_str(&body[leading..]);
            out.push_str(newline);
        }
    }
    Some((block, out))
}

/// 编辑器位置记录（Alt+←/→ 导航栈）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocationEntry {
    pub tab_id: u64,
    pub line: usize,
    pub column: usize,
    pub at_ms: u64,
}

const EDIT_GAP_MS: u64 = 2000;
const JUMP_MIN_LINES: usize = 10;
const HISTORY_MAX: usize = 100;

/// 位置历史：后退栈 + 前进栈。
#[derive(Default)]
pub struct LocationHistory {
    back: Vec<LocationEntry>,
    forward: Vec<LocationEntry>,
}

impl LocationHistory {
    /// 记录一次位置（合并规则与 Tauri `editLocationHistory` 一致）。
    pub fn record(&mut self, entry: LocationEntry) {
        if let Some(top) = self.back.last_mut()
            && top.tab_id == entry.tab_id
        {
            let within_gap = entry.at_ms.saturating_sub(top.at_ms) < EDIT_GAP_MS;
            let nearby = top.line.abs_diff(entry.line) < JUMP_MIN_LINES;
            if within_gap || nearby {
                *top = entry;
                return;
            }
        }
        self.back.push(entry);
        if self.back.len() > HISTORY_MAX {
            let excess = self.back.len() - HISTORY_MAX;
            self.back.drain(0..excess);
        }
        self.forward.clear();
    }

    /// 后退：当前栈顶进前进栈，返回新的栈顶（目标位置）。
    pub fn go_back(&mut self) -> Option<LocationEntry> {
        let current = self.back.pop()?;
        self.forward.push(current);
        self.back.last().cloned()
    }

    /// 前进：前进栈顶弹回后退栈，返回该位置。
    pub fn go_forward(&mut self) -> Option<LocationEntry> {
        let next = self.forward.pop()?;
        self.back.push(next.clone());
        Some(next)
    }
}

const fn default_true() -> bool {
    true
}

/// 重启后恢复的编辑器工作区（`data_dir/editor-workspace.json`）。
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFile {
    #[serde(default)]
    pub tabs: Vec<WorkspaceTab>,
    #[serde(default)]
    pub active: usize,
    /// 旧版单根字段：读取时迁移到 `folders`。
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub folders: Vec<String>,
    #[serde(default)]
    pub expanded_dirs: Vec<String>,
    #[serde(default = "default_true")]
    pub sidebar_visible: bool,
    #[serde(default)]
    pub sidebar_width: f32,
    /// `ViewStates` LRU memento（按资源保存最近 100 份视图状态）；旧文件缺省。
    #[serde(default)]
    pub view_states: Option<String>,
}

/// 持久化的折叠区间（0 基闭区间）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFold {
    pub start: u32,
    pub end: u32,
}

/// 重启后恢复的编辑器视图状态（游标、滚动位置与折叠区间）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceViewState {
    #[serde(default)]
    pub anchor_line: u32,
    #[serde(default)]
    pub anchor_column: u32,
    #[serde(default)]
    pub head_line: u32,
    #[serde(default)]
    pub head_column: u32,
    /// 纵向滚动偏移（向下为正）。
    #[serde(default)]
    pub scroll_top: f64,
    /// 折叠区间（旧工作区文件缺省为空）。
    #[serde(default)]
    pub folds: Vec<WorkspaceFold>,
}

/// 工作区里的单个 Tab（草稿最多 200k 字符）。
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)] // 持久化字段与 Tauri 工作区格式一一对应
pub struct WorkspaceTab {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub draft: String,
    #[serde(default)]
    pub dirty: bool,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub auto_title: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default = "default_true")]
    pub language_auto: bool,
    #[serde(default)]
    pub word_wrap: Option<bool>,
    #[serde(default)]
    pub indent: Option<IndentStyle>,
    #[serde(default)]
    pub encoding: Option<String>,
    #[serde(default)]
    pub large_file: bool,
    /// 游标与滚动位置（旧 workspace 文件缺省）。
    #[serde(default)]
    pub view_state: Option<WorkspaceViewState>,
}

/// 文件大小展示（与 Tauri `formatBytes` 同口径）。
#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    crate::logic::units::human_bytes(bytes)
}

/// 历史版本时间戳（本地时区 `YYYY-MM-DD HH:MM`）。
#[must_use]
pub fn timestamp_label(saved_at_ms: u64) -> String {
    let millis = i64::try_from(saved_at_ms).unwrap_or(0);
    chrono::DateTime::from_timestamp_millis(millis).map_or_else(
        || "—".to_string(),
        |time| {
            time.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        },
    )
}

/// Minimap 自动关闭阈值（与 Tauri `MINIMAP_DISABLE_CONTENT_CHARS` 一致）。
pub const MINIMAP_DISABLE_CHARS: usize = 200_000;

/// 分析缓存的最大文本字节数；超过后跳过缩略图/吸顶/括号着色重算，
/// 避免大文件每次按键线性扫描。
pub const EDITOR_ANALYSIS_MAX_BYTES: usize = 1_000_000;

/// Minimap 缩略行：`line` 为 0-based 行号，`indent` / `chars` 已量化。
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MinimapLine {
    /// 0-based 原始行号。
    pub line: usize,
    /// 前导缩进（制表符按 4 空格计）。
    pub indent: u8,
    /// 去除首尾空白后的字符数（封顶 120）。
    pub chars: u8,
    /// 注释行（以 `//` / `#` / `*` / `<!--` 开头）。
    pub comment: bool,
}

/// 括号配对区间与嵌套深度；用于括号配对着色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BracketSpan {
    /// 括号字符的字节下标（ASCII，单字节）。
    pub start: usize,
    /// 右括号字符的字节下标。
    pub end: usize,
    /// 配对嵌套深度（0 为最外层）。
    pub depth: usize,
}

/// 作用域块：`start_line` 是开启行，`end_line` 为结束行（含）。
#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeBlock {
    /// 开启行（0-based）。
    pub start_line: usize,
    /// 结束行（0-based，含）。
    pub end_line: usize,
    /// 开启行的缩进。
    pub indent: usize,
    /// 开启行裁剪后的文本，用于吸顶展示。
    pub label: String,
}

/// 文本编辑器分析缓存（离线分析与测试）。
#[cfg(test)]
#[derive(Clone, Debug, Default)]
pub struct EditorAnalysis {
    /// 文本字节长度。
    pub text_len: usize,
    /// 逻辑行数（空文本按 1 行）。
    pub line_count: usize,
    /// Minimap 缩略行；超过 2 万行时按步长采样。
    pub minimap: Vec<MinimapLine>,
    /// 作用域块（按开启顺序）。
    pub blocks: Vec<ScopeBlock>,
    /// 括号配对区间。
    pub bracket_spans: Vec<BracketSpan>,
}

#[cfg(test)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum ScopeKind {
    Brace,
    Indent,
}

/// 扫描一次文本，生成 minimap 行、作用域块与括号配对区间。
///
/// 超过 [`EDITOR_ANALYSIS_MAX_BYTES`] 直接返回带 `text_len` 的空分析。
#[must_use]
#[cfg(test)]
#[allow(clippy::too_many_lines)]
pub fn analyze(text: &str) -> EditorAnalysis {
    let text_len = text.len();
    if text_len > EDITOR_ANALYSIS_MAX_BYTES {
        return EditorAnalysis {
            text_len,
            ..EditorAnalysis::default()
        };
    }

    let line_count = if text.is_empty() {
        1
    } else {
        text.bytes().filter(|byte| *byte == b'\n').count() + 1
    };
    let bracket_spans = bracket_color_spans(text);

    let minimap_enabled = text_len <= MINIMAP_DISABLE_CHARS;
    let stride = if minimap_enabled && line_count > 20_000 {
        line_count.div_ceil(4_000).max(1)
    } else {
        1
    };

    let mut minimap = Vec::new();
    let mut blocks: Vec<ScopeBlock> = Vec::new();
    let mut stack: Vec<(usize, usize, ScopeKind)> = Vec::new();

    for (line_index, raw) in text.lines().enumerate() {
        let trimmed = raw.trim();
        let indent = leading_indent(raw);

        if minimap_enabled && line_index % stride == 0 {
            let chars = trimmed.chars().count().min(120);
            let comment = trimmed.starts_with("//")
                || trimmed.starts_with('#')
                || trimmed.starts_with('*')
                || trimmed.starts_with("/*")
                || trimmed.starts_with("<!--")
                || trimmed.starts_with("--");
            minimap.push(MinimapLine {
                line: line_index,
                indent: u8::try_from(indent.min(30)).unwrap_or(30),
                chars: u8::try_from(chars).unwrap_or(120),
                comment,
            });
        }

        if trimmed.is_empty() {
            continue;
        }

        // 缩进块（Python 冒号 / YAML 等）在缩进回退时结束。
        while let Some(&(_, open_indent, ScopeKind::Indent)) = stack.last() {
            if indent <= open_indent {
                let Some((block_index, _, _)) = stack.pop() else {
                    break;
                };
                if let Some(block) = blocks.get_mut(block_index) {
                    block.end_line = line_index.saturating_sub(1).max(block.start_line);
                }
            } else {
                break;
            }
        }

        // 行首右括号结束对应的花括号块；`} else {` 之类的行结束后还会再开启新块。
        let leading_closers = trimmed
            .chars()
            .take_while(|ch| matches!(ch, '}' | ']' | ')'))
            .count();
        for _ in 0..leading_closers {
            let Some((block_index, _, kind)) = stack.pop() else {
                break;
            };
            if let Some(block) = blocks.get_mut(block_index) {
                block.end_line = line_index;
            }
            if kind == ScopeKind::Brace {
                break;
            }
        }

        let code = strip_line_comment(trimmed);
        if let Some(kind) = scope_opener(code) {
            let block_index = blocks.len();
            blocks.push(ScopeBlock {
                start_line: line_index,
                end_line: line_count.saturating_sub(1),
                indent,
                label: trimmed.to_string(),
            });
            stack.push((block_index, indent, kind));
        }
    }

    EditorAnalysis {
        text_len,
        line_count,
        minimap,
        blocks,
        bracket_spans,
    }
}

#[cfg(test)]
fn leading_indent(line: &str) -> usize {
    line.chars()
        .take_while(|ch| ch.is_whitespace())
        .map(|ch| if ch == '\t' { 4 } else { 1 })
        .sum()
}

#[cfg(test)]
fn strip_line_comment(line: &str) -> &str {
    let mut in_single = false;
    let mut in_double = false;
    let bytes = line.as_bytes();
    let mut index = 0;
    while index + 1 < bytes.len() {
        let byte = bytes[index];
        if byte == b'\\' {
            index += 2;
            continue;
        }
        match byte {
            b'\'' if !in_double => in_single = !in_single,
            b'"' if !in_single => in_double = !in_double,
            b'/' if !in_single && !in_double && bytes[index + 1] == b'/' => {
                return line[..index].trim_end();
            }
            _ => {}
        }
        index += 1;
    }
    line.trim_end()
}

#[cfg(test)]
fn scope_opener(code: &str) -> Option<ScopeKind> {
    let code = code.trim_end();
    if code.is_empty()
        || code.starts_with("//")
        || code.starts_with('#')
        || code.starts_with('*')
        || code.starts_with("/*")
        || code.starts_with("<!--")
    {
        return None;
    }
    if code.ends_with('{') || code.ends_with('[') || code.ends_with('(') {
        return Some(ScopeKind::Brace);
    }
    if code.ends_with(':') && !code.ends_with("::") {
        return Some(ScopeKind::Indent);
    }
    None
}

#[cfg(test)]
impl EditorAnalysis {
    /// 当前视口顶部行（0-based）应固定在顶部的最近 3 个作用域开启行。
    #[must_use]
    pub fn sticky_headers(&self, top_line: usize) -> Vec<&ScopeBlock> {
        let mut headers: Vec<&ScopeBlock> = self
            .blocks
            .iter()
            .filter(|block| block.start_line < top_line && top_line < block.end_line)
            .collect();
        if headers.len() > 3 {
            headers.drain(..headers.len() - 3);
        }
        headers
    }
}

/// 扫描全文括号配对，返回每个成对括号的深度（跳过字符串与注释）。
///
/// 超过 [`BRACKET_SCAN_MAX_BYTES`] 返回空集合，避免大文件卡顿。
#[must_use]
pub fn bracket_color_spans(text: &str) -> Vec<BracketSpan> {
    const MAX_SPANS: usize = 40_000;
    if text.len() > BRACKET_SCAN_MAX_BYTES {
        return Vec::new();
    }

    let bytes = text.as_bytes();
    let mut stack: Vec<(u8, usize)> = Vec::new();
    let mut spans = Vec::new();
    let mut state = ScanState::Normal;
    let mut index = 0;

    while index < bytes.len() {
        let byte = bytes[index];
        match state {
            ScanState::Normal => {
                if byte == b'/' && bytes.get(index + 1) == Some(&b'/') {
                    state = ScanState::LineComment;
                    index += 2;
                    continue;
                }
                if byte == b'/' && bytes.get(index + 1) == Some(&b'*') {
                    state = ScanState::BlockComment;
                    index += 2;
                    continue;
                }
                match byte {
                    b'#' => state = ScanState::LineComment,
                    b'\'' => state = ScanState::SingleQuote,
                    b'"' => state = ScanState::DoubleQuote,
                    b'`' => state = ScanState::Backtick,
                    _ if is_opener(byte) => stack.push((byte, index)),
                    _ if is_closer(byte) => {
                        if let Some(&(opener, start)) = stack.last()
                            && closer_for(opener) == byte
                        {
                            stack.pop();
                            let depth = stack.len();
                            spans.push(BracketSpan {
                                start,
                                end: index,
                                depth,
                            });
                            if spans.len() >= MAX_SPANS {
                                break;
                            }
                        }
                    }
                    _ => {}
                }
            }
            ScanState::SingleQuote | ScanState::DoubleQuote | ScanState::Backtick => {
                let quote = match state {
                    ScanState::SingleQuote => b'\'',
                    ScanState::DoubleQuote => b'"',
                    _ => b'`',
                };
                if byte == b'\\' {
                    index += 1;
                } else if byte == quote {
                    state = ScanState::Normal;
                }
            }
            ScanState::LineComment => {
                if byte == b'\n' {
                    state = ScanState::Normal;
                }
            }
            ScanState::BlockComment => {
                if byte == b'*' && bytes.get(index + 1) == Some(&b'/') {
                    state = ScanState::Normal;
                    index += 1;
                }
            }
        }
        index += 1;
    }

    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_states_memento_roundtrips_resource_states() {
        let mut states = qraft_editor::ViewStates::default();
        let original = WorkspaceViewState {
            anchor_line: 2,
            anchor_column: 1,
            head_line: 4,
            head_column: 6,
            scroll_top: 42.0,
            folds: vec![WorkspaceFold { start: 1, end: 3 }],
        };
        states.save(
            "file:///a.rs",
            serde_json::to_value(&original).expect("serialize state"),
        );
        let file = WorkspaceFile {
            view_states: Some(states.to_memento()),
            ..WorkspaceFile::default()
        };
        let json = serde_json::to_string(&file).expect("serialize workspace");
        let parsed: WorkspaceFile = serde_json::from_str(&json).expect("parse workspace");
        assert!(parsed.tabs.is_empty());
        let mut restored = qraft_editor::ViewStates::from_memento(
            parsed.view_states.as_deref().expect("memento"),
        );
        let value = restored.load("file:///a.rs").expect("resource state");
        let decoded: WorkspaceViewState = serde_json::from_value(value).expect("decode state");
        assert_eq!(
            (
                decoded.anchor_line,
                decoded.anchor_column,
                decoded.head_line,
                decoded.head_column,
                decoded.scroll_top
            ),
            (2, 1, 4, 6, 42.0)
        );
        assert_eq!(decoded.folds, original.folds);
    }

    #[test]
    fn workspace_view_state_roundtrips_and_old_files_default_none() {
        let old: WorkspaceFile = serde_json::from_str(
            r#"{"tabs":[{"draft":"x"}],"active":0,"folders":[],"expandedDirs":[]}"#,
        )
        .expect("old workspace json");
        assert_eq!(old.tabs.len(), 1);
        assert!(old.tabs[0].view_state.is_none());

        let state = WorkspaceFile {
            tabs: vec![WorkspaceTab {
                draft: "abc".to_string(),
                view_state: Some(WorkspaceViewState {
                    anchor_line: 1,
                    anchor_column: 2,
                    head_line: 3,
                    head_column: 4,
                    scroll_top: 120.5,
                    folds: vec![WorkspaceFold { start: 1, end: 3 }],
                }),
                ..WorkspaceTab::default()
            }],
            ..WorkspaceFile::default()
        };
        let json = serde_json::to_string(&state).expect("serialize");
        let parsed: WorkspaceFile = serde_json::from_str(&json).expect("parse");
        let view = parsed.tabs[0].view_state.as_ref().expect("view state");
        assert_eq!(
            (
                view.anchor_line,
                view.anchor_column,
                view.head_line,
                view.head_column,
                view.scroll_top
            ),
            (1, 2, 3, 4, 120.5)
        );
        assert_eq!(view.folds, [WorkspaceFold { start: 1, end: 3 }]);
        // 旧版 viewState 没有 folds 字段时缺省为空。
        let legacy: WorkspaceFile = serde_json::from_str(
            r#"{"tabs":[{"draft":"x","viewState":{"anchorLine":1,"anchorColumn":2,"headLine":3,"headColumn":4,"scrollTop":0}}],"active":0,"folders":[],"expandedDirs":[]}"#,
        )
        .expect("legacy workspace json");
        let legacy_view = legacy.tabs[0].view_state.as_ref().expect("legacy view state");
        assert_eq!(legacy_view.folds.len(), 0);
    }

    #[test]
    fn languages_infer_by_extension_and_filename() {
        assert_eq!(
            infer_language_from_path(std::path::Path::new("C:/a/main.rs")),
            "rust"
        );
        assert_eq!(
            infer_language_from_path(std::path::Path::new("C:/a/Dockerfile")),
            "dockerfile"
        );
        assert_eq!(
            infer_language_from_path(std::path::Path::new("C:/a/Gemfile")),
            "ruby"
        );
        assert_eq!(
            infer_language_from_path(std::path::Path::new("C:/a/unknown.xyz")),
            "plaintext"
        );
    }

    #[test]
    fn language_filter_matches_id_and_label_case_insensitively() {
        let python = language_spec("python").expect("python exists");
        assert!(language_matches(python, ""));
        assert!(language_matches(python, "py"));
        assert!(language_matches(python, "python"));
        assert!(!language_matches(python, "rust"));
    }

    #[test]
    fn content_sniff_detects_json_shebang_and_sql() {
        assert_eq!(
            detect_language_from_content("{\n  \"a\": 1\n}"),
            Some("json")
        );
        assert_eq!(
            detect_language_from_content("#!/usr/bin/env python3\nprint(1)"),
            Some("python")
        );
        assert_eq!(
            detect_language_from_content("SELECT * FROM t"),
            Some("sql")
        );
        assert_eq!(detect_language_from_content("   "), None);
    }

    #[test]
    fn eol_conversion_roundtrip() {
        let lf = "a\nb\nc";
        let crlf = convert_eol(lf, Eol::Crlf);
        assert_eq!(crlf, "a\r\nb\r\nc");
        assert_eq!(convert_eol(&crlf, Eol::Lf), lf);
        assert_eq!(Eol::of(&crlf), Eol::Crlf);
        assert_eq!(Eol::of(lf), Eol::Lf);
    }

    #[test]
    fn literal_and_regex_find_ranges_are_byte_offsets() {
        let text = "你好 Hello hello";
        let ranges = find_ranges(
            text,
            "hello",
            FindOptions {
                case_sensitive: false,
                whole_word: false,
                regex: false,
            },
        )
        .unwrap();
        assert_eq!(ranges.len(), 2);
        // 字节区间：前 7 个字节是「你好」+ 空格。
        assert_eq!(&text[ranges[0].clone()], "Hello");

        let regex = find_ranges(
            "a1 b22 c333",
            r"\d+",
            FindOptions {
                case_sensitive: true,
                whole_word: false,
                regex: true,
            },
        )
        .unwrap();
        assert_eq!(regex.len(), 3);

        assert!(find_ranges(
            "x",
            "(",
            FindOptions {
                case_sensitive: true,
                whole_word: false,
                regex: true
            }
        )
        .is_err());
    }

    #[test]
    fn whole_word_respects_boundaries() {
        let ranges = find_ranges(
            "cat category cat",
            "cat",
            FindOptions {
                case_sensitive: true,
                whole_word: true,
                regex: false,
            },
        )
        .unwrap();
        assert_eq!(ranges.len(), 2);
    }

    #[test]
    fn replace_ranges_preserves_other_text() {
        let text = "one two one";
        let ranges = find_ranges(
            text,
            "one",
            FindOptions {
                case_sensitive: true,
                whole_word: false,
                regex: false,
            },
        )
        .unwrap();
        assert_eq!(
            replace_ranges(text, &ranges, "1"),
            "1 two 1"
        );
    }

    #[test]
    fn indent_helpers_convert_between_tabs_and_spaces() {
        let text = "\ta\n  \tb\nc";
        assert_eq!(convert_indent_to_spaces(text, 4), "    a\n    b\nc");
        let with_spaces = "    a\n    b\nc";
        assert_eq!(convert_indent_to_tabs(with_spaces, 4), "\ta\n\tb\nc");
        assert_eq!(trim_trailing_whitespace("a  \nb\t\n"), "a\nb\n");
        assert_eq!(
            detect_indent("    a\n        b\n"),
            Some(IndentStyle {
                insert_spaces: true,
                tab_size: 4
            })
        );
        assert_eq!(
            detect_indent("\ta\n\t\tb\n"),
            Some(IndentStyle {
                insert_spaces: false,
                tab_size: 4
            })
        );
    }

    #[test]
    fn word_range_selects_word_under_or_before_caret() {
        let text = "foo bar_baz 中文";
        assert_eq!(word_range_at(text, 1), 0..3);
        assert_eq!(word_range_at(text, 3), 0..3);
        assert_eq!(word_range_at(text, 4), 4..11);
        // 中文按字符切分，不会停在 UTF-8 中间。
        assert_eq!(word_range_at(text, 12), 12..18);
        assert_eq!(word_range_at("a b", 1), 0..1);
        assert_eq!(word_range_at("a b", 2), 2..3);
        assert_eq!(word_range_at("ab", 2), 0..2);
        assert_eq!(word_range_at("", 0), 0..0);
    }

    #[test]
    fn occurrence_helpers_skip_active_and_wrap() {
        let text = "foo bar foo baz foo";
        let active = 0..3;
        assert_eq!(next_occurrence(text, "foo", 3, active), Some(8..11));
        // 到文末后绕回活动选区之前的第一处。
        assert_eq!(next_occurrence(text, "foo", 18, 16..19), Some(0..3));
        assert_eq!(next_occurrence(text, "foo", 3, 8..11), Some(16..19));
        assert_eq!(occurrence_ranges(text, "foo", 10), vec![0..3, 8..11, 16..19]);
        assert_eq!(occurrence_ranges(text, "foo", 2), vec![0..3, 8..11]);
        assert_eq!(
            occurrence_ranges(text, "", 10),
            Vec::<Range<usize>>::new()
        );
    }

    #[test]
    fn line_block_range_covers_whole_lines() {
        let text = "a\nbb\nccc\n";
        assert_eq!(line_block_range(text, 0, 0), 0..2);
        assert_eq!(line_block_range(text, 3, 3), 2..5);
        // 选区结束在下一行行首时不包含下一行。
        assert_eq!(line_block_range(text, 2, 3), 2..5);
        assert_eq!(line_block_range(text, 7, 7), 5..9);
        // 末尾空行（文本以换行结束）落在最后一个行首。
        assert_eq!(line_block_range(text, 9, 9), 9..9);
    }

    #[test]
    fn move_line_block_swaps_adjacent_lines() {
        let text = "a\nb\nc";
        let (range, swapped, cursor) = move_line_block(text, 2, true).unwrap();
        assert_eq!(range, 0..4);
        assert_eq!(swapped, "b\na\n");
        assert_eq!(cursor, 0);
        let (range, swapped, cursor) = move_line_block(text, 0, false).unwrap();
        assert_eq!(range, 0..4);
        assert_eq!(swapped, "b\na\n");
        assert_eq!(cursor, 2);
        // 首行上移 / 末行下移无操作。
        assert!(move_line_block(text, 0, true).is_none());
        assert!(move_line_block(text, 4, false).is_none());
        // 末行没有换行：交换内容而不是粘成一行。
        assert_eq!(
            move_line_block("a\nb", 2, true).unwrap().1,
            "b\na"
        );
        assert_eq!(move_line_block("a\nb", 0, false).unwrap().1, "b\na");
    }

    #[test]
    fn toggle_line_comments_adds_and_removes_prefix() {
        let (range, out) =
            toggle_line_comments("a\n  b\n", 0, 5, "//").unwrap();
        assert_eq!(range, 0..6);
        assert_eq!(out, "// a\n  // b\n");
        let (_, out) = toggle_line_comments(&out, 0, out.len(), "//").unwrap();
        assert_eq!(out, "a\n  b\n");
        // 全部已注释时只移除 token 与一个空格。
        let (_, out) = toggle_line_comments("//a\n//  b", 0, 9, "//").unwrap();
        assert_eq!(out, "a\n b");
        assert_eq!(line_comment_token("rust"), Some("//"));
        assert_eq!(line_comment_token("python"), Some("#"));
        assert_eq!(line_comment_token("json"), None);
        assert!(toggle_line_comments("a", 0, 0, "").is_none());
    }

    #[test]
    fn fold_ranges_follow_indentation_and_ignore_blank_lines() {
        let json = "{\n  \"outer\": {\n    \"inner\": [1, 2, 3]\n\n  }\n}";
        let ranges = fold_ranges(json);
        assert!(ranges.contains(&(0, 4)), "外层对象应折叠到闭合行: {ranges:?}");
        assert!(
            ranges.contains(&(1, 2)),
            "内层对象应折叠到最后一个更深缩进行: {ranges:?}"
        );
        assert!(!ranges.contains(&(2, 3)), "叶子行不应成为折叠候选");
    }

    #[test]
    fn fold_ranges_is_empty_for_flat_text() {
        assert_eq!(fold_ranges("one\ntwo\nthree"), Vec::<(usize, usize)>::new());
        assert_eq!(fold_ranges(""), Vec::<(usize, usize)>::new());
    }

    #[test]
    fn matching_bracket_handles_open_close_and_nesting() {
        let text = "{\"a\": [1, (2)]}";
        let open = text.find('[').unwrap();
        let close = text.rfind(']').unwrap();
        assert_eq!(matching_bracket(text, open + 1), Some((open, close)));
        assert_eq!(matching_bracket(text, close + 1), Some((open, close)));

        let outer = text.find('{').unwrap();
        let final_close = text.rfind('}').unwrap();
        assert_eq!(
            matching_bracket(text, final_close + 1),
            Some((outer, final_close))
        );
    }

    #[test]
    fn matching_bracket_ignores_strings_comments_and_unmatched() {
        let text = "{\"[\": 1} // ]\nlet x = (";
        let bracket_in_string = text.find('[').unwrap();
        assert_eq!(matching_bracket(text, bracket_in_string + 1), None);
        let unmatched = text.rfind('(').unwrap();
        assert_eq!(matching_bracket(text, unmatched + 1), None);
    }

    #[test]
    fn matching_bracket_handles_escaped_quotes_and_nested_braces() {
        let text = "let s = \"\\\\\\\"[\";\n{ let a = { b: 1 }; }";
        let outer = text.find('{').unwrap();
        let outer_close = text.rfind('}').unwrap();
        assert_eq!(
            matching_bracket(text, outer + 1),
            Some((outer, outer_close))
        );

        let inner = text.find("{ b:").unwrap();
        let inner_close = text.find("}; }").unwrap();
        assert_eq!(
            matching_bracket(text, inner + 1),
            Some((inner, inner_close))
        );
    }

    #[test]
    fn fold_ranges_handles_tabs_and_crlf() {
        let text = "{\r\n\t\"a\": {\r\n\t\t\"b\": 1\r\n\t}\r\n}";
        let ranges = fold_ranges(text);
        assert!(ranges.contains(&(0, 3)), "CRLF/制表符外层折叠: {ranges:?}");
        assert!(ranges.contains(&(1, 2)), "CRLF/制表符内层折叠: {ranges:?}");
    }

    #[test]
    fn location_history_merges_and_navigates() {
        let mut history = LocationHistory::default();
        history.record(LocationEntry {
            tab_id: 1,
            line: 1,
            column: 1,
            at_ms: 1_000,
        });
        // 同一 Tab 短时间内合并。
        history.record(LocationEntry {
            tab_id: 1,
            line: 2,
            column: 1,
            at_ms: 1_500,
        });
        assert_eq!(history.back.len(), 1);
        // 跨 Tab 分条。
        history.record(LocationEntry {
            tab_id: 2,
            line: 30,
            column: 1,
            at_ms: 5_000,
        });
        assert_eq!(history.back.len(), 2);
        let target = history.go_back().unwrap();
        assert_eq!(target.tab_id, 1);
        assert_eq!(target.line, 2);
        let target = history.go_forward().unwrap();
        assert_eq!(target.tab_id, 2);
    }

    #[test]
    fn analysis_builds_minimap_and_nested_scopes() {
        let text = "fn main() {\n    if ready {\n        run();\n    }\n    tail();\n}\n";
        let analysis = analyze(text);
        assert_eq!(analysis.line_count, 7);
        assert_eq!(analysis.minimap.len(), 6);
        assert_eq!(analysis.minimap[1].indent, 4);
        assert!(analysis.minimap[1].chars > 0);

        let headers = analysis.sticky_headers(2);
        let labels: Vec<&str> = headers.iter().map(|block| block.label.as_str()).collect();
        assert_eq!(labels, vec!["fn main() {", "if ready {"]);
        // 超出内层 if 后只剩函数作用域。
        assert_eq!(analysis.sticky_headers(4)[0].label, "fn main() {");
        // 顶部就是开启行时不重复展示。
        assert_eq!(analysis.sticky_headers(0).len(), 0);
    }

    #[test]
    fn analysis_sticky_scroll_tracks_python_dedent() {
        let text = "class Box:\n    def size(self):\n        return 1\n\nx = 2\n";
        let analysis = analyze(text);
        assert_eq!(analysis.sticky_headers(2).len(), 2);
        // 顶格语句已离开类与函数作用域。
        assert_eq!(analysis.sticky_headers(4).len(), 0);
    }

    #[test]
    fn minimap_is_disabled_for_large_content() {
        let text = "x".repeat(MINIMAP_DISABLE_CHARS + 1);
        let analysis = analyze(&text);
        assert_eq!(analysis.minimap.len(), 0);
        assert_eq!(analysis.line_count, 1);
    }

    #[test]
    fn analysis_skips_when_over_limit() {
        let text = "x".repeat(EDITOR_ANALYSIS_MAX_BYTES + 1);
        let analysis = analyze(&text);
        assert_eq!(analysis.text_len, text.len());
        assert_eq!(analysis.blocks.len(), 0);
        assert_eq!(analysis.bracket_spans.len(), 0);
    }

    #[test]
    fn bracket_color_spans_assign_nested_depth_and_skip_strings() {
        let text = "fn a() { let s = \"{ not code }\"; call([1, 2]); }";
        let spans = bracket_color_spans(text);
        // 4 对括号：函数 `()`、函数体 `{}`、字符串里的花括号被忽略、`call([...])` 嵌套两对。
        assert_eq!(spans.len(), 4);
        let bracket = text.find('[').expect("bracket");
        let inner = spans.iter().find(|span| span.start == bracket).expect("bracket");
        let outer = spans
            .iter()
            .find(|span| span.start == bracket - 1)
            .expect("paren");
        assert_eq!(inner.depth, 2);
        assert_eq!(outer.depth, 1);
        assert_eq!(inner.end, text.rfind(']').expect("close bracket"));
        // 字符串里的花括号不产生配对。
        let quoted = "\"{ not code }\"";
        let string_open = text.find(quoted).expect("quote");
        let string_close = string_open + quoted.len();
        assert!(
            !spans
                .iter()
                .any(|span| span.start > string_open && span.start < string_close)
        );
    }
}
