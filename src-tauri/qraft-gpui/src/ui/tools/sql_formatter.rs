//! SQL 格式化（M3）：词法级排版，关键字大小写 / 缩进 / 压缩。

use gpui::component::input::{Editor, EditorState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectState};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window, div,
    px,
};

use crate::i18n::{self, Lang};
use crate::logic::sql_fmt::{Indent, KeywordCase, format};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct SqlFormatterView {
    language: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    case: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    indent: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    input: gpui::Entity<EditorState>,
    output: gpui::Entity<EditorState>,
    minify: bool,
    error: Option<String>,
}

impl SqlFormatterView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let language = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec![
                    "Standard SQL",
                    "PostgreSQL",
                    "MySQL",
                    "SQLite",
                    "T-SQL",
                    "BigQuery",
                ]),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let case = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec!["upper", "lower", "preserve"]),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let indent = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec!["2", "4", "tab"]),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let input = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true).language("sql")
                .placeholder(i18n::t(lang, "tools.sql_formatter.input_title"))
        });
        let output = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true).language("sql")
                .placeholder(i18n::t(lang, "tools.sql_formatter.output_title"))
        });
        Self {
            language,
            case,
            indent,
            input,
            output,
            minify: false,
            error: None,
        }
    }

    fn case(&self, cx: &gpui::App) -> KeywordCase {
        match self.case.read(cx).selected_value().copied() {
            Some("lower") => KeywordCase::Lower,
            Some("preserve") => KeywordCase::Preserve,
            _ => KeywordCase::Upper,
        }
    }

    fn indent(&self, cx: &gpui::App) -> Indent {
        match self.indent.read(cx).selected_value().copied() {
            Some("4") => Indent::Four,
            Some("tab") => Indent::Tab,
            _ => Indent::Two,
        }
    }

    pub fn run(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        let value = format(&text, self.case(cx), self.indent(cx), self.minify);
        self.error = None;
        self.output
            .update(cx, |state, cx| state.set_value(value, window, cx));
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.sql_formatter.language"),
                None,
                Select::new(&self.language)
                    .small()
                    .w(px(160.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.sql_formatter.keyword_case"),
                None,
                Select::new(&self.case)
                    .small()
                    .w(px(120.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.sql_formatter.indent"),
                None,
                Select::new(&self.indent)
                    .small()
                    .w(px(120.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.sql_formatter.caption_minify"),
                None,
                Switch::new("sql-minify")
                    .checked(self.minify)
                    .label(i18n::t(lang, "tools.sql_formatter.label_minify"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.sql_mut() {
                            view.minify = *checked;
                            cx.notify();
                        }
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
            config::header_action_disabled("sql-run", i18n::t(lang, "tools.sql_formatter.format"), Some("play"), false, cx, cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.sql_mut() {
                        view.run(window, cx);
                    }
                })),
            
            config::header_action("sql-copy", i18n::t(lang, "chrome.copy"), Some("copy"), cx, cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.sql_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                })),
            
        ];
        let output_text = self.output.read(cx).value().to_string();
        if let Some(send) =
            config::send_to_menu("sql-send", &output_text, "sql_formatter", cx)
        {
            actions.push(send);
        }

        let half = ((crate::ui::tools::config::viewport_size(window).0 - 300.) / 2.).max(180.);
        let split = gpui::component::h_resizable("sql-split")
            .child(
                gpui::component::resizable_panel()
                    .size(px(half))
                    .child(pane(
                        i18n::t(lang, "tools.sql_formatter.input_title").to_string(),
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
                            i18n::t(lang, "tools.sql_formatter.output_title").to_string(),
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
            .id("sql-formatter")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.sql_formatter.section_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}
