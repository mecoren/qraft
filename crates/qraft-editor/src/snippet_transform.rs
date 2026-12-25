#![allow(clippy::expect_used, clippy::missing_panics_doc)]
//! 片段变换 `${1/regex/format/options}`（`snippetParser.ts` 的 `Transform` / `FormatString`）。

use std::sync::LazyLock;

use regex::Regex;

/// 解析后的片段变换。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transform {
    source: String,
    ignore_case: bool,
    global: bool,
    format: Vec<Format>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Format {
    Text(String),
    Group {
        index: usize,
        shorthand: Option<String>,
        if_value: Option<String>,
        else_value: Option<String>,
    },
}

/// 解析 `/` 之后的 `regex/format/options}`；失败返回 `None`。
pub fn parse(chars: &[char], position: &mut usize) -> Option<Transform> {
    let mut source = String::new();
    loop {
        match *chars.get(*position)? {
            '/' => break,
            '\\' if chars.get(*position + 1) == Some(&'/') => {
                source.push('/');
                *position += 1;
            }
            c => source.push(c),
        }
        *position += 1;
    }
    *position += 1;
    let mut format = Vec::new();
    loop {
        match *chars.get(*position)? {
            '/' => break,
            '\\' => match chars.get(*position + 1) {
                Some(&next @ ('\\' | '/')) => {
                    format.push(Format::Text(next.to_string()));
                    *position += 1;
                }
                _ => format.push(Format::Text("\\".into())),
            },
            '$' => match parse_group(chars, position) {
                Some(group) => {
                    format.push(group);
                    continue;
                }
                None => format.push(Format::Text("$".into())),
            },
            c => format.push(Format::Text(c.to_string())),
        }
        *position += 1;
    }
    *position += 1;
    let mut options = String::new();
    loop {
        match *chars.get(*position)? {
            '}' => break,
            c => options.push(c),
        }
        *position += 1;
    }
    *position += 1;
    let transform = Transform {
        source,
        ignore_case: options.contains('i'),
        global: options.contains('g'),
        format,
    };
    transform.regex().is_some().then_some(transform)
}

fn parse_group(chars: &[char], position: &mut usize) -> Option<Format> {
    let start = *position;
    if let Some(group) = parse_group_inner(chars, position) {
        Some(group)
    } else {
        *position = start;
        None
    }
}

fn parse_group_inner(chars: &[char], position: &mut usize) -> Option<Format> {
    *position += 1;
    let braced = chars.get(*position) == Some(&'{');
    if braced {
        *position += 1;
    }
    let digits = take_while(chars, position, |c| c.is_ascii_digit());
    let index: usize = digits.parse().ok()?;
    let group = |shorthand, if_value, else_value| {
        Some(Format::Group {
            index,
            shorthand,
            if_value,
            else_value,
        })
    };
    if !braced {
        return group(None, None, None);
    }
    match chars.get(*position)? {
        '}' => {
            *position += 1;
            return group(None, None, None);
        }
        ':' => *position += 1,
        _ => return None,
    }
    match chars.get(*position)? {
        '/' => {
            *position += 1;
            let name = take_while(chars, position, |c| c == '_' || c.is_ascii_alphanumeric());
            if name.is_empty() || chars.get(*position) != Some(&'}') {
                return None;
            }
            *position += 1;
            group(Some(name), None, None)
        }
        '+' => {
            *position += 1;
            group(None, Some(until(chars, position, '}')?), None)
        }
        '-' => {
            *position += 1;
            group(None, None, Some(until(chars, position, '}')?))
        }
        '?' => {
            *position += 1;
            let if_value = until(chars, position, ':')?;
            group(None, Some(if_value), Some(until(chars, position, '}')?))
        }
        _ => group(None, None, Some(until(chars, position, '}')?)),
    }
}

fn until(chars: &[char], position: &mut usize, stop: char) -> Option<String> {
    let mut value = String::new();
    loop {
        match *chars.get(*position)? {
            c if c == stop => break,
            '\\' if matches!(chars.get(*position + 1), Some('$' | '}' | '\\')) => {
                value.push(chars[*position + 1]);
                *position += 1;
            }
            '\\' => {
                value.push('\\');
                if let Some(&next) = chars.get(*position + 1) {
                    value.push(next);
                    *position += 1;
                }
            }
            c => value.push(c),
        }
        *position += 1;
    }
    *position += 1;
    (!value.is_empty()).then_some(value)
}

fn take_while(chars: &[char], position: &mut usize, accept: impl Fn(char) -> bool) -> String {
    let start = *position;
    while chars.get(*position).is_some_and(|c| accept(*c)) {
        *position += 1;
    }
    chars[start..*position].iter().collect()
}

impl Transform {
    fn regex(&self) -> Option<Regex> {
        regex::RegexBuilder::new(&self.source)
            .case_insensitive(self.ignore_case)
            .build()
            .ok()
    }

    /// `Transform.resolve`：按 `g` 决定替换首个还是全部匹配；无匹配时执行 else 分支。
    #[must_use]
    pub fn resolve(&self, value: &str) -> String {
        let Some(regex) = self.regex() else {
            return value.to_string();
        };
        let mut result = String::new();
        let mut last = 0;
        let mut matched = false;
        for captures in regex.captures_iter(value) {
            let Some(found) = captures.get(0) else {
                continue;
            };
            matched = true;
            result.push_str(&value[last..found.start()]);
            let groups: Vec<&str> = (0..captures.len())
                .map(|index| captures.get(index).map_or("", |m| m.as_str()))
                .collect();
            result.push_str(&self.replace(&groups));
            last = found.end();
            if !self.global {
                break;
            }
        }
        result.push_str(&value[last..]);
        let has_else = self.format.iter().any(|format| {
            matches!(
                format,
                Format::Group {
                    else_value: Some(_),
                    ..
                }
            )
        });
        if !matched && has_else {
            return self.replace(&[]);
        }
        result
    }

    fn replace(&self, groups: &[&str]) -> String {
        let mut result = String::new();
        for format in &self.format {
            match format {
                Format::Text(text) => result.push_str(text),
                Format::Group {
                    index,
                    shorthand,
                    if_value,
                    else_value,
                } => {
                    let value = groups.get(*index).copied().unwrap_or_default();
                    result.push_str(&resolve_format(
                        value,
                        shorthand.as_deref(),
                        if_value.as_deref(),
                        else_value.as_deref(),
                    ));
                }
            }
        }
        result
    }
}

/// `FormatString.resolve`。
fn resolve_format(
    value: &str,
    shorthand: Option<&str>,
    if_value: Option<&str>,
    else_value: Option<&str>,
) -> String {
    match (shorthand, if_value, else_value) {
        (Some(_), _, _) if value.is_empty() => String::new(),
        (Some("upcase"), _, _) => value.to_uppercase(),
        (Some("downcase"), _, _) => value.to_lowercase(),
        (Some("capitalize"), _, _) => capitalize(value),
        (Some("pascalcase"), _, _) => transform_words(value, true),
        (Some("camelcase"), _, _) => {
            let pascal = transform_words(value, true);
            let mut chars = pascal.chars();
            chars.next().map_or(String::new(), |first| {
                first.to_lowercase().chain(chars).collect()
            })
        }
        (Some("kebabcase"), _, _) => kebab_case(value),
        (Some("snakecase"), _, _) => snake_case(value),
        (_, Some(if_value), _) if !value.is_empty() => if_value.to_owned(),
        (_, _, Some(else_value)) if value.is_empty() => else_value.to_owned(),
        _ => value.to_owned(),
    }
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or(String::new(), |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

fn transform_words(value: &str, _pascal: bool) -> String {
    let mut result = String::new();
    for word in value
        .split(|c: char| !(c.is_alphanumeric()))
        .filter(|word| !word.is_empty())
    {
        result.push_str(&capitalize(word));
    }
    result
}

fn kebab_case(value: &str) -> String {
    let split = split_camel(value);
    let words: Vec<String> = split
        .split(|c: char| c.is_whitespace() || c == '_' || c == '-')
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    if words.is_empty() {
        value.to_owned()
    } else {
        words.join("-")
    }
}

fn snake_case(value: &str) -> String {
    LazyLock::force(&SNAKE_BOUNDARY)
        .replace_all(value, "${1}_${2}")
        .to_lowercase()
        .split(|c: char| c.is_whitespace() || c == '-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("_")
}

static SNAKE_BOUNDARY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\p{Ll})(\p{Lu})").expect("valid"));

/// 在 camelCase 边界与缩略词边界插入 `-`。
fn split_camel(value: &str) -> String {
    let lower_upper = Regex::new(r"(\p{Ll}|\p{N})(\p{Lu})").expect("valid");
    let acronym = Regex::new(r"(\p{Lu})(\p{Lu}\p{Ll})").expect("valid");
    let split = lower_upper.replace_all(value, "${1}-${2}");
    acronym.replace_all(&split, "${1}-${2}").into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transform(text: &str) -> Transform {
        let chars: Vec<char> = text.chars().collect();
        let mut position = 0;
        let transform = parse(&chars, &mut position).expect("parses");
        assert_eq!(position, chars.len());
        transform
    }

    #[test]
    fn format_strings_resolve_like_upstream() {
        assert_eq!(transform("(.*)/${1:/upcase}/}").resolve("foo"), "FOO");
        assert_eq!(transform("(.*)/${1:/downcase}/}").resolve("FOO"), "foo");
        assert_eq!(transform("(.*)/${1:/capitalize}/}").resolve("bar"), "Bar");
        assert_eq!(
            transform("(.*)/${1:/pascalcase}/}").resolve("bar-foo"),
            "BarFoo"
        );
        assert_eq!(
            transform("(.*)/${1:/camelcase}/}").resolve("bar-foo"),
            "barFoo"
        );
        assert_eq!(
            transform("(.*)/${1:/kebabcase}/}").resolve("barFooBaz"),
            "bar-foo-baz"
        );
        assert_eq!(
            transform("(.*)/${1:/kebabcase}/}").resolve("XMLHttpRequest"),
            "xml-http-request"
        );
        assert_eq!(
            transform("(.*)/${1:/snakecase}/}").resolve("barFoo baz"),
            "bar_foo_baz"
        );
        assert_eq!(transform("(.*)/${1:+yes}/}").resolve("x"), "yes");
        assert_eq!(transform("(.*)/${1:?yes:no}/}").resolve(""), "no");
        assert_eq!(transform("(x)?/${1:-else}/}").resolve(""), "else");
    }

    #[test]
    fn regex_replaces_first_match_or_all_with_g() {
        assert_eq!(transform("a/b/}").resolve("aaa"), "baa");
        assert_eq!(transform("a/b/g}").resolve("aaa"), "bbb");
        assert_eq!(transform("A/b/gi}").resolve("aXa"), "bXb");
        assert_eq!(transform(r"\//\\/g}").resolve("a/b"), r"a\b");
        assert_eq!(
            transform(r"(.*)\..+$/$1/}").resolve("main.test.ts"),
            "main.test"
        );
        let chars: Vec<char> = "(/x/}".chars().collect();
        assert_eq!(parse(&chars, &mut 0), None);
    }
}
