//! 字符命名风格转换（与 Tauri `src/lib/naming-convention.ts` 同语义）。
//!
//! 支持 7 种约定：`kebab-case` / `SNAKE_CASE` / `Camel Case` / `CamelCase` /
//! `camelCase` / `snake_case` / `space case`。全局快捷键对选中文本（无选区时取
//! 光标所在单词）按用户启用顺序循环切换；无法识别时退化为大小写切换。

/// 全部风格 id（顺序即默认循环顺序）。
pub const CONVENTIONS: [&str; 7] = [
    "kebab-case",
    "SNAKE_CASE",
    "Camel Case",
    "CamelCase",
    "camelCase",
    "snake_case",
    "space case",
];

/// 默认启用风格（与 Tauri `DEFAULT_EDITOR_CONFIG.namingConvention.enabled` 一致）。
pub const DEFAULT_ENABLED: [&str; 4] = ["SNAKE_CASE", "CamelCase", "camelCase", "snake_case"];

/// 默认循环顺序（与 Tauri 一致）。
pub const DEFAULT_ORDER: [&str; 7] = [
    "snake_case",
    "camelCase",
    "SNAKE_CASE",
    "CamelCase",
    "kebab-case",
    "space case",
    "Camel Case",
];

/// 把任意文本拆成单词：先按空白/下划线/连字符切，再按驼峰边界切。
pub fn split_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    for segment in text.split(|ch: char| ch.is_whitespace() || ch == '_' || ch == '-') {
        if segment.is_empty() {
            continue;
        }
        split_camel(segment, &mut words);
    }
    words
}

fn split_camel(segment: &str, words: &mut Vec<String>) {
    let chars: Vec<char> = segment.chars().collect();
    let mut start = 0usize;
    for index in 1..chars.len() {
        let previous = chars[index - 1];
        let current = chars[index];
        let next = chars.get(index + 1).copied();
        let boundary = (current.is_uppercase()
            && (previous.is_lowercase() || previous.is_numeric()))
            || (current.is_uppercase()
                && previous.is_uppercase()
                && next.is_some_and(char::is_lowercase));
        if boundary {
            words.push(chars[start..index].iter().collect());
            start = index;
        }
    }
    if start < chars.len() {
        words.push(chars[start..].iter().collect());
    }
}

/// 检测文本所属风格；未知返回 `None`。
pub fn detect_convention(text: &str) -> Option<&'static str> {
    use regex::Regex;
    let rules: [(&'static str, &str); 7] = [
        ("kebab-case", r"^[a-z0-9]+(-[a-z0-9]+)+$"),
        ("SNAKE_CASE", r"^[A-Z0-9]+(_[A-Z0-9]+)+$"),
        ("Camel Case", r"^[A-Z][a-z0-9]*([ ][A-Z][a-z0-9]*)+$"),
        ("CamelCase", r"^[A-Z][a-zA-Z0-9]*([A-Z][a-zA-Z0-9]*)+$"),
        ("camelCase", r"^[a-z][a-z0-9]*([A-Z][a-zA-Z0-9]*)+$"),
        ("snake_case", r"^[a-z0-9]+(_[a-z0-9]+)+$"),
        ("space case", r"^[a-z0-9]+([ ][a-z0-9]+)+$"),
    ];
    rules.iter().find_map(|(id, pattern)| {
        Regex::new(pattern)
            .ok()
            .filter(|regex| regex.is_match(text))
            .map(|_| *id)
    })
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    first
        .to_uppercase()
        .chain(chars.flat_map(char::to_lowercase))
        .collect()
}

fn convert(id: &str, words: &[String]) -> Option<String> {
    match id {
        "kebab-case" => Some(
            words
                .iter()
                .map(|word| word.to_lowercase())
                .collect::<Vec<_>>()
                .join("-"),
        ),
        "SNAKE_CASE" => Some(
            words
                .iter()
                .map(|word| word.to_uppercase())
                .collect::<Vec<_>>()
                .join("_"),
        ),
        "Camel Case" => Some(
            words
                .iter()
                .map(|word| capitalize(word))
                .collect::<Vec<_>>()
                .join(" "),
        ),
        "CamelCase" => Some(words.iter().map(|word| capitalize(word)).collect()),
        "camelCase" => {
            let mut out = String::new();
            for (index, word) in words.iter().enumerate() {
                if index == 0 {
                    out.push_str(&word.to_lowercase());
                } else {
                    out.push_str(&capitalize(word));
                }
            }
            Some(out)
        }
        "snake_case" => Some(
            words
                .iter()
                .map(|word| word.to_lowercase())
                .collect::<Vec<_>>()
                .join("_"),
        ),
        "space case" => Some(
            words
                .iter()
                .map(|word| word.to_lowercase())
                .collect::<Vec<_>>()
                .join(" "),
        ),
        _ => None,
    }
}

/// 大小写切换：全大写 → 全小写；否则 → 全大写。
pub fn toggle_case(text: &str) -> String {
    if text == text.to_uppercase() {
        text.to_lowercase()
    } else {
        text.to_uppercase()
    }
}

/// 在启用风格中循环到下一个；无启用或无法转换时退化为大小写切换。
pub fn cycle_naming_case(text: &str, enabled: &[String], order: &[String]) -> String {
    if enabled.is_empty() {
        return toggle_case(text);
    }
    let mut ordered: Vec<&str> = Vec::new();
    for id in order {
        if enabled.contains(id) && !ordered.contains(&id.as_str()) {
            ordered.push(id);
        }
    }
    if ordered.is_empty() {
        return toggle_case(text);
    }

    let current = detect_convention(text);
    let start = current
        .and_then(|id| ordered.iter().position(|candidate| *candidate == id))
        .map_or(0, |index| (index + 1) % ordered.len());
    let Some(next) = convert(ordered[start], &split_words(text)) else {
        return toggle_case(text);
    };
    if split_words(text).is_empty() {
        text.to_string()
    } else {
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_string()).collect()
    }

    #[test]
    fn splits_kebab_snake_camel_and_space() {
        assert_eq!(split_words("hello-world"), ["hello", "world"]);
        assert_eq!(split_words("hello_world"), ["hello", "world"]);
        assert_eq!(split_words("helloWorld"), ["hello", "World"]);
        assert_eq!(split_words("HelloWorld"), ["Hello", "World"]);
        assert_eq!(split_words("hello world"), ["hello", "world"]);
    }

    #[test]
    fn detects_each_style() {
        assert_eq!(detect_convention("helloWorld"), Some("camelCase"));
        assert_eq!(detect_convention("HelloWorld"), Some("CamelCase"));
        assert_eq!(detect_convention("hello_world"), Some("snake_case"));
        assert_eq!(detect_convention("HELLO_WORLD"), Some("SNAKE_CASE"));
        assert_eq!(detect_convention("hello-world"), Some("kebab-case"));
        assert_eq!(detect_convention("hello world"), Some("space case"));
        assert_eq!(detect_convention("Hello World"), Some("Camel Case"));
        assert_eq!(detect_convention("hello"), None);
    }

    #[test]
    fn cycles_through_enabled_order() {
        let enabled = ids(&["snake_case", "camelCase", "SNAKE_CASE"]);
        let order = enabled.clone();
        assert_eq!(
            cycle_naming_case("hello_world", &enabled, &order),
            "helloWorld"
        );
        assert_eq!(
            cycle_naming_case("helloWorld", &enabled, &order),
            "HELLO_WORLD"
        );
        assert_eq!(
            cycle_naming_case("HELLO_WORLD", &enabled, &order),
            "hello_world"
        );
        assert_eq!(
            cycle_naming_case("hello-World", &enabled, &order),
            "hello_world"
        );
        assert_eq!(cycle_naming_case("a_b", &enabled, &order), "aB");
    }

    #[test]
    fn falls_back_to_toggle_case_without_enabled_styles() {
        let order = ids(&["snake_case"]);
        assert_eq!(cycle_naming_case("hello_world", &[], &order), "HELLO_WORLD");
        assert_eq!(cycle_naming_case("HELLO_WORLD", &[], &order), "hello_world");
    }
}
