//! YAML 格式化（M3）：多文档、可选键排序（`serde_yaml` 语义往返）。

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Editor, EditorState};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window, div,
    px,
};

use crate::i18n::{self, Lang};
use crate::logic::yaml_fmt::format;
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct YamlFormatterView {
    input: gpui::Entity<EditorState>,
    output: gpui::Entity<EditorState>,
    sort_keys: bool,
    error: Option<String>,
}

impl YamlFormatterView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let input = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true).language("yaml")
                .placeholder(i18n::t(lang, "tools.yaml_formatter.input_title"))
        });
        let output = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true).language("yaml")
                .placeholder(i18n::t(lang, "tools.yaml_formatter.output_title"))
        });
        Self {
            input,
            output,
            sort_keys: false,
            error: None,
        }
    }

    pub fn run(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        match format(&text, self.sort_keys) {
            Ok(value) => {
                self.error = None;
                self.output
                    .update(cx, |state, cx| state.set_value(value, window, cx));
            }
            Err(message) => {
                self.error = Some(i18n::t_with(
                    Lang::ZhCn,
                    "tools.yaml_formatter.format_failed",
                    &[("message", &message)],
                ));
            }
        }
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let rows = vec![config::config_row(
            i18n::t(lang, "tools.yaml_formatter.sort_keys"),
            None,
            Switch::new("yaml-sort")
                .checked(self.sort_keys)
                .label(i18n::t(lang, "tools.yaml_formatter.sort_keys"))
                .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                    if let Some(view) = this.yaml_mut() {
                        view.sort_keys = *checked;
                        cx.notify();
                    }
                }))
                .into_any_element(),
            cx,
        )];

        let pane = |title: String, state: &gpui::Entity<EditorState>, readonly: bool| {
            div()
                .flex()
                .flex_col()
                .h_full()
                .w_full()
                .min_h_0()
                .child(config::pane_header(
                    title,
                    Vec::new(),
                    theme.border,
                    theme.popover,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(Editor::new(state).readonly(readonly).h_full().w_full()),
                )
        };

        let actions = vec![
            Button::new("yaml-run")
                .small()
                .primary()
                .label(i18n::t(lang, "tools.yaml_formatter.format"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.yaml_mut() {
                        view.run(window, cx);
                    }
                }))
                .into_any_element(),
            Button::new("yaml-copy")
                .small()
                .ghost()
                .label(i18n::t(lang, "chrome.copy"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.yaml_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                }))
                .into_any_element(),
        ];

        let half = ((window.viewport_size().width.as_f32() - 300.) / 2.).max(180.);
        let split = gpui::component::h_resizable("yaml-split")
            .child(
                gpui::component::resizable_panel()
                    .size(px(half))
                    .child(pane(
                        i18n::t(lang, "tools.yaml_formatter.input_title").to_string(),
                        &self.input,
                        false,
                    )),
            )
            .child(
                gpui::component::resizable_panel().size(px(half)).child(
                    div()
                        .flex()
                        .flex_col()
                        .h_full()
                        .w_full()
                        .min_h_0()
                        .child(config::pane_header(
                            i18n::t(lang, "tools.yaml_formatter.output_title").to_string(),
                            actions,
                            theme.border,
                            theme.popover,
                        ))
                        .child(self.error.as_ref().map_or_else(
                            || {
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .child(
                                        Editor::new(&self.output)
                                            .readonly(true)
                                            .h_full()
                                            .w_full(),
                                    )
                                    .into_any_element()
                            },
                            |error| config::error_banner(error, cx),
                        )),
                ),
            );

        div()
            .id("yaml-formatter")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.yaml_formatter.section_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}
