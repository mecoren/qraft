//! JSON 格式化器（GPUI 视图）：调用 `qraft-core` 的 `json_formatter`。
//!
//! 左右分栏：左输入、右只读输出；缩进 / 键排序 / 压缩在顶部配置栏，
//! 输出面板标题栏承载「格式化」「复制」动作，输出底部 26px 状态行展示
//! 结构统计与字节 / 耗时。后端 `serde_json` 错误消息自带行 / 列位置，
//! 原样展示在错误条中，并在状态行补充紧凑的 `L{line}:C{col}`。

// 视图分支用 `if let/else` 表达「错误 → 正常」两态更直观，
// `map_or_else` 会把两侧都强制闭包化。
#![allow(clippy::option_if_let_else)]


use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Editor, EditorState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectState};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, Disableable, IndexPath, Sizable};
use gpui::{
    AnyElement, App, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    Styled, Task, Window, div, px,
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

pub struct JsonFormatterView {
    indent: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    sort_keys: bool,
    minify: bool,
    input: gpui::Entity<EditorState>,
    output: gpui::Entity<EditorState>,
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
            EditorState::new(window, cx)
                .language("json")
                .line_number(true)
                .placeholder(i18n::t(lang, "tools.json_formatter.empty_output"))
        });
        Self {
            indent,
            sort_keys: false,
            minify: false,
            input,
            output,
            loading: false,
            error: None,
            error_location: None,
            stats: None,
            meta: None,
            task: None,
        }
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
        let text = self.input.read(cx).value().to_string();
        self.error = None;
        self.error_location = None;
        self.stats = None;
        self.meta = None;

        if text.trim().is_empty() {
            self.output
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

        let output = self.output.clone();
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
                        view.input
                            .update(cx, |state, cx| state.set_value("", window, cx));
                        view.output
                            .update(cx, |state, cx| state.set_value("", window, cx));
                        view.error = None;
                        view.error_location = None;
                        view.stats = None;
                        view.meta = None;
                    }
                    cx.notify();
                }))
                .into_any_element(),
        ];
        let input_text = self.input.read(cx).value().to_string();
        let output_text = self.output.read(cx).value().to_string();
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
                .child(Editor::new(&self.input).h_full().w_full())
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
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                }))
                .into_any_element(),
        ];

        let output_body = if let Some(error) = self.error.as_ref() {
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
                        .child(Editor::new(&self.output).readonly(true).h_full().w_full()),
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
