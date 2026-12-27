//! 编辑器补全 / hover 提供器（内建语言服务 + 词级回退）。
//!
//! GPUI 壳不引入外部 LSP 进程；这里利用 `EditorState::lsp_mut()` 的
//! `CompletionProvider` / `HoverProvider` 挂载点：
//! - 补全优先返回内建语言服务的文档符号/关键字/内建语义候选，再合并当前文档词级候选；
//! - 补全只在标识符字符上自动触发，前缀至少 2 个字符，大文件只扫描光标附近 10 万字符；
//! - hover 显示标识符的符号种类、声明行号与出现次数，未识别时回退说明。
//!
//! 选择 `insert_text` 时只写前缀之后的 suffix，因为 gpui-base 的
//! `insert_completion` 会把 `insert_text` 插在触发区间末尾。

use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

use anyhow::Result;
use gpui::component::input::{CompletionProvider, HoverProvider, Rope};
use gpui::{App, Context, Task, Window};
use lsp_types::{
    CompletionContext, CompletionItem, CompletionItemKind, CompletionResponse, Hover,
    HoverContents, MarkupContent, MarkupKind,
};

use qraft_editor_gpui::CodeEditorState as EditorState;
use crate::i18n;
use crate::logic::lang_service;

/// 自动触发所需的最小前缀字符数（单字符会弹出过多候选）。
const MIN_PREFIX_CHARS: usize = 2;

/// 单次补全最多返回的候选数。
const MAX_ITEMS: usize = 50;

/// 大文件只扫描光标前后各 10 万字符，避免每次按键遍历整篇文档。
const SCAN_RADIUS_CHARS: usize = 100_000;

/// 给编辑器挂载语言服务 completion/hover；语言 id 变化时重新安装。
/// `hover` 为 false 时不挂载 hover provider（悬浮提示默认关闭）。
pub fn install(state: &mut EditorState, language: &str, hover: bool) {
    state.set_language_silent(language);
    let lsp = state.lsp_mut();
    lsp.completion_provider = Some(Rc::new(WordCompletionProvider {
        language: language.to_string(),
    }));
    lsp.hover_provider = hover.then(|| {
        Rc::new(WordHoverProvider {
            language: language.to_string(),
        }) as Rc<dyn HoverProvider>
    });
}

/// 运行时开关悬浮提示（设置页开关）；关闭时移除 provider 并收起已显示的浮层。
pub fn set_hover(
    state: &mut EditorState,
    language: &str,
    enabled: bool,
    cx: &mut Context<EditorState>,
) {
    state.lsp_mut().hover_provider = enabled.then(|| {
        Rc::new(WordHoverProvider {
            language: language.to_string(),
        }) as Rc<dyn HoverProvider>
    });
    if !enabled {
        state.clear_hover(cx);
    }
}

/// 当前文档补全（语义候选优先 + 词级回退）。
pub struct WordCompletionProvider {
    language: String,
}

impl CompletionProvider for WordCompletionProvider {
    fn completions(
        &self,
        text: &Rope,
        offset: usize,
        _trigger: CompletionContext,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Task<Result<CompletionResponse>> {
        let (document, caret) = rope_window_bytes(text, offset);
        let char_caret = document
            .get(..caret.min(document.len()))
            .map_or(0, |slice| slice.chars().count());
        let Some((_, prefix)) = prefix_at(&document, char_caret) else {
            return Task::ready(Ok(CompletionResponse::Array(Vec::new())));
        };
        if prefix.chars().count() < MIN_PREFIX_CHARS {
            return Task::ready(Ok(CompletionResponse::Array(Vec::new())));
        }

        let detail = i18n::t(i18n::current(), "tools.text_editor.completion_detail").to_string();
        let items = completion_items(&document, caret, &self.language, &prefix, &detail);
        Task::ready(Ok(CompletionResponse::Array(items)))
    }

    fn is_completion_trigger(&self, _offset: usize, new_text: &str, _cx: &mut App) -> bool {
        new_text.chars().next_back().is_some_and(is_word_char)
    }
}

/// 标识符悬浮说明（符号种类/声明位置/出现次数）。
pub struct WordHoverProvider {
    language: String,
}

impl HoverProvider for WordHoverProvider {
    fn hover(
        &self,
        text: &Rope,
        offset: usize,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Task<Result<Option<Hover>>> {
        let (document, caret) = rope_window_bytes(text, offset);
        let Some(range) = word_at(&document, caret) else {
            return Task::ready(Ok(None));
        };
        let word = &document[range];
        if word.chars().count() < 2 {
            return Task::ready(Ok(None));
        }

        let fallback = i18n::t(i18n::current(), "tools.text_editor.hover_word").to_string();
        let value = hover_markdown(&document, word, &self.language, &fallback);
        let hover = Hover {
            contents: HoverContents::Markup(MarkupContent {
                kind: MarkupKind::Markdown,
                value,
            }),
            range: None,
        };
        Task::ready(Ok(Some(hover)))
    }
}

/// 合并语言服务语义候选与文档词级候选（去重、语义优先、上限 `MAX_ITEMS`）。
fn completion_items(
    document: &str,
    caret: usize,
    language: &str,
    prefix: &str,
    detail: &str,
) -> Vec<CompletionItem> {
    let semantic = lang_service::semantic_completions(document, caret, Some(language), MAX_ITEMS);
    let semantic_set: HashSet<String> = semantic.iter().cloned().collect();
    let mut words = collect_words(document, prefix, MAX_ITEMS);
    words.retain(|word| !semantic_set.contains(word.as_str()));

    let mut seen = HashSet::new();
    let mut names = Vec::new();
    for name in semantic.into_iter().chain(words) {
        if names.len() >= MAX_ITEMS {
            break;
        }
        if seen.insert(name.clone()) {
            names.push(name);
        }
    }

    names
        .into_iter()
        .map(|word| {
            let is_semantic = semantic_set.contains(&word);
            let sort_text = format!(
                "{}{:04}{word}",
                if is_semantic { '0' } else { '1' },
                word.chars().count()
            );
            let insert_text = word.get(prefix.len()..).unwrap_or_default().to_string();
            CompletionItem {
                label: word.clone(),
                kind: Some(if is_semantic {
                    CompletionItemKind::FUNCTION
                } else {
                    CompletionItemKind::TEXT
                }),
                detail: Some(detail.to_string()),
                insert_text: Some(insert_text),
                filter_text: Some(word),
                sort_text: Some(sort_text),
                ..CompletionItem::default()
            }
        })
        .collect()
}

/// hover Markdown：命中符号时展示种类、声明行列与出现次数，否则回退说明。
fn hover_markdown(document: &str, word: &str, language: &str, fallback: &str) -> String {
    let symbols = lang_service::document_symbols(document, Some(language));
    let occurrences = document.matches(word).count();
    let definition = symbols.iter().find(|symbol| symbol.name == word);
    let Some(symbol) = definition else {
        return format!("**{word}**\n\n{fallback}");
    };
    let count = if occurrences > 1 {
        format!(" · {occurrences}×")
    } else {
        String::new()
    };
    format!(
        "**{word}**  \n`{}` · line {}:{}{count}\n\n{fallback}",
        symbol.kind.label(),
        symbol.line,
        symbol.column
    )
}

/// 取光标附近的文本窗口与窗口内字节偏移（语义补全/诊断按字节定位）。
fn rope_window_bytes(text: &Rope, offset: usize) -> (String, usize) {
    let char_offset = text.byte_to_char_idx(offset.min(text.len()));
    let start_char = char_offset.saturating_sub(SCAN_RADIUS_CHARS);
    let end_char = (char_offset + SCAN_RADIUS_CHARS).min(text.len_chars());
    let start_byte = text.char_to_byte_idx(start_char);
    let end_byte = text.char_to_byte_idx(end_char);
    (
        text.slice(start_byte..end_byte).to_string(),
        offset.min(text.len()).saturating_sub(start_byte),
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

    #[test]
    fn semantic_completions_rank_before_word_fallback_and_dedupe() {
        let source = "fn format_json() {}\nlet formatter = 1;\nfn main() { fo";
        let items = completion_items(source, source.len(), "rust", "fo", "detail");
        assert_eq!(items[0].label, "format_json");
        assert_eq!(items[0].kind, Some(CompletionItemKind::FUNCTION));
        let labels: Vec<&str> = items.iter().map(|item| item.label.as_str()).collect();
        assert!(labels.contains(&"for"));
        assert!(labels.contains(&"formatter"));
        assert_eq!(
            labels.iter().filter(|label| **label == "format_json").count(),
            1
        );
        assert_eq!(items[0].insert_text.as_deref(), Some("rmat_json"));
    }

    #[test]
    fn hover_markdown_reports_symbol_kind_line_and_fallback() {
        let source = "fn helper() {}\nfn caller() { helper(); helper(); }\n";
        let markdown = hover_markdown(source, "helper", "rust", "word info");
        assert!(markdown.contains("**helper**"));
        assert!(markdown.contains("`fn`"));
        assert!(markdown.contains("line 1:4"));
        assert!(markdown.contains("3×"));
        assert!(markdown.contains("word info"));
        let fallback = hover_markdown(source, "unknown", "rust", "word info");
        assert_eq!(fallback, "**unknown**\n\nword info");
    }
}
