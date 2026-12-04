//! 时间戳转换器（M4）：Unix 秒/毫秒/微秒/纳秒、ISO 8601、时区。

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Input, InputState, Textarea, TextareaState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectState};
use gpui::component::{ActiveTheme, Disableable, IndexPath, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Task, Window,
    div, px,
};
use qraft_core::ToolInput;

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct TimestampConverterView {
    input: gpui::Entity<InputState>,
    timezone: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    output: gpui::Entity<TextareaState>,
    loading: bool,
    error: Option<String>,
    task: Option<Task<()>>,
}

impl TimestampConverterView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.timestamp_converter.input_placeholder"))
        });
        let timezone = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec![
                    "local",
                    "UTC",
                    "Asia/Shanghai",
                    "Asia/Tokyo",
                    "Europe/London",
                    "America/New_York",
                ]),
                Some(IndexPath::default().row(1)),
                window,
                cx,
            )
        });
        let output = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.timestamp_converter.empty_state"))
        });
        Self {
            input,
            timezone,
            output,
            loading: false,
            error: None,
            task: None,
        }
    }

    pub fn convert(&mut self, window: &Window, cx: &mut Context<ToolView>) {
        if self.loading {
            return;
        }
        let text = self.input.read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        let timezone = self
            .timezone
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or("UTC")
            .to_string();
        let Some(service) = crate::service::tools::ToolService::global() else {
            self.error = Some("工具执行服务初始化失败".into());
            cx.notify();
            return;
        };
        self.loading = true;
        self.error = None;
        cx.notify();
        let input = ToolInput {
            text: Some(text),
            file_path: None,
            params: std::collections::HashMap::from([(
                "timezone".to_string(),
                serde_json::json!(timezone),
            )]),
        };
        let output = self.output.clone();
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = service.execute("timestamp_converter", input).await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.timestamp_mut() else {
                    return;
                };
                view.loading = false;
                view.task = None;
                match result {
                    Ok(result) => output.update(cx, |state, cx| {
                        state.set_value(result.text, window, cx);
                    }),
                    Err(error) => view.error = Some(error.to_string()),
                }
                cx.notify();
            });
        }));
    }

    pub fn now(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_secs());
        self.input
            .update(cx, |state, cx| state.set_value(now.to_string(), window, cx));
        self.convert(window, cx);
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.timestamp_converter.input"),
                None,
                Input::new(&self.input)
                    .small()
                    .w(px(320.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.timestamp_converter.timezone"),
                None,
                Select::new(&self.timezone)
                    .small()
                    .w(px(160.))
                    .into_any_element(),
                cx,
            ),
        ];

        let input_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(config::pane_header(
                i18n::t(lang, "tools.timestamp_converter.input").to_string(),
                Vec::new(),
                theme.border,
                theme.popover,
            ))
            .child(
                div()
                    .p(px(8.))
                    .child(Input::new(&self.input).small().w_full()),
            );

        let actions = vec![
            Button::new("ts-convert")
                .small()
                .primary()
                .label(if self.loading {
                    i18n::t(lang, "tools.timestamp_converter.converting")
                } else {
                    i18n::t(lang, "tools.timestamp_converter.convert")
                })
                .disabled(self.loading)
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.timestamp_mut() {
                        view.convert(window, cx);
                    }
                }))
                .into_any_element(),
            Button::new("ts-now")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.timestamp_converter.now_btn"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.timestamp_mut() {
                        view.now(window, cx);
                    }
                }))
                .into_any_element(),
            Button::new("ts-copy")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.timestamp_converter.copy"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.timestamp_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                }))
                .into_any_element(),
        ];
        let output_header = config::pane_header(
            i18n::t(lang, "tools.timestamp_converter.result_title").to_string(),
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
                    .child(Textarea::new(&self.output).readonly(true).h_full().w_full())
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

        let half = ((window.viewport_size().width.as_f32() - 300.) / 2.).max(180.);
        let split = gpui::component::h_resizable("ts-split")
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
            .id("timestamp-converter")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.timestamp_converter.section_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}
