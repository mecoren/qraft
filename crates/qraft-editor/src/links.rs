//! 纯文本行内链接检测（移植自 rscode `link_computer.rs`，对应 VS Code
//! `editor/common/languages/linkComputer.ts`，MIT）。
//!
//! 列号与 rscode 一致：1 基、按 char 计数，`end_column` 为排他端。只做状态机扫描，
//! 不发起任何网络请求；是否打开链接由宿主决定。除 rscode 的 http/https/file 外，
//! 额外识别裸邮箱与 `mailto:`（由宿主白名单二次校验）。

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
    /// 宿主打开前的最小协议白名单：http / https 与合法邮箱（裸邮箱或 `mailto:`）。
    #[must_use]
    pub fn is_openable(&self) -> bool {
        self.open_target().is_some()
    }

    /// 交由系统 shell 打开的目标：http(s) 原样返回，邮箱规范化为 `mailto:`。
    #[must_use]
    pub fn open_target(&self) -> Option<String> {
        let lower = self.url.to_ascii_lowercase();
        if lower.starts_with("http://") || lower.starts_with("https://") {
            return Some(self.url.clone());
        }
        if let Some(address) = mailto_address(&self.url) {
            return Some(format!("mailto:{address}"));
        }
        is_valid_email(&self.url).then(|| format!("mailto:{}", self.url))
    }

    /// 0 基的 char 列范围，供编辑器选区/下划线匹配使用。
    #[must_use]
    pub fn char_range(&self) -> std::ops::Range<usize> {
        self.start_column.saturating_sub(1)..self.end_column.saturating_sub(1)
    }
}

/// 解析 `mailto:` 后的邮箱地址；前缀大小写不敏感，其余部分必须通过邮箱校验。
#[must_use]
pub fn mailto_address(url: &str) -> Option<&str> {
    let prefix = url.get(..7)?;
    if !prefix.eq_ignore_ascii_case("mailto:") {
        return None;
    }
    let address = &url[7..];
    is_valid_email(address).then_some(address)
}

/// 是否为合法的 `mailto:` 目标（宿主外部链接白名单使用）。
#[must_use]
pub fn is_valid_mailto(url: &str) -> bool {
    mailto_address(url).is_some()
}

/// 轻量邮箱校验：ASCII 本地部分 + 点分域名，要求字母 TLD（≥2 字符）。
#[must_use]
pub fn is_valid_email(email: &str) -> bool {
    if email.is_empty()
        || email.len() > 254
        || email
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control())
    {
        return false;
    }
    let Some((local, domain)) = email.rsplit_once('@') else {
        return false;
    };
    if local.is_empty()
        || local.len() > 64
        || local.starts_with('.')
        || local.ends_with('.')
        || local.contains("..")
        || !local
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '%' | '+' | '-'))
    {
        return false;
    }
    if domain.is_empty() || domain.len() > 253 || !domain.contains('.') {
        return false;
    }
    if !domain.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '-')
    }) {
        return false;
    }
    let Some(tld) = domain.rsplit('.').next() else {
        return false;
    };
    tld.len() >= 2 && tld.chars().all(|ch| ch.is_ascii_alphabetic())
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

/// 扫描单行文本，返回其中所有 http / https / file / 邮箱 / `mailto:` 链接（1 基列号）。
#[must_use]
pub fn compute_links_in_line(line: &str, line_number: usize) -> Vec<Link> {
    let mut links = compute_url_links_in_line(line, line_number);
    if line.contains('@') {
        let chars: Vec<char> = line.chars().collect();
        links.extend(compute_email_links_in_line(&chars, line_number, &links));
    }
    links
}

/// 扫描 http / https / file URL（rscode 状态机原样移植）。
fn compute_url_links_in_line(line: &str, line_number: usize) -> Vec<Link> {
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

fn is_email_local_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '%' | '+' | '-')
}

/// 邮箱起始字符前的边界：避免从路径/URL/更长单词中间截出邮箱。
fn is_forbidden_email_prefix(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '%' | '+' | '-' | '@' | '/' | ':' | '\\')
}

fn starts_with_mailto(chars: &[char], start: usize) -> bool {
    const PREFIX: [char; 7] = ['m', 'a', 'i', 'l', 't', 'o', ':'];
    chars.get(start..start + PREFIX.len()).is_some_and(|slice| {
        slice
            .iter()
            .zip(PREFIX)
            .all(|(actual, expected)| actual.eq_ignore_ascii_case(&expected))
    })
}

/// 从 `start` 解析一个裸邮箱，返回排他字符下标；去掉域名尾部的句末点号。
fn email_end_at(chars: &[char], start: usize) -> Option<usize> {
    let len = chars.len();
    if start >= len || !is_email_local_char(chars[start]) {
        return None;
    }
    let mut index = start;
    while index < len && is_email_local_char(chars[index]) {
        index += 1;
    }
    if index >= len || chars[index] != '@' {
        return None;
    }
    index += 1;
    let domain_start = index;
    while index < len && (chars[index].is_ascii_alphanumeric() || matches!(chars[index], '-' | '.'))
    {
        index += 1;
    }
    let mut end = index;
    while end > domain_start && chars[end - 1] == '.' {
        end -= 1;
    }
    if end == domain_start {
        return None;
    }
    let email: String = chars[start..end].iter().collect();
    if !is_valid_email(&email) {
        return None;
    }
    if chars
        .get(end)
        .is_some_and(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '@' | '-'))
    {
        return None;
    }
    Some(end)
}

fn overlaps_link(links: &[Link], start: usize, end: usize) -> bool {
    links.iter().any(|link| {
        let link_start = link.start_column.saturating_sub(1);
        let link_end = link.end_column.saturating_sub(1);
        start < link_end && end > link_start
    })
}

/// 扫描裸邮箱与 `mailto:`；与已识别的 URL 区间重叠时跳过。
fn compute_email_links_in_line(chars: &[char], line_number: usize, existing: &[Link]) -> Vec<Link> {
    let mut links = Vec::new();
    let len = chars.len();
    let mut index = 0;
    while index < len {
        let mailto = chars[index].eq_ignore_ascii_case(&'m')
            && starts_with_mailto(chars, index)
            && !(index > 0 && is_forbidden_email_prefix(chars[index - 1]));
        if mailto && let Some(end) = email_end_at(chars, index + 7) {
            if !overlaps_link(existing, index, end) && !overlaps_link(&links, index, end) {
                links.push(Link {
                    line_number,
                    start_column: index + 1,
                    end_column: end + 1,
                    url: chars[index..end].iter().collect(),
                });
            }
            index = end;
            continue;
        }
        if chars[index] == '@' {
            let mut start = index;
            while start > 0 && is_email_local_char(chars[start - 1]) {
                start -= 1;
            }
            if start < index
                && !(start > 0 && is_forbidden_email_prefix(chars[start - 1]))
                && let Some(end) = email_end_at(chars, start)
                && end > index
                && !overlaps_link(existing, start, end)
                && !overlaps_link(&links, start, end)
            {
                links.push(Link {
                    line_number,
                    start_column: start + 1,
                    end_column: end + 1,
                    url: chars[start..end].iter().collect(),
                });
                index = end;
                continue;
            }
        }
        index += 1;
    }
    links.sort_by_key(|link| link.start_column);
    links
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

    #[test]
    fn detects_bare_and_mailto_emails_and_strips_punctuation() {
        let links = link_at("contact ada@example.com, or mailto:Dev@example.org.");
        assert_eq!(
            links
                .iter()
                .map(|link| link.url.as_str())
                .collect::<Vec<_>>(),
            vec!["ada@example.com", "mailto:Dev@example.org"]
        );
        assert_eq!(links[0].char_range(), 8..23);
        assert_eq!(links[1].char_range(), 28..50);
        assert_eq!(
            links[0].open_target().as_deref(),
            Some("mailto:ada@example.com")
        );
        assert_eq!(
            links[1].open_target().as_deref(),
            Some("mailto:Dev@example.org")
        );
        assert!(links.iter().all(Link::is_openable));
        assert_eq!(link_at("(dev+tag@sub.example.co.uk).").len(), 1);
        assert_eq!(
            link_at("(dev+tag@sub.example.co.uk).")[0].url,
            "dev+tag@sub.example.co.uk"
        );
    }

    #[test]
    fn url_embedded_at_sign_does_not_duplicate_email_link() {
        let links = link_at("https://user@example.com/path and ops@example.com");
        assert_eq!(
            links
                .iter()
                .map(|link| link.url.as_str())
                .collect::<Vec<_>>(),
            vec!["https://user@example.com/path", "ops@example.com"]
        );
        assert_eq!(
            links[0].open_target().as_deref(),
            Some("https://user@example.com/path")
        );
    }

    #[test]
    fn rejects_malformed_emails_and_unknown_schemes() {
        for text in [
            "a@b",
            "@example.com",
            "a@@b.com",
            "user@-bad.com",
            "user@example..com",
            "user@example.c",
            "ssh://user@example.com",
            "mailto:not-an-email",
            "file:///tmp/x@y.com",
        ] {
            assert!(
                link_at(text).iter().all(|link| !link.is_openable()),
                "unexpected openable link in {text:?}"
            );
        }
        assert!(is_valid_mailto("MAILTO:ada@example.com"));
        assert!(!is_valid_mailto("mailto:ada@example.com?subject=x"));
        assert_eq!(
            mailto_address("MailTo:ada@example.com"),
            Some("ada@example.com")
        );
    }
}
