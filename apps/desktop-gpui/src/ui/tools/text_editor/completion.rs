//! 编辑器词级 completion / hover 提供器。
//!
//! GPUI 壳不引入 LSP 语言服务器；这里利用 `EditorState::lsp_mut()` 的
//! `CompletionProvider` / `HoverProvider` 挂载点，提供与 Monaco 默认行为
//! 接近的“当前文档词级补全 + 标识符悬浮”。它不追求语义补全：
//! - 补全只在标识符字符上自动触发，前缀至少 2 个字符；
//! - 候选来自当前文档（大文件只扫描光标附近 10 万字符）；
//! - hover 返回标识符与“未接入 LSP”的说明。
//!
//! 选择 `insert_text` 时只写前缀之后的 suffix，因为 gpui-base 的
//! `insert_completion` 会把 `insert_text` 插在触发区间末尾。

use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

use anyhow::Result;
use gpui::component::input::{CompletionProvider, EditorState, HoverProvider, Rope};
use gpui::{App, Task, Window};
use lsp_types::{
    CompletionContext, CompletionItem, CompletionItemKind, CompletionResponse, Hover,
    HoverContents, MarkupContent, MarkupKind,
};

use crate::i18n;

/// 自动触发所需的最小前缀字符数（单字符会弹出过多候选）。
const MIN_PREFIX_CHARS: usize = 2;

/// 单次补全最多返回的候选数。
const MAX_ITEMS: usize = 50;

/// 大文件只扫描光标前后各 10 万字符，避免每次按键遍历整篇文档。
const SCAN_RADIUS_CHARS: usize = 100_000;

/// 给编辑器挂载词级 completion/hover。
pub fn install(state: &mut EditorState) {
    let lsp = state.lsp_mut();
    lsp.completion_provider = Some(Rc::new(WordCompletionProvider));
    lsp.hover_provider = Some(Rc::new(WordHoverProvider));
}

/// 当前文档词级补全。
pub struct WordCompletionProvider;

impl CompletionProvider for WordCompletionProvider {
    fn completions(
        &self,
        text: &Rope,
        offset: usize,
        _trigger: CompletionContext,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Task<Result<CompletionResponse>> {
        let (window, window_offset) = rope_window(text, offset);
        let Some((_, prefix)) = prefix_at(&window, window_offset) else {
            return Task::ready(Ok(CompletionResponse::Array(Vec::new())));
        };
        if prefix.chars().count() < MIN_PREFIX_CHARS {
            return Task::ready(Ok(CompletionResponse::Array(Vec::new())));
        }

        let detail = i18n::t(i18n::current(), "tools.text_editor.completion_detail").to_string();
        let items = collect_words(&window, &prefix, MAX_ITEMS)
            .into_iter()
            .map(|word| {
                let sort_text = format!("{:04}{word}", word.chars().count());
                let insert_text = word.get(prefix.len()..).unwrap_or_default().to_string();
                CompletionItem {
                    label: word.clone(),
                    kind: Some(CompletionItemKind::TEXT),
                    detail: Some(detail.clone()),
                    insert_text: Some(insert_text),
                    filter_text: Some(word),
                    sort_text: Some(sort_text),
                    ..CompletionItem::default()
                }
            })
            .collect();

        Task::ready(Ok(CompletionResponse::Array(items)))
    }

    fn is_completion_trigger(&self, _offset: usize, new_text: &str, _cx: &mut App) -> bool {
        new_text.chars().next_back().is_some_and(is_word_char)
    }
}

/// 标识符悬浮说明。
pub struct WordHoverProvider;

impl HoverProvider for WordHoverProvider {
    fn hover(
        &self,
        text: &Rope,
        offset: usize,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Task<Result<Option<Hover>>> {
        let (window, window_offset) = rope_window(text, offset);
        let Some(range) = word_at(&window, window_offset) else {
            return Task::ready(Ok(None));
        };
        let word = &window[range];
        if word.chars().count() < 2 {
            return Task::ready(Ok(None));
        }

        let body = i18n::t(i18n::current(), "tools.text_editor.hover_word").to_string();
        let hover = Hover {
            contents: HoverContents::Markup(MarkupContent {
                kind: MarkupKind::Markdown,
                value: format!("**{word}**\n\n{body}"),
            }),
            range: None,
        };
        Task::ready(Ok(Some(hover)))
    }
}

/// 取光标附近的文本窗口与窗口内字符偏移。
fn rope_window(text: &Rope, offset: usize) -> (String, usize) {
    let char_offset = text.byte_to_char_idx(offset.min(text.len()));
    let start_char = char_offset.saturating_sub(SCAN_RADIUS_CHARS);
    let end_char = (char_offset + SCAN_RADIUS_CHARS).min(text.len_chars());
    let start_byte = text.char_to_byte_idx(start_char);
    let end_byte = text.char_to_byte_idx(end_char);
    (
        text.slice(start_byte..end_byte).to_string(),
        char_offset - start_char,
    )
}

/// 返回光标前标识符的起始字节与文本；光标不在标识符上时返回 `None`。
fn prefix_at(text: &str, char_offset: usize) -> Option<(usize, String)> {
    let byte_offset = char_to_byte(text, char_offset);
    let before = text.get(..byte_offset)?;
    let mut start = byte_offset;
    for (index, ch) in before.char_indices().rev() {
        if is_word_char(ch) {
            start = index;
        } else {
            break;
        }
    }
    (start < byte_offset).then(|| (start, before[start..].to_string()))
}

/// 收集以 `prefix` 开头的词，按长度、字典序排序并截断。
fn collect_words(text: &str, prefix: &str, limit: usize) -> Vec<String> {
    let prefix_len = prefix.chars().count();
    let mut unique = HashSet::new();
    let mut current = String::new();

    for ch in text.chars() {
        if is_word_char(ch) {
            current.push(ch);
        } else {
            push_word(&mut unique, &mut current, prefix, prefix_len);
        }
    }
    push_word(&mut unique, &mut current, prefix, prefix_len);

    let mut words: Vec<String> = unique.into_iter().collect();
    words.sort_by(|a, b| {
        a.chars()
            .count()
            .cmp(&b.chars().count())
            .then_with(|| a.cmp(b))
    });
    words.truncate(limit);
    words
}

fn push_word(
    unique: &mut HashSet<String>,
    current: &mut String,
    prefix: &str,
    prefix_len: usize,
) {
    if current.chars().count() > prefix_len && current.starts_with(prefix) {
        unique.insert(current.clone());
    }
    current.clear();
}

/// 返回 `byte_offset` 所在标识符的字节范围；不在标识符上时返回 `None`。
fn word_at(text: &str, byte_offset: usize) -> Option<Range<usize>> {
    let mut offset = byte_offset.min(text.len());
    while offset > 0 && !text.is_char_boundary(offset) {
        offset -= 1;
    }
    if !text[offset..].chars().next().is_some_and(is_word_char) {
        return None;
    }

    let mut start = offset;
    let head = &text[..start];
    let mut consumed = 0;
    for ch in head.chars().rev() {
        if !is_word_char(ch) {
            break;
        }
        consumed += ch.len_utf8();
    }
    start -= consumed;

    let tail = &text[offset..];
    let mut consumed = 0;
    for ch in tail.chars() {
        if !is_word_char(ch) {
            break;
        }
        consumed += ch.len_utf8();
    }
    let end = offset + consumed;

    (start < end).then_some(start..end)
}

fn char_to_byte(text: &str, char_offset: usize) -> usize {
    text.char_indices()
        .nth(char_offset)
        .map_or(text.len(), |(index, _)| index)
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_stops_at_non_word_char() {
        assert_eq!(
            prefix_at("let foo_bar", 11),
            Some((4, "foo_bar".to_string()))
        );
        assert_eq!(prefix_at("let foo_bar", 4), None);
    }

    #[test]
    fn collects_unique_prefixed_words_by_length() {
        let words = collect_words("foo foobar food bar foo", "fo", 10);
        assert_eq!(words, vec!["foo", "food", "foobar"]);
    }

    #[test]
    fn word_at_expands_both_directions() {
        assert_eq!(word_at("let alpha_beta = 1", 8), Some(4..14));
        assert_eq!(word_at("let alpha_beta = 1", 3), None);
    }

    #[test]
    fn word_at_handles_multibyte_boundaries() {
        let text = "中文 alpha 值";
        let start = text.find("alpha").unwrap();
        assert_eq!(word_at(text, start + 2), Some(start..start + 5));
    }
}
