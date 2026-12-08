//! SQL 格式化（GPUI 视图）：调用 `logic::sql_fmt` 的 sqlformat 实现。
//!
//! 对齐 Tauri 版：输入、方言、关键字大小写、缩进与压缩任一变化后 200ms
//! 防抖重算，结果直接写右侧只读编辑器，不再提供显式「格式化」按钮；
//! `Ctrl+Enter` 只作为立即执行的快捷键。

use std::time::Duration;

use gpui::component::input::{Editor, EditorState, InputEvent};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyWindowHandle, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Subscription, Task, Window, div, px,
};

use crate::i18n::{self, Lang};
use crate::logic::sql_fmt::{self, Indent, KeywordCase, SqlDialect};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 输入 / 配置变化后的自动格式化延迟（与 Tauri 的 200ms 防抖一致）。
const FORMAT_DEBOUNCE_MS: u64 = 200;

pub struct SqlFormatterView {
    language: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    /// 方言下拉的本地化标签，用于把选中项映射回枚举。
    dialect_labels: [&'static str; 12],
    case: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    indent: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    input: gpui::Entity<EditorState>,
    output: gpui::Entity<EditorState>,
    error: Option<String>,
    minify: bool,
    debounce: Option<Task<()>>,
    run_seq: u64,
    window_handle: AnyWindowHandle,
    _subs: Vec<Subscription>,
}

impl SqlFormatterView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let dialect_labels = SqlDialect::ALL.map(|dialect| i18n::t(lang, dialect.i18n_key()));
        let language = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(dialect_labels.to_vec()),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let case = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec![
                    i18n::t(lang, "tools.sql_formatter.case_upper"),
                    i18n::t(lang, "tools.sql_formatter.case_lower"),
                    i18n::t(lang, "tools.sql_formatter.case_preserve"),
                ]),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let indent = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec![
                    i18n::t(lang, "tools.sql_formatter.indent_2"),
                    i18n::t(lang, "tools.sql_formatter.indent_4"),
                    i18n::t(lang, "tools.sql_formatter.indent_tab"),
                ]),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let input = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(true)
                .language("sql")
                .placeholder(i18n::t(lang, "tools.sql_formatter.input_title"))
        });
        let output = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(true)
                .language("sql")
                .placeholder(i18n::t(lang, "tools.sql_formatter.output_title"))
        });

        let input_sub = cx.subscribe(&input, |this: &mut ToolView, _, event: &InputEvent, cx| {
            if let Some(view) = this.sql_mut() {
                match event {
                    InputEvent::Change => view.schedule_run(cx),
                    InputEvent::PressEnter {
                        secondary: true, ..
                    } => view.run_now(cx),
                    _ => {}
                }
            }
        });
        let language_sub = cx.subscribe(
            &language,
            |this: &mut ToolView, _, _: &SelectEvent<SearchableVec<&'static str>>, cx| {
                if let Some(view) = this.sql_mut() {
                    view.schedule_run(cx);
                }
            },
        );
        let case_sub = cx.subscribe(
            &case,
            |this: &mut ToolView, _, _: &SelectEvent<SearchableVec<&'static str>>, cx| {
                if let Some(view) = this.sql_mut() {
                    view.schedule_run(cx);
                }
            },
        );
        let indent_sub = cx.subscribe(
            &indent,
            |this: &mut ToolView, _, _: &SelectEvent<SearchableVec<&'static str>>, cx| {
                if let Some(view) = this.sql_mut() {
                    view.schedule_run(cx);
                }
            },
        );

        Self {
            language,
            dialect_labels,
            case,
            indent,
            input,
            output,
            error: None,
            minify: false,
            debounce: None,
            run_seq: 0,
            window_handle: window.window_handle(),
            _subs: vec![input_sub, language_sub, case_sub, indent_sub],
        }
    }

    fn dialect(&self, cx: &gpui::App) -> SqlDialect {
        let Some(selected) = self.language.read(cx).selected_value().copied() else {
            return SqlDialect::StandardSql;
        };
        self.dialect_labels
            .iter()
            .position(|label| *label == selected)
            .and_then(|index| SqlDialect::ALL.get(index).copied())
            .unwrap_or(SqlDialect::StandardSql)
    }

    fn case(&self, cx: &gpui::App) -> KeywordCase {
        match self.case.read(cx).selected_index(cx).map(|index| index.row) {
            Some(1) => KeywordCase::Lower,
            Some(2) => KeywordCase::Preserve,
            _ => KeywordCase::Upper,
        }
    }

    fn indent(&self, cx: &gpui::App) -> Indent {
        match self.indent.read(cx).selected_index(cx).map(|index| index.row) {
            Some(1) => Indent::Four,
            Some(2) => Indent::Tab,
            _ => Indent::Two,
        }
    }

    /// 200ms 防抖；新事件取消上一拍，只保留最后一次输入状态。
    fn schedule_run(&mut self, cx: &Context<ToolView>) {
        self.run_seq = self.run_seq.wrapping_add(1);
        let seq = self.run_seq;
        let handle = self.window_handle;
        self.debounce.take();
        self.debounce = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(FORMAT_DEBOUNCE_MS))
                .await;
            let _ = handle.update(cx, |_, window, cx| {
                let _ = this.update(cx, |this: &mut ToolView, cx| {
                    if let Some(view) = this.sql_mut()
                        && view.run_seq == seq
                    {
                        view.run(window, cx);
                    }
                });
            });
        }));
    }

    /// `Ctrl+Enter` 立即执行：取消尚未触发的防抖任务。
    fn run_now(&mut self, cx: &Context<ToolView>) {
        self.run_seq = self.run_seq.wrapping_add(1);
        let seq = self.run_seq;
        self.debounce.take();
        let handle = self.window_handle;
        cx.spawn(async move |this, cx| {
            let _ = handle.update(cx, |_, window, cx| {
                let _ = this.update(cx, |this: &mut ToolView, cx| {
                    if let Some(view) = this.sql_mut()
                        && view.run_seq == seq
                    {
                        view.run(window, cx);
                    }
                });
            });
        })
        .detach();
    }

    /// 按当前输入与配置格式化；空输入清空输出，失败走统一错误条并保留上次结果。
    pub fn run(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        if text.trim().is_empty() {
            self.output
                .update(cx, |state, cx| state.set_value("", window, cx));
            self.error = None;
            cx.notify();
            return;
        }

        match sql_fmt::format(
            &text,
            self.dialect(cx),
            self.case(cx),
            self.indent(cx),
            self.minify,
        ) {
            Ok(value) => {
                self.output
                    .update(cx, |state, cx| state.set_value(value, window, cx));
                self.error = None;
            }
            Err(message) => {
                self.error = Some(i18n::t_with(
                    i18n::current(),
                    "tools.sql_formatter.format_failed",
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
                            view.schedule_run(cx);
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

        let mut actions = vec![config::header_action(
            "sql-copy",
            i18n::t(lang, "chrome.copy"),
            Some("copy"),
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.sql_mut() {
                    let value = view.output.read(cx).value().to_string();
                    if !value.is_empty() {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                    }
                }
            }),
        )];
        let output_text = self.output.read(cx).value().to_string();
        if let Some(send) = config::send_to_menu("sql-send", &output_text, "sql_formatter", cx) {
            actions.push(send);
        }

        let half = ((crate::ui::tools::config::viewport_size(window).0 - 300.) / 2.).max(180.);
        let split =
            gpui::component::h_resizable("sql-split")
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
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .when_some(self.error.as_deref(), |this, error| {
                                        this.child(
                                            div()
                                                .id("sql-error-scroll")
                                                .flex_shrink_0()
                                                .overflow_y_scroll()
                                                .child(config::error_banner(error, cx)),
                                        )
                                    })
                                    .child(
                                        div().flex_1().min_h_0().w_full().child(
                                            Editor::new(&self.output)
                                                .readonly(true)
                                                .h_full()
                                                .w_full(),
                                        ),
                                    ),
                            ),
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
