//! 时间戳转换器（M4）：Unix 秒/毫秒/微秒/纳秒、ISO 8601、时区。
//!
//! 输入与时区在配置区；主区只保留结果面板。输入 / 时区变化立即重算
//! （Tauri `useMemo` 同语义），结果按 `ToolOutput.extra` 的九个字段分行展示。

// 结果区「错误 / 空态 / 列表」三态用 if let 链比 map_or_else 更直观。
#![allow(clippy::option_if_let_else)]

use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::{ActiveTheme, Icon, IndexPath, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Subscription, Task, Window, div, px,
};
use qraft_core::ToolInput;

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 结果行顺序与字段键（与后端 `extra` 一致）。
const RESULT_FIELDS: [(&str, &str); 9] = [
    ("unix_seconds", "tools.timestamp_converter.unix_seconds"),
    ("unix_millis", "tools.timestamp_converter.unix_millis"),
    ("iso8601", "tools.timestamp_converter.iso8601"),
    ("local", "tools.timestamp_converter.local_time"),
    ("relative", "tools.timestamp_converter.relative_time"),
    ("utc_offset", "tools.timestamp_converter.utc_offset"),
    ("weekday_index", "tools.timestamp_converter.weekday"),
    ("day_of_year", "tools.timestamp_converter.day_of_year"),
    ("iso_week", "tools.timestamp_converter.iso_week"),
];

pub struct TimestampConverterView {
    input: gpui::Entity<InputState>,
    timezone: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    results: Vec<(String, String)>,
    /// 复制全部时使用后端的整段文本。
    raw: String,
    loading: bool,
    error: Option<String>,
    task: Option<Task<()>>,
    run_seq: u64,
    _subs: Vec<Subscription>,
}

impl TimestampConverterView {
    /// 跨工具 handoff：写入待转换的时间戳。
    pub fn set_handoff_text(
        &self,
        text: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.input
            .update(cx, |state, cx| state.set_value(text, window, cx));
        cx.notify();
    }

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
        let input_sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.timestamp_mut()
                {
                    view.convert(window, cx);
                }
            },
        );
        let timezone_sub = cx.subscribe_in(
            &timezone,
            window,
            |this: &mut ToolView,
             _,
             _: &SelectEvent<SearchableVec<&'static str>>,
             window,
             cx| {
                if let Some(view) = this.timestamp_mut() {
                    view.convert(window, cx);
                }
            },
        );
        Self {
            input,
            timezone,
            results: Vec::new(),
            raw: String::new(),
            loading: false,
            error: None,
            task: None,
            run_seq: 0,
            _subs: vec![input_sub, timezone_sub],
        }
    }

    pub fn convert(&mut self, window: &Window, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        if text.trim().is_empty() {
            self.results.clear();
            self.raw.clear();
            self.error = None;
            self.loading = false;
            cx.notify();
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
        self.run_seq += 1;
        let seq = self.run_seq;
        self.loading = true;
        self.error = None;
        cx.notify();
        let timezone_label = timezone.clone();
        let input = ToolInput {
            text: Some(text),
            file_path: None,
            params: std::collections::HashMap::from([(
                "timezone".to_string(),
                serde_json::json!(timezone),
            )]),
        };
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = service.execute("timestamp_converter", input).await;
            let _ = this.update_in(async_cx, |this, _, cx| {
                let Some(view) = this.timestamp_mut() else {
                    return;
                };
                if view.run_seq != seq {
                    return;
                }
                view.loading = false;
                view.task = None;
                match result {
                    Ok(output) => {
                        let lang = i18n::current();
                        let mut rows = Vec::new();
                        if let Some(extra) = output.extra.as_ref().and_then(|v| v.as_object()) {
                            for (key, label_key) in RESULT_FIELDS {
                                if let Some(value) = extra.get(key) {
                                    let text = value
                                        .as_str()
                                        .map_or_else(|| value.to_string(), str::to_string);
                                    let label = if key == "local" {
                                        i18n::t_with(
                                            lang,
                                            label_key,
                                            &[("tz", &timezone_label)],
                                        )
                                    } else {
                                        i18n::t(lang, label_key).to_string()
                                    };
                                    rows.push((label, text));
                                }
                            }
                        }
                        view.results = rows;
                        view.raw = output.text;
                        view.error = None;
                    }
                    Err(error) => {
                        view.results.clear();
                        view.raw.clear();
                        view.error = Some(error.to_string());
                    }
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
    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.timestamp_converter.input"),
                Some(i18n::t(lang, "tools.timestamp_converter.input_hint")),
                Input::new(&self.input)
                    .small()
                    .w(px(320.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.timestamp_converter.timezone"),
                Some(i18n::t(lang, "tools.timestamp_converter.timezone_hint")),
                Select::new(&self.timezone)
                    .small()
                    .w(px(160.))
                    .into_any_element(),
                cx,
            ),
        ];

        let actions = vec![
            config::header_action(
                "ts-now",
                i18n::t(lang, "tools.timestamp_converter.now_btn"),
                Some("play"),
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.timestamp_mut() {
                        view.now(window, cx);
                    }
                }),
            ),
            config::header_action(
                "ts-copy",
                i18n::t(lang, "tools.timestamp_converter.copy"),
                Some("copy"),
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.timestamp_mut()
                        && !view.raw.is_empty()
                    {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(view.raw.clone()));
                    }
                }),
            ),
        ];

        let body: gpui::AnyElement = if let Some(error) = self.error.as_ref() {
            config::error_banner(error, cx)
        } else if self.results.is_empty() {
            config::empty_hint(i18n::t(lang, "tools.timestamp_converter.empty_state"), cx)
        } else {
            div()
                .id("ts-results")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .p(px(8.))
                .children(
                    self.results
                        .iter()
                        .enumerate()
                        .map(|(index, (label, value))| {
                            let copy_text = value.clone();
                            div()
                                .id(gpui::SharedString::from(format!("ts-result-{index}")))
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .rounded(px(5.))
                                .px(px(10.))
                                .py(px(8.))
                                .child(
                                    div()
                                        .w(px(132.))
                                        .flex_shrink_0()
                                        .text_size(px(11.))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(theme.muted_foreground)
                                        .child(label.clone()),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .font_family(theme.mono_font_family.clone())
                                        .text_size(px(13.))
                                        .text_color(theme.foreground)
                                        .child(value.clone()),
                                )
                                .child(
                                    div()
                                        .id(gpui::SharedString::from(format!("ts-copy-{index}")))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .size(px(22.))
                                        .rounded(px(4.))
                                        .cursor_pointer()
                                        .hover(move |style| style.bg(theme.secondary))
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            cx.write_to_clipboard(
                                                gpui::ClipboardItem::new_string(copy_text.clone()),
                                            );
                                        }))
                                        .child(
                                            Icon::empty()
                                                .path(crate::ui::icon_path("copy"))
                                                .size(px(13.))
                                                .text_color(theme.muted_foreground),
                                        ),
                                )
                        }),
                )
                .into_any_element()
        };

        let output_pane = config::text_pane(
            i18n::t(lang, "tools.timestamp_converter.result_title").to_string(),
            actions,
            body,
            cx,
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
            .child(div().flex_1().min_h_0().child(output_pane))
            .into_any_element()
    }
}
