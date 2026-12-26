//! 纯文本行内 URL 检测（移植自 rscode `link_computer.rs`，对应 VS Code
//! `editor/common/languages/linkComputer.ts`，MIT）。
//!
//! 列号与 rscode 一致：1 基、按 char 计数，`end_column` 为排他端。只做状态机扫描，
//! 不发起任何网络请求；是否打开链接由宿主决定。

#![allow(clippy::match_same_arms, clippy::similar_names)]

/// 一行内的一个链接。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub line_number: usize,
    pub start_column: usize,
    pub end_column: usize,
    pub url: String,
}

impl Link {
    /// 宿主打开前的最小协议白名单：仅 http / https。
    #[must_use]
    pub fn is_openable(&self) -> bool {
        let lower = self.url.to_ascii_lowercase();
        lower.starts_with("http://") || lower.starts_with("https://")
    }

    /// 0 基的 char 列范围，供编辑器选区/下划线匹配使用。
    #[must_use]
    pub fn char_range(&self) -> std::ops::Range<usize> {
        self.start_column.saturating_sub(1)..self.end_column.saturating_sub(1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Invalid,
    Start,
    H,
    Ht,
    Htt,
    Http,
    F,
    Fi,
    Fil,
    BeforeColon,
    AfterColon,
    AlmostThere,
    End,
    Accept,
}

fn next_state(state: State, ch: char) -> State {
    match (state, ch.to_ascii_lowercase()) {
        (State::Start, 'h') => State::H,
        (State::Start, 'f') => State::F,
        (State::H, 't') => State::Ht,
        (State::Ht, 't') => State::Htt,
        (State::Htt, 'p') => State::Http,
        (State::Http, 's') => State::BeforeColon,
        (State::Http, ':') => State::AfterColon,
        (State::F, 'i') => State::Fi,
        (State::Fi, 'l') => State::Fil,
        (State::Fil, 'e') => State::BeforeColon,
        (State::BeforeColon, ':') => State::AfterColon,
        (State::AfterColon, '/') => State::AlmostThere,
        (State::AlmostThere, '/') => State::End,
        _ => State::Invalid,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CharacterClass {
    None,
    ForceTermination,
    CannotEndIn,
}

fn classify(ch: char) -> CharacterClass {
    const FORCE_TERMINATION_CHARACTERS: &str =
        " \t<>'\"、。｡､，．：；‘〈「『〔（［｛｢｣｝］）〕』」〉’｀～…|";
    const CANNOT_END_WITH_CHARACTERS: &str = ".,;:";
    if FORCE_TERMINATION_CHARACTERS.contains(ch) {
        CharacterClass::ForceTermination
    } else if CANNOT_END_WITH_CHARACTERS.contains(ch) {
        CharacterClass::CannotEndIn
    } else {
        CharacterClass::None
    }
}

fn create_link(
    line: &[char],
    line_number: usize,
    link_begin_index: usize,
    link_end_index: usize,
) -> Link {
    let mut last_included_char_index = link_end_index.saturating_sub(1);
    while last_included_char_index > link_begin_index
        && classify(line[last_included_char_index]) == CharacterClass::CannotEndIn
    {
        last_included_char_index -= 1;
    }

    if link_begin_index > 0 && last_included_char_index >= link_begin_index {
        let before_link = line[link_begin_index - 1];
        let last_in_link = line[last_included_char_index];
        if matches!(
            (before_link, last_in_link),
            ('(', ')') | ('[', ']') | ('{', '}')
        ) && last_included_char_index > link_begin_index
        {
            last_included_char_index -= 1;
        }
    }

    Link {
        line_number,
        start_column: link_begin_index + 1,
        end_column: last_included_char_index + 2,
        url: line[link_begin_index..=last_included_char_index]
            .iter()
            .collect(),
    }
}

/// 扫描单行文本，返回其中所有 http / https / file 链接（1 基列号）。
#[must_use]
pub fn compute_links_in_line(line: &str, line_number: usize) -> Vec<Link> {
    let mut result = Vec::new();
    if !line.contains("://") {
        return result;
    }
    let line: Vec<char> = line.chars().collect();
    let mut link_begin_index = 0;
    let mut link_begin_ch = '\0';
    let mut state = State::Start;
    let mut has_open_parens = false;
    let mut has_open_square_bracket = false;
    let mut in_square_brackets = false;
    let mut has_open_curly_bracket = false;

    for (j, &ch) in line.iter().enumerate() {
        let mut reset_state_machine = false;

        if state == State::Accept {
            let ch_class = match ch {
                '(' => {
                    has_open_parens = true;
                    CharacterClass::None
                }
                ')' if has_open_parens => CharacterClass::None,
                ')' => CharacterClass::ForceTermination,
                '[' => {
                    in_square_brackets = true;
                    has_open_square_bracket = true;
                    CharacterClass::None
                }
                ']' => {
                    in_square_brackets = false;
                    if has_open_square_bracket {
                        CharacterClass::None
                    } else {
                        CharacterClass::ForceTermination
                    }
                }
                '{' => {
                    has_open_curly_bracket = true;
                    CharacterClass::None
                }
                '}' if has_open_curly_bracket => CharacterClass::None,
                '}' => CharacterClass::ForceTermination,
                '\'' | '"' | '`' if link_begin_ch == ch => CharacterClass::ForceTermination,
                '\'' | '"' | '`' if matches!(link_begin_ch, '\'' | '"' | '`') => {
                    CharacterClass::None
                }
                '\'' | '"' | '`' => CharacterClass::ForceTermination,
                '*' if link_begin_ch == '*' => CharacterClass::ForceTermination,
                '*' => CharacterClass::None,
                ' ' if in_square_brackets => CharacterClass::None,
                ' ' => CharacterClass::ForceTermination,
                _ => classify(ch),
            };
            if ch_class == CharacterClass::ForceTermination {
                result.push(create_link(&line, line_number, link_begin_index, j));
                reset_state_machine = true;
            }
        } else if state == State::End {
            let ch_class = if ch == '[' {
                has_open_square_bracket = true;
                CharacterClass::None
            } else {
                classify(ch)
            };
            if ch_class == CharacterClass::ForceTermination {
                reset_state_machine = true;
            } else {
                state = State::Accept;
            }
        } else {
            state = next_state(state, ch);
            if state == State::Invalid {
                reset_state_machine = true;
            }
        }

        if reset_state_machine {
            state = State::Start;
            has_open_parens = false;
            has_open_square_bracket = false;
            has_open_curly_bracket = false;
            link_begin_index = j + 1;
            link_begin_ch = ch;
        }
    }

    if state == State::Accept {
        result.push(create_link(
            &line,
            line_number,
            link_begin_index,
            line.len(),
        ));
    }
    result
}

/// 扫描多行文本（行号 1 基）。
#[must_use]
pub fn compute_links(lines: &[&str]) -> Vec<Link> {
    let mut links = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        links.extend(compute_links_in_line(line, index + 1));
    }
    links
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link_at(text: &str) -> Vec<Link> {
        compute_links_in_line(text, 1)
    }

    #[test]
    fn detects_http_and_https_and_strips_trailing_punctuation() {
        assert_eq!(
            link_at("see https://example.com/docs."),
            vec![Link {
                line_number: 1,
                start_column: 5,
                end_column: 29,
                url: "https://example.com/docs".to_string(),
            }]
        );
        assert_eq!(link_at("plain text without url"), Vec::new());
    }

    #[test]
    fn handles_wrapping_markdown_and_quotes() {
        assert_eq!(
            link_at("x = \"http://foo.bar\";"),
            vec![Link {
                line_number: 1,
                start_column: 6,
                end_column: 20,
                url: "http://foo.bar".to_string(),
            }]
        );
        assert_eq!(
            link_at("[docs](https://example.com/a_(b))"),
            vec![Link {
                line_number: 1,
                start_column: 8,
                end_column: 33,
                url: "https://example.com/a_(b)".to_string(),
            }]
        );
    }

    #[test]
    fn supports_ipv6_and_unicode_and_rejects_non_url_protocols() {
        assert_eq!(
            link_at("let x = \"http://[::1]:5000/connect/token\""),
            vec![Link {
                line_number: 1,
                start_column: 10,
                end_column: 41,
                url: "http://[::1]:5000/connect/token".to_string(),
            }]
        );
        assert_eq!(
            link_at("請參閱 http://go.microsoft.com/fwlink/?LinkId=761051。"),
            vec![Link {
                line_number: 1,
                start_column: 5,
                end_column: 50,
                url: "http://go.microsoft.com/fwlink/?LinkId=761051".to_string(),
            }]
        );
        assert_eq!(link_at("ssh://example.com"), Vec::new());
    }

    #[test]
    fn char_range_and_openable_whitelist() {
        let link = compute_links_in_line("go https://example.com now", 3)
            .into_iter()
            .next()
            .expect("link");
        assert_eq!(link.line_number, 3);
        assert_eq!(link.char_range(), 3..22);
        assert!(link.is_openable());
        assert!(
            !Link {
                url: "file:///tmp/x".to_string(),
                ..link
            }
            .is_openable()
        );
    }
}
