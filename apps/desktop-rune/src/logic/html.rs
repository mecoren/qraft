//! Markdown 预览的内联 HTML 白名单转换。
//!
//! Tauri 版用 `DOMPurify` sanitize 后在 `WebView` 渲染任意 HTML；rune 壳没有 `WebView`，
//! 不能安全渲染任意 HTML。这里把常见的、无脚本的内联标签转换为等价 Markdown，
//! 其余标签只保留内部文本；`script/style/iframe/object/embed` 连同内容整段丢弃。
//! 围栏代码与行内代码原样保留（不会被当成标签解析）。

use std::fmt::Write as _;

/// 把 Markdown 源码里的内联 HTML 转换为 Markdown 等价语法。
pub fn inline_html_to_markdown(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut fence: Option<&'static str> = None;
    for line in source.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if let Some(marker) = fence {
            out.push_str(line);
            if trimmed.starts_with(marker) {
                fence = None;
            }
        } else if trimmed.starts_with("```") {
            fence = Some("```");
            out.push_str(line);
        } else if trimmed.starts_with("~~~") {
            fence = Some("~~~");
            out.push_str(line);
        } else {
            out.push_str(&convert_inline(line));
        }
    }
    out
}

/// 单行（不含围栏代码）的内联转换状态。
#[derive(Default)]
struct State {
    links: Vec<Option<String>>,
    /// 列表栈：`(ordered, counter, depth)`。
    lists: Vec<(bool, usize, usize)>,
}

fn convert_inline(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut state = State::default();
    let mut out = String::with_capacity(line.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'`' => {
                let run = count_run(bytes, index, b'`');
                let ticks = &line[index..index + run];
                if let Some(close) = line[index + run..].find(ticks) {
                    let end = index + run + close + run;
                    out.push_str(&line[index..end]);
                    index = end;
                } else {
                    out.push_str(ticks);
                    index += run;
                }
            }
            b'<' => {
                if line[index..].starts_with("<!--") {
                    index = line[index..]
                        .find("-->")
                        .map_or(bytes.len(), |at| index + at + 3);
                    continue;
                }
                let Some(end) = find_tag_end(line, index) else {
                    out.push('<');
                    index += 1;
                    continue;
                };
                let tag_text = &line[index + 1..end];
                let (name, closing, body) = parse_tag(tag_text);
                let lower = name.to_ascii_lowercase();
                if matches!(
                    lower.as_str(),
                    "script" | "style" | "iframe" | "object" | "embed" | "template"
                ) {
                    // 危险标签整段丢弃（含内容）；单行内的闭合标签也要跳过。
                    index = skip_void_block(line, end + 1, &lower);
                    continue;
                }
                if lower == "pre" && !closing {
                    if let Some(close_at) = find_closing(line, end + 1, "pre") {
                        out.push_str("\n\n```\n");
                        out.push_str(line[end + 1..close_at].trim_end_matches('\n'));
                        out.push_str("\n```\n\n");
                        index = close_at + "</pre>".len();
                        continue;
                    }
                }
                if lower == "code" && !closing {
                    if let Some(close_at) = find_closing(line, end + 1, "code") {
                        let inner = &line[end + 1..close_at];
                        let ticks = if inner.contains('`') { "``" } else { "`" };
                        out.push_str(ticks);
                        out.push_str(inner);
                        out.push_str(ticks);
                        index = close_at + "</code>".len();
                        continue;
                    }
                }
                apply_tag(&mut out, &mut state, &lower, closing, body);
                index = end + 1;
            }
            _ => {
                let ch = line[index..].chars().next().unwrap_or(' ');
                out.push(ch);
                index += ch.len_utf8();
            }
        }
    }
    out
}

fn count_run(bytes: &[u8], start: usize, byte: u8) -> usize {
    bytes[start..]
        .iter()
        .take_while(|candidate| **candidate == byte)
        .count()
}

/// 找标签结束的 `>`，跳过引号内内容。
fn find_tag_end(line: &str, start: usize) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut quote: Option<u8> = None;
    let mut index = start + 1;
    while index < bytes.len() {
        match bytes[index] {
            b'"' | b'\'' if quote.is_none() => quote = Some(bytes[index]),
            b'"' | b'\'' if quote == Some(bytes[index]) => quote = None,
            b'>' if quote.is_none() => return Some(index),
            _ => {}
        }
        index += 1;
    }
    None
}

/// 拆分标签：`(name, closing, 属性文本)`。
fn parse_tag(text: &str) -> (String, bool, &str) {
    let trimmed = text.trim();
    let (closing, rest) = trimmed
        .strip_prefix('/')
        .map_or((false, trimmed), |rest| (true, rest));
    let name_end = rest
        .find(|ch: char| ch.is_whitespace() || ch == '/')
        .unwrap_or(rest.len());
    (rest[..name_end].to_string(), closing, &rest[name_end..])
}

fn find_closing(line: &str, from: usize, name: &str) -> Option<usize> {
    let needle = format!("</{name}");
    let lower = line[from..].to_ascii_lowercase();
    lower.find(&needle).map(|at| from + at)
}

fn skip_void_block(line: &str, from: usize, name: &str) -> usize {
    find_closing(line, from, name)
        .and_then(|at| line[at..].find('>').map(|end| at + end + 1))
        .unwrap_or(line.len())
}

fn apply_tag(out: &mut String, state: &mut State, name: &str, closing: bool, body: &str) {
    match (name, closing) {
        ("br", false) => out.push_str("  \n"),
        ("hr", false) => out.push_str("\n\n---\n\n"),
        ("b" | "strong", _) => out.push_str("**"),
        ("i" | "em", _) => out.push('*'),
        ("del" | "s" | "strike", _) => out.push_str("~~"),
        ("h1" | "h2" | "h3" | "h4" | "h5" | "h6", false) => {
            let level = name.as_bytes()[1] - b'0';
            out.push_str("\n\n");
            out.push_str(&"#".repeat(usize::from(level)));
            out.push(' ');
        }
        ("blockquote", false) => out.push_str("\n\n> "),
        ("h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p" | "div" | "blockquote", _) => {
            out.push_str("\n\n");
        }
        ("ul", false) => {
            state.lists.push((false, 0, state.lists.len()));
            out.push_str("\n\n");
        }
        ("ol", false) => {
            state.lists.push((true, 0, state.lists.len()));
            out.push_str("\n\n");
        }
        ("ul" | "ol", true) => {
            state.lists.pop();
            out.push_str("\n\n");
        }
        ("li", false) => {
            let indent = "  ".repeat(state.lists.len().saturating_sub(1));
            if let Some((ordered, counter, _)) = state.lists.last_mut() {
                if *ordered {
                    *counter += 1;
                    let _ = write!(out, "\n{indent}{counter}. ");
                } else {
                    let _ = write!(out, "\n{indent}- ");
                }
            } else {
                out.push_str("\n- ");
            }
        }
        ("a", false) => {
            let href = attribute(body, "href").and_then(|url| safe_url(&url));
            state.links.push(href.clone());
            if href.is_some() {
                out.push('[');
            }
        }
        ("a", true) => {
            if let Some(Some(href)) = state.links.pop() {
                out.push_str("](");
                out.push_str(&href);
                out.push(')');
            }
        }
        ("img", false) => {
            let src = attribute(body, "src").and_then(|url| safe_url(&url));
            let alt = attribute(body, "alt").unwrap_or_default();
            if let Some(src) = src {
                out.push_str("![");
                out.push_str(alt.trim());
                out.push_str("](");
                out.push_str(&src);
                out.push(')');
            }
        }
        // 其余标签只保留文本内容。
        _ => {}
    }
}

/// 取属性值（`name="value"` / `name='value'` / `name=value`）。
fn attribute(body: &str, name: &str) -> Option<String> {
    let lower = body.to_ascii_lowercase();
    let mut from = 0;
    while let Some(at) = lower[from..].find(name) {
        let start = from + at;
        let after = start + name.len();
        if lower[after..].trim_start().starts_with('=') {
            let mut index = after + lower[after..].find('=')? + 1;
            while index < body.len() && body.as_bytes()[index].is_ascii_whitespace() {
                index += 1;
            }
            let quote = body
                .as_bytes()
                .get(index)
                .copied()
                .filter(|c| *c == b'"' || *c == b'\'');
            if let Some(quote) = quote {
                let value_start = index + 1;
                let end = body[value_start..].find(char::from(quote))?;
                return Some(body[value_start..value_start + end].to_string());
            }
            let end = body[index..]
                .find(|ch: char| ch.is_whitespace())
                .unwrap_or(body.len() - index);
            return Some(body[index..index + end].to_string());
        }
        from = after;
    }
    None
}

/// URL 白名单：拒绝脚本/本地协议，允许 http(s)、mailto、相对路径与锚点。
fn safe_url(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let blocked = ["javascript:", "vbscript:", "data:", "file:"];
    if blocked.iter().any(|prefix| lower.starts_with(prefix)) {
        return None;
    }
    Some(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_common_inline_tags() {
        assert_eq!(
            inline_html_to_markdown("a <b>bold</b> and <i>it</i>"),
            "a **bold** and *it*"
        );
        assert_eq!(inline_html_to_markdown("line<br>break"), "line  \nbreak");
        assert_eq!(
            inline_html_to_markdown("<a href=\"https://qraft.dev\">site</a>"),
            "[site](https://qraft.dev)"
        );
        assert_eq!(
            inline_html_to_markdown("<img src=\"/a.png\" alt=\"logo\">"),
            "![logo](/a.png)"
        );
        assert_eq!(inline_html_to_markdown("<code>a < b</code>"), "`a < b`");
    }

    #[test]
    fn converts_blocks_and_lists() {
        assert_eq!(
            inline_html_to_markdown("<h2>Title</h2>"),
            "\n\n## Title\n\n"
        );
        assert_eq!(
            inline_html_to_markdown("<ul><li>one</li><li>two</li></ul>"),
            "\n\n\n- one\n- two\n\n"
        );
        assert_eq!(
            inline_html_to_markdown("<ol><li>first</li><li>second</li></ol>"),
            "\n\n\n1. first\n2. second\n\n"
        );
    }

    #[test]
    fn drops_dangerous_blocks_and_urls() {
        let out = inline_html_to_markdown(
            "keep<script>alert(1)</script><a href=\"javascript:alert(1)\">x</a>",
        );
        assert_eq!(out, "keepx", "script content and unsafe href removed");
        let out = inline_html_to_markdown("<iframe src=\"//e\">fallback</iframe>after");
        assert_eq!(out, "after");
        let out = inline_html_to_markdown("<a href=\"data:text/html,x\">x</a>");
        assert_eq!(out, "x");
    }

    #[test]
    fn respects_code_fences_and_inline_code() {
        let source = "```html\n<b>keep</b>\n```\n<b>convert</b> `x <b>`";
        let out = inline_html_to_markdown(source);
        assert!(out.contains("<b>keep</b>"), "{out}");
        assert!(out.contains("**convert**"), "{out}");
        assert!(out.contains("`x <b>`"), "{out}");
    }

    #[test]
    fn unknown_tags_keep_inner_text() {
        assert_eq!(
            inline_html_to_markdown("<span class=\"x\">text</span><custom>y</custom>"),
            "texty"
        );
    }
}
