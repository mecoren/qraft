//! TOML 格式化器（M3，复用 `qraft-core` 的 `toml_formatter`）。
//!
//! 左右分栏：左输入、右输出，配置在顶部；格式化按钮位于输出面板标题栏。
//! 后端错误消息自带 `L{line}:C{col}`，当前直接展示（可点击跳转留到 M4）。

use std::time::Duration;

use gpui::component::input::{InputEvent, Position};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyWindowHandle, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Subscription, Task, Window, div, px,
};
use qraft_core::ToolInput;
use serde_json::json;

use qraft_editor_gpui::CodeEditorState as EditorState;
use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 输入 / 缩进 / 对齐 / 键排序变化后的自动格式化延迟（与 Tauri 的 400ms 防抖一致）。
const FORMAT_DEBOUNCE_MS: u64 = 400;

pub struct TomlFormatterView {
    indent: gpui::Entity<SelectState<SearchableVec<String>>>,
    align_entries: bool,
    reorder_keys: bool,
    input: gpui::Entity<EditorState>,
    output: gpui::Entity<EditorState>,
    loading: bool,
    error: Option<String>,
    /// 后端错误里的 `L{line}:C{col}`（1 基）；点击错误 chip 时跳转。
    error_location: Option<(u32, u32)>,
    stats: Option<String>,
    task: Option<Task<()>>,
    debounce: Option<Task<()>>,
    /// 代次：输入 / 配置变化后，尚未返回的旧请求结果不得覆盖新结果。
    run_seq: u64,
    window_handle: AnyWindowHandle,
    _subs: Vec<Subscription>,
}

impl TomlFormatterView {
    /// 跨工具 handoff：写入待格式化 TOML，并触发防抖自动格式化。
    pub fn set_handoff_text(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.input
            .update(cx, |state, cx| state.set_value(text, window, cx));
        self.output
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.error = None;
        self.error_location = None;
        self.stats = None;
        self.schedule_format(window, cx);
        cx.notify();
    }

    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let indent = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec![
                    i18n::t(lang, "tools.toml_formatter.indent_2").to_string(),
                    i18n::t(lang, "tools.toml_formatter.indent_4").to_string(),
                ]),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let input = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true).language("toml")
                .placeholder(i18n::t(lang, "tools.toml_formatter.input_placeholder"))
        });
        let output = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true).language("toml")
                .placeholder(i18n::t(lang, "tools.toml_formatter.output_placeholder"))
        });

        if let Ok(sample) = std::env::var("QRAFT_GPUI_SAMPLE") {
            input.update(cx, |state, cx| state.set_value(sample, window, cx));
        }

        // Tauri 版对输入 / 缩进 / 对齐 / 键排序四项变化统一 400ms 防抖格式化。
        let input_sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.toml_mut()
                {
                    view.schedule_format(window, cx);
                }
            },
        );
        let indent_sub = cx.subscribe_in(
            &indent,
            window,
            |this: &mut ToolView,
             _,
             _: &SelectEvent<SearchableVec<String>>,
             window,
             cx| {
                if let Some(view) = this.toml_mut() {
                    view.schedule_format(window, cx);
                }
            },
        );

        Self {
            indent,
            align_entries: false,
            reorder_keys: false,
            input,
            output,
            loading: false,
            error: None,
            error_location: None,
            stats: None,
            task: None,
            debounce: None,
            run_seq: 0,
            window_handle: window.window_handle(),
            _subs: vec![input_sub, indent_sub],
        }
    }

    fn indent_value(&self, cx: &gpui::App) -> u32 {
        match self.indent.read(cx).selected_index(cx).map_or(0, |index| index.row) {
            1 => 4,
            _ => 2,
        }
    }

    /// 输入 / 配置变化后的 400ms 防抖；空输入立即清空结果。
    fn schedule_format(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.run_seq = self.run_seq.wrapping_add(1);
        let seq = self.run_seq;
        self.debounce = None;

        if self.input.read(cx).value().trim().is_empty() {
            self.loading = false;
            self.task = None;
            self.error = None;
        self.error_location = None;
            self.stats = None;
            self.output
                .update(cx, |state, cx| state.set_value("", window, cx));
            cx.notify();
            return;
        }

        let handle = self.window_handle;
        self.debounce = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(FORMAT_DEBOUNCE_MS))
                .await;
            let _ = handle.update(cx, |_, window, cx| {
                let _ = this.update(cx, |this: &mut ToolView, cx| {
                    if let Some(view) = this.toml_mut()
                        && view.run_seq == seq
                    {
                        view.format(window, cx, seq);
                    }
                });
            });
        }));
    }

    /// 立即格式化（标题栏按钮）：取消挂起的防抖并作废旧请求。
    fn format_now(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.run_seq = self.run_seq.wrapping_add(1);
        let seq = self.run_seq;
        self.debounce = None;
        self.format(window, cx, seq);
    }

    /// 全局 Ctrl+L：清空输入与上一次结果（含统计/错误）。
    pub fn shortcut_clear_input(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.output
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.error = None;
        self.error_location = None;
        self.stats = None;
        self.debounce = None;
        cx.notify();
    }

    /// 全局 Ctrl+Shift+C：复制当前输出。
    pub fn shortcut_copy_output(&self, cx: &mut Context<ToolView>) {
        let text = self.output.read(cx).value().to_string();
        if !text.is_empty() {
            crate::ui::toast_bus::copy(text, cx);
        }
    }

    /// 调 Rust 后端格式化；`seq` 作废被后续输入 / 配置变化淘汰的旧结果。
    pub fn format(&mut self, window: &mut Window, cx: &mut Context<ToolView>, seq: u64) {
        let text = self.input.read(cx).value().to_string();
        if text.trim().is_empty() {
            self.loading = false;
            self.task = None;
            self.error = None;
        self.error_location = None;
            self.stats = None;
            self.output
                .update(cx, |state, cx| state.set_value("", window, cx));
            cx.notify();
            return;
        }

        let Some(service) = crate::service::tools::ToolService::global() else {
            self.loading = false;
            self.task = None;
            self.error = Some(
                i18n::t(i18n::current(), "tools.common.service_unavailable").to_string(),
            );
            cx.notify();
            return;
        };

        let input = ToolInput {
            text: Some(text),
            file_path: None,
            params: [
                ("indent".to_string(), json!(self.indent_value(cx))),
                ("align_entries".to_string(), json!(self.align_entries)),
                ("reorder_keys".to_string(), json!(self.reorder_keys)),
            ]
            .into_iter()
            .collect(),
        };

        self.loading = true;
        self.error = None;
        self.error_location = None;
        cx.notify();

        let output = self.output.clone();
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = service.execute("toml_formatter", input).await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.toml_mut() else {
                    return;
                };
                if view.run_seq != seq {
                    return;
                }
                view.loading = false;
                view.task = None;
                match result {
                    Ok(result) => {
                        view.stats = result.meta.as_ref().map(|meta| {
                            i18n::t_with(
                                i18n::current(),
                                "tools.toml_formatter.stats",
                                &[
                                    ("ms", &meta.duration_ms.to_string()),
                                    ("in", &meta.input_bytes.to_string()),
                                    ("out", &meta.output_bytes.to_string()),
                                ],
                            )
                        });
                        output.update(cx, |state, cx| {
                            state.set_value(result.text, window, cx);
                        });
                    }
                    // 错误条叠在结果上方，保留上一次成功结果。
                    Err(error) => {
                        view.stats = None;
                        let message = error.to_string();
                        view.error_location = parse_error_line_col(&message);
                        view.error = Some(message);
                    }
                }
                cx.notify();
            });
        }));
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let indent_select = Select::new(&self.indent).small().w(px(112.)).h(px(28.));

        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.toml_formatter.indent"),
                None,
                indent_select.into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.toml_formatter.align_entries"),
                Some(i18n::t(lang, "tools.toml_formatter.align_entries_hint")),
                Switch::new("toml-align-entries")
                    .checked(self.align_entries)
                    .accessibility_label(i18n::t(lang, "tools.toml_formatter.align_entries"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, window, cx| {
                        if let Some(view) = this.toml_mut() {
                            view.align_entries = *checked;
                            view.schedule_format(window, cx);
                        }
                    }))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.toml_formatter.reorder_keys"),
                Some(i18n::t(lang, "tools.toml_formatter.reorder_keys_hint")),
                Switch::new("toml-reorder-keys")
                    .checked(self.reorder_keys)
                    .accessibility_label(i18n::t(lang, "tools.toml_formatter.reorder_keys"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, window, cx| {
                        if let Some(view) = this.toml_mut() {
                            view.reorder_keys = *checked;
                            view.schedule_format(window, cx);
                        }
                    }))
                    .into_any_element(),
                cx,
            ),
        ];

        let input_header = config::pane_header(
            i18n::t(lang, "tools.toml_formatter.input_title").to_string(),
            Vec::new(),
            theme.border,
            theme.popover,
        );
        let input_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(input_header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(config::editor(&self.input, false)),
            );

        let format_label = i18n::t(lang, "tools.toml_formatter.format");
        let mut actions = Vec::new();
        if let Some((line, column)) = self.error_location {
            actions.push(config::header_action(
                "toml-error-loc",
                format!("L{line}:C{column}"),
                None,
                cx,
                cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.toml_mut() {
                        view.input.update(cx, |state, cx| {
                            state.set_cursor_position(
                                Position {
                                    line: line.saturating_sub(1),
                                    character: column.saturating_sub(1),
                                },
                                window,
                                cx,
                            );
                        });
                    }
                }),
            ));
        }
        if let Some(stats) = &self.stats {
            actions.push(
                div()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(stats.clone())
                    .into_any_element(),
            );
        }
        actions.push(
            config::header_action_disabled("toml-format", format_label, Some("play"), self.loading, cx, cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.toml_mut() {
                        view.format_now(window, cx);
                    }
                })),
            
        );
        actions.push(
            config::header_action("toml-copy", i18n::t(lang, "tools.toml_formatter.copy"), Some("copy"), cx, cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.toml_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            crate::ui::toast_bus::copy(value, cx);
                        }
                    }
                })),
            
        );

        let output_text = self.output.read(cx).value().to_string();
        if let Some(send) =
            config::send_to_menu("toml-send", &output_text, "toml_formatter", cx)
        {
            actions.push(send);
        }

        let output_header = config::pane_header(
            i18n::t(lang, "tools.toml_formatter.output_title").to_string(),
            actions,
            theme.border,
            theme.popover,
        );
        // 错误条叠在结果上方，保留上一次成功格式化的结果。
        let output_body = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .when_some(self.error.as_deref(), |this, error| {
                this.child(
                    div()
                        .id("toml-error-scroll")
                        .flex_shrink_0()
                        .overflow_y_scroll()
                        .child(config::error_banner(error, cx)),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(config::editor(&self.output, true)),
            )
            .into_any_element();
        let output_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(output_header)
            .child(output_body);

        let split = config::split_half(
            "toml-split",
            config::viewport_size(window).0,
            input_pane.into_any_element(),
            output_pane.into_any_element(),
            cx,
        );

        div()
            .id("toml-formatter")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.toml_formatter.section_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}

/// 从后端错误文本里取 `L{line}:C{col}`（1 基）；无定位时返回 `None`。
fn parse_error_line_col(message: &str) -> Option<(u32, u32)> {
    for token in message.split_whitespace() {
        let Some(rest) = token.strip_prefix('L') else {
            continue;
        };
        let Some((line, column)) = rest.split_once(":C") else {
            continue;
        };
        if let (Ok(line), Ok(column)) = (line.parse::<u32>(), column.parse::<u32>()) {
            return Some((line, column));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::parse_error_line_col;

    #[test]
    fn parses_backend_error_location() {
        assert_eq!(
            parse_error_line_col("parse failed: [offset=12] L2:C5 invalid table"),
            Some((2, 5))
        );
        assert_eq!(parse_error_line_col("parse failed: missing key"), None);
        assert_eq!(parse_error_line_col("L1:C"), None);
    }
}
