//! JSON 格式化器（GPUI 视图）：调用 `qraft-core` 的 `json_formatter`。
//!
//! 左右分栏：左输入、右只读输出；缩进 / 键排序 / 压缩在顶部配置栏，
//! 输出面板标题栏承载「格式化」「复制」动作，输出底部 26px 状态行展示
//! 结构统计与字节 / 耗时。后端 `serde_json` 错误消息自带行 / 列位置，
//! 原样展示在错误条中，并在状态行补充紧凑的 `L{line}:C{col}`。

// 视图分支用 `if let/else` 表达「错误 → 正常」两态更直观，
// `map_or_else` 会把两侧都强制闭包化。
#![allow(clippy::option_if_let_else)]


use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui::component::input::{Editor, EditorState, Input, InputState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::SelectState;
use jsonpath_rust::JsonPath as _;
use gpui::component::{ActiveTheme, Icon, IndexPath, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Task, Window, div, px,
};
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


/// 排序菜单分组：与 Tauri `SORT_MENU_GROUPS` 同构（组名 + 组内条目）。
/// 一组排序菜单：组标题键 + 组内条目（标签键、模式、是否降序）。
type SortGroup = (&'static str, &'static [(&'static str, json_ops::SortMode, bool)]);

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
    sort_keys: bool,
    minify: bool,
    tabs: Vec<JsonTab>,
    active: usize,
    next_tab_id: usize,
    tree_mode: bool,
    collapsed: std::collections::HashSet<String>,
    show_jsonpath: bool,
    jsonpath_input: gpui::Entity<InputState>,
    jsonpath_result: Option<Result<Vec<String>, String>>,
    loading: bool,
    error: Option<String>,
    error_location: Option<(usize, usize)>,
    stats: Option<Stats>,
    meta: Option<OutputMeta>,
    notice: Option<String>,
    repair_report: Option<String>,
    task: Option<Task<()>>,
}

impl JsonFormatterView {
    pub fn new(_lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let indent = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(INDENT_OPTIONS.to_vec()),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let input = cx.new(|cx| {
            let state = EditorState::new(window, cx)
                .language("json")
                .line_number(true);
            // 证据/开发覆盖：启动即填入 JSON 样本，便于截图核对高亮与行号。
            match std::env::var("QRAFT_GPUI_JSON_SAMPLE") {
                Ok(sample) => state.default_value(sample),
                Err(_) => state,
            }
        });
        let output = cx.new(|cx| {
            let state = EditorState::new(window, cx)
                .language("json")
                .line_number(true);
            match std::env::var("QRAFT_GPUI_JSON_OUTPUT_SAMPLE") {
                Ok(sample) => state.default_value(sample),
                Err(_) => state,
            }
        });
        let jsonpath_input = cx.new(|cx| {
            let state = InputState::new(window, cx).placeholder("$.store.book[*].title");
            match std::env::var("QRAFT_GPUI_JSON_PATH_QUERY") {
                Ok(query) => {
                    let mut state = state;
                    state.set_value(query, window, cx);
                    state
                }
                Err(_) => state,
            }
        });
        let mut view = Self {
            indent,
            sort_keys: false,
            minify: false,
            tabs: vec![JsonTab {
                title: "json-1".to_string(),
                input,
                output,
            }],
            active: 0,
            next_tab_id: 2,
            tree_mode: std::env::var("QRAFT_GPUI_JSON_TREE").is_ok(),
            collapsed: std::collections::HashSet::new(),
            show_jsonpath: std::env::var("QRAFT_GPUI_JSON_PATH").is_ok(),
            jsonpath_input,
            jsonpath_result: None,
            loading: false,
            error: None,
            error_location: None,
            stats: None,
            meta: None,
            notice: None,
            repair_report: None,
            task: None,
        };
        if std::env::var("QRAFT_GPUI_JSON_PATH_RUN").is_ok() {
            view.compute_jsonpath(cx);
        }
        view
    }

    fn active_tab(&self) -> &JsonTab {
        &self.tabs[self.active.min(self.tabs.len().saturating_sub(1))]
    }

    fn input(&self) -> &gpui::Entity<EditorState> {
        &self.active_tab().input
    }

    fn output(&self) -> &gpui::Entity<EditorState> {
        &self.active_tab().output
    }

    /// 新建标签页（空文档，标题按创建序号递增）。
    pub fn add_tab(&mut self, _lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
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
        let title = format!("json-{}", self.next_tab_id);
        self.next_tab_id += 1;
        self.tabs.push(JsonTab {
            title,
            input,
            output,
        });
        self.active = self.tabs.len() - 1;
        self.error = None;
        self.error_location = None;
        self.stats = None;
        self.meta = None;
        cx.notify();
    }

    /// 关闭标签页；至少保留一个空标签。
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
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.add_tab(lang, window, cx);
            return;
        }
        self.active = self.active.min(self.tabs.len() - 1);
        self.error = None;
        self.error_location = None;
        self.stats = None;
        self.meta = None;
        cx.notify();
    }

    pub fn select_tab(&mut self, index: usize, cx: &mut Context<ToolView>) {
        if index < self.tabs.len() {
            self.active = index;
            self.error = None;
            self.error_location = None;
            self.stats = None;
            self.meta = None;
            cx.notify();
        }
    }

    /// 运行一次格式化，可临时覆盖压缩/排序开关（工具栏动作）。
    pub fn format_with(
        &mut self,
        minify: bool,
        sort_keys: bool,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.minify = minify;
        self.sort_keys = sort_keys;
        self.format(window, cx);
    }

    fn toggle_tree(&mut self, cx: &mut Context<ToolView>) {
        self.tree_mode = !self.tree_mode;
        cx.notify();
    }

    fn toggle_jsonpath(&mut self, cx: &mut Context<ToolView>) {
        self.show_jsonpath = !self.show_jsonpath;
        if !self.show_jsonpath {
            self.jsonpath_result = None;
        }
        cx.notify();
    }

    /// 用 jsonpath-rust 在当前输出（为空时用输入）上执行查询。
    pub fn run_jsonpath(&mut self, _window: &mut Window, cx: &mut Context<ToolView>) {
        self.compute_jsonpath(cx);
        cx.notify();
    }

    fn compute_jsonpath(&mut self, cx: &gpui::App) {
        let expression = self.jsonpath_input.read(cx).value().to_string();
        let output = self.output().read(cx).value().to_string();
        let input = self.input().read(cx).value().to_string();
        let source = if output.trim().is_empty() {
            input
        } else {
            output
        };
        if expression.trim().is_empty() {
            self.jsonpath_result = Some(Ok(Vec::new()));
            return;
        }
        let value = match serde_json::from_str::<serde_json::Value>(&source) {
            Ok(value) => value,
            Err(error) => {
                self.jsonpath_result = Some(Err(i18n::t_with(
                    i18n::current(),
                    "tools.json_formatter.jsonpath_parse_failed",
                    &[("message", &error.to_string())],
                )));
                return;
            }
        };
        match value.query(&expression) {
            Ok(found) => {
                let results = found
                    .into_iter()
                    .map(|item| {
                        serde_json::to_string_pretty(item)
                            .unwrap_or_else(|_| item.to_string())
                    })
                    .collect();
                self.jsonpath_result = Some(Ok(results));
            }
            Err(error) => {
                self.jsonpath_result = Some(Err(i18n::t_with(
                    i18n::current(),
                    "tools.json_formatter.jsonpath_expression_error",
                    &[("message", &error.to_string())],
                )));
            }
        }
    }

    /// 输入清空。
    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.input()
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.output()
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.error = None;
        self.error_location = None;
        self.stats = None;
        self.meta = None;
        self.notice = None;
        cx.notify();
    }

    /// 当前缩进参数：(空格数, 是否使用 Tab)。后端在 `use_tabs` 时忽略空格数。
    fn indent_value(&self, cx: &App) -> (u32, bool) {
        match self.indent.read(cx).selected_value().copied() {
            Some("4") => (4, false),
            Some("8") => (8, false),
            Some("Tab") => (2, true),
            _ => (2, false),
        }
    }

    /// 执行格式化；空输入清空输出，后端错误原样进入错误条。
    pub fn format(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        if self.loading {
            return;
        }
        let text = self.input().read(cx).value().to_string();
        self.error = None;
        self.error_location = None;
        self.stats = None;
        self.meta = None;
        self.notice = None;

        if text.trim().is_empty() {
            self.output()
                .update(cx, |state, cx| state.set_value("", window, cx));
            cx.notify();
            return;
        }

        let Some(service) = ToolService::global() else {
            let prefix = i18n::t(i18n::current(), "tools.json_formatter.format_failed");
            self.error = Some(format!("{prefix}工具执行服务初始化失败"));
            cx.notify();
            return;
        };

        let (indent, use_tabs) = self.indent_value(cx);
        let params = [
            ("indent".to_string(), json!(indent)),
            ("use_tabs".to_string(), json!(use_tabs)),
            ("sort_keys".to_string(), json!(self.sort_keys)),
            ("minify".to_string(), json!(self.minify)),
        ]
        .into_iter()
        .collect();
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
                        output.update(cx, |state, cx| state.set_value(&text, window, cx));
                        view.meta = meta;
                        view.stats = extra.as_ref().and_then(Stats::from_extra);
                        view.error = None;
                        view.error_location = None;
                    }
                    Err(error) => {
                        output.update(cx, |state, cx| state.set_value("", window, cx));
                        view.stats = None;
                        view.meta = None;
                        let message = error.to_string();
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

    /// 转义 / 去除转义 / 展开嵌套都会直接改写输出框；统一清理上一轮结果。
    fn write_output(&mut self, text: &str, window: &mut Window, cx: &mut Context<ToolView>) {
        let output = self.output().clone();
        output.update(cx, |state, cx| state.set_value(text, window, cx));
        self.error = None;
        self.error_location = None;
        self.stats = None;
        self.meta = None;
        self.notice = None;
        cx.notify();
    }

    /// 转义：输入原样保留，`JSON.stringify` 结果写入输出框。
    fn escape(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input().read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        let escaped = json_ops::escape_json_string(&text);
        self.write_output(&escaped, window, cx);
    }

    /// 去除转义：解析失败时把错误文本写入输出框（与 Tauri 一致，不打断输入）。
    fn unescape(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input().read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        match json_ops::unescape_json_string(&text) {
            Ok(raw) => self.write_output(&raw, window, cx),
            Err(error) => {
                let prefix = i18n::t(lang, "tools.json_formatter.unescape_failed");
                self.write_output(&format!("{prefix}{error}"), window, cx);
            }
        }
    }

    /// 展开嵌套：字符串叶子里的 JSON 文本展开后写回输入，再触发一次格式化。
    fn expand_nested(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input().read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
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
        let (indent, _) = self.indent_value(cx);
        let pretty = match &expanded {
            serde_json::Value::Object(_) | serde_json::Value::Array(_) => {
                let pad = " ".repeat(usize::try_from(indent).unwrap_or(2));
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
        let value = match json_ops::parse_smart(&text) {
            Ok(value) => value,
            Err(error) => {
                let prefix = i18n::t(lang, "tools.json_formatter.sort_failed");
                self.write_output(&format!("{prefix}{error}"), window, cx);
                return;
            }
        };
        let sorted = json_ops::sort_json_keys_by(&value, mode, descending);
        let (indent, use_tabs) = self.indent_value(cx);
        let pad = if use_tabs {
            String::from("\t")
        } else {
            " ".repeat(usize::try_from(indent).unwrap_or(2))
        };
        let pretty = match serde_json::to_string_pretty(&sorted) {
            Ok(pretty) => pad_json(&pretty, &pad),
            Err(_) => return,
        };
        self.write_output(&pretty, window, cx);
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
        let (indent, use_tabs) = self.indent_value(cx);
        let pad = if use_tabs {
            String::from("\t")
        } else {
            " ".repeat(usize::try_from(indent).unwrap_or(2))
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
        let value = match json_ops::parse_smart(&text) {
            Ok(value) => value,
            Err(error) => {
                let prefix = i18n::t_with(
                    lang,
                    "tools.json_formatter.convert_format_failed",
                    &[("format", &format_label(lang, format))],
                );
                self.write_output(&format!("{prefix}{error}"), window, cx);
                return;
            }
        };
        match json_formats::convert(&value, format) {
            Ok(output) => self.write_output(&output, window, cx),
            Err(key) => self.write_output(i18n::t(lang, &key), window, cx),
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
        let label = entity_language_label(lang, language);
        let value = match json_ops::parse_smart(&text) {
            Ok(value) => value,
            Err(error) => {
                let prefix = i18n::t_with(
                    lang,
                    "tools.json_formatter.convert_failed",
                    &[("language", &label)],
                );
                self.write_output(&format!("{prefix}{error}"), window, cx);
                return;
            }
        };
        let output = json_entity::generate_entity_code(&value, language, "Root", lang);
        self.write_output(&output, window, cx);
    }

    /// 转换为：实体类与数据格式下拉菜单。
    fn convert_menu(lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let entity = cx.entity();
        Button::new("json-convert")
            .ghost()
            .compact()
            .h(px(26.))
            .px(px(6.))
            .text_size(px(12.))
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
    fn sort_menu(lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let entity = cx.entity();
        Button::new("json-sort")
            .ghost()
            .compact()
            .h(px(26.))
            .px(px(6.))
            .text_size(px(12.))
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
    fn timestamp_menu(lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let entity = cx.entity();
        Button::new("json-timestamp")
            .ghost()
            .compact()
            .h(px(26.))
            .px(px(6.))
            .text_size(px(12.))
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
        let (tab_size, _) = self.indent_value(cx);
        let tab_size = usize::try_from(tab_size).unwrap_or(2);
        let eol = |text: &str| if text.contains("\r\n") { "CRLF" } else { "LF" };

        let mut input_actions = vec![
            config::header_action(
                "json-format",
                format_label,
                Some("wand-sparkles"),
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.format(window, cx);
                    }
                }),
            ),
            config::header_action(
                "json-repair",
                i18n::t(lang, "tools.json_formatter.repair"),
                Some("wrench"),
                cx,
                cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.repair(lang, window, cx);
                    }
                }),
            ),
            config::header_action(
                "json-minify",
                i18n::t(lang, "tools.json_formatter.minify"),
                Some("minimize-2"),
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.format_with(true, view.sort_keys, window, cx);
                    }
                }),
            ),
            config::header_action(
                "json-escape",
                i18n::t(lang, "tools.json_formatter.escape"),
                Some("quote"),
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.escape(window, cx);
                    }
                }),
            ),
            config::header_action(
                "json-unescape",
                i18n::t(lang, "tools.json_formatter.unescape"),
                Some("remove-formatting"),
                cx,
                cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.unescape(lang, window, cx);
                    }
                }),
            ),
        ];
        if json_ops::looks_like_escaped_json(&input_text) {
            input_actions.push(config::header_action(
                "json-escaped-hint",
                i18n::t(lang, "tools.json_formatter.escaped_hint"),
                Some("zap"),
                cx,
                cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.unescape(lang, window, cx);
                    }
                }),
            ));
        }
        input_actions.push(config::header_action(
            "json-expand-nested",
            i18n::t(lang, "tools.json_formatter.expand_nested"),
            Some("chevrons-up-down"),
            cx,
            cx.listener(move |this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.json_formatter_mut() {
                    view.expand_nested(lang, window, cx);
                }
            }),
        ));
        input_actions.push(Self::sort_menu(lang, cx));
        input_actions.push(Self::convert_menu(lang, cx));
        input_actions.push(Self::timestamp_menu(lang, cx));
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
        let input_pane = config::editor_pane(
            i18n::t(lang, "tools.json_formatter.input_title").to_string(),
            input_actions,
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .flex_col()
                .child(div().flex_1().min_h_0().child(Editor::new(self.input()).h_full().w_full()))
                .children(self.repair_report.as_ref().map(|report| {
                    repair_report_bar(report, cx)
                }))
                .into_any_element(),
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

        let mut output_actions = Vec::new();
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

        let output_body = if self.show_jsonpath {
            jsonpath_body(self, lang, cx)
        } else if self.tree_mode && self.error.is_none() {
            tree_body(&output_text, self, lang, cx)
        } else if let Some(error) = self.error.as_ref() {
            let mut body = div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(config::error_banner(error, cx));
            let diagnostic = json_repair::locate_json_error(&input_text);
            let location = diagnostic.as_ref().map_or(self.error_location, |diagnostic| {
                Some((diagnostic.line as usize, diagnostic.column as usize))
            });
            if let Some((line, column)) = location {
                let mut label = format!("L{line}:C{column}");
                if let Some(diagnostic) = diagnostic.as_ref() {
                    let key = format!("tools.json_formatter.diag_{}", diagnostic.kind.key());
                    label.push_str(" · ");
                    label.push_str(i18n::t(lang, &key));
                }
                body = body.child(
                    div()
                        .flex_shrink_0()
                        .border_t_1()
                        .border_color(theme.border)
                        .px(px(8.))
                        .py(px(2.))
                        .text_size(px(10.))
                        .text_color(theme.muted_foreground)
                        .child(label),
                );
            }
            body.into_any_element()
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
        let output_pane = config::editor_pane(
            i18n::t(lang, "tools.json_formatter.output_title").to_string(),
            output_actions,
            output_body,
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
            window.viewport_size().width.as_f32(),
            input_pane,
            output_pane,
        );

        div()
            .id("json-formatter")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(tab_bar(self, lang, cx))
            .children(
                self.notice
                    .as_ref()
                    .map(|notice| notice_bar(notice, cx)),
            )
            .when(self.show_jsonpath, |this| {
                this.child(jsonpath_bar(self, lang, cx))
            })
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

/// 输入框下方的轻提示条（展开结果 / 智能解析失败等），不占用标题栏。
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

/// 「转换为」菜单与错误前缀使用的格式名（URL 参数走 i18n，其余为字面量）。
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
fn tab_bar(
    view: &JsonFormatterView,
    lang: Lang,
    cx: &Context<ToolView>,
) -> AnyElement {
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
                .border_color(if active { theme.border } else { theme.title_bar })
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
                .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.select_tab(index, cx);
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
    collapsed: &std::collections::HashSet<String>,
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
            .pl(px(14.0_f32.mul_add(f32::from(u16::try_from(row.depth).unwrap_or(0)), 8.)))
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
        line = line.child(
            div()
                .w(px(12.))
                .text_color(theme.muted_foreground)
                .child(if row.expandable {
                    if row.expanded { "▾" } else { "▸" }
                } else {
                    " "
                }),
        );
        line = line.child(
            div()
                .text_color(theme.primary)
                .child(row.key.clone()),
        );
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

/// `JSONPath` 查询条：表达式输入 + 执行 + 结果数。
fn jsonpath_bar(
    view: &JsonFormatterView,
    lang: Lang,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let count = view.jsonpath_result.as_ref().map_or(0, |result| {
        result.as_ref().map_or(0, Vec::len)
    });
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
                .child(format!("{count}")),
        )
        .into_any_element()
}

/// `JSONPath` 结果面板：错误条或逐条结果。
fn jsonpath_body(
    view: &JsonFormatterView,
    lang: Lang,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let Some(result) = view.jsonpath_result.as_ref() else {
        return div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(12.))
            .text_color(theme.muted_foreground)
            .child(i18n::t(lang, "tools.json_formatter.jsonpath_expression_title"))
            .into_any_element();
    };
    match result {
        Err(error) => div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(config::error_banner(error, cx))
            .into_any_element(),
        Ok(items) if items.is_empty() => div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(12.))
            .text_color(theme.muted_foreground)
            .child(i18n::t(lang, "tools.json_formatter.empty_output"))
            .into_any_element(),
        Ok(items) => {
            let mut list = div()
                .id("json-jsonpath-results")
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .p(px(8.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .font_family(theme.mono_font_family.clone())
                .text_size(px(12.));
            for (index, item) in items.iter().enumerate() {
                list = list.child(
                    div()
                        .id(gpui::SharedString::from(format!("jsonpath-result-{index}")))
                        .p(px(8.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.background)
                        .text_color(theme.foreground)
                        .child(item.clone()),
                );
            }
            list.into_any_element()
        }
    }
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

