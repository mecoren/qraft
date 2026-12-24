//! 正则测试（Regex Lab）：本地 `logic::regex_lab` 内核，不经 IPC。
//!
//! 与 Tauri Regex Lab 对齐的四模式工作区：匹配 / 替换 / 单元测试 / 工具
//! （调试回放 + 六语言代码生成）。匹配、解释树、截断与编译错误列号全部由
//! `regex_lab` 计算并放在后台线程执行，UI 线程只做投影与高亮。

// gpui 事件处理器统一使用 `&mut Context` 签名（与仓库现有工具一致），
// 即便个别分支只读；视图分支用 `if let/else` 表达错误/正常两态更直观。
#![allow(
    clippy::needless_pass_by_ref_mut,
    clippy::option_if_let_else,
    clippy::too_many_lines
)]

use std::collections::HashSet;
use std::ops::Range;
#[cfg(not(test))]
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use gpui::component::input::{
    EditorState, FoldRange, HighlightStyleResolver, Input, InputEdit, InputEvent,
    InputHighlighter, InputState, Rope, Textarea, TextareaState,
};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, Icon, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Context, Focusable as _, HighlightStyle,
    InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Subscription, Task, TestSupportExt, Window,
    div, px,
};

use crate::i18n::{self, Lang};
use crate::logic::regex_data_generated as regex_data;
use crate::logic::regex_data_generated::TemplateItem;
use crate::logic::regex_lab::{
    self, CodegenLanguage, RegexDebugOutput, RegexLiveInput, RegexLiveOutput, RegexTestResult,
    RegexTestCase, RegexTestsOutput,
};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 正则标志位：九枚字符与 Tauri 输入条一致；`g/u/y` 接受但由引擎语义忽略。
#[allow(clippy::struct_excessive_bools)] // 九个正交开关
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct FlagSet {
    global: bool,
    ignore_case: bool,
    multi_line: bool,
    dot_matches_new_line: bool,
    ignore_whitespace: bool,
    swap_greed: bool,
    unicode: bool,
    sticky: bool,
    crlf: bool,
}

impl FlagSet {
    /// 默认开启 `g`（与 Tauri `DEFAULT_SESSION.flags = 'g'` 一致）。
    const fn with_defaults() -> Self {
        Self {
            global: true,
            ignore_case: false,
            multi_line: false,
            dot_matches_new_line: false,
            ignore_whitespace: false,
            swap_greed: false,
            unicode: false,
            sticky: false,
            crlf: false,
        }
    }

    /// 按 `g i m s x U u y R` 的固定顺序拼出 flags 字符串。
    fn as_string(self) -> String {
        let mut flags = String::with_capacity(9);
        for (active, ch) in [
            (self.global, 'g'),
            (self.ignore_case, 'i'),
            (self.multi_line, 'm'),
            (self.dot_matches_new_line, 's'),
            (self.ignore_whitespace, 'x'),
            (self.swap_greed, 'U'),
            (self.unicode, 'u'),
            (self.sticky, 'y'),
            (self.crlf, 'R'),
        ] {
            if active {
                flags.push(ch);
            }
        }
        flags
    }
}

/// 标志位种类：统一驱动开关状态、i18n 文案与 `FlagSet` 读写。
#[derive(Debug, Clone, Copy)]
enum FlagKind {
    Global,
    IgnoreCase,
    MultiLine,
    DotAll,
    IgnoreWhitespace,
    SwapGreed,
    Unicode,
    Sticky,
    Crlf,
}

impl FlagKind {
    const ALL: [Self; 9] = [
        Self::Global,
        Self::IgnoreCase,
        Self::MultiLine,
        Self::DotAll,
        Self::IgnoreWhitespace,
        Self::SwapGreed,
        Self::Unicode,
        Self::Sticky,
        Self::Crlf,
    ];

    const fn element_id(self) -> &'static str {
        match self {
            Self::Global => "regex-flag-g",
            Self::IgnoreCase => "regex-flag-i",
            Self::MultiLine => "regex-flag-m",
            Self::DotAll => "regex-flag-s",
            Self::IgnoreWhitespace => "regex-flag-x",
            Self::SwapGreed => "regex-flag-U",
            Self::Unicode => "regex-flag-u",
            Self::Sticky => "regex-flag-y",
            Self::Crlf => "regex-flag-R",
        }
    }

    const fn label_key(self) -> &'static str {
        match self {
            Self::Global => "tools.regex_tester.flag_g",
            Self::IgnoreCase => "tools.regex_tester.flag_i",
            Self::MultiLine => "tools.regex_tester.flag_m",
            Self::DotAll => "tools.regex_tester.flag_s",
            Self::IgnoreWhitespace => "tools.regex_tester.flag_x",
            Self::SwapGreed => "tools.regex_tester.flag_U",
            Self::Unicode => "tools.regex_tester.flag_u",
            Self::Sticky => "tools.regex_tester.flag_y",
            Self::Crlf => "tools.regex_tester.flag_R",
        }
    }

    const fn flag_char(self) -> &'static str {
        match self {
            Self::Global => "g",
            Self::IgnoreCase => "i",
            Self::MultiLine => "m",
            Self::DotAll => "s",
            Self::IgnoreWhitespace => "x",
            Self::SwapGreed => "U",
            Self::Unicode => "u",
            Self::Sticky => "y",
            Self::Crlf => "R",
        }
    }

    const fn get(self, flags: FlagSet) -> bool {
        match self {
            Self::Global => flags.global,
            Self::IgnoreCase => flags.ignore_case,
            Self::MultiLine => flags.multi_line,
            Self::DotAll => flags.dot_matches_new_line,
            Self::IgnoreWhitespace => flags.ignore_whitespace,
            Self::SwapGreed => flags.swap_greed,
            Self::Unicode => flags.unicode,
            Self::Sticky => flags.sticky,
            Self::Crlf => flags.crlf,
        }
    }

    const fn set(self, flags: &mut FlagSet, value: bool) {
        match self {
            Self::Global => flags.global = value,
            Self::IgnoreCase => flags.ignore_case = value,
            Self::MultiLine => flags.multi_line = value,
            Self::DotAll => flags.dot_matches_new_line = value,
            Self::IgnoreWhitespace => flags.ignore_whitespace = value,
            Self::SwapGreed => flags.swap_greed = value,
            Self::Unicode => flags.unicode = value,
            Self::Sticky => flags.sticky = value,
            Self::Crlf => flags.crlf = value,
        }
    }
}

/// 模板 flags 字符串（如 `gi`）→ `FlagSet`。
fn flags_from_str(flags: &str) -> FlagSet {
    let mut set = FlagSet::default();
    for ch in flags.chars() {
        match ch {
            'g' => set.global = true,
            'i' => set.ignore_case = true,
            'm' => set.multi_line = true,
            's' => set.dot_matches_new_line = true,
            'x' => set.ignore_whitespace = true,
            'U' => set.swap_greed = true,
            'u' => set.unicode = true,
            'y' => set.sticky = true,
            'R' => set.crlf = true,
            _ => {}
        }
    }
    set
}

/// 工具模式：匹配 / 替换 / 单元测试 / 工具。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RegexMode {
    Match,
    Replace,
    UnitTests,
    Tools,
}

impl RegexMode {
    #[cfg(not(test))]
    const fn as_session(self) -> &'static str {
        match self {
            Self::Match => "match",
            Self::Replace => "replace",
            Self::UnitTests => "tests",
            Self::Tools => "tools",
        }
    }

    fn from_session(value: &str) -> Option<Self> {
        match value {
            "match" => Some(Self::Match),
            "replace" => Some(Self::Replace),
            "tests" => Some(Self::UnitTests),
            "tools" => Some(Self::Tools),
            _ => None,
        }
    }

    const fn tab_key(self) -> &'static str {
        match self {
            Self::Match => "tools.regex_tester.tab_match",
            Self::Replace => "tools.regex_tester.tab_substitution",
            Self::UnitTests => "tools.regex_tester.tab_tests",
            Self::Tools => "tools.regex_tester.tab_tools",
        }
    }

    const fn element_id(self) -> &'static str {
        match self {
            Self::Match => "regex-mode-match",
            Self::Replace => "regex-mode-replace",
            Self::UnitTests => "regex-mode-tests",
            Self::Tools => "regex-mode-tools",
        }
    }
}

/// 工具页的子页签：调试器 / 代码生成器。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ToolTab {
    Debugger,
    Codegen,
}

/// 持久化的 Regex Lab 会话（`data_dir/regex-session.json`）。
///
/// 与 Tauri 的 `qraft.regex_lab.session.v1` localStorage 同字段语义：模式 /
/// 标志 / 待测文本 / 替换文本 / 单元测试用例。GPUI 不能读 localStorage，
/// 因此落同目录数据文件；新版本新增字段一律 `#[serde(default)]`。
#[derive(Default, Serialize, Deserialize)]
struct RegexSession {
    #[serde(default)]
    pattern: String,
    #[serde(default)]
    flags: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    replacement: String,
    #[serde(default)]
    cases: Vec<RegexSessionCase>,
    #[serde(default)]
    mode: String,
}

#[derive(Default, Serialize, Deserialize)]
struct RegexSessionCase {
    #[serde(default)]
    description: String,
    #[serde(default)]
    text: String,
    #[serde(default = "default_should_match")]
    should_match: bool,
}

const fn default_should_match() -> bool {
    true
}

#[cfg(not(test))]
fn session_path() -> PathBuf {
    qraft_runtime::paths::data_dir().join("regex-session.json")
}

impl RegexSession {
    fn load() -> Self {
        // 无头测试不读真实用户会话，避免用例结果依赖本机数据。
        #[cfg(test)]
        {
            Self::default()
        }
        #[cfg(not(test))]
        {
            std::fs::read_to_string(session_path())
                .ok()
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default()
        }
    }
}

/// 一条测试用例：描述 / 文本输入实体 + 断言 + 最近一次结果。
struct TestCaseRow {
    id: u64,
    description: gpui::Entity<InputState>,
    text: gpui::Entity<TextareaState>,
    should_match: bool,
    result: Option<RegexTestResult>,
}

/// 正则测试工具视图。
#[allow(clippy::struct_excessive_bools)]
pub struct RegexTesterView {
    pattern: gpui::Entity<InputState>,
    text: gpui::Entity<EditorState>,
    mode: RegexMode,
    replacement: gpui::Entity<InputState>,
    flags: FlagSet,
    live: Option<RegexLiveOutput>,
    loading: bool,
    error: Option<String>,
    error_column: Option<usize>,
    /// 首屏渲染上限；「再显示 N 条」按 200 递增。
    display_limit: usize,
    hovered: Option<usize>,
    /// 单元测试工作区。
    cases: Vec<TestCaseRow>,
    next_case_id: u64,
    /// 两段式删除确认：第一次点击只武装，第二次才真正移除（Tauri Popover 同语义）。
    pending_remove: Option<u64>,
    pending_clear: bool,
    tests_output: Option<RegexTestsOutput>,
    tests_running: bool,
    /// 工具子页签与结果。
    tool_tab: ToolTab,
    debug: Option<RegexDebugOutput>,
    debug_running: bool,
    codegen_language: CodegenLanguage,
    codegen_code: String,
    task: Option<Task<()>>,
    /// 代次：大文本计算可能被下一次输入超前，旧结果不得覆盖新结果。
    run_seq: u64,
    debounce: Option<Task<()>>,
    window_handle: AnyWindowHandle,
    /// 右栏下部「快速参考 / 常用模板」页签与过滤/折叠状态。
    right_tab: RightTab,
    aux_query: gpui::Entity<InputState>,
    collapsed_ref: HashSet<String>,
    collapsed_tpl: HashSet<String>,
    /// 解释树折叠节点路径集合；不在集合内即展开。
    collapsed_explain: HashSet<String>,
    subs: Vec<Subscription>,
    /// 会话落盘的 800ms 防抖任务。
    session_task: Option<Task<()>>,
}

/// 右栏下部页签。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RightTab {
    Reference,
    Templates,
}

impl RegexTesterView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let session = RegexSession::load();
        let pattern = cx.new(|cx| {
            let mut state =
                InputState::new(window, cx)
                    .placeholder(i18n::t(lang, "tools.regex_tester.pattern_placeholder"));
            if !session.pattern.is_empty() {
                state.set_value(session.pattern.clone(), window, cx);
            }
            if let Ok(value) = std::env::var("QRAFT_GPUI_REGEX_PATTERN") {
                state.set_value(value, window, cx);
            }
            state
        });
        let text = cx.new(|cx| {
            let state = EditorState::new(window, cx).line_number(true).language("text")
                .placeholder(i18n::t(lang, "tools.regex_tester.text_placeholder"));
            let state = if session.text.is_empty() {
                state
            } else {
                state.default_value(session.text.clone())
            };
            match std::env::var("QRAFT_GPUI_REGEX_TEXT") {
                Ok(sample) => state.default_value(sample),
                Err(_) => state,
            }
        });
        let replacement = cx.new(|cx| {
            let mut state = InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.regex_tester.substitution_placeholder"));
            if !session.replacement.is_empty() {
                state.set_value(session.replacement.clone(), window, cx);
            }
            if let Ok(value) = std::env::var("QRAFT_GPUI_REGEX_REPLACE") {
                state.set_value(value, window, cx);
            }
            state
        });

        let aux_query = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.regex_tester.quick_reference_search"))
        });
        let mut view = Self {
            pattern,
            text,
            mode: match std::env::var("QRAFT_GPUI_REGEX_MODE").as_deref() {
                Ok("replace") => RegexMode::Replace,
                Ok("tests") => RegexMode::UnitTests,
                Ok("tools") => RegexMode::Tools,
                Err(_) => RegexMode::from_session(&session.mode).unwrap_or(RegexMode::Match),
                _ => RegexMode::Match,
            },
            replacement,
            flags: if session.flags.is_empty() {
                FlagSet::with_defaults()
            } else {
                flags_from_str(&session.flags)
            },
            live: None,
            loading: false,
            error: None,
            error_column: None,
            display_limit: 200,
            hovered: None,
            cases: Vec::new(),
            next_case_id: 1,
            pending_remove: None,
            pending_clear: false,
            tests_output: None,
            tests_running: false,
            tool_tab: ToolTab::Debugger,
            debug: None,
            debug_running: false,
            codegen_language: CodegenLanguage::Rust,
            codegen_code: String::new(),
            task: None,
            run_seq: 0,
            debounce: None,
            window_handle: window.window_handle(),
            right_tab: RightTab::Reference,
            aux_query,
            collapsed_ref: HashSet::new(),
            collapsed_tpl: HashSet::new(),
            collapsed_explain: HashSet::new(),
            subs: Vec::new(),
            session_task: None,
        };

        // 恢复持久化的单元测试用例（描述 / 文本 / 断言）。
        for case in session.cases {
            let description_text = case.description;
            let case_text = case.text;
            let description = cx.new(|cx| {
                let mut state = InputState::new(window, cx)
                    .placeholder(i18n::t(lang, "tools.regex_tester.case_description"));
                if !description_text.is_empty() {
                    state.set_value(description_text.clone(), window, cx);
                }
                state
            });
            let text = cx.new(|cx| {
                let mut state = TextareaState::new(window, cx)
                    .placeholder(i18n::t(lang, "tools.regex_tester.case_text_placeholder"));
                if !case_text.is_empty() {
                    state.set_value(case_text.clone(), window, cx);
                }
                state
            });
            let id = view.next_case_id;
            view.next_case_id = view.next_case_id.wrapping_add(1);
            view.cases.push(TestCaseRow {
                id,
                description,
                text,
                should_match: case.should_match,
                result: None,
            });
        }

        let pattern_sub = cx.subscribe(&view.pattern, move |this: &mut ToolView, _, event, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(view) = this.regex_mut()
            {
                view.schedule_run(lang, cx);
            }
        });
        let text_sub = cx.subscribe(&view.text, move |this: &mut ToolView, _, event, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(view) = this.regex_mut()
            {
                view.schedule_run(lang, cx);
            }
        });
        let replacement_sub =
            cx.subscribe(&view.replacement, move |this: &mut ToolView, _, event, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.regex_mut()
                {
                    view.schedule_run(lang, cx);
                }
            });
        let aux_sub = cx.subscribe(&view.aux_query, |_this: &mut ToolView, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        view.subs = vec![pattern_sub, text_sub, replacement_sub, aux_sub];

        if std::env::var("QRAFT_GPUI_REGEX_RUN").is_ok()
            || !view.pattern.read(cx).value().is_empty()
        {
            view.run(lang, window, cx);
        }
        view
    }

    /// 输入变化后的 200ms 防抖；匹配 / 替换 / 解释共用一次本地计算。
    fn schedule_run(&mut self, lang: Lang, cx: &mut Context<ToolView>) {
        self.debounce = None;
        let handle = self.window_handle;
        self.debounce = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(200))
                .await;
            let _ = handle.update(cx, |_, window, app| {
                let _ = this.update(app, |this: &mut ToolView, cx| {
                    if let Some(view) = this.regex_mut() {
                        view.run(lang, window, cx);
                    }
                });
            });
        }));
    }

    fn live_input(&self, cx: &App) -> RegexLiveInput {
        RegexLiveInput {
            pattern: self.pattern.read(cx).value().to_string(),
            flags: self.flags.as_string(),
            test_text: self.text.read(cx).value().to_string(),
            substitution: if self.mode == RegexMode::Replace {
                self.replacement.read(cx).value().to_string()
            } else {
                String::new()
            },
        }
    }

    /// 800ms 防抖后把会话写入 `data_dir/regex-session.json`。
    fn schedule_session_persist(&mut self, cx: &mut Context<ToolView>) {
        let _ = self.session_task.take();
        let handle = self.window_handle;
        self.session_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(800))
                .await;
            let _ = handle.update(cx, |_, _, cx| {
                let _ = this.update(cx, |this: &mut ToolView, cx| {
                    if let Some(view) = this.regex_mut() {
                        view.persist_session(cx);
                    }
                });
            });
        }));
    }

    #[cfg(not(test))]
    fn session_snapshot(&self, cx: &App) -> RegexSession {
        RegexSession {
            pattern: self.pattern.read(cx).value().to_string(),
            flags: self.flags.as_string(),
            text: self.text.read(cx).value().to_string(),
            replacement: self.replacement.read(cx).value().to_string(),
            cases: self
                .cases
                .iter()
                .map(|row| RegexSessionCase {
                    description: row.description.read(cx).value().to_string(),
                    text: row.text.read(cx).value().to_string(),
                    should_match: row.should_match,
                })
                .collect(),
            mode: self.mode.as_session().to_string(),
        }
    }

    /// 快照在 UI 线程读取实体，JSON 序列化与写盘交给后台线程。
    /// 快照在 UI 线程读取实体，JSON 序列化与写盘交给后台线程。
    #[cfg(not(test))]
    fn persist_session(&self, cx: &Context<ToolView>) {
        let Ok(json) = serde_json::to_vec_pretty(&self.session_snapshot(cx)) else {
            return;
        };
        let path = session_path();
        cx.background_spawn(async move {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, json).is_ok() && std::fs::rename(&tmp, &path).is_err() {
                let _ = std::fs::remove_file(&tmp);
            }
        })
        .detach();
    }

    /// 无头测试不落盘，避免污染本机会话文件。
    #[cfg(test)]
    #[allow(clippy::unused_self, clippy::missing_const_for_fn)]
    fn persist_session(&self, _cx: &Context<ToolView>) {}

    /// 全局 Ctrl+Enter：单元测试页签运行全部用例，其余页签重跑匹配/替换分析。
    pub fn shortcut_execute(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        if self.mode == RegexMode::UnitTests {
            self.run_tests(i18n::current(), window, cx);
        } else {
            self.run(i18n::current(), window, cx);
        }
    }

    /// 本地计算一次 Regex Lab 输出；后台执行，避免大文本阻塞首帧。
    pub fn run(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        self.schedule_session_persist(cx);
        self.run_seq = self.run_seq.wrapping_add(1);
        let seq = self.run_seq;
        let input = self.live_input(cx);
        self.error = None;
        self.loading = !input.pattern.is_empty();
        if input.pattern.is_empty() {
            self.live = None;
            self.loading = false;
            self.error = None;
            self.error_column = None;
            self.hovered = None;
            self.install_highlight(cx);
            cx.notify();
            return;
        }

        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let output = async_cx
                .background_executor()
                .spawn(async move { regex_lab::regex_live_inner(&input) })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.regex_mut() else {
                    return;
                };
                if view.run_seq != seq {
                    return;
                }
                let _ = lang;
                view.task = None;
                view.loading = false;
                view.hovered = None;
                view.display_limit = 200;
                if output.ok {
                    view.error = None;
                    view.error_column = None;
                } else if let Some(error) = output.compile_error.clone() {
                    view.error = Some(format!("{}: {}", error.title, error.message));
                    view.error_column = Some(usize::try_from(error.column).unwrap_or(0));
                }
                view.live = Some(output);
                view.install_highlight(cx);
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn set_mode(
        &mut self,
        mode: RegexMode,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        match mode {
            RegexMode::UnitTests => self.run_tests(lang, window, cx),
            RegexMode::Tools => {}
            RegexMode::Match | RegexMode::Replace => self.run(lang, window, cx),
        }
        cx.notify();
    }

    /// 悬停匹配行时把该区间推给编辑器高亮；离开时清空。
    fn set_hover(&mut self, index: Option<usize>, cx: &mut Context<ToolView>) {
        if self.hovered == index {
            return;
        }
        self.hovered = index;
        self.install_highlight(cx);
        cx.notify();
    }

    /// 把当前匹配区间（以及悬停区间）安装为编辑器高亮器。
    fn install_highlight(&self, cx: &mut Context<ToolView>) {
        let text = self.text.read(cx).value().to_string();
        let spans: Vec<(usize, usize)> = self
            .live
            .as_ref()
            .filter(|live| live.ok)
            .map(|live| {
                live.matches
                    .iter()
                    .take(self.display_limit)
                    .filter_map(|row| {
                        let start = char_to_byte(&text, row.range.0);
                        let end = char_to_byte(&text, row.range.1);
                        (start < end).then_some((start, end))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let active = self.hovered.and_then(|index| {
            let row = self.live.as_ref()?.matches.get(index)?;
            let start = char_to_byte(&text, row.range.0);
            let end = char_to_byte(&text, row.range.1);
            (start < end).then_some((start, end))
        });
        let theme = cx.theme();
        let highlighter = MatchHighlighter {
            spans,
            active,
            color: theme.primary.opacity(0.16),
            active_color: theme.primary.opacity(0.32),
        };
        self.text.update(cx, |state, cx| {
            state.set_highlighter_factory(
                Rc::new(move |_language| {
                    Some(Box::new(highlighter.clone()) as Box<dyn InputHighlighter>)
                }),
                cx,
            );
        });
    }

    // ============================================================
    // 单元测试
    // ============================================================

    fn add_case(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let lang = i18n::current();
        let description = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.regex_tester.case_description"))
        });
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.regex_tester.case_text_placeholder"))
        });
        let id = self.next_case_id;
        self.next_case_id = self.next_case_id.wrapping_add(1);
        self.cases.push(TestCaseRow {
            id,
            description,
            text,
            should_match: true,
            result: None,
        });
        self.tests_output = None;
        self.schedule_session_persist(cx);
        cx.notify();
    }

    fn remove_case(&mut self, id: u64, cx: &mut Context<ToolView>) {
        if self.pending_remove != Some(id) {
            self.pending_remove = Some(id);
            self.pending_clear = false;
            cx.notify();
            return;
        }
        self.pending_remove = None;
        self.cases.retain(|row| row.id != id);
        self.tests_output = None;
        self.schedule_session_persist(cx);
        cx.notify();
    }

    fn clear_cases(&mut self, cx: &mut Context<ToolView>) {
        if !self.pending_clear {
            self.pending_clear = true;
            self.pending_remove = None;
            cx.notify();
            return;
        }
        self.pending_clear = false;
        self.cases.clear();
        self.tests_output = None;
        self.schedule_session_persist(cx);
        cx.notify();
    }

    /// 取消两段式删除确认。
    fn cancel_pending_confirm(&mut self, cx: &mut Context<ToolView>) {
        self.pending_remove = None;
        self.pending_clear = false;
        cx.notify();
    }

    fn toggle_case_expectation(&mut self, id: u64, cx: &mut Context<ToolView>) {
        if let Some(row) = self.cases.iter_mut().find(|row| row.id == id) {
            row.should_match = !row.should_match;
            row.result = None;
        }
        self.tests_output = None;
        self.schedule_session_persist(cx);
        cx.notify();
    }

    /// 运行全部用例；pattern 无效时直接展示编译错误（不清空用例）。
    fn run_tests(&mut self, _lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        if self.cases.is_empty() {
            self.tests_output = Some(RegexTestsOutput {
                ok: true,
                compile_error: None,
                results: Vec::new(),
                passed: 0,
                failed: 0,
            });
            cx.notify();
            return;
        }
        let pattern = self.pattern.read(cx).value().to_string();
        let flags = self.flags.as_string();
        let cases: Vec<RegexTestCase> = self
            .cases
            .iter()
            .map(|row| RegexTestCase {
                description: row.description.read(cx).value().to_string(),
                text: row.text.read(cx).value().to_string(),
                should_match: row.should_match,
                expected_match: None,
                expected_groups: Vec::new(),
            })
            .collect();
        self.tests_running = true;
        self.tests_output = None;
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let output = async_cx
                .background_executor()
                .spawn(async move { regex_lab::regex_tests_inner(&pattern, &flags, &cases) })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.regex_mut() else {
                    return;
                };
                view.tests_running = false;
                for (row, result) in view.cases.iter_mut().zip(&output.results) {
                    row.result = Some(result.clone());
                }
                view.tests_output = Some(output);
                cx.notify();
            });
        }));
        cx.notify();
    }

    // ============================================================
    // 工具：调试器 / 代码生成
    // ============================================================

    fn run_debugger(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let pattern = self.pattern.read(cx).value().to_string();
        let flags = self.flags.as_string();
        let text = self.text.read(cx).value().to_string();
        if pattern.is_empty() || text.is_empty() {
            return;
        }
        self.debug_running = true;
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let output = async_cx
                .background_executor()
                .spawn(async move { regex_lab::regex_debug_inner(&pattern, &flags, &text) })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.regex_mut() else {
                    return;
                };
                view.debug_running = false;
                view.debug = Some(output);
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn generate_code(&mut self, cx: &mut Context<ToolView>) {
        let pattern = self.pattern.read(cx).value().to_string();
        if pattern.is_empty() {
            return;
        }
        let substitution = self.replacement.read(cx).value().to_string();
        self.codegen_code = regex_lab::codegen_inner(
            self.codegen_language,
            &pattern,
            &self.flags.as_string(),
            (!substitution.is_empty()).then_some(substitution.as_str()),
        )
        .code;
        cx.notify();
    }

    // ============================================================
    // 渲染
    // ============================================================

    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let pattern_empty = self.pattern.read(cx).value().trim().is_empty();
        let status = self.status_badge(lang, pattern_empty);
        let truncated = self
            .live
            .as_ref()
            .is_some_and(|live| live.ok && (live.truncated_text || live.matches_truncated));

        let pattern_bar = div()
            .flex()
            .flex_col()
            .bg(theme.popover)
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(12.))
                    .py(px(8.))
                    .child(
                        Icon::empty()
                            .path(crate::ui::icon_path("regex"))
                            .size(px(16.))
                            .text_color(theme.muted_foreground),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(gpui::rems(12.0 / 15.0))
                                    .font_family(theme.mono_font_family.clone())
                                    .text_color(theme.muted_foreground)
                                    .child("/"),
                            )
                            .child(Input::new(&self.pattern).small().flex_1())
                            .child(
                                div()
                                    .text_size(gpui::rems(12.0 / 15.0))
                                    .font_family(theme.mono_font_family.clone())
                                    .text_color(theme.muted_foreground)
                                    .child("/"),
                            ),
                    )
                    .child(self.render_flags(lang, cx))
                    .child(
                        div()
                            .flex_shrink_0()
                            .min_w(px(140.))
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(theme.muted_foreground)
                            .child(status),
                    ),
            )
            .children(
                self.error
                    .as_ref()
                    .map(|error| compile_error_bar(error, self.error_column, cx)),
            )
            .children(truncated.then(|| {
                div()
                    .px(px(12.))
                    .py(px(3.))
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.warning)
                    .bg(theme.warning.opacity(0.1))
                    .child(i18n::t(lang, "tools.regex_tester.truncated_hint"))
                    .into_any_element()
            }))
            .children(
                self.live
                    .as_ref()
                    .filter(|live| live.truncated_text)
                    .map(|_| {
                        div()
                            .px(px(12.))
                            .py(px(3.))
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(theme.muted_foreground)
                            .child(i18n::t(lang, "tools.regex_tester.text_truncated"))
                            .into_any_element()
                    }),
            );

        let text_body = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(config::editor(&self.text, false))
            .into_any_element();
        let left = config::text_pane(
            i18n::t(lang, "tools.regex_tester.text_title").to_string(),
            Vec::new(),
            text_body,
            cx,
        );

        let mut mode_tabs = div().flex().items_center().gap(px(1.)).min_w_0();
        for mode in [
            RegexMode::Match,
            RegexMode::Replace,
            RegexMode::UnitTests,
            RegexMode::Tools,
        ] {
            mode_tabs = mode_tabs.child(mode_tab(mode, lang, self.mode, cx));
        }

        let header = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(4.))
            .h(px(26.))
            .px(px(4.))
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .child(mode_tabs)
            .child(div().flex_shrink_0().items_center().child(copy_action(lang, cx)));

        let body = self.render_body(lang, cx);
        let middle = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(header)
            .child(body);

        let explanation = self.render_explain(lang, cx);
        let split = config::split_three(
            "regex-split",
            crate::ui::tools::config::viewport_size(window).0,
            [32.0, 34.0, 34.0],
            [left, middle.into_any_element(), explanation],
            cx,
        );

        div()
            .id("regex-tester")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(pattern_bar)
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }

    fn render_flags(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let mut row = div().flex().items_center().gap(px(4.));
        for kind in FlagKind::ALL {
            row = row.child(flag_toggle(kind, lang, self.flags, cx));
        }
        row.into_any_element()
    }

    /// 右侧结果面板：按模式分派。
    fn render_body(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let pattern_empty = self.pattern.read(cx).value().trim().is_empty();
        match self.mode {
            RegexMode::Replace => self.render_replace(lang, cx),
            RegexMode::UnitTests => self.render_tests(lang, cx),
            RegexMode::Tools => self.render_tools(lang, cx),
            RegexMode::Match => self.render_match(pattern_empty, lang, cx),
        }
    }

    /// 右栏下部：快速参考 / 常用模板双页签（Tauri Regex Lab 同款）。
    fn render_aux(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let active = self.right_tab;
        let tab = |id: &'static str,
                   label_key: &'static str,
                   value: RightTab,
                   cx: &Context<ToolView>| {
            let selected = active == value;
            div()
                .id(id)
                .role(gpui::Role::Button)
                .aria_selected(selected)
                .flex()
                .items_center()
                .h_full()
                .px(px(10.))
                .text_size(gpui::rems(12.0 / 15.0))
                .when(selected, |this| {
                    this.border_b_2()
                        .border_color(theme.primary)
                        .text_color(theme.foreground)
                })
                .when(!selected, |this| this.text_color(theme.muted_foreground))
                .cursor_pointer()
                .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.regex_mut() {
                        view.right_tab = value;
                        cx.notify();
                    }
                }))
                .child(i18n::t(lang, label_key))
                .into_any_element()
        };

        let query = self.aux_query.read(cx).value().to_lowercase();
        let query = query.trim().to_string();
        let mut list = div()
            .id("regex-aux-scroll")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .p(px(6.));

        match active {
            RightTab::Reference => {
                for category in regex_data::QUICK_REFERENCE {
                    let category_label =
                        i18n::t(lang, &format!("tools.regex_tester.ref_{}", category.id));
                    let collapsed = self.collapsed_ref.contains(category.id) && query.is_empty();
                    let mut tokens = Vec::new();
                    for token in category.tokens {
                        let desc =
                            i18n::t(lang, &format!("tools.regex_tester.qr_{}", token.qr_key));
                        if !query.is_empty()
                            && !token.syntax.to_lowercase().contains(&query)
                            && !desc.to_lowercase().contains(&query)
                        {
                            continue;
                        }
                        let syntax = token.syntax.to_string();
                        let syntax_for_click = syntax.clone();
                        tokens.push(
                            div()
                                .id(gpui::SharedString::from(format!(
                                    "regex-ref-{}-{}",
                                    category.id, token.qr_key
                                )))
                                .role(gpui::Role::Button)
                                .aria_label(format!("{syntax} {desc}"))
                                .flex()
                                .flex_col()
                                .items_start()
                                .gap(px(1.))
                                .px(px(6.))
                                .py(px(3.))
                                .rounded(px(6.))
                                .cursor_pointer()
                                .hover(move |style| style.bg(theme.accent))
                                .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                                    if let Some(view) = this.regex_mut() {
                                        view.insert_reference(&syntax_for_click, token.cursor_offset, lang, window, cx);
                                    }
                                }))
                                .child(
                                    div()
                                        .font_family(theme.mono_font_family.clone())
                                        .text_size(gpui::rems(12.0 / 15.0))
                                        .text_color(theme.primary)
                                        .child(syntax),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .text_size(gpui::rems(11.0 / 15.0))
                                        .text_color(theme.muted_foreground)
                                        .child(desc),
                                )
                                .into_any_element(),
                        );
                    }
                    if tokens.is_empty() {
                        continue;
                    }
                    let category_id = category.id.to_string();
                    list = list.child(
                        div()
                            .id(gpui::SharedString::from(format!(
                                "regex-ref-category-{}",
                                category.id
                            )))
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .role(gpui::Role::Button)
                            .aria_label(category_label)
                            .aria_expanded(!collapsed)
                            .cursor_pointer()
                            .px(px(4.))
                            .py(px(2.))
                            .text_size(gpui::rems(12.0 / 15.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.muted_foreground)
                            .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                                if let Some(view) = this.regex_mut() {
                                    if view.collapsed_ref.contains(&category_id) {
                                        view.collapsed_ref.remove(&category_id);
                                    } else {
                                        view.collapsed_ref.insert(category_id.clone());
                                    }
                                    cx.notify();
                                }
                            }))
                            .child(
                                Icon::empty()
                                    .path(crate::ui::icon_path(if collapsed {
                                        "chevron-right"
                                    } else {
                                        "chevron-down"
                                    }))
                                    .size(px(12.)),
                            )
                            .child(category_label),
                    );
                    if !collapsed {
                        list = list.children(tokens);
                    }
                }
            }
            RightTab::Templates => {
                for category in regex_data::REGEX_TEMPLATES {
                    let category_label =
                        i18n::t(lang, &format!("tools.regex_tester.tplcat_{}", category.id));
                    let collapsed = self.collapsed_tpl.contains(category.id) && query.is_empty();
                    let mut rows = Vec::new();
                    for template in category.templates {
                        let desc =
                            i18n::t(lang, &format!("tools.regex_tester.tpl_{}", template.tpl_key));
                        if !query.is_empty()
                            && !template.pattern.to_lowercase().contains(&query)
                            && !desc.to_lowercase().contains(&query)
                        {
                            continue;
                        }
                        let item = template;
                        let pattern = template.pattern.to_string();
                        rows.push(
                            div()
                                .id(gpui::SharedString::from(format!(
                                    "regex-tpl-{}-{}",
                                    category.id, template.tpl_key
                                )))
                                .role(gpui::Role::Button)
                                .aria_label(format!("{desc}: {pattern}"))
                                .flex()
                                .flex_col()
                                .gap(px(1.))
                                .px(px(6.))
                                .py(px(3.))
                                .rounded(px(6.))
                                .cursor_pointer()
                                .hover(move |style| style.bg(theme.accent))
                                .on_click(cx.listener(
                                    move |this: &mut ToolView, _, window, cx| {
                                        if let Some(view) = this.regex_mut() {
                                            view.apply_template(item, lang, window, cx);
                                        }
                                    },
                                ))
                                .child(
                                    div()
                                        .text_size(gpui::rems(12.0 / 15.0))
                                        .text_color(theme.primary)
                                        .child(desc),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .font_family(theme.mono_font_family.clone())
                                        .text_size(gpui::rems(12.0 / 15.0))
                                        .text_color(theme.muted_foreground)
                                        .child(pattern),
                                )
                                .into_any_element(),
                        );
                    }
                    if rows.is_empty() {
                        continue;
                    }
                    let category_id = category.id.to_string();
                    list = list.child(
                        div()
                            .id(gpui::SharedString::from(format!(
                                "regex-tpl-category-{}",
                                category.id
                            )))
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .role(gpui::Role::Button)
                            .aria_label(category_label)
                            .aria_expanded(!collapsed)
                            .cursor_pointer()
                            .px(px(4.))
                            .py(px(2.))
                            .text_size(gpui::rems(12.0 / 15.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.muted_foreground)
                            .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                                if let Some(view) = this.regex_mut() {
                                    if view.collapsed_tpl.contains(&category_id) {
                                        view.collapsed_tpl.remove(&category_id);
                                    } else {
                                        view.collapsed_tpl.insert(category_id.clone());
                                    }
                                    cx.notify();
                                }
                            }))
                            .child(
                                Icon::empty()
                                    .path(crate::ui::icon_path(if collapsed {
                                        "chevron-right"
                                    } else {
                                        "chevron-down"
                                    }))
                                    .size(px(12.)),
                            )
                            .child(category_label),
                    );
                    if !collapsed {
                        list = list.children(rows);
                    }
                }
            }
        }

        div()
            .flex()
            .flex_col()
            .h_full()
            .min_h_0()
            .w_full()
            .border_t_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(26.))
                    .flex_shrink_0()
                    .border_b_1()
                    .border_color(theme.input)
                    .child(tab(
                        "regex-tab-reference",
                        "tools.regex_tester.quick_reference",
                        RightTab::Reference,
                        cx,
                    ))
                    .child(tab(
                        "regex-tab-templates",
                        "tools.regex_tester.templates_title",
                        RightTab::Templates,
                        cx,
                    )),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .border_b_1()
                    .border_color(theme.border)
                    .p(px(6.))
                    .child(Input::new(&self.aux_query).small().w_full()),
            )
            .child(list)
            .into_any_element()
    }

    fn insert_reference(
        &mut self,
        token: &str,
        cursor_offset: usize,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let current = self.pattern.read(cx).value().to_string();
        let next = format!("{current}{token}");
        let cursor = current.len() + cursor_offset.min(token.len());
        self.pattern.update(cx, |state, cx| {
            state.set_value(next, window, cx);
            state.set_selected_range(cursor..cursor, cx);
        });
        self.schedule_run(lang, cx);
        cx.notify();
    }

    fn apply_template(
        &mut self,
        template: &TemplateItem,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.flags = flags_from_str(template.flags);
        self.pattern.update(cx, |state, cx| {
            state.set_value(template.pattern.to_string(), window, cx);
        });
        self.text.update(cx, |state, cx| {
            state.set_value(template.sample.to_string(), window, cx);
        });
        self.schedule_run(lang, cx);
        cx.notify();
    }

    /// 右侧第三栏：上半解释树、下半快速参考 / 模板（Tauri 同构）。
    fn render_explain(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let nodes: &[crate::logic::regex_lab::RegexExplainNode] = self
            .live
            .as_ref()
            .filter(|live| live.ok)
            .map_or(&[], |live| live.explain.as_slice());
        let body = if nodes.is_empty() {
            config::empty_hint(i18n::t(lang, "tools.regex_tester.explain_empty"), cx)
        } else {
            div()
                .id("regex-explain-scroll")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .min_w_0()
                .overflow_y_scroll()
                .py(px(4.))
                .children(render_explain_nodes(
                    nodes,
                    0,
                    "",
                    &self.collapsed_explain,
                    lang,
                    cx,
                ))
                .into_any_element()
        };
        let explain = config::text_pane(
            i18n::t(lang, "tools.regex_tester.explanation").to_string(),
            Vec::new(),
            body,
            cx,
        );
        div()
            .flex()
            .flex_col()
            .h_full()
            .min_h_0()
            .w_full()
            .child(div().flex_1().min_h_0().child(explain))
            .child(div().flex_1().min_h_0().child(self.render_aux(lang, cx)))
            .into_any_element()
    }

    fn render_replace(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let replace_bar = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .py(px(6.))
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t(lang, "tools.regex_tester.substitution_label")),
            )
            .child(Input::new(&self.replacement).small().flex_1());

        let result = self
            .live
            .as_ref()
            .and_then(|live| live.substitution_result.clone());
        let body = match result {
            Some(text) => div()
                .id("regex-replace-output")
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .p(px(10.))
                .font_family(theme.mono_font_family.clone())
                .text_size(gpui::rems(12.0 / 15.0))
                .whitespace_normal()
                .child(text)
                .into_any_element(),
            None => config::empty_hint(
                i18n::t(lang, "tools.regex_tester.substitution_result"),
                cx,
            ),
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(replace_bar)
            .child(body)
            .into_any_element()
    }

    fn render_match(&self, pattern_empty: bool, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        if pattern_empty || self.live.is_none() {
            return config::empty_hint(
                i18n::t(lang, "tools.regex_tester.match_info_empty"),
                cx,
            );
        }
        let Some(live) = self.live.as_ref().filter(|live| live.ok) else {
            return config::empty_hint(i18n::t(lang, "tools.regex_tester.no_matches"), cx);
        };
        if live.matches.is_empty() {
            return config::empty_hint(i18n::t(lang, "tools.regex_tester.no_matches"), cx);
        }

        let limit = self.display_limit.min(live.matches.len());
        let cards: Vec<AnyElement> = live.matches[..limit]
            .iter()
            .enumerate()
            .map(|(index, row)| {
                render_match_row(index, row, lang, theme, self.hovered == Some(index), cx)
            })
            .collect();
        let list = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(8.))
            .children(cards)
            .children((live.matches.len() > limit).then(|| {
                let remaining = (live.matches.len() - limit).min(200);
                let label = i18n::t_with(
                    lang,
                    "tools.regex_tester.show_more",
                    &[("count", &remaining.to_string())],
                );
                div()
                    .id("regex-show-more")
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(24.))
                    .rounded(px(6.))
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .cursor_pointer()
                    .hover(move |style| style.bg(theme.accent))
                    .child(label)
                    .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.regex_mut() {
                            view.display_limit = view.display_limit.saturating_add(200);
                        }
                        cx.notify();
                    }))
            }));

        div()
            .id("regex-match-panel")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(
                div()
                    .id("regex-match-list")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .child(list),
            )
            .into_any_element()
    }

    fn render_tests(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let toolbar = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(8.))
            .py(px(6.))
            .border_b_1()
            .border_color(theme.border)
            .child(text_button(
                "regex-add-case",
                i18n::t(lang, "tools.regex_tester.add_case").to_string(),
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.regex_mut() {
                        view.add_case(window, cx);
                    }
                }),
            ))
            .child(text_button(
                "regex-run-tests",
                i18n::t(lang, "tools.regex_tester.run_tests").to_string(),
                cx,
                cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.regex_mut() {
                        view.run_tests(lang, window, cx);
                    }
                }),
            ))
            .child(text_button(
                "regex-clear-cases",
                i18n::t(lang, "tools.regex_tester.clear_cases").to_string(),
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.regex_mut() {
                        view.clear_cases(cx);
                    }
                }),
            ))
            .children(self.tests_output.as_ref().map(|output| {
                if let Some(error) = output.compile_error.as_ref() {
                    return div()
                        .ml(px(6.))
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.danger)
                        .child(format!(
                            "{}: {}: {}",
                            i18n::t(lang, "tools.regex_tester.fix_pattern_first"),
                            error.title,
                            error.message
                        ))
                        .into_any_element();
                }
                div()
                    .ml(px(6.))
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(if self.tests_running {
                        theme.muted_foreground
                    } else if output.failed > 0 {
                        theme.danger
                    } else {
                        theme.success
                    })
                    .child(format!(
                        "{} · {}",
                        i18n::t_with(
                            lang,
                            "tools.regex_tester.tests_passed",
                            &[("count", &output.passed.to_string())]
                        ),
                        i18n::t_with(
                            lang,
                            "tools.regex_tester.tests_failed",
                            &[("count", &output.failed.to_string())]
                        )
                    ))
                    .into_any_element()
            }));

        let rows: Vec<AnyElement> = self
            .cases
            .iter()
            .map(|row| {
                let case_id = row.id;
                let failed = row.result.as_ref().is_some_and(|result| !result.passed);
                div()
                    .id(format!("regex-case-{case_id}"))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .p(px(6.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(if failed { theme.danger } else { theme.border })
                    .when(failed, |this| this.bg(theme.danger.opacity(0.06)))
                    .child(
                        div()
                            .w(px(160.))
                            .flex_shrink_0()
                            .child(Input::new(&row.description).small()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h(px(48.))
                            .child(Textarea::new(&row.text).h_full().w_full()),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(theme.muted_foreground)
                            .child(i18n::t(lang, "tools.regex_tester.case_should_match"))
                            .child(
                                Switch::new(format!("regex-case-expect-{}", row.id))
                                    .checked(row.should_match)
                                    .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                                        if let Some(view) = this.regex_mut() {
                                            view.toggle_case_expectation(case_id, cx);
                                        }
                                    })),
                            ),
                    )
                    .children(row.result.as_ref().map(|result| {
                        div()
                            .flex_shrink_0()
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(if result.passed {
                                theme.success
                            } else {
                                theme.danger
                            })
                            .child(if result.passed {
                                "PASS".to_string()
                            } else {
                                format!("FAIL: {}", result.reason)
                            })
                            .into_any_element()
                    }))
                    .child(
                        div()
                            .id(format!("regex-case-remove-{case_id}"))
                            .flex_shrink_0()
                            .cursor_pointer()
                            .rounded(px(6.))
                            .p(px(2.))
                            .hover(move |style| style.bg(theme.accent))
                            .child(menu_icon("trash", theme.muted_foreground))
                            .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                                if let Some(view) = this.regex_mut() {
                                    view.remove_case(case_id, cx);
                                }
                            })),
                    )
                    .into_any_element()
            })
            .collect();

        let empty = self
            .cases
            .is_empty()
            .then(|| config::empty_hint(i18n::t(lang, "tools.regex_tester.tests_empty"), cx));
        let confirm_bar = if self.pending_clear {
            let count = self.cases.len().to_string();
            Some((
                i18n::t(lang, "tools.regex_tester.clear_cases_confirm_title").to_string(),
                i18n::t_with(
                    lang,
                    "tools.regex_tester.clear_cases_confirm_desc",
                    &[("count", &count)],
                ),
                None,
            ))
        } else {
            self.pending_remove.map(|id| {
                (
                    i18n::t(lang, "tools.regex_tester.remove_case_confirm_title").to_string(),
                    i18n::t(lang, "tools.regex_tester.remove_case_confirm_desc").to_string(),
                    Some(id),
                )
            })
        };
        let confirm_bar = confirm_bar.map(|(title, desc, remove_id)| {
            div()
                .id("regex-confirm-bar")
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(8.))
                .border_b_1()
                .border_color(theme.border)
                .px(px(8.))
                .py(px(6.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(gpui::rems(12.0 / 15.0))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(theme.foreground)
                                .child(title),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(gpui::rems(12.0 / 15.0))
                                .text_color(theme.muted_foreground)
                                .child(desc),
                        ),
                )
                .child(text_button(
                    "regex-confirm-cancel",
                    i18n::t(lang, "tools.regex_tester.cancel").to_string(),
                    cx,
                    cx.listener(|this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.regex_mut() {
                            view.cancel_pending_confirm(cx);
                        }
                    }),
                ))
                .child(text_button(
                    "regex-confirm-ok",
                    i18n::t(lang, "tools.regex_tester.confirm").to_string(),
                    cx,
                    cx.listener(move |this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.regex_mut() {
                            if let Some(id) = remove_id {
                                view.remove_case(id, cx);
                            } else {
                                view.clear_cases(cx);
                            }
                        }
                    }),
                ))
                .into_any_element()
        });
        let body = div()
            .id("regex-tests-list")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .children(rows)
            .children(empty);

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(toolbar)
            .children(confirm_bar)
            .child(body)
            .into_any_element()
    }

    fn render_tools(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let subtabs = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(2.))
            .border_b_1()
            .border_color(theme.border)
            .child(tool_tab(
                ToolTab::Debugger,
                i18n::t(lang, "tools.regex_tester.debugger"),
                self.tool_tab,
                cx,
            ))
            .child(tool_tab(
                ToolTab::Codegen,
                i18n::t(lang, "tools.regex_tester.code_generator"),
                self.tool_tab,
                cx,
            ));

        let body = match self.tool_tab {
            ToolTab::Debugger => self.render_debugger(lang, cx),
            ToolTab::Codegen => self.render_codegen(lang, cx),
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(subtabs)
            .child(body)
            .into_any_element()
    }

    fn render_debugger(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let pattern_empty = self.pattern.read(cx).value().trim().is_empty();
        let text_empty = self.text.read(cx).value().trim().is_empty();
        let toolbar = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .p(px(8.))
            .child(button_disabled(
                "regex-run-debugger",
                i18n::t(lang, "tools.regex_tester.run_debugger").to_string(),
                self.debug_running || pattern_empty || text_empty,
                cx,
                cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.regex_mut() {
                        view.run_debugger(window, cx);
                    }
                }),
            ))
            .children(self.error.as_ref().map(|error| {
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.danger)
                    .child(error.clone())
                    .into_any_element()
            }));

        let content = match self.debug.as_ref() {
            Some(output) if output.ok && !output.steps.is_empty() => {
                let steps: Vec<AnyElement> = output
                    .steps
                    .iter()
                    .take(500)
                    .enumerate()
                    .map(|(index, step)| {
                        div()
                            .id(("regex-debug-step", index))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(if step.outcome == "match" {
                                theme.success.opacity(0.5)
                            } else {
                                theme.border
                            })
                            .bg(if step.outcome == "match" {
                                theme.success.opacity(0.08)
                            } else {
                                theme.muted.opacity(0.35)
                            })
                            .px(px(6.))
                            .py(px(3.))
                            .font_family(theme.mono_font_family.clone())
                            .text_size(gpui::rems(12.0 / 15.0))
                            .child(match step.outcome.as_str() {
                                "match" => format!(
                                    "@{} match → {} (→ @{})",
                                    step.start,
                                    step.matched_text.clone().unwrap_or_default(),
                                    step.end.unwrap_or(0)
                                ),
                                _ => format!("@{} fail", step.start),
                            })
                            .into_any_element()
                    })
                    .collect();
                div()
                    .id("regex-debug-steps")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .p(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .children(steps)
                    .into_any_element()
            }
            Some(output) if output.ok => config::empty_hint(
                i18n::t(lang, "tools.regex_tester.debug_no_steps"),
                cx,
            ),
            _ => config::empty_hint(i18n::t(lang, "tools.regex_tester.debug_empty"), cx),
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(toolbar)
            .child(content)
            .into_any_element()
    }

    fn render_codegen(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let languages = [
            (CodegenLanguage::Rust, "Rust"),
            (CodegenLanguage::Javascript, "JavaScript"),
            (CodegenLanguage::Python, "Python"),
            (CodegenLanguage::Java, "Java"),
            (CodegenLanguage::Csharp, "C#"),
            (CodegenLanguage::Go, "Go"),
        ];
        let mut lang_row = div().flex().items_center().gap(px(2.));
        for (language, label) in languages {
            let active = self.codegen_language == language;
            lang_row = lang_row.child(
                div()
                    .id(format!("regex-codegen-{label}"))
                    .flex()
                    .items_center()
                    .h(px(22.))
                    .px(px(6.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .when(active, |this| {
                        this.bg(theme.primary.opacity(0.15))
                            .text_color(theme.primary)
                            .font_weight(gpui::FontWeight::MEDIUM)
                    })
                    .when(!active, |this| {
                        this.text_color(theme.muted_foreground)
                            .hover(move |style| style.bg(theme.accent))
                    })
                    .child(label)
                    .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.regex_mut() {
                            view.codegen_language = language;
                            view.generate_code(cx);
                        }
                        cx.notify();
                    })),
            );
        }
        let toolbar = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(6.))
            .p(px(8.))
            .child(lang_row)
            .child(div().flex_1())
            .child(text_button(
                "regex-generate",
                i18n::t(lang, "tools.regex_tester.generate").to_string(),
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.regex_mut() {
                        view.generate_code(cx);
                    }
                }),
            ));

        let body = if self.codegen_code.is_empty() {
            config::empty_hint(i18n::t(lang, "tools.regex_tester.codegen_empty"), cx)
        } else {
            div()
                .id("regex-codegen-output")
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .p(px(10.))
                .font_family(theme.mono_font_family.clone())
                .text_size(gpui::rems(12.0 / 15.0))
                .whitespace_normal()
                .child(self.codegen_code.clone())
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(toolbar)
            .child(body)
            .into_any_element()
    }

    /// 顶部状态徽标：执行中 / `N 个匹配 · Xms`；截断时加标记。
    fn status_badge(&self, lang: Lang, pattern_empty: bool) -> String {
        if self.loading {
            return i18n::t(lang, "tools.regex_tester.computing").to_string();
        }
        if pattern_empty {
            return String::new();
        }
        let Some(live) = self.live.as_ref() else {
            return String::new();
        };
        if !live.ok {
            return i18n::t(lang, "tools.regex_tester.compile_error_short").to_string();
        }
        let count = live.match_count.to_string();
        let count_text =
            i18n::t_with(lang, "tools.regex_tester.match_count", &[("count", &count)]);
        let truncated = if live.matches_truncated || live.truncated_text {
            format!(" · {}", i18n::t(lang, "tools.regex_tester.truncated_badge"))
        } else {
            String::new()
        };
        format!("{count_text} · {}ms{truncated}", live.duration_ms)
    }

    /// 复制当前页面的可见结果。
    fn copy_text(&self, _cx: &App) -> String {
        match self.mode {
            RegexMode::Replace => self
                .live
                .as_ref()
                .and_then(|live| live.substitution_result.clone())
                .unwrap_or_default(),
            RegexMode::Tools => self.codegen_code.clone(),
            RegexMode::UnitTests => self
                .tests_output
                .as_ref()
                .map(|output| {
                    output
                        .results
                        .iter()
                        .map(|result| {
                            format!(
                                "{}: {}",
                                result.description,
                                if result.passed { "PASS" } else { "FAIL" }
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .unwrap_or_default(),
            RegexMode::Match => self
                .live
                .as_ref()
                .map(|live| {
                    live.matches
                        .iter()
                        .map(|row| {
                            format!("#{} @{}: {}", row.index, row.range.0, row.text)
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .unwrap_or_default(),
        }
    }
}

/// 字符偏移 → UTF-8 字节偏移（编辑器高亮按字节寻址）。
fn char_to_byte(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map_or(text.len(), |(byte, _)| byte)
}

/// 复制结果动作：26px 头部内的紧凑图标按钮（窄宽下不挤出模式页签）。
fn copy_action(lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let label = i18n::t(lang, "chrome.copy").to_string();
    let aria_label = label.clone();
    let tooltip_label = label;
    div()
        .id("regex-copy")
        .test_support()
        .role(gpui::Role::Button)
        .aria_label(aria_label)
        .flex()
        .size(px(24.))
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .text_color(theme.muted_foreground)
        .cursor_pointer()
        .hover(move |style| style.bg(theme.accent))
        .tooltip(move |window, cx| crate::ui::tooltip(tooltip_label.clone()).build(window, cx))
        .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
            let Some(view) = this.regex_mut() else {
                return;
            };
            let text = view.copy_text(cx);
            if !text.is_empty() {
                crate::ui::toast_bus::copy(text, cx);
            }
        }))
        .child(
            Icon::empty()
                .path(crate::ui::icon_path("copy"))
                .size(px(14.))
                .text_color(theme.muted_foreground),
        )
        .into_any_element()
}

/// 正则编译错误：顶部输入栏下方的内联告警条；带列号时显示 `@N`。
fn compile_error_bar(error: &str, column: Option<usize>, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let label = column.map_or_else(|| error.to_string(), |column| format!("{error} @{column}"));
    div()
        .id("regex-compile-error")
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(12.))
        .py(px(5.))
        .bg(theme.danger.opacity(0.12))
        .border_t_1()
        .border_color(theme.danger.opacity(0.35))
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(theme.danger)
        .cursor_pointer()
        .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
            if let Some(view) = this.regex_mut() {
                let handle = view.pattern.read(cx).focus_handle(cx);
                window.focus(&handle, cx);
                if let Some(column) = column {
                    view.pattern.update(cx, |state, cx| {
                        let text = state.value().to_string();
                        let offset = text
                            .char_indices()
                            .nth(column.saturating_sub(1))
                            .map_or(text.len(), |(index, _)| index);
                        let end = text[offset..]
                            .chars()
                            .next()
                            .map_or(offset, |ch| offset + ch.len_utf8());
                        state.set_selected_range(offset..end, cx);
                    });
                }
            }
        }))
        .child(
            Icon::empty()
                .path(crate::ui::icon_path("circle-alert"))
                .size(px(14.))
                .text_color(theme.danger),
        )
        .child(div().min_w_0().truncate().child(label))
        .into_any_element()
}

/// 单个标志位字符按钮，激活态为淡主色底。
fn flag_toggle(kind: FlagKind, lang: Lang, flags: FlagSet, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let active = kind.get(flags);
    div()
        .id(kind.element_id())
        .flex()
        .items_center()
        .justify_center()
        .w(px(24.))
        .h(px(24.))
        .rounded(px(6.))
        .cursor_pointer()
        .text_size(gpui::rems(12.0 / 15.0))
        .font_family(theme.mono_font_family.clone())
        .tooltip(move |window, cx| crate::ui::tooltip(i18n::t(lang, kind.label_key())).build(window, cx))
        .when(active, |this| {
            this.bg(theme.primary.opacity(0.15)).text_color(theme.primary)
        })
        .when(!active, |this| {
            this.text_color(theme.muted_foreground)
                .hover(move |style| style.bg(theme.accent).text_color(theme.foreground))
        })
        .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
            let Some(view) = this.regex_mut() else {
                return;
            };
            let next = !kind.get(view.flags);
            kind.set(&mut view.flags, next);
            view.run(lang, window, cx);
        }))
        .child(kind.flag_char())
        .into_any_element()
}

/// 单条匹配卡片：序号、高亮子串、区间与捕获组；悬停联动编辑器高亮。
fn render_match_row(
    index: usize,
    row: &regex_lab::RegexMatchInfo,
    lang: Lang,
    theme: &gpui::component::Theme,
    hovered: bool,
    cx: &Context<ToolView>,
) -> AnyElement {
    let match_text = if row.text.is_empty() {
        i18n::t(lang, "tools.regex_tester.zero_width").to_string()
    } else {
        row.text.clone()
    };
    let range = format!("{}–{}", row.range.0, row.range.1);

    let mut card = div()
        .id(("regex-match-row", index))
        .flex()
        .flex_col()
        .gap(px(4.))
        .p(px(8.))
        .rounded(px(6.))
        .border_1()
        .border_color(if hovered {
            theme.primary.opacity(0.6)
        } else {
            theme.border
        })
        .when(hovered, |this| this.bg(theme.primary.opacity(0.06)))
        .on_hover(cx.listener(
            move |this: &mut ToolView, hovered: &bool, _window, cx| {
                if let Some(view) = this.regex_mut() {
                    view.set_hover(hovered.then_some(index), cx);
                }
            },
        ))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_shrink_0()
                        .rounded(px(6.))
                        .bg(theme.primary.opacity(0.12))
                        .px(px(6.))
                        .py(px(1.))
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.primary)
                        .child(format!("#{}", row.index)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .rounded(px(6.))
                        .bg(theme.primary.opacity(0.16))
                        .px(px(4.))
                        .font_family(theme.mono_font_family.clone())
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.foreground)
                        .child(match_text),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .font_family(theme.mono_font_family.clone())
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(range),
                ),
        );

    if !row.groups.is_empty() {
        let group_empty = i18n::t(lang, "tools.regex_tester.group_empty");
        let badges: Vec<AnyElement> = row
            .groups
            .iter()
            .enumerate()
            .map(|(group_index, group)| {
                div()
                    .max_w(px(220.))
                    .truncate()
                    .rounded(px(6.))
                    .bg(theme.muted.opacity(0.5))
                    .px(px(4.))
                    .py(px(1.))
                    .font_family(theme.mono_font_family.clone())
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(format!(
                        "{} = {}",
                        group_index + 1,
                        group
                            .as_ref()
                            .map_or_else(|| group_empty.to_string(), |group| group.text.clone())
                    ))
                    .into_any_element()
            })
            .collect();

        card = card.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "tools.regex_tester.groups_label")),
                )
                .children(badges),
        );
    }

    if !row.named_groups.is_empty() {
        let named: Vec<AnyElement> = row
            .named_groups
            .iter()
            .enumerate()
            .map(|(slot, group)| {
                let span_title = i18n::t_with(
                    lang,
                    "tools.regex_tester.group_span_title",
                    &[
                        ("name", &group.name),
                        ("start", &group.start.to_string()),
                        ("end", &group.end.to_string()),
                    ],
                );
                div()
                    .id(gpui::SharedString::from(format!(
                        "regex-named-group-{index}-{slot}"
                    )))
                    .max_w(px(220.))
                    .truncate()
                    .rounded(px(6.))
                    .bg(theme.primary.opacity(0.12))
                    .px(px(4.))
                    .py(px(1.))
                    .font_family(theme.mono_font_family.clone())
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.primary)
                    .tooltip(move |window, cx| {
                        crate::ui::tooltip(span_title.clone()).build(window, cx)
                    })
                    .child(format!("{} = {}", group.name, group.text))
                    .into_any_element()
            })
            .collect();
        card = card.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "tools.regex_tester.named_groups_label")),
                )
                .children(named),
        );
    }

    card.into_any_element()
}

/// 解释树：逐 token 行 + 递归子节点（缩进 12px）。带子节点的行可折叠/展开。
fn render_explain_nodes(
    nodes: &[regex_lab::RegexExplainNode],
    depth: usize,
    parent_path: &str,
    collapsed: &HashSet<String>,
    lang: Lang,
    cx: &Context<ToolView>,
) -> Vec<AnyElement> {
    let theme = cx.theme();
    let mut out = Vec::new();
    let indent = f32::from(u16::try_from(depth).unwrap_or(0)).mul_add(12.0, 8.0);
    for (index, node) in nodes.iter().enumerate() {
        let path = format!("{parent_path}/{index}:{}", node.token);
        let has_children = !node.children.is_empty();
        let is_collapsed = has_children && collapsed.contains(&path);
        let mut header = div()
            .flex()
            .flex_wrap()
            .items_start()
            .w_full()
            .min_w_0()
            .gap(px(6.))
            .child(
                div()
                    .flex_shrink_0()
                    .font_family(theme.mono_font_family.clone())
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.foreground)
                    .child(node.token.clone()),
            )
            .child(
                div()
                    .min_w_0()
                    .whitespace_normal()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.primary)
                    .child(node.title.clone()),
            );
        let row_children = if has_children {
            let toggle_path = path.clone();
            let label = if is_collapsed {
                i18n::t(lang, "tools.regex_tester.expand")
            } else {
                i18n::t(lang, "tools.regex_tester.collapse")
            };
            header = header.child(div().flex_1());
            let toggle = div()
                .id(gpui::SharedString::from(format!(
                    "regex-explain-toggle-{path}"
                )))
                .role(gpui::Role::Button)
                .aria_label(label)
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .size(px(16.))
                .rounded(px(4.))
                .cursor_pointer()
                .hover(move |style| style.bg(theme.accent))
                .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(view) = this.regex_mut() {
                        if !view.collapsed_explain.remove(&toggle_path) {
                            view.collapsed_explain.insert(toggle_path.clone());
                        }
                        cx.notify();
                    }
                }))
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path(if is_collapsed {
                            "chevron-right"
                        } else {
                            "chevron-down"
                        }))
                        .size(px(11.))
                        .text_color(theme.muted_foreground),
                );
            vec![header.child(toggle).into_any_element()]
        } else {
            vec![header.into_any_element()]
        };
        out.push(
            div()
                .flex()
                .flex_col()
                .w_full()
                .min_w_0()
                .gap(px(1.))
                .pl(px(indent))
                .py(px(2.))
                .children(row_children)
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .whitespace_normal()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(node.description.clone()),
                )
                .into_any_element(),
        );
        if has_children && !is_collapsed {
            out.extend(render_explain_nodes(
                &node.children,
                depth + 1,
                &path,
                collapsed,
                lang,
                cx,
            ));
        }
    }
    out
}

/// 模式页签：26px 头部内的文字页签。
fn mode_tab(mode: RegexMode, lang: Lang, active: RegexMode, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let selected = mode == active;
    div()
        .id(mode.element_id())
        .flex()
        .items_center()
        .justify_center()
        .h(px(24.))
        .px(px(6.))
        .rounded(px(6.))
        .cursor_pointer()
        .text_size(gpui::rems(12.0 / 15.0))
        .when(selected, |this| {
            this.bg(theme.background)
                .text_color(theme.foreground)
                .border_1()
                .border_color(theme.input)
        })
        .when(!selected, |this| {
            this.text_color(theme.muted_foreground)
                .hover(move |style| style.bg(theme.accent).text_color(theme.foreground))
        })
        .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
            if let Some(view) = this.regex_mut() {
                view.set_mode(mode, lang, window, cx);
            }
        }))
        .child(i18n::t(lang, mode.tab_key()))
        .into_any_element()
}

/// 工具页子页签。
fn tool_tab(
    tab: ToolTab,
    label: &'static str,
    active: ToolTab,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let selected = tab == active;
    div()
        .id(match tab {
            ToolTab::Debugger => "regex-subtool-debugger",
            ToolTab::Codegen => "regex-subtool-codegen",
        })
        .flex()
        .items_center()
        .justify_center()
        .h(px(24.))
        .px(px(10.))
        .rounded(px(6.))
        .cursor_pointer()
        .text_size(gpui::rems(12.0 / 15.0))
        .when(selected, |this| {
            this.bg(theme.background)
                .text_color(theme.foreground)
                .border_1()
                .border_color(theme.input)
        })
        .when(!selected, |this| {
            this.text_color(theme.muted_foreground)
                .hover(move |style| style.bg(theme.accent).text_color(theme.foreground))
        })
        .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
            if let Some(view) = this.regex_mut() {
                view.tool_tab = tab;
            }
            cx.notify();
        }))
        .child(label)
        .into_any_element()
}

/// 小号文字按钮（工具栏用）。
fn text_button(
    id: &'static str,
    label: String,
    cx: &Context<ToolView>,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let theme = cx.theme();
    div()
        .id(id)
        .flex()
        .items_center()
        .h(px(22.))
        .px(px(8.))
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(theme.foreground)
        .cursor_pointer()
        .hover(move |style| style.bg(theme.accent))
        .child(label)
        .on_click(on_click)
        .into_any_element()
}

/// 禁用态小按钮。
fn button_disabled(
    id: &'static str,
    label: String,
    disabled: bool,
    cx: &Context<ToolView>,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let theme = cx.theme();
    div()
        .id(id)
        .flex()
        .items_center()
        .h(px(22.))
        .px(px(8.))
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .text_size(gpui::rems(12.0 / 15.0))
        .when(disabled, |this| this.text_color(theme.muted_foreground))
        .when(!disabled, |this| {
            this.text_color(theme.foreground)
                .cursor_pointer()
                .hover(move |style| style.bg(theme.accent))
        })
        .child(label)
        .when(!disabled, |this| this.on_click(on_click))
        .into_any_element()
}

fn menu_icon(name: &'static str, color: gpui::Hsla) -> Icon {
    Icon::empty()
        .path(crate::ui::icon_path(name))
        .size(px(14.))
        .text_color(color)
}

/// 匹配高亮器：把匹配区间画成编辑器背景色块，悬停区间加深。
#[derive(Clone)]
struct MatchHighlighter {
    spans: Vec<(usize, usize)>,
    active: Option<(usize, usize)>,
    color: gpui::Hsla,
    active_color: gpui::Hsla,
}

impl MatchHighlighter {
    /// 生成覆盖 `range` 全程、互不重叠的样式段。
    fn ranges(&self, range: &Range<usize>) -> Vec<(Range<usize>, HighlightStyle)> {
        let mut hits: Vec<(usize, usize, gpui::Hsla)> = self
            .spans
            .iter()
            .map(|(start, end)| (*start, *end, self.color))
            .collect();
        if let Some((start, end)) = self.active {
            hits.push((start, end, self.active_color));
        }
        hits.sort_by_key(|(start, _, _)| *start);

        let mut out = Vec::new();
        let mut cursor = range.start;
        for (start, end, color) in hits {
            if end <= range.start || start >= range.end {
                continue;
            }
            let clipped_start = start.max(cursor);
            if clipped_start >= end {
                continue;
            }
            if clipped_start > cursor {
                out.push((cursor..clipped_start, HighlightStyle::default()));
            }
            let clipped_end = end.min(range.end);
            if clipped_end > clipped_start {
                let style = HighlightStyle {
                    background_color: Some(color),
                    ..HighlightStyle::default()
                };
                out.push((clipped_start..clipped_end, style));
                cursor = clipped_end;
            }
        }
        if cursor < range.end {
            out.push((cursor..range.end, HighlightStyle::default()));
        }
        out
    }
}

impl InputHighlighter for MatchHighlighter {
    fn language(&self) -> gpui::SharedString {
        "text".into()
    }

    fn update(
        &mut self,
        _edit: Option<InputEdit>,
        _text: &Rope,
        _folding: bool,
        _window: &mut Window,
        _cx: &mut Context<EditorState>,
    ) {
    }

    fn styles(
        &self,
        range: &Range<usize>,
        _resolver: &dyn HighlightStyleResolver,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        self.ranges(range)
    }

    fn fold_ranges(&self, _text: &Rope) -> Vec<FoldRange> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_string_follows_selected_switches() {
        let mut flags = FlagSet::default();
        assert_eq!(flags.as_string(), "");

        flags = FlagSet::with_defaults();
        assert_eq!(flags.as_string(), "g");

        flags.ignore_case = true;
        flags.multi_line = true;
        flags.dot_matches_new_line = true;
        flags.ignore_whitespace = true;
        flags.swap_greed = true;
        flags.unicode = true;
        flags.sticky = true;
        flags.crlf = true;
        assert_eq!(flags.as_string(), "gimsxUuyR");
    }

    #[test]
    fn flag_kind_reads_and_writes_the_matching_field() {
        let mut flags = FlagSet::default();
        for kind in FlagKind::ALL {
            kind.set(&mut flags, true);
            assert!(kind.get(flags));
        }
        assert_eq!(flags.as_string(), "gimsxUuyR");

        FlagKind::DotAll.set(&mut flags, false);
        assert!(!FlagKind::DotAll.get(flags));
        assert_eq!(flags.as_string(), "gimxUuyR");
    }

    #[test]
    fn char_to_byte_handles_multibyte_text() {
        let text = "a中b";
        assert_eq!(char_to_byte(text, 0), 0);
        assert_eq!(char_to_byte(text, 1), 1);
        assert_eq!(char_to_byte(text, 2), 4);
        assert_eq!(char_to_byte(text, 3), 5);
        assert_eq!(char_to_byte(text, 9), text.len());
    }

    #[test]
    fn highlighter_covers_the_whole_range_without_overlaps() {
        let highlighter = MatchHighlighter {
            spans: vec![(2, 4), (8, 10)],
            active: Some((8, 10)),
            color: gpui::Hsla::default(),
            active_color: gpui::Hsla::default(),
        };

        let ranges = highlighter.ranges(&(0..12));

        assert_eq!(ranges.len(), 5);
        assert_eq!(ranges[0].0, 0..2);
        assert_eq!(ranges[1].0, 2..4);
        assert_eq!(ranges[2].0, 4..8);
        assert_eq!(ranges[3].0, 8..10);
        assert_eq!(ranges[4].0, 10..12);
        assert!(ranges[1].1.background_color.is_some());
        assert!(ranges[3].1.background_color.is_some());
        assert!(ranges[0].1.background_color.is_none());
    }
}
