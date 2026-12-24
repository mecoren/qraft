//! 吸顶滚动作用域（Sticky Scroll）：按缩进找出包住视口首行的作用域标题行。
//!
//! 参考 rscode `editor/sticky_scroll.rs` 的缩进作用域模型，简化为只依赖行文本。

/// 返回从外到内、应吸顶显示的头部行（模型行号）。仅当 `top_line` 位于某个
/// 多行作用域内部时才包含头部；最多返回 `max_count` 行。
#[must_use]
pub fn scope_headers(lines: &[String], top_line: usize, max_count: usize) -> Vec<usize> {
    if max_count == 0 || lines.is_empty() || top_line == 0 || top_line >= lines.len() {
        // top_line 在首行时没有需要吸顶的祖先。
        if top_line == 0 && lines.len() > 1 && first_line_has_children(lines) {
            return vec![0];
        }
        return Vec::new();
    }
    let top_indent = indent_of(lines[top_line].as_str());
    if top_indent == 0 {
        return Vec::new();
    }
    let mut headers = Vec::new();
    let mut limit = top_indent;
    for line in (0..top_line).rev() {
        let text = lines[line].as_str();
        if text.trim().is_empty() {
            continue;
        }
        let indent = indent_of(text);
        if indent < limit {
            headers.push(line);
            limit = indent;
            if limit == 0 || headers.len() >= max_count {
                break;
            }
        }
    }
    headers.reverse();
    if headers.len() > max_count {
        headers.drain(0..headers.len() - max_count);
    }
    headers
}

/// 作用域的结束行（不含）：下一个缩进不深于头部的非空行之前。
#[must_use]
pub fn scope_end(lines: &[String], header: usize) -> usize {
    let Some(text) = lines.get(header) else {
        return lines.len();
    };
    if text.trim().is_empty() {
        return header + 1;
    }
    let indent = indent_of(text.as_str());
    for (line, candidate) in lines.iter().enumerate().skip(header + 1) {
        if candidate.trim().is_empty() {
            continue;
        }
        if indent_of(candidate.as_str()) <= indent {
            return line;
        }
    }
    lines.len()
}

/// 首行是否开启一个多行块（下一非空行缩进更深）。
fn first_line_has_children(lines: &[String]) -> bool {
    let indent = indent_of(lines[0].as_str());
    lines
        .iter()
        .skip(1)
        .find(|line| !line.trim().is_empty())
        .is_some_and(|line| indent_of(line.as_str()) > indent)
}

fn indent_of(line: &str) -> usize {
    let mut column = 0usize;
    for ch in line.chars() {
        match ch {
            ' ' => column += 1,
            '\t' => column += 4 - column % 4,
            _ => break,
        }
    }
    column
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.split('\n').map(str::to_string).collect()
    }

    #[test]
    fn collects_enclosing_indent_scopes() {
        let doc = lines("fn a() {\n    if ok {\n        let x = 1;\n    }\n}\n");
        let headers = scope_headers(&doc, 2, 4);
        assert_eq!(headers, vec![0, 1]);
        assert_eq!(scope_end(&doc, 0), 4);
        assert_eq!(scope_end(&doc, 1), 3);
    }

    #[test]
    fn top_level_line_has_no_headers() {
        let doc = lines("fn a() {\n    x\n}\nfn b() {}");
        assert_eq!(scope_headers(&doc, 3, 4).len(), 0);
    }
}
