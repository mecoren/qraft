//! 编辑器配置：缩进、行尾与语言规则。
//!
//! 替代 rscode 对 `config::Settings` / `Languages` 的依赖；语言数据由宿主注册，
//! 模型本身只读取这份轻量配置。

use crate::brackets::BracketPair;

/// 行尾序列。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Eol {
    #[default]
    Lf,
    Crlf,
}

impl Eol {
    /// 状态栏短标签。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::Crlf => "\r\n",
        }
    }

    /// 内容中的首个换行是否为 CRLF。
    #[must_use]
    pub fn of(text: &str) -> Self {
        if text.contains("\r\n") {
            Self::Crlf
        } else {
            Self::Lf
        }
    }
}

/// 缩进设置，字段与 rscode `editor::Indentation` 一致。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Indentation {
    pub tab_size: usize,
    /// 实际缩进步长；`None` 表示等于 `tab_size`。
    pub indent_size: Option<usize>,
    pub insert_spaces: bool,
}

impl Indentation {
    /// 有效缩进步长，至少为 1。
    #[must_use]
    pub fn indent_size(&self) -> usize {
        self.indent_size.unwrap_or(self.tab_size).max(1)
    }

    /// 一个缩进层级的文本。
    #[must_use]
    pub fn unit(&self) -> String {
        if self.insert_spaces {
            " ".repeat(self.indent_size())
        } else {
            "\t".to_string()
        }
    }
}

impl Default for Indentation {
    fn default() -> Self {
        Self {
            tab_size: 4,
            indent_size: None,
            insert_spaces: true,
        }
    }
}

/// 自动缩进语言规则（`indentationRules` 的常用子集）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IndentationRules {
    pub increase_pattern: Option<String>,
    pub decrease_pattern: Option<String>,
    pub indent_next_line_pattern: Option<String>,
    pub unindented_line_pattern: Option<String>,
}

/// 一种语言的编辑规则。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageConfig {
    pub id: String,
    /// 行注释前缀；没有行注释的语言为 `None`。
    pub line_comment: Option<String>,
    /// 块注释起止标记。
    pub block_comment: Option<(String, String)>,
    /// 括号配对，用于匹配高亮与自动闭合。
    pub bracket_pairs: Vec<BracketPair>,
    /// 自动缩进正则规则。
    pub indentation: IndentationRules,
}

impl LanguageConfig {
    /// 纯文本语言：没有任何编辑规则。
    #[must_use]
    pub fn plain_text() -> Self {
        Self {
            id: "plaintext".to_string(),
            line_comment: None,
            block_comment: None,
            bracket_pairs: Vec::new(),
            indentation: IndentationRules::default(),
        }
    }

    /// 按语言 id 构造常用规则；未知语言退回纯文本规则。
    #[must_use]
    pub fn for_id(id: &str) -> Self {
        type Rule = (
            Option<&'static str>,
            Option<(&'static str, &'static str)>,
            &'static [(&'static str, &'static str)],
        );
        const RUST: Rule = (
            Some("//"),
            Some(("/*", "*/")),
            &[("{", "}"), ("(", ")"), ("[", "]")],
        );
        const HASH: Rule = (Some("#"), None, &[("{", "}"), ("(", ")"), ("[", "]")]);
        if matches!(
            id.to_ascii_lowercase().as_str(),
            "text" | "plaintext" | "plain"
        ) {
            return Self {
                id: id.to_string(),
                line_comment: None,
                block_comment: None,
                bracket_pairs: Vec::new(),
                indentation: IndentationRules::default(),
            };
        }
        let (line, block, brackets): Rule = match id.to_ascii_lowercase().as_str() {
            "css" => (
                None,
                Some(("/*", "*/")),
                &[("{", "}"), ("(", ")"), ("[", "]")],
            ),
            "html" | "xml" | "markdown" => (
                None,
                Some(("<!--", "-->")),
                &[("{", "}"), ("(", ")"), ("[", "]")],
            ),
            "sql" => (Some("--"), Some(("/*", "*/")), &[("(", ")")]),
            "python" | "shell" | "yaml" | "toml" | "ini" => HASH,
            _ => RUST,
        };
        let brackets = if brackets.is_empty() {
            &[("{", "}"), ("(", ")"), ("[", "]")][..]
        } else {
            brackets
        };
        let lower = id.to_ascii_lowercase();
        let indentation = match lower.as_str() {
            "python" | "py" | "python3" => IndentationRules {
                increase_pattern: Some(r":\s*$".to_string()),
                decrease_pattern: Some(
                    r"^\s*(elif|else|except|finally|case|default)\b".to_string(),
                ),
                indent_next_line_pattern: None,
                unindented_line_pattern: None,
            },
            "yaml" | "yml" => IndentationRules {
                increase_pattern: Some(r"(:\s*|-\s*)$".to_string()),
                decrease_pattern: None,
                indent_next_line_pattern: None,
                unindented_line_pattern: None,
            },
            "shell" | "bash" | "sh" | "zsh" => IndentationRules {
                increase_pattern: Some(r"(\bdo|\bthen|\belse|\{)\s*$".to_string()),
                decrease_pattern: Some(r"^\s*(fi|done|esac|elif|else)\b".to_string()),
                indent_next_line_pattern: None,
                unindented_line_pattern: None,
            },
            "ruby" | "rb" => IndentationRules {
                increase_pattern: Some(r"(\bdo|\bthen|\belse|\belsif|\bwhen|\{)\s*$".to_string()),
                decrease_pattern: Some(r"^\s*(end|else|elsif|when|rescue|ensure)\b".to_string()),
                indent_next_line_pattern: None,
                unindented_line_pattern: None,
            },
            _ => IndentationRules::default(),
        };

        Self {
            id: id.to_string(),
            line_comment: line.map(str::to_string),
            block_comment: block.map(|(start, end)| (start.to_string(), end.to_string())),
            bracket_pairs: brackets
                .iter()
                .map(|&(open, close)| BracketPair::new(open, close))
                .collect(),
            indentation,
        }
    }
}

impl Default for LanguageConfig {
    fn default() -> Self {
        Self::for_id("plaintext")
    }
}

/// 打开一个文档时的完整配置。
#[derive(Clone, Debug, Default)]
pub struct EditorConfig {
    pub language: LanguageConfig,
    pub indentation: Indentation,
    pub eol: Option<Eol>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_has_no_comment_or_bracket_rules() {
        for id in ["text", "plaintext", "plain"] {
            let config = LanguageConfig::for_id(id);
            assert_eq!(config.id, id);
            assert!(config.line_comment.is_none());
            assert!(config.block_comment.is_none());
            assert_eq!(config.bracket_pairs.len(), 0);
        }
        let rust = LanguageConfig::for_id("rust");
        assert_eq!(rust.line_comment.as_deref(), Some("//"));
        assert_eq!(rust.bracket_pairs.len(), 3);
    }
}
