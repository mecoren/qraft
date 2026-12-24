//! 查找替换的替换串解析与大小写保留。
//!
//! 移植自 rscode `editor/find/replace_pattern.rs`（Apache-2.0）与 VS Code
//! `replacePattern.ts` / `search.ts`：支持 `$1`、`${name}`、`$&`、`$$`、
//! `\n` / `\t` / `\\` 转义、`\u` / `\U` / `\l` / `\L` 大小写操作与保留大小写。

use std::collections::HashMap;

/// 替换串中的一个片段。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReplacePiece {
    Static(String),
    /// 编号捕获组与作用于该组的大小写操作。
    Numbered(usize, Vec<char>),
    /// 命名捕获组与作用于该组的大小写操作。
    Named(String, Vec<char>),
}

/// 解析后的替换串。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReplacePattern {
    pieces: Vec<ReplacePiece>,
}

impl ReplacePattern {
    /// 解析替换串；无占位符时仍保留静态文本。
    #[must_use]
    pub fn parse(source: &str) -> Self {
        let chars: Vec<char> = source.chars().collect();
        let mut pieces = Vec::new();
        let mut current = String::new();
        let mut case_ops = Vec::new();
        let flush = |current: &mut String, pieces: &mut Vec<ReplacePiece>| {
            if !current.is_empty() {
                pieces.push(ReplacePiece::Static(std::mem::take(current)));
            }
        };
        let mut index = 0;
        while index < chars.len() {
            let ch = chars[index];
            let next = chars.get(index + 1).copied();
            match (ch, next) {
                ('\\', Some('\\')) => current.push('\\'),
                ('\\', Some('n')) => current.push('\n'),
                ('\\', Some('t')) => current.push('\t'),
                ('\\', Some(op @ ('u' | 'U' | 'l' | 'L'))) => case_ops.push(op),
                ('$', Some('$')) => current.push('$'),
                ('$', Some('&' | '0')) => {
                    flush(&mut current, &mut pieces);
                    pieces.push(ReplacePiece::Numbered(0, std::mem::take(&mut case_ops)));
                }
                ('$', Some('{')) => {
                    if let Some(end) = chars[index + 2..].iter().position(|c| *c == '}') {
                        let end = index + 2 + end;
                        let name: String = chars[index + 2..end].iter().collect();
                        flush(&mut current, &mut pieces);
                        if let Ok(number) = name.parse::<usize>() {
                            pieces.push(ReplacePiece::Numbered(
                                number,
                                std::mem::take(&mut case_ops),
                            ));
                        } else {
                            pieces.push(ReplacePiece::Named(name, std::mem::take(&mut case_ops)));
                        }
                        index = end + 1;
                        continue;
                    }
                    current.push(ch);
                }
                ('$', Some(digit @ '1'..='9')) => {
                    let mut group = digit as usize - '0' as usize;
                    if let Some(second) = chars.get(index + 2).filter(|c| c.is_ascii_digit()) {
                        group = group * 10 + (*second as usize - '0' as usize);
                        index += 1;
                    }
                    flush(&mut current, &mut pieces);
                    pieces.push(ReplacePiece::Numbered(group, std::mem::take(&mut case_ops)));
                }
                ('$' | '\\', Some(other)) => {
                    current.push(ch);
                    current.push(other);
                }
                _ => {
                    current.push(ch);
                    index += 1;
                    continue;
                }
            }
            index += 2;
        }
        flush(&mut current, &mut pieces);
        Self { pieces }
    }

    /// 按捕获组与大小写保留生成最终替换文本。
    #[must_use]
    pub fn build(
        &self,
        whole: &str,
        numbered: &[String],
        named: &HashMap<String, String>,
        preserve_case: bool,
    ) -> String {
        if let [ReplacePiece::Static(value)] = self.pieces.as_slice() {
            return if preserve_case {
                replace_with_case_preserved(whole, value)
            } else {
                value.clone()
            };
        }
        let mut result = String::new();
        for piece in &self.pieces {
            match piece {
                ReplacePiece::Static(value) => result.push_str(value),
                ReplacePiece::Numbered(index, ops) => {
                    let group = if *index == 0 {
                        whole
                    } else {
                        numbered.get(*index).map_or("", String::as_str)
                    };
                    apply_case_ops(group, ops, &mut result);
                }
                ReplacePiece::Named(name, ops) => {
                    let group = named.get(name).map_or("", String::as_str);
                    apply_case_ops(group, ops, &mut result);
                }
            }
        }
        result
    }
}

fn apply_case_ops(group: &str, ops: &[char], result: &mut String) {
    let mut op_index = 0;
    for ch in group.chars() {
        let Some(&case_op) = ops.get(op_index) else {
            result.push(ch);
            continue;
        };
        match case_op {
            'U' => result.extend(ch.to_uppercase()),
            'L' => result.extend(ch.to_lowercase()),
            'u' => {
                result.extend(ch.to_uppercase());
                op_index += 1;
            }
            'l' => {
                result.extend(ch.to_lowercase());
                op_index += 1;
            }
            _ => result.push(ch),
        }
    }
}

/// `buildReplaceStringWithCasePreserved`：按匹配文本的整串/首字符大小写套用到替换串。
#[must_use]
pub fn replace_with_case_preserved(matched: &str, pattern: &str) -> String {
    if matched.is_empty() {
        return pattern.to_string();
    }
    let hyphens = same_pieces(matched, pattern, '-');
    let underscores = same_pieces(matched, pattern, '_');
    if hyphens != underscores {
        let separator = if hyphens { '-' } else { '_' };
        return pattern
            .split(separator)
            .zip(matched.split(separator))
            .map(|(part, matched)| replace_with_case_preserved(matched, part))
            .collect::<Vec<_>>()
            .join(&separator.to_string());
    }
    let Some(first) = matched.chars().next() else {
        return pattern.to_string();
    };
    if matched.to_uppercase() == matched {
        pattern.to_uppercase()
    } else if matched.to_lowercase() == matched {
        pattern.to_lowercase()
    } else if first.to_lowercase().ne(std::iter::once(first)) {
        let mut chars = pattern.chars();
        chars
            .next()
            .into_iter()
            .flat_map(char::to_uppercase)
            .chain(chars)
            .collect()
    } else if first.to_uppercase().ne(std::iter::once(first)) {
        let mut chars = pattern.chars();
        chars
            .next()
            .into_iter()
            .flat_map(char::to_lowercase)
            .chain(chars)
            .collect()
    } else {
        pattern.to_string()
    }
}

fn same_pieces(matched: &str, pattern: &str, separator: char) -> bool {
    matched.contains(separator)
        && pattern.contains(separator)
        && matched.split(separator).count() == pattern.split(separator).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_groups_escapes_and_case_ops() {
        let pattern = ReplacePattern::parse(r"$1-\U$2\n$$-$&-\l${name}");
        let mut named = HashMap::new();
        named.insert("name".to_string(), "WORD".to_string());
        let built = pattern.build(
            "whole",
            &[String::new(), "first".to_string(), "sec".to_string()],
            &named,
            false,
        );
        assert_eq!(built, "first-SEC\n$-whole-wORD");
    }

    #[test]
    fn preserves_case_of_matched_word() {
        assert_eq!(replace_with_case_preserved("foo", "bar"), "bar");
        assert_eq!(replace_with_case_preserved("FOO", "bar"), "BAR");
        assert_eq!(replace_with_case_preserved("Foo", "bar"), "Bar");
        assert_eq!(replace_with_case_preserved("fooBar", "bazQux"), "bazQux");
        assert_eq!(replace_with_case_preserved("FOO-bar", "one-two"), "ONE-two");
        assert_eq!(replace_with_case_preserved("foo-bar", "one_two"), "one_two");
    }
}
