//! JSON 格式化器（GPUI 视图）：调用 `qraft-core` 的 `json_formatter`。
//!
//! 左右分栏：左输入、右只读输出；缩进在顶部配置栏，输出面板标题栏承载
//! 「格式化」「复制」等动作，输出底部 26px 状态行展示结构统计与字节 / 耗时。
//! 后端 `serde_json` 错误消息自带行 / 列位置，原样写入输出框（与 Tauri 一致），
//! 并在输出底部补充紧凑的 `L{line}:C{col}` 诊断。
//!
//! 除基础格式化外，本视图还承载 Tauri 版的以下行为：
//! - 工具本地文档历史（`tool_prefs.json_formatter_history_v1`，最多 50 条）；
//! - 空文档时的剪贴板填充提示（会话级黑名单，不轮询）；
//! - 大数字精度警示（`json-precision.ts` 的字符串扫描移植）；
//! - `JSONPath` / `JMESPath` 引擎切换（查询左侧输入文档）；
//! - 输出区「发送到…」与跨工具 handoff 接收。

// 视图分支用 `if let/else` 表达「错误 → 正常」两态更直观，
// `map_or_else` 会把两侧都强制闭包化。
#![allow(
    clippy::option_if_let_else,
    clippy::needless_pass_by_value, // GPUI 事件处理器按值接收路径 / 字符串参数
    clippy::used_underscore_binding, // `_subs` 等字段在重建时清空以释放订阅
    clippy::too_many_lines
)]

use std::collections::HashSet;
use std::time::Duration;

use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::input::{Editor, EditorState, Input, InputEvent, InputState};
use gpui::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::tab::{Tab, TabBar};
use gpui::component::{ActiveTheme, Disableable, Icon, IndexPath, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Context, InteractiveElement, IntoElement,
    MouseButton, ParentElement, StatefulInteractiveElement, Styled, Subscription, Task, Window,
    div, px,
};
use jsonpath_rust::JsonPath as _;
use qraft_core::OutputMeta;
use serde_json::json;

use crate::i18n::{self, Lang};
use crate::logic::json_entity::{self, EntityLanguage};
use crate::logic::json_formats::{self, DataFormat};
use crate::service::tools::{ToolService, input_text};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;
use crate::ui::tools::json_ops;
use crate::ui::tools::json_repair;

/// 历史持久化槽位（与 Tauri `HISTORY_CONFIG_KEY` 同槽，双壳共享）。
const HISTORY_CONFIG_KEY: &str = "tool_prefs.json_formatter_history_v1";

/// 输入 / 缩进变化后的自动格式化延迟（Tauri 为 400ms）。
const AUTO_FORMAT_DELAY_MS: u64 = 350;

/// 历史写盘防抖（单条上限 256K × 50 条，合并连续操作）。
const HISTORY_PERSIST_DELAY_MS: u64 = 500;

/// `JSONPath` 表达式占位（Tauri 查询视图默认展示的根路径）。
const QUERY_PLACEHOLDER: &str = "$.";

/// 排序菜单分组：与 Tauri `SORT_MENU_GROUPS` 同构（组名 + 组内条目）。
/// 一组排序菜单：组标题键 + 组内条目（标签键、模式、是否降序）。
type SortGroup = (
    &'static str,
    &'static [(&'static str, json_ops::SortMode, bool)],
);

/// 「转换为」数据格式条目：i18n 键（文字面量可直接展示）、字面量、目标格式。
type FormatEntry = (Option<&'static str>, &'static str, DataFormat);

const DATA_FORMATS: [FormatEntry; 7] = [
    (None, "XML", DataFormat::Xml),
    (None, "YAML", DataFormat::Yaml),
    (None, "TOML", DataFormat::Toml),
    (None, "JSON5", DataFormat::Json5),
    (None, "Properties", DataFormat::Properties),
    (
        Some("tools.json_formatter.format_urlparams"),
        "URL 参数",
        DataFormat::UrlParams,
    ),
    (None, "CSV", DataFormat::Csv),
];

/// 「转换为」实体类条目：与 Tauri `ENTITY_LANGUAGE_ITEMS` 同序。
const ENTITY_LANGUAGES: [EntityLanguage; 6] = [
    EntityLanguage::TypeScript,
    EntityLanguage::Java,
    EntityLanguage::Go,
    EntityLanguage::Rust,
    EntityLanguage::Python,
    EntityLanguage::CSharp,
];

const SORT_GROUPS: [SortGroup; 3] = [
    (
        "tools.json_formatter.sort_group_basic",
        &[
            (
                "tools.json_formatter.sort_alpha_asc",
                json_ops::SortMode::Alpha,
                false,
            ),
            (
                "tools.json_formatter.sort_alpha_desc",
                json_ops::SortMode::Alpha,
                true,
            ),
            (
                "tools.json_formatter.sort_alpha_insensitive_asc",
                json_ops::SortMode::AlphaInsensitive,
                false,
            ),
            (
                "tools.json_formatter.sort_alpha_insensitive_desc",
                json_ops::SortMode::AlphaInsensitive,
                true,
            ),
        ],
    ),
    (
        "tools.json_formatter.sort_group_natural",
        &[
            (
                "tools.json_formatter.sort_natural_asc",
                json_ops::SortMode::Natural,
                false,
            ),
            (
                "tools.json_formatter.sort_natural_desc",
                json_ops::SortMode::Natural,
                true,
            ),
        ],
    ),
    (
        "tools.json_formatter.sort_group_special",
        &[
            (
                "tools.json_formatter.sort_length_asc",
                json_ops::SortMode::Length,
                false,
            ),
            (
                "tools.json_formatter.sort_length_desc",
                json_ops::SortMode::Length,
                true,
            ),
            (
                "tools.json_formatter.sort_hex_asc",
                json_ops::SortMode::Hex,
                false,
            ),
            (
                "tools.json_formatter.sort_hex_desc",
                json_ops::SortMode::Hex,
                true,
            ),
            (
                "tools.json_formatter.sort_reverse",
                json_ops::SortMode::Reverse,
                false,
            ),
            (
                "tools.json_formatter.sort_random",
                json_ops::SortMode::Random,
                false,
            ),
        ],
    ),
];

/// 缩进选项；`Tab` 走后端 `use_tabs`，其余为空格数。
const INDENT_OPTIONS: [&str; 4] = ["2", "4", "8", "Tab"];

/// 输出编辑器的高亮语言（跟随结果类型，JSON 为默认）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutputKind {
    Json,
    TypeScript,
    Java,
    Go,
    Rust,
    Python,
    CSharp,
    Xml,
    Yaml,
    Toml,
    Ini,
    Plain,
}

impl OutputKind {
    /// syntect / gpui-component 的高亮语言名。
    const fn highlighter(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::TypeScript => "ts",
            Self::Java => "java",
            Self::Go => "go",
            Self::Rust => "rust",
            Self::Python => "py",
            Self::CSharp => "csharp",
            Self::Xml => "xml",
            Self::Yaml => "yaml",
            Self::Toml => "toml",
            Self::Ini => "ini",
            Self::Plain => "text",
        }
    }
}

/// 查询引擎：`JSONPath` / `JMESPath`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum QueryEngine {
    JsonPath,
    JmesPath,
}

/// JSON 结构统计。
///
/// 主路径只消费后端 `extra.stats` 的容器 / 键 / 深度字段；叶子类型细分
/// （string / number / bool / null）由本地 `collect_stats` 采集，面板不单独
/// 展示（i18n 无对应文案），仅供统计用例校验。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[allow(dead_code, reason = "叶子类型细分仅由 collect_stats 与统计用例消费")]
struct Stats {
    nodes: usize,
    objects: usize,
    arrays: usize,
    keys: usize,
    strings: usize,
    numbers: usize,
    booleans: usize,
    nulls: usize,
    max_depth: usize,
}

impl Stats {
    /// 解析后端 `extra.stats`。必需字段缺失或类型不符时返回 `None`，
    /// 面板退化为只显示字节 / 耗时。
    fn from_extra(extra: &serde_json::Value) -> Option<Self> {
        let stats = extra.get("stats")?;
        let count = |key: &str| {
            stats
                .get(key)?
                .as_u64()
                .and_then(|value| usize::try_from(value).ok())
        };
        let objects = count("objects")?;
        let arrays = count("arrays")?;
        let keys = count("keys")?;
        let leaves = count("leaves")?;
        let max_depth = count("maxDepth")?;
        Some(Self {
            nodes: objects + arrays + leaves,
            objects,
            arrays,
            keys,
            max_depth,
            ..Self::default()
        })
    }
}

/// 一个 JSON 文档标签页：独立的输入/输出编辑器。
struct JsonTab {
    title: String,
    input: gpui::Entity<EditorState>,
    output: gpui::Entity<EditorState>,
}

#[allow(clippy::struct_excessive_bools)]
pub struct JsonFormatterView {
    indent: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    tabs: Vec<JsonTab>,
    active: usize,
    next_tab_id: usize,
    tree_mode: bool,
    collapsed: HashSet<String>,
    show_jsonpath: bool,
    query_engine: QueryEngine,
    jsonpath_input: gpui::Entity<InputState>,
    query_result: gpui::Entity<EditorState>,
    query_result_text: String,
    query_error: Option<String>,
    query_ran: bool,
    query_count: usize,
    loading: bool,
    error: Option<String>,
    error_location: Option<(usize, usize)>,
    stats: Option<Stats>,
    meta: Option<OutputMeta>,
    notice: Option<String>,
    repair_report: Option<String>,
    precision_issues: Option<Vec<json_ops::PrecisionIssue>>,
    history: Vec<json_ops::JsonHistoryEntry>,
    history_ready: bool,
    history_touched: bool,
    history_open: bool,
    history_clear_confirm: bool,
    history_remove_confirm: Option<String>,
    next_history_id: u64,
    clipboard_candidate: Option<String>,
    clipboard_dismissed: HashSet<String>,
    auto_format_task: Option<Task<()>>,
    history_task: Option<Task<()>>,
    hydrate_task: Option<Task<()>>,
    task: Option<Task<()>>,
    window_handle: AnyWindowHandle,
    _subs: Vec<Subscription>,
}

impl JsonFormatterView {
    #[allow(clippy::too_many_lines)] // 构造 + 三路订阅 + 首轮探测
    pub fn new(_lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        // 构造期同步读取设置页写入的缩进（`tool_prefs.json_formatter` 整槽）；
        // 读失败按 2 空格兜底，不阻塞工具打开。
        let indent_choice = load_indent_choice();
        let indent = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(INDENT_OPTIONS.to_vec()),
                Some(IndexPath::default().row(json_ops::indent_option_index(indent_choice))),
                window,
                cx,
            )
        });
        let (input, output) = Self::create_doc_editors(window, cx);
        let jsonpath_input = cx.new(|cx| {
            let state = InputState::new(window, cx).placeholder(QUERY_PLACEHOLDER);
            match std::env::var("QRAFT_GPUI_JSON_PATH_QUERY") {
                Ok(query) => {
                    let mut state = state;
                    state.set_value(query, window, cx);
                    state
                }
                Err(_) => state,
            }
        });
        let query_result = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("json")
                .line_number(true)
        });
        let mut view = Self {
            indent,
            tabs: vec![JsonTab {
                title: "json-1".to_string(),
                input,
                output,
            }],
            active: 0,
            next_tab_id: 2,
            tree_mode: std::env::var("QRAFT_GPUI_JSON_TREE").is_ok(),
            collapsed: HashSet::new(),
            show_jsonpath: std::env::var("QRAFT_GPUI_JSON_PATH").is_ok(),
            query_engine: QueryEngine::JsonPath,
            jsonpath_input,
            query_result,
            query_result_text: String::new(),
            query_error: None,
            query_ran: false,
            query_count: 0,
            loading: false,
            error: None,
            error_location: None,
            stats: None,
            meta: None,
            notice: None,
            repair_report: None,
            precision_issues: None,
            history: Vec::new(),
            history_ready: false,
            history_touched: false,
            history_open: false,
            history_clear_confirm: false,
            history_remove_confirm: None,
            next_history_id: 0,
            clipboard_candidate: None,
            clipboard_dismissed: HashSet::new(),
            auto_format_task: None,
            history_task: None,
            hydrate_task: None,
            task: None,
            window_handle: window.window_handle(),
            _subs: Vec::new(),
        };

        let input_sub = Self::subscribe_input(cx, &view.tabs[0].input);
        view._subs.push(input_sub);
        let indent_sub = cx.subscribe(
            &view.indent,
            |this: &mut ToolView, _, _: &SelectEvent<SearchableVec<&'static str>>, cx| {
                if let Some(view) = this.json_formatter_mut() {
                    view.schedule_auto_format(cx);
                }
                cx.notify();
            },
        );
        view._subs.push(indent_sub);
        let query_handle = view.window_handle;
        let query_sub = cx.subscribe(
            &view.jsonpath_input,
            move |_this: &mut ToolView, _, event: &InputEvent, cx| {
                // `secondary` 即 Ctrl+Enter（gpui Input 的提交手势）。
                if !matches!(
                    event,
                    InputEvent::PressEnter {
                        secondary: true,
                        ..
                    }
                ) {
                    return;
                }
                // `subscribe` 回调不提供 Window，且当前仍在输入事件派发中；
                // 用窗口句柄异步补一次查询，避免重入窗口更新。
                cx.spawn(async move |this, cx| {
                    let _ = query_handle.update(cx, |_, window, cx| {
                        let _ = this.update(cx, |this: &mut ToolView, cx| {
                            if let Some(view) = this.json_formatter_mut() {
                                view.run_jsonpath(window, cx);
                            }
                        });
                    });
                })
                .detach();
            },
        );
        view._subs.push(query_sub);

        view.refresh_clipboard_candidate(cx);
        view.start_history_hydrate(window, cx);
        if std::env::var("QRAFT_GPUI_JSON_PATH_RUN").is_ok() {
            view.run_jsonpath(window, cx);
        }
        view
    }

    fn create_doc_editors(
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) -> (gpui::Entity<EditorState>, gpui::Entity<EditorState>) {
        let input = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("json")
                .line_number(true)
        });
        let output = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("json")
                .line_number(true)
        });
        (input, output)
    }

    fn subscribe_input(
        cx: &mut Context<ToolView>,
        input: &gpui::Entity<EditorState>,
    ) -> Subscription {
        cx.subscribe(input, |this: &mut ToolView, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(view) = this.json_formatter_mut()
            {
                view.note_input_change(cx);
            }
        })
    }

    fn active_tab(&self) -> &JsonTab {
        &self.tabs[self.active.min(self.tabs.len().saturating_sub(1))]
    }

    fn active_tab_mut(&mut self) -> Option<&mut JsonTab> {
        let index = self.active.min(self.tabs.len().saturating_sub(1));
        self.tabs.get_mut(index)
    }

    fn input(&self) -> &gpui::Entity<EditorState> {
        &self.active_tab().input
    }

    fn output(&self) -> &gpui::Entity<EditorState> {
        &self.active_tab().output
    }

    /// 新建标签页（空文档，标题按创建序号递增）。
    pub fn add_tab(&mut self, _lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        self.add_tab_inner(window, cx);
    }

    fn add_tab_inner(&mut self, window: &mut Window, cx: &mut Context<ToolView>) -> usize {
        let (input, output) = Self::create_doc_editors(window, cx);
        let sub = Self::subscribe_input(cx, &input);
        let title = format!("json-{}", self.next_tab_id);
        self.next_tab_id += 1;
        self.tabs.push(JsonTab {
            title,
            input,
            output,
        });
        self.active = self.tabs.len() - 1;
        self._subs.push(sub);
        self.reset_output_state(window, cx);
        self.refresh_clipboard_candidate(cx);
        cx.notify();
        self.active
    }

    /// 关闭标签页；非空内容先快照进历史，至少保留一个空标签。
    pub fn close_tab(
        &mut self,
        index: usize,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if index >= self.tabs.len() {
            return;
        }
        let content = self.tabs[index].input.read(cx).value().to_string();
        if !content.trim().is_empty() {
            self.record_history(&content, cx);
        }
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.add_tab(lang, window, cx);
            return;
        }
        self.active = self.active.min(self.tabs.len() - 1);
        self.reset_output_state(window, cx);
        self.refresh_clipboard_candidate(cx);
        self.schedule_auto_format(cx);
        cx.notify();
    }

    pub fn select_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<ToolView>) {
        if index < self.tabs.len() && index != self.active {
            self.active = index;
            // 与 Tauri 一致：切 Tab 先清空上一文档的输出，防抖后为新文档重算。
            self.reset_output_state(window, cx);
            self.refresh_clipboard_candidate(cx);
            self.schedule_auto_format(cx);
            cx.notify();
        }
    }

    /// 清空输出编辑器与上一轮结果状态（切 Tab / 新建 / 关闭时使用）。
    fn reset_output_state(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let output = self.output().clone();
        output.update(cx, |state, cx| {
            state.set_value("", window, cx);
            state.set_highlighter(OutputKind::Json.highlighter(), cx);
        });
        self.error = None;
        self.error_location = None;
        self.stats = None;
        self.meta = None;
        self.precision_issues = None;
    }

    /// 输入变化：空文档时按需探测剪贴板，并安排 350ms 防抖自动格式化。
    fn note_input_change(&mut self, cx: &mut Context<ToolView>) {
        if self.input().read(cx).value().trim().is_empty() {
            self.refresh_clipboard_candidate(cx);
        } else {
            self.clipboard_candidate = None;
        }
        self.schedule_auto_format(cx);
        cx.notify();
    }

    /// 输入 / 缩进变化后 350ms 自动格式化一次；新事件替换旧任务。
    fn schedule_auto_format(&mut self, cx: &Context<ToolView>) {
        self.auto_format_task.take();
        let handle = self.window_handle;
        self.auto_format_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(AUTO_FORMAT_DELAY_MS))
                .await;
            let _ = handle.update(cx, |_, window, cx| {
                let _ = this.update(cx, |this: &mut ToolView, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.format_auto(window, cx);
                    }
                });
            });
        }));
    }

    fn cancel_auto_format(&mut self) {
        self.auto_format_task.take();
    }

    /// 运行一次格式化，可临时覆盖压缩/排序开关（工具栏动作，一次性，不粘滞）。
    pub fn format_with(
        &mut self,
        minify: bool,
        sort_keys: bool,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.cancel_auto_format();
        self.format_inner(minify, sort_keys, window, cx);
    }

    fn toggle_tree(&mut self, cx: &mut Context<ToolView>) {
        self.tree_mode = !self.tree_mode;
        cx.notify();
    }

    fn toggle_jsonpath(&mut self, cx: &mut Context<ToolView>) {
        self.show_jsonpath = !self.show_jsonpath;
        cx.notify();
    }

    /// 用当前引擎在左侧输入文档上执行查询（结果写入只读查询编辑器）。
    pub fn run_jsonpath(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.compute_query(cx);
        let text = self.query_result_text.clone();
        let result = self.query_result.clone();
        result.update(cx, |state, cx| {
            state.set_value(&text, window, cx);
            state.set_highlighter("json", cx);
        });
        cx.notify();
    }

    /// 查询作用域是输入原文（不是格式化输出），输入改完即可查询。
    fn compute_query(&mut self, cx: &App) {
        let expression = self.jsonpath_input.read(cx).value().to_string();
        let source = self.input().read(cx).value().to_string();
        self.query_ran = true;
        self.query_error = None;
        self.query_result_text.clear();
        self.query_count = 0;

        if source.trim().is_empty() || expression.trim().is_empty() {
            return;
        }
        let value = match serde_json::from_str::<serde_json::Value>(&source) {
            Ok(value) => value,
            Err(error) => {
                self.query_error = Some(i18n::t_with(
                    i18n::current(),
                    "tools.json_formatter.jsonpath_parse_failed",
                    &[("message", &error.to_string())],
                ));
                return;
            }
        };
        if self.query_engine == QueryEngine::JmesPath {
            let compiled = match jmespath::compile(&expression) {
                Ok(expression) => expression,
                Err(error) => {
                    self.query_error = Some(i18n::t_with(
                        i18n::current(),
                        "tools.json_formatter.jmespath_expression_error",
                        &[("message", &error.to_string())],
                    ));
                    return;
                }
            };
            match compiled.search(&value) {
                Ok(found) => {
                    let variable: &jmespath::Variable = &found;
                    let result = serde_json::to_value(variable).unwrap_or(serde_json::Value::Null);
                    self.query_count = result.as_array().map_or(1, Vec::len);
                    self.query_result_text = serde_json::to_string_pretty(&result)
                        .unwrap_or_else(|_| result.to_string());
                }
                Err(error) => {
                    self.query_error = Some(i18n::t_with(
                        i18n::current(),
                        "tools.json_formatter.jmespath_expression_error",
                        &[("message", &error.to_string())],
                    ));
                }
            }
            return;
        }
        match value.query(&expression) {
            Ok(found) => {
                self.query_count = found.len();
                // Tauri `JSONPath({ wrap: true })` 返回数组；查询视图展示单个
                // pretty-printed JSON 文档，而不是逐条卡片。jsonpath-rust 返回
                // `Vec<&Value>`，这里克隆成自持有的数组。
                let result = serde_json::Value::Array(found.into_iter().cloned().collect());
                self.query_result_text =
                    serde_json::to_string_pretty(&result).unwrap_or_else(|_| result.to_string());
            }
            Err(error) => {
                self.query_error = Some(i18n::t_with(
                    i18n::current(),
                    "tools.json_formatter.jsonpath_expression_error",
                    &[("message", &error.to_string())],
                ));
            }
        }
    }

    /// 输入清空。
    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.cancel_auto_format();
        self.input()
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.reset_output_state(window, cx);
        self.query_result_text.clear();
        self.query_error = None;
        self.query_ran = false;
        self.query_count = 0;
        let query = self.query_result.clone();
        query.update(cx, |state, cx| state.set_value("", window, cx));
        self.notice = None;
        self.refresh_clipboard_candidate(cx);
        cx.notify();
    }

    /// 当前缩进参数（空格数 + 是否使用 Tab）。
    fn indent_choice(&self, cx: &App) -> json_ops::IndentChoice {
        json_ops::parse_indent_option(self.indent.read(cx).selected_value().copied())
    }

    /// 主按钮格式化：先取消尚未触发的防抖任务，避免随后覆盖本次结果。
    pub fn format(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.cancel_auto_format();
        self.format_inner(false, false, window, cx);
    }

    fn format_auto(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.format_inner(false, false, window, cx);
    }

    /// 执行格式化；空输入清空输出，后端错误写入输出框（与 Tauri 一致）。
    fn format_inner(
        &mut self,
        minify: bool,
        sort_keys: bool,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if self.loading {
            return;
        }
        let text = self.input().read(cx).value().to_string();
        self.error = None;
        self.error_location = None;
        self.stats = None;
        self.meta = None;
        self.notice = None;
        self.precision_issues = None;

        if text.trim().is_empty() {
            self.output()
                .update(cx, |state, cx| state.set_value("", window, cx));
            cx.notify();
            return;
        }

        let Some(service) = ToolService::global() else {
            let prefix = i18n::t(i18n::current(), "tools.json_formatter.format_failed");
            let message = format!("{prefix}工具执行服务初始化失败");
            self.write_output(&message, OutputKind::Plain, window, cx);
            self.error = Some(String::from("tool service unavailable"));
            return;
        };

        let choice = self.indent_choice(cx);
        let params = [
            ("indent".to_string(), json!(choice.size)),
            ("use_tabs".to_string(), json!(choice.use_tabs)),
            ("sort_keys".to_string(), json!(sort_keys)),
            ("minify".to_string(), json!(minify)),
        ]
        .into_iter()
        .collect();
        let history_text = text.clone();
        let input = input_text(text, params);

        self.loading = true;
        cx.notify();

        let output = self.output().clone();
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = service.execute("json_formatter", input).await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.json_formatter_mut() else {
                    return;
                };
                view.task = None;
                view.loading = false;
                match result {
                    Ok(result) => {
                        let qraft_core::ToolOutput {
                            text, extra, meta, ..
                        } = result;
                        output.update(cx, |state, cx| {
                            state.set_value(&text, window, cx);
                            state.set_highlighter(OutputKind::Json.highlighter(), cx);
                        });
                        view.meta = meta;
                        view.stats = extra.as_ref().and_then(Stats::from_extra);
                        view.error = None;
                        view.error_location = None;
                        view.precision_issues =
                            Some(json_ops::find_json_precision_issues(&history_text));
                        view.record_history(&history_text, cx);
                    }
                    Err(error) => {
                        let message = error.to_string();
                        let prefix = i18n::t(i18n::current(), "tools.json_formatter.format_failed");
                        let text = format!("{prefix}{message}");
                        output.update(cx, |state, cx| {
                            state.set_value(&text, window, cx);
                            state.set_highlighter(OutputKind::Plain.highlighter(), cx);
                        });
                        view.stats = None;
                        view.meta = None;
                        view.precision_issues = None;
                        view.error_location = format_error_location(&message);
                        view.error = Some(message);
                    }
                }
                cx.notify();
            });
        }));
    }

    /// 显式「修复 JSON」：只做语法确定的变换，修不动时如实报告。
    fn repair(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input().read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        self.cancel_auto_format();
        let result = json_repair::repair_json(&text);
        if result.fixed {
            if result.text != text {
                let input = self.input().clone();
                input.update(cx, |state, cx| state.set_value(&result.text, window, cx));
            }
            let count: usize = result.actions.iter().map(|action| action.count).sum();
            self.repair_report = if count == 0 {
                None
            } else {
                Some(i18n::t_with(
                    lang,
                    "tools.json_formatter.repair_applied",
                    &[("count", &count.to_string())],
                ))
            };
            self.format(window, cx);
        } else {
            self.repair_report =
                Some(i18n::t(lang, "tools.json_formatter.repair_failed").to_string());
        }
    }

    /// 把结果写入输出框并同步高亮语言；统一清理上一轮错误 / 统计。
    fn write_output(
        &mut self,
        text: &str,
        kind: OutputKind,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let output = self.output().clone();
        output.update(cx, |state, cx| {
            state.set_value(text, window, cx);
            state.set_highlighter(kind.highlighter(), cx);
        });
        self.error = None;
        self.error_location = None;
        self.stats = None;
        self.meta = None;
        self.precision_issues = None;
        self.notice = None;
        cx.notify();
    }

    /// 转义：输入原样保留，`JSON.stringify` 结果写入输出框。
    fn escape(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input().read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        self.cancel_auto_format();
        let escaped = json_ops::escape_json_string(&text);
        self.write_output(&escaped, OutputKind::Json, window, cx);
    }

    /// 去除转义：解析失败时把错误文本写入输出框（与 Tauri 一致，不打断输入）。
    fn unescape(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input().read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        self.cancel_auto_format();
        match json_ops::unescape_json_string(&text) {
            Ok(raw) => self.write_output(&raw, OutputKind::Json, window, cx),
            Err(error) => {
                let prefix = i18n::t(lang, "tools.json_formatter.unescape_failed");
                self.write_output(&format!("{prefix}{error}"), OutputKind::Plain, window, cx);
            }
        }
    }

    /// 展开嵌套：字符串叶子里的 JSON 文本展开后写回输入，再触发一次格式化。
    fn expand_nested(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input().read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        self.cancel_auto_format();
        let parsed = match json_ops::parse_smart(&text) {
            Ok(value) => value,
            Err(error) => {
                let prefix = i18n::t(lang, "tools.json_formatter.parse_failed");
                self.notice = Some(format!("{prefix}{error}"));
                cx.notify();
                return;
            }
        };
        let (expanded, count) = json_ops::expand_nested_json(&parsed);
        if count == 0 {
            self.notice = Some(i18n::t(lang, "tools.json_formatter.expand_none").to_string());
            cx.notify();
            return;
        }
        let choice = self.indent_choice(cx);
        let pretty = match &expanded {
            serde_json::Value::Object(_) | serde_json::Value::Array(_) => {
                let pad = " ".repeat(usize::try_from(choice.size).unwrap_or(2));
                match serde_json::to_string_pretty(&expanded) {
                    Ok(pretty) => pad_json(&pretty, &pad),
                    Err(_) => text,
                }
            }
            _ => text,
        };
        let input = self.input().clone();
        input.update(cx, |state, cx| state.set_value(&pretty, window, cx));
        self.format(window, cx);
        self.notice = Some(i18n::t_with(
            lang,
            "tools.json_formatter.expand_applied",
            &[("count", &count.to_string())],
        ));
        cx.notify();
    }

    /// 按指定模式排序键；结果写入输出框（与 Tauri 前端排序分支一致）。
    fn sort_by_mode(
        &mut self,
        mode: json_ops::SortMode,
        descending: bool,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let text = self.input().read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        self.cancel_auto_format();
        let value = match json_ops::parse_smart(&text) {
            Ok(value) => value,
            Err(error) => {
                let prefix = i18n::t(lang, "tools.json_formatter.sort_failed");
                self.write_output(&format!("{prefix}{error}"), OutputKind::Plain, window, cx);
                return;
            }
        };
        let sorted = json_ops::sort_json_keys_by(&value, mode, descending);
        let choice = self.indent_choice(cx);
        let pad = if choice.use_tabs {
            String::from("\t")
        } else {
            " ".repeat(usize::try_from(choice.size).unwrap_or(2))
        };
        let pretty = match serde_json::to_string_pretty(&sorted) {
            Ok(pretty) => pad_json(&pretty, &pad),
            Err(_) => return,
        };
        self.write_output(&pretty, OutputKind::Json, window, cx);
    }

    /// 时间戳批量互转：写回输入框后重新格式化，并报告转换条数。
    fn convert_timestamps(
        &mut self,
        to_date: bool,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let text = self.input().read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        self.cancel_auto_format();
        let value = match json_ops::parse_smart(&text) {
            Ok(value) => value,
            Err(error) => {
                let prefix = i18n::t(lang, "tools.json_formatter.parse_failed");
                self.notice = Some(format!("{prefix}{error}"));
                cx.notify();
                return;
            }
        };
        let (converted, count) = if to_date {
            json_ops::timestamps_to_dates(&value)
        } else {
            json_ops::dates_to_timestamps(&value)
        };
        if count == 0 {
            self.notice = Some(i18n::t(lang, "tools.json_formatter.timestamp_none").to_string());
            cx.notify();
            return;
        }
        let choice = self.indent_choice(cx);
        let pad = if choice.use_tabs {
            String::from("\t")
        } else {
            " ".repeat(usize::try_from(choice.size).unwrap_or(2))
        };
        let pretty = match serde_json::to_string_pretty(&converted) {
            Ok(pretty) => pad_json(&pretty, &pad),
            Err(_) => return,
        };
        let input = self.input().clone();
        input.update(cx, |state, cx| state.set_value(&pretty, window, cx));
        self.format(window, cx);
        self.notice = Some(i18n::t_with(
            lang,
            "tools.json_formatter.timestamp_applied",
            &[("count", &count.to_string())],
        ));
        cx.notify();
    }

    /// 转换为指定数据格式：输出写入右侧只读框（与 Tauri 一致，不改输入）。
    fn convert_to(
        &mut self,
        format: DataFormat,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let text = self.input().read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        self.cancel_auto_format();
        let value = match json_ops::parse_smart(&text) {
            Ok(value) => value,
            Err(error) => {
                let prefix = i18n::t_with(
                    lang,
                    "tools.json_formatter.convert_format_failed",
                    &[("format", &format_label(lang, format))],
                );
                self.write_output(&format!("{prefix}{error}"), OutputKind::Plain, window, cx);
                return;
            }
        };
        let kind = data_format_kind(format);
        match json_formats::convert(&value, format) {
            Ok(output) => self.write_output(&output, kind, window, cx),
            Err(key) => self.write_output(i18n::t(lang, &key), OutputKind::Plain, window, cx),
        }
    }

    /// 转换为实体类：按语言生成声明，写入右侧只读框（不改输入）。
    fn convert_to_entity(
        &mut self,
        language: EntityLanguage,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let text = self.input().read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        self.cancel_auto_format();
        let label = entity_language_label(lang, language);
        let value = match json_ops::parse_smart(&text) {
            Ok(value) => value,
            Err(error) => {
                let prefix = i18n::t_with(
                    lang,
                    "tools.json_formatter.convert_failed",
                    &[("language", &label)],
                );
                self.write_output(&format!("{prefix}{error}"), OutputKind::Plain, window, cx);
                return;
            }
        };
        let output = json_entity::generate_entity_code(&value, language, "Root", lang);
        self.write_output(&output, entity_kind(language), window, cx);
    }

    // ============================================================
    // 文档历史
    // ============================================================

    /// 启动时从 `config.json` 还原历史；完成后才允许写盘。
    fn start_history_hydrate(&mut self, window: &Window, cx: &Context<ToolView>) {
        let Some(service) = ToolService::global() else {
            self.history_ready = true;
            return;
        };
        let handle = window.window_handle();
        self.hydrate_task = Some(cx.spawn(async move |this, cx| {
            let config = service.config_all().await;
            let raw = config.tool_prefs.get(HISTORY_CONFIG_KEY).cloned();
            let _ = handle.update(cx, |_, _window, cx| {
                let _ = this.update(cx, |this: &mut ToolView, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.apply_hydrated_history(raw, cx);
                    }
                });
            });
        }));
    }

    fn apply_hydrated_history(
        &mut self,
        raw: Option<serde_json::Value>,
        cx: &mut Context<ToolView>,
    ) {
        self.history_ready = true;
        if self.history_touched {
            // 还原完成前用户已记录过：保留用户操作，并补一次落盘。
            self.schedule_history_persist(cx);
        } else {
            self.history = json_ops::normalize_history(raw.as_ref());
            cx.notify();
        }
    }

    /// 记录一条历史（自动格式化成功后 / 关闭非空 Tab / 「保存当前」）。
    fn record_history(&mut self, content: &str, cx: &Context<ToolView>) {
        let now = now_millis();
        self.next_history_id = self.next_history_id.wrapping_add(1);
        let id = format!("{now}-{}", self.next_history_id);
        if json_ops::record_history(&mut self.history, content, now, id) {
            self.history_touched = true;
            self.schedule_history_persist(cx);
        }
    }

    /// 历史写盘防抖；hydrate 完成前不写，避免用空状态覆盖已存数据。
    fn schedule_history_persist(&mut self, cx: &Context<ToolView>) {
        if !self.history_ready {
            return;
        }
        let Some(service) = ToolService::global() else {
            return;
        };
        let Ok(value) = serde_json::to_value(&self.history) else {
            return;
        };
        self.history_task.take();
        self.history_task = Some(cx.spawn(async move |_this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(HISTORY_PERSIST_DELAY_MS))
                .await;
            if let Err(error) = service.config_set(HISTORY_CONFIG_KEY, value).await {
                tracing::warn!(?error, "failed to persist json formatter history");
            }
        }));
    }

    fn toggle_pin_history(&mut self, id: &str, cx: &mut Context<ToolView>) {
        let Some(entry) = self.history.iter_mut().find(|entry| entry.id == id) else {
            return;
        };
        entry.pinned = !entry.pinned;
        self.history_touched = true;
        self.schedule_history_persist(cx);
        cx.notify();
    }

    fn remove_history(&mut self, id: &str, cx: &mut Context<ToolView>) {
        self.history.retain(|entry| entry.id != id);
        self.history_remove_confirm = None;
        self.history_touched = true;
        self.schedule_history_persist(cx);
        cx.notify();
    }

    /// 清空只移除未固定条目：固定是用户对重要版本的显式标记。
    fn clear_history(&mut self, cx: &mut Context<ToolView>) {
        self.history.retain(|entry| entry.pinned);
        self.history_clear_confirm = false;
        self.history_touched = true;
        self.schedule_history_persist(cx);
        cx.notify();
    }

    /// 从历史还原：当前文档为空则填入当前文档，否则新开 Tab 承载。
    fn restore_history(&mut self, id: &str, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(entry) = self.history.iter().find(|entry| entry.id == id).cloned() else {
            return;
        };
        let current_empty = self.input().read(cx).value().trim().is_empty();
        if !current_empty {
            self.add_tab_inner(window, cx);
            if let Some(title) = json_ops::derive_title_from_content(&entry.content)
                && let Some(tab) = self.active_tab_mut()
            {
                tab.title = title;
            }
        }
        let input = self.input().clone();
        input.update(cx, |state, cx| state.set_value(&entry.content, window, cx));
        self.history_open = false;
        self.schedule_auto_format(cx);
        cx.notify();
    }

    // ============================================================
    // 剪贴板填充
    // ============================================================

    /// 一次探测：仅在当前文档为空、未处理过该内容且解析为对象/数组时给提示。
    ///
    /// 只在工具打开、切/建/关 Tab、清空、handoff 与用户清空输入时调用，
    /// 不在 render 里轮询剪贴板。
    fn refresh_clipboard_candidate(&mut self, cx: &App) {
        if !self.input().read(cx).value().trim().is_empty() {
            self.clipboard_candidate = None;
            return;
        }
        if self.clipboard_candidate.is_some() {
            return;
        }
        let Some(text) = read_clipboard_text() else {
            self.clipboard_candidate = None;
            return;
        };
        if text.trim().is_empty() || self.clipboard_dismissed.contains(&text) {
            self.clipboard_candidate = None;
            return;
        }
        let is_container = matches!(
            serde_json::from_str::<serde_json::Value>(text.trim()),
            Ok(serde_json::Value::Object(_) | serde_json::Value::Array(_))
        );
        self.clipboard_candidate = is_container.then_some(text);
    }

    fn fill_clipboard(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(text) = self.clipboard_candidate.take() else {
            return;
        };
        self.clipboard_dismissed.insert(text.clone());
        let input = self.input().clone();
        input.update(cx, |state, cx| state.set_value(&text, window, cx));
        self.schedule_auto_format(cx);
        cx.notify();
    }

    fn dismiss_clipboard(&mut self, cx: &mut Context<ToolView>) {
        if let Some(text) = self.clipboard_candidate.take() {
            self.clipboard_dismissed.insert(text);
        }
        cx.notify();
    }

    /// 跨工具 handoff：写入当前激活文档；没有激活文档时新建一个承载。
    pub fn set_handoff_text(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if self.tabs.is_empty() {
            self.add_tab_inner(window, cx);
        }
        let empty_handoff = text.trim().is_empty();
        let input = self.input().clone();
        input.update(cx, |state, cx| state.set_value(text, window, cx));
        if empty_handoff {
            self.refresh_clipboard_candidate(cx);
        } else {
            self.clipboard_candidate = None;
        }
        self.schedule_auto_format(cx);
        cx.notify();
    }

    // ============================================================
    // 菜单与状态徽标
    // ============================================================

    /// 转换为：实体类与数据格式下拉菜单。
    fn convert_menu(lang: Lang, disabled: bool, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let entity = cx.entity();
        Button::new("json-convert")
            .ghost()
            .compact()
            .h(px(26.))
            .px(px(6.))
            .text_size(px(12.))
            .disabled(disabled)
            .icon(menu_icon("file-code", theme.muted_foreground))
            .label(i18n::t(lang, "tools.json_formatter.convert_to"))
            .dropdown_menu(move |mut menu, _window, _cx| {
                menu = menu.label(i18n::t(lang, "tools.json_formatter.entity_class"));
                for language in ENTITY_LANGUAGES {
                    let entity = entity.clone();
                    let label = entity_language_label(lang, language);
                    menu = menu.item(PopupMenuItem::new(label).on_click(
                        move |_, window: &mut Window, cx: &mut gpui::App| {
                            entity.update(cx, |this, cx| {
                                if let Some(view) = this.json_formatter_mut() {
                                    view.convert_to_entity(language, lang, window, cx);
                                }
                            });
                        },
                    ));
                }
                menu = menu.separator();
                menu = menu.label(i18n::t(lang, "tools.json_formatter.data_format"));
                for (label_key, literal, format) in DATA_FORMATS {
                    let entity = entity.clone();
                    let label = match label_key {
                        Some(key) => i18n::t(lang, key),
                        None => literal,
                    };
                    menu = menu.item(PopupMenuItem::new(label).on_click(
                        move |_, window: &mut Window, cx: &mut gpui::App| {
                            entity.update(cx, |this, cx| {
                                if let Some(view) = this.json_formatter_mut() {
                                    view.convert_to(format, lang, window, cx);
                                }
                            });
                        },
                    ));
                }
                menu
            })
            .into_any_element()
    }

    /// 排序下拉菜单（三组模式，对齐 Tauri `SORT_MENU_GROUPS`）。
    fn sort_menu(lang: Lang, disabled: bool, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let entity = cx.entity();
        Button::new("json-sort")
            .ghost()
            .compact()
            .h(px(26.))
            .px(px(6.))
            .text_size(px(12.))
            .disabled(disabled)
            .icon(menu_icon("arrow-down-a-z", theme.muted_foreground))
            .label(i18n::t(lang, "tools.json_formatter.sort"))
            .dropdown_menu(move |mut menu, _window, _cx| {
                for (group_index, (group_key, entries)) in SORT_GROUPS.iter().enumerate() {
                    if group_index > 0 {
                        menu = menu.separator();
                    }
                    menu = menu.label(i18n::t(lang, group_key));
                    for (label_key, mode, descending) in *entries {
                        let entity = entity.clone();
                        let label = i18n::t(lang, label_key);
                        let (mode, descending) = (*mode, *descending);
                        menu = menu.item(PopupMenuItem::new(label).on_click(
                            move |_, window: &mut Window, cx: &mut gpui::App| {
                                entity.update(cx, |this, cx| {
                                    if let Some(view) = this.json_formatter_mut() {
                                        view.sort_by_mode(mode, descending, lang, window, cx);
                                    }
                                });
                            },
                        ));
                    }
                }
                menu
            })
            .into_any_element()
    }

    /// 时间戳互转下拉菜单。
    fn timestamp_menu(lang: Lang, disabled: bool, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let entity = cx.entity();
        Button::new("json-timestamp")
            .ghost()
            .compact()
            .h(px(26.))
            .px(px(6.))
            .text_size(px(12.))
            .disabled(disabled)
            .icon(menu_icon("clock", theme.muted_foreground))
            .label(i18n::t(lang, "tools.json_formatter.timestamp"))
            .dropdown_menu(move |menu, _window, _cx| {
                let mut menu = menu;
                for (label_key, to_date) in [
                    ("tools.json_formatter.timestamp_to_date", true),
                    ("tools.json_formatter.timestamp_to_timestamp", false),
                ] {
                    let entity = entity.clone();
                    let label = i18n::t(lang, label_key);
                    menu = menu.item(PopupMenuItem::new(label).on_click(
                        move |_, window: &mut Window, cx: &mut gpui::App| {
                            entity.update(cx, |this, cx| {
                                if let Some(view) = this.json_formatter_mut() {
                                    view.convert_timestamps(to_date, lang, window, cx);
                                }
                            });
                        },
                    ));
                }
                menu
            })
            .into_any_element()
    }

    /// 输出面板状态徽标：结构统计 + 输入/输出字节 + 耗时（对齐 Tauri `StatsMetaBadge`）。
    fn stats_badge(&self, lang: Lang, cx: &App) -> Option<AnyElement> {
        let theme = cx.theme();
        let mut parts = Vec::new();
        if let Some(stats) = &self.stats {
            let objects = stats.objects.to_string();
            let arrays = stats.arrays.to_string();
            let keys = stats.keys.to_string();
            let depth = stats.max_depth.to_string();
            parts.push(i18n::t_with(
                lang,
                "tools.json_formatter.stats_line",
                &[
                    ("objects", &objects),
                    ("arrays", &arrays),
                    ("keys", &keys),
                    ("depth", &depth),
                ],
            ));
        }
        if let Some(meta) = &self.meta {
            let input = meta.input_bytes.to_string();
            let output = meta.output_bytes.to_string();
            let ms = meta.duration_ms.to_string();
            parts.push(i18n::t_with(
                lang,
                "tools.json_formatter.bytes_meta",
                &[("input", &input), ("output", &output), ("ms", &ms)],
            ));
        }
        if parts.is_empty() {
            return None;
        }
        Some(
            div()
                .flex_shrink_0()
                .min_w_0()
                .max_w(px(360.))
                .overflow_hidden()
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child(div().truncate().child(parts.join(" · ")))
                .into_any_element(),
        )
    }

    /// 输出视图三态切换（文本 / 树形 / JSONPath），带选中态；对齐 Tauri `OutputViewToggle`。
    fn view_toggle(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let jsonpath = self.show_jsonpath;
        let tree = !jsonpath && self.tree_mode;
        let text = !jsonpath && !tree;
        div()
            .flex()
            .overflow_hidden()
            .rounded(px(4.))
            .border_1()
            .border_color(theme.border)
            .child(view_segment(
                "json-view-text",
                i18n::t(lang, "tools.json_formatter.text_view_label"),
                "file-text",
                text,
                cx,
                |this, _, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        if view.tree_mode {
                            view.toggle_tree(cx);
                        }
                        if view.show_jsonpath {
                            view.toggle_jsonpath(cx);
                        }
                    }
                },
            ))
            .child(view_segment(
                "json-view-tree",
                i18n::t(lang, "tools.json_formatter.tree_view_label"),
                "list-tree",
                tree,
                cx,
                |this, _, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        if !view.tree_mode {
                            view.toggle_tree(cx);
                        }
                        if view.show_jsonpath {
                            view.toggle_jsonpath(cx);
                        }
                    }
                },
            ))
            .child(view_segment(
                "json-view-jsonpath",
                i18n::t(lang, "tools.json_formatter.jsonpath_view_label"),
                "braces",
                jsonpath,
                cx,
                |this, _, cx| {
                    if let Some(view) = this.json_formatter_mut()
                        && !view.show_jsonpath
                    {
                        view.toggle_jsonpath(cx);
                    }
                },
            ))
            .into_any_element()
    }

    /// 查询引擎分段控件；JMESPath 能力缺失时置灰并给出可见说明。
    fn query_engine_toggle(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let jmespath_available = json_ops::jmespath_available();
        let selected = usize::from(self.query_engine == QueryEngine::JmesPath);
        let bar = TabBar::new("json-query-engine")
            .small()
            .segmented()
            .selected_index(selected)
            .on_click(cx.listener(|this: &mut ToolView, index, window, cx| {
                if let Some(view) = this.json_formatter_mut() {
                    view.query_engine = if *index == 1 {
                        QueryEngine::JmesPath
                    } else {
                        QueryEngine::JsonPath
                    };
                    view.query_error = None;
                    view.query_result_text.clear();
                    view.query_ran = false;
                    view.query_count = 0;
                    let result = view.query_result.clone();
                    result.update(cx, |state, cx| state.set_value("", window, cx));
                }
                cx.notify();
            }))
            .child(Tab::new().label(i18n::t(lang, "tools.json_formatter.query_engine_jsonpath")))
            .child(
                Tab::new()
                    .label(i18n::t(lang, "tools.json_formatter.query_engine_jmespath"))
                    .disabled(!jmespath_available),
            );

        let mut toggle = div().flex().items_center().gap(px(6.)).child(bar);
        if !jmespath_available {
            // 现有 i18n 没有「引擎不可用」专用 key，复用 ip_parser 的“不可用”
            // 作为技术性说明；JMESPath crate 未引入，不做假实现。
            toggle = toggle.child(
                div()
                    .flex_shrink_0()
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(format!(
                        "{} {}",
                        i18n::t(lang, "tools.json_formatter.query_engine_jmespath"),
                        i18n::t(lang, "tools.ip_parser.unavailable")
                    )),
            );
        }
        toggle.into_any_element()
    }

    /// 历史触发按钮：图标 + 文案 + 条数徽标。
    fn history_action(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let foreground = theme.foreground;
        let count = self.history.len();
        let mut button = div()
            .id("json-history")
            .flex()
            .items_center()
            .gap(px(4.))
            .h(px(26.))
            .rounded(px(4.))
            .px(px(6.))
            .text_size(px(12.))
            .text_color(theme.muted_foreground)
            .cursor_pointer()
            .hover(move |style| style.bg(theme.accent).text_color(foreground))
            .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.json_formatter_mut() {
                    view.history_open = !view.history_open;
                    view.history_clear_confirm = false;
                    view.history_remove_confirm = None;
                }
                cx.notify();
            }))
            .child(menu_icon("clock", theme.muted_foreground))
            .child(i18n::t(lang, "tools.json_formatter.history"));
        if count > 0 {
            button = button.child(
                div()
                    .rounded(px(3.))
                    .bg(theme.muted)
                    .px(px(4.))
                    .text_size(px(10.))
                    .text_color(foreground)
                    .child(count.to_string()),
            );
        }
        button.into_any_element()
    }

    /// 历史面板：保存当前 / 清空确认 + 条目列表（恢复、固定、删除）。
    #[allow(clippy::too_many_lines)] // 单一浮层的内容树
    fn history_panel(&self, lang: Lang, current_text: &str, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let unpinned = self.history.iter().filter(|entry| !entry.pinned).count();
        let save_label = i18n::t(lang, "tools.json_formatter.save_current");

        let header = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .border_b_1()
            .border_color(theme.border)
            .px(px(10.))
            .py(px(6.))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .text_size(px(12.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(i18n::t(lang, "tools.json_formatter.history_title")),
            )
            .child(config::header_action_disabled(
                "json-history-save",
                save_label,
                Some("save"),
                current_text.trim().is_empty(),
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        let text = view.input().read(cx).value().to_string();
                        if !text.trim().is_empty() {
                            view.record_history(&text, cx);
                        }
                    }
                    cx.notify();
                }),
            ))
            .child(config::header_action_disabled(
                "json-history-clear",
                i18n::t(lang, "tools.json_formatter.clear"),
                Some("trash"),
                unpinned == 0,
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.history_clear_confirm = true;
                        view.history_remove_confirm = None;
                    }
                    cx.notify();
                }),
            ))
            .child(config::header_action(
                "json-history-close",
                "×",
                None,
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.history_open = false;
                        view.history_clear_confirm = false;
                        view.history_remove_confirm = None;
                    }
                    cx.notify();
                }),
            ));

        let mut panel = div()
            .id("json-history-panel")
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(8.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .text_color(theme.foreground)
            .child(header);

        if self.history_clear_confirm {
            let count = unpinned.to_string();
            panel = panel.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .border_b_1()
                    .border_color(theme.border)
                    .bg(theme.muted.opacity(0.4))
                    .px(px(10.))
                    .py(px(6.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(i18n::t(
                                lang,
                                "tools.json_formatter.history_clear_confirm_title",
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(theme.muted_foreground)
                            .child(i18n::t_with(
                                lang,
                                "tools.json_formatter.history_clear_confirm_desc",
                                &[("count", &count)],
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(6.))
                            .child(panel_button(
                                "json-history-clear-cancel",
                                i18n::t(lang, "tools.json_formatter.cancel"),
                                cx,
                                cx.listener(|this: &mut ToolView, _, _, cx| {
                                    if let Some(view) = this.json_formatter_mut() {
                                        view.history_clear_confirm = false;
                                    }
                                    cx.notify();
                                }),
                            ))
                            .child(panel_button(
                                "json-history-clear-ok",
                                i18n::t(lang, "tools.json_formatter.clear"),
                                cx,
                                cx.listener(|this: &mut ToolView, _, _, cx| {
                                    if let Some(view) = this.json_formatter_mut() {
                                        view.clear_history(cx);
                                    }
                                }),
                            )),
                    ),
            );
        }

        if self.history.is_empty() {
            panel = panel.child(
                div()
                    .flex()
                    .h(px(96.))
                    .items_center()
                    .justify_center()
                    .px(px(16.))
                    .text_align(gpui::TextAlign::Center)
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t(lang, "tools.json_formatter.history_empty")),
            );
        } else {
            let now = now_millis();
            let mut order: Vec<usize> = (0..self.history.len()).collect();
            if self.history.iter().any(|entry| entry.pinned) {
                order.sort_by_key(|index| !self.history[*index].pinned);
            }
            let mut list = div()
                .id("json-history-list")
                .max_h(px(288.))
                .overflow_y_scroll()
                .py(px(4.))
                .flex()
                .flex_col();
            let remove_confirm = self.history_remove_confirm.clone();
            for index in order {
                let entry = &self.history[index];
                let entry_id = entry.id.clone();
                let chars = entry.content.chars().count().to_string();
                let chars_label = i18n::t_with(
                    lang,
                    "tools.json_formatter.chars_unit",
                    &[("count", &chars)],
                );
                let detail = if entry.saved_at_ms > 0 {
                    format!(
                        "{} · {}",
                        json_ops::relative_time_label(entry.saved_at_ms, now),
                        chars_label
                    )
                } else {
                    chars_label
                };
                let pin_id = entry.id.clone();
                let pin_color = if entry.pinned {
                    theme.primary
                } else {
                    theme.muted_foreground
                };
                let remove_id = entry.id.clone();
                let row = div()
                    .id(gpui::SharedString::from(format!(
                        "json-history-row-{index}"
                    )))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(10.))
                    .py(px(5.))
                    .cursor_pointer()
                    .hover(move |style| style.bg(theme.accent))
                    .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.json_formatter_mut() {
                            view.restore_history(&entry_id, window, cx);
                        }
                    }))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.))
                                    .child(entry.title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(theme.muted_foreground)
                                    .child(detail),
                            ),
                    )
                    .child(
                        div()
                            .id(gpui::SharedString::from(format!(
                                "json-history-pin-{index}"
                            )))
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(20.))
                            .rounded(px(3.))
                            .text_color(pin_color)
                            .hover(move |style| style.bg(theme.secondary))
                            .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                                cx.stop_propagation();
                                if let Some(view) = this.json_formatter_mut() {
                                    view.toggle_pin_history(&pin_id, cx);
                                }
                            }))
                            .child(menu_icon("pin", pin_color)),
                    )
                    .child(
                        div()
                            .id(gpui::SharedString::from(format!(
                                "json-history-remove-{index}"
                            )))
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(20.))
                            .rounded(px(3.))
                            .text_color(theme.muted_foreground)
                            .hover(move |style| style.bg(theme.secondary))
                            .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                                cx.stop_propagation();
                                if let Some(view) = this.json_formatter_mut() {
                                    view.history_remove_confirm = Some(remove_id.clone());
                                }
                                cx.notify();
                            }))
                            .child(menu_icon("x", theme.muted_foreground)),
                    );

                let mut item = div().flex().flex_col().child(row);
                if remove_confirm.as_deref() == Some(entry.id.as_str()) {
                    let confirm_id = entry.id.clone();
                    item = item.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .border_t_1()
                            .border_color(theme.border)
                            .bg(theme.muted.opacity(0.4))
                            .px(px(10.))
                            .py(px(6.))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child(i18n::t(
                                        lang,
                                        "tools.json_formatter.history_remove_confirm_title",
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(theme.muted_foreground)
                                    .child(i18n::t(
                                        lang,
                                        "tools.json_formatter.history_remove_confirm_desc",
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .justify_end()
                                    .gap(px(6.))
                                    .child(panel_button(
                                        "json-history-remove-cancel",
                                        i18n::t(lang, "tools.json_formatter.cancel"),
                                        cx,
                                        cx.listener(|this: &mut ToolView, _, _, cx| {
                                            if let Some(view) = this.json_formatter_mut() {
                                                view.history_remove_confirm = None;
                                            }
                                            cx.notify();
                                        }),
                                    ))
                                    .child(panel_button(
                                        "json-history-remove-ok",
                                        i18n::t(lang, "tools.json_formatter.delete"),
                                        cx,
                                        cx.listener(move |this: &mut ToolView, _, _, cx| {
                                            if let Some(view) = this.json_formatter_mut() {
                                                view.remove_history(&confirm_id, cx);
                                            }
                                        }),
                                    )),
                            ),
                    );
                }
                list = list.child(item);
            }
            panel = panel.child(list);
        }

        // 定位在输入编辑器右上角（输入面板标题栏正下方）。
        div()
            .absolute()
            .top(px(0.))
            .right(px(8.))
            .w(px(360.))
            .max_h(px(420.))
            .child(
                div()
                    .id("json-history-backdrop")
                    .absolute()
                    .top_0()
                    .left(px(-1000.))
                    .w(px(1400.))
                    .h(px(600.))
                    .bg(theme.background.opacity(0.01))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.json_formatter_mut() {
                                view.history_open = false;
                                view.history_clear_confirm = false;
                                view.history_remove_confirm = None;
                            }
                            cx.notify();
                        }),
                    ),
            )
            .child(panel)
            .into_any_element()
    }

    /// 大数字精度警示：格式化成功后若源文本含会丢精度的数字，如实告知。
    fn precision_bar(&self, lang: Lang, cx: &Context<ToolView>) -> Option<AnyElement> {
        let issues = self
            .precision_issues
            .as_ref()
            .filter(|issues| !issues.is_empty())?;
        let theme = cx.theme();
        let count = issues.len().to_string();
        let sample = issues
            .first()
            .map_or_else(String::new, |issue| issue.raw.clone());
        Some(
            div()
                .id("json-precision-warning")
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(6.))
                .border_b_1()
                .border_color(theme.warning)
                .bg(theme.warning.opacity(0.12))
                .px(px(8.))
                .py(px(3.))
                .text_size(px(11.))
                .text_color(theme.warning)
                .child(menu_icon("triangle-alert", theme.warning))
                .child(div().flex_1().min_w(px(0.)).truncate().child(i18n::t_with(
                    lang,
                    "tools.json_formatter.precision_warning",
                    &[("count", &count), ("sample", &sample)],
                )))
                .child(
                    div()
                        .id("json-precision-close")
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(18.))
                        .rounded(px(3.))
                        .cursor_pointer()
                        .hover(move |style| style.bg(theme.accent))
                        .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.json_formatter_mut() {
                                view.precision_issues = None;
                            }
                            cx.notify();
                        }))
                        .child(menu_icon("x", theme.warning)),
                )
                .into_any_element(),
        )
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();

        let format_label = if self.loading {
            i18n::t(lang, "tools.json_formatter.formatting")
        } else {
            i18n::t(lang, "tools.json_formatter.format")
        };
        let input_text = self.input().read(cx).value().to_string();
        let output_text = self.output().read(cx).value().to_string();
        let choice = self.indent_choice(cx);
        let tab_size = usize::try_from(choice.size).unwrap_or(2);
        let disabled = self.loading || input_text.trim().is_empty();
        let eol = |text: &str| if text.contains("\r\n") { "CRLF" } else { "LF" };

        let mut input_actions = vec![
            config::header_action_disabled(
                "json-format",
                format_label,
                Some("wand-sparkles"),
                disabled,
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.format(window, cx);
                    }
                }),
            ),
            config::header_action_disabled(
                "json-repair",
                i18n::t(lang, "tools.json_formatter.repair"),
                Some("wrench"),
                disabled,
                cx,
                cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.repair(lang, window, cx);
                    }
                }),
            ),
            config::header_action_disabled(
                "json-minify",
                i18n::t(lang, "tools.json_formatter.minify"),
                Some("minimize-2"),
                disabled,
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        // 一次性覆盖：不写回 sort_keys / minify 字段（不再粘滞）。
                        view.format_with(true, false, window, cx);
                    }
                }),
            ),
            config::header_action_disabled(
                "json-escape",
                i18n::t(lang, "tools.json_formatter.escape"),
                Some("quote"),
                disabled,
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.escape(window, cx);
                    }
                }),
            ),
            config::header_action_disabled(
                "json-unescape",
                i18n::t(lang, "tools.json_formatter.unescape"),
                Some("remove-formatting"),
                disabled,
                cx,
                cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.unescape(lang, window, cx);
                    }
                }),
            ),
        ];
        if json_ops::looks_like_escaped_json(&input_text) {
            input_actions.push(config::header_action_disabled(
                "json-escaped-hint",
                i18n::t(lang, "tools.json_formatter.escaped_hint"),
                Some("zap"),
                disabled,
                cx,
                cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.unescape(lang, window, cx);
                    }
                }),
            ));
        }
        input_actions.push(config::header_action_disabled(
            "json-expand-nested",
            i18n::t(lang, "tools.json_formatter.expand_nested"),
            Some("chevrons-up-down"),
            disabled,
            cx,
            cx.listener(move |this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.json_formatter_mut() {
                    view.expand_nested(lang, window, cx);
                }
            }),
        ));
        input_actions.push(Self::sort_menu(lang, disabled, cx));
        input_actions.push(Self::convert_menu(lang, disabled, cx));
        input_actions.push(Self::timestamp_menu(lang, disabled, cx));
        input_actions.push(self.history_action(lang, cx));
        input_actions.push(config::header_action(
            "json-clear",
            i18n::t(lang, "tools.json_formatter.clear"),
            Some("eraser"),
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.json_formatter_mut() {
                    view.clear(window, cx);
                }
                cx.notify();
            }),
        ));

        let input_cursor = self.input().read(cx).cursor_position();
        let input_body = div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .children(
                self.clipboard_candidate
                    .as_ref()
                    .filter(|_| input_text.trim().is_empty())
                    .map(|_| clipboard_fill_bar(cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(Editor::new(self.input()).h_full().w_full()),
            )
            .children(
                self.repair_report
                    .as_ref()
                    .map(|report| repair_report_bar(report, cx)),
            )
            .when(self.history_open, |this| {
                this.child(self.history_panel(lang, &input_text, cx))
            });
        let input_pane = config::editor_pane(
            i18n::t(lang, "tools.json_formatter.input_title").to_string(),
            input_actions,
            input_body.into_any_element(),
            config::editor_status(
                &input_text,
                input_cursor.line + 1,
                input_cursor.character + 1,
                tab_size,
                eol(&input_text),
                cx,
            ),
            cx,
        );

        let query_view = self.show_jsonpath;
        let mut output_actions = Vec::new();
        let output_title = if query_view {
            i18n::t(lang, "tools.json_formatter.jsonpath_title")
        } else {
            i18n::t(lang, "tools.json_formatter.output_title")
        };
        if query_view {
            output_actions.push(self.query_engine_toggle(lang, cx));
            output_actions.push(self.view_toggle(lang, cx));
            output_actions.push(config::header_action(
                "json-query-copy",
                i18n::t(lang, "chrome.copy"),
                Some("copy"),
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.json_formatter_mut()
                        && !view.query_result_text.is_empty()
                    {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                            view.query_result_text.clone(),
                        ));
                    }
                }),
            ));
            if let Some(menu) = config::send_to_menu(
                "json-query-send",
                &self.query_result_text,
                "json_formatter",
                cx,
            ) {
                output_actions.push(menu);
            }
        } else {
            if let Some(badge) = self.stats_badge(lang, cx) {
                output_actions.push(badge);
            }
            output_actions.push(self.view_toggle(lang, cx));
            output_actions.push(config::header_action(
                "json-copy",
                i18n::t(lang, "chrome.copy"),
                Some("copy"),
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        let value = view.output().read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                }),
            ));
            if let Some(menu) =
                config::send_to_menu("json-output-send", &output_text, "json_formatter", cx)
            {
                output_actions.push(menu);
            }
        }

        let output_inner = if self.show_jsonpath {
            query_body(self, lang, cx)
        } else if self.tree_mode && self.error.is_none() {
            tree_body(&output_text, self, lang, cx)
        } else {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(Editor::new(self.output()).readonly(true).h_full().w_full()),
                )
                .into_any_element()
        };

        let diagnostic = if !self.show_jsonpath && !self.tree_mode {
            self.error.as_ref().and_then(|_| {
                let parsed = json_repair::locate_json_error(&input_text);
                let location = parsed.as_ref().map_or(self.error_location, |diagnostic| {
                    Some((diagnostic.line as usize, diagnostic.column as usize))
                })?;
                let mut label = format!("L{}:C{}", location.0, location.1);
                if let Some(diagnostic) = parsed.as_ref() {
                    let key = format!("tools.json_formatter.diag_{}", diagnostic.kind.key());
                    label.push_str(" · ");
                    label.push_str(i18n::t(lang, &key));
                }
                Some(
                    div()
                        .flex_shrink_0()
                        .border_t_1()
                        .border_color(theme.border)
                        .px(px(8.))
                        .py(px(2.))
                        .text_size(px(10.))
                        .text_color(theme.muted_foreground)
                        .child(label)
                        .into_any_element(),
                )
            })
        } else {
            None
        };

        let output_body = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .children(self.precision_bar(lang, cx))
            .child(output_inner)
            .children(diagnostic);

        let output_pane = config::editor_pane(
            output_title.to_string(),
            output_actions,
            output_body.into_any_element(),
            config::editor_status(
                &output_text,
                self.output().read(cx).cursor_position().line + 1,
                self.output().read(cx).cursor_position().character + 1,
                tab_size,
                eol(&output_text),
                cx,
            ),
            cx,
        );

        let split = config::split_half(
            "json-formatter-split",
            crate::ui::tools::config::viewport_size(window).0,
            input_pane,
            output_pane,
        );

        let config_section = config::config_section(
            i18n::t(lang, "tools.json_formatter.config_hint"),
            vec![config::config_row(
                i18n::t(lang, "tools.json_formatter.indent"),
                None,
                div()
                    .w(px(120.))
                    .flex_shrink_0()
                    .child(Select::new(&self.indent).small())
                    .into_any_element(),
                cx,
            )],
            cx,
        );

        div()
            .id("json-formatter")
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(tab_bar(self, lang, cx))
            .children(self.notice.as_ref().map(|notice| notice_bar(notice, cx)))
            .child(config_section)
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}

/// 输出视图切换段：选中态 `bg-accent`，未选中悬停同色（对齐 Tauri `OutputViewToggle`）。
fn view_segment<F>(
    id: &'static str,
    label: &'static str,
    icon: &'static str,
    active: bool,
    cx: &Context<ToolView>,
    handler: F,
) -> AnyElement
where
    F: Fn(&mut ToolView, &mut Window, &mut Context<ToolView>) + 'static,
{
    let theme = cx.theme();
    let background = active.then_some(theme.accent);
    let foreground = if active {
        theme.accent_foreground
    } else {
        theme.muted_foreground
    };
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(4.))
        .h(px(22.))
        .px(px(8.))
        .text_size(px(12.))
        .text_color(foreground)
        .cursor_pointer()
        .when_some(background, gpui::Styled::bg)
        .when(!active, |this| this.hover(|style| style.bg(theme.accent)))
        .child(
            Icon::empty()
                .path(crate::ui::icon_path(icon))
                .size(px(14.))
                .text_color(foreground),
        )
        .child(label)
        .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
            handler(this, window, cx);
        }))
        .into_any_element()
}

/// 修复报告条：仅显式「修复」动作后出现，如实说明修了什么 / 修不动。
fn repair_report_bar(text: &str, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(6.))
        .border_t_1()
        .border_color(theme.border)
        .bg(theme.muted)
        .px(px(8.))
        .py(px(4.))
        .text_size(px(11.))
        .text_color(theme.muted_foreground)
        .child(menu_icon("wrench", theme.muted_foreground))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .truncate()
                .child(text.to_string()),
        )
        .child(
            div()
                .id("json-repair-report-close")
                .flex_shrink_0()
                .cursor_pointer()
                .hover(|style| style.bg(theme.accent))
                .rounded(px(3.))
                .p(px(2.))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.repair_report = None;
                    }
                    cx.notify();
                }))
                .child(menu_icon("x", theme.muted_foreground)),
        )
        .into_any_element()
}

/// 剪贴板填充条：仅当前文档为空且检测到对象/数组时出现，点填入才写。
fn clipboard_fill_bar(cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    div()
        .id("json-clipboard-fill-bar")
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(6.))
        .border_b_1()
        .border_color(theme.border)
        .bg(theme.primary.opacity(0.05))
        .px(px(8.))
        .py(px(3.))
        .text_size(px(11.))
        .text_color(theme.muted_foreground)
        .child(menu_icon("clipboard-check", theme.primary))
        .child(div().flex_1().min_w(px(0.)).truncate().child(i18n::t(
            i18n::current(),
            "tools.json_formatter.clipboard_fill_prompt",
        )))
        .child(
            div()
                .id("json-clipboard-fill")
                .flex_shrink_0()
                .cursor_pointer()
                .rounded(px(3.))
                .px(px(6.))
                .py(px(1.))
                .text_color(theme.primary)
                .font_weight(gpui::FontWeight::MEDIUM)
                .hover(move |style| style.bg(theme.accent))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.fill_clipboard(window, cx);
                    }
                }))
                .child(i18n::t(
                    i18n::current(),
                    "tools.json_formatter.clipboard_fill_ok",
                )),
        )
        .child(
            div()
                .id("json-clipboard-dismiss")
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .size(px(18.))
                .cursor_pointer()
                .rounded(px(3.))
                .hover(move |style| style.bg(theme.accent))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.dismiss_clipboard(cx);
                    }
                }))
                .child(menu_icon("x", theme.muted_foreground)),
        )
        .into_any_element()
}

/// 历史面板里的小按钮（取消 / 删除等文字按钮）。
fn panel_button(
    id: &'static str,
    label: &'static str,
    cx: &Context<ToolView>,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let theme = cx.theme();
    div()
        .id(id)
        .flex()
        .items_center()
        .h(px(22.))
        .rounded(px(4.))
        .border_1()
        .border_color(theme.border)
        .px(px(8.))
        .text_size(px(11.))
        .text_color(theme.foreground)
        .cursor_pointer()
        .hover(move |style| style.bg(theme.accent))
        .child(label)
        .on_click(on_click)
        .into_any_element()
}

fn notice_bar(text: &str, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex_shrink_0()
        .mx(px(12.))
        .mb(px(6.))
        .px(px(8.))
        .py(px(4.))
        .rounded(px(4.))
        .text_size(px(11.))
        .text_color(theme.muted_foreground)
        .child(text.to_string())
        .into_any_element()
}

/// 菜单触发按钮的图标；与 `config::header_action` 同尺寸（14px）。
fn menu_icon(name: &'static str, color: gpui::Hsla) -> Icon {
    Icon::empty()
        .path(crate::ui::icon_path(name))
        .size(px(14.))
        .text_color(color)
}

/// 实体类语言展示名：Python 为字面量，其余走 i18n。
fn entity_language_label(lang: Lang, language: EntityLanguage) -> String {
    match language.label_key() {
        "" => "Python dataclass".to_string(),
        key => i18n::t(lang, key).to_string(),
    }
}

fn format_label(lang: Lang, format: DataFormat) -> String {
    for (label_key, literal, candidate) in DATA_FORMATS {
        if candidate != format {
            continue;
        }
        return match label_key {
            Some(key) => i18n::t(lang, key).to_string(),
            None => literal.to_string(),
        };
    }
    String::new()
}

/// 数据格式 → 输出编辑器高亮语言。
const fn data_format_kind(format: DataFormat) -> OutputKind {
    match format {
        DataFormat::Xml => OutputKind::Xml,
        DataFormat::Yaml => OutputKind::Yaml,
        DataFormat::Toml => OutputKind::Toml,
        DataFormat::Json5 => OutputKind::Json,
        DataFormat::Properties => OutputKind::Ini,
        DataFormat::UrlParams | DataFormat::Csv => OutputKind::Plain,
    }
}

/// 实体类语言 → 输出编辑器高亮语言。
const fn entity_kind(language: EntityLanguage) -> OutputKind {
    match language {
        EntityLanguage::TypeScript => OutputKind::TypeScript,
        EntityLanguage::Java => OutputKind::Java,
        EntityLanguage::Go => OutputKind::Go,
        EntityLanguage::Rust => OutputKind::Rust,
        EntityLanguage::Python => OutputKind::Python,
        EntityLanguage::CSharp => OutputKind::CSharp,
    }
}

/// 当前毫秒时间戳（记录历史 / 相对时间展示）。
fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| {
            i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
        })
}

/// 构造期同步读取 `tool_prefs.json_formatter` 的缩进设置。
///
/// 与设置页写入同一个整槽；只读一次，不参与后续监听。读取失败（文件缺失 /
/// 损坏）回退 2 空格，与设置页非法值回落口径一致。
fn load_indent_choice() -> json_ops::IndentChoice {
    let Ok(raw) = std::fs::read_to_string(qraft_runtime::paths::config_path()) else {
        return json_ops::IndentChoice::default();
    };
    let Ok(config) = serde_json::from_str::<qraft_runtime::store::config::UserConfig>(&raw) else {
        return json_ops::IndentChoice::default();
    };
    json_ops::indent_choice_from_prefs(config.tool_prefs.get("json_formatter"))
}

/// 读取系统剪贴板文本；不可用时返回 `None`。
fn read_clipboard_text() -> Option<String> {
    let mut clipboard = arboard::Clipboard::new().ok()?;
    clipboard.get_text().ok()
}

/// 把 `serde_json::to_string_pretty` 的两空格缩进替换成当前缩进档位。
fn pad_json(text: &str, pad: &str) -> String {
    if pad == "  " {
        return text.to_string();
    }
    let mut output = String::with_capacity(text.len());
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            output.push('\n');
            let depth = line.len() - line.trim_start_matches(' ').len();
            for _ in 0..depth / 2 {
                output.push_str(pad);
            }
            output.push_str(line.trim_start_matches(' '));
        } else {
            output.push_str(line);
        }
    }
    output
}

/// 从后端错误文本中提取 `serde_json` 的 1-based `(行, 列)` 位置。
///
/// `serde_json` 的语法错误 Display 形如 `expected value at line 3 column 7`，
/// 包在 `ToolError::ParseFailed` 后仍是 `parse failed: … at line L column C`。
fn format_error_location(message: &str) -> Option<(usize, usize)> {
    let (_, after_line) = message.rsplit_once("line ")?;
    let (line, after_column) = after_line.split_once(" column ")?;
    let line = line.trim().parse::<usize>().ok()?;
    let column = after_column
        .trim_start()
        .split(|ch: char| !ch.is_ascii_digit())
        .next()?
        .parse::<usize>()
        .ok()?;
    Some((line, column))
}

/// 本地结构统计（仅测试）：节点 / 容器 / 叶子类型 / 键 / 最大深度。
#[cfg(test)]
fn collect_stats(value: &serde_json::Value) -> Stats {
    use serde_json::Value;

    let mut stats = Stats::default();
    let mut stack: Vec<(&Value, usize)> = vec![(value, 1)];

    while let Some((node, depth)) = stack.pop() {
        stats.nodes += 1;
        stats.max_depth = stats.max_depth.max(depth);
        match node {
            Value::Object(map) => {
                stats.objects += 1;
                stats.keys += map.len();
                stack.extend(map.values().map(|child| (child, depth + 1)));
            }
            Value::Array(items) => {
                stats.arrays += 1;
                stack.extend(items.iter().map(|child| (child, depth + 1)));
            }
            Value::String(_) => stats.strings += 1,
            Value::Number(_) => stats.numbers += 1,
            Value::Bool(_) => stats.booleans += 1,
            Value::Null => stats.nulls += 1,
        }
    }

    stats
}

/// 标签栏：文档标签 + 关闭 + 新建。
fn tab_bar(view: &JsonFormatterView, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let mut bar = div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(2.))
        .h(px(32.))
        .px(px(8.))
        .border_b_1()
        .border_color(theme.border)
        .bg(theme.title_bar);
    for (index, tab) in view.tabs.iter().enumerate() {
        let active = index == view.active;
        bar = bar.child(
            div()
                .id(gpui::SharedString::from(format!("json-tab-{index}")))
                .flex()
                .items_center()
                .gap(px(4.))
                .h(px(26.))
                .px(px(8.))
                .rounded(px(5.))
                .border_1()
                .border_color(if active {
                    theme.border
                } else {
                    theme.title_bar
                })
                .bg(if active {
                    theme.background
                } else {
                    theme.title_bar
                })
                .text_size(px(12.))
                .text_color(if active {
                    theme.foreground
                } else {
                    theme.muted_foreground
                })
                .hover(move |style| style.bg(theme.secondary))
                .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.select_tab(index, window, cx);
                    }
                }))
                .child(tab.title.clone())
                .child(
                    div()
                        .id(gpui::SharedString::from(format!("json-tab-close-{index}")))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(16.))
                        .rounded(px(3.))
                        .hover(move |style| style.bg(theme.secondary))
                        .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                            cx.stop_propagation();
                            if let Some(view) = this.json_formatter_mut() {
                                view.close_tab(index, lang, window, cx);
                            }
                        }))
                        .child("×"),
                ),
        );
    }
    bar.child(
        div()
            .id("json-tab-add")
            .flex()
            .items_center()
            .justify_center()
            .size(px(24.))
            .rounded(px(4.))
            .text_size(px(14.))
            .text_color(theme.muted_foreground)
            .hover(move |style| style.bg(theme.secondary))
            .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.json_formatter_mut() {
                    view.add_tab(lang, window, cx);
                }
            }))
            .child("+"),
    )
    .into_any_element()
}

struct TreeRow {
    path: String,
    depth: usize,
    key: String,
    value: Option<String>,
    expandable: bool,
    expanded: bool,
}

/// 把 JSON 值展开成可见行（遵循折叠状态）。
fn collect_tree(
    value: &serde_json::Value,
    path: &str,
    key: &str,
    depth: usize,
    collapsed: &HashSet<String>,
    rows: &mut Vec<TreeRow>,
) {
    let expandable = matches!(
        value,
        serde_json::Value::Object(map) if !map.is_empty()
    ) || matches!(value, serde_json::Value::Array(list) if !list.is_empty());
    let expanded = expandable && !collapsed.contains(path);
    let preview = match value {
        serde_json::Value::Object(map) => Some(format!("{{{}}}", map.len())),
        serde_json::Value::Array(list) => Some(format!("[{}]", list.len())),
        serde_json::Value::String(text) => Some(format!("\"{text}\"")),
        serde_json::Value::Number(number) => Some(number.to_string()),
        serde_json::Value::Bool(flag) => Some(flag.to_string()),
        serde_json::Value::Null => Some("null".to_string()),
    };
    rows.push(TreeRow {
        path: path.to_string(),
        depth,
        key: key.to_string(),
        value: preview,
        expandable,
        expanded,
    });
    if !expanded {
        return;
    }
    match value {
        serde_json::Value::Object(map) => {
            for (child_key, child) in map {
                collect_tree(
                    child,
                    &format!("{path}.{child_key}"),
                    child_key,
                    depth + 1,
                    collapsed,
                    rows,
                );
            }
        }
        serde_json::Value::Array(list) => {
            for (index, child) in list.iter().enumerate() {
                collect_tree(
                    child,
                    &format!("{path}[{index}]"),
                    &format!("[{index}]"),
                    depth + 1,
                    collapsed,
                    rows,
                );
            }
        }
        _ => {}
    }
}

/// 树形视图：解析输出 JSON 并渲染可折叠行。
fn tree_body(
    output_text: &str,
    view: &JsonFormatterView,
    lang: Lang,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let parsed = serde_json::from_str::<serde_json::Value>(output_text);
    let Ok(value) = parsed else {
        return div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(12.))
            .text_color(theme.muted_foreground)
            .child(i18n::t(lang, "tools.json_formatter.empty_output"))
            .into_any_element();
    };
    let mut rows = Vec::new();
    collect_tree(&value, "$", "$", 0, &view.collapsed, &mut rows);

    let mut list = div()
        .id("json-tree")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .py(px(4.))
        .font_family(theme.mono_font_family.clone())
        .text_size(px(12.));
    for (index, row) in rows.iter().enumerate() {
        let path = row.path.clone();
        let mut line = div()
            .id(gpui::SharedString::from(format!("json-tree-row-{index}")))
            .flex()
            .items_center()
            .gap(px(4.))
            .h(px(22.))
            .pl(px(14.0_f32.mul_add(
                f32::from(u16::try_from(row.depth).unwrap_or(0)),
                8.,
            )))
            .pr(px(8.))
            .hover(move |style| style.bg(theme.secondary))
            .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.json_formatter_mut() {
                    if view.collapsed.contains(&path) {
                        view.collapsed.remove(&path);
                    } else {
                        view.collapsed.insert(path.clone());
                    }
                    cx.notify();
                }
            }));
        line = line.child(div().w(px(12.)).text_color(theme.muted_foreground).child(
            if row.expandable {
                if row.expanded { "▾" } else { "▸" }
            } else {
                " "
            },
        ));
        line = line.child(div().text_color(theme.primary).child(row.key.clone()));
        if let Some(value) = &row.value {
            line = line.child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(theme.muted_foreground)
                    .child(value.clone()),
            );
        }
        list = list.child(line);
    }
    list.into_any_element()
}

/// 查询视图内容：表达式输入条 + 只读结果编辑器。
fn query_body(view: &JsonFormatterView, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let result = if let Some(error) = view.query_error.as_ref() {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(config::error_banner(error, cx))
            .into_any_element()
    } else if !view.query_ran || view.query_result_text.trim().is_empty() {
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(12.))
            .text_color(theme.muted_foreground)
            .child(i18n::t(
                lang,
                "tools.json_formatter.jsonpath_expression_title",
            ))
            .into_any_element()
    } else {
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(
                Editor::new(&view.query_result)
                    .readonly(true)
                    .h_full()
                    .w_full(),
            )
            .into_any_element()
    };

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .w_full()
        .child(jsonpath_bar(view, lang, cx))
        .child(result)
        .into_any_element()
}

/// `JSONPath` 查询条：表达式输入 + 执行 + 结果数（Ctrl+Enter 在输入框内执行）。
fn jsonpath_bar(view: &JsonFormatterView, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let count = view.query_count.to_string();
    div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(6.))
        .h(px(34.))
        .px(px(10.))
        .border_b_1()
        .border_color(theme.border)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(Input::new(&view.jsonpath_input).small().w_full()),
        )
        .child(
            Button::new("json-jsonpath-run")
                .small()
                .primary()
                .label(i18n::t(lang, "tools.json_formatter.jsonpath_run"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.run_jsonpath(window, cx);
                    }
                })),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child(count),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn collect_stats_counts_nested_containers_and_leaf_types() {
        let stats = collect_stats(&json!({
            "a": { "b": [1, 2, { "c": true }] },
            "d": null,
        }));

        assert_eq!(stats.nodes, 8);
        assert_eq!(stats.objects, 3);
        assert_eq!(stats.arrays, 1);
        assert_eq!(stats.strings, 0);
        assert_eq!(stats.numbers, 2);
        assert_eq!(stats.booleans, 1);
        assert_eq!(stats.nulls, 1);
        assert_eq!(stats.keys, 4);
        assert_eq!(stats.max_depth, 5);
    }

    #[test]
    fn collect_stats_counts_arrays_and_depth() {
        let stats = collect_stats(&json!([1, [2, 3], []]));

        assert_eq!(stats.nodes, 6);
        assert_eq!(stats.objects, 0);
        assert_eq!(stats.arrays, 3);
        assert_eq!(stats.numbers, 3);
        assert_eq!(stats.keys, 0);
        assert_eq!(stats.max_depth, 3);
    }

    #[test]
    fn collect_stats_handles_top_level_scalars() {
        let number = collect_stats(&json!(42));
        assert_eq!(number.nodes, 1);
        assert_eq!(number.numbers, 1);
        assert_eq!(number.max_depth, 1);
        assert_eq!(number.objects, 0);
        assert_eq!(number.arrays, 0);

        let text = collect_stats(&json!("hello"));
        assert_eq!(text.nodes, 1);
        assert_eq!(text.strings, 1);
        assert_eq!(text.max_depth, 1);
    }

    #[test]
    fn collect_stats_handles_large_sample() {
        let sample = serde_json::Value::Array(
            (0..200)
                .map(|index| {
                    json!({
                        "index": index,
                        "name": format!("item-{index}"),
                        "ok": true,
                    })
                })
                .collect(),
        );

        let stats = collect_stats(&sample);

        assert_eq!(stats.nodes, 1 + 200 * 4);
        assert_eq!(stats.objects, 200);
        assert_eq!(stats.arrays, 1);
        assert_eq!(stats.strings, 200);
        assert_eq!(stats.numbers, 200);
        assert_eq!(stats.booleans, 200);
        assert_eq!(stats.keys, 600);
        assert_eq!(stats.max_depth, 3);
    }

    #[test]
    fn stats_from_extra_reads_core_shape() {
        let extra = json!({
            "stats": {
                "objects": 2,
                "arrays": 1,
                "keys": 3,
                "leaves": 4,
                "maxDepth": 3,
                "topLevelKeys": ["a", "b"],
            }
        });

        let stats = Stats::from_extra(&extra).expect("core stats shape should parse");
        assert_eq!(stats.nodes, 7);
        assert_eq!(stats.objects, 2);
        assert_eq!(stats.arrays, 1);
        assert_eq!(stats.keys, 3);
        assert_eq!(stats.max_depth, 3);
    }

    #[test]
    fn stats_from_extra_rejects_unknown_shape() {
        assert_eq!(Stats::from_extra(&json!({ "other": 1 })), None);
        assert_eq!(
            Stats::from_extra(&json!({ "stats": { "objects": 1 } })),
            None
        );
    }

    #[test]
    fn format_error_location_reads_serde_position() {
        assert_eq!(
            format_error_location("parse failed: expected value at line 3 column 7"),
            Some((3, 7))
        );
        assert_eq!(
            format_error_location("expected `,` or `}` at line 12 column 34"),
            Some((12, 34))
        );
    }

    #[test]
    fn format_error_location_ignores_messages_without_position() {
        assert_eq!(
            format_error_location("parse failed: EOF while parsing a value"),
            None
        );
        assert_eq!(format_error_location("line 3 without column"), None);
    }
}
