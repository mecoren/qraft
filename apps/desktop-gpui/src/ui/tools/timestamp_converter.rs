//! 时间戳转换器（M4）：Unix 秒/毫秒/微秒/纳秒、ISO 8601、时区。
//!
//! 输入与时区在配置区，另带每秒刷新的「当前时间」横幅（秒 / 毫秒 + 复制）；
//! 主要结果行顺序、时区清单与默认值（local）对齐 Tauri `TimestampConverter.tsx`。

// 结果区「错误 / 空态 / 列表」三态用 if let 链比 map_or_else 更直观。
#![allow(clippy::option_if_let_else)]

use std::time::Duration;

use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::{ActiveTheme, Icon, IndexPath, Sizable};
use gpui::{
    AnyElement, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Subscription, Task, Window, div, px,
};
use qraft_core::ToolInput;

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 常用时区（与 Tauri `COMMON_TIMEZONES` 一致；不含首项 `local`）。
const TIMEZONES: [&str; 20] = [
    "UTC",
    "Asia/Shanghai",
    "Asia/Hong_Kong",
    "Asia/Taipei",
    "Asia/Singapore",
    "Asia/Tokyo",
    "Asia/Seoul",
    "Asia/Kolkata",
    "Asia/Dubai",
    "Europe/London",
    "Europe/Paris",
    "Europe/Berlin",
    "Europe/Moscow",
    "America/New_York",
    "America/Chicago",
    "America/Denver",
    "America/Los_Angeles",
    "America/Sao_Paulo",
    "Australia/Sydney",
    "Pacific/Auckland",
];

/// 结果行顺序与字段键（与后端 `extra` 一致；顺序对齐 Tauri 结果表）。
const RESULT_FIELDS: [(&str, &str); 9] = [
    ("unix_seconds", "tools.timestamp_converter.unix_seconds"),
    ("unix_millis", "tools.timestamp_converter.unix_millis"),
    ("iso8601", "tools.timestamp_converter.iso8601"),
    ("local", "tools.timestamp_converter.local_time"),
    ("utc_offset", "tools.timestamp_converter.utc_offset"),
    ("weekday_index", "tools.timestamp_converter.weekday"),
    ("day_of_year", "tools.timestamp_converter.day_of_year"),
    ("iso_week", "tools.timestamp_converter.iso_week"),
    ("relative", "tools.timestamp_converter.relative_time"),
];

/// ISO 星期序号（1=周一 … 7=周日）→ 本地化星期名。
fn weekday_label(lang: Lang, value: Option<i64>) -> Option<String> {
    let key = match value? {
        1 => "tools.timestamp_converter.weekday_long_mon",
        2 => "tools.timestamp_converter.weekday_long_tue",
        3 => "tools.timestamp_converter.weekday_long_wed",
        4 => "tools.timestamp_converter.weekday_long_thu",
        5 => "tools.timestamp_converter.weekday_long_fri",
        6 => "tools.timestamp_converter.weekday_long_sat",
        7 => "tools.timestamp_converter.weekday_long_sun",
        _ => return None,
    };
    Some(i18n::t(lang, key).to_string())
}

/// 「相对时间」：后端 `relative_seconds` 是 `now - target`（过去为正），
/// 取反成 `Intl.RelativeTimeFormat` 语义（过去为负）后本地化。
fn relative_label(lang: Lang, extra: &serde_json::Map<String, serde_json::Value>) -> Option<String> {
    let delta = extra.get("relative_seconds")?.as_i64()?;
    Some(format_relative(lang, -delta))
}

/// 在所选时区计算星期（Tauri 在前端按 IANA 时区计算；后端 `weekday_index`
/// 是 UTC 语义，跨日时区会差一天）。
fn weekday_in_timezone(
    extra: &serde_json::Map<String, serde_json::Value>,
    timezone: &str,
    lang: Lang,
) -> Option<String> {
    use chrono::Datelike as _;

    let millis = extra.get("unix_millis")?.as_i64()?;
    let utc = chrono::DateTime::<chrono::Utc>::from_timestamp_millis(millis)?;
    let weekday = if timezone == "local" {
        utc.with_timezone(&chrono::Local).weekday().number_from_monday()
    } else {
        let zone = timezone.parse::<chrono_tz::Tz>().ok()?;
        utc.with_timezone(&zone).weekday().number_from_monday()
    };
    weekday_label(lang, Some(i64::from(weekday)))
}

/// 按最大合适单位四舍五入并本地化；覆盖 `Intl` `numeric: "auto"` 的
/// now / yesterday / last week 等特例。
#[allow(clippy::cast_precision_loss)] // 相对时间只用于展示，秒级精度足够
fn format_relative(lang: Lang, seconds: i64) -> String {
    if seconds == 0 {
        return i18n::t(lang, "tools.timestamp_converter.relative_now").to_string();
    }
    let abs = seconds.abs();
    let (unit, divisor) = if abs >= 31_557_600 {
        ("year", 31_557_600_i64)
    } else if abs >= 2_592_000 {
        ("month", 2_592_000)
    } else if abs >= 604_800 {
        ("week", 604_800)
    } else if abs >= 86_400 {
        ("day", 86_400)
    } else if abs >= 3_600 {
        ("hour", 3_600)
    } else if abs >= 60 {
        ("minute", 60)
    } else {
        ("second", 1)
    };
    let value = (seconds as f64 / divisor as f64).round();
    let past = seconds < 0;

    if matches!(value, -1.0 | 1.0) {
        let special = match (unit, past) {
            ("day", true) => Some("relative_yesterday"),
            ("day", false) => Some("relative_tomorrow"),
            ("week", true) => Some("relative_last_week"),
            ("week", false) => Some("relative_next_week"),
            ("month", true) => Some("relative_last_month"),
            ("month", false) => Some("relative_next_month"),
            ("year", true) => Some("relative_last_year"),
            ("year", false) => Some("relative_next_year"),
            _ => None,
        };
        if let Some(suffix) = special {
            return i18n::t(
                lang,
                &format!("tools.timestamp_converter.{suffix}"),
            )
            .to_string();
        }
    }

    let direction = if past { "past" } else { "future" };
    i18n::t_with(
        lang,
        &format!("tools.timestamp_converter.relative_{unit}_{direction}"),
        &[("value", &format!("{:.0}", value.abs()))],
    )
}

pub struct TimestampConverterView {
    input: gpui::Entity<InputState>,
    timezone: gpui::Entity<SelectState<SearchableVec<String>>>,
    /// 时区下拉首项「本地时区」的展示文案（选择后映射回 `local`）。
    local_label: String,
    results: Vec<(String, String)>,
    /// 复制全部时使用后端的整段文本。
    raw: String,
    loading: bool,
    error: Option<String>,
    /// 后端 `OutputMeta`：输入字节数与耗时（结果标题栏 meta）。
    meta: Option<(usize, u64)>,
    /// 当前时间横幅（毫秒），每秒刷新。
    now_millis: i64,
    task: Option<Task<()>>,
    clock_task: Option<Task<()>>,
    run_seq: u64,
    _subs: Vec<Subscription>,
}

impl TimestampConverterView {
    /// 跨工具 handoff：写入待转换的时间戳。
    pub fn set_handoff_text(&self, text: String, window: &mut Window, cx: &mut Context<ToolView>) {
        self.input
            .update(cx, |state, cx| state.set_value(text, window, cx));
        cx.notify();
    }

    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.timestamp_converter.input_placeholder"))
        });
        let local_label = iana_time_zone::get_timezone().map_or_else(
            |_| i18n::t(lang, "tools.timestamp_converter.tz_local").to_string(),
            |timezone| {
                format!(
                    "{} ({timezone})",
                    i18n::t(lang, "tools.timestamp_converter.tz_local")
                )
            },
        );
        let timezone_items = std::iter::once(local_label.clone())
            .chain(TIMEZONES.iter().map(ToString::to_string))
            .collect::<Vec<String>>();
        let timezone = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(timezone_items),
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
                    && let Some(view) = this.timestamp_mut()
                {
                    view.convert(window, cx);
                }
            },
        );
        let timezone_sub = cx.subscribe_in(
            &timezone,
            window,
            |this: &mut ToolView, _, _: &SelectEvent<SearchableVec<String>>, window, cx| {
                if let Some(view) = this.timestamp_mut() {
                    view.convert(window, cx);
                }
            },
        );
        let mut view = Self {
            input,
            timezone,
            local_label,
            results: Vec::new(),
            raw: String::new(),
            loading: false,
            error: None,
            meta: None,
            now_millis: now_millis(),
            task: None,
            clock_task: None,
            run_seq: 0,
            _subs: vec![input_sub, timezone_sub],
        };
        // 当前时间横幅每秒刷新；实体销毁时任务因 update 失败自行退出。
        view.start_clock(window, cx);
        view
    }

    /// 启动每秒时钟（幂等）。
    fn start_clock(&mut self, window: &Window, cx: &Context<ToolView>) {
        if self.clock_task.is_some() {
            return;
        }
        self.clock_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            loop {
                async_cx
                    .background_executor()
                    .timer(Duration::from_secs(1))
                    .await;
                let alive = this
                    .update_in(async_cx, |this, _window, cx| {
                        if let Some(view) = this.timestamp_mut() {
                            view.now_millis = now_millis();
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        }));
    }

    /// 当前工具是否可见；切走后停止时钟，切回时恢复。
    pub fn set_active(&mut self, active: bool, window: &Window, cx: &Context<ToolView>) {
        if active {
            self.start_clock(window, cx);
        } else {
            self.clock_task = None;
        }
    }

    /// 时区下拉当前值；首项展示文案映射回 `local`。
    fn timezone_id(&self, cx: &Context<ToolView>) -> String {
        let selected = self
            .timezone
            .read(cx)
            .selected_value()
            .map_or("local", String::as_str);
        if selected == self.local_label || selected == "local" {
            "local".to_string()
        } else {
            selected.to_string()
        }
    }

    pub fn convert(&mut self, window: &Window, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        if text.trim().is_empty() {
            self.results.clear();
            self.raw.clear();
            self.error = None;
            self.meta = None;
            self.loading = false;
            cx.notify();
            return;
        }
        let timezone = self.timezone_id(cx);
        let timezone_label = if timezone == "local" {
            self.local_label.clone()
        } else {
            timezone.clone()
        };
        let Some(service) = crate::service::tools::ToolService::global() else {
            self.error = Some(
                i18n::t(i18n::current(), "tools.common.service_unavailable").to_string(),
            );
            cx.notify();
            return;
        };
        self.run_seq += 1;
        let seq = self.run_seq;
        self.loading = true;
        self.error = None;
        cx.notify();
        let weekday_timezone = timezone.clone();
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
                                    let text = match key {
                                        "weekday_index" => weekday_in_timezone(
                                            extra,
                                            &weekday_timezone,
                                            lang,
                                        )
                                        .or_else(|| weekday_label(lang, value.as_i64()))
                                        .unwrap_or_else(|| value.to_string()),
                                        "relative" => relative_label(lang, extra)
                                            .unwrap_or_else(|| value.to_string()),
                                        _ => value.as_str().map_or_else(
                                            || value.to_string(),
                                            str::to_string,
                                        ),
                                    };
                                    let label = if key == "local" {
                                        i18n::t_with(lang, label_key, &[("tz", &timezone_label)])
                                    } else {
                                        i18n::t(lang, label_key).to_string()
                                    };
                                    rows.push((label, text));
                                }
                            }
                        }
                        view.results = rows;
                        view.raw = output.text;
                        view.meta = output
                            .meta
                            .as_ref()
                            .map(|meta| (meta.input_bytes, meta.duration_ms));
                        view.error = None;
                    }
                    Err(error) => {
                        view.results.clear();
                        view.raw.clear();
                        view.meta = None;
                        view.error = Some(error.to_string());
                    }
                }
                cx.notify();
            });
        }));
    }

    pub fn now(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.input.update(cx, |state, cx| {
            state.set_value(now_millis().to_string(), window, cx);
        });
        self.convert(window, cx);
    }

    /// 当前时间横幅：秒 / 毫秒与本地时间文本，复制毫秒（与 Tauri `NowBanner` 一致）。
    fn render_now_banner(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let seconds = (self.now_millis / 1000).to_string();
        let millis = self.now_millis.to_string();
        let local_text = chrono::DateTime::<chrono::Utc>::from_timestamp_millis(self.now_millis)
            .map_or_else(String::new, |utc| {
                utc.with_timezone(&chrono::Local)
                    .format("%Y-%m-%d %H:%M:%S")
                    .to_string()
            });
        let copy_text = millis.clone();
        let control = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(4.))
                    .font_family(theme.mono_font_family.clone())
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.foreground)
                    .child(seconds)
                    .child(
                        div()
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(theme.muted_foreground)
                            .child(i18n::t(
                                lang,
                                "tools.timestamp_converter.unix_seconds_short",
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(4.))
                    .font_family(theme.mono_font_family.clone())
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(millis)
                    .child(
                        div()
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(theme.muted_foreground)
                            .child(i18n::t(lang, "tools.timestamp_converter.unix_millis_short")),
                    ),
            )
            .child(
                div()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(local_text),
            )
            .child(config::header_action(
                "ts-now-copy",
                i18n::t(lang, "tools.timestamp_converter.copy"),
                Some("copy"),
                cx,
                cx.listener(move |_: &mut ToolView, _, _, cx| {
                    crate::ui::toast_bus::copy(copy_text.clone(), cx);
                }),
            ))
            .into_any_element();
        config::config_row(
            i18n::t(lang, "tools.timestamp_converter.caption_now"),
            None,
            control,
            cx,
        )
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let rows = vec![
            self.render_now_banner(lang, cx),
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
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Select::new(&self.timezone)
                            .small()
                            .w(px(200.))
                            .into_any_element(),
                    )
                    .children(self.loading.then(|| {
                        div()
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(theme.muted_foreground)
                            .child(i18n::t(lang, "tools.timestamp_converter.converting"))
                            .into_any_element()
                    }))
                    .into_any_element(),
                cx,
            ),
        ];

        let mut actions: Vec<gpui::AnyElement> = Vec::new();
        if let Some((input_bytes, duration_ms)) = self.meta {
            actions.push(
                div()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t_with(
                        lang,
                        "tools.timestamp_converter.bytes_unit",
                        &[
                            ("count", &input_bytes.to_string()),
                            ("ms", &duration_ms.to_string()),
                        ],
                    ))
                    .into_any_element(),
            );
        }
        actions.push(config::header_action(
            "ts-now",
            i18n::t(lang, "tools.timestamp_converter.now_btn"),
            Some("play"),
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.timestamp_mut() {
                    view.now(window, cx);
                }
            }),
        ));
        actions.push(config::header_action(
            "ts-copy",
            i18n::t(lang, "tools.timestamp_converter.copy"),
            Some("copy"),
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.timestamp_mut()
                    && !view.raw.is_empty()
                {
                    crate::ui::toast_bus::copy(view.raw.clone(), cx);
                }
            }),
        ));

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
                                .rounded(px(6.))
                                .px(px(10.))
                                .py(px(8.))
                                .child(
                                    div()
                                        .w(px(132.))
                                        .flex_shrink_0()
                                        .text_size(gpui::rems(12.0 / 15.0))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(theme.muted_foreground)
                                        .child(label.clone()),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .font_family(theme.mono_font_family.clone())
                                        .text_size(gpui::rems(1.0))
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
                                        .rounded(px(6.))
                                        .cursor_pointer()
                                        .hover(move |style| style.bg(theme.accent))
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            crate::ui::toast_bus::copy(copy_text.clone(), cx);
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

/// 当前 Unix 毫秒数。
fn now_millis() -> i64 {
    i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_millis()),
    )
    .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;

    #[test]
    fn relative_units_and_direction_are_localized() {
        assert_eq!(format_relative(Lang::ZhCn, 0), "现在");
        assert_eq!(format_relative(Lang::ZhCn, -7200), "2 小时前");
        assert_eq!(format_relative(Lang::ZhCn, 7200), "2 小时后");
        assert_eq!(format_relative(Lang::EnUs, -172_800), "2 days ago");
        assert_eq!(format_relative(Lang::EnUs, -86_400), "yesterday");
        assert_eq!(format_relative(Lang::EnUs, 86_400), "tomorrow");
        assert_eq!(format_relative(Lang::EnUs, -604_800), "last week");
        assert_eq!(format_relative(Lang::EnUs, -31_557_600), "last year");
    }

    #[test]
    fn weekday_names_follow_language() {
        assert_eq!(weekday_label(Lang::ZhCn, Some(2)).as_deref(), Some("星期二"));
        assert_eq!(weekday_label(Lang::EnUs, Some(7)).as_deref(), Some("Sunday"));
        assert_eq!(weekday_label(Lang::EnUs, Some(9)), None);
    }

    #[test]
    fn weekday_is_computed_in_selected_timezone() {
        // 2023-07-24T20:00:00Z：UTC 周一，Asia/Shanghai 已跨到周二。
        let extra = serde_json::json!({ "unix_millis": 1_690_228_800_000_i64 })
            .as_object()
            .cloned()
            .expect("object");
        assert_eq!(
            weekday_in_timezone(&extra, "UTC", Lang::EnUs).as_deref(),
            Some("Monday")
        );
        assert_eq!(
            weekday_in_timezone(&extra, "Asia/Shanghai", Lang::EnUs).as_deref(),
            Some("Tuesday")
        );
    }
}
