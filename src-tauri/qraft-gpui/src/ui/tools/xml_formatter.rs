//! XML 格式化（M3）：quick-xml 事件往返；缩进 2/4 空格、Tab、压缩，可选属性换行。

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
use crate::logic::xml_fmt::{IndentMode, format_with};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct XmlFormatterView {
    input: gpui::Entity<EditorState>,
    output: gpui::Entity<EditorState>,
    indent: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    attr_newline: bool,
    error: Option<String>,
    _subs: Vec<Subscription>,
}

impl XmlFormatterView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let input = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true).language("xml")
                .placeholder(i18n::t(lang, "tools.xml_formatter.input_title"))
        });
        let output = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true).language("xml")
                .placeholder(i18n::t(lang, "tools.xml_formatter.output_title"))
        });
        let indent = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec![
                    i18n::t(lang, "tools.xml_formatter.indent_2"),
                    i18n::t(lang, "tools.xml_formatter.indent_4"),
                    i18n::t(lang, "tools.xml_formatter.indent_tab"),
                    i18n::t(lang, "tools.xml_formatter.indent_minify"),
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
                    && let Some(view) = this.xml_mut()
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
                if let Some(view) = this.xml_mut() {
                    view.run(window, cx);
                }
            },
        );
        Self {
            input,
            output,
            indent,
            attr_newline: false,
            error: None,
            _subs: vec![input_sub, indent_sub],
        }
    }

    /// 当前缩进模式（下拉按索引映射）。
    fn mode(&self, cx: &gpui::App) -> IndentMode {
        match self
            .indent
            .read(cx)
            .selected_index(cx)
            .map(|index| index.row)
        {
            Some(1) => IndentMode::Four,
            Some(2) => IndentMode::Tab,
            Some(3) => IndentMode::Minify,
            _ => IndentMode::Two,
        }
    }

    pub fn run(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        match format_with(&text, self.mode(cx), self.attr_newline) {
            Ok(value) => {
                self.error = None;
                self.output
                    .update(cx, |state, cx| state.set_value(value, window, cx));
            }
            Err(message) => {
                self.error = Some(i18n::t_with(
                    i18n::current(),
                    "tools.xml_formatter.format_failed",
                    &[("message", &message)],
                ));
            }
        }
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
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
            config::header_action_disabled("xml-run", i18n::t(lang, "tools.xml_formatter.format"), Some("play"), false, cx, cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.xml_mut() {
                        view.run(window, cx);
                    }
                })),
            
            config::header_action("xml-copy", i18n::t(lang, "chrome.copy"), Some("copy"), cx, cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.xml_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                })),
            
        ];
        let output_text = self.output.read(cx).value().to_string();
        if let Some(send) =
            config::send_to_menu("xml-send", &output_text, "xml_formatter", cx)
        {
            actions.push(send);
        }

        let half = ((crate::ui::tools::config::viewport_size(window).0 - 300.) / 2.).max(180.);
        let split = gpui::component::h_resizable("xml-split")
            .child(
                gpui::component::resizable_panel()
                    .size(px(half))
                    .child(pane(
                        i18n::t(lang, "tools.xml_formatter.input_title").to_string(),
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
                            i18n::t(lang, "tools.xml_formatter.output_title").to_string(),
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

        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.xml_formatter.indent"),
                None,
                Select::new(&self.indent)
                    .small()
                    .w(px(128.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.xml_formatter.caption_attr_newline"),
                Some(i18n::t(lang, "tools.xml_formatter.attr_newline_hint")),
                Switch::new("xml-attr-newline")
                    .checked(self.attr_newline)
                    .on_click(cx.listener(|this: &mut ToolView, checked, window, cx| {
                        if let Some(view) = this.xml_mut() {
                            view.attr_newline = *checked;
                            view.run(window, cx);
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ),
        ];

        div()
            .id("xml-formatter")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.xml_formatter.section_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}
