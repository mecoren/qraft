//! 文本文档：行存储、字符位置换算与文本序列化。
//!
//! 对应 rscode `editor.rs::TextDocument` 中与语言/配置无关的部分。列号统一使用
//! Unicode 标量（char）索引，与 rscode 模型层一致；视图层的 UTF-16 / 像素换算由组件处理。

use std::cell::{Ref, RefCell};
use std::ops::Range;
use std::rc::Rc;

use crate::config::{Eol, Indentation, LanguageConfig};
use crate::selection::Position;

/// 行首偏移缓存：字符偏移与 LF/CRLF 字节偏移，编辑后按需重建。
#[derive(Clone, Debug, Default)]
struct LineIndex {
    valid: bool,
    char_starts: Vec<usize>,
    byte_starts_lf: Vec<usize>,
    byte_starts_crlf: Vec<usize>,
}

impl LineIndex {
    fn build(lines: &[String]) -> Self {
        let mut char_starts = Vec::with_capacity(lines.len());
        let mut byte_starts_lf = Vec::with_capacity(lines.len());
        let mut byte_starts_crlf = Vec::with_capacity(lines.len());
        let (mut chars, mut lf, mut crlf) = (0usize, 0usize, 0usize);
        for line in lines {
            char_starts.push(chars);
            byte_starts_lf.push(lf);
            byte_starts_crlf.push(crlf);
            chars += line.chars().count() + 1;
            lf += line.len() + 1;
            crlf += line.len() + 2;
        }
        Self {
            valid: true,
            char_starts,
            byte_starts_lf,
            byte_starts_crlf,
        }
    }
}

/// 一个打开的文档的纯文本表示。
#[derive(Clone, Debug)]
pub struct TextDocument {
    pub lines: Vec<String>,
    pub eol: Eol,
    pub indentation: Indentation,
    pub language: LanguageConfig,
    line_index: RefCell<LineIndex>,
    /// 按 `\n` 拼接的 LF 文本缓存；随行首索引一起在编辑后失效。
    lf_cache: RefCell<Option<Rc<str>>>,
}

impl PartialEq for TextDocument {
    fn eq(&self, other: &Self) -> bool {
        self.lines == other.lines
            && self.eol == other.eol
            && self.indentation == other.indentation
            && self.language == other.language
    }
}

impl Eq for TextDocument {}

impl Default for TextDocument {
    fn default() -> Self {
        Self::from_text("")
    }
}

impl TextDocument {
    /// 从文本构造，行尾归一化为 `\n` 存储。
    #[must_use]
    pub fn from_text(text: &str) -> Self {
        let eol = Eol::of(text);
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        let lines: Vec<String> = normalized.split('\n').map(str::to_string).collect();
        Self {
            lines: if lines.is_empty() {
                vec![String::new()]
            } else {
                lines
            },
            eol,
            indentation: Indentation::default(),
            language: LanguageConfig::for_id("plaintext"),
            line_index: RefCell::new(LineIndex::default()),
            lf_cache: RefCell::new(None),
        }
    }

    /// 使行首偏移缓存失效（`lines` 被直接修改后调用）。
    pub fn invalidate_line_index(&self) {
        self.line_index.borrow_mut().valid = false;
        self.lf_cache.borrow_mut().take();
    }

    fn ensure_index(&self) {
        let valid = self.line_index.borrow().valid;
        if !valid {
            let index = LineIndex::build(&self.lines);
            *self.line_index.borrow_mut() = index;
        }
    }

    fn index(&self) -> Ref<'_, LineIndex> {
        self.ensure_index();
        self.line_index.borrow()
    }

    /// 按配置构造文档。
    #[must_use]
    pub fn with_config(
        text: &str,
        language: LanguageConfig,
        indentation: Indentation,
        eol: Option<Eol>,
    ) -> Self {
        let mut document = Self::from_text(text);
        document.language = language;
        document.indentation = indentation;
        if let Some(eol) = eol {
            document.eol = eol;
        }
        document
    }

    /// 当前文档文本（使用文档行尾）。
    #[must_use]
    pub fn text(&self) -> String {
        let mut out = String::with_capacity(self.approx_len());
        for (index, line) in self.lines.iter().enumerate() {
            if index > 0 {
                out.push_str(self.eol.as_str());
            }
            out.push_str(line);
        }
        out
    }

    /// 仅按 `\n` 拼接的文本，供查找、tokenize 等内部算法使用。
    #[must_use]
    pub fn text_lf(&self) -> String {
        self.text_lf_cached().to_string()
    }

    /// 按 `\n` 拼接文本的共享缓存；同一文档版本内多次调用零拷贝，
    /// 编辑（`invalidate_line_index`）后首次调用重建。
    #[must_use]
    pub fn text_lf_cached(&self) -> Rc<str> {
        if let Some(cached) = self.lf_cache.borrow().as_ref() {
            return cached.clone();
        }
        let joined: Rc<str> = self.lines.join("\n").into();
        *self.lf_cache.borrow_mut() = Some(joined.clone());
        joined
    }

    fn approx_len(&self) -> usize {
        self.lines.iter().map(String::len).sum::<usize>()
            + self.lines.len().saturating_sub(1) * self.eol.as_str().len()
    }

    #[must_use]
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    #[must_use]
    pub fn line(&self, line: usize) -> &str {
        self.lines.get(line).map_or("", String::as_str)
    }

    #[must_use]
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    #[must_use]
    pub fn line_len(&self, line: usize) -> usize {
        self.line(line).chars().count()
    }

    /// 将 `(line, column)` 转为按 `\n` 连接的字符偏移（行首缓存 O(1)）。
    #[must_use]
    pub fn position_to_offset(&self, position: Position) -> usize {
        let index = self.index();
        let line = position.line.min(self.lines.len().saturating_sub(1));
        let start = index.char_starts.get(line).copied().unwrap_or(0);
        start + position.column.min(self.line_len(line))
    }

    /// 将字符偏移转回 `(line, column)`（按行首缓存二分）。
    #[must_use]
    pub fn offset_to_position(&self, offset: usize) -> Position {
        let index = self.index();
        let count = self.lines.len();
        if count == 0 {
            return Position::default();
        }
        let line = index
            .char_starts
            .partition_point(|&start| start <= offset)
            .saturating_sub(1)
            .min(count - 1);
        let local = offset.saturating_sub(index.char_starts[line]);
        let len = self.lines[line].chars().count();
        if local <= len {
            Position::new(line, local)
        } else if line + 1 < count {
            Position::new(line + 1, 0)
        } else {
            Position::new(line, len)
        }
    }

    /// 全文按当前行尾拼接后的字节长度。
    #[must_use]
    pub fn byte_len(&self) -> usize {
        let mut total = self.lines.iter().map(String::len).sum::<usize>();
        let eol_len = self.eol.as_str().len();
        total += eol_len * self.lines.len().saturating_sub(1);
        total
    }

    /// 借行首偏移缓存 O(1) 返回与 [`Self::byte_len`] 等价的字节长度。
    #[must_use]
    pub fn cached_byte_len(&self) -> usize {
        let index = self.index();
        let last = self.lines.len().saturating_sub(1);
        let starts = if self.eol == Eol::Crlf {
            &index.byte_starts_crlf
        } else {
            &index.byte_starts_lf
        };
        starts.get(last).copied().unwrap_or(0) + self.lines.last().map_or(0, String::len)
    }

    /// 字符列转该行的字节偏移。
    #[must_use]
    pub fn char_to_byte(line: &str, column: usize) -> usize {
        line.char_indices()
            .nth(column)
            .map_or(line.len(), |(byte, _)| byte)
    }

    /// 某位置在全文中的字节偏移（按 `\n` 拼接）。
    #[must_use]
    pub fn position_to_byte(&self, position: Position) -> usize {
        self.position_to_byte_with_eol(position, Eol::Lf)
    }

    /// 按 `\n` 拼接文本的字节偏移转字符位置；偏移落在多字节字符内时夹到字符边界。
    #[must_use]
    pub fn byte_offset_to_position(&self, byte_offset: usize) -> Position {
        self.byte_offset_to_position_with_eol(byte_offset, Eol::Lf)
    }

    /// 按指定行尾计算某位置的字节偏移，用于与外部字节偏移接口互换。
    #[must_use]
    pub fn position_to_byte_with_eol(&self, position: Position, eol: Eol) -> usize {
        let index = self.index();
        let line = position.line.min(self.lines.len().saturating_sub(1));
        let starts = if eol == Eol::Crlf {
            &index.byte_starts_crlf
        } else {
            &index.byte_starts_lf
        };
        let start = starts.get(line).copied().unwrap_or(0);
        start + Self::char_to_byte(self.line(line), position.column)
    }

    /// 按指定行尾把字节偏移转成字符位置；偏移落在多字节字符内时夹到字符边界。
    #[must_use]
    pub fn byte_offset_to_position_with_eol(&self, byte_offset: usize, eol: Eol) -> Position {
        let index = self.index();
        let count = self.lines.len();
        if count == 0 {
            return Position::default();
        }
        let eol_len = eol.as_str().len();
        let starts = if eol == Eol::Crlf {
            &index.byte_starts_crlf
        } else {
            &index.byte_starts_lf
        };
        let line = starts
            .partition_point(|&start| start <= byte_offset)
            .saturating_sub(1)
            .min(count - 1);
        let start = starts[line];
        let local = byte_offset.saturating_sub(start);
        let text = self.line(line);
        if local <= text.len() {
            let mut offset = local;
            while offset > 0 && !text.is_char_boundary(offset) {
                offset -= 1;
            }
            return Position::new(line, text[..offset].chars().count());
        }
        if local < text.len() + eol_len {
            return Position::new(line, text.chars().count());
        }
        self.last_position()
    }

    /// 返回 `line` 内从字符列 `column` 起、长度为 `len` 的切片。
    #[must_use]
    pub fn slice_chars(line: &str, column: usize, len: usize) -> &str {
        let start = Self::char_to_byte(line, column);
        let end = Self::char_to_byte(line, column + len);
        &line[start..end]
    }

    /// 光标处的单词范围（char 列），按空白与常规分词符切分。
    #[must_use]
    pub fn word_at(&self, position: Position) -> Option<Range<usize>> {
        let line = self.line(position.line);
        let chars: Vec<char> = line.chars().collect();
        let column = position.column.min(chars.len());
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        if chars.get(column).is_some_and(|c| is_word(*c)) {
            let mut start = column;
            while start > 0 && is_word(chars[start - 1]) {
                start -= 1;
            }
            let mut end = column;
            while end < chars.len() && is_word(chars[end]) {
                end += 1;
            }
            Some(start..end)
        } else if column > 0 && is_word(chars[column - 1]) {
            let mut start = column - 1;
            while start > 0 && is_word(chars[start - 1]) {
                start -= 1;
            }
            let mut end = column;
            while end < chars.len() && is_word(chars[end]) {
                end += 1;
            }
            Some(start..end)
        } else {
            None
        }
    }

    /// 最后一行最后一个字符之后的位置。
    #[must_use]
    pub fn last_position(&self) -> Position {
        let line = self.lines.len().saturating_sub(1);
        Position::new(line, self.line_len(line))
    }

    /// 整个文档的末尾偏移（字符数）。
    #[must_use]
    pub fn char_len(&self) -> usize {
        self.position_to_offset(self.last_position())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_crlf_and_keeps_trailing_empty_line() {
        let document = TextDocument::from_text("a\r\nb\r\n");
        assert_eq!(document.eol, Eol::Crlf);
        assert_eq!(document.lines, ["a", "b", ""]);
        assert_eq!(document.text(), "a\r\nb\r\n");
    }

    #[test]
    fn position_offset_round_trip_with_unicode() {
        let document = TextDocument::from_text("你好\nworld\n");
        let position = Position::new(0, 2);
        let offset = document.position_to_offset(position);
        assert_eq!(offset, 2);
        assert_eq!(document.offset_to_position(offset), position);
        let end = document.last_position();
        assert_eq!(document.offset_to_position(document.char_len()), end);
    }

    #[test]
    fn cached_line_index_tracks_edits_and_eol() {
        let mut document = TextDocument::from_text(
            "ab
cd",
        );
        assert_eq!(
            document.position_to_byte_with_eol(Position::new(1, 1), Eol::Crlf),
            5
        );
        assert_eq!(
            document.byte_offset_to_position_with_eol(5, Eol::Crlf),
            Position::new(1, 1)
        );
        document.lines[0] = "abcd".to_string();
        document.invalidate_line_index();
        assert_eq!(document.position_to_offset(Position::new(1, 1)), 6);
        assert_eq!(document.offset_to_position(6), Position::new(1, 1));
        assert_eq!(
            document.byte_offset_to_position_with_eol(4, Eol::Lf),
            Position::new(0, 4)
        );
    }

    #[test]
    fn word_at_respects_unicode_identifiers() {
        let document = TextDocument::from_text("let 变量 = 1;");
        assert_eq!(document.word_at(Position::new(0, 4)), Some(4..6));
        assert_eq!(document.word_at(Position::new(0, 2)), Some(0..3));
        assert_eq!(document.word_at(Position::new(0, 7)), None);
    }

    #[test]
    fn cached_byte_len_matches_byte_len_for_lf_crlf_and_unicode() {
        for text in [
            "",
            "abc",
            "a\nb\n",
            "a\r\nb\r\n",
            "你好\n世界\n",
            "末尾无换行\r\n行",
        ] {
            let document = TextDocument::from_text(text);
            assert_eq!(
                document.cached_byte_len(),
                document.byte_len(),
                "mismatch for {text:?}"
            );
        }
        let mut document = TextDocument::from_text("ab\ncd");
        document.lines[0] = "abcd".to_string();
        document.invalidate_line_index();
        assert_eq!(document.cached_byte_len(), document.byte_len());
    }

    #[test]
    fn text_lf_cached_matches_join_and_invalidates_after_edit() {
        let document = TextDocument::from_text("alpha\r\nbeta\ngamma");
        let first = document.text_lf_cached();
        let second = document.text_lf_cached();
        assert_eq!(first.as_ref(), "alpha\nbeta\ngamma");
        assert!(Rc::ptr_eq(&first, &second), "同版本重复读取应零拷贝");
        assert_eq!(document.text_lf(), "alpha\nbeta\ngamma");

        let mut document = TextDocument::from_text("alpha\nbeta");
        let _warm = document.text_lf_cached();
        document.lines[1] = "gamma".to_string();
        document.invalidate_line_index();
        assert_eq!(document.text_lf_cached().as_ref(), "alpha\ngamma");
    }

    #[test]
    #[ignore = "perf probe"]
    fn text_lf_cache_probe() {
        let document =
            TextDocument::from_text(&"fn main() { let value = compute(42); }\n".repeat(100_000));
        let calls = 100;
        let old_start = std::time::Instant::now();
        for _ in 0..calls {
            std::hint::black_box(document.lines.join("\n"));
        }
        let old = old_start.elapsed();
        let new_start = std::time::Instant::now();
        for _ in 0..calls {
            std::hint::black_box(document.text_lf_cached());
        }
        let new = new_start.elapsed();
        eprintln!(
            "text_lf_cache_probe: {calls} calls (100k lines) join_each={old:?} cached={new:?} (cached includes first rebuild)"
        );
    }
}
