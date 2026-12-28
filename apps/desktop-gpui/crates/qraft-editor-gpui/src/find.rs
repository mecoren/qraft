//! 内置查找/替换状态与操作（Ctrl+F / Ctrl+H 浮层）。
//!
//! 交互对齐 rscode `workbench/find_widget.rs` 与 VS Code `findController.ts`：
//! 查找输入可编辑（光标/选区/历史/IME）、选项开关、单个/全部替换、保留大小写、
//! 正则捕获组替换与 `$&`/`$$`/`\n`/`\t`/大小写操作符。

use std::ops::Range;

use gpui::{ClipboardItem, Context, KeyDownEvent, SharedString, Window};
use qraft_editor::search::{
    FindMatch, FindOptions, find_matches, find_matches_limited, replace_match_text,
};
use qraft_editor::{Position as ModelPosition, Selection};

use super::{CodeEditorState, InputEvent};

const HISTORY_LIMIT: usize = 100;
/// 浮层高亮与计数的最大匹配数（rscode `MATCHES_LIMIT`）；替换全部仍作用于全文。
const MATCHES_LIMIT: usize = 19_999;

/// 查找/替换浮层文案；宿主可注入本地化文案，默认对齐 `RSCode` 英文界面。
#[derive(Clone, Debug)]
pub struct FindLabels {
    pub search: SharedString,
    pub replace: SharedString,
    pub no_results: SharedString,
    /// 匹配计数模板，支持 `{current}` 与 `{total}` 占位符。
    pub match_count: SharedString,
}

impl Default for FindLabels {
    fn default() -> Self {
        Self {
            search: SharedString::new_static("Search"),
            replace: SharedString::new_static("Replace"),
            no_results: SharedString::new_static("No results"),
            match_count: SharedString::new_static("{current} of {total}"),
        }
    }
}

/// 查找栏对外快照（供宿主或测试读取）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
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
    pub preserve_case: bool,
    pub in_selection: bool,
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
    pub(crate) labels: FindLabels,
    pub(crate) query: String,
    pub(crate) replacement: String,
    pub(crate) query_cursor: usize,
    pub(crate) replacement_cursor: usize,
    /// 当前焦点字段整段选中，下一次输入覆盖整段。
    pub(crate) select_all: bool,
    pub(crate) case_sensitive: bool,
    pub(crate) whole_word: bool,
    pub(crate) regex: bool,
    pub(crate) preserve_case: bool,
    pub(crate) matches: Vec<FindMatch>,
    /// 匹配集合修订号；每次重算/清空递增，供 minimap/overview 标记桶缓存失效。
    pub(crate) revision: u64,
    pub(crate) current: Option<usize>,
    pub(crate) error: Option<String>,
    pub(crate) focus: FindFocus,
    /// 键盘输入当前是否由查找/替换输入框持有（点击编辑区后回到正文）。
    pub(crate) input_focused: bool,
    /// 查找输入框内的 IME 预编辑字节区间（相对当前焦点字段）。
    pub(crate) ime_marked: Option<Range<usize>>,
    /// 仅在选区内查找时保存的 LF 字节范围，随编辑日志跟踪。
    pub(crate) scope: Option<Range<usize>>,
    /// 查找浮层宽度拖拽结果（`None` 为初始 419px）。
    pub(crate) resized_width: Option<f32>,
    /// 正在拖拽宽度调整条时的 `(起始宽度, 指针 x)`。
    pub(crate) sash_drag: Option<(f32, f32)>,
    query_history: Vec<String>,
    replacement_history: Vec<String>,
    query_history_pos: Option<usize>,
    replacement_history_pos: Option<usize>,
    /// 上一次完整查找结果，用于重复查询直接复用、字面量前缀延伸时局部过滤。
    last_search: Option<(u32, String, FindOptions, Vec<FindMatch>)>,
}

impl FindState {
    pub(crate) fn options(&self) -> FindOptions {
        FindOptions {
            case_sensitive: self.case_sensitive,
            whole_word: self.whole_word,
            regex: self.regex,
        }
    }

    pub(crate) fn field(&self) -> &str {
        match self.focus {
            FindFocus::Query => &self.query,
            FindFocus::Replacement => &self.replacement,
        }
    }

    pub(crate) fn cursor(&self) -> usize {
        match self.focus {
            FindFocus::Query => self.query_cursor,
            FindFocus::Replacement => self.replacement_cursor,
        }
    }

    fn set_field_and_cursor(&mut self, text: String, cursor: usize) {
        match self.focus {
            FindFocus::Query => {
                self.query = text;
                self.query_cursor = cursor;
                self.query_history_pos = None;
            }
            FindFocus::Replacement => {
                self.replacement = text;
                self.replacement_cursor = cursor;
                self.replacement_history_pos = None;
            }
        }
        self.select_all = false;
        self.ime_marked = None;
    }

    fn history(&self) -> &[String] {
        match self.focus {
            FindFocus::Query => &self.query_history,
            FindFocus::Replacement => &self.replacement_history,
        }
    }

    fn history_pos(&self) -> Option<usize> {
        match self.focus {
            FindFocus::Query => self.query_history_pos,
            FindFocus::Replacement => self.replacement_history_pos,
        }
    }

    fn set_history_pos(&mut self, pos: Option<usize>) {
        match self.focus {
            FindFocus::Query => self.query_history_pos = pos,
            FindFocus::Replacement => self.replacement_history_pos = pos,
        }
    }

    fn remember_field(&mut self) {
        let focus = self.focus;
        let value = self.field().to_string();
        if value.is_empty() {
            return;
        }
        let history = match focus {
            FindFocus::Query => &mut self.query_history,
            FindFocus::Replacement => &mut self.replacement_history,
        };
        if history.last().is_some_and(|last| *last == value) {
            return;
        }
        history.push(value);
        if history.len() > HISTORY_LIMIT {
            history.remove(0);
        }
    }
}

fn clamp_boundary(text: &str, index: usize) -> usize {
    let mut index = index.min(text.len());
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

fn previous_boundary(text: &str, index: usize) -> usize {
    let mut index = clamp_boundary(text, index);
    if index == 0 {
        return 0;
    }
    index -= 1;
    while !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

fn next_boundary(text: &str, index: usize) -> usize {
    let mut index = clamp_boundary(text, index);
    if index >= text.len() {
        return text.len();
    }
    index += 1;
    while !text.is_char_boundary(index) {
        index += 1;
    }
    index
}

fn previous_word_boundary(text: &str, index: usize) -> usize {
    let mut index = previous_boundary(text, index);
    while index > 0 {
        let ch = text[index..].chars().next().unwrap_or(' ');
        if !ch.is_whitespace() {
            break;
        }
        index = previous_boundary(text, index);
    }
    while index > 0 {
        let prev = text[..index].chars().next_back().unwrap_or(' ');
        if prev.is_whitespace() {
            break;
        }
        index = previous_boundary(text, index);
    }
    index
}

fn next_word_boundary(text: &str, index: usize) -> usize {
    let mut index = next_boundary(text, index);
    while index < text.len() {
        let ch = text[index..].chars().next().unwrap_or(' ');
        if !ch.is_whitespace() {
            break;
        }
        index = next_boundary(text, index);
    }
    while index < text.len() {
        let ch = text[index..].chars().next().unwrap_or(' ');
        if ch.is_whitespace() {
            break;
        }
        index = next_boundary(text, index);
    }
    index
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
            preserve_case: self.find.preserve_case,
            in_selection: self.find.scope.is_some(),
        }
    }

    /// 设置查找/替换浮层文案（本地化）。默认使用英文 `RSCode` 文案。
    pub fn set_find_labels(&mut self, labels: FindLabels) {
        self.find.labels = labels;
    }

    /// 打开查找栏；`replace` 为真时同时展开替换行。
    pub fn open_find(&mut self, replace: bool, cx: &mut Context<Self>) {
        self.find.open = true;
        self.find.replace_mode = replace;
        self.find.focus = FindFocus::Query;
        self.find.input_focused = true;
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
        self.find.query_cursor = self.find.query.len();
        self.find.replacement_cursor = self.find.replacement.len();
        self.find.select_all = !self.find.query.is_empty();
        self.recompute_find(cx);
        cx.notify();
    }

    /// 关闭查找栏。
    pub fn close_find(&mut self, cx: &mut Context<Self>) {
        if self.find.open {
            self.find.remember_field();
            self.find.open = false;
            self.find.input_focused = false;
            self.find.ime_marked = None;
            self.find.select_all = false;
            self.find.scope = None;
            self.find.sash_drag = None;
            cx.notify();
        }
    }

    /// 聚焦查找栏输入框；`replacement` 为真时同时展开并聚焦替换框。
    pub fn focus_find(&mut self, replacement: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.find.open {
            self.open_find(replacement, cx);
        } else if replacement {
            self.find.replace_mode = true;
        }
        self.find.focus = if replacement {
            FindFocus::Replacement
        } else {
            FindFocus::Query
        };
        self.find.input_focused = true;
        self.find.select_all = !self.find.field().is_empty();
        self.find.ime_marked = None;
        self.focus(window, cx);
        cx.notify();
    }

    /// 设置查找输入是否持有键盘输入（点击正文后回到编辑器编辑）。
    pub fn set_find_input_focused(&mut self, focused: bool, cx: &mut Context<Self>) {
        if self.find.input_focused == focused {
            return;
        }
        self.find.input_focused = focused;
        if !focused {
            self.find.select_all = false;
            self.find.ime_marked = None;
        }
        cx.notify();
    }

    /// 点击查找/替换输入框：聚焦对应字段并把光标放到行尾。
    pub(crate) fn focus_find_field(&mut self, replacement: bool, cx: &mut Context<Self>) {
        self.find.focus = if replacement {
            FindFocus::Replacement
        } else {
            FindFocus::Query
        };
        self.find.input_focused = true;
        match self.find.focus {
            FindFocus::Query => self.find.query_cursor = self.find.query.len(),
            FindFocus::Replacement => self.find.replacement_cursor = self.find.replacement.len(),
        }
        self.find.select_all = false;
        self.find.ime_marked = None;
        cx.notify();
    }

    /// 展开/收起替换行（浮层左侧箭头）。
    pub fn toggle_replace_mode(&mut self, cx: &mut Context<Self>) {
        self.find.replace_mode = !self.find.replace_mode;
        if !self.find.replace_mode && self.find.focus == FindFocus::Replacement {
            self.find.focus = FindFocus::Query;
        }
        self.find.select_all = false;
        self.find.ime_marked = None;
        self.find.input_focused = true;
        cx.notify();
    }

    /// 重新计算匹配并保持当前项尽量落在主光标处或原索引。
    pub(crate) fn recompute_find(&mut self, _cx: &mut Context<Self>) {
        self.find.error = None;
        if self.find.query.is_empty() {
            self.find.matches.clear();
            self.find.current = None;
            self.find.revision = self.find.revision.wrapping_add(1);
            return;
        }
        let options = self.find.options();
        let version = self.model.version();
        let previous = self.find.last_search.take();
        let query = self.find.query.clone();
        let reusable = previous
            .as_ref()
            .is_some_and(|(cached_version, _, _, _)| *cached_version == version);
        let result = if reusable && let Some((_, prev_query, prev_options, prev_matches)) = previous
        {
            if prev_options == options && prev_query == query {
                Ok(prev_matches)
            } else if prev_options == options
                && !options.regex
                && !options.whole_word
                && !prev_query.is_empty()
                && !query.contains('\n')
                && query.starts_with(prev_query.as_str())
            {
                let inner = self.model.borrow();
                Ok(extend_literal_matches(
                    inner.text.document(),
                    &prev_matches,
                    &query,
                    options.case_sensitive,
                ))
            } else {
                let inner = self.model.borrow();
                find_matches_limited(inner.text.document(), &query, options, MATCHES_LIMIT)
            }
        } else {
            let inner = self.model.borrow();
            find_matches_limited(inner.text.document(), &query, options, MATCHES_LIMIT)
        };
        match result {
            Ok(matches) => {
                self.find.last_search = Some((version, query, options, matches.clone()));
                self.find.matches = matches;
                if let Some(scope) = &self.find.scope {
                    self.find.matches.retain(|matched| {
                        matched.byte_range.start >= scope.start
                            && matched.byte_range.end <= scope.end
                    });
                }
                self.find.revision = self.find.revision.wrapping_add(1);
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
                self.find.revision = self.find.revision.wrapping_add(1);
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
        super::input::reveal_caret(self, cx);
    }

    /// 跳转到下一个/上一个匹配（带环绕）。
    pub fn find_step(&mut self, forward: bool, cx: &mut Context<Self>) {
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
    pub fn replace_current_find(&mut self, cx: &mut Context<Self>) {
        if !self.editable() {
            return;
        }
        if self.find.current.is_none() || self.find.matches.is_empty() {
            self.find_step(true, cx);
            return;
        }
        let Some(matched) = self
            .find
            .current
            .and_then(|index| self.find.matches.get(index).cloned())
        else {
            return;
        };
        let query = self.find.query.clone();
        let replacement = self.find.replacement.clone();
        let options = self.find.options();
        let preserve_case = self.find.preserve_case;
        let replacement = {
            let inner = self.model.borrow();
            let text = inner.text.document().text_lf_cached();
            match replace_match_text(
                &text,
                matched.byte_range.clone(),
                &query,
                &replacement,
                options,
                preserve_case,
            ) {
                Ok(text) => text,
                Err(error) => {
                    self.find.error = Some(error);
                    cx.notify();
                    return;
                }
            }
        };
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
                .position(|candidate| candidate.start >= start)
                .unwrap_or(0);
            self.select_match(target, cx);
        }
    }

    /// 全部替换，作为一次可撤销编辑。
    pub fn replace_all_find(&mut self, cx: &mut Context<Self>) {
        if !self.editable() || self.find.query.is_empty() {
            return;
        }
        let query = self.find.query.clone();
        let replacement_text = self.find.replacement.clone();
        let options = self.find.options();
        let preserve_case = self.find.preserve_case;
        let scoped = self.find.scope.clone();
        let result = if let Some(scope) = scoped {
            let current_matches = {
                let inner = self.model.borrow();
                match find_matches(inner.text.document(), &query, options) {
                    Ok(matches) => matches
                        .into_iter()
                        .filter(|matched| {
                            matched.byte_range.start >= scope.start
                                && matched.byte_range.end <= scope.end
                        })
                        .collect::<Vec<_>>(),
                    Err(message) => {
                        self.find.error = Some(message);
                        cx.notify();
                        return;
                    }
                }
            };
            let mut inner = self.model.borrow_mut();
            let text = inner.text.document().text_lf_cached();
            let mut out = String::with_capacity(text.len());
            let mut cursor = 0usize;
            let mut count = 0usize;
            let mut error = None;
            for matched in &current_matches {
                let range = matched.byte_range.clone();
                if range.start < cursor || range.end > text.len() {
                    continue;
                }
                match replace_match_text(
                    &text,
                    range.clone(),
                    &query,
                    &replacement_text,
                    options,
                    preserve_case,
                ) {
                    Ok(replacement) => {
                        out.push_str(&text[cursor..range.start]);
                        out.push_str(&replacement);
                        cursor = range.end;
                        count += 1;
                    }
                    Err(message) => {
                        error = Some(message);
                        break;
                    }
                }
            }
            if let Some(message) = error {
                Err(message)
            } else if count > 0 {
                out.push_str(&text[cursor..]);
                inner.text.replace_text_preserving_history(&out);
                Ok(count)
            } else {
                Ok(0)
            }
        } else {
            let mut inner = self.model.borrow_mut();
            inner
                .text
                .replace_all_with(&query, &replacement_text, options, preserve_case)
        };
        match result {
            Ok(count) if count > 0 => {
                self.after_model_changed(cx, true);
                self.recompute_find(cx);
            }
            Ok(_) => {}
            Err(error) => {
                self.find.error = Some(error);
            }
        }
        cx.notify();
    }

    /// Alt+Enter：把全部匹配变成多光标选区（rscode `selectAllMatches`）。
    fn select_all_find_matches(&mut self, cx: &mut Context<Self>) {
        self.recompute_find(cx);
        if self.find.matches.is_empty() {
            return;
        }
        self.selections = self
            .find
            .matches
            .iter()
            .map(|matched| Selection {
                anchor: matched.start,
                head: matched.end,
            })
            .collect();
        self.find.current = Some(0);
        cx.notify();
    }

    /// 查找栏打开时接管键盘。
    pub(crate) fn handle_find_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        let key = keystroke.key.to_ascii_lowercase();
        let modifiers = keystroke.modifiers;
        let cmd = modifiers.control || modifiers.platform;
        let shift = modifiers.shift;
        let alt = modifiers.alt;

        if cmd && alt && key == "enter" {
            self.replace_all_find(cx);
            return;
        }
        if alt && !cmd && !shift && matches!(key.as_str(), "enter" | "return") {
            self.select_all_find_matches(cx);
            return;
        }
        match key.as_str() {
            "escape" => {
                self.close_find(cx);
            }
            "enter" | "return" => {
                if cmd {
                    self.replace_all_find(cx);
                } else if self.find.focus == FindFocus::Replacement && self.find.replace_mode {
                    if shift {
                        self.find_step(false, cx);
                    } else {
                        self.replace_current_find(cx);
                    }
                } else {
                    self.find.remember_field();
                    self.find_step(!shift, cx);
                }
            }
            "tab" => {
                self.find.remember_field();
                let focus = if self.find.focus == FindFocus::Query && self.find.replace_mode {
                    FindFocus::Replacement
                } else {
                    FindFocus::Query
                };
                self.find.focus = focus;
                self.find.select_all = false;
                self.find.ime_marked = None;
                cx.notify();
            }
            "f3" => {
                self.find_step(!shift, cx);
            }
            "up" | "arrowup" if !cmd && !alt => {
                self.history_step(false, cx);
            }
            "down" | "arrowdown" if !cmd && !alt => {
                self.history_step(true, cx);
            }
            "left" | "arrowleft" => {
                if !cmd && self.find.select_all {
                    self.find.select_all = false;
                    self.set_field_cursor(0);
                } else {
                    self.move_find_cursor(false, cmd, cx);
                }
            }
            "right" | "arrowright" => {
                if !cmd && self.find.select_all {
                    self.find.select_all = false;
                    self.set_field_cursor(self.find.field().len());
                } else {
                    self.move_find_cursor(true, cmd, cx);
                }
            }
            "home" => {
                self.find.select_all = false;
                self.set_field_cursor(0);
                cx.notify();
            }
            "end" => {
                self.find.select_all = false;
                self.set_field_cursor(self.find.field().len());
                cx.notify();
            }
            "backspace" => {
                self.delete_find_text(false, cmd, cx);
            }
            "delete" => {
                self.delete_find_text(true, cmd, cx);
            }
            "a" if cmd => {
                self.find.select_all = true;
                self.find.ime_marked = None;
                cx.notify();
            }
            "c" if cmd => {
                let value = if self.find.select_all {
                    self.find.field().to_string()
                } else {
                    String::new()
                };
                if !value.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(value));
                }
            }
            "x" if cmd => {
                if self.find.select_all {
                    let value = self.find.field().to_string();
                    if !value.is_empty() {
                        cx.write_to_clipboard(ClipboardItem::new_string(value));
                        self.replace_focused_field("");
                        if self.find.focus == FindFocus::Query {
                            self.find.current = None;
                            self.recompute_find(cx);
                        }
                        cx.notify();
                    }
                }
            }
            "v" if cmd => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let filtered = if text.contains(['\n', '\r']) {
                        text.replace(['\r', '\n'], "")
                    } else {
                        text
                    };
                    self.insert_find_text(&filtered, false, cx);
                }
            }
            "f" if cmd => {
                self.find.focus = FindFocus::Query;
                self.find.select_all = !self.find.query.is_empty();
                self.find.ime_marked = None;
                self.focus(window, cx);
                cx.notify();
            }
            "h" if cmd => {
                self.find.replace_mode = true;
                self.find.focus = FindFocus::Replacement;
                self.find.select_all = !self.find.replacement.is_empty();
                self.find.ime_marked = None;
                self.focus(window, cx);
                cx.notify();
            }
            "g" if cmd => {
                self.find_step(!shift, cx);
            }
            _ => {}
        }
    }

    fn set_field_cursor(&mut self, cursor: usize) {
        let cursor = clamp_boundary(self.find.field(), cursor);
        match self.find.focus {
            FindFocus::Query => self.find.query_cursor = cursor,
            FindFocus::Replacement => self.find.replacement_cursor = cursor,
        }
        self.find.ime_marked = None;
    }

    fn move_find_cursor(&mut self, forward: bool, word: bool, cx: &mut Context<Self>) {
        let text = self.find.field().to_string();
        let cursor = clamp_boundary(&text, self.find.cursor());
        let next = match (forward, word) {
            (true, true) => next_word_boundary(&text, cursor),
            (true, false) => next_boundary(&text, cursor),
            (false, true) => previous_word_boundary(&text, cursor),
            (false, false) => previous_boundary(&text, cursor),
        };
        self.find.select_all = false;
        self.set_field_cursor(next);
        cx.notify();
    }

    fn history_step(&mut self, older: bool, cx: &mut Context<Self>) {
        let history = self.find.history().to_vec();
        if history.is_empty() {
            return;
        }
        let current_pos = self.find.history_pos();
        let next_pos = if older {
            match current_pos {
                Some(0) => Some(0),
                Some(index) => Some(index - 1),
                None => Some(history.len() - 1),
            }
        } else {
            match current_pos {
                Some(index) if index + 1 < history.len() => Some(index + 1),
                _ => None,
            }
        };
        self.find.set_history_pos(next_pos);
        let value = next_pos.map_or_else(String::new, |index| history[index].clone());
        let cursor = value.len();
        match self.find.focus {
            FindFocus::Query => {
                self.find.query = value;
                self.find.query_cursor = cursor;
                self.find.current = None;
                self.recompute_find(cx);
            }
            FindFocus::Replacement => {
                self.find.replacement = value;
                self.find.replacement_cursor = cursor;
            }
        }
        self.find.select_all = false;
        self.find.ime_marked = None;
        cx.notify();
    }

    fn replace_focused_field(&mut self, text: &str) -> usize {
        let focus = self.find.focus;
        let select_all = std::mem::take(&mut self.find.select_all);
        let marked = self.find.ime_marked.take();
        match focus {
            FindFocus::Query => {
                let (start, end) =
                    edit_range(&self.find.query, self.find.query_cursor, select_all, marked);
                let cursor = start + text.len();
                self.find.query.replace_range(start..end, text);
                self.find.query_cursor = cursor;
                self.find.query_history_pos = None;
                cursor
            }
            FindFocus::Replacement => {
                let (start, end) = edit_range(
                    &self.find.replacement,
                    self.find.replacement_cursor,
                    select_all,
                    marked,
                );
                let cursor = start + text.len();
                self.find.replacement.replace_range(start..end, text);
                self.find.replacement_cursor = cursor;
                self.find.replacement_history_pos = None;
                cursor
            }
        }
    }

    fn delete_find_text(&mut self, forward: bool, word: bool, cx: &mut Context<Self>) {
        let text = self.find.field().to_string();
        if std::mem::take(&mut self.find.select_all) || self.find.ime_marked.is_some() {
            let marked = self.find.ime_marked.take();
            if let Some(marked) = marked {
                self.find.ime_marked = None;
                let focus = self.find.focus;
                match focus {
                    FindFocus::Query => {
                        self.find.query.replace_range(marked, "");
                        self.find.query_cursor = self.find.query.len().min(self.find.query_cursor);
                    }
                    FindFocus::Replacement => {
                        self.find.replacement.replace_range(marked, "");
                        self.find.replacement_cursor = self
                            .find
                            .replacement
                            .len()
                            .min(self.find.replacement_cursor);
                    }
                }
            } else {
                self.replace_focused_field("");
            }
            if self.find.focus == FindFocus::Query {
                self.find.current = None;
                self.recompute_find(cx);
            }
            cx.notify();
            return;
        }
        let cursor = clamp_boundary(&text, self.find.cursor());
        let (start, end) = if forward {
            let end = if word {
                next_word_boundary(&text, cursor)
            } else {
                next_boundary(&text, cursor)
            };
            (cursor, end)
        } else {
            let start = if word {
                previous_word_boundary(&text, cursor)
            } else {
                previous_boundary(&text, cursor)
            };
            (start, cursor)
        };
        if start == end {
            return;
        }
        self.find.ime_marked = None;
        match self.find.focus {
            FindFocus::Query => {
                self.find.query.replace_range(start..end, "");
                self.find.query_cursor = start;
            }
            FindFocus::Replacement => {
                self.find.replacement.replace_range(start..end, "");
                self.find.replacement_cursor = start;
            }
        }
        if self.find.focus == FindFocus::Query {
            self.find.current = None;
            self.recompute_find(cx);
        }
        cx.notify();
    }

    /// 把文本输入到查找/替换输入框（IME 提交或普通字符）。
    pub(crate) fn insert_find_text(&mut self, text: &str, mark: bool, cx: &mut Context<Self>) {
        let focus = self.find.focus;
        let cursor = self.replace_focused_field(text);
        if mark {
            self.find.ime_marked = Some(cursor.saturating_sub(text.len())..cursor);
        }
        if focus == FindFocus::Query {
            self.find.current = None;
            self.recompute_find(cx);
        }
        cx.notify();
    }

    /// 切换「仅在选区内查找」（对应 rscode toggleFindInSelection）。
    pub fn toggle_find_in_selection(&mut self, cx: &mut Context<Self>) {
        self.find.input_focused = true;
        if self.find.scope.is_some() {
            self.find.scope = None;
        } else {
            let selection = self.primary_selection();
            if selection.is_empty() {
                return;
            }
            let inner = self.model.borrow();
            let scope_start = inner.text.document().position_to_byte(selection.start());
            let scope_end = inner.text.document().position_to_byte(selection.end());
            drop(inner);
            self.find.scope = Some(scope_start..scope_end);
        }
        self.find.current = None;
        self.recompute_find(cx);
        cx.notify();
    }

    /// 查找栏中切换选项（大小写 / 整词 / 正则 / 保留大小写）。
    pub fn toggle_find_option(&mut self, which: u8, cx: &mut Context<Self>) {
        self.find.input_focused = true;
        match which {
            0 => self.find.case_sensitive = !self.find.case_sensitive,
            1 => self.find.whole_word = !self.find.whole_word,
            2 => self.find.regex = !self.find.regex,
            _ => self.find.preserve_case = !self.find.preserve_case,
        }
        self.find.current = None;
        self.recompute_find(cx);
        cx.notify();
    }

    /// 一次性设置查找选项（全局搜索跳转/跨 Tab 同步）。
    #[allow(clippy::fn_params_excessive_bools)]
    pub fn set_find_options(
        &mut self,
        case_sensitive: bool,
        whole_word: bool,
        regex: bool,
        preserve_case: bool,
        cx: &mut Context<Self>,
    ) {
        self.find.case_sensitive = case_sensitive;
        self.find.whole_word = whole_word;
        self.find.regex = regex;
        self.find.preserve_case = preserve_case;
        self.find.current = None;
        self.recompute_find(cx);
        cx.notify();
    }

    /// 程序化设置查找串。
    pub fn set_find_query(&mut self, query: impl Into<String>, cx: &mut Context<Self>) {
        self.find.query = query.into();
        self.find.query_cursor = self.find.query.len();
        self.find.select_all = false;
        self.find.ime_marked = None;
        self.find.current = None;
        self.recompute_find(cx);
        cx.notify();
    }

    /// 程序化设置替换串。
    pub fn set_find_replacement(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.find.replacement = text.into();
        self.find.replacement_cursor = self.find.replacement.len();
        self.find.select_all = false;
        self.find.ime_marked = None;
        cx.notify();
    }
}

/// 字面量查询向右扩展时，新匹配只能出现在旧匹配的起始位置；按行局部校验即可。
fn extend_literal_matches(
    document: &qraft_editor::TextDocument,
    previous: &[FindMatch],
    query: &str,
    case_sensitive: bool,
) -> Vec<FindMatch> {
    let needed = query.chars().count();
    let query_bytes = query.len();
    let mut matches = Vec::new();
    for matched in previous {
        if matched.start.line != matched.end.line {
            continue;
        }
        let line = document.line(matched.start.line);
        let Some((start_byte, _)) = line.char_indices().nth(matched.start.column) else {
            continue;
        };
        let rest = &line[start_byte..];
        let end_rel = rest
            .char_indices()
            .nth(needed)
            .map_or(rest.len(), |(index, _)| index);
        let candidate = &rest[..end_rel];
        if candidate.chars().count() != needed {
            continue;
        }
        let equal = if case_sensitive {
            candidate == query
        } else {
            candidate.eq_ignore_ascii_case(query)
        };
        if !equal {
            continue;
        }
        let start_byte = matched.byte_range.start;
        matches.push(FindMatch {
            start: matched.start,
            end: ModelPosition::new(matched.start.line, matched.start.column + needed),
            byte_range: start_byte..start_byte + query_bytes,
        });
        if matches.len() >= MATCHES_LIMIT {
            break;
        }
    }
    matches
}

fn edit_range(
    text: &str,
    cursor: usize,
    select_all: bool,
    marked: Option<Range<usize>>,
) -> (usize, usize) {
    if let Some(marked) = marked
        && marked.start <= marked.end
        && marked.end <= text.len()
        && text.is_char_boundary(marked.start)
        && text.is_char_boundary(marked.end)
    {
        return (marked.start, marked.end);
    }
    if select_all {
        return (0, text.len());
    }
    let cursor = clamp_boundary(text, cursor);
    (cursor, cursor)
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
