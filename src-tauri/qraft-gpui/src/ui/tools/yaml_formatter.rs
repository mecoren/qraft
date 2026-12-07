//! YAML 格式化（M3）：多文档、2/4 空格或压缩、可选键排序（`serde_yaml` 语义往返）。

use gpui::component::input::{Editor, EditorState, InputEvent};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Subscription,
    Window, div, px,
};

use crate::i18n::{self, Lang};
use crate::logic::yaml_fmt::{Indent as YamlIndent, format_with};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct YamlFormatterView {
    input: gpui::Entity<EditorState>,
    output: gpui::Entity<EditorState>,
    indent: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    sort_keys: bool,
    error: Option<String>,
    _subs: Vec<Subscription>,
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
        let indent = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec![
                    i18n::t(lang, "tools.yaml_formatter.indent_2"),
                    i18n::t(lang, "tools.yaml_formatter.indent_4"),
                    i18n::t(lang, "tools.yaml_formatter.indent_minify"),
                ]),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let input_sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.yaml_mut()
                {
                    view.run(window, cx);
                }
            },
        );
        let indent_sub = cx.subscribe_in(
            &indent,
            window,
            |this: &mut ToolView,
             _,
             _: &SelectEvent<SearchableVec<&'static str>>,
             window,
             cx| {
                if let Some(view) = this.yaml_mut() {
                    view.run(window, cx);
                }
            },
        );
        Self {
            input,
            output,
            indent,
            sort_keys: false,
            error: None,
            _subs: vec![input_sub, indent_sub],
        }
    }

    /// 当前缩进模式（下拉按索引映射）。
    fn mode(&self, cx: &gpui::App) -> YamlIndent {
        match self
            .indent
            .read(cx)
            .selected_index(cx)
            .map(|index| index.row)
        {
            Some(1) => YamlIndent::Four,
            Some(2) => YamlIndent::Minify,
            _ => YamlIndent::Two,
        }
    }

    pub fn run(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        match format_with(&text, self.sort_keys, self.mode(cx)) {
            Ok(value) => {
                self.error = None;
                self.output
                    .update(cx, |state, cx| state.set_value(value, window, cx));
            }
            Err(message) => {
                self.error = Some(i18n::t_with(
                    i18n::current(),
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
        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.yaml_formatter.indent"),
                None,
                Select::new(&self.indent)
                    .small()
                    .w(px(128.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.yaml_formatter.sort_keys"),
                Some(i18n::t(lang, "tools.yaml_formatter.sort_keys_hint")),
                Switch::new("yaml-sort")
                    .checked(self.sort_keys)
                    .on_click(cx.listener(|this: &mut ToolView, checked, window, cx| {
                        if let Some(view) = this.yaml_mut() {
                            view.sort_keys = *checked;
                            view.run(window, cx);
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ),
        ];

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

        let mut actions = vec![
            config::header_action_disabled("yaml-run", i18n::t(lang, "tools.yaml_formatter.format"), Some("play"), false, cx, cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.yaml_mut() {
                        view.run(window, cx);
                    }
                })),
            
            config::header_action("yaml-copy", i18n::t(lang, "chrome.copy"), Some("copy"), cx, cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.yaml_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                })),
            
        ];
        let output_text = self.output.read(cx).value().to_string();
        if let Some(send) =
            config::send_to_menu("yaml-send", &output_text, "yaml_formatter", cx)
        {
            actions.push(send);
        }

        let half = ((crate::ui::tools::config::viewport_size(window).0 - 300.) / 2.).max(180.);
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
