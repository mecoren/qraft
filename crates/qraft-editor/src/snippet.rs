//! 片段（snippet）展开与 tab stop 解析。
//!
//! 支持 `$1`、`${1}`、`${1:默认文本}`、`$0`、`${变量}`、`${变量:默认}`、
//! `${1|a,b|}` 选项、嵌套占位符与 `\$` / `\}` / `\\` 转义；未实现正则 transform。

#![allow(clippy::literal_string_with_formatting_args)]

use std::ops::Range;

#[path = "snippet_transform.rs"]
mod snippet_transform;
pub use snippet_transform::Transform;

/// 一次片段解析结果；范围单位为字符（char）下标。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnippetText {
    pub text: String,
    /// 首次插入后应选中的范围（第一个 tab stop）。
    pub selection: Range<usize>,
    /// 每个占位符的序号与字符范围（按序号排序，0 为最终位置）。
    pub stops: Vec<(u32, Range<usize>)>,
    /// 选项占位符的可选值。
    pub choices: Vec<(u32, Vec<String>)>,
    /// 占位符/变量的正则变换，按序号记录。
    pub transforms: Vec<(u32, Transform)>,
}

struct Parser<'a> {
    chars: Vec<char>,
    pos: usize,
    out: String,
    stops: Vec<(u32, Range<usize>)>,
    choices: Vec<(u32, Vec<String>)>,
    transforms: Vec<(u32, Transform)>,
    variable: &'a dyn Fn(&str) -> Option<String>,
}

impl<'a> Parser<'a> {
    fn new(template: &str, variable: &'a dyn Fn(&str) -> Option<String>) -> Self {
        Self {
            chars: template.chars().collect(),
            pos: 0,
            out: String::new(),
            stops: Vec::new(),
            choices: Vec::new(),
            transforms: Vec::new(),
            variable,
        }
    }

    fn char_len(&self) -> usize {
        self.out.chars().count()
    }

    fn parse_until(&mut self, terminator: Option<char>) -> String {
        let start = self.out.chars().count();
        while self.pos < self.chars.len() {
            let ch = self.chars[self.pos];
            if terminator == Some(ch) {
                self.pos += 1;
                break;
            }
            if ch == '\\'
                && let Some(next) = self.chars.get(self.pos + 1).copied()
                && matches!(next, '$' | '}' | '\\')
            {
                self.out.push(next);
                self.pos += 2;
                continue;
            }
            if ch == '$' {
                let before = self.pos;
                if self.parse_dollar() {
                    continue;
                }
                self.pos = before + 1;
                self.out.push('$');
                continue;
            }
            self.out.push(ch);
            self.pos += 1;
        }
        let text: String = self.out.chars().skip(start).collect();
        let _ = self.out.chars().count();
        text
    }

    /// 解析 `$` 开头的结构；成功返回 true。
    fn parse_dollar(&mut self) -> bool {
        let saved = self.pos;
        self.pos += 1;
        let braced = self.chars.get(self.pos) == Some(&'{');
        if braced {
            self.pos += 1;
        }
        let number_start = self.pos;
        while self.pos < self.chars.len() && self.chars[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        if self.pos > number_start {
            let index: u32 = self.chars[number_start..self.pos]
                .iter()
                .collect::<String>()
                .parse()
                .unwrap_or(0);
            let stop_start = self.char_len();
            if braced {
                match self.chars.get(self.pos).copied() {
                    Some(':') => {
                        self.pos += 1;
                        let _ = self.parse_until(Some('}'));
                    }
                    Some('|') => {
                        self.pos += 1;
                        let choices = self.parse_choices();
                        self.choices.push((index, choices.0));
                        if let Some(first) = choices.1 {
                            self.out.push_str(&first);
                        }
                    }
                    Some('}') => {
                        self.pos += 1;
                    }
                    Some('/') => {
                        self.pos += 1;
                        let Some(transform) = snippet_transform::parse(&self.chars, &mut self.pos)
                        else {
                            self.pos = saved;
                            return false;
                        };
                        self.transforms.push((index, transform));
                    }
                    _ => {
                        self.pos = saved;
                        return false;
                    }
                }
            }
            let stop_end = self.char_len();
            self.stops.push((index, stop_start..stop_end));
            return true;
        }

        // 具名变量：`$name` / `${name}` / `${name:default}`。
        let name_start = self.pos;
        while self.pos < self.chars.len()
            && (self.chars[self.pos].is_alphanumeric() || self.chars[self.pos] == '_')
        {
            self.pos += 1;
        }
        if self.pos == name_start {
            self.pos = saved;
            return false;
        }
        let name: String = self.chars[name_start..self.pos].iter().collect();
        if braced {
            match self.chars.get(self.pos).copied() {
                Some(':') => {
                    self.pos += 1;
                    let default_start = self.out.chars().count();
                    let _ = self.parse_until(Some('}'));
                    let default_text: String = self.out.chars().skip(default_start).collect();
                    self.replace_last(default_start, &name);
                    let _ = default_text;
                }
                Some('/') => {
                    self.pos += 1;
                    let Some(transform) = snippet_transform::parse(&self.chars, &mut self.pos)
                    else {
                        self.pos = saved;
                        return false;
                    };
                    let value = (self.variable)(&name).unwrap_or_default();
                    self.out.push_str(&transform.resolve(&value));
                    let end = self.out.chars().count();
                    self.stops.push((0, end..end));
                    self.transforms.push((0, transform));
                }
                Some('}') => {
                    self.pos += 1;
                    self.insert_variable(&name, "");
                }
                _ => {
                    self.pos = saved;
                    return false;
                }
            }
        } else {
            self.insert_variable(&name, "");
        }
        true
    }

    fn parse_choices(&mut self) -> (Vec<String>, Option<String>) {
        let mut raw = String::new();
        while self.pos < self.chars.len() && self.chars[self.pos] != '|' {
            raw.push(self.chars[self.pos]);
            self.pos += 1;
        }
        if self.chars.get(self.pos) == Some(&'|') {
            self.pos += 1;
        }
        if self.chars.get(self.pos) == Some(&'}') {
            self.pos += 1;
        }
        let values: Vec<String> = raw.split(',').map(str::to_string).collect();
        let first = values.first().cloned();
        (values, first)
    }

    fn insert_variable(&mut self, name: &str, default: &str) {
        if let Some(value) = (self.variable)(name) {
            self.out.push_str(&value);
        } else {
            self.out.push_str(default);
        }
    }

    /// 把刚写入的默认文本替换成变量值（没有值则保留默认）。
    fn replace_last(&mut self, default_start: usize, name: &str) {
        let Some(value) = (self.variable)(name) else {
            return;
        };
        let mut chars: Vec<char> = self.out.chars().collect();
        chars.truncate(default_start);
        chars.extend(value.chars());
        self.out = chars.into_iter().collect();
    }
}

/// 展开片段模板。
#[must_use]
pub fn expand(template: &str, variable: impl Fn(&str) -> Option<String>) -> SnippetText {
    let mut parser = Parser::new(template, &variable);
    let _ = parser.parse_until(None);
    parser
        .stops
        .sort_by_key(|(index, _)| if *index == 0 { u32::MAX } else { *index });
    let selection = parser
        .stops
        .iter()
        .find(|(index, _)| *index > 0)
        .or_else(|| parser.stops.iter().find(|(index, _)| *index == 0))
        .map_or_else(
            || {
                let end = parser.out.chars().count();
                end..end
            },
            |(_, range)| range.clone(),
        );
    SnippetText {
        text: parser.out,
        selection,
        stops: parser.stops,
        choices: parser.choices,
        transforms: parser.transforms,
    }
}

/// 片段的 tab stop 会话：按序号前进/后退，终点后返回 `None`。
#[derive(Clone, Debug, Default)]
pub struct SnippetSession {
    stops: Vec<(u32, Range<usize>)>,
    current: Option<usize>,
}

impl SnippetSession {
    /// 以展开结果构造会话，`base_offset` 是片段插入点在文档中的字符偏移。
    #[must_use]
    pub fn new(snippet: &SnippetText, base_offset: usize) -> Self {
        let stops = snippet
            .stops
            .iter()
            .filter(|(index, _)| *index > 0)
            .map(|(index, range)| (*index, base_offset + range.start..base_offset + range.end))
            .collect();
        Self {
            stops,
            current: None,
        }
    }

    /// 下一个 tab stop（按序号升序）；没有更多时返回 `None`。
    pub fn next_stop(&mut self) -> Option<Range<usize>> {
        let next = self.current.map_or(0, |index| index + 1);
        if next >= self.stops.len() {
            self.current = None;
            return None;
        }
        self.current = Some(next);
        Some(self.stops[next].1.clone())
    }

    /// 上一个 tab stop。
    pub fn previous_stop(&mut self) -> Option<Range<usize>> {
        let previous = match self.current {
            Some(0) => {
                self.current = None;
                return None;
            }
            Some(index) => index - 1,
            None => self.stops.len().checked_sub(1)?,
        };
        self.current = Some(previous);
        Some(self.stops[previous].1.clone())
    }

    #[must_use]
    pub fn stops(&self) -> &[(u32, Range<usize>)] {
        &self.stops
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expand_with(template: &str, vars: &[(&str, &str)]) -> SnippetText {
        let vars: Vec<(String, String)> = vars
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect();
        expand(template, move |name| {
            vars.iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        })
    }

    #[test]
    fn expands_tab_stops_defaults_and_selection() {
        let snippet = expand_with("fn ${1:name}(${2:x}) {\n\t$0\n}", &[]);
        assert_eq!(snippet.text, "fn name(x) {\n\t\n}");
        assert_eq!(snippet.selection, 3..7);
        assert_eq!(snippet.stops.len(), 3);
        assert_eq!(snippet.stops[0].1, 3..7);
        assert_eq!(snippet.stops[1].1, 8..9);
    }

    #[test]
    fn resolves_variables_and_escapes() {
        let snippet = expand_with(
            "let ${name} = \\$1; ${other:fallback}",
            &[("name", "value")],
        );
        assert_eq!(snippet.text, "let value = $1; fallback");
    }

    #[test]
    fn choices_insert_first_option() {
        let snippet = expand_with("${1|public,private|}", &[]);
        assert_eq!(snippet.text, "public");
        assert_eq!(
            snippet.choices,
            vec![(1, vec!["public".into(), "private".into()])]
        );
    }

    #[test]
    fn session_walks_stops_forward_and_back() {
        let snippet = expand_with("${1:a} ${2:b}", &[]);
        let mut session = SnippetSession::new(&snippet, 10);
        assert_eq!(session.next_stop(), Some(10..11));
        assert_eq!(session.next_stop(), Some(12..13));
        assert_eq!(session.next_stop(), None);
        assert_eq!(session.previous_stop(), Some(12..13));
        assert_eq!(session.previous_stop(), Some(10..11));
        assert_eq!(session.previous_stop(), None);
    }

    #[test]
    fn variable_transform_resolves_at_expansion() {
        let snippet = expand_with(
            "${TM_FILENAME/(.*)\\.rs$/${1:/upcase}/}",
            &[("TM_FILENAME", "app.rs")],
        );
        assert_eq!(snippet.text, "APP");
        assert_eq!(snippet.transforms.len(), 1);
    }
}
