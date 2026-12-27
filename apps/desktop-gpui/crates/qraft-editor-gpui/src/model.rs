//! Monaco 式共享文档模型：文本、折叠、撤销栈与语法 token 缓存。
//!
//! [`EditorModel`] 是 `Rc<RefCell<..>>` 句柄，可被多个 [`super::CodeEditorState`]
//! 视图共享：文本与撤销栈只有一份，每个视图只维护自己的选区、滚动与装饰。

use std::cell::{Ref, RefCell, RefMut};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use gpui::{SharedString, WeakEntity};
use qraft_editor::{LineTokens, Selection, TextModel, TokenKind, config::LanguageConfig};

use super::CodeEditorState;
use super::syntax::SyntaxCache;

/// 把 Tab 展开为空格，使渲染列宽、选区矩形与 token 字节偏移一致（全角感知）。
#[must_use]
pub fn expand_tabs(line: &str, tab_size: usize) -> String {
    qraft_editor::expand_tabs(line, tab_size)
}

/// 字符列转显示列（Tab 按制表位展开，全角字符占两列）。
#[must_use]
pub fn visible_column(line: &str, column: usize, tab_size: usize) -> usize {
    qraft_editor::cursor::visible_column_from_column(line, column, tab_size)
}

/// 显示列转最接近的字符列（用于鼠标命中；只在 grapheme 簇边界落点）。
#[must_use]
pub fn column_at_visible(line: &str, target: usize, tab_size: usize) -> usize {
    qraft_editor::cursor::column_from_visible(line, target, tab_size)
}

/// 共享模型内部状态；仅在 crate 内通过 [`EditorModel::borrow_mut`] 访问。
pub(crate) struct EditorModelInner {
    pub(crate) text: TextModel,
    pub(crate) language: String,
    pub(crate) syntax: String,
    pub(crate) tokens: SyntaxCache,
    pub(crate) tab_size: usize,
    pub(crate) hard_tabs: bool,
    pub(crate) views: Vec<WeakEntity<CodeEditorState>>,
    /// 按版本缓存的模型行文本，渲染热路径避免逐帧复制整行。
    pub(crate) line_cache: HashMap<usize, SharedString>,
    pub(crate) line_cache_version: u32,
    /// 本文档是否已有过一次完整语法 token 覆盖（供 minimap 逐 token 配色一次性升级）。
    pub(crate) tokens_ready_once: bool,
}

/// 可由多个编辑器视图共享的文档模型句柄。
#[derive(Clone)]
pub struct EditorModel {
    inner: Rc<RefCell<EditorModelInner>>,
    /// 按文本版本缓存的整篇文本（`SharedString` 克隆 O(1)），避免每帧拼接整篇 String。
    value_cache: Rc<RefCell<Option<(u32, SharedString)>>>,
}

impl std::fmt::Debug for EditorModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EditorModel")
            .field("version", &self.version())
            .field("language", &self.language())
            .finish_non_exhaustive()
    }
}

impl EditorModel {
    /// 创建一个独立模型。
    #[must_use]
    pub fn new(text: &str, language: &str) -> Self {
        let language = if language.is_empty() {
            "text"
        } else {
            language
        };
        let text_model = TextModel::with_config(
            text,
            LanguageConfig::for_id(language),
            qraft_editor::Indentation::default(),
            None,
        );
        Self {
            inner: Rc::new(RefCell::new(EditorModelInner {
                text: text_model,
                language: language.to_string(),
                syntax: language.to_string(),
                tokens: SyntaxCache::default(),
                tab_size: 4,
                hard_tabs: false,
                views: Vec::new(),
                line_cache: HashMap::new(),
                line_cache_version: 0,
                tokens_ready_once: false,
            })),
            value_cache: Rc::new(RefCell::new(None)),
        }
    }

    pub(crate) fn borrow(&self) -> Ref<'_, EditorModelInner> {
        self.inner.borrow()
    }

    pub(crate) fn borrow_mut(&self) -> RefMut<'_, EditorModelInner> {
        self.inner.borrow_mut()
    }

    pub(crate) fn register_view(&self, view: WeakEntity<CodeEditorState>) {
        let mut inner = self.borrow_mut();
        inner.views.retain(|existing| existing.upgrade().is_some());
        if !inner
            .views
            .iter()
            .any(|existing| existing.entity_id() == view.entity_id())
        {
            inner.views.push(view);
        }
    }

    pub(crate) fn views(&self) -> Vec<WeakEntity<CodeEditorState>> {
        self.borrow().views.clone()
    }

    /// 当前文本（含文档行尾）；按版本缓存，未编辑时零复制。
    #[must_use]
    pub fn value(&self) -> SharedString {
        let version = self.borrow().text.version();
        let cached = {
            let cache = self.value_cache.borrow();
            cache
                .as_ref()
                .filter(|(cached_version, _)| *cached_version == version)
                .map(|(_, text)| text.clone())
        };
        if let Some(text) = cached {
            return text;
        }
        let text: SharedString = self.borrow().text.text().into();
        *self.value_cache.borrow_mut() = Some((version, text.clone()));
        text
    }

    #[must_use]
    pub fn text(&self) -> String {
        self.borrow().text.text()
    }

    #[must_use]
    pub fn version(&self) -> u32 {
        self.borrow().text.version()
    }

    #[must_use]
    pub fn line_count(&self) -> usize {
        self.borrow().text.document().line_count()
    }

    #[must_use]
    pub fn line(&self, line: usize) -> String {
        self.borrow().text.document().line(line).to_string()
    }

    /// 按文档版本缓存的行文本 `SharedString`；编辑（版本变化）后清空缓存。
    #[must_use]
    pub fn line_shared(&self, line: usize) -> SharedString {
        let mut inner = self.borrow_mut();
        let version = inner.text.version();
        if inner.line_cache_version != version {
            inner.line_cache.clear();
            inner.line_cache_version = version;
        }
        if let Some(cached) = inner.line_cache.get(&line) {
            return cached.clone();
        }
        let text: SharedString = inner.text.document().line(line).to_owned().into();
        inner.line_cache.insert(line, text.clone());
        text
    }

    #[must_use]
    pub fn language(&self) -> String {
        self.borrow().language.clone()
    }

    pub(crate) fn set_language(&self, language: &str) {
        let mut inner = self.borrow_mut();
        inner.language = language.to_string();
        inner.text.document_mut().language = LanguageConfig::for_id(language);
    }

    #[must_use]
    pub fn syntax(&self) -> String {
        self.borrow().syntax.clone()
    }

    pub(crate) fn set_syntax(&self, syntax: &str) {
        let mut inner = self.borrow_mut();
        if inner.syntax != syntax {
            inner.syntax = syntax.to_string();
            inner.tokens_ready_once = false;
        }
    }

    #[must_use]
    pub fn tab_size(&self) -> usize {
        self.borrow().tab_size
    }

    #[must_use]
    pub fn hard_tabs(&self) -> bool {
        self.borrow().hard_tabs
    }

    pub(crate) fn set_tab_size(&self, tab_size: usize, hard_tabs: bool) {
        let mut inner = self.borrow_mut();
        inner.tab_size = tab_size.max(1);
        inner.hard_tabs = hard_tabs;
        let mut indentation = inner.text.indentation();
        indentation.tab_size = inner.tab_size;
        indentation.insert_spaces = !hard_tabs;
        inner.text.set_indentation(indentation);
    }

    /// 用程序化文本替换整个文档并回到开头；保留撤销栈。
    pub(crate) fn replace_all_text(&self, text: &str) {
        let mut inner = self.borrow_mut();
        let eol = qraft_editor::Eol::of(text);
        inner.text.document_mut().eol = eol;
        inner.text.set_text(text);
        inner
            .text
            .set_selection(Selection::caret(qraft_editor::Position::default()));
    }

    /// 文档整体替换后让语法缓存从零开始。
    pub(crate) fn invalidate_tokens(&self) {
        let mut inner = self.borrow_mut();
        inner.tokens = SyntaxCache::default();
        inner.tokens_ready_once = false;
    }

    /// 当前文档是否已具备过完整语法 token（之后编辑靠增量缓存恢复）。
    #[must_use]
    pub(crate) fn tokens_ready_once(&self) -> bool {
        self.borrow().tokens_ready_once
    }

    /// 当前 token 缓存是否需要后台重新分词。文档已有过一次完整 token 后，
    /// 普通编辑只依赖增量缓存与陈旧后缀复用，不再为每次击键重跑全文后台分词。
    #[must_use]
    pub(crate) fn needs_background_tokenize(&self) -> bool {
        let inner = self.borrow();
        let language = inner.syntax.clone();
        if inner.tokens_ready_once {
            return !inner.tokens.language_matches(&language, inner.tab_size);
        }
        inner.tokens.uninitialized_for(&language, inner.tab_size)
            || inner.tokens.cached_lines() == 0
    }

    /// 捕获后台分词所需的快照（语法名、缩进、版本与全文行）。
    pub(crate) fn tokenize_snapshot(&self) -> (u32, String, usize, Vec<String>) {
        let inner = self.borrow();
        (
            inner.text.version(),
            inner.syntax.clone(),
            inner.tab_size,
            inner.text.document().lines().to_vec(),
        )
    }

    /// 接收后台分词结果；版本/语言/缩进已变化时丢弃。
    pub(crate) fn adopt_background_tokens(
        &self,
        version: u32,
        language: &str,
        tab_size: usize,
        doc: crate::syntax::TokenizedDocument,
    ) -> bool {
        let mut inner = self.borrow_mut();
        if inner.text.version() != version || inner.syntax != language || inner.tab_size != tab_size
        {
            return false;
        }
        inner.tokens.adopt(version, language, tab_size, doc);
        inner.tokens_ready_once = true;
        true
    }

    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.borrow().text.is_dirty()
    }

    pub(crate) fn mark_saved(&self) {
        self.borrow_mut().text.mark_saved();
    }

    #[must_use]
    pub fn eol(&self) -> qraft_editor::Eol {
        self.borrow().text.eol()
    }

    pub(crate) fn set_eol(&self, eol: qraft_editor::Eol) {
        self.borrow_mut().text.set_eol(eol);
    }

    /// 获取某一行的语法 token（按版本/语言/缩进延迟按需解析）。
    #[must_use]
    pub fn line_tokens(&self, line: usize) -> LineTokens {
        self.line_tokens_shared(line).as_ref().clone()
    }

    /// 获取某一行的语法 token 共享句柄（渲染热路径复用缓存，避免每帧复制 token 列表）。
    #[must_use]
    pub fn line_tokens_shared(&self, line: usize) -> Rc<LineTokens> {
        let mut inner = self.borrow_mut();
        let tab_size = inner.tab_size.max(1);
        let version = inner.text.version();
        let syntax = inner.syntax.clone();
        let result = {
            let EditorModelInner { text, tokens, .. } = &mut *inner;
            let lines = text.document().lines();
            let change_line = text.last_edit_line();
            tokens.line_shared(
                version,
                &syntax,
                tab_size,
                lines,
                line,
                change_line,
                |line_text| expand_tabs(line_text, tab_size),
            )
        };
        if inner.tokens.cached_lines() >= inner.text.document().line_count() {
            inner.tokens_ready_once = true;
        }
        result
    }

    /// 按模型行上下文解析展示行（含注入文本），不污染模型行 token 缓存。
    pub(crate) fn display_line_tokens_shared(&self, line: usize, display: &str) -> Rc<LineTokens> {
        let mut inner = self.borrow_mut();
        let tab_size = inner.tab_size.max(1);
        let version = inner.text.version();
        let syntax = inner.syntax.clone();
        let EditorModelInner { text, tokens, .. } = &mut *inner;
        let lines = text.document().lines();
        let change_line = text.last_edit_line();
        tokens.display_line_shared(
            version,
            &syntax,
            tab_size,
            lines,
            line,
            change_line,
            |line_text| expand_tabs(line_text, tab_size),
            display,
        )
    }

    /// 给定字符列的 token 类别。
    #[must_use]
    pub fn token_kind_at(&self, line: usize, column: usize) -> TokenKind {
        let tab_size = self.tab_size();
        let tokens = self.line_tokens_shared(line);
        let text = self.borrow().text.document().line(line).to_string();
        let visible = visible_column(&text, column, tab_size);
        let expanded = expand_tabs(&text, tab_size);
        let byte = expanded
            .char_indices()
            .nth(visible)
            .map_or(expanded.len(), |(byte, _)| byte);
        tokens.kind_at(byte)
    }

    pub(crate) fn selection_byte_range(&self, selection: Selection) -> Range<usize> {
        let inner = self.borrow();
        let document = inner.text.document();
        let eol = inner.text.eol();
        let start = document.position_to_byte_with_eol(selection.start(), eol);
        let end = document.position_to_byte_with_eol(selection.end(), eol);
        start..end
    }

    pub(crate) fn byte_offset_to_position(&self, offset: usize) -> qraft_editor::Position {
        let inner = self.borrow();
        inner
            .text
            .document()
            .byte_offset_to_position_with_eol(offset, inner.text.eol())
    }

    pub(crate) fn position_to_byte(&self, position: qraft_editor::Position) -> usize {
        let inner = self.borrow();
        inner
            .text
            .document()
            .position_to_byte_with_eol(position, inner.text.eol())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_shared_caches_rows_per_version() {
        let model = EditorModel::new("alpha\nbeta", "text");
        assert_eq!(model.line_shared(1).as_ref(), "beta");
        assert_eq!(model.borrow().line_cache.len(), 1);
        assert_eq!(model.line_shared(1).as_ref(), "beta");
        assert_eq!(model.borrow().line_cache.len(), 1);
        model.replace_all_text("gamma\ndelta");
        assert_eq!(model.line_shared(1).as_ref(), "delta");
        assert_eq!(model.borrow().line_cache.len(), 1);
    }

    #[test]
    fn expands_tabs_and_maps_columns() {
        assert_eq!(expand_tabs("a\tb", 4), "a   b");
        assert_eq!(visible_column("a\tb", 2, 4), 4);
        assert_eq!(column_at_visible("a\tb", 3, 4), 2);
        assert_eq!(column_at_visible("a\tb", 4, 4), 2);
        assert_eq!(expand_tabs("汉\tb", 4), "汉  b");
        assert_eq!(visible_column("汉a", 2, 4), 3);
        assert_eq!(column_at_visible("汉a", 2, 4), 1);

        let family = "👨‍👩‍👧‍👦a";
        assert_eq!(visible_column(family, 2, 4), 2);
        assert_eq!(column_at_visible(family, 1, 4), 0);
        assert_eq!(column_at_visible(family, 2, 4), 7);
    }

    #[test]
    fn shared_model_keeps_one_text_and_config() {
        let model = EditorModel::new("hello", "rust");
        let clone = model.clone();
        assert_eq!(model.value().as_ref(), "hello");
        model.set_language("json");
        assert_eq!(clone.language(), "json");
        model.set_tab_size(2, true);
        assert_eq!(clone.tab_size(), 2);
        assert!(clone.hard_tabs());
        model.replace_all_text("{\r\n  \"a\": 1\r\n}");
        assert_eq!(model.eol(), qraft_editor::Eol::Crlf);
        assert_eq!(clone.value().as_ref(), "{\r\n  \"a\": 1\r\n}");
        assert_ne!(model.line_tokens(1).tokens.len(), 0);
    }
}
