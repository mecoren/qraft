//! 可编辑文本模型：批量替换、撤销/重做、多光标与文档级操作。
//!
//! 编辑核心参考 rscode `editor/edit.rs` 与 `edit_stack.rs`（Apache-2.0）的
//! `AppliedEdit` 记录方式：一次替换记录“插入后起点 + 被删文本 + 插入文本”，
//! 撤销时反向替换，重做时正向替换，不保存整文档快照。

use std::ops::Range;

use crate::comments::toggle_line_comments as toggle_comments_text;
use crate::config::{Eol, Indentation};
use crate::document::TextDocument;
use crate::folding::{FoldingModel, compute_fold_ranges};
use crate::indentation::{
    convert_indentation as convert_text_indentation, guess_indentation, trim_trailing_whitespace,
};
use crate::search::{
    FindMatch, FindOptions, find_matches, replace_all_with as replace_all_matches_with,
};
use crate::selection::{Position, Selection, clamp_position, normalize_selections};

/// 一次替换操作：字符位置范围 + 新文本。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replace {
    pub start: Position,
    pub end: Position,
    pub text: String,
}

impl Replace {
    #[must_use]
    pub fn new(start: Position, end: Position, text: impl Into<String>) -> Self {
        Self {
            start,
            end,
            text: text.into(),
        }
    }
}

/// 一次已应用替换的可逆记录。`start` 是插入后文本中的起点。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppliedChange {
    pub start: Position,
    pub removed: String,
    pub inserted: String,
}

#[derive(Clone, Debug)]
struct UndoEntry {
    changes: Vec<AppliedChange>,
    before: Vec<Selection>,
    after: Vec<Selection>,
    /// 连续单字符输入可合并进同一步撤销。
    coalesce: bool,
}

/// 编辑器文档模型。
#[derive(Clone, Debug)]
pub struct TextModel {
    document: TextDocument,
    version: u32,
    saved_version: u32,
    selections: Vec<Selection>,
    last_added_selection: usize,
    undo_stack: Vec<UndoEntry>,
    redo_stack: Vec<UndoEntry>,
    folding: FoldingModel,
    /// 最近一次编辑触及的首行；供语法缓存做增量失效。
    last_edit_line: usize,
    /// 折叠区间代次：仅在折叠结构真正变化时递增。
    folding_generation: u64,
}

impl Default for TextModel {
    fn default() -> Self {
        Self::new("")
    }
}

impl TextModel {
    /// 创建模型，初始为单光标。
    #[must_use]
    pub fn new(text: &str) -> Self {
        let document = TextDocument::from_text(text);
        let folding = initial_folding(&document);
        Self {
            document,
            version: 1,
            saved_version: 1,
            selections: vec![Selection::caret(Position::default())],
            last_added_selection: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            folding,
            last_edit_line: 0,
            folding_generation: 1,
        }
    }

    /// 按语言与缩进配置创建模型。
    #[must_use]
    pub fn with_config(
        text: &str,
        language: crate::config::LanguageConfig,
        indentation: Indentation,
        eol: Option<Eol>,
    ) -> Self {
        let document = TextDocument::with_config(text, language, indentation, eol);
        let folding = initial_folding(&document);
        Self {
            document,
            version: 1,
            saved_version: 1,
            selections: vec![Selection::caret(Position::default())],
            last_added_selection: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            folding,
            last_edit_line: 0,
            folding_generation: 1,
        }
    }

    #[must_use]
    pub fn document(&self) -> &TextDocument {
        &self.document
    }

    pub fn document_mut(&mut self) -> &mut TextDocument {
        self.document.invalidate_line_index();
        &mut self.document
    }

    #[must_use]
    pub fn text(&self) -> String {
        self.document.text()
    }

    #[must_use]
    pub fn text_lf(&self) -> String {
        self.document.text_lf()
    }

    #[must_use]
    pub fn version(&self) -> u32 {
        self.version
    }

    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.version != self.saved_version
    }

    pub fn mark_saved(&mut self) {
        self.saved_version = self.version;
    }

    #[must_use]
    pub fn eol(&self) -> Eol {
        self.document.eol
    }

    /// 修改行尾；文本行内容不变，但版本递增以刷新保存状态与显示。
    pub fn set_eol(&mut self, eol: Eol) {
        if self.document.eol != eol {
            self.document.eol = eol;
            self.version = self.version.wrapping_add(1);
        }
    }

    #[must_use]
    pub fn indentation(&self) -> Indentation {
        self.document.indentation
    }

    pub fn set_indentation(&mut self, indentation: Indentation) {
        self.document.indentation = indentation;
    }

    /// 按文档内容猜测缩进并写回模型。
    pub fn detect_indentation(&mut self) -> Option<Indentation> {
        let default = self.document.indentation;
        let guessed = guess_indentation(&self.document.lines, default);
        self.document.indentation = guessed;
        Some(guessed)
    }

    #[must_use]
    pub fn folding(&self) -> &FoldingModel {
        &self.folding
    }

    pub fn toggle_fold(&mut self, region: usize) {
        self.folding.toggle(region);
    }

    pub fn collapse_all(&mut self) {
        self.folding.collapse_all();
    }

    pub fn expand_all(&mut self) {
        self.folding.expand_all();
    }

    /// 用文本替换整个文档并清空历史（等价于重新打开文件）。
    pub fn reset(&mut self, text: &str) {
        let language = self.document.language.clone();
        let indentation = self.document.indentation;
        let eol = self.document.eol;
        self.document = TextDocument::with_config(text, language, indentation, Some(eol));
        self.version = self.version.wrapping_add(1);
        self.saved_version = self.version;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.selections = vec![Selection::caret(self.document.last_position())];
        self.last_added_selection = 0;
        self.folding = initial_folding(&self.document);
        self.last_edit_line = 0;
        self.folding_generation = self.folding_generation.wrapping_add(1);
    }

    /// 替换全部文本但保留撤销栈；用于工具程序化更新内容。
    pub fn set_text(&mut self, text: &str) {
        if self.document.text_lf() == normalize_text(text) {
            return;
        }
        let start = Position::default();
        let end = self.document.last_position();
        let before = self.selections.clone();
        let (changes, _) = self.apply_batch(vec![(start, end, text.to_string())], true);
        if let Some(change) = changes.last() {
            let caret = end_of(change.start, &change.inserted);
            self.finish_edit(changes, before, vec![Selection::caret(caret)], false);
        }
    }

    #[must_use]
    pub fn selections(&self) -> &[Selection] {
        &self.selections
    }

    #[must_use]
    pub fn primary_selection(&self) -> Selection {
        self.selections
            .first()
            .copied()
            .unwrap_or_else(|| Selection::caret(Position::default()))
    }

    /// 设置选区并归一化重叠。
    pub fn set_selections(&mut self, mut selections: Vec<Selection>) {
        if selections.is_empty() {
            selections.push(Selection::caret(Position::default()));
        }
        for selection in &mut selections {
            selection.anchor = clamp_position(&self.document, selection.anchor);
            selection.head = clamp_position(&self.document, selection.head);
        }
        let mut last_added = selections.len().saturating_sub(1);
        normalize_selections(&mut selections, &mut last_added);
        self.last_added_selection = last_added.min(selections.len() - 1);
        self.selections = selections;
    }

    /// 设置单个光标/选区。
    pub fn set_selection(&mut self, selection: Selection) {
        self.set_selections(vec![selection]);
    }

    /// 在当前位置插入文本，替换所有选区。
    pub fn insert(&mut self, text: &str) {
        if text.is_empty() && self.selections.iter().all(Selection::is_empty) {
            return;
        }
        let before = self.selections.clone();
        let edits = before
            .iter()
            .map(|selection| (selection.start(), selection.end(), text.to_string()))
            .collect();
        let (changes, after) = self.apply_batch(edits, true);
        let coalesce = before.iter().all(Selection::is_empty)
            && text.chars().count() == 1
            && !text.contains('\n')
            && !text.contains('\r');
        self.finish_edit(changes, before, after, coalesce);
    }

    /// 在每个选区位置插入各自不同的文本（如回车缩进、多光标片段）。
    ///
    /// `texts` 与光标顺序对应；数量不足时缺少的光标不插入。
    pub fn insert_per_selection(&mut self, texts: &[String]) -> bool {
        if texts.is_empty() {
            return false;
        }
        let before = self.selections.clone();
        let edits: Vec<_> = before
            .iter()
            .enumerate()
            .filter_map(|(index, selection)| {
                let text = texts.get(index)?;
                Some((selection.start(), selection.end(), text.clone()))
            })
            .collect();
        if edits.is_empty() {
            return false;
        }
        let (changes, after) = self.apply_batch(edits, true);
        self.finish_edit(changes, before, after, false);
        true
    }

    /// 选中整个文档。
    pub fn select_all(&mut self) {
        self.set_selection(Selection {
            anchor: Position::default(),
            head: self.document.last_position(),
        });
    }

    /// 删除当前所有选区；没有选区时删除光标前一个字符。
    pub fn backspace(&mut self) {
        let before = self.selections.clone();
        let edits: Vec<_> = before
            .iter()
            .filter_map(|selection| {
                if selection.is_empty() {
                    let start = super::selection::move_left(&self.document, selection.head);
                    (start != selection.head).then(|| (start, selection.head, String::new()))
                } else {
                    Some((selection.start(), selection.end(), String::new()))
                }
            })
            .collect();
        if edits.is_empty() {
            return;
        }
        let (changes, after) = self.apply_batch(edits, false);
        self.finish_edit(changes, before, after, false);
    }

    /// 删除当前所有选区；没有选区时删除光标后一个字符。
    pub fn delete_forward(&mut self) {
        let before = self.selections.clone();
        let edits: Vec<_> = before
            .iter()
            .filter_map(|selection| {
                if selection.is_empty() {
                    let end = super::selection::move_right(&self.document, selection.head);
                    (end != selection.head).then(|| (selection.head, end, String::new()))
                } else {
                    Some((selection.start(), selection.end(), String::new()))
                }
            })
            .collect();
        if edits.is_empty() {
            return;
        }
        let (changes, after) = self.apply_batch(edits, false);
        self.finish_edit(changes, before, after, false);
    }

    /// 批量替换原始坐标中的范围；返回变更记录与逐个编辑后的光标位置。
    ///
    /// 变更记录按文档顺序保存，`start` 为全部编辑完成后的坐标：撤销时逆序应用，
    /// 重做时顺序应用都能直接复用该坐标，不需要再次平移。
    fn apply_batch(
        &mut self,
        edits: Vec<(Position, Position, String)>,
        caret_at_end: bool,
    ) -> (Vec<AppliedChange>, Vec<Selection>) {
        if edits.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let mut items: Vec<(usize, usize, String)> = {
            let document = &self.document;
            edits
                .into_iter()
                .map(|(start, end, text)| {
                    let start = document.position_to_offset(clamp_position(document, start));
                    let end = document.position_to_offset(clamp_position(document, end));
                    (start, end.max(start), normalize_text(&text))
                })
                .collect()
        };
        items.sort_by_key(|(start, end, _)| (*start, *end));

        let mut delta: isize = 0;
        let mut changes = Vec::with_capacity(items.len());
        let mut after = Vec::with_capacity(items.len());
        for (start, end, text) in items {
            let start_signed = isize::try_from(start).unwrap_or(isize::MAX);
            let end_signed = isize::try_from(end).unwrap_or(isize::MAX);
            let adjusted_start = usize::try_from(start_signed.saturating_add(delta)).unwrap_or(0);
            let adjusted_end =
                usize::try_from(end_signed.saturating_add(delta)).unwrap_or(adjusted_start);
            let adjusted_start = adjusted_start.min(self.document.char_len());
            let adjusted_end = adjusted_end
                .min(self.document.char_len())
                .max(adjusted_start);
            let start_position = self.document.offset_to_position(adjusted_start);
            let end_position = self.document.offset_to_position(adjusted_end);
            let change = self.apply_replacement(start_position, end_position, &text);
            let caret = if caret_at_end {
                end_of(change.start, &change.inserted)
            } else {
                change.start
            };
            after.push(Selection::caret(clamp_position(&self.document, caret)));
            let inserted_chars =
                isize::try_from(change.inserted.chars().count()).unwrap_or(isize::MAX);
            let removed_chars = isize::try_from(end.saturating_sub(start)).unwrap_or(isize::MAX);
            delta += inserted_chars - removed_chars;
            changes.push(change);
        }
        (changes, after)
    }

    /// 低层替换：只改文档与版本，不处理历史。
    fn apply_replacement(&mut self, start: Position, end: Position, text: &str) -> AppliedChange {
        let start = clamp_position(&self.document, start);
        let end = clamp_position(&self.document, end.max(start));
        let normalized = normalize_text(text);
        let removed = text_between(&self.document, start, end);

        let start_byte = TextDocument::char_to_byte(self.document.line(start.line), start.column);
        let end_byte = TextDocument::char_to_byte(self.document.line(end.line), end.column);
        let prefix = self.document.line(start.line)[..start_byte].to_string();
        let suffix = self.document.line(end.line)[end_byte..].to_string();
        let parts: Vec<&str> = normalized.split('\n').collect();
        let mut replacement: Vec<String> = Vec::new();
        if start.line == end.line {
            let line = format!("{prefix}{normalized}{suffix}");
            replacement.extend(line.split('\n').map(str::to_string));
        } else if parts.len() == 1 {
            replacement.push(format!("{prefix}{}{suffix}", parts[0]));
        } else {
            replacement.push(format!("{prefix}{}", parts[0]));
            replacement.extend(
                parts[1..parts.len() - 1]
                    .iter()
                    .map(|part| (*part).to_string()),
            );
            let last = parts.last().copied().unwrap_or_default();
            replacement.push(format!("{last}{suffix}"));
        }
        self.document
            .lines
            .splice(start.line..=end.line, replacement);
        if self.document.lines.is_empty() {
            self.document.lines.push(String::new());
        }
        self.document.invalidate_line_index();
        self.version = self.version.wrapping_add(1);
        let _ = self.document.line_count();

        // 起点列可能在新行中仍然有效；插入文本从该点开始。
        AppliedChange {
            start,
            removed,
            inserted: normalized,
        }
    }

    fn finish_edit(
        &mut self,
        changes: Vec<AppliedChange>,
        before: Vec<Selection>,
        after: Vec<Selection>,
        coalesce: bool,
    ) {
        if changes.is_empty() {
            return;
        }
        self.last_edit_line = changes
            .iter()
            .map(|change| change.start.line)
            .min()
            .unwrap_or(0);
        self.redo_stack.clear();
        let affects_folding = changes.iter().any(|change| {
            change
                .removed
                .chars()
                .any(|ch| matches!(ch, '\n' | '\r' | '\t' | ' ' | '#'))
                || change
                    .inserted
                    .chars()
                    .any(|ch| matches!(ch, '\n' | '\r' | '\t' | ' ' | '#'))
        });
        let merged = coalesce
            && changes.len() == 1
            && self.undo_stack.last_mut().is_some_and(|last| {
                if !last.coalesce || last.changes.len() != 1 {
                    return false;
                }
                let new_change = &changes[0];
                let last_change = &mut last.changes[0];
                let ends_at = end_of(last_change.start, &last_change.inserted);
                if !new_change.removed.is_empty() || new_change.start != ends_at {
                    return false;
                }
                last_change.inserted.push_str(&new_change.inserted);
                last.after = after.clone();
                true
            });
        if !merged {
            self.undo_stack.push(UndoEntry {
                changes,
                before,
                after: after.clone(),
                coalesce,
            });
        }
        self.set_selections(after);
        if affects_folding {
            self.refresh_folding();
        }
    }

    /// 批量应用不重叠的替换（按 start 排序），返回应用的变更。
    pub fn apply_edits(&mut self, edits: Vec<Replace>) -> Vec<AppliedChange> {
        if edits.is_empty() {
            return Vec::new();
        }
        let before = self.selections.clone();
        let input = edits
            .into_iter()
            .map(|edit| (edit.start, edit.end, edit.text))
            .collect();
        let (applied, after) = self.apply_batch(input, true);
        self.finish_edit(applied.clone(), before, after, false);
        applied
    }

    /// 批量替换并显式指定替换后的选区（行移动/复制等操作需要）。
    pub fn apply_edits_selecting(
        &mut self,
        edits: Vec<Replace>,
        selections: Vec<Selection>,
    ) -> Vec<AppliedChange> {
        if edits.is_empty() {
            return Vec::new();
        }
        let before = self.selections.clone();
        let input = edits
            .into_iter()
            .map(|edit| (edit.start, edit.end, edit.text))
            .collect();
        let (applied, _) = self.apply_batch(input, true);
        self.finish_edit(applied.clone(), before, selections, false);
        applied
    }

    /// 撤销一步；返回是否发生变更。
    pub fn undo(&mut self) -> bool {
        let Some(entry) = self.undo_stack.pop() else {
            return false;
        };
        self.last_edit_line = entry
            .changes
            .iter()
            .map(|change| change.start.line)
            .min()
            .unwrap_or(0);
        for change in entry.changes.iter().rev() {
            let end = end_of(change.start, &change.inserted);
            self.apply_replacement(change.start, end, &change.removed);
        }
        self.redo_stack.push(UndoEntry {
            changes: entry.changes,
            before: entry.before.clone(),
            after: entry.after.clone(),
            coalesce: false,
        });
        self.set_selections(entry.before);
        self.refresh_folding();
        true
    }

    /// 重做一步；返回是否发生变更。
    pub fn redo(&mut self) -> bool {
        let Some(entry) = self.redo_stack.pop() else {
            return false;
        };
        self.last_edit_line = entry
            .changes
            .iter()
            .map(|change| change.start.line)
            .min()
            .unwrap_or(0);
        for change in &entry.changes {
            let end = end_of(change.start, &change.removed);
            self.apply_replacement(change.start, end, &change.inserted);
        }
        self.undo_stack.push(UndoEntry {
            changes: entry.changes,
            before: entry.before.clone(),
            after: entry.after.clone(),
            coalesce: false,
        });
        self.set_selections(entry.after);
        self.refresh_folding();
        true
    }

    /// 能否撤销/重做。
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// 最近一次编辑触及的首行（0 基）；语法缓存据此只让尾部 token 失效。
    #[must_use]
    pub const fn last_edit_line(&self) -> usize {
        self.last_edit_line
    }

    /// 折叠区间代次；视图层据此跳过不必要的折叠刷新。
    #[must_use]
    pub const fn folding_generation(&self) -> u64 {
        self.folding_generation
    }

    /// 查找全部匹配。
    ///
    /// # Errors
    /// 正则非法时返回错误文案。
    pub fn find(&self, query: &str, options: FindOptions) -> Result<Vec<FindMatch>, String> {
        find_matches(&self.document, query, options)
    }

    /// 替换全部匹配并作为一步可撤销编辑写回。
    ///
    /// # Errors
    /// 正则非法时返回错误文案。
    pub fn replace_all(
        &mut self,
        query: &str,
        replacement: &str,
        options: FindOptions,
    ) -> Result<usize, String> {
        self.replace_all_with(query, replacement, options, false)
    }

    /// 用给定文本替换全文并作为一步可撤销编辑写回（保留撤销栈）。
    pub fn replace_text_preserving_history(&mut self, text: &str) {
        self.set_text_preserve_history(text);
    }

    /// 替换全部匹配，支持保留匹配文本的大小写。
    ///
    /// # Errors
    /// 正则非法时返回错误文案。
    pub fn replace_all_with(
        &mut self,
        query: &str,
        replacement: &str,
        options: FindOptions,
        preserve_case: bool,
    ) -> Result<usize, String> {
        let (replaced, count) =
            replace_all_matches_with(&self.document, query, replacement, options, preserve_case)?;
        if count > 0 {
            self.set_text_preserve_history(&replaced);
        }
        Ok(count)
    }

    fn set_text_preserve_history(&mut self, text: &str) {
        let start = Position::default();
        let end = self.document.last_position();
        let selection = self.primary_selection();
        let change = self.apply_replacement(start, end, text);
        let after = vec![Selection::caret(clamp_position(
            &self.document,
            end_of(change.start, &change.inserted),
        ))];
        self.finish_edit(vec![change], vec![selection], after, false);
    }

    /// 缩进在空格/Tab 间转换。
    pub fn convert_indentation(&mut self, to_spaces: bool) {
        let text = self.document.text_lf();
        let converted =
            convert_text_indentation(&text, to_spaces, self.document.indentation.tab_size.max(1));
        self.document.indentation.insert_spaces = to_spaces;
        if converted != text {
            self.set_text_preserve_history(&converted);
        }
    }

    /// 删除尾随空白。
    pub fn trim_trailing_whitespace(&mut self) {
        let text = self.document.text_lf();
        let trimmed = trim_trailing_whitespace(&text);
        if trimmed != text {
            self.set_text_preserve_history(&trimmed);
        }
    }

    /// 切换主选区所在行的注释。
    pub fn toggle_line_comment(&mut self) {
        let text = self.document.text_lf();
        let toggled = toggle_comments_text(
            &text,
            self.primary_selection(),
            &self.document.language,
            self.document.indentation,
        );
        if toggled != text {
            self.set_text_preserve_history(&toggled);
        }
    }

    /// 按当前语言与缩进重新计算折叠候选。
    pub fn refresh_folding(&mut self) {
        let ranges = compute_fold_ranges(
            &self.document.lines,
            self.document.indentation.tab_size.max(1),
            None,
        );
        self.folding.update(ranges, self.document.lines.len());
        self.folding_generation = self.folding_generation.wrapping_add(1);
    }
}

fn initial_folding(document: &TextDocument) -> FoldingModel {
    let mut folding = FoldingModel::default();
    let ranges = compute_fold_ranges(&document.lines, document.indentation.tab_size.max(1), None);
    folding.update(ranges, document.lines.len());
    folding
}

fn normalize_text(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// 一段文本结束时（`start` 之后）的位置。
#[must_use]
pub fn end_of(start: Position, text: &str) -> Position {
    let mut position = Position::new(start.line, start.column);
    for ch in text.chars() {
        if ch == '\n' {
            position = Position::new(position.line + 1, 0);
        } else {
            position.column += 1;
        }
    }
    position
}

/// 读取两个位置之间的文本。
#[must_use]
pub fn text_between(document: &TextDocument, start: Position, end: Position) -> String {
    let start = clamp_position(document, start);
    let end = clamp_position(document, end);
    if end < start {
        return String::new();
    }
    if start.line == end.line {
        return TextDocument::slice_chars(
            document.line(start.line),
            start.column,
            end.column - start.column,
        )
        .to_string();
    }
    let mut out = String::new();
    out.push_str(
        &document.line(start.line)
            [TextDocument::char_to_byte(document.line(start.line), start.column)..],
    );
    for line in start.line + 1..end.line {
        out.push('\n');
        out.push_str(document.line(line));
    }
    out.push('\n');
    let end_byte = TextDocument::char_to_byte(document.line(end.line), end.column);
    out.push_str(&document.line(end.line)[..end_byte]);
    out
}

/// 供 UI 使用的单行插入/删除等辅助：把字节范围转字符位置。
#[must_use]
pub fn byte_range_to_positions(
    document: &TextDocument,
    range: Range<usize>,
) -> (Position, Position) {
    (
        document.byte_offset_to_position(range.start),
        document.byte_offset_to_position(range.end),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_and_undo_redo() {
        let mut model = TextModel::new("hello");
        model.set_selection(Selection::caret(Position::new(0, 5)));
        model.insert(" world");
        assert_eq!(model.text(), "hello world");
        assert!(model.can_undo());
        assert!(model.undo());
        assert_eq!(model.text(), "hello");
        assert!(model.can_redo());
        assert!(model.redo());
        assert_eq!(model.text(), "hello world");
    }

    #[test]
    fn multi_cursor_insert_and_backspace() {
        let mut model = TextModel::new("a\nb");
        model.set_selections(vec![
            Selection::caret(Position::new(0, 1)),
            Selection::caret(Position::new(1, 1)),
        ]);
        model.insert("!");
        assert_eq!(model.text(), "a!\nb!");
        assert_eq!(
            model.selections(),
            &[
                Selection::caret(Position::new(0, 2)),
                Selection::caret(Position::new(1, 2))
            ]
        );
        model.backspace();
        assert_eq!(model.text(), "a\nb");
    }

    #[test]
    fn replacement_across_lines_and_single_line_merge() {
        let mut model = TextModel::new("one\ntwo\nthree");
        model.apply_edits(vec![Replace::new(
            Position::new(0, 2),
            Position::new(1, 1),
            "X",
        )]);
        assert_eq!(model.text(), "onXwo\nthree");
        model.apply_edits(vec![Replace::new(
            Position::new(0, 0),
            Position::new(1, 0),
            "",
        )]);
        assert_eq!(model.text(), "three");
    }

    #[test]
    fn set_text_and_reset_manage_history() {
        let mut model = TextModel::new("old");
        model.set_text("new");
        assert_eq!(model.text(), "new");
        assert!(model.undo());
        assert_eq!(model.text(), "old");
        model.reset("fresh");
        assert_eq!(model.text(), "fresh");
        assert!(!model.can_undo());
        assert!(!model.is_dirty());
    }

    #[test]
    fn eol_round_trips() {
        let mut model = TextModel::new("a\nb");
        model.set_eol(Eol::Crlf);
        assert_eq!(model.text(), "a\r\nb");
        model.set_text("a\r\nb\r\nc");
        assert_eq!(model.document().lines, ["a", "b", "c"]);
        assert_eq!(model.text(), "a\r\nb\r\nc");
    }

    #[test]
    fn replace_all_is_undoable() {
        let mut model = TextModel::new("foo\nfoo");
        let count = model
            .replace_all(
                "foo",
                "bar",
                FindOptions {
                    case_sensitive: true,
                    whole_word: true,
                    regex: false,
                },
            )
            .unwrap();
        assert_eq!(count, 2);
        assert_eq!(model.text(), "bar\nbar");
        assert!(model.undo());
        assert_eq!(model.text(), "foo\nfoo");
    }

    #[test]
    fn trim_and_indent_convert() {
        let mut model = TextModel::new("if a {\n\tx();  \n}");
        model.convert_indentation(true);
        assert_eq!(model.text(), "if a {\n    x();  \n}");
        model.trim_trailing_whitespace();
        assert_eq!(model.text(), "if a {\n    x();\n}");
    }
}
