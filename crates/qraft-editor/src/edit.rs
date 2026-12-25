//! 可编辑文本模型：批量替换、撤销/重做、多光标与文档级操作。
//!
//! 编辑核心参考 rscode `editor/edit.rs` 与 `edit_stack.rs`（Apache-2.0）的
//! `AppliedEdit` 记录方式：一次替换记录“插入后起点 + 被删文本 + 插入文本”，
//! 撤销时反向替换，重做时正向替换，不保存整文档快照。

use std::ops::Range;

use crate::auto_closing::AutoClosedAction;
use crate::config::{Eol, Indentation};
use crate::cursor_ops::ColumnSelectData;
use crate::document::TextDocument;
use crate::folding::{FoldingModel, compute_fold_ranges};
use crate::indentation::{convert_line_indentation, guess_indentation};
use crate::search::{FindMatch, FindOptions, find_matches, replace_all_edits};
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

/// 最近一次编辑的类型；决定连续操作能否合并进同一步撤销（对齐上游 `EditOperationType`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditKind {
    #[default]
    Other,
    DeletingLeft,
    DeletingRight,
    TypingOther,
    TypingFirstSpace,
    TypingConsecutiveSpace,
}

impl EditKind {
    fn is_typing(self) -> bool {
        matches!(
            self,
            Self::TypingOther | Self::TypingFirstSpace | Self::TypingConsecutiveSpace
        )
    }

    fn is_space(self) -> bool {
        matches!(self, Self::TypingFirstSpace | Self::TypingConsecutiveSpace)
    }

    /// 两次操作之间是否必须开启新的撤销组（`shouldPushStackElementBetween`）。
    #[must_use]
    pub fn stop_between(previous: Self, next: Self) -> bool {
        if previous.is_typing() && !next.is_typing() {
            return true;
        }
        if previous == Self::TypingFirstSpace {
            return false;
        }
        previous != next && !(previous.is_space() && next.is_space())
    }
}

/// 最多保留的编辑日志条数（`MAX_LOGGED_EDITS`），供其他视图同步光标与折叠。
pub const MAX_LOGGED_EDITS: usize = 1000;

#[derive(Clone, Debug)]
struct UndoEntry {
    changes: Vec<AppliedChange>,
    before: Vec<Selection>,
    after: Vec<Selection>,
    before_alternative: u32,
    after_alternative: u32,
}

/// 编辑器文档模型。
#[derive(Clone, Debug)]
pub struct TextModel {
    pub(crate) document: TextDocument,
    version: u32,
    /// 替代版本号：撤销回到已保存版本时恢复，用于判断 dirty（`alternativeVersionId`）。
    alternative_version: u32,
    saved_alternative_version: u32,
    pub(crate) selections: Vec<Selection>,
    pub(crate) last_added_selection: usize,
    undo_stack: Vec<UndoEntry>,
    redo_stack: Vec<UndoEntry>,
    pub(crate) folding: FoldingModel,
    /// 每个光标上下移动时保留的目标列（anchor, head）。
    pub(crate) leftovers: Vec<(isize, isize)>,
    /// 最近一次列选择数据及其生成的选区。
    pub(crate) column_select: Option<(ColumnSelectData, Vec<Selection>)>,
    /// 最近一次编辑触及的首行；供语法缓存做增量失效。
    last_edit_line: usize,
    /// 折叠区间代次：仅在折叠结构真正变化时递增。
    folding_generation: u64,
    pub(crate) last_edit_kind: EditKind,
    /// 最近替换日志：(应用前版本, start, end, new_end, 起始行编辑前长度)。
    edits: Vec<(u32, Position, Position, Position, usize)>,
    /// 字节偏移替换日志：(应用前版本, start_byte, end_byte, new_end_byte)，供装饰等字节区间跟踪。
    byte_edits: Vec<(u32, usize, usize, usize)>,
    /// 自动闭合插入的闭符号记录。
    pub(crate) auto_closed: Vec<AutoClosedAction>,
    /// 选区锚点（`anchorSelect`）；随编辑跟踪。
    pub(crate) selection_anchor: Option<Position>,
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
            alternative_version: 1,
            saved_alternative_version: 1,
            selections: vec![Selection::caret(Position::default())],
            last_added_selection: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            folding,
            leftovers: Vec::new(),
            column_select: None,
            last_edit_line: 0,
            folding_generation: 1,
            last_edit_kind: EditKind::Other,
            edits: Vec::new(),
            byte_edits: Vec::new(),
            auto_closed: Vec::new(),
            selection_anchor: None,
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
            alternative_version: 1,
            saved_alternative_version: 1,
            selections: vec![Selection::caret(Position::default())],
            last_added_selection: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            folding,
            leftovers: Vec::new(),
            column_select: None,
            last_edit_line: 0,
            folding_generation: 1,
            last_edit_kind: EditKind::Other,
            edits: Vec::new(),
            byte_edits: Vec::new(),
            auto_closed: Vec::new(),
            selection_anchor: None,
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
        self.alternative_version != self.saved_alternative_version
    }

    pub fn mark_saved(&mut self) {
        self.saved_alternative_version = self.alternative_version;
        self.last_edit_kind = EditKind::Other;
    }

    /// 当前替代版本号（`getAlternativeVersionId`）。
    #[must_use]
    pub fn alternative_version_id(&self) -> u32 {
        self.alternative_version
    }

    /// 把给定替代版本标记为已保存版本。
    pub fn mark_saved_at(&mut self, alternative_version_id: u32) {
        self.saved_alternative_version = alternative_version_id;
        self.last_edit_kind = EditKind::Other;
    }

    /// 最近编辑类型。
    #[must_use]
    pub fn last_edit_kind(&self) -> EditKind {
        self.last_edit_kind
    }

    /// 自 `version` 以来的替换日志，按顺序给出 (start, end, new_end)；日志已覆盖不到时返回 `None`。
    #[must_use]
    pub fn edits_since(
        &self,
        version: u32,
    ) -> Option<impl Iterator<Item = (Position, Position, Position)> + '_> {
        let logged = version == self.version
            || self.edits.first().is_some_and(|(first, ..)| {
                *first < version || *first == version && self.edits.len() < MAX_LOGGED_EDITS
            });
        logged.then(|| {
            self.edits
                .iter()
                .filter(move |(edit_version, ..)| *edit_version >= version)
                .map(|&(_, start, end, new_end, _)| (start, end, new_end))
        })
    }

    /// 自 `version` 以来的字节偏移替换日志，按顺序给出 (start_byte, end_byte, new_end_byte)；日志已覆盖不到时返回 `None`。
    #[must_use]
    pub fn byte_edits_since(
        &self,
        version: u32,
    ) -> Option<impl Iterator<Item = (usize, usize, usize)> + '_> {
        let logged = version == self.version
            || self.byte_edits.first().is_some_and(|(first, ..)| {
                *first < version || *first == version && self.byte_edits.len() < MAX_LOGGED_EDITS
            });
        logged.then(|| {
            self.byte_edits
                .iter()
                .filter(move |(edit_version, ..)| *edit_version >= version)
                .map(|&(_, start, end, new_end)| (start, end, new_end))
        })
    }

    pub fn clear_edit_log(&mut self) {
        self.edits.clear();
        self.byte_edits.clear();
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
            self.alternative_version = self.alternative_version.wrapping_add(1);
            self.last_edit_kind = EditKind::Other;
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
        self.alternative_version = self.alternative_version.wrapping_add(1);
        self.saved_alternative_version = self.alternative_version;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.edits.clear();
        self.auto_closed.clear();
        self.last_edit_kind = EditKind::Other;
        self.leftovers.clear();
        self.column_select = None;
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
            self.finish_edit(
                changes,
                before,
                vec![Selection::caret(caret)],
                EditKind::Other,
            );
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

    /// 编辑前从视图同步选区：不改变最近编辑类型，保持连续输入合并撤销。
    pub fn set_selections_for_edit(&mut self, selections: Vec<Selection>) {
        self.apply_selections(selections);
    }

    /// 设置选区并归一化重叠。
    pub fn set_selections(&mut self, selections: Vec<Selection>) {
        self.apply_selections(selections);
        self.leftovers.clear();
        self.last_edit_kind = EditKind::Other;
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
        let kind = match text.chars().next() {
            Some(' ') if before.iter().all(Selection::is_empty) && text.chars().count() == 1 => {
                if self.last_edit_kind.is_space() {
                    EditKind::TypingConsecutiveSpace
                } else {
                    EditKind::TypingFirstSpace
                }
            }
            Some(_)
                if before.iter().all(Selection::is_empty)
                    && text.chars().count() == 1
                    && !text.contains(['\n', '\r']) =>
            {
                EditKind::TypingOther
            }
            _ => EditKind::Other,
        };
        self.finish_edit(changes, before, after, kind);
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
        self.finish_edit(changes, before, after, EditKind::Other);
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
        let indentation = self.document.indentation;
        let edits: Vec<_> = before
            .iter()
            .filter_map(|selection| {
                let (start, end) =
                    crate::cursor::delete_left_range(&self.document.lines, *selection, indentation);
                (start != end).then(|| (start, end, String::new()))
            })
            .collect();
        if edits.is_empty() {
            return;
        }
        let (changes, after) = self.apply_batch(edits, false);
        self.finish_edit(changes, before, after, EditKind::DeletingLeft);
    }

    /// 删除当前所有选区；没有选区时删除光标后一个字符。
    pub fn delete_forward(&mut self) {
        let before = self.selections.clone();
        let edits: Vec<_> = before
            .iter()
            .filter_map(|selection| {
                let (start, end) =
                    crate::cursor::delete_right_range(&self.document.lines, *selection);
                (start != end).then(|| (start, end, String::new()))
            })
            .collect();
        if edits.is_empty() {
            return;
        }
        let (changes, after) = self.apply_batch(edits, false);
        self.finish_edit(changes, before, after, EditKind::DeletingRight);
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
        let eol = self.document.eol;
        let start_byte = self.document.position_to_byte_with_eol(start, eol);
        let end_byte = self.document.position_to_byte_with_eol(end, eol);

        let start_byte_in_line =
            TextDocument::char_to_byte(self.document.line(start.line), start.column);
        let end_byte_in_line = TextDocument::char_to_byte(self.document.line(end.line), end.column);
        let prefix = self.document.line(start.line)[..start_byte_in_line].to_string();
        let suffix = self.document.line(end.line)[end_byte_in_line..].to_string();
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
        let shifted_anchor = self.selection_anchor.map(|anchor| {
            crate::anchor_select::anchor_after_edit(anchor, &self.document, start, end, &normalized)
        });
        self.document
            .lines
            .splice(start.line..=end.line, replacement);
        if self.document.lines.is_empty() {
            self.document.lines.push(String::new());
        }
        self.document.invalidate_line_index();
        let _ = self.document.line_count();
        self.selection_anchor = shifted_anchor.map(|anchor| clamp_position(&self.document, anchor));
        let start_line_len = self.document.lines[start.line].chars().count();
        let new_end = end_of(start, &normalized);
        let new_end_position = clamp_position(&self.document, new_end);
        let new_end_byte = self
            .document
            .position_to_byte_with_eol(new_end_position, eol);
        self.edits
            .push((self.version, start, end, new_end, start_line_len));
        if self.edits.len() > MAX_LOGGED_EDITS {
            self.edits.remove(0);
        }
        self.byte_edits
            .push((self.version, start_byte, end_byte, new_end_byte));
        if self.byte_edits.len() > MAX_LOGGED_EDITS {
            self.byte_edits.remove(0);
        }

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
        kind: EditKind,
    ) {
        if changes.is_empty() {
            return;
        }
        let previous_kind = self.last_edit_kind;
        self.last_edit_kind = kind;
        self.last_edit_line = changes
            .iter()
            .map(|change| change.start.line)
            .min()
            .unwrap_or(0);
        self.redo_stack.clear();
        let before_alternative = self.alternative_version;
        let after_alternative = before_alternative.wrapping_add(1);
        self.alternative_version = after_alternative;
        self.version = self.version.wrapping_add(1);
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
        let merge_kind = matches!(
            kind,
            EditKind::TypingOther
                | EditKind::TypingFirstSpace
                | EditKind::TypingConsecutiveSpace
                | EditKind::DeletingLeft
                | EditKind::DeletingRight
        );
        let merged = merge_kind
            && changes.len() == 1
            && !EditKind::stop_between(previous_kind, kind)
            && self.undo_stack.last_mut().is_some_and(|last| {
                if last.changes.len() != 1 || !merge_change(&mut last.changes[0], &changes[0]) {
                    return false;
                }
                last.after = after.clone();
                last.after_alternative = after_alternative;
                true
            });
        if !merged {
            self.undo_stack.push(UndoEntry {
                changes,
                before,
                after: after.clone(),
                before_alternative,
                after_alternative,
            });
        }
        self.apply_selections(after);
        self.leftovers.clear();
        self.column_select = None;
        if affects_folding {
            self.refresh_folding();
        }
    }

    /// 归一化并写入选区；不改变最近编辑类型。
    pub(crate) fn apply_selections(&mut self, mut selections: Vec<Selection>) {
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
        self.finish_edit(applied.clone(), before, after, EditKind::Other);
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
        self.finish_edit(applied.clone(), before, selections, EditKind::Other);
        applied
    }

    /// 按编辑后的字符偏移指定选区（供块注释等跨光标映射使用）。
    pub fn apply_edits_with_offsets(
        &mut self,
        edits: Vec<Replace>,
        selection_offsets: Vec<(usize, usize)>,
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
        if applied.is_empty() {
            return applied;
        }
        let selections = selection_offsets
            .into_iter()
            .map(|(anchor, head)| Selection {
                anchor: self.document.offset_to_position(anchor),
                head: self.document.offset_to_position(head),
            })
            .collect();
        self.finish_edit(applied.clone(), before, selections, EditKind::Other);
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
        self.version = self.version.wrapping_add(1);
        self.alternative_version = entry.before_alternative;
        self.last_edit_kind = EditKind::Other;
        self.redo_stack.push(UndoEntry {
            changes: entry.changes,
            before: entry.before.clone(),
            after: entry.after.clone(),
            before_alternative: entry.before_alternative,
            after_alternative: entry.after_alternative,
        });
        self.apply_selections(entry.before);
        self.leftovers.clear();
        self.column_select = None;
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
        self.version = self.version.wrapping_add(1);
        self.alternative_version = entry.after_alternative;
        self.last_edit_kind = EditKind::Other;
        self.undo_stack.push(UndoEntry {
            changes: entry.changes,
            before: entry.before.clone(),
            after: entry.after.clone(),
            before_alternative: entry.before_alternative,
            after_alternative: entry.after_alternative,
        });
        self.apply_selections(entry.after);
        self.leftovers.clear();
        self.column_select = None;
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

    /// 用给定文本替换全文并作为一步可撤销编辑写回（保留撤销栈与尽量保持选区）。
    pub fn replace_text_preserving_history(&mut self, text: &str) {
        let edits = text_diff_edits(&self.document, text);
        if !edits.is_empty() {
            self.apply_edits_tracked(edits);
        }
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
        let replacements =
            replace_all_edits(&self.document, query, replacement, options, preserve_case)?;
        let count = replacements.len();
        if count > 0 {
            let edits = replacements
                .into_iter()
                .map(|(range, text)| Replace::new(range.start, range.end, text))
                .collect();
            self.apply_edits_tracked(edits);
        }
        Ok(count)
    }

    /// 批量应用替换并让当前选区随编辑移动（用于注释、缩进转换、替换全部等整文改写）。
    pub fn apply_edits_tracked(&mut self, edits: Vec<Replace>) -> Vec<AppliedChange> {
        if edits.is_empty() {
            return Vec::new();
        }
        let before = self.selections.clone();
        let document = &self.document;
        let mut offsets: Vec<(usize, usize, usize)> = edits
            .iter()
            .map(|edit| {
                let start = document.position_to_offset(clamp_position(document, edit.start));
                let end = document.position_to_offset(clamp_position(document, edit.end));
                let text = normalize_text(&edit.text);
                (start, end.max(start), text.chars().count())
            })
            .collect();
        offsets.sort_by_key(|(start, end, _)| (*start, *end));
        let mapped: Vec<(usize, usize)> = before
            .iter()
            .map(|selection| {
                let stick = selection.is_empty();
                let anchor =
                    document.position_to_offset(clamp_position(document, selection.anchor));
                let head = document.position_to_offset(clamp_position(document, selection.head));
                (
                    map_offset(anchor, &offsets, stick),
                    map_offset(head, &offsets, stick),
                )
            })
            .collect();
        let input = edits
            .into_iter()
            .map(|edit| (edit.start, edit.end, edit.text))
            .collect();
        let (applied, _) = self.apply_batch(input, true);
        if applied.is_empty() {
            return applied;
        }
        let after: Vec<Selection> = mapped
            .iter()
            .map(|&(anchor, head)| Selection {
                anchor: self.document.offset_to_position(anchor),
                head: self.document.offset_to_position(head),
            })
            .collect();
        self.finish_edit(applied.clone(), before, after, EditKind::Other);
        applied
    }

    /// 缩进在空格/Tab 间转换。
    pub fn convert_indentation(&mut self, to_spaces: bool) {
        let tab_size = self.document.indentation.tab_size.max(1);
        let new_lines: Vec<String> = self
            .document
            .lines
            .iter()
            .map(|line| convert_line_indentation(line, to_spaces, tab_size))
            .collect();
        let edits = line_diff_edits(&self.document.lines, &new_lines);
        self.document.indentation.insert_spaces = to_spaces;
        if !edits.is_empty() {
            self.apply_edits_tracked(edits);
        }
    }

    /// 删除尾随空白。
    pub fn trim_trailing_whitespace(&mut self) {
        let edits: Vec<Replace> = self
            .document
            .lines
            .iter()
            .enumerate()
            .filter_map(|(line, text)| {
                let len = text.trim_end_matches([' ', '\t']).chars().count();
                let total = text.chars().count();
                (len < total).then(|| {
                    Replace::new(
                        Position::new(line, len),
                        Position::new(line, total),
                        String::new(),
                    )
                })
            })
            .collect();
        if !edits.is_empty() {
            self.apply_edits_tracked(edits);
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

/// 尝试把新变更合并进上一条同日 UndoEntry 的变更记录。
fn merge_change(old: &mut AppliedChange, new: &AppliedChange) -> bool {
    if old.removed.is_empty()
        && !old.inserted.is_empty()
        && new.removed.is_empty()
        && !new.inserted.is_empty()
    {
        if new.start != end_of(old.start, &old.inserted) {
            return false;
        }
        old.inserted.push_str(&new.inserted);
        return true;
    }
    if old.inserted.is_empty()
        && new.inserted.is_empty()
        && !old.removed.is_empty()
        && !new.removed.is_empty()
    {
        if new.start == old.start {
            old.removed.push_str(&new.removed);
            return true;
        }
        if end_of(new.start, &new.removed) == old.start {
            old.start = new.start;
            let mut combined = new.removed.clone();
            combined.push_str(&old.removed);
            old.removed = combined;
            return true;
        }
    }
    false
}

/// 把单个 edit 之内的偏移映射到编辑后的偏移；`start..end` 被替换为以 `new_end` 结尾的文本，
/// `stick_to_previous` 决定插入点边界归属。
#[must_use]
pub fn track_offset(
    offset: usize,
    start: usize,
    end: usize,
    new_end: usize,
    stick_to_previous: bool,
) -> usize {
    let new_len = new_end.saturating_sub(start);
    map_offset(offset, &[(start, end, new_len)], stick_to_previous)
}

/// 把原文档中的字符偏移映射到编辑后的字符偏移。
pub(crate) fn map_offset(
    offset: usize,
    edits: &[(usize, usize, usize)],
    stick_to_previous: bool,
) -> usize {
    let mut delta: isize = 0;
    for &(start, end, new_len) in edits {
        if offset < start {
            break;
        }
        if offset == start && start == end && stick_to_previous {
            break;
        }
        if offset <= end {
            let mapped = start as isize + delta + new_len as isize;
            return usize::try_from(mapped).unwrap_or(0);
        }
        delta += new_len as isize - (end as isize - start as isize);
    }
    usize::try_from(offset as isize + delta).unwrap_or(0)
}

/// 两段行数相同的文本之间的按行最小替换。
fn line_diff_edits(old: &[String], new: &[String]) -> Vec<Replace> {
    if old.len() != new.len() {
        return Vec::new();
    }
    let mut edits = Vec::new();
    for (line, (old_line, new_line)) in old.iter().zip(new).enumerate() {
        if old_line == new_line {
            continue;
        }
        let old_chars: Vec<char> = old_line.chars().collect();
        let new_chars: Vec<char> = new_line.chars().collect();
        let prefix = old_chars
            .iter()
            .zip(&new_chars)
            .take_while(|(a, b)| a == b)
            .count();
        let max_suffix = old_chars.len().min(new_chars.len()).saturating_sub(prefix);
        let suffix = old_chars
            .iter()
            .rev()
            .zip(new_chars.iter().rev())
            .take(max_suffix)
            .take_while(|(a, b)| a == b)
            .count();
        let old_end = old_chars.len() - suffix;
        let new_end = new_chars.len() - suffix;
        let replacement: String = new_chars[prefix..new_end].iter().collect();
        if old_end != prefix || !replacement.is_empty() {
            edits.push(Replace::new(
                Position::new(line, prefix),
                Position::new(line, old_end),
                replacement,
            ));
        }
    }
    edits
}

/// 任意两段文本之间的最小替换：行数相同时按行比较，否则按公共前后缀做一次整文替换。
fn text_diff_edits(document: &TextDocument, new_text: &str) -> Vec<Replace> {
    let new_norm = normalize_text(new_text);
    let new_lines: Vec<String> = new_norm.split('\n').map(str::to_string).collect();
    if new_lines.len() == document.lines.len() {
        return line_diff_edits(&document.lines, &new_lines);
    }
    let old_chars: Vec<char> = document.text_lf().chars().collect();
    let new_chars: Vec<char> = new_norm.chars().collect();
    let prefix = old_chars
        .iter()
        .zip(&new_chars)
        .take_while(|(a, b)| a == b)
        .count();
    let max_suffix = old_chars.len().min(new_chars.len()).saturating_sub(prefix);
    let suffix = old_chars
        .iter()
        .rev()
        .zip(new_chars.iter().rev())
        .take(max_suffix)
        .take_while(|(a, b)| a == b)
        .count();
    let old_end = old_chars.len() - suffix;
    let new_end = new_chars.len() - suffix;
    if prefix == old_end && new_end == prefix {
        return Vec::new();
    }
    let replacement: String = new_chars[prefix..new_end].iter().collect();
    vec![Replace::new(
        document.offset_to_position(prefix),
        document.offset_to_position(old_end),
        replacement,
    )]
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

    #[test]
    fn undo_back_to_saved_state_is_clean() {
        let mut model = TextModel::new("");
        model.insert("a");
        assert!(model.is_dirty());
        model.mark_saved();
        assert!(!model.is_dirty());
        model.insert("b");
        assert!(model.is_dirty());
        assert!(model.undo());
        assert!(!model.is_dirty(), "undo back to the saved text is clean");
        assert!(model.redo());
        assert!(model.is_dirty());
    }

    #[test]
    fn typing_grouping_stops_at_spaces_and_deletes_group() {
        let mut model = TextModel::new("");
        for ch in ["a", "b", " ", " ", "c"] {
            model.insert(ch);
        }
        assert!(model.undo());
        assert_eq!(model.text(), "ab  ");
        assert!(model.undo());
        assert_eq!(model.text(), "ab");
        assert!(model.undo());
        assert_eq!(model.text(), "");

        let mut model = TextModel::new("abc");
        model.set_selection(Selection::caret(Position::new(0, 3)));
        model.backspace();
        model.backspace();
        assert_eq!(model.text(), "a");
        assert!(model.undo());
        assert_eq!(model.text(), "abc", "consecutive backspaces undo together");

        let mut model = TextModel::new("abc");
        model.set_selection(Selection::caret(Position::new(0, 0)));
        model.delete_forward();
        model.delete_forward();
        assert_eq!(model.text(), "c");
        assert!(model.undo());
        assert_eq!(model.text(), "abc");
    }

    #[test]
    fn rewrites_keep_selections_instead_of_jumping_to_end() {
        let mut model = TextModel::with_config(
            "fn a() {\n    x;\n}",
            crate::config::LanguageConfig::for_id("rust"),
            Indentation::default(),
            None,
        );
        model.set_selection(Selection::caret(Position::new(1, 6)));
        model.toggle_line_comment();
        assert_eq!(model.document().line(1), "    // x;");
        assert_eq!(model.primary_selection().head, Position::new(1, 9));
        assert!(model.undo());
        assert_eq!(model.primary_selection().head, Position::new(1, 6));

        let mut model = TextModel::new("    x");
        model.set_selection(Selection::caret(Position::new(0, 5)));
        model.convert_indentation(false);
        assert_eq!(model.text(), "\tx");
        assert_eq!(model.primary_selection().head, Position::new(0, 2));

        let mut model = TextModel::new("ab   ");
        model.set_selection(Selection::caret(Position::new(0, 1)));
        model.trim_trailing_whitespace();
        assert_eq!(model.text(), "ab");
        assert_eq!(model.primary_selection().head, Position::new(0, 1));
    }

    #[test]
    fn replace_all_maps_selections_through_each_match() {
        let mut model = TextModel::new("foo\nfoo\nbar");
        model.set_selection(Selection::caret(Position::new(2, 1)));
        let count = model
            .replace_all(
                "foo",
                "barbar",
                FindOptions {
                    case_sensitive: true,
                    whole_word: false,
                    regex: false,
                },
            )
            .unwrap();
        assert_eq!(count, 2);
        assert_eq!(model.text(), "barbar\nbarbar\nbar");
        assert_eq!(model.primary_selection().head, Position::new(2, 1));
        assert!(model.undo());
        assert_eq!(model.text(), "foo\nfoo\nbar");
        assert_eq!(model.primary_selection().head, Position::new(2, 1));
    }

    #[test]
    fn byte_edit_log_tracks_offsets_like_decorations() {
        let mut model = TextModel::new("abc");
        let seen = model.version();
        assert!(model.byte_edits_since(seen).unwrap().next().is_none());
        model.set_selection(Selection::caret(Position::new(0, 1)));
        model.insert("X");
        let edits: Vec<_> = model.byte_edits_since(seen).unwrap().collect();
        assert_eq!(edits, vec![(1, 1, 2)]);
        assert_eq!(track_offset(1, 1, 1, 2, true), 1);
        assert_eq!(track_offset(1, 1, 1, 2, false), 2);
        assert_eq!(track_offset(2, 1, 1, 2, false), 3);
    }

    #[test]
    fn edit_log_records_replacements_and_version_bumps_once_per_edit() {
        let mut model = TextModel::new("hello");
        let seen = model.version();
        model.set_selection(Selection::caret(Position::new(0, 5)));
        model.insert(" world");
        assert_eq!(model.version(), seen + 1);
        let logged: Vec<_> = model.edits_since(seen).unwrap().collect();
        assert_eq!(
            logged,
            vec![(
                Position::new(0, 5),
                Position::new(0, 5),
                Position::new(0, 11)
            )]
        );
        model.apply_edits(vec![
            Replace::new(Position::new(0, 0), Position::new(0, 1), "H"),
            Replace::new(Position::new(0, 6), Position::new(0, 11), "Q"),
        ]);
        assert_eq!(model.version(), seen + 2);
        assert_eq!(model.text(), "Hello Q");
    }
}
