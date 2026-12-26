//! 跨标签统一文本撤销/重做栈（rscode `edit_stack.rs` 的编辑器组件子集）。
//!
//! 工作区在每次编辑后把 `(编辑器, 旧文本, 新文本)` 推入共享栈；`CodeEditorState::undo/redo`
//! 优先从共享栈弹出条目，直接回写目标编辑器（可跨 Tab），本地撤销栈保留为兜底。

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Context, WeakEntity};

use super::CodeEditorState;

const LIMIT: usize = 200;

#[derive(Clone)]
struct Entry {
    editor: WeakEntity<CodeEditorState>,
    before: String,
    after: String,
}

#[derive(Default)]
struct State {
    undo: Vec<Entry>,
    redo: Vec<Entry>,
    applying: bool,
}

/// 工作区共享的文本撤销/重做栈。
#[derive(Clone, Default)]
pub struct SharedEditStack {
    inner: Rc<RefCell<State>>,
}

impl SharedEditStack {
    /// 记录一次编辑；新编辑会清空重做栈。
    pub fn push(&self, editor: WeakEntity<CodeEditorState>, before: String, after: String) {
        if before == after {
            return;
        }
        let mut state = self.inner.borrow_mut();
        if state.applying {
            return;
        }
        state.undo.push(Entry {
            editor,
            before,
            after,
        });
        if state.undo.len() > LIMIT {
            state.undo.remove(0);
        }
        state.redo.clear();
    }

    /// 共享栈是否正在回写（工作区订阅据此避免把撤销本身记录成新编辑）。
    #[must_use]
    pub fn is_applying(&self) -> bool {
        self.inner.borrow().applying
    }

    /// 弹出并应用一个撤销条目；栈为空或目标编辑器已卸载时返回 `false`。
    pub fn undo(&self, current: &mut CodeEditorState, cx: &mut Context<CodeEditorState>) -> bool {
        let entry = {
            let mut state = self.inner.borrow_mut();
            let Some(entry) = state.undo.pop() else {
                return false;
            };
            state.redo.push(entry.clone());
            entry
        };
        self.apply(current, entry.editor, entry.before, cx)
    }

    /// 弹出并应用一个重做条目；栈为空或目标编辑器已卸载时返回 `false`。
    pub fn redo(&self, current: &mut CodeEditorState, cx: &mut Context<CodeEditorState>) -> bool {
        let entry = {
            let mut state = self.inner.borrow_mut();
            let Some(entry) = state.redo.pop() else {
                return false;
            };
            state.undo.push(entry.clone());
            entry
        };
        self.apply(current, entry.editor, entry.after, cx)
    }

    fn apply(
        &self,
        current: &mut CodeEditorState,
        editor: WeakEntity<CodeEditorState>,
        text: String,
        cx: &mut Context<CodeEditorState>,
    ) -> bool {
        let Some(editor) = editor.upgrade() else {
            return false;
        };
        self.inner.borrow_mut().applying = true;
        let applied = if editor.entity_id() == cx.entity().entity_id() {
            current.apply_shared_undo_text(&text, cx);
            true
        } else {
            editor.update(cx, |state, cx| {
                state.apply_shared_undo_text(&text, cx);
            });
            true
        };
        self.inner.borrow_mut().applying = false;
        applied
    }
}
