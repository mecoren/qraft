//! TOML 格式化器（M3，复用 `qraft-core` 的 `toml_formatter`）。
//!
//! 左右分栏：左输入、右输出，配置在顶部；格式化按钮位于输出面板标题栏。
//! 后端错误消息自带 `L{line}:C{col}`，当前直接展示（可点击跳转留到 M4）。

use gpui::component::input::{Editor, EditorState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectState};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Task, Window,
    div, px,
};
use qraft_core::ToolInput;
use serde_json::json;

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct TomlFormatterView {
    indent: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    align_entries: bool,
    reorder_keys: bool,
    input: gpui::Entity<EditorState>,
    output: gpui::Entity<EditorState>,
    loading: bool,
    error: Option<String>,
    stats: Option<String>,
    task: Option<Task<()>>,
}

impl TomlFormatterView {
    /// 跨工具 handoff：写入待格式化 TOML。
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
        self.stats = None;
        cx.notify();
    }

    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let indent = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec!["2", "4"]),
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

        Self {
            indent,
            align_entries: false,
            reorder_keys: false,
            input,
            output,
            loading: false,
            error: None,
            stats: None,
            task: None,
        }
    }

    fn indent_value(&self, cx: &gpui::App) -> u32 {
        self.indent
            .read(cx)
            .selected_value()
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(2)
    }

    pub fn format(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        if self.loading {
            return;
        }
        let text = self.input.read(cx).value().to_string();
        if text.trim().is_empty() {
            self.error = None;
            self.stats = None;
            self.output
                .update(cx, |state, cx| state.set_value("", window, cx));
            cx.notify();
            return;
        }

        let Some(service) = crate::service::tools::ToolService::global() else {
            self.error = Some("工具执行服务初始化失败".into());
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
        cx.notify();

        let output = self.output.clone();
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = service.execute("toml_formatter", input).await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.toml_mut() else {
                    return;
                };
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
                    Err(error) => {
                        view.stats = None;
                        view.error = Some(error.to_string());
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

        let rows = vec![config::config_row(
            i18n::t(lang, "tools.toml_formatter.indent"),
            None,
            indent_select.into_any_element(),
            cx,
        )];

        let config_section = div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(12.))
            .py(px(8.))
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(22.))
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child("配置")
                    .child(i18n::t(lang, "tools.toml_formatter.section_hint")),
            )
            .children(rows)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        Switch::new("toml-align-entries")
                            .checked(self.align_entries)
                            .label(i18n::t(lang, "tools.toml_formatter.align_entries"))
                            .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                                if let Some(view) = this.toml_mut() {
                                    view.align_entries = *checked;
                                    cx.notify();
                                }
                            })),
                    )
                    .child(
                        Switch::new("toml-reorder-keys")
                            .checked(self.reorder_keys)
                            .label(i18n::t(lang, "tools.toml_formatter.reorder_keys"))
                            .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                                if let Some(view) = this.toml_mut() {
                                    view.reorder_keys = *checked;
                                    cx.notify();
                                }
                            })),
                    ),
            );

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
                    .child(Editor::new(&self.input).h_full().w_full()),
            );

        let format_label = i18n::t(lang, "tools.toml_formatter.format");
        let mut actions = Vec::new();
        if let Some(stats) = &self.stats {
            actions.push(
                div()
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(stats.clone())
                    .into_any_element(),
            );
        }
        actions.push(
            config::header_action_disabled("toml-format", format_label, Some("play"), self.loading, cx, cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.toml_mut() {
                        view.format(window, cx);
                    }
                })),
            
        );
        actions.push(
            config::header_action("toml-copy", i18n::t(lang, "tools.toml_formatter.copy"), Some("copy"), cx, cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.toml_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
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
        let output_body = self.error.as_ref().map_or_else(
            || {
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(Editor::new(&self.output).readonly(true).h_full().w_full())
                    .into_any_element()
            },
            |error| config::error_banner(error, cx),
        );
        let output_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(output_header)
            .child(output_body);

        let half = ((crate::ui::tools::config::viewport_size(window).0 - 300.) / 2.).max(180.);
        let split = gpui::component::h_resizable("toml-split")
            .child(
                gpui::component::resizable_panel()
                    .size(px(half))
                    .child(input_pane),
            )
            .child(
                gpui::component::resizable_panel()
                    .size(px(half))
                    .child(output_pane),
            );

        div()
            .id("toml-formatter")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config_section)
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}
