//! 正则测试（M5）：调用 `qraft-core` 的 `regex_tester`，展示匹配、区间与捕获组。
//!
//! 后端 `extra.matches[].index` 是字节偏移，因此行内区间按字节展示，区间
//! 宽度取匹配文本的字节长度。`regex_tester` 工具只做匹配、不做替换，GPUI
//! 侧也不额外引入 `regex` 依赖，故本视图不提供替换页签。

// gpui 事件处理器统一使用 `&mut Context` 签名（与仓库现有工具一致），
// 即便个别分支只读；视图分支用 `if let/else` 表达错误/正常两态更直观。
#![allow(clippy::needless_pass_by_ref_mut, clippy::option_if_let_else)]


use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use gpui::component::input::{
    Editor, EditorState, FoldRange, HighlightStyleResolver, Input, InputEdit, InputEvent,
    InputHighlighter, InputState, Rope,
};
use gpui::component::tooltip::Tooltip;
use gpui::component::{ActiveTheme, Icon, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Context, HighlightStyle, InteractiveElement,
    IntoElement, ParentElement, StatefulInteractiveElement, Styled, Subscription, Task, Window,
    div, px,
};
use regex::RegexBuilder;
use serde_json::Value;

use crate::i18n::{self, Lang};
use crate::service::tools::{ToolService, input_text};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 正则标志位；与后端 `flags` 参数一一对应（g/u 由引擎语义固定，不暴露）。
#[allow(clippy::struct_excessive_bools)] // 四个正交开关
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct FlagSet {
    ignore_case: bool,
    multi_line: bool,
    dot_matches_new_line: bool,
    ignore_whitespace: bool,
}

impl FlagSet {
    /// 按 `i`、`m`、`s`、`x` 的固定顺序拼出后端 flags 字符串。
    fn as_string(self) -> String {
        let mut flags = String::with_capacity(4);
        if self.ignore_case {
            flags.push('i');
        }
        if self.multi_line {
            flags.push('m');
        }
        if self.dot_matches_new_line {
            flags.push('s');
        }
        if self.ignore_whitespace {
            flags.push('x');
        }
        flags
    }
}

/// 标志位种类：统一驱动开关状态、i18n 文案与 `FlagSet` 读写。
#[derive(Debug, Clone, Copy)]
enum FlagKind {
    IgnoreCase,
    MultiLine,
    DotAll,
    IgnoreWhitespace,
}

impl FlagKind {
    const ALL: [Self; 4] = [
        Self::IgnoreCase,
        Self::MultiLine,
        Self::DotAll,
        Self::IgnoreWhitespace,
    ];

    const fn element_id(self) -> &'static str {
        match self {
            Self::IgnoreCase => "regex-flag-i",
            Self::MultiLine => "regex-flag-m",
            Self::DotAll => "regex-flag-s",
            Self::IgnoreWhitespace => "regex-flag-x",
        }
    }

    const fn label_key(self) -> &'static str {
        match self {
            Self::IgnoreCase => "tools.regex_tester.flag_i",
            Self::MultiLine => "tools.regex_tester.flag_m",
            Self::DotAll => "tools.regex_tester.flag_s",
            Self::IgnoreWhitespace => "tools.regex_tester.flag_x",
        }
    }

    /// 输入栏里字符按钮展示的短标志，与后端 flags 字符一致。
    const fn flag_char(self) -> &'static str {
        match self {
            Self::IgnoreCase => "i",
            Self::MultiLine => "m",
            Self::DotAll => "s",
            Self::IgnoreWhitespace => "x",
        }
    }

    const fn get(self, flags: FlagSet) -> bool {
        match self {
            Self::IgnoreCase => flags.ignore_case,
            Self::MultiLine => flags.multi_line,
            Self::DotAll => flags.dot_matches_new_line,
            Self::IgnoreWhitespace => flags.ignore_whitespace,
        }
    }

    const fn set(self, flags: &mut FlagSet, value: bool) {
        match self {
            Self::IgnoreCase => flags.ignore_case = value,
            Self::MultiLine => flags.multi_line = value,
            Self::DotAll => flags.dot_matches_new_line = value,
            Self::IgnoreWhitespace => flags.ignore_whitespace = value,
        }
    }
}

/// 一条匹配结果（后端 `extra.matches` 的界面投影）。
#[derive(Debug, Clone, PartialEq, Eq)]
struct MatchRow {
    /// 匹配起点，字节偏移。
    index: usize,
    text: String,
    /// 编号捕获组；未参与本次匹配的组为 `None`。
    groups: Vec<Option<String>>,
}

/// 一次执行解析出的匹配结果。
#[derive(Debug, Default, PartialEq, Eq)]
struct MatchResult {
    match_count: u64,
    matches: Vec<MatchRow>,
}

/// 把后端 `extra` 的 `matches` 数组映射为界面行；结构不符的条目跳过。
fn parse_match_rows(extra: &Value) -> Vec<MatchRow> {
    let Some(items) = extra.get("matches").and_then(Value::as_array) else {
        return Vec::new();
    };

    items
        .iter()
        .filter_map(|item| {
            let index = usize::try_from(item.get("index")?.as_u64()?).ok()?;
            let text = item.get("match")?.as_str()?.to_string();
            let groups =
                item.get("groups")
                    .and_then(Value::as_array)
                    .map_or_else(Vec::new, |groups| {
                        groups
                            .iter()
                            .map(|group| group.as_str().map(str::to_string))
                            .collect()
                    });
            Some(MatchRow {
                index,
                text,
                groups,
            })
        })
        .collect()
}

/// 解析后端 `extra`；`match_count` 缺失时回退到实际行数。
fn parse_match_result(extra: &Value) -> MatchResult {
    let matches = parse_match_rows(extra);
    let match_count = extra
        .get("match_count")
        .and_then(Value::as_u64)
        .unwrap_or_else(|| u64::try_from(matches.len()).unwrap_or(u64::MAX));
    MatchResult {
        match_count,
        matches,
    }
}

/// 工具模式：匹配或替换。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RegexMode {
    Match,
    Replace,
}

/// 正则测试工具视图。
pub struct RegexTesterView {
    pattern: gpui::Entity<InputState>,
    text: gpui::Entity<EditorState>,
    mode: RegexMode,
    replacement: gpui::Entity<InputState>,
    replace_output: gpui::Entity<EditorState>,
    replace_count: usize,
    replace_error: Option<String>,
    flags: FlagSet,
    matches: Vec<MatchRow>,
    match_count: u64,
    has_result: bool,
    error: Option<String>,
    /// 最近一次匹配耗时（后端 `meta.duration_ms`），供状态徽标展示。
    run_ms: Option<u64>,
    /// 当前悬停的匹配行下标；对应编辑器里的高亮区间。
    hovered: Option<usize>,
    task: Option<Task<()>>,
    debounce: Option<Task<()>>,
    window_handle: AnyWindowHandle,
    subs: Vec<Subscription>,
}

impl RegexTesterView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let pattern = cx.new(|cx| {
            let mut state =
                InputState::new(window, cx)
                    .placeholder(i18n::t(lang, "tools.regex_tester.pattern_placeholder"));
            if let Ok(value) = std::env::var("QRAFT_GPUI_REGEX_PATTERN") {
                state.set_value(value, window, cx);
            }
            state
        });
        let text = cx.new(|cx| {
            let state = EditorState::new(window, cx).line_number(true).language("text")
                .placeholder(i18n::t(lang, "tools.regex_tester.text_placeholder"));
            match std::env::var("QRAFT_GPUI_REGEX_TEXT") {
                Ok(sample) => state.default_value(sample),
                Err(_) => state,
            }
        });
        let replacement = cx.new(|cx| {
            let mut state = InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.regex_tester.substitution_placeholder"));
            if let Ok(value) = std::env::var("QRAFT_GPUI_REGEX_REPLACE") {
                state.set_value(value, window, cx);
            }
            state
        });
        let replace_output = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true).language("text")
                .placeholder(i18n::t(lang, "tools.regex_tester.substitution_result"))
        });

        let mut view = Self {
            pattern,
            text,
            mode: match std::env::var("QRAFT_GPUI_REGEX_MODE").as_deref() {
                Ok("replace") => RegexMode::Replace,
                _ => RegexMode::Match,
            },
            replacement,
            replace_output,
            replace_count: 0,
            replace_error: None,
            flags: FlagSet::default(),
            matches: Vec::new(),
            match_count: 0,
            has_result: false,
            error: None,
            run_ms: None,
            hovered: None,
            task: None,
            debounce: None,
            window_handle: window.window_handle(),
            subs: Vec::new(),
        };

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
        view.subs = vec![pattern_sub, text_sub, replacement_sub];

        if view.mode == RegexMode::Replace && std::env::var("QRAFT_GPUI_REGEX_RUN").is_ok() {
            view.run_replace(lang, window, cx);
        } else if !view.pattern.read(cx).value().is_empty() {
            // 与 Tauri 一致：进入页面时若已有正则在手，立刻给出实时结果。
            view.run(lang, window, cx);
        }
        view
    }

    /// 输入变化后的防抖执行；匹配页与替换页共用 200ms，避免逐键执行。
    fn schedule_run(&mut self, lang: Lang, cx: &mut Context<ToolView>) {
        self.debounce = None;
        let handle = self.window_handle;
        self.debounce = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(200))
                .await;
            let _ = handle.update(cx, |_, window, app| {
                let _ = this.update(app, |this: &mut ToolView, cx| {
                    let Some(view) = this.regex_mut() else {
                        return;
                    };
                    if view.mode == RegexMode::Replace {
                        view.run_replace(lang, window, cx);
                    } else {
                        view.run(lang, window, cx);
                    }
                });
            });
        }));
    }

    /// 读取当前输入并异步执行后端 `regex_tester`。
    pub fn run(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        let pattern = self.pattern.read(cx).value().to_string();
        let text = self.text.read(cx).value().to_string();
        self.error = None;

        if pattern.is_empty() {
            self.matches.clear();
            self.match_count = 0;
            self.has_result = false;
            self.hovered = None;
            self.run_ms = None;
            self.install_highlight(cx);
            cx.notify();
            return;
        }

        let Some(service) = ToolService::global() else {
            self.error = Some(i18n::t(lang, "tools.regex_tester.ipc_error").to_string());
            cx.notify();
            return;
        };

        let mut params = HashMap::new();
        params.insert("pattern".to_string(), Value::String(pattern));
        params.insert("flags".to_string(), Value::String(self.flags.as_string()));
        let input = input_text(text, params);

        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = service.execute("regex_tester", input).await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.regex_mut() else {
                    return;
                };
                view.task = None;
                view.has_result = true;
                view.hovered = None;
                match result {
                    Ok(output) => {
                        view.run_ms = output.meta.as_ref().map(|meta| meta.duration_ms);
                        let parsed = parse_match_result(&output.extra.unwrap_or_default());
                        view.match_count = parsed.match_count;
                        view.matches = parsed.matches;
                        view.error = None;
                    }
                    Err(error) => {
                        view.run_ms = None;
                        view.match_count = 0;
                        view.matches.clear();
                        view.error = Some(format!(
                            "{}: {error}",
                            i18n::t(lang, "tools.regex_tester.compile_error_short")
                        ));
                    }
                }
                view.install_highlight(cx);
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn set_mode(&mut self, mode: RegexMode, lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        self.mode = mode;
        if mode == RegexMode::Replace {
            self.run_replace(lang, window, cx);
        } else {
            self.run(lang, window, cx);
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
    ///
    /// `EditorState` 的语法高亮以「工厂」形式注入，替换工厂即触发重新分词；
    /// 匹配文本工具没有语法着色，全部区间都落在自定义高亮器里。
    fn install_highlight(&self, cx: &mut Context<ToolView>) {
        let spans: Vec<(usize, usize)> = self
            .matches
            .iter()
            .map(|row| (row.index, row.index + row.text.len()))
            .collect();
        let active = self
            .hovered
            .and_then(|index| self.matches.get(index))
            .map(|row| (row.index, row.index + row.text.len()));
        let theme = cx.theme();
        let base = theme.primary.opacity(0.18);
        let active_color = theme.primary.opacity(0.38);
        self.text.update(cx, |state, cx| {
            state.set_highlighter_factory(
                Rc::new(move |_language| {
                    Some(Box::new(MatchHighlighter {
                        spans: spans.clone(),
                        active,
                        color: base,
                        active_color,
                    }) as Box<dyn InputHighlighter>)
                }),
                cx,
            );
        });
    }

    /// 用 `regex` crate 执行替换；模板支持 `$1` / `$name`（与 JS 语义接近）。
    pub fn run_replace(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) {
        let pattern = self.pattern.read(cx).value().to_string();
        let text = self.text.read(cx).value().to_string();
        let replacement = self.replacement.read(cx).value().to_string();
        self.replace_error = None;
        self.replace_count = 0;

        if pattern.is_empty() {
            self.replace_output
                .update(cx, |state, cx| state.set_value("", window, cx));
            cx.notify();
            return;
        }

        let mut builder = RegexBuilder::new(&pattern);
        builder
            .case_insensitive(self.flags.ignore_case)
            .multi_line(self.flags.multi_line)
            .dot_matches_new_line(self.flags.dot_matches_new_line)
            .ignore_whitespace(self.flags.ignore_whitespace);
        match builder.build() {
            Ok(regex) => {
                self.replace_count = regex.find_iter(&text).count();
                let result = regex.replace_all(&text, replacement.as_str()).to_string();
                self.replace_output
                    .update(cx, |state, cx| state.set_value(result, window, cx));
            }
            Err(error) => {
                self.replace_output
                    .update(cx, |state, cx| state.set_value("", window, cx));
                self.replace_error = Some(format!(
                    "{}: {error}",
                    i18n::t(lang, "tools.regex_tester.compile_error_short")
                ));
            }
        }
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let pattern_empty = self.pattern.read(cx).value().is_empty();
        let status = self.status_badge(lang, pattern_empty);

        let mut flag_row = div().flex().items_center().gap(px(4.));
        for kind in FlagKind::ALL {
            flag_row = flag_row.child(flag_toggle(kind, lang, self.flags, cx));
        }

        let pattern_bar = div()
            .flex_shrink_0()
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
                                    .text_size(px(12.))
                                    .font_family(theme.mono_font_family.clone())
                                    .text_color(theme.muted_foreground)
                                    .child("/"),
                            )
                            .child(Input::new(&self.pattern).small().flex_1())
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_family(theme.mono_font_family.clone())
                                    .text_color(theme.muted_foreground)
                                    .child("/"),
                            ),
                    )
                    .child(flag_row)
                    .child(
                        div()
                            .flex_shrink_0()
                            .min_w(px(140.))
                            .text_size(px(12.))
                            .text_color(theme.muted_foreground)
                            .child(status),
                    ),
            )
            .children(
                self.error
                    .as_ref()
                    .map(|error| compile_error_bar(error, cx)),
            );

        let text_body = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(Editor::new(&self.text).h_full().w_full())
            .into_any_element();
        let left = config::text_pane(
            i18n::t(lang, "tools.regex_tester.text_title").to_string(),
            Vec::new(),
            text_body,
            cx,
        );

        let mode_tabs = div()
            .flex()
            .items_center()
            .gap(px(2.))
            .child(mode_tab(
                RegexMode::Match,
                i18n::t(lang, "tools.regex_tester.tab_match"),
                self.mode,
                lang,
                cx,
            ))
            .child(mode_tab(
                RegexMode::Replace,
                i18n::t(lang, "tools.regex_tester.tab_substitution"),
                self.mode,
                lang,
                cx,
            ));

        let header = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .h(px(26.))
            .px(px(6.))
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .child(mode_tabs)
            .child(div().flex().items_center().child(copy_action(lang, cx)));

        let right_body = self.render_body(pattern_empty, lang, cx);
        let right = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(header)
            .child(right_body);

        let split = config::split_half(
            "regex-split",
            crate::ui::tools::config::viewport_size(window).0,
            left,
            right.into_any_element(),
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

    /// 右侧结果面板：匹配列表或替换预览。
    fn render_body(
        &self,
        pattern_empty: bool,
        lang: Lang,
        cx: &Context<ToolView>,
    ) -> AnyElement {
        let theme = cx.theme();

        if self.mode == RegexMode::Replace {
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
                        .text_size(px(12.))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "tools.regex_tester.substitution_label")),
                )
                .child(Input::new(&self.replacement).small().flex_1());

            if let Some(error) = self.replace_error.as_ref() {
                return div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(replace_bar)
                    .child(config::error_banner(error, cx))
                    .into_any_element();
            }

            return div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(replace_bar)
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(
                            Editor::new(&self.replace_output)
                                .readonly(true)
                                .h_full()
                                .w_full(),
                        ),
                )
                .into_any_element();
        }

        if pattern_empty || !self.has_result {
            return config::empty_hint(
                i18n::t(lang, "tools.regex_tester.match_info_empty"),
                cx,
            );
        }

        if self.matches.is_empty() {
            return config::empty_hint(i18n::t(lang, "tools.regex_tester.no_matches"), cx);
        }

        let cards: Vec<AnyElement> = self
            .matches
            .iter()
            .enumerate()
            .map(|(index, row)| {
                render_match_row(
                    index,
                    row,
                    lang,
                    theme,
                    self.hovered == Some(index),
                    cx,
                )
            })
            .collect();
        let list = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(8.))
            .children(cards);

        div()
            .id("regex-match-list")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .child(list)
            .into_any_element()
    }

    /// 顶部状态徽标：执行中 / `N 个匹配 · Xms`。
    fn status_badge(&self, lang: Lang, pattern_empty: bool) -> String {
        if self.task.is_some() {
            return i18n::t(lang, "tools.regex_tester.computing").to_string();
        }
        if pattern_empty {
            return String::new();
        }
        let Some(ms) = self.run_ms else {
            return String::new();
        };
        if self.has_result {
            let count = self.match_count.to_string();
            let count_text =
                i18n::t_with(lang, "tools.regex_tester.match_count", &[("count", &count)]);
            return format!("{count_text} · {ms}ms");
        }
        format!("{ms}ms")
    }

    /// 复制当前页面的可见结果（匹配清单或替换结果）。
    fn copy_text(&self, cx: &App) -> String {
        if self.mode == RegexMode::Replace {
            return self.replace_output.read(cx).value().to_string();
        }

        self.matches
            .iter()
            .enumerate()
            .map(|(index, row)| format!("#{} @{}: {}", index + 1, row.index, row.text))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// 复制结果动作。
fn copy_action(lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    config::header_action(
        "regex-copy",
        i18n::t(lang, "chrome.copy"),
        Some("copy"),
        cx,
        cx.listener(|this: &mut ToolView, _, _, cx| {
            let Some(view) = this.regex_mut() else {
                return;
            };
            let text = view.copy_text(cx);
            if !text.is_empty() {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
            }
        }),
    )
}

/// 正则编译错误：顶部输入栏下方的内联告警条。
fn compile_error_bar(error: &str, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(12.))
        .py(px(5.))
        .bg(theme.danger.opacity(0.12))
        .border_t_1()
        .border_color(theme.danger.opacity(0.35))
        .text_size(px(12.))
        .text_color(theme.danger)
        .child(
            Icon::empty()
                .path(crate::ui::icon_path("circle-alert"))
                .size(px(14.))
                .text_color(theme.danger),
        )
        .child(div().min_w_0().truncate().child(error.to_string()))
        .into_any_element()
}

/// 单个标志位字符按钮（i/m/s/x），激活态为淡主色底。
fn flag_toggle(
    kind: FlagKind,
    lang: Lang,
    flags: FlagSet,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let active = kind.get(flags);
    div()
        .id(kind.element_id())
        .flex()
        .items_center()
        .justify_center()
        .w(px(24.))
        .h(px(24.))
        .rounded(px(4.))
        .cursor_pointer()
        .text_size(px(12.))
        .font_family(theme.mono_font_family.clone())
        .tooltip(move |window, cx| Tooltip::new(i18n::t(lang, kind.label_key())).build(window, cx))
        .when(active, |this| {
            this.bg(theme.primary.opacity(0.15)).text_color(theme.primary)
        })
        .when(!active, |this| {
            this.text_color(theme.muted_foreground)
                .hover(move |style| style.bg(theme.muted).text_color(theme.foreground))
        })
        .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
            let Some(view) = this.regex_mut() else {
                return;
            };
            let next = !kind.get(view.flags);
            kind.set(&mut view.flags, next);
            if view.mode == RegexMode::Replace {
                view.run_replace(lang, window, cx);
            } else {
                view.run(lang, window, cx);
            }
        }))
        .child(kind.flag_char())
        .into_any_element()
}

/// 单条匹配卡片：序号、高亮子串、字节区间与捕获组；悬停联动编辑器高亮。
#[allow(clippy::too_many_lines)] // 单卡片布局，拆分会割裂阅读顺序
fn render_match_row(
    index: usize,
    row: &MatchRow,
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
    let range = format!("{}–{}", row.index, row.index + row.text.len());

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
        .on_hover(cx.listener(move |this: &mut ToolView, hovered: &bool, _window, cx| {
            if let Some(view) = this.regex_mut() {
                view.set_hover(hovered.then_some(index), cx);
            }
        }))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_shrink_0()
                        .rounded(px(4.))
                        .bg(theme.primary.opacity(0.12))
                        .px(px(6.))
                        .py(px(1.))
                        .text_size(px(10.))
                        .text_color(theme.primary)
                        .child(format!("#{}", index + 1)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .rounded(px(3.))
                        .bg(theme.primary.opacity(0.16))
                        .px(px(4.))
                        .font_family(theme.mono_font_family.clone())
                        .text_size(px(11.))
                        .text_color(theme.foreground)
                        .child(match_text),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .font_family(theme.mono_font_family.clone())
                        .text_size(px(10.))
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
                    .rounded(px(3.))
                    .bg(theme.muted.opacity(0.5))
                    .px(px(4.))
                    .py(px(1.))
                    .font_family(theme.mono_font_family.clone())
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(format!(
                        "{} = {}",
                        group_index + 1,
                        group.as_deref().unwrap_or(group_empty)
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
                        .text_size(px(10.))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "tools.regex_tester.groups_label")),
                )
                .children(badges),
        );
    }

    card.into_any_element()
}


/// 模式页签（匹配 / 替换）：26px 头部内的文字页签。
fn mode_tab(
    mode: RegexMode,
    label: &'static str,
    active: RegexMode,
    lang: Lang,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let selected = mode == active;
    div()
        .id(match mode {
            RegexMode::Match => "regex-mode-match",
            RegexMode::Replace => "regex-mode-replace",
        })
        .flex()
        .items_center()
        .justify_center()
        .h(px(24.))
        .px(px(10.))
        .rounded(px(5.))
        .cursor_pointer()
        .text_size(px(12.))
        .when(selected, |this| {
            this.bg(theme.background)
                .text_color(theme.foreground)
                .border_1()
                .border_color(theme.input)
        })
        .when(!selected, |this| {
            this.text_color(theme.muted_foreground)
                .hover(move |style| style.bg(theme.muted).text_color(theme.foreground))
        })
        .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
            if let Some(view) = this.regex_mut() {
                view.set_mode(mode, lang, window, cx);
            }
        }))
        .child(label)
        .into_any_element()
}

/// 匹配高亮器：把匹配区间画成编辑器背景色块，悬停区间加深。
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
    use serde_json::json;

    #[test]
    fn flags_string_follows_selected_switches() {
        let mut flags = FlagSet::default();
        assert_eq!(flags.as_string(), "");

        flags.ignore_case = true;
        assert_eq!(flags.as_string(), "i");

        flags.multi_line = true;
        assert_eq!(flags.as_string(), "im");

        flags.dot_matches_new_line = true;
        flags.ignore_whitespace = true;
        assert_eq!(flags.as_string(), "imsx");
    }

    #[test]
    fn flag_kind_reads_and_writes_the_matching_field() {
        let mut flags = FlagSet::default();
        for kind in FlagKind::ALL {
            kind.set(&mut flags, true);
            assert!(kind.get(flags));
        }
        assert_eq!(flags.as_string(), "imsx");

        FlagKind::DotAll.set(&mut flags, false);
        assert!(!FlagKind::DotAll.get(flags));
        assert_eq!(flags.as_string(), "imx");
    }

    #[test]
    fn parse_match_result_maps_backend_extra() {
        let extra = json!({
            "match_count": 2,
            "matches": [
                {
                    "match": "hello world",
                    "index": 0,
                    "groups": ["hello", "world", null]
                },
                {
                    "match": "",
                    "index": 11,
                    "groups": []
                }
            ]
        });

        let parsed = parse_match_result(&extra);

        assert_eq!(parsed.match_count, 2);
        assert_eq!(
            parsed.matches,
            vec![
                MatchRow {
                    index: 0,
                    text: "hello world".to_string(),
                    groups: vec![Some("hello".to_string()), Some("world".to_string()), None],
                },
                MatchRow {
                    index: 11,
                    text: String::new(),
                    groups: Vec::new(),
                },
            ]
        );
    }

    #[test]
    fn parse_match_result_falls_back_to_row_count() {
        let extra = json!({
            "matches": [
                { "match": "x", "index": 3 }
            ]
        });

        let parsed = parse_match_result(&extra);

        assert_eq!(parsed.match_count, 1);
        assert_eq!(parsed.matches.len(), 1);
        assert_eq!(parsed.matches[0].index, 3);
        assert_eq!(parsed.matches[0].groups.len(), 0);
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

        // 0..2 空白、2..4 匹配、4..8 空白、8..10 悬停匹配、10..12 空白。
        assert_eq!(ranges.len(), 5);
        assert_eq!(ranges[0].0, 0..2);
        assert_eq!(ranges[1].0, 2..4);
        assert_eq!(ranges[2].0, 4..8);
        assert_eq!(ranges[3].0, 8..10);
        assert_eq!(ranges[4].0, 10..12);
        let covered: usize = ranges.iter().map(|(range, _)| range.len()).sum();
        assert_eq!(covered, 12);
        assert!(ranges[1].1.background_color.is_some());
        assert!(ranges[3].1.background_color.is_some());
        assert!(ranges[0].1.background_color.is_none());
    }

    #[test]
    fn highlighter_clips_spans_to_the_requested_range() {
        let highlighter = MatchHighlighter {
            spans: vec![(0, 10), (20, 30)],
            active: None,
            color: gpui::Hsla::default(),
            active_color: gpui::Hsla::default(),
        };

        let ranges = highlighter.ranges(&(5..25));

        assert_eq!(ranges[0].0, 5..10);
        assert_eq!(ranges[1].0, 10..20);
        assert_eq!(ranges[2].0, 20..25);
        assert!(ranges[0].1.background_color.is_some());
        assert!(ranges[1].1.background_color.is_none());
        assert!(ranges[2].1.background_color.is_some());
    }

    #[test]
    fn parse_match_result_ignores_malformed_entries() {
        let extra = json!({
            "match_count": 9,
            "matches": [
                { "index": 1, "groups": [] },
                { "match": "ok", "index": 2, "groups": [] },
                { "match": "negative", "index": -1, "groups": [] }
            ]
        });

        let parsed = parse_match_result(&extra);

        // 计数是后端的真实值；结构不完整的条目只是不渲染。
        assert_eq!(parsed.match_count, 9);
        assert_eq!(parsed.matches.len(), 1);
        assert_eq!(parsed.matches[0].text, "ok");
    }
}

