//! 正则测试（M5）：调用 `qraft-core` 的 `regex_tester`，展示匹配、区间与捕获组。
//!
//! 后端 `extra.matches[].index` 是字节偏移，因此行内区间按字节展示，区间
//! 宽度取匹配文本的字节长度。`regex_tester` 工具只做匹配、不做替换，GPUI
//! 侧也不额外引入 `regex` 依赖，故本视图不提供替换页签。

// gpui 事件处理器统一使用 `&mut Context` 签名（与仓库现有工具一致），
// 即便个别分支只读；视图分支用 `if let/else` 表达错误/正常两态更直观。
#![allow(clippy::needless_pass_by_ref_mut, clippy::option_if_let_else)]


use std::collections::HashMap;

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Input, InputState, Editor, EditorState};
use gpui::component::switch::Switch;
use gpui::prelude::FluentBuilder as _;
use regex::RegexBuilder;
use gpui::component::{ActiveTheme, Sizable};
use gpui::{
    AnyElement, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Task, Window, div, px,
};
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
    task: Option<Task<()>>,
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
            task: None,
        };
        if view.mode == RegexMode::Replace && std::env::var("QRAFT_GPUI_REGEX_RUN").is_ok() {
            view.run_replace(window, cx);
        }
        view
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
                match result {
                    Ok(output) => {
                        let parsed = parse_match_result(&output.extra.unwrap_or_default());
                        view.match_count = parsed.match_count;
                        view.matches = parsed.matches;
                        view.error = None;
                    }
                    Err(error) => {
                        view.match_count = 0;
                        view.matches.clear();
                        view.error = Some(format!(
                            "{}: {error}",
                            i18n::t(lang, "tools.regex_tester.compile_error_short")
                        ));
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn set_mode(&mut self, mode: RegexMode, cx: &mut Context<ToolView>) {
        self.mode = mode;
        cx.notify();
    }

    /// 用 `regex` crate 执行替换；模板支持 `$1` / `$name`（与 JS 语义接近）。
    pub fn run_replace(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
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
                    i18n::t(Lang::ZhCn, "tools.regex_tester.compile_error_short")
                ));
            }
        }
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();

        let mut flag_switches = div().flex().flex_wrap().items_center().gap(px(12.));
        for kind in FlagKind::ALL {
            flag_switches = flag_switches.child(flag_switch(kind, lang, self.flags, cx));
        }

        let mode_tabs = div()
            .id("regex-mode-tabs")
            .flex()
            .gap(px(4.))
            .p(px(2.))
            .rounded(px(7.))
            .bg(theme.muted)
            .child(mode_tab(
                RegexMode::Match,
                i18n::t(lang, "tools.regex_tester.tab_match"),
                self.mode,
                cx,
            ))
            .child(mode_tab(
                RegexMode::Replace,
                i18n::t(lang, "tools.regex_tester.tab_substitution"),
                self.mode,
                cx,
            ));

        let mut rows = vec![config::config_row(
            i18n::t(lang, "tools.regex_tester.mode_label"),
            None,
            mode_tabs.into_any_element(),
            cx,
        )];
        rows.push(config::config_row(
                i18n::t(lang, "tools.regex_tester.pattern_label"),
                Some(i18n::t(lang, "tools.regex_tester.pattern_hint")),
                Input::new(&self.pattern)
                    .small()
                    .w_full()
                    .into_any_element(),
                cx,
            ));
        rows.push(config::config_row(
                i18n::t(lang, "tools.regex_tester.flags_label"),
                Some(i18n::t(lang, "tools.regex_tester.flags_hint")),
                flag_switches.into_any_element(),
                cx,
            ));
        if self.mode == RegexMode::Replace {
            rows.push(config::config_row(
                i18n::t(lang, "tools.regex_tester.substitution_label"),
                None,
                Input::new(&self.replacement)
                    .small()
                    .w_full()
                    .into_any_element(),
                cx,
            ));
        }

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

        let run_lang = lang;
        let actions = vec![
            Button::new("regex-run")
                .small()
                .primary()
                .label(if self.mode == RegexMode::Replace {
                    i18n::t(lang, "tools.regex_tester.substitution_result")
                } else {
                    i18n::t(lang, "tools.regex_tester.test")
                })
                .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.regex_mut() {
                        if view.mode == RegexMode::Replace {
                            view.run_replace(window, cx);
                        } else {
                            view.run(run_lang, window, cx);
                        }
                    }
                }))
                .into_any_element(),
            Button::new("regex-copy")
                .small()
                .ghost()
                .label(i18n::t(lang, "chrome.copy"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.regex_mut() {
                        let value = if view.mode == RegexMode::Replace {
                            view.replace_output.read(cx).value().to_string()
                        } else {
                            String::new()
                        };
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                }))
                .into_any_element(),
        ];

        let pattern_empty = self.pattern.read(cx).value().is_empty();
        let count = self.match_count.to_string();
        let right_title = if self.mode == RegexMode::Replace {
            i18n::t(lang, "tools.regex_tester.substitution_result").to_string()
        } else if !pattern_empty && self.error.is_none() && self.has_result {
            i18n::t_with(lang, "tools.regex_tester.match_count", &[("count", &count)])
        } else {
            i18n::t(lang, "tools.regex_tester.result_title").to_string()
        };

        let right_body = if self.mode == RegexMode::Replace {
            if let Some(error) = self.replace_error.as_ref() {
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(config::error_banner(error, cx))
                    .into_any_element()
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
                            .child(Editor::new(&self.replace_output).readonly(true).h_full().w_full()),
                    )
                    .into_any_element()
            }
        } else if pattern_empty {
            config::empty_hint(i18n::t(lang, "tools.regex_tester.match_info_empty"), cx)
        } else if let Some(error) = self.error.as_ref() {
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(config::error_banner(error, cx))
                .into_any_element()
        } else if !self.has_result {
            config::empty_hint(i18n::t(lang, "tools.regex_tester.match_info_empty"), cx)
        } else if self.matches.is_empty() {
            config::empty_hint(i18n::t(lang, "tools.regex_tester.no_matches"), cx)
        } else {
            let cards: Vec<AnyElement> = self
                .matches
                .iter()
                .enumerate()
                .map(|(index, row)| render_match_row(index, row, lang, theme))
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
        };

        let right = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(config::pane_header(
                right_title,
                actions,
                theme.border,
                theme.popover,
            ))
            .child(right_body);

        let split = config::split_half(
            "regex-split",
            window.viewport_size().width.as_f32(),
            left,
            right.into_any_element(),
        );

        div()
            .id("regex-tester")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.regex_tester.flags_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}

/// 构建单个标志位开关；切换后立即重跑，避免结果与 flags 不一致。
fn flag_switch(kind: FlagKind, lang: Lang, flags: FlagSet, cx: &Context<ToolView>) -> AnyElement {
    Switch::new(kind.element_id())
        .checked(kind.get(flags))
        .label(i18n::t(lang, kind.label_key()))
        .on_click(cx.listener(move |this, checked, window, cx| {
            if let Some(view) = this.regex_mut() {
                kind.set(&mut view.flags, *checked);
                view.run(lang, window, cx);
            }
        }))
        .into_any_element()
}

/// 单条匹配卡片：序号、高亮子串、字节区间与捕获组。
#[allow(clippy::too_many_lines)] // 单卡片布局，拆分会割裂阅读顺序
fn render_match_row(
    index: usize,
    row: &MatchRow,
    lang: Lang,
    theme: &gpui::component::Theme,
) -> AnyElement {
    let match_text = if row.text.is_empty() {
        i18n::t(lang, "tools.regex_tester.zero_width").to_string()
    } else {
        row.text.clone()
    };
    let range = format!("{}–{}", row.index, row.index + row.text.len());

    let mut card = div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .p(px(8.))
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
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

/// 模式分段按钮（匹配 / 替换）。
fn mode_tab(
    mode: RegexMode,
    label: &'static str,
    active: RegexMode,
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
        .text_size(px(12.))
        .text_color(if selected {
            theme.primary
        } else {
            theme.muted_foreground
        })
        .when(selected, |this| {
            this.bg(theme.background).border_1().border_color(theme.primary)
        })
        .hover(move |style| style.bg(theme.secondary))
        .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
            if let Some(view) = this.regex_mut() {
                view.set_mode(mode, cx);
            }
        }))
        .child(label)
        .into_any_element()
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

