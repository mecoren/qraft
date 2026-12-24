//! 内置查找/替换状态与操作（Ctrl+F / Ctrl+H 浮层）。

use gpui::{Context, KeyDownEvent, Window};
use qraft_editor::search::{FindMatch, FindOptions, find_matches};
use qraft_editor::{Position as ModelPosition, Selection};

use super::{CodeEditorState, InputEvent};

/// 查找栏对外快照（供宿主或测试读取）。
#[derive(Clone, Debug, Default)]
pub struct FindSnapshot {
    pub open: bool,
    pub replace_mode: bool,
    pub query: String,
    pub replacement: String,
    pub match_count: usize,
    pub current: Option<usize>,
    pub error: Option<String>,
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub regex: bool,
}

/// 查找栏当前键盘焦点。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum FindFocus {
    #[default]
    Query,
    Replacement,
}

/// 查找栏状态。
#[derive(Clone, Debug, Default)]
pub(crate) struct FindState {
    pub(crate) open: bool,
    pub(crate) replace_mode: bool,
    pub(crate) query: String,
    pub(crate) replacement: String,
    pub(crate) case_sensitive: bool,
    pub(crate) whole_word: bool,
    pub(crate) regex: bool,
    pub(crate) matches: Vec<FindMatch>,
    pub(crate) current: Option<usize>,
    pub(crate) error: Option<String>,
    pub(crate) focus: FindFocus,
    /// 查找输入框内的 IME 预编辑字节区间（相对当前焦点字段）。
    pub(crate) ime_marked: Option<std::ops::Range<usize>>,
}

impl FindState {
    pub(crate) fn options(&self) -> FindOptions {
        FindOptions {
            case_sensitive: self.case_sensitive,
            whole_word: self.whole_word,
            regex: self.regex,
        }
    }
}

impl CodeEditorState {
    /// 当前查找栏状态快照。
    #[must_use]
    pub fn find_snapshot(&self) -> FindSnapshot {
        FindSnapshot {
            open: self.find.open,
            replace_mode: self.find.replace_mode,
            query: self.find.query.clone(),
            replacement: self.find.replacement.clone(),
            match_count: self.find.matches.len(),
            current: self.find.current,
            error: self.find.error.clone(),
            case_sensitive: self.find.case_sensitive,
            whole_word: self.find.whole_word,
            regex: self.find.regex,
        }
    }

    pub(crate) fn open_find(&mut self, replace: bool, cx: &mut Context<Self>) {
        self.find.open = true;
        self.find.replace_mode = replace;
        self.find.focus = FindFocus::Query;
        self.find.error = None;
        self.find.ime_marked = None;
        if self.find.query.is_empty() {
            let selection = self.primary_selection();
            if !selection.is_empty() {
                let start = selection.start();
                let end = selection.end();
                if start.line == end.line {
                    let inner = self.model.borrow();
                    let line = inner.text.document().line(start.line);
                    let text: String = line
                        .chars()
                        .skip(start.column)
                        .take(end.column.saturating_sub(start.column))
                        .collect();
                    drop(inner);
                    self.find.query = text;
                }
            }
        }
        self.recompute_find(cx);
        cx.notify();
    }

    pub(crate) fn close_find(&mut self, cx: &mut Context<Self>) {
        if self.find.open {
            self.find.open = false;
            self.find.ime_marked = None;
            cx.notify();
        }
    }

    /// 重新计算匹配并保持当前项尽量落在主光标处或原索引。
    pub(crate) fn recompute_find(&mut self, _cx: &mut Context<Self>) {
        self.find.error = None;
        if self.find.query.is_empty() {
            self.find.matches.clear();
            self.find.current = None;
            return;
        }
        let options = self.find.options();
        let result = {
            let inner = self.model.borrow();
            find_matches(inner.text.document(), &self.find.query, options)
        };
        match result {
            Ok(matches) => {
                self.find.matches = matches;
                if self.find.matches.is_empty() {
                    self.find.current = None;
                    return;
                }
                let cursor = self.primary_selection().start();
                if let Some(index) = self.find.current
                    && index < self.find.matches.len()
                    && self.match_starts_at(index, cursor) == Some(true)
                {
                    return;
                }
                let index = self
                    .find
                    .matches
                    .iter()
                    .position(|matched| {
                        (matched.start.line, matched.start.column) >= (cursor.line, cursor.column)
                    })
                    .unwrap_or(0);
                self.find.current = Some(index);
            }
            Err(error) => {
                self.find.matches.clear();
                self.find.current = None;
                self.find.error = Some(error);
            }
        }
    }

    fn match_starts_at(&self, index: usize, position: ModelPosition) -> Option<bool> {
        let matched = self.find.matches.get(index)?;
        Some(matched.start == position)
    }

    fn select_match(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(matched) = self.find.matches.get(index).cloned() else {
            return;
        };
        self.find.current = Some(index);
        self.selections = vec![Selection {
            anchor: matched.start,
            head: matched.end,
        }];
        let line = matched.start.line;
        self.scroll_to_line(line);
        cx.notify();
    }

    /// 跳转到下一个/上一个匹配（带环绕）。
    pub(crate) fn find_step(&mut self, forward: bool, cx: &mut Context<Self>) {
        self.recompute_find(cx);
        let count = self.find.matches.len();
        if count == 0 {
            cx.notify();
            return;
        }
        let selection = self.primary_selection();
        let selected = self.find.matches.iter().position(|matched| {
            matched.start == selection.start() && matched.end == selection.end()
        });
        let target = if let Some(index) = selected {
            if forward {
                (index + 1) % count
            } else {
                (index + count - 1) % count
            }
        } else if forward {
            self.find
                .matches
                .iter()
                .position(|matched| matched.start >= selection.start())
                .unwrap_or(0)
        } else {
            self.find
                .matches
                .iter()
                .rposition(|matched| matched.end <= selection.start())
                .unwrap_or(count - 1)
        };
        self.select_match(target, cx);
    }

    /// 跳转到下一个匹配但不预先推进（从光标位置开始）。
    pub(crate) fn find_next_from_cursor(&mut self, forward: bool, cx: &mut Context<Self>) {
        self.recompute_find(cx);
        let count = self.find.matches.len();
        if count == 0 {
            cx.notify();
            return;
        }
        let cursor = self.primary_selection().start();
        let target = if forward {
            self.find
                .matches
                .iter()
                .position(|matched| {
                    matched.start > cursor || (matched.start == cursor && matched.end > cursor)
                })
                .unwrap_or(0)
        } else {
            self.find
                .matches
                .iter()
                .rposition(|matched| matched.end <= cursor)
                .unwrap_or(count - 1)
        };
        self.select_match(target, cx);
    }

    /// 替换当前匹配并跳到下一个。
    pub(crate) fn replace_current_find(&mut self, cx: &mut Context<Self>) {
        if !self.editable() {
            return;
        }
        let Some(matched) = self
            .find
            .current
            .and_then(|index| self.find.matches.get(index).cloned())
        else {
            self.find_step(true, cx);
            return;
        };
        let replacement = self.find.replacement.clone();
        self.selections = vec![Selection {
            anchor: matched.start,
            head: matched.end,
        }];
        self.edit_text(cx, |model| model.insert(&replacement));
        self.recompute_find(cx);
        let count = self.find.matches.len();
        if count > 0 {
            let start = matched.start;
            let target = self
                .find
                .matches
                .iter()
                .position(|m| m.start >= start)
                .unwrap_or(0);
            self.select_match(target, cx);
        }
    }

    /// 全部替换，作为一次可撤销编辑。
    pub(crate) fn replace_all_find(&mut self, cx: &mut Context<Self>) {
        if !self.editable() || self.find.query.is_empty() {
            return;
        }
        let query = self.find.query.clone();
        let replacement = self.find.replacement.clone();
        let options = self.find.options();
        let result = {
            let mut inner = self.model.borrow_mut();
            inner.text.replace_all(&query, &replacement, options)
        };
        if result.is_ok_and(|count| count > 0) {
            self.after_model_changed(cx, true);
            self.recompute_find(cx);
        }
        cx.notify();
    }

    /// 查找栏打开时接管键盘。
    pub(crate) fn handle_find_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let key = keystroke.key.as_str();
        let modifiers = keystroke.modifiers;
        let cmd = modifiers.control || modifiers.platform;
        let shift = modifiers.shift;
        match key {
            "escape" => {
                self.close_find(cx);
            }
            "enter" | "return" => {
                if cmd {
                    self.replace_all_find(cx);
                } else if self.find.focus == FindFocus::Replacement && self.find.replace_mode {
                    self.replace_current_find(cx);
                } else if shift {
                    self.find_step(false, cx);
                } else {
                    self.find_step(true, cx);
                }
            }
            "tab" => {
                self.find.focus = if self.find.focus == FindFocus::Query && self.find.replace_mode {
                    FindFocus::Replacement
                } else {
                    FindFocus::Query
                };
                self.find.ime_marked = None;
                cx.notify();
            }
            "backspace" if !cmd => {
                self.pop_find_char(cx);
            }
            "f" if cmd => {
                self.find.focus = FindFocus::Query;
                cx.notify();
            }
            "h" if cmd => {
                self.find.replace_mode = true;
                self.find.focus = FindFocus::Replacement;
                cx.notify();
            }
            _ => {}
        }
    }

    fn pop_find_char(&mut self, cx: &mut Context<Self>) {
        let focus = self.find.focus;
        let field = match focus {
            FindFocus::Query => &mut self.find.query,
            FindFocus::Replacement => &mut self.find.replacement,
        };
        field.pop();
        if focus == FindFocus::Query {
            self.find.current = None;
            self.recompute_find(cx);
        }
        self.find.ime_marked = None;
        cx.notify();
    }

    /// 把文本输入到查找/替换输入框（IME 提交或普通字符）。
    pub(crate) fn insert_find_text(&mut self, text: &str, mark: bool, cx: &mut Context<Self>) {
        let focus = self.find.focus;
        let marked = self.find.ime_marked.take();
        let field = match focus {
            FindFocus::Query => &mut self.find.query,
            FindFocus::Replacement => &mut self.find.replacement,
        };
        let replace_range = marked
            .clone()
            .filter(|range| range.end <= field.len() && range.start <= range.end);
        let start = replace_range
            .as_ref()
            .map_or(field.len(), |range| range.start);
        let end = replace_range
            .as_ref()
            .map_or(field.len(), |range| range.end);
        field.replace_range(start..end, text);
        if mark {
            self.find.ime_marked = Some(start..start + text.len());
        }
        if focus == FindFocus::Query {
            self.find.current = None;
            self.recompute_find(cx);
        }
        cx.notify();
    }

    /// 查找栏中切换选项（大小写 / 整词 / 正则）。
    pub(crate) fn toggle_find_option(&mut self, which: u8, cx: &mut Context<Self>) {
        match which {
            0 => self.find.case_sensitive = !self.find.case_sensitive,
            1 => self.find.whole_word = !self.find.whole_word,
            _ => self.find.regex = !self.find.regex,
        }
        self.find.current = None;
        self.recompute_find(cx);
        cx.notify();
    }

    pub(crate) fn set_find_query(&mut self, query: impl Into<String>, cx: &mut Context<Self>) {
        self.find.query = query.into();
        self.find.current = None;
        self.recompute_find(cx);
        cx.notify();
    }

    pub(crate) fn set_find_replacement(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.find.replacement = text.into();
        cx.notify();
    }
}

/// 供外部检测文档变化后刷新匹配。
pub(crate) fn refresh_find_after_edit(
    state: &mut CodeEditorState,
    cx: &mut Context<CodeEditorState>,
) {
    if state.find.open && !state.find.query.is_empty() {
        state.recompute_find(cx);
    }
    let _ = InputEvent::Change;
}
