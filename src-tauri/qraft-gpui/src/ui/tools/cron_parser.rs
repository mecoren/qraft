//! Cron 表达式解析（M3）：5/6 段、未来执行时间。

use chrono::Local;
use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Input, InputState, Textarea, TextareaState};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window, div,
    px,
};

use crate::i18n::{self, Lang};
use crate::logic::cron::Schedule;
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct CronParserView {
    expression: gpui::Entity<InputState>,
    count: gpui::Entity<InputState>,
    output: gpui::Entity<TextareaState>,
    include_seconds: bool,
    error: Option<String>,
}

impl CronParserView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let expression = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("* * * * *")
                .default_value("*/5 * * * *")
        });
        let count = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("10")
                .default_value("10")
        });
        let output = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.cron_parser.empty_hint"))
        });
        Self {
            expression,
            count,
            output,
            include_seconds: false,
            error: None,
        }
    }

    pub fn run(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let expression = self.expression.read(cx).value().to_string();
        let count = self
            .count
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(10)
            .clamp(1, 100);
        self.error = None;
        match Schedule::parse(&expression, self.include_seconds) {
            Ok(schedule) => {
                let upcoming = schedule.upcoming(Local::now(), count);
                let text = upcoming
                    .iter()
                    .map(|time| time.format("%Y-%m-%d %H:%M:%S").to_string())
                    .collect::<Vec<_>>()
                    .join("\n");
                self.output
                    .update(cx, |state, cx| state.set_value(text, window, cx));
            }
            Err(error) => {
                self.error = Some(i18n::t(Lang::ZhCn, error.0).to_string());
            }
        }
        cx.notify();
    }

    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.cron_parser.expression_label"),
                None,
                Input::new(&self.expression)
                    .small()
                    .w(px(280.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.cron_parser.caption_seconds"),
                None,
                Switch::new("cron-seconds")
                    .checked(self.include_seconds)
                    .label(i18n::t(lang, "tools.cron_parser.include_seconds"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.cron_mut() {
                            view.include_seconds = *checked;
                            cx.notify();
                        }
                    }))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.cron_parser.caption_count"),
                None,
                Input::new(&self.count)
                    .small()
                    .w(px(96.))
                    .into_any_element(),
                cx,
            ),
        ];

        let actions = vec![
            Button::new("cron-run")
                .small()
                .primary()
                .label(i18n::t(lang, "tools.cron_parser.parse"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.cron_mut() {
                        view.run(window, cx);
                    }
                }))
                .into_any_element(),
            Button::new("cron-copy")
                .small()
                .ghost()
                .label(i18n::t(lang, "chrome.copy"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.cron_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                }))
                .into_any_element(),
        ];
        let header = config::pane_header(
            i18n::t(lang, "tools.cron_parser.upcoming_dates").to_string(),
            actions,
            theme.border,
            theme.popover,
        );
        let body = self.error.as_ref().map_or_else(
            || {
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(Textarea::new(&self.output).readonly(true).h_full().w_full())
                    .into_any_element()
            },
            |error| config::error_banner(error, cx),
        );

        div()
            .id("cron-parser")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.cron_parser.section_hint"),
                rows,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(header)
                    .child(body),
            )
            .into_any_element()
    }
}
