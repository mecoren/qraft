//! 跨标签统一文本撤销/重做栈（rscode `edit_stack.rs` 的编辑器组件子集）。
//!
//! 工作区在每次编辑后把 `(编辑器, 旧文本, 新文本, 前后选区)` 推入共享栈；
//! 连续单字符输入/退格在时间窗口内合并为一个 typing session。
//! `CodeEditorState::undo/redo` 优先从共享栈弹出条目，直接回写目标编辑器（可跨 Tab），
//! 本地撤销栈保留为兜底。

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{App, Context, WeakEntity};
use qraft_editor::Selection;

use super::CodeEditorState;

const LIMIT: usize = 200;
const COALESCE_WINDOW: Duration = Duration::from_millis(750);

#[derive(Clone)]
struct Entry {
    editor: WeakEntity<CodeEditorState>,
    before: String,
    after: String,
    before_selection: Option<Selection>,
    after_selection: Option<Selection>,
    at: Instant,
    ime_session: Option<u64>,
}

type HostAction = Rc<dyn Fn(&mut App) -> bool>;

#[derive(Clone)]
struct HostEntry {
    undo: HostAction,
    redo: HostAction,
}

#[derive(Clone)]
enum Item {
    Text(Entry),
    Host(HostEntry),
}

#[derive(Default)]
struct State {
    undo: Vec<Item>,
    redo: Vec<Item>,
    applying: bool,
}

/// 工作区共享的文本撤销/重做栈。
#[derive(Clone, Default)]
pub struct SharedEditStack {
    inner: Rc<RefCell<State>>,
}

impl SharedEditStack {
    /// 记录一次编辑；连续单字符输入/退格合并为一条，新编辑会清空重做栈。
    pub fn push(
        &self,
        editor: WeakEntity<CodeEditorState>,
        before: String,
        after: String,
        before_selection: Option<Selection>,
        after_selection: Option<Selection>,
    ) {
        self.push_with_session(
            editor,
            before,
            after,
            before_selection,
            after_selection,
            None,
        );
    }

    /// 记录一次编辑；同一个 IME 组合会话内的全部提交合并为一步（跨多字符、CJK、emoji），
    /// 会话内插入换行时断开，非会话编辑沿用 typing session 合并。
    pub fn push_with_session(
        &self,
        editor: WeakEntity<CodeEditorState>,
        before: String,
        after: String,
        before_selection: Option<Selection>,
        after_selection: Option<Selection>,
        ime_session: Option<u64>,
    ) {
        if before == after {
            return;
        }
        let now = Instant::now();
        let mut state = self.inner.borrow_mut();
        if state.applying {
            return;
        }
        if let Some(Item::Text(last)) = state.undo.last_mut()
            && last.editor == editor
            && last.after == before
        {
            let merge = match (ime_session, last.ime_session) {
                (Some(session), Some(last_session)) => {
                    session == last_session && !insertion_contains_newline(&last.after, &after)
                }
                (None, None) => {
                    now.saturating_duration_since(last.at) < COALESCE_WINDOW
                        && is_typing_step(&last.after, &after)
                }
                _ => false,
            };
            if merge {
                last.after = after;
                last.after_selection = after_selection;
                last.at = now;
                state.redo.clear();
                return;
            }
        }
        state.undo.push(Item::Text(Entry {
            editor,
            before,
            after,
            before_selection,
            after_selection,
            at: now,
            ime_session,
        }));
        if state.undo.len() > LIMIT {
            state.undo.remove(0);
        }
        state.redo.clear();
    }

    /// 记录一条宿主文件操作（重命名/新建/删除），与文本编辑共用同一撤销/重做顺序。
    pub fn push_host(&self, undo: HostAction, redo: HostAction) {
        let mut state = self.inner.borrow_mut();
        if state.applying {
            return;
        }
        state.undo.push(Item::Host(HostEntry { undo, redo }));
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
        let item = {
            let mut state = self.inner.borrow_mut();
            let Some(item) = state.undo.pop() else {
                return false;
            };
            state.redo.push(item.clone());
            item
        };
        match item {
            Item::Text(entry) => self.apply(
                current,
                entry.editor,
                entry.before,
                entry.before_selection,
                cx,
            ),
            Item::Host(entry) => self.run_host(&entry.undo, cx),
        }
    }

    /// 弹出并应用一个重做条目；栈为空或目标编辑器已卸载时返回 `false`。
    pub fn redo(&self, current: &mut CodeEditorState, cx: &mut Context<CodeEditorState>) -> bool {
        let item = {
            let mut state = self.inner.borrow_mut();
            let Some(item) = state.redo.pop() else {
                return false;
            };
            state.undo.push(item.clone());
            item
        };
        match item {
            Item::Text(entry) => self.apply(
                current,
                entry.editor,
                entry.after,
                entry.after_selection,
                cx,
            ),
            Item::Host(entry) => self.run_host(&entry.redo, cx),
        }
    }

    fn run_host(&self, action: &HostAction, cx: &mut Context<CodeEditorState>) -> bool {
        self.inner.borrow_mut().applying = true;
        let applied = action(cx);
        self.inner.borrow_mut().applying = false;
        applied
    }

    fn apply(
        &self,
        current: &mut CodeEditorState,
        editor: WeakEntity<CodeEditorState>,
        text: String,
        selection: Option<Selection>,
        cx: &mut Context<CodeEditorState>,
    ) -> bool {
        let Some(editor) = editor.upgrade() else {
            return false;
        };
        self.inner.borrow_mut().applying = true;
        let applied = if editor.entity_id() == cx.entity().entity_id() {
            current.apply_shared_undo_text(&text, selection, cx);
            true
        } else {
            editor.update(cx, |state, cx| {
                state.apply_shared_undo_text(&text, selection, cx);
            });
            true
        };
        self.inner.borrow_mut().applying = false;
        applied
    }
}

/// 本次修改插入的文本是否包含换行（用于 IME 会话边界判断）。
fn insertion_contains_newline(before: &str, after: &str) -> bool {
    let mut prefix = 0usize;
    for ((index, left), (_, right)) in before.char_indices().zip(after.char_indices()) {
        if left != right {
            break;
        }
        prefix = index + left.len_utf8();
    }
    let mut suffix = 0usize;
    for ((index, left), (_, right)) in before.char_indices().rev().zip(after.char_indices().rev()) {
        if left != right {
            break;
        }
        suffix = before.len() - index;
    }
    let end = after.len().saturating_sub(suffix);
    prefix <= end && after[prefix..end].contains('\n')
}

/// 判断 `after` 相对 `before` 是否只是一次单字符输入/退格（不含换行）。
fn is_typing_step(before: &str, after: &str) -> bool {
    let a = before.as_bytes();
    let b = after.as_bytes();
    let prefix = a
        .iter()
        .zip(b)
        .take_while(|(left, right)| left == right)
        .count();
    let max_suffix = a.len().min(b.len()).saturating_sub(prefix);
    let suffix = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take(max_suffix)
        .take_while(|(left, right)| left == right)
        .count();
    let removed = &a[prefix..a.len() - suffix];
    let inserted = &b[prefix..b.len() - suffix];
    match (removed, inserted) {
        // 单字符输入/退格，以及常见短 IME 提交（多字符但不超过 8 字节、不含换行）。
        ([], bytes) if !bytes.is_empty() && bytes.len() <= 8 => {
            !bytes.contains(&b'\n') && !bytes.contains(&b'\r')
        }
        ([byte], []) => *byte != b'\n' && *byte != b'\r',
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ime_session_boundaries_detect_inserted_newlines() {
        assert!(!insertion_contains_newline("abc", "abcd"));
        assert!(insertion_contains_newline(
            "abc", "ab
cd"
        ));
        assert!(!insertion_contains_newline(
            "a
b", "a
bc"
        ));
    }

    #[test]
    fn typing_steps_coalesce_but_word_edits_and_newlines_do_not() {
        assert!(is_typing_step("let", "lets"));
        assert!(is_typing_step("lets", "let"));
        assert!(is_typing_step("let", "let "));
        assert!(is_typing_step("", "你好"));
        assert!(!is_typing_step("a", "a long paste"));
        assert!(!is_typing_step("a", "a\n"));
        assert!(!is_typing_step("abc", "axc"));
    }
}
