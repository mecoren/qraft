//! Cron 表达式解析：5/6 段、时区、字段徽标、常用预设、自然语言描述、
//! 接下来 / 之前各 N 次执行时间。行为对齐 Tauri `CronParser.tsx`：
//! 表达式变化 300ms 防抖自动解析，时区与数量变化立即重算。

use chrono::{Local, Utc};
use chrono_tz::Tz;
use gpui::component::input::{Input, InputEvent, InputState, TextareaState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, Icon, IndexPath, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Subscription, Task, Window, div, px,
};

use crate::i18n::{self, Lang};
use crate::logic::cron::Schedule;
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 时区选项：`local` 跟随系统；其余与 Tauri 版同一列表。
const TIMEZONES: [&str; 18] = [
    "local",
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
];

/// 常用表达式预设（5 段；含秒模式自动补 `0 ` 秒位）。
const PRESETS: [(&str, &str); 8] = [
    ("* * * * *", "tools.cron_parser.preset_every_minute"),
    ("*/5 * * * *", "tools.cron_parser.preset_every_5_minutes"),
    ("0 * * * *", "tools.cron_parser.preset_hourly"),
    ("0 0 * * *", "tools.cron_parser.preset_daily"),
    ("0 9 * * 1-5", "tools.cron_parser.preset_weekday_morning"),
    ("0 0 * * 0", "tools.cron_parser.preset_weekly_sunday"),
    ("0 0 1 * *", "tools.cron_parser.preset_monthly"),
    ("0 0 1 1 *", "tools.cron_parser.preset_yearly"),
];

const WEEKDAY_KEYS: [&str; 7] = [
    "tools.cron_parser.weekday_sun",
    "tools.cron_parser.weekday_mon",
    "tools.cron_parser.weekday_tue",
    "tools.cron_parser.weekday_wed",
    "tools.cron_parser.weekday_thu",
    "tools.cron_parser.weekday_fri",
    "tools.cron_parser.weekday_sat",
];

pub struct CronParserView {
    expression: gpui::Entity<InputState>,
    count: gpui::Entity<InputState>,
    timezone: gpui::Entity<SelectState<SearchableVec<String>>>,
    upcoming: gpui::Entity<TextareaState>,
    previous: gpui::Entity<TextareaState>,
    include_seconds: bool,
    /// 时区下拉里「本地时区」的展示文案（选择后映射回 `local`）。
    local_label: String,
    description: Option<String>,
    error: Option<String>,
    debounce: Option<Task<()>>,
    run_seq: u64,
    window_handle: gpui::AnyWindowHandle,
    _expression_sub: Subscription,
    _count_sub: Subscription,
    _timezone_sub: Subscription,
}

impl CronParserView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let window_handle = window.window_handle();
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
        let local_label = i18n::t(lang, "tools.cron_parser.timezone_local").to_string();
        let timezone_items = std::iter::once(local_label.clone())
            .chain(TIMEZONES.iter().skip(1).map(ToString::to_string))
            .collect::<Vec<String>>();
        let timezone = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(timezone_items),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let upcoming = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.cron_parser.empty_hint"))
        });
        let previous = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.cron_parser.empty_hint"))
        });
        let expression_sub =
            cx.subscribe(&expression, |this: &mut ToolView, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.cron_mut()
                {
                    view.schedule_run(cx);
                }
            });
        let count_sub = cx.subscribe(&count, |this: &mut ToolView, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(view) = this.cron_mut()
            {
                view.schedule_run(cx);
            }
        });
        let timezone_sub = cx.subscribe(
            &timezone,
            |this: &mut ToolView, _, _: &SelectEvent<SearchableVec<String>>, cx| {
                if let Some(view) = this.cron_mut() {
                    view.schedule_run(cx);
                }
            },
        );
        let mut view = Self {
            expression,
            count,
            timezone,
            upcoming,
            previous,
            include_seconds: false,
            local_label,
            description: None,
            error: None,
            debounce: None,
            run_seq: 0,
            window_handle,
            _expression_sub: expression_sub,
            _count_sub: count_sub,
            _timezone_sub: timezone_sub,
        };
        // 打开即按默认表达式解析一次（Tauri 的 useEffect 首跑）。
        view.run(window, cx);
        view
    }

    /// 300ms 防抖后再解析；输入连续变化只保留最后一拍。
    fn schedule_run(&mut self, cx: &Context<ToolView>) {
        self.run_seq += 1;
        let seq = self.run_seq;
        let handle = self.window_handle;
        self.debounce = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(300))
                .await;
            let _ = handle.update(cx, |_, window, app| {
                let _ = this.update(app, |this: &mut ToolView, cx| {
                    if let Some(view) = this.cron_mut()
                        && view.run_seq == seq
                    {
                        view.run(window, cx);
                    }
                });
            });
        }));
    }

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

    /// 解析表达式并刷新描述 / 接下来 / 之前三块结果。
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
        let timezone = self.timezone_id(cx);
        self.error = None;
        self.description = None;

        let schedule = match Schedule::parse(&expression, self.include_seconds) {
            Ok(schedule) => schedule,
            Err(error) => {
                self.error = Some(i18n::t(i18n::current(), error.0).to_string());
                self.upcoming
                    .update(cx, |state, cx| state.set_value("", window, cx));
                self.previous
                    .update(cx, |state, cx| state.set_value("", window, cx));
                cx.notify();
                return;
            }
        };

        let lang = i18n::current();
        self.description = Some(describe(&expression, self.include_seconds, lang));

        let next = format_upcoming(&schedule, &timezone, count);
        let prev = format_previous(&schedule, &timezone, count);
        match (next, prev) {
            (Ok(next), Ok(prev)) => {
                self.upcoming.update(cx, |state, cx| {
                    state.set_value(next.join("\n"), window, cx);
                });
                self.previous.update(cx, |state, cx| {
                    state.set_value(prev.join("\n"), window, cx);
                });
            }
            (Err(message), _) | (_, Err(message)) => {
                self.error = Some(message);
            }
        }
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.cron_parser.caption_seconds"),
                Some(i18n::t(lang, "tools.cron_parser.include_seconds_hint")),
                Switch::new("cron-seconds")
                    .checked(self.include_seconds)
                    .label(i18n::t(lang, "tools.cron_parser.include_seconds"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, window, cx| {
                        if let Some(view) = this.cron_mut() {
                            view.include_seconds = *checked;
                            view.run(window, cx);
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
            config::config_row(
                i18n::t(lang, "tools.cron_parser.timezone_label"),
                Some(i18n::t(lang, "tools.cron_parser.timezone_hint")),
                Select::new(&self.timezone)
                    .small()
                    .w(px(220.))
                    .into_any_element(),
                cx,
            ),
        ];

        let parts = field_parts(
            self.expression.read(cx).value().as_ref(),
            self.include_seconds,
        );
        let field_labels = if self.include_seconds {
            [
                "tools.cron_parser.field_second",
                "tools.cron_parser.field_minute",
                "tools.cron_parser.field_hour",
                "tools.cron_parser.field_dom",
                "tools.cron_parser.field_month",
                "tools.cron_parser.field_dow",
            ]
            .as_slice()
        } else {
            [
                "tools.cron_parser.field_minute",
                "tools.cron_parser.field_hour",
                "tools.cron_parser.field_dom",
                "tools.cron_parser.field_month",
                "tools.cron_parser.field_dow",
            ]
            .as_slice()
        };
        let badges = parts
            .iter()
            .zip(field_labels)
            .map(|(part, label)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.secondary)
                    .px(px(6.))
                    .py(px(1.))
                    .child(
                        div()
                            .font_family(theme.mono_font_family.clone())
                            .text_size(px(11.))
                            .text_color(theme.foreground)
                            .child(part.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme.muted_foreground)
                            .child(i18n::t(lang, label)),
                    )
                    .into_any_element()
            })
            .collect::<Vec<_>>();

        let presets = PRESETS
            .iter()
            .map(|(preset, key)| {
                let expression = if self.include_seconds {
                    format!("0 {preset}")
                } else {
                    (*preset).to_string()
                };
                div()
                    .id(*preset)
                    .rounded_full()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.popover)
                    .px(px(10.))
                    .py(px(2.))
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .cursor_pointer()
                    .hover(move |style| style.bg(theme.accent).text_color(theme.foreground))
                    .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.cron_mut() {
                            view.expression
                                .update(cx, |state, cx| state.set_value(&expression, window, cx));
                            view.run(window, cx);
                        }
                    }))
                    .child(i18n::t(lang, key))
                    .into_any_element()
            })
            .collect::<Vec<_>>();

        let description = self.error.as_ref().map_or_else(
            || {
                self.description.as_ref().map_or_else(
                    || i18n::t(lang, "tools.cron_parser.empty_hint").to_string(),
                    Clone::clone,
                )
            },
            Clone::clone,
        );
        let description_color = if self.error.is_some() {
            theme.danger
        } else {
            theme.foreground
        };

        let content = div()
            .id("cron-content")
            .flex()
            .flex_col()
            .flex_shrink_0()
            .min_h_0()
            .overflow_y_scroll()
            .gap(px(10.))
            .p(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(i18n::t(lang, "tools.cron_parser.expression_label")),
                    )
                    .child(Input::new(&self.expression).small().w_full())
                    .when(!badges.is_empty(), |this| {
                        this.child(div().flex().flex_wrap().gap(px(4.)).children(badges))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.muted_foreground)
                                    .child(i18n::t(lang, "tools.cron_parser.presets_label")),
                            )
                            .children(presets),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(8.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.popover)
                    .px(px(12.))
                    .py(px(10.))
                    .child(
                        Icon::empty()
                            .path(crate::ui::icon_path("calendar-clock"))
                            .size(px(16.))
                            .text_color(theme.muted_foreground),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(description_color)
                            .child(description),
                    ),
            );

        let upcoming_pane = Self::result_pane(
            "cron-upcoming",
            i18n::t(lang, "tools.cron_parser.upcoming_dates").to_string(),
            &self.upcoming,
            cx,
        );
        let previous_pane = Self::result_pane(
            "cron-previous",
            i18n::t(lang, "tools.cron_parser.previous_dates").to_string(),
            &self.previous,
            cx,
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
            .child(content)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap(px(1.))
                    .child(upcoming_pane)
                    .child(previous_pane),
            )
            .into_any_element()
    }

    /// 结果面板：26px 标题栏 + 只读编辑器 + 复制动作。
    fn result_pane(
        id: &'static str,
        title: String,
        editor: &gpui::Entity<TextareaState>,
        cx: &Context<ToolView>,
    ) -> AnyElement {
        let theme = cx.theme();
        let actions = vec![config::header_action(
            if id == "cron-upcoming" {
                "cron-copy"
            } else {
                "cron-copy-prev"
            },
            i18n::t(i18n::current(), "chrome.copy"),
            Some("copy"),
            cx,
            cx.listener(move |this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.cron_mut() {
                    let value = if id == "cron-upcoming" {
                        view.upcoming.read(cx).value().to_string()
                    } else {
                        view.previous.read(cx).value().to_string()
                    };
                    if !value.is_empty() {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                    }
                }
            }),
        )];
        div()
            .id(gpui::SharedString::from(id))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .border_1()
            .border_color(theme.border)
            .child(config::pane_header(
                title,
                actions,
                theme.border,
                theme.popover,
            ))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(config::text_editor(editor, true, 2, cx)),
            )
            .into_any_element()
    }
}

/// 表达式分段（用于字段徽标）。
fn field_parts(expression: &str, include_seconds: bool) -> Vec<String> {
    let mut parts = expression
        .split_whitespace()
        .map(str::to_string)
        .collect::<Vec<_>>();
    let expected = if include_seconds { 6 } else { 5 };
    if parts.len() > expected {
        parts.truncate(expected);
    }
    parts
}

/// 自然语言描述：常见模式给固定句式，其余回退为表达式原文。
fn describe(expression: &str, include_seconds: bool, lang: Lang) -> String {
    let fields = expression.split_whitespace().collect::<Vec<_>>();
    let rest = if include_seconds && fields.len() == 6 {
        &fields[1..]
    } else {
        fields.as_slice()
    };
    if rest.len() != 5 {
        return i18n::t_with(lang, "tools.cron_parser.desc_custom", &[("expr", expression)]);
    }
    let [minute, hour, dom, month, dow] = [rest[0], rest[1], rest[2], rest[3], rest[4]];
    if let Some((_, key)) = PRESETS
        .iter()
        .find(|(preset, _)| preset.split_whitespace().eq(rest.iter().copied()))
    {
        return i18n::t(lang, key).to_string();
    }
    let time = hour
        .parse::<u32>()
        .ok()
        .zip(minute.parse::<u32>().ok())
        .map(|(hour, minute)| format!("{hour:02}:{minute:02}"));
    if let Some(count) = minute
        .strip_prefix("*/")
        .and_then(|n| n.parse::<u32>().ok())
        && hour == "*"
        && dom == "*"
        && month == "*"
        && dow == "*"
    {
        return i18n::t_with(
            lang,
            "tools.cron_parser.desc_every_n_minutes",
            &[("n", &count.to_string())],
        );
    }
    if minute == "0" && hour == "*" && dom == "*" && month == "*" && dow == "*" {
        return i18n::t(lang, "tools.cron_parser.desc_every_hour").to_string();
    }
    if minute == "0"
        && dom == "*"
        && month == "*"
        && dow == "*"
        && let Some(time) = time.as_ref()
    {
        return i18n::t_with(lang, "tools.cron_parser.desc_daily_at", &[("time", time)]);
    }
    if minute == "0" && dom == "*" && month == "*" && dow == "1-5"
        && let Some(time) = time.as_ref()
    {
        return i18n::t_with(
            lang,
            "tools.cron_parser.desc_weekdays_at",
            &[("time", time)],
        );
    }
    if minute == "0" && month == "*" && dow == "*"
        && let (Some(day), Some(time)) = (dom.parse::<u32>().ok(), time.as_ref())
    {
        return i18n::t_with(
            lang,
            "tools.cron_parser.desc_monthly_at",
            &[("day", &day.to_string()), ("time", time)],
        );
    }
    if minute == "0" && dom == "*" && month == "*"
        && let (Ok(day), Some(time)) = (dow.parse::<usize>(), time.as_ref())
    {
        return i18n::t_with(
            lang,
            "tools.cron_parser.desc_weekly_at",
            &[("day", i18n::t(lang, WEEKDAY_KEYS[day % 7])), ("time", time)],
        );
    }
    i18n::t_with(lang, "tools.cron_parser.desc_custom", &[("expr", expression)])
}

/// 接下来 N 次（按所选时区格式化）。
fn format_upcoming(
    schedule: &Schedule,
    timezone: &str,
    count: usize,
) -> Result<Vec<String>, String> {
    if timezone == "local" {
        let now = Local::now();
        return Ok(schedule
            .upcoming(now, count)
            .iter()
            .map(|time| time.format("%Y-%m-%d %H:%M:%S").to_string())
            .collect());
    }
    let zone: Tz = timezone
        .parse()
        .map_err(|_| format!("invalid timezone: {timezone}"))?;
    let now = Utc::now().with_timezone(&zone);
    Ok(schedule
        .upcoming_in(now, count)
        .iter()
        .map(|time| time.format("%Y-%m-%d %H:%M:%S").to_string())
        .collect())
}

/// 之前 N 次（由近到远）。
fn format_previous(
    schedule: &Schedule,
    timezone: &str,
    count: usize,
) -> Result<Vec<String>, String> {
    if timezone == "local" {
        let now = Local::now();
        return Ok(schedule
            .previous_in(now, count)
            .iter()
            .map(|time| time.format("%Y-%m-%d %H:%M:%S").to_string())
            .collect());
    }
    let zone: Tz = timezone
        .parse()
        .map_err(|_| format!("invalid timezone: {timezone}"))?;
    let now = Utc::now().with_timezone(&zone);
    Ok(schedule
        .previous_in(now, count)
        .iter()
        .map(|time| time.format("%Y-%m-%d %H:%M:%S").to_string())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_parts_respects_mode_and_truncates_extra() {
        assert_eq!(
            field_parts("*/5 * * * *", false),
            vec!["*/5", "*", "*", "*", "*"]
        );
        assert_eq!(
            field_parts("0 */5 * * * *", true),
            vec!["0", "*/5", "*", "*", "*", "*"]
        );
        assert_eq!(field_parts("a b c d e f g", false).len(), 5);
    }

    #[test]
    fn describe_matches_presets_and_common_patterns() {
        assert_eq!(
            describe("*/5 * * * *", false, Lang::ZhCn),
            i18n::t(Lang::ZhCn, "tools.cron_parser.preset_every_5_minutes")
        );
        assert_eq!(
            describe("0 0 * * *", false, Lang::ZhCn),
            i18n::t(Lang::ZhCn, "tools.cron_parser.preset_daily")
        );
        assert_eq!(
            describe("0 9 * * 1-5", false, Lang::ZhCn),
            i18n::t(Lang::ZhCn, "tools.cron_parser.preset_weekday_morning")
        );
        assert!(describe("0 3 * * *", false, Lang::ZhCn).contains("03:00"));
        assert!(describe("bad", false, Lang::ZhCn).contains("bad"));
    }

    #[test]
    fn timezone_formatting_matches_local_offsets() {
        let schedule = Schedule::parse("0 0 * * *", false).expect("schedule");
        let utc = format_upcoming(&schedule, "UTC", 2).expect("utc");
        let shanghai = format_upcoming(&schedule, "Asia/Shanghai", 2).expect("shanghai");
        assert_eq!(utc.len(), 2);
        assert_eq!(shanghai.len(), 2);
        assert!(shanghai[0].ends_with("00:00:00"));
    }
}
