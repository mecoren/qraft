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
use gpui::component::input::{Editor, EditorState, Input, InputState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectState};
use gpui::component::switch::Switch;
use jsonpath_rust::JsonPath as _;
use gpui::component::{ActiveTheme, Disableable, IndexPath, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Task, Window, div, px,
};
use qraft_core::OutputMeta;
use serde_json::json;

use crate::i18n::{self, Lang};
use crate::service::tools::{ToolService, input_text};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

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
    task: Option<Task<()>>,
}

impl JsonFormatterView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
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
                .line_number(true)
                .placeholder(i18n::t(lang, "tools.json_formatter.input_title"));
            // 证据/开发覆盖：启动即填入 JSON 样本，便于截图核对高亮与行号。
            match std::env::var("QRAFT_GPUI_JSON_SAMPLE") {
                Ok(sample) => state.default_value(sample),
                Err(_) => state,
            }
        });
        let output = cx.new(|cx| {
            let state = EditorState::new(window, cx)
                .language("json")
                .line_number(true)
                .placeholder(i18n::t(lang, "tools.json_formatter.empty_output"));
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
    pub fn add_tab(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        let input = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("json")
                .line_number(true)
                .placeholder(i18n::t(lang, "tools.json_formatter.input_title"))
        });
        let output = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("json")
                .line_number(true)
                .placeholder(i18n::t(lang, "tools.json_formatter.empty_output"))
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
                    Lang::ZhCn,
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
                    Lang::ZhCn,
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

        if text.trim().is_empty() {
            self.output()
                .update(cx, |state, cx| state.set_value("", window, cx));
            cx.notify();
            return;
        }

        let Some(service) = ToolService::global() else {
            let prefix = i18n::t(Lang::ZhCn, "tools.json_formatter.format_failed");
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

    /// 输出面板底部 26px 状态行：结构统计 + 输入/输出字节 + 耗时。
    fn footer(&self, lang: Lang, cx: &App) -> Option<AnyElement> {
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
                .flex()
                .items_center()
                .h(px(26.))
                .w_full()
                .overflow_hidden()
                .border_t_1()
                .border_color(theme.border)
                .px(px(8.))
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child(div().truncate().child(parts.join(" · ")))
                .into_any_element(),
        )
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.json_formatter.indent"),
                None,
                Select::new(&self.indent)
                    .small()
                    .w(px(120.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.json_formatter.sort"),
                None,
                Switch::new("json-sort-keys")
                    .checked(self.sort_keys)
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.json_formatter_mut() {
                            view.sort_keys = *checked;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.json_formatter.minify"),
                None,
                Switch::new("json-minify")
                    .checked(self.minify)
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.json_formatter_mut() {
                            view.minify = *checked;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ),
        ];

        let input_actions = vec![
            Button::new("json-clear")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.json_formatter.clear"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.clear(window, cx);
                    }
                    cx.notify();
                }))
                .into_any_element(),
        ];
        let input_text = self.input().read(cx).value().to_string();
        let output_text = self.output().read(cx).value().to_string();
        let (tab_size, _) = self.indent_value(cx);
        let tab_size = usize::try_from(tab_size).unwrap_or(2);
        let eol = |text: &str| if text.contains("\r\n") { "CRLF" } else { "LF" };
        let input_pane = config::editor_pane(
            i18n::t(lang, "tools.json_formatter.input_title").to_string(),
            input_actions,
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(Editor::new(self.input()).h_full().w_full())
                .into_any_element(),
            config::editor_status(&input_text, tab_size, eol(&input_text), cx),
            cx,
        );

        let format_label = if self.loading {
            i18n::t(lang, "tools.json_formatter.formatting")
        } else {
            i18n::t(lang, "tools.json_formatter.format")
        };
        let output_actions = vec![
            Button::new("json-format")
                .small()
                .primary()
                .label(format_label)
                .disabled(self.loading)
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.format(window, cx);
                    }
                }))
                .into_any_element(),
            Button::new("json-copy")
                .small()
                .ghost()
                .label(i18n::t(lang, "chrome.copy"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        let value = view.output().read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                }))
                .into_any_element(),
        ];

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
            if let Some((line, column)) = self.error_location {
                body = body.child(
                    div()
                        .flex_shrink_0()
                        .border_t_1()
                        .border_color(theme.border)
                        .px(px(8.))
                        .py(px(2.))
                        .text_size(px(10.))
                        .text_color(theme.muted_foreground)
                        .child(format!("L{line}:C{column}")),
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
                .children(self.footer(lang, cx))
                .into_any_element()
        };
        let output_pane = config::editor_pane(
            i18n::t(lang, "tools.json_formatter.output_title").to_string(),
            output_actions,
            output_body,
            config::editor_status(&output_text, tab_size, eol(&output_text), cx),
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
            .child(toolbar(self, lang, cx))
            .when(self.show_jsonpath, |this| {
                this.child(jsonpath_bar(self, lang, cx))
            })
            .child(config::config_section(
                i18n::t(lang, "tools.json_formatter.config_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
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

/// 工具栏：格式化 / 压缩 / 排序 / 树形 / 清空 / 复制。
fn toolbar(
    view: &JsonFormatterView,
    lang: Lang,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let mut bar = div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(4.))
        .h(px(32.))
        .px(px(10.))
        .border_b_1()
        .border_color(theme.border)
        .child(
            Button::new("json-toolbar-format")
                .small()
                .primary()
                .label(i18n::t(lang, "tools.json_formatter.format"))
                .disabled(view.loading)
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.format(window, cx);
                    }
                })),
        )
        .child(
            Button::new("json-toolbar-minify")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.json_formatter.minify"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.format_with(true, view.sort_keys, window, cx);
                    }
                })),
        )
        .child(
            Button::new("json-toolbar-sort")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.json_formatter.sort"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.format_with(view.minify, true, window, cx);
                    }
                })),
        )
        .child(div().flex_1())
        .child(
            Button::new("json-toolbar-jsonpath")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.json_formatter.jsonpath_view_label"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.toggle_jsonpath(cx);
                    }
                })),
        )
        .child(
            Button::new("json-toolbar-tree")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.json_formatter.tree_view_label"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.toggle_tree(cx);
                    }
                })),
        )
        .child(
            Button::new("json-toolbar-clear")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.json_formatter.clear"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_formatter_mut() {
                        view.clear(window, cx);
                    }
                })),
        );
    if view.tree_mode {
        bar = bar.bg(theme.primary.opacity(0.04));
    }
    bar.into_any_element()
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

