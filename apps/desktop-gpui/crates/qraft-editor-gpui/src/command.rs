//! 编辑器命令层：按键、菜单与外部 API 共用同一套 [`EditorCommand`]。
//!
//! 参考 rscode `editor/commands.rs` 与 VS Code 编辑器命令集，覆盖查找替换、行操作、
//! 多光标、扩选、评论、大小写、折叠与剪贴板；宿主可以调用 [`CodeEditorState::execute`]。

use gpui::{ClipboardItem, Context, Keystroke, Window};
use qraft_editor::search::{FindOptions, find_matches};
use qraft_editor::{CaseTransform, Position as ModelPosition, Selection, TextModel};

use super::{CodeEditorState, MultiCursorModifier, WhitespaceMode};

/// 编辑器命令。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorCommand {
    Undo,
    Redo,
    CursorUndo,
    CursorRedo,
    SelectAll,
    Copy,
    Cut,
    Paste,
    DeleteWordLeft,
    DeleteWordRight,
    DeleteInsideWord,
    DeleteWordPartLeft,
    DeleteWordPartRight,
    DeleteAllLeft,
    DeleteAllRight,
    MoveLinesUp,
    MoveLinesDown,
    MoveSelectedTextLeft,
    MoveSelectedTextRight,
    DuplicateLines,
    DeleteLines,
    JoinLines,
    CopyLinesUp,
    CopyLinesDown,
    DuplicateSelection,
    SortLinesAscending,
    SortLinesDescending,
    DeleteDuplicateLines,
    ReverseLines,
    InsertLineBefore,
    InsertLineAfter,
    InsertFinalNewLine,
    Transpose,
    TransposeLetters,
    InPlaceReplaceUp,
    InPlaceReplaceDown,
    IndentLines,
    OutdentLines,
    ToggleColumnSelection,
    ToggleMultiCursorModifier,
    ToggleMinimap,
    ToggleRenderWhitespace,
    ToggleRenderControlCharacter,
    JumpToBracket,
    SelectToBracket,
    SelectInsideBrackets,
    RemoveBrackets,
    ToggleLineComment,
    AddCommentLine,
    RemoveCommentLine,
    BlockComment,
    ReindentLines,
    ReindentSelectedLines,
    ExpandLineSelection,
    SelectLine,
    AddCursorAbove,
    AddCursorBelow,
    AddCursorToTop,
    AddCursorToBottom,
    InsertCursorAtEndOfEachLineSelected,
    CursorPageUp,
    CursorPageDown,
    CursorPageUpSelect,
    CursorPageDownSelect,
    CursorColumnSelectPageUp,
    CursorColumnSelectPageDown,
    FocusNextCursor,
    FocusPreviousCursor,
    RemoveSecondaryCursors,
    CancelSelection,
    ColumnSelectUp,
    ColumnSelectDown,
    ColumnSelectLeft,
    ColumnSelectRight,
    SelectNextOccurrence,
    SelectAllOccurrences,
    AddSelectionToPreviousFindMatch,
    MoveSelectionToNextFindMatch,
    MoveSelectionToPreviousFindMatch,
    SelectHighlights,
    ExpandSelection,
    ShrinkSelection,
    TransformUpper,
    TransformLower,
    TransformTitle,
    TransformSnake,
    TransformCamel,
    TransformPascal,
    TransformKebab,
    FoldAll,
    UnfoldAll,
    ToggleFold,
    Fold,
    Unfold,
    FoldRecursively,
    UnfoldRecursively,
    ToggleFoldRecursively,
    GoToParentFold,
    GoToPreviousFold,
    GoToNextFold,
    RemoveManualFoldingRanges,
    FoldAllExcept,
    UnfoldAllExcept,
    FoldAllMarkerRegions,
    UnfoldAllMarkerRegions,
    FoldAllBlockComments,
    FoldLevel(u8),
    CreateFoldingRangeFromSelection,
    ToggleWordWrap,
    Find,
    Replace,
    FindNext,
    FindPrevious,
    CloseFind,
    RemoveUnusualLineTerminators,
    ZoomIn,
    ZoomOut,
    ResetZoom,
    SetSelectionAnchor,
    GoToSelectionAnchor,
    SelectFromAnchorToCursor,
    CancelSelectionAnchor,
}

/// 根据按键解析命令；不认识的按键返回 `None`，交给文本输入处理。
#[must_use]
pub fn command_for_keystroke(keystroke: &Keystroke) -> Option<EditorCommand> {
    let key = keystroke.key.to_ascii_lowercase();
    let modifiers = keystroke.modifiers;
    let cmd = modifiers.control || modifiers.platform;
    let shift = modifiers.shift;
    let alt = modifiers.alt;
    match (key.as_str(), cmd, shift, alt) {
        ("f", true, false, false) => Some(EditorCommand::Find),
        ("h", true, false, false) => Some(EditorCommand::Replace),
        ("f3", false, false, true) => Some(EditorCommand::SelectHighlights),
        ("f3", _, true, _) => Some(EditorCommand::FindPrevious),
        ("f3", _, false, _) => Some(EditorCommand::FindNext),
        ("d", true, false, false) => Some(EditorCommand::SelectNextOccurrence),
        ("i", false, true, true) => Some(EditorCommand::InsertCursorAtEndOfEachLineSelected),
        ("l", true, true, false) => Some(EditorCommand::SelectAllOccurrences),
        ("l", true, false, false) => Some(EditorCommand::ExpandLineSelection),
        ("enter" | "return", true, false, false) => Some(EditorCommand::InsertLineAfter),
        ("enter" | "return", true, true, false) => Some(EditorCommand::InsertLineBefore),
        ("a", false, true, true) => Some(EditorCommand::BlockComment),
        ("k", true, true, false) => Some(EditorCommand::DeleteLines),
        ("[", true, true, false) => Some(EditorCommand::Fold),
        ("]", true, true, false) => Some(EditorCommand::Unfold),
        ("/", true, _, _) => Some(EditorCommand::ToggleLineComment),
        ("z", false, _, true) => Some(EditorCommand::ToggleWordWrap),
        ("z", true, false, false) => Some(EditorCommand::Undo),
        ("z", true, true, false) | ("y", true, false, false) => Some(EditorCommand::Redo),
        ("u", true, false, false) => Some(EditorCommand::CursorUndo),
        ("u", true, true, false) => Some(EditorCommand::CursorRedo),
        ("a", true, false, false) => Some(EditorCommand::SelectAll),
        ("c", true, false, false) => Some(EditorCommand::Copy),
        ("x", true, false, false) => Some(EditorCommand::Cut),
        ("v", true, false, false) => Some(EditorCommand::Paste),
        ("backspace", true, false, false) => Some(EditorCommand::DeleteWordLeft),
        ("delete", true, false, false) => Some(EditorCommand::DeleteWordRight),
        ("backspace", true, false, true) => Some(EditorCommand::DeleteWordPartLeft),
        ("delete", true, false, true) => Some(EditorCommand::DeleteWordPartRight),
        ("arrowup" | "up", true, true, true) => Some(EditorCommand::ColumnSelectUp),
        ("arrowdown" | "down", true, true, true) => Some(EditorCommand::ColumnSelectDown),
        ("arrowleft" | "left", true, true, true) => Some(EditorCommand::ColumnSelectLeft),
        ("arrowright" | "right", true, true, true) => Some(EditorCommand::ColumnSelectRight),
        ("arrowup" | "up", false, false, true) => Some(EditorCommand::MoveLinesUp),
        ("arrowdown" | "down", false, false, true) => Some(EditorCommand::MoveLinesDown),
        ("arrowup" | "up", false, true, true) => Some(EditorCommand::CopyLinesUp),
        ("arrowdown" | "down", false, true, true) => Some(EditorCommand::CopyLinesDown),
        ("arrowup" | "up", true, false, true) => Some(EditorCommand::AddCursorAbove),
        ("arrowdown" | "down", true, false, true) => Some(EditorCommand::AddCursorBelow),
        ("pageup", false, false, false) => Some(EditorCommand::CursorPageUp),
        ("pagedown", false, false, false) => Some(EditorCommand::CursorPageDown),
        ("pageup", false, true, false) => Some(EditorCommand::CursorPageUpSelect),
        ("pagedown", false, true, false) => Some(EditorCommand::CursorPageDownSelect),
        ("pageup", _, true, true) => Some(EditorCommand::CursorColumnSelectPageUp),
        ("pagedown", _, true, true) => Some(EditorCommand::CursorColumnSelectPageDown),
        ("arrowright" | "right", false, true, true) => Some(EditorCommand::ExpandSelection),
        ("arrowleft" | "left", false, true, true) => Some(EditorCommand::ShrinkSelection),
        ("=" | "+", true, false, false) => Some(EditorCommand::ZoomIn),
        ("-" | "_", true, false, false) => Some(EditorCommand::ZoomOut),
        ("0", true, false, false) => Some(EditorCommand::ResetZoom),
        ("\\", true, true, false) => Some(EditorCommand::JumpToBracket),
        ("\\", true, true, true) => Some(EditorCommand::SelectToBracket),
        _ => None,
    }
}

/// 智能扩选状态：上下扩展时保留候选栈。
#[derive(Clone, Debug)]
pub(crate) struct SmartSelectState {
    pub(crate) ranges: Vec<Selection>,
    pub(crate) index: usize,
}

impl CodeEditorState {
    /// 执行命令；返回是否处理成功。
    pub fn execute(
        &mut self,
        command: EditorCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match command {
            EditorCommand::Undo => {
                self.undo(cx);
                true
            }
            EditorCommand::Redo => {
                self.redo(cx);
                true
            }
            EditorCommand::CursorUndo => self.cursor_undo(cx),
            EditorCommand::CursorRedo => self.cursor_redo(cx),
            EditorCommand::SelectAll => {
                self.select_all(cx);
                true
            }
            EditorCommand::Copy => {
                self.copy_selections(cx);
                true
            }
            EditorCommand::Cut => self.cut_selections(cx),
            EditorCommand::Paste => self.paste_clipboard(cx),
            EditorCommand::DeleteWordLeft => self.model_path(|m| m.delete_word_left(), cx),
            EditorCommand::DeleteWordRight => self.model_path(|m| m.delete_word_right(), cx),
            EditorCommand::DeleteInsideWord => self.model_path(|m| m.delete_inside_word(false), cx),
            EditorCommand::DeleteWordPartLeft => self.model_path(|m| m.delete_word_part_left(), cx),
            EditorCommand::DeleteWordPartRight => {
                self.model_path(|m| m.delete_word_part_right(), cx)
            }
            EditorCommand::DeleteAllLeft => self.model_path(|m| m.delete_all_left(), cx),
            EditorCommand::DeleteAllRight => self.model_path(|m| m.delete_all_right(), cx),
            EditorCommand::MoveLinesUp => self.model_path(|m| m.move_lines(false), cx),
            EditorCommand::MoveLinesDown => self.model_path(|m| m.move_lines(true), cx),
            EditorCommand::MoveSelectedTextLeft => {
                self.model_path(|m| m.move_selected_text(true), cx)
            }
            EditorCommand::MoveSelectedTextRight => {
                self.model_path(|m| m.move_selected_text(false), cx)
            }
            EditorCommand::DuplicateLines => self.model_path(TextModel::duplicate_lines, cx),
            EditorCommand::DeleteLines => self.model_path(TextModel::delete_lines, cx),
            EditorCommand::JoinLines => self.model_path(TextModel::join_lines, cx),
            EditorCommand::CopyLinesUp => self.model_path(|m| m.copy_lines(false), cx),
            EditorCommand::CopyLinesDown => self.model_path(|m| m.copy_lines(true), cx),
            EditorCommand::DuplicateSelection => {
                self.model_path(TextModel::duplicate_selection, cx)
            }
            EditorCommand::SortLinesAscending => self.model_path(|m| m.sort_lines(false), cx),
            EditorCommand::SortLinesDescending => self.model_path(|m| m.sort_lines(true), cx),
            EditorCommand::DeleteDuplicateLines => {
                self.model_path(TextModel::delete_duplicate_lines, cx)
            }
            EditorCommand::ReverseLines => self.model_path(TextModel::reverse_lines, cx),
            EditorCommand::InsertLineBefore => self.model_path(TextModel::insert_line_before, cx),
            EditorCommand::InsertLineAfter => self.model_path(TextModel::insert_line_after, cx),
            EditorCommand::InsertFinalNewLine => {
                self.model_path(TextModel::insert_final_new_line, cx)
            }
            EditorCommand::Transpose => self.model_path(TextModel::transpose, cx),
            EditorCommand::TransposeLetters => self.model_path(TextModel::transpose_letters, cx),
            EditorCommand::InPlaceReplaceUp => self.model_path(|m| m.in_place_replace(false), cx),
            EditorCommand::InPlaceReplaceDown => self.model_path(|m| m.in_place_replace(true), cx),
            EditorCommand::IndentLines => self.model_path(|m| m.indent_lines(false), cx),
            EditorCommand::OutdentLines => self.model_path(|m| m.indent_lines(true), cx),
            EditorCommand::ToggleColumnSelection => {
                let on = !self.column_selection_mode;
                self.column_selection_mode = on;
                self.cursor_model_op(cx, |model| {
                    model.column_selection_mode_changed(on);
                });
                cx.notify();
                true
            }
            EditorCommand::ToggleMultiCursorModifier => {
                let next = match self.multi_cursor_modifier {
                    MultiCursorModifier::Alt => MultiCursorModifier::CtrlCmd,
                    MultiCursorModifier::CtrlCmd => MultiCursorModifier::Alt,
                };
                self.set_multi_cursor_modifier(next, cx);
                true
            }
            EditorCommand::ToggleMinimap => {
                self.show_minimap = !self.show_minimap;
                cx.notify();
                true
            }
            EditorCommand::ToggleRenderWhitespace => {
                let next = if self.whitespace_mode == WhitespaceMode::None {
                    WhitespaceMode::All
                } else {
                    WhitespaceMode::None
                };
                self.set_whitespace_mode(next, cx);
                true
            }
            EditorCommand::ToggleRenderControlCharacter => {
                let next = !self.render_control_characters;
                self.set_render_control_characters(next, cx);
                true
            }
            EditorCommand::JumpToBracket => {
                self.cursor_model_op(cx, |model| {
                    model.jump_to_bracket();
                });
                true
            }
            EditorCommand::SelectToBracket => {
                self.cursor_model_op(cx, |model| {
                    model.select_to_bracket(true);
                });
                true
            }
            EditorCommand::SelectInsideBrackets => {
                self.cursor_model_op(cx, |model| {
                    model.select_to_bracket(false);
                });
                true
            }
            EditorCommand::RemoveBrackets => self.model_path(TextModel::remove_brackets, cx),
            EditorCommand::ToggleLineComment => self.toggle_comment(cx),
            EditorCommand::AddCommentLine => self.model_path(
                |m| m.comment_lines(qraft_editor::LineCommentKind::ForceAdd, true, true),
                cx,
            ),
            EditorCommand::RemoveCommentLine => self.model_path(
                |m| m.comment_lines(qraft_editor::LineCommentKind::ForceRemove, true, true),
                cx,
            ),
            EditorCommand::BlockComment => self.model_path(|m| m.block_comment(true), cx),
            EditorCommand::ReindentLines => {
                let lines = self.model.line_count();
                self.model_path(
                    |m| {
                        m.reindent_lines(
                            0,
                            lines.saturating_sub(1),
                            qraft_editor::AutoIndentStrategy::Full,
                        )
                    },
                    cx,
                )
            }
            EditorCommand::ReindentSelectedLines => self.model_path(
                |m| m.reindent_selected_lines(qraft_editor::AutoIndentStrategy::Full),
                cx,
            ),
            EditorCommand::ExpandLineSelection => {
                self.cursor_model_op(cx, |model| model.expand_line_selection());
                true
            }
            EditorCommand::SelectLine => {
                self.select_lines(cx);
                true
            }
            EditorCommand::AddCursorAbove => {
                self.cursor_model_op(cx, |model| {
                    model.insert_cursors_vertically(false);
                });
                true
            }
            EditorCommand::AddCursorBelow => {
                self.cursor_model_op(cx, |model| {
                    model.insert_cursors_vertically(true);
                });
                true
            }
            EditorCommand::AddCursorToTop => {
                self.cursor_model_op(cx, |model| {
                    model.add_cursors_to_edge(false);
                });
                true
            }
            EditorCommand::AddCursorToBottom => {
                self.cursor_model_op(cx, |model| {
                    model.add_cursors_to_edge(true);
                });
                true
            }
            EditorCommand::InsertCursorAtEndOfEachLineSelected => {
                self.cursor_model_op(cx, |model| {
                    model.insert_cursors_at_line_ends();
                });
                true
            }
            EditorCommand::CursorPageUp => self.move_selection_page(false, false, cx),
            EditorCommand::CursorPageDown => self.move_selection_page(true, false, cx),
            EditorCommand::CursorPageUpSelect => self.move_selection_page(false, true, cx),
            EditorCommand::CursorPageDownSelect => self.move_selection_page(true, true, cx),
            EditorCommand::CursorColumnSelectPageUp => self.column_select_page(false, cx),
            EditorCommand::CursorColumnSelectPageDown => self.column_select_page(true, cx),
            EditorCommand::FocusNextCursor => {
                self.cursor_model_op(cx, |model| {
                    model.focus_next_cursor(true);
                });
                true
            }
            EditorCommand::FocusPreviousCursor => {
                self.cursor_model_op(cx, |model| {
                    model.focus_next_cursor(false);
                });
                true
            }
            EditorCommand::RemoveSecondaryCursors => {
                self.cursor_model_op(cx, |model| {
                    model.remove_secondary_cursors();
                });
                true
            }
            EditorCommand::CancelSelection => {
                self.cursor_model_op(cx, |model| {
                    model.cancel_selection();
                });
                true
            }
            EditorCommand::ColumnSelectUp => {
                self.cursor_model_op(cx, |model| {
                    model.column_select_vertically(false, 1);
                });
                true
            }
            EditorCommand::ColumnSelectDown => {
                self.cursor_model_op(cx, |model| {
                    model.column_select_vertically(true, 1);
                });
                true
            }
            EditorCommand::ColumnSelectLeft => {
                self.cursor_model_op(cx, |model| {
                    model.column_select_horizontally(false);
                });
                true
            }
            EditorCommand::ColumnSelectRight => {
                self.cursor_model_op(cx, |model| {
                    model.column_select_horizontally(true);
                });
                true
            }
            EditorCommand::SelectNextOccurrence => {
                self.select_next_occurrence(cx);
                true
            }
            EditorCommand::SelectAllOccurrences | EditorCommand::SelectHighlights => {
                self.select_all_occurrences(cx);
                true
            }
            EditorCommand::AddSelectionToPreviousFindMatch => {
                self.select_previous_occurrence(cx);
                true
            }
            EditorCommand::MoveSelectionToNextFindMatch => {
                self.move_selection_to_match(true, cx);
                true
            }
            EditorCommand::MoveSelectionToPreviousFindMatch => {
                self.move_selection_to_match(false, cx);
                true
            }
            EditorCommand::ExpandSelection => {
                self.smart_select(true, cx);
                true
            }
            EditorCommand::ShrinkSelection => {
                self.smart_select(false, cx);
                true
            }
            EditorCommand::TransformUpper => {
                self.model_path(|m| m.transform_case(CaseTransform::Upper), cx)
            }
            EditorCommand::TransformLower => {
                self.model_path(|m| m.transform_case(CaseTransform::Lower), cx)
            }
            EditorCommand::TransformTitle => {
                self.model_path(|m| m.transform_case(CaseTransform::Title), cx)
            }
            EditorCommand::TransformSnake => {
                self.model_path(|m| m.transform_case(CaseTransform::Snake), cx)
            }
            EditorCommand::TransformCamel => {
                self.model_path(|m| m.transform_case(CaseTransform::Camel), cx)
            }
            EditorCommand::TransformPascal => {
                self.model_path(|m| m.transform_case(CaseTransform::Pascal), cx)
            }
            EditorCommand::TransformKebab => {
                self.model_path(|m| m.transform_case(CaseTransform::Kebab), cx)
            }
            EditorCommand::FoldAll => {
                self.fold_all(cx);
                true
            }
            EditorCommand::UnfoldAll => {
                self.unfold_all(cx);
                true
            }
            EditorCommand::ToggleFold => {
                self.toggle_fold_at_cursor(cx);
                true
            }
            EditorCommand::Fold => {
                let line = self.primary_selection().head.line;
                self.set_folded(line, true, cx);
                true
            }
            EditorCommand::Unfold => {
                let line = self.primary_selection().head.line;
                self.set_folded(line, false, cx);
                true
            }
            EditorCommand::FoldRecursively
            | EditorCommand::UnfoldRecursively
            | EditorCommand::ToggleFoldRecursively => self.fold_recursively(command, cx),
            EditorCommand::GoToParentFold => {
                self.goto_fold_line(qraft_editor::parent_fold_line, cx)
            }
            EditorCommand::GoToPreviousFold => {
                self.goto_fold_line(qraft_editor::previous_fold_line, cx)
            }
            EditorCommand::GoToNextFold => self.goto_fold_line(qraft_editor::next_fold_line, cx),
            EditorCommand::RemoveManualFoldingRanges => {
                let selections = self.selections.clone();
                self.folding.remove_manual_ranges(&selections);
                self.clamp_selections();
                self.clamp_scroll();
                cx.notify();
                true
            }
            EditorCommand::FoldAllExcept | EditorCommand::UnfoldAllExcept => {
                let collapse = matches!(command, EditorCommand::FoldAllExcept);
                let lines: Vec<usize> = self
                    .selections
                    .iter()
                    .map(|selection| selection.start().line)
                    .collect();
                qraft_editor::set_collapse_state_for_rest(&mut self.folding, collapse, &lines);
                self.fold_state_changed(cx);
                true
            }
            EditorCommand::FoldAllMarkerRegions | EditorCommand::UnfoldAllMarkerRegions => {
                let collapse = matches!(command, EditorCommand::FoldAllMarkerRegions);
                self.fold_marker_regions(collapse, cx)
            }
            EditorCommand::FoldAllBlockComments => self.fold_block_comments(cx),
            EditorCommand::FoldLevel(level) => {
                if !(1..=7).contains(&level) {
                    return false;
                }
                let lines: Vec<usize> = self
                    .selections
                    .iter()
                    .map(|selection| selection.start().line)
                    .collect();
                qraft_editor::set_collapse_state_at_level(
                    &mut self.folding,
                    usize::from(level),
                    true,
                    &lines,
                );
                self.fold_state_changed(cx);
                true
            }
            EditorCommand::CreateFoldingRangeFromSelection => self.fold_selection_ranges(cx),
            EditorCommand::ToggleWordWrap => {
                let wrap = !self.soft_wrap;
                self.set_soft_wrap(wrap, window, cx);
                true
            }
            EditorCommand::Find => {
                self.open_find(false, cx);
                true
            }
            EditorCommand::Replace => {
                self.open_find(true, cx);
                true
            }
            EditorCommand::FindNext => {
                self.find_step(true, cx);
                true
            }
            EditorCommand::FindPrevious => {
                self.find_step(false, cx);
                true
            }
            EditorCommand::CloseFind => {
                self.close_find(cx);
                true
            }
            EditorCommand::RemoveUnusualLineTerminators => self.remove_unusual_line_terminators(cx),
            EditorCommand::ZoomIn => self.zoom_in(cx),
            EditorCommand::ZoomOut => self.zoom_out(cx),
            EditorCommand::ResetZoom => self.reset_zoom(cx),
            EditorCommand::SetSelectionAnchor => {
                let selections = self.selections.clone();
                let mut inner = self.model.borrow_mut();
                inner.text.set_selections_for_edit(selections);
                inner.text.set_selection_anchor();
                drop(inner);
                cx.notify();
                true
            }
            EditorCommand::GoToSelectionAnchor => {
                self.cursor_model_op(cx, |model| model.go_to_selection_anchor());
                true
            }
            EditorCommand::SelectFromAnchorToCursor => {
                self.cursor_model_op(cx, |model| model.select_from_anchor_to_cursor());
                true
            }
            EditorCommand::CancelSelectionAnchor => {
                self.model.borrow_mut().text.clear_selection_anchor();
                cx.notify();
                true
            }
        }
    }

    fn model_path(
        &mut self,
        op: impl FnOnce(&mut TextModel) -> bool,
        cx: &mut Context<Self>,
    ) -> bool {
        self.model_op(cx, op)
    }

    fn page_lines(&self) -> usize {
        let line_height = f32::from(self.frame.line_height).max(1.0);
        let rows = (f32::from(self.frame.viewport.height) / line_height).floor() as usize;
        rows.saturating_sub(1).max(1)
    }

    fn move_selection_page(&mut self, down: bool, select: bool, cx: &mut Context<Self>) -> bool {
        let page = self.page_lines();
        self.cursor_model_op(cx, |model| model.move_vertically(down, select, page));
        true
    }

    fn column_select_page(&mut self, down: bool, cx: &mut Context<Self>) -> bool {
        let page = self.page_lines();
        self.cursor_model_op(cx, |model| {
            model.column_select_vertically(down, page);
        });
        true
    }

    fn fold_recursively(&mut self, command: EditorCommand, cx: &mut Context<Self>) -> bool {
        let line = self.primary_selection().head.line;
        let Some(index) = self
            .folding
            .fold_starting_at(line)
            .or_else(|| self.folding.regions.find_range(line))
        else {
            return false;
        };
        let target = self.folding.regions.get(index).clone();
        let collapse = match command {
            EditorCommand::FoldRecursively => true,
            EditorCommand::UnfoldRecursively => false,
            _ => !target.collapsed,
        };
        let candidates: Vec<usize> = self
            .folding
            .regions
            .ranges()
            .iter()
            .enumerate()
            .filter(|(_, range)| range.start >= target.start && range.end <= target.end)
            .map(|(candidate, _)| candidate)
            .collect();
        for candidate in candidates {
            self.folding.set_collapsed(candidate, collapse);
        }
        self.clamp_selections();
        self.clamp_scroll();
        cx.notify();
        true
    }

    fn fold_state_changed(&mut self, cx: &mut Context<Self>) {
        self.clamp_selections();
        self.clamp_scroll();
        cx.notify();
    }

    fn fold_marker_regions(&mut self, collapse: bool, cx: &mut Context<Self>) -> bool {
        let typed = self
            .folding
            .regions
            .ranges()
            .iter()
            .any(|range| range.kind.as_deref() == Some("region"));
        if typed {
            qraft_editor::set_collapse_state_for_type(&mut self.folding, "region", collapse);
        } else {
            let headers = self.section_headers();
            let mut targets = Vec::new();
            for header in headers.iter() {
                if let Some(index) = self.folding.regions.find_range(header.start.line)
                    && self.folding.regions.get(index).start == header.start.line
                {
                    targets.push(index);
                }
            }
            for index in targets {
                self.folding.set_collapsed(index, collapse);
            }
        }
        self.fold_state_changed(cx);
        true
    }

    fn fold_block_comments(&mut self, cx: &mut Context<Self>) -> bool {
        let (ranges, max_line) = {
            let inner = self.model.borrow();
            let document = inner.text.document();
            let Some((open, close)) = document.language.block_comment.as_ref() else {
                return false;
            };
            let lines = document.lines();
            let mut ranges = Vec::new();
            let mut line = 0;
            while line < lines.len() {
                let trimmed = lines[line].trim_start();
                if let Some(rest) = trimmed.strip_prefix(open)
                    && !rest.contains(close.as_str())
                {
                    let mut end = line + 1;
                    while end < lines.len() && !lines[end].contains(close.as_str()) {
                        end += 1;
                    }
                    if end < lines.len() {
                        ranges.push(qraft_editor::FoldRange {
                            start: line,
                            end,
                            kind: Some("comment".to_string()),
                            collapsed: true,
                            source: qraft_editor::FoldSource::Provider,
                        });
                        line = end + 1;
                        continue;
                    }
                }
                line += 1;
            }
            (ranges, document.line_count().saturating_sub(1))
        };
        if ranges.is_empty() {
            return false;
        }
        let mut combined: Vec<qraft_editor::FoldRange> = self
            .folding
            .regions
            .ranges()
            .iter()
            .filter(|range| {
                !ranges
                    .iter()
                    .any(|comment| comment.start <= range.start && range.end <= comment.end)
            })
            .cloned()
            .collect();
        combined.extend(ranges);
        combined.sort_by_key(|range| (range.start, std::cmp::Reverse(range.end)));
        let merged =
            qraft_editor::FoldingRegions::sanitize_and_merge(&combined, &[], max_line, None);
        self.folding.regions = qraft_editor::FoldingRegions::new(merged);
        self.fold_state_changed(cx);
        true
    }

    fn fold_selection_ranges(&mut self, cx: &mut Context<Self>) -> bool {
        let mut manual = Vec::new();
        for selection in &self.selections {
            let (start, end) = (selection.start(), selection.end());
            let end_line = if end.column == 0 && end.line > start.line {
                end.line - 1
            } else {
                end.line
            };
            if end_line > start.line {
                manual.push(qraft_editor::FoldRange {
                    start: start.line,
                    end: end_line,
                    kind: None,
                    collapsed: true,
                    source: qraft_editor::FoldSource::UserDefined,
                });
            }
        }
        if manual.is_empty() {
            return false;
        }
        manual.sort_by_key(|range| range.start);
        let max_line = self.folding.line_count().saturating_sub(1);
        let merged = qraft_editor::FoldingRegions::sanitize_and_merge(
            self.folding.regions.ranges(),
            &manual,
            max_line,
            None,
        );
        self.folding.regions = qraft_editor::FoldingRegions::new(merged);
        let caret = manual[0].start;
        self.set_selections_raw(vec![Selection::caret(ModelPosition::new(caret, 0))], cx);
        self.fold_state_changed(cx);
        true
    }

    fn goto_fold_line(
        &mut self,
        step: fn(usize, &qraft_editor::FoldingModel) -> Option<usize>,
        cx: &mut Context<Self>,
    ) -> bool {
        let line = self.primary_selection().head.line;
        let Some(target) = step(line, &self.folding) else {
            return false;
        };
        self.cursor_model_op(cx, |model| {
            model.move_to(ModelPosition::new(target, 0), false);
        });
        true
    }

    fn copy_selections(&mut self, cx: &mut Context<Self>) {
        let copied = self.clipboard_copy_text(true);
        if !copied.text.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(copied.text));
        }
    }

    fn cut_selections(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.editable() {
            return false;
        }
        let copied = self.clipboard_copy_text(true);
        if copied.text.is_empty() {
            return false;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(copied.text));
        let all_empty = self.selections.iter().all(Selection::is_empty);
        if all_empty {
            self.model_path(TextModel::delete_lines, cx)
        } else {
            self.model_path(
                |model| {
                    let before = model.text_lf();
                    model.backspace();
                    model.text_lf() != before
                },
                cx,
            )
        }
    }

    fn paste_clipboard(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.editable() {
            return false;
        }
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return false;
        };
        self.paste_text(&text, cx)
    }

    fn selections_clipboard_text(&self) -> String {
        let inner = self.model.borrow();
        let document = inner.text.document();
        let text = document.text_lf_cached();
        let mut parts = Vec::new();
        for selection in &self.selections {
            if selection.is_empty() {
                continue;
            }
            let start = document.position_to_offset(selection.start());
            let end = document.position_to_offset(selection.end());
            let start_byte = char_to_byte(&text, start);
            let end_byte = char_to_byte(&text, end);
            parts.push(text[start_byte..end_byte].to_string());
        }
        parts.join("\n")
    }

    fn toggle_comment(&mut self, cx: &mut Context<Self>) -> bool {
        self.model_op(cx, |model| {
            let before = model.text_lf();
            model.toggle_line_comment();
            model.text_lf() != before
        })
    }

    fn select_lines(&mut self, cx: &mut Context<Self>) {
        let selections: Vec<Selection> = {
            let inner = self.model.borrow();
            let document = inner.text.document();
            self.selections
                .iter()
                .map(|selection| {
                    let start_line = selection.start().line;
                    let end = selection.end();
                    let end_line = if end.column == 0 && end.line > start_line {
                        end.line - 1
                    } else {
                        end.line
                    };
                    Selection {
                        anchor: ModelPosition::new(start_line, 0),
                        head: ModelPosition::new(end_line, document.line_len(end_line)),
                    }
                })
                .collect()
        };
        self.selections = selections;
        self.normalize_state_selections();
        cx.notify();
    }

    fn select_next_occurrence(&mut self, cx: &mut Context<Self>) {
        let Some(selection) = self.selections.first().copied() else {
            return;
        };
        let (query, already_selected) = if selection.is_empty() {
            let word = {
                let inner = self.model.borrow();
                word_selection_at(inner.text.document(), selection.head)
            };
            let Some(word) = word else {
                return;
            };
            self.selections = vec![word];
            self.normalize_state_selections();
            cx.notify();
            return;
        } else {
            let text = self.selection_text(selection);
            (text, true)
        };
        if !already_selected || query.is_empty() {
            return;
        }
        let matches = {
            let inner = self.model.borrow();
            find_matches(
                inner.text.document(),
                &query,
                FindOptions {
                    case_sensitive: true,
                    whole_word: false,
                    regex: false,
                },
            )
        };
        let Ok(matches) = matches else {
            return;
        };
        let current_end = selection.end();
        let next = matches
            .iter()
            .map(|matched| Selection {
                anchor: matched.start,
                head: matched.end,
            })
            .find(|candidate| {
                candidate.start() >= current_end
                    && !self.selections.iter().any(|existing| existing == candidate)
            })
            .or_else(|| {
                matches
                    .iter()
                    .map(|matched| Selection {
                        anchor: matched.start,
                        head: matched.end,
                    })
                    .find(|candidate| !self.selections.iter().any(|existing| existing == candidate))
            });
        if let Some(next) = next {
            self.selections.push(next);
            self.normalize_state_selections();
            cx.notify();
        }
    }

    /// `AddSelectionToPreviousFindMatch`：把上一个匹配加入多光标（反向查找并回绕）。
    fn select_previous_occurrence(&mut self, cx: &mut Context<Self>) {
        let Some(selection) = self.selections.last().copied() else {
            return;
        };
        let query = if selection.is_empty() {
            let word = {
                let inner = self.model.borrow();
                word_selection_at(inner.text.document(), selection.head)
            };
            let Some(word) = word else {
                return;
            };
            self.selections.push(word);
            self.normalize_state_selections();
            cx.notify();
            return;
        } else {
            self.selection_text(selection)
        };
        if query.is_empty() {
            return;
        }
        let matches = {
            let inner = self.model.borrow();
            find_matches(
                inner.text.document(),
                &query,
                FindOptions {
                    case_sensitive: true,
                    whole_word: false,
                    regex: false,
                },
            )
        };
        let Ok(matches) = matches else {
            return;
        };
        let candidates: Vec<Selection> = matches
            .into_iter()
            .map(|matched| Selection {
                anchor: matched.start,
                head: matched.end,
            })
            .collect();
        let current_start = selection.start();
        let previous = candidates
            .iter()
            .rev()
            .copied()
            .find(|candidate| {
                candidate.end() <= current_start && !self.selections.contains(candidate)
            })
            .or_else(|| {
                candidates
                    .iter()
                    .rev()
                    .copied()
                    .find(|candidate| !self.selections.contains(candidate))
            });
        if let Some(previous) = previous {
            self.selections.push(previous);
            self.normalize_state_selections();
            cx.notify();
        }
    }

    /// `MoveSelectionToNextFindMatch` / `MoveSelectionToPreviousFindMatch`：把最后（主）选区
    /// 移到相邻匹配；空选区先展开为所在单词。找不到时保持不变。
    fn move_selection_to_match(&mut self, next: bool, cx: &mut Context<Self>) {
        let Some(primary) = self.selections.last().copied() else {
            return;
        };
        if primary.is_empty() {
            let word = {
                let inner = self.model.borrow();
                word_selection_at(inner.text.document(), primary.head)
            };
            if let Some(word) = word {
                if let Some(last) = self.selections.last_mut() {
                    *last = word;
                }
                self.normalize_state_selections();
                super::input::reveal_caret(self, cx);
                cx.notify();
            }
            return;
        }
        let query = self.selection_text(primary);
        if query.is_empty() {
            return;
        }
        let matches = {
            let inner = self.model.borrow();
            find_matches(
                inner.text.document(),
                &query,
                FindOptions {
                    case_sensitive: true,
                    whole_word: false,
                    regex: false,
                },
            )
        };
        let Ok(matches) = matches else {
            return;
        };
        let candidates: Vec<Selection> = matches
            .into_iter()
            .map(|matched| Selection {
                anchor: matched.start,
                head: matched.end,
            })
            .collect();
        let target = if next {
            candidates
                .iter()
                .copied()
                .find(|candidate| candidate.start() >= primary.end())
                .or_else(|| candidates.first().copied())
        } else {
            candidates
                .iter()
                .rev()
                .copied()
                .find(|candidate| candidate.end() <= primary.start())
                .or_else(|| candidates.last().copied())
        };
        if let Some(target) = target {
            if let Some(last) = self.selections.last_mut() {
                *last = target;
            }
            self.normalize_state_selections();
            super::input::reveal_caret(self, cx);
            cx.notify();
        }
    }

    fn select_all_occurrences(&mut self, cx: &mut Context<Self>) {
        let Some(selection) = self.selections.first().copied() else {
            return;
        };
        if selection.is_empty() {
            let word = {
                let inner = self.model.borrow();
                word_selection_at(inner.text.document(), selection.head)
            };
            let Some(word) = word else {
                return;
            };
            self.selections = vec![word];
        }
        let query = self.selection_text(self.selections[0]);
        if query.is_empty() {
            cx.notify();
            return;
        }
        let matches = {
            let inner = self.model.borrow();
            find_matches(
                inner.text.document(),
                &query,
                FindOptions {
                    case_sensitive: true,
                    whole_word: true,
                    regex: false,
                },
            )
        };
        if let Ok(matches) = matches
            && !matches.is_empty()
        {
            self.selections = matches
                .into_iter()
                .map(|matched| Selection {
                    anchor: matched.start,
                    head: matched.end,
                })
                .collect();
            self.normalize_state_selections();
        }
        cx.notify();
    }

    fn smart_select(&mut self, forward: bool, cx: &mut Context<Self>) {
        let current = self.selections.clone();
        let valid = self
            .smart_select
            .as_ref()
            .is_some_and(|stack| stack.ranges.get(stack.index) == current.first());
        if valid {
            if let Some(stack) = self.smart_select.as_mut() {
                if forward {
                    if stack.index + 1 < stack.ranges.len() {
                        stack.index += 1;
                    }
                } else {
                    stack.index = stack.index.saturating_sub(1);
                }
                let selected = stack.ranges[stack.index];
                self.selections = vec![selected];
            }
        } else if forward {
            let ranges = {
                let inner = self.model.borrow();
                let Some(selection) = current.first().copied() else {
                    return;
                };
                qraft_editor::smart_select::selection_ranges(inner.text.document(), selection)
            };
            if ranges.is_empty() {
                return;
            }
            let index = if current[0].is_empty() || ranges[0] == current[0] {
                0
            } else if ranges.len() > 1 {
                1
            } else {
                0
            };
            self.smart_select = Some(SmartSelectState {
                ranges: ranges.clone(),
                index,
            });
            self.selections = vec![ranges[index]];
        }
        self.reveal_caret_now(cx);
        cx.notify();
    }

    fn toggle_fold_at_cursor(&mut self, cx: &mut Context<Self>) {
        let line = self.primary_selection().head.line;
        let folded = self
            .folding
            .fold_starting_at(line)
            .is_some_and(|index| self.folding.is_collapsed(index));
        self.set_folded(line, !folded, cx);
    }

    fn reveal_caret_now(&mut self, cx: &mut Context<Self>) {
        super::input::reveal_caret(self, cx);
    }
}

fn word_selection_at(
    document: &qraft_editor::TextDocument,
    position: ModelPosition,
) -> Option<Selection> {
    let classifier = qraft_editor::WordClassifier::default();
    qraft_editor::word_at_position(&classifier, document.line(position.line), position.column).map(
        |range| Selection {
            anchor: ModelPosition::new(position.line, range.start),
            head: ModelPosition::new(position.line, range.end),
        },
    )
}

fn char_to_byte(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map_or(text.len(), |(byte, _)| byte)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Keystroke;

    #[test]
    fn keymap_resolves_editor_shortcuts() {
        let ctrl_f = Keystroke::parse("ctrl-f").unwrap();
        assert_eq!(command_for_keystroke(&ctrl_f), Some(EditorCommand::Find));
        let ctrl_d = Keystroke::parse("ctrl-d").unwrap();
        assert_eq!(
            command_for_keystroke(&ctrl_d),
            Some(EditorCommand::SelectNextOccurrence)
        );
        let alt_down = Keystroke::parse("alt-down").unwrap();
        assert_eq!(
            command_for_keystroke(&alt_down),
            Some(EditorCommand::MoveLinesDown)
        );
        let f3 = Keystroke::parse("f3").unwrap();
        assert_eq!(command_for_keystroke(&f3), Some(EditorCommand::FindNext));
        let ctrl_u = Keystroke::parse("ctrl-u").unwrap();
        assert_eq!(
            command_for_keystroke(&ctrl_u),
            Some(EditorCommand::CursorUndo)
        );
        let column_down = Keystroke::parse("ctrl-shift-alt-down").unwrap();
        assert_eq!(
            command_for_keystroke(&column_down),
            Some(EditorCommand::ColumnSelectDown)
        );
        let delete_part = Keystroke::parse("ctrl-alt-backspace").unwrap();
        assert_eq!(
            command_for_keystroke(&delete_part),
            Some(EditorCommand::DeleteWordPartLeft)
        );
        let zoom_in = Keystroke::parse("ctrl-=").unwrap();
        assert_eq!(command_for_keystroke(&zoom_in), Some(EditorCommand::ZoomIn));
        let zoom_out = Keystroke::parse("ctrl--").unwrap();
        assert_eq!(
            command_for_keystroke(&zoom_out),
            Some(EditorCommand::ZoomOut)
        );
        let zoom_reset = Keystroke::parse("ctrl-0").unwrap();
        assert_eq!(
            command_for_keystroke(&zoom_reset),
            Some(EditorCommand::ResetZoom)
        );
        let page_down = Keystroke::parse("pagedown").unwrap();
        assert_eq!(
            command_for_keystroke(&page_down),
            Some(EditorCommand::CursorPageDown)
        );
        let page_up_select = Keystroke::parse("shift-pageup").unwrap();
        assert_eq!(
            command_for_keystroke(&page_up_select),
            Some(EditorCommand::CursorPageUpSelect)
        );
        let column_page = Keystroke::parse("shift-alt-pagedown").unwrap();
        assert_eq!(
            command_for_keystroke(&column_page),
            Some(EditorCommand::CursorColumnSelectPageDown)
        );
        let insert_line_ends = Keystroke::parse("shift-alt-i").unwrap();
        assert_eq!(
            command_for_keystroke(&insert_line_ends),
            Some(EditorCommand::InsertCursorAtEndOfEachLineSelected)
        );
        let highlights = Keystroke::parse("alt-f3").unwrap();
        assert_eq!(
            command_for_keystroke(&highlights),
            Some(EditorCommand::SelectHighlights)
        );
    }
}
