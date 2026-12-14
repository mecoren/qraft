//! 正则快速参考（zh-CN / en-US）。
//!
//! 只覆盖 Rust `regex` crate 支持的常用语法；lookaround/反向引用等 Rust
//! 引擎不支持的能力不列入，避免用户照着参考写无法编译的表达式。

use crate::i18n::{Lang, bi};

/// 一条参考条目。
pub struct Entry {
    /// 语法 token。
    pub token: &'static str,
    /// 中文说明。
    pub zh: &'static str,
    /// 英文说明。
    pub en: &'static str,
}

/// 常用语法表。
pub const ENTRIES: &[Entry] = &[
    Entry {
        token: r"\d",
        zh: "数字（等价 [0-9]）",
        en: "Digit (same as [0-9])",
    },
    Entry {
        token: r"\D",
        zh: "非数字",
        en: "Non-digit",
    },
    Entry {
        token: r"\w",
        zh: "单词字符（字母/数字/下划线）",
        en: "Word character (letter, digit, underscore)",
    },
    Entry {
        token: r"\W",
        zh: "非单词字符",
        en: "Non-word character",
    },
    Entry {
        token: r"\s",
        zh: "空白（空格/制表/换行）",
        en: "Whitespace (space, tab, newline)",
    },
    Entry {
        token: r"\S",
        zh: "非空白",
        en: "Non-whitespace",
    },
    Entry {
        token: ".",
        zh: "任意字符（默认不含换行）",
        en: "Any character (except newline by default)",
    },
    Entry {
        token: "^",
        zh: "行首（多行模式每行开头）",
        en: "Start of line (with multiline)",
    },
    Entry {
        token: "$",
        zh: "行尾（多行模式每行结尾）",
        en: "End of line (with multiline)",
    },
    Entry {
        token: r"\b",
        zh: "单词边界",
        en: "Word boundary",
    },
    Entry {
        token: r"\B",
        zh: "非单词边界",
        en: "Non-word boundary",
    },
    Entry {
        token: "*",
        zh: "前一项 0 次或多次",
        en: "Zero or more of the previous item",
    },
    Entry {
        token: "+",
        zh: "前一项 1 次或多次",
        en: "One or more of the previous item",
    },
    Entry {
        token: "?",
        zh: "前一项 0 次或 1 次",
        en: "Zero or one of the previous item",
    },
    Entry {
        token: "{n}",
        zh: "前一项恰好 n 次",
        en: "Exactly n of the previous item",
    },
    Entry {
        token: "{n,m}",
        zh: "前一项 n 到 m 次",
        en: "Between n and m of the previous item",
    },
    Entry {
        token: "[abc]",
        zh: "字符集合：a、b 或 c",
        en: "Character class: a, b or c",
    },
    Entry {
        token: "[^abc]",
        zh: "排除字符集合",
        en: "Negated character class",
    },
    Entry {
        token: "(...)",
        zh: "捕获分组，可用 $1 / $name 引用",
        en: "Capturing group, referenced by $1 / $name",
    },
    Entry {
        token: "(?:...)",
        zh: "非捕获分组",
        en: "Non-capturing group",
    },
    Entry {
        token: "(?P<name>...)",
        zh: "命名捕获分组",
        en: "Named capturing group",
    },
    Entry {
        token: "|",
        zh: "或：匹配左侧或右侧",
        en: "Alternation: left or right",
    },
    Entry {
        token: "(?i)",
        zh: "内联忽略大小写",
        en: "Inline case-insensitive flag",
    },
    Entry {
        token: r"\A",
        zh: "文本开头",
        en: "Start of text",
    },
    Entry {
        token: r"\z",
        zh: "文本结尾",
        en: "End of text",
    },
];

/// 渲染参考表；`query` 为大小写不敏感的子串过滤（token 或说明）。
#[must_use]
pub fn render(query: &str, lang: Lang) -> String {
    let needle = query.trim().to_lowercase();
    let mut lines = vec![format!(
        "{}  |  {}",
        bi(lang, "语法", "Token"),
        bi(lang, "说明", "Description")
    )];
    for entry in ENTRIES {
        let description = bi(lang, entry.zh, entry.en);
        let haystack = format!("{} {}", entry.token, description).to_lowercase();
        if !needle.is_empty() && !haystack.contains(&needle) {
            continue;
        }
        lines.push(format!("{:<14} | {description}", entry.token));
    }
    if lines.len() == 1 {
        lines.push(bi(lang, "没有匹配的条目。", "No matching tokens.").to_string());
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_by_token_or_description() {
        let all = render("", Lang::ZhCn);
        assert!(all.contains(r"\d"));
        assert!(all.contains("单词边界"));

        let digit = render("digit", Lang::EnUs);
        assert!(digit.contains(r"\d"));
        assert!(!digit.contains(r"\b"));

        assert!(render("不存在", Lang::ZhCn).contains("没有匹配的条目"));
    }
}
