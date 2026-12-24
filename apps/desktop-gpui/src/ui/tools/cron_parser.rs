//! Cron 表达式解析：5/6 段、时区、字段徽标、常用预设、自然语言描述、
//! 接下来 / 之前各 N 次执行时间。行为对齐 Tauri `CronParser.tsx`：
//! 表达式变化 300ms 防抖自动解析，时区与数量变化立即重算。

use chrono::{Local, Utc};
use chrono_tz::Tz;
use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, Icon, IndexPath, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Subscription, Task, Window, div, px,
};

use qraft_editor_gpui::CodeEditorState;
use crate::i18n::{self, Lang};
use crate::logic::cron::Schedule;
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 时区选项：`local` 跟随系统；其余与 Tauri 版同一列表。
const TIMEZONES: [&str; 21] = [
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
    "America/Sao_Paulo",
    "Australia/Sydney",
    "Pacific/Auckland",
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
    upcoming: gpui::Entity<CodeEditorState>,
    previous: gpui::Entity<CodeEditorState>,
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
                .placeholder("0 0 * * *")
                .default_value("0 0 * * *")
        });
        let count = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("5")
                .default_value("5")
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
            CodeEditorState::new(window, cx).line_number(false).language("text")
                .placeholder(i18n::t(lang, "tools.cron_parser.empty_hint"))
        });
        let previous = cx.new(|cx| {
            CodeEditorState::new(window, cx).line_number(false).language("text")
                .placeholder(i18n::t(lang, "tools.cron_parser.empty_hint"))
        });
        let expression_sub = cx.subscribe(
            &expression,
            |this: &mut ToolView, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.cron_mut()
                {
                    view.schedule_run(cx);
                }
            },
        );
        let count_sub = cx.subscribe_in(
            &count,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.cron_mut()
                {
                    view.sanitize_count(window, cx);
                    view.schedule_run(cx);
                }
            },
        );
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

    /// 数量输入只保留数字并夹在 1..=100（对齐 Tauri 的 number input）。
    fn sanitize_count(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        let raw = self.count.read(cx).value().to_string();
        let digits = raw.chars().filter(char::is_ascii_digit).collect::<String>();
        let value = digits.parse::<usize>().unwrap_or(1).clamp(1, 100);
        let text = value.to_string();
        if text != raw {
            self.count
                .update(cx, |state, cx| state.set_value(&text, window, cx));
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
            .unwrap_or(5)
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
            config::config_row_icon(
                "clock",
                i18n::t(lang, "tools.cron_parser.caption_seconds"),
                Some(i18n::t(lang, "tools.cron_parser.include_seconds_hint")),
                Switch::new("cron-seconds")
                    .checked(self.include_seconds)
                    .accessibility_label(i18n::t(lang, "tools.cron_parser.include_seconds"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, window, cx| {
                        if let Some(view) = this.cron_mut() {
                            view.include_seconds = *checked;
                            view.run(window, cx);
                        }
                    }))
                    .into_any_element(),
                cx,
            ),
            config::config_row_icon(
                "list-ordered",
                i18n::t(lang, "tools.cron_parser.caption_count"),
                None,
                Input::new(&self.count)
                    .small()
                    .aria_label(i18n::t(lang, "tools.cron_parser.task_count"))
                    .w(px(80.))
                    .into_any_element(),
                cx,
            ),
            config::config_row_icon(
                "globe",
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
                    .rounded(px(6.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.secondary)
                    .px(px(6.))
                    .py(px(1.))
                    .child(
                        div()
                            .font_family(theme.mono_font_family.clone())
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(theme.foreground)
                            .child(part.clone()),
                    )
                    .child(
                        div()
                            .text_size(gpui::rems(12.0 / 15.0))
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
                    .text_size(gpui::rems(12.0 / 15.0))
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
                            .text_size(gpui::rems(12.0 / 15.0))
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
                                    .text_size(gpui::rems(12.0 / 15.0))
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
                            .text_size(gpui::rems(12.0 / 15.0))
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
                // 与 Tauri 一致：接下来 / 之前两段结果上下堆叠成卡片。
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap(px(12.))
                    .px(px(12.))
                    .pb(px(12.))
                    .child(upcoming_pane)
                    .child(previous_pane),
            )
            .into_any_element()
    }

    /// 结果面板：26px 标题栏 + 只读编辑器 + 复制动作。
    fn result_pane(
        id: &'static str,
        title: String,
        editor: &gpui::Entity<CodeEditorState>,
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
                        crate::ui::toast_bus::copy(value, cx);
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
            .overflow_hidden()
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

/// 时间部分描述：`single` 是唯一时刻（便于拼出「每天 …」句式），`phrase` 是完整分句。
struct TimePart {
    single: Option<String>,
    phrase: String,
}

const fn time_phrase(text: String) -> TimePart {
    TimePart {
        single: None,
        phrase: text,
    }
}

/// 日期约束（日 / 月 / 星期字段的组合形态）。
enum DatePart {
    Dom(String),
    DomEvery(u32),
    Dow { days: String, workdays: bool },
    DomDow { days: String, dow: String },
    Month(String),
    MonthEvery(u32),
    MonthDom { months: String, days: String },
    MonthDow { months: String, days: String },
}

/// 日 / 月字段：普通文本或 `*/n` 步长。
enum CountField {
    Text(String),
    Every(u32),
}

/// 自然语言描述：覆盖常见分 / 时 / 日 / 月 / 周模式，无法解析的形态回退表达式原文。
#[allow(clippy::too_many_lines)] // 预设 / 秒 / 时间 / 日期四段分支集中在一处
fn describe(expression: &str, include_seconds: bool, lang: Lang) -> String {
    let custom = || {
        i18n::t_with(
            lang,
            "tools.cron_parser.desc_custom",
            &[("expr", expression)],
        )
    };
    let fields = expression.split_whitespace().collect::<Vec<_>>();
    let rest = if include_seconds && fields.len() == 6 {
        &fields[1..]
    } else {
        fields.as_slice()
    };
    if rest.len() != 5 {
        return custom();
    }
    let [minute, hour, dom, month, dow] = [rest[0], rest[1], rest[2], rest[3], rest[4]];
    // 秒字段只在「每 N 秒」且其余字段全为 * 时单独描述；其余情况按分钟级近似。
    // 必须先于预设匹配：6 段表达式的后 5 段可能恰好等于 5 段预设。
    if include_seconds
        && fields.len() == 6
        && let Some(n) = step_value(fields[0])
        && minute == "*"
        && hour == "*"
        && dom == "*"
        && month == "*"
        && dow == "*"
    {
        return i18n::t_with(
            lang,
            "tools.cron_parser.desc_every_n_seconds",
            &[("n", &n.to_string())],
        );
    }
    if let Some((_, key)) = PRESETS
        .iter()
        .find(|(preset, _)| preset.split_whitespace().eq(rest.iter().copied()))
    {
        return i18n::t(lang, key).to_string();
    }
    let Some(part) = describe_time(minute, hour, lang) else {
        return custom();
    };
    let Ok(date) = describe_date(dom, month, dow, lang) else {
        return custom();
    };
    let Some(date) = date else {
        return part.single.map_or(part.phrase, |time| {
            at_time(lang, "tools.cron_parser.desc_daily_at", &time)
        });
    };
    if let Some(time) = part.single.as_ref() {
        return match &date {
            DatePart::Dom(days) => i18n::t_with(
                lang,
                "tools.cron_parser.desc_monthly_at",
                &[("day", days.as_str()), ("time", time.as_str())],
            ),
            DatePart::DomEvery(n) => i18n::t_with(
                lang,
                "tools.cron_parser.desc_every_n_days_at",
                &[("n", &n.to_string()), ("time", time.as_str())],
            ),
            DatePart::MonthEvery(n) => i18n::t_with(
                lang,
                "tools.cron_parser.desc_every_n_months_at",
                &[("n", &n.to_string()), ("time", time.as_str())],
            ),
            DatePart::Dow { workdays: true, .. } => {
                at_time(lang, "tools.cron_parser.desc_weekdays_at", time)
            }
            DatePart::Dow { days, .. } => i18n::t_with(
                lang,
                "tools.cron_parser.desc_dow_at",
                &[("days", days.as_str()), ("time", time.as_str())],
            ),
            DatePart::DomDow { .. } => with_constraint(
                at_time(lang, "tools.cron_parser.desc_at_time", time),
                date_text(&date, lang),
                lang,
            ),
            DatePart::Month(months) => i18n::t_with(
                lang,
                "tools.cron_parser.desc_yearly_at",
                &[("months", months.as_str()), ("time", time.as_str())],
            ),
            DatePart::MonthDom { months, days } => i18n::t_with(
                lang,
                "tools.cron_parser.desc_yearly_dom_at",
                &[
                    ("months", months.as_str()),
                    ("days", days.as_str()),
                    ("time", time.as_str()),
                ],
            ),
            DatePart::MonthDow { months, days } => i18n::t_with(
                lang,
                "tools.cron_parser.desc_yearly_dow_at",
                &[
                    ("months", months.as_str()),
                    ("days", days.as_str()),
                    ("time", time.as_str()),
                ],
            ),
        };
    }
    with_constraint(part.phrase, date_text(&date, lang), lang)
}

/// 填充 `{{time}}` 的单参数句式。
fn at_time(lang: Lang, key: &'static str, time: &str) -> String {
    i18n::t_with(lang, key, &[("time", time)])
}

/// 把基础分句与日期约束拼成一句。
#[allow(clippy::needless_pass_by_value)] // 调用侧多为临时 String，按值传入避免额外借用绑定
fn with_constraint(base: String, constraint: String, lang: Lang) -> String {
    i18n::t_with(
        lang,
        "tools.cron_parser.desc_with_constraint",
        &[("base", base.as_str()), ("constraint", constraint.as_str())],
    )
}

/// `*/n` 形式返回步长。
fn step_value(field: &str) -> Option<u32> {
    field.strip_prefix("*/").and_then(|n| n.parse::<u32>().ok())
}

/// 逗号分隔的数字列表；含范围或步长时返回 `None`。
fn number_list(field: &str) -> Option<Vec<u32>> {
    field
        .split(',')
        .map(|part| part.trim().parse::<u32>().ok())
        .collect()
}

/// `a-b` 形式的数字范围。
fn number_range(field: &str) -> Option<(u32, u32)> {
    let (from, to) = field.split_once('-')?;
    Some((from.trim().parse().ok()?, to.trim().parse().ok()?))
}

/// 列表连接符（中文顿号 / 英文逗号）。
#[allow(clippy::needless_pass_by_value)] // 调用侧直接传构造出的 Vec
fn join_list(items: Vec<String>, lang: Lang) -> String {
    items.join(i18n::t(lang, "tools.cron_parser.desc_list_sep"))
}

/// 星期字段值 → 本地化星期名（7 与 0 都表示周日）。
fn weekday_label(value: u32, lang: Lang) -> String {
    let index = usize::try_from(value % 7).unwrap_or(0);
    i18n::t(lang, WEEKDAY_KEYS[index]).to_string()
}

/// 时间部分：分 / 时字段 → 分句；无法描述的形态返回 `None`。
#[allow(clippy::too_many_lines)] // 分 / 时组合的穷举分支
fn describe_time(minute: &str, hour: &str, lang: Lang) -> Option<TimePart> {
    if minute == "*" && hour == "*" {
        return Some(time_phrase(
            i18n::t(lang, "tools.cron_parser.preset_every_minute").to_string(),
        ));
    }

    // 每小时内的分钟约束（时字段为 *）。
    if hour == "*" {
        if minute == "0" {
            return Some(time_phrase(
                i18n::t(lang, "tools.cron_parser.desc_every_hour").to_string(),
            ));
        }
        if let Some(n) = step_value(minute) {
            return Some(time_phrase(i18n::t_with(
                lang,
                "tools.cron_parser.desc_every_n_minutes",
                &[("n", &n.to_string())],
            )));
        }
        if let Some((from, to)) = number_range(minute) {
            return Some(time_phrase(i18n::t_with(
                lang,
                "tools.cron_parser.desc_minute_range",
                &[("from", &format!("{from:02}")), ("to", &format!("{to:02}"))],
            )));
        }
        let minutes = number_list(minute)?;
        let joined = join_list(minutes.iter().map(ToString::to_string).collect(), lang);
        let key = if minutes.len() == 1 {
            "tools.cron_parser.desc_minute_of_hour"
        } else {
            "tools.cron_parser.desc_minutes_of_hour"
        };
        return Some(time_phrase(i18n::t_with(
            lang,
            key,
            &[("minute", &joined), ("minutes", &joined)],
        )));
    }

    // 每 N 小时（时字段 */n）。
    if let Some(n) = step_value(hour) {
        if minute == "*" || minute == "0" {
            return Some(time_phrase(i18n::t_with(
                lang,
                "tools.cron_parser.desc_every_n_hours",
                &[("n", &n.to_string())],
            )));
        }
        if let Ok(minute) = minute.parse::<u32>() {
            return Some(time_phrase(i18n::t_with(
                lang,
                "tools.cron_parser.desc_hours_step_minute",
                &[("n", &n.to_string()), ("minute", &minute.to_string())],
            )));
        }
        return None;
    }

    // 小时范围。
    if let Some((from, to)) = number_range(hour) {
        let from = format!("{from:02}");
        let to = format!("{to:02}");
        if minute == "*" {
            return Some(time_phrase(i18n::t_with(
                lang,
                "tools.cron_parser.desc_hour_range_every_minute",
                &[("from", &from), ("to", &to)],
            )));
        }
        if let Some(n) = step_value(minute) {
            return Some(time_phrase(i18n::t_with(
                lang,
                "tools.cron_parser.desc_hour_range_every_n_minutes",
                &[("from", &from), ("to", &to), ("n", &n.to_string())],
            )));
        }
        let minutes = number_list(minute)?;
        if minutes == [0] {
            return Some(time_phrase(i18n::t_with(
                lang,
                "tools.cron_parser.desc_hour_range_hourly",
                &[("from", &from), ("to", &to)],
            )));
        }
        let joined = join_list(minutes.iter().map(ToString::to_string).collect(), lang);
        return Some(time_phrase(i18n::t_with(
            lang,
            "tools.cron_parser.desc_hour_range_minutes",
            &[("from", &from), ("to", &to), ("minutes", &joined)],
        )));
    }

    // 小时列表（含单值）。
    let hours = number_list(hour)?;
    if minute == "*" {
        let joined = join_list(hours.iter().map(ToString::to_string).collect(), lang);
        return Some(time_phrase(i18n::t_with(
            lang,
            "tools.cron_parser.desc_every_minute_during_hours",
            &[("hours", &joined)],
        )));
    }
    let minutes = number_list(minute)?;
    let mut times = Vec::new();
    for hour in &hours {
        for minute in &minutes {
            times.push(format!("{hour:02}:{minute:02}"));
        }
    }
    if hours.len() == 1 && minutes.len() == 1 {
        let time = times[0].clone();
        return Some(TimePart {
            single: Some(time.clone()),
            phrase: at_time(lang, "tools.cron_parser.desc_at_time", &time),
        });
    }
    Some(time_phrase(i18n::t_with(
        lang,
        "tools.cron_parser.desc_at_times",
        &[("times", &join_list(times, lang))],
    )))
}

/// 日期部分：日 / 月 / 周字段 → 约束形态；`Err` 表示该字段含不支持的写法。
fn describe_date(dom: &str, month: &str, dow: &str, lang: Lang) -> Result<Option<DatePart>, ()> {
    let dom = if dom == "*" {
        None
    } else if let Some(n) = step_value(dom) {
        Some(CountField::Every(n))
    } else {
        Some(CountField::Text(describe_day_numbers(dom, lang).ok_or(())?))
    };
    let month = if month == "*" {
        None
    } else if let Some(n) = step_value(month) {
        Some(CountField::Every(n))
    } else {
        Some(CountField::Text(
            describe_month_numbers(month, lang).ok_or(())?,
        ))
    };
    let dow = if dow == "*" {
        None
    } else {
        Some(describe_weekdays(dow, lang).ok_or(())?)
    };
    Ok(match (month, dom, dow) {
        (None, None, None) => None,
        (None, Some(CountField::Text(days)), None) => Some(DatePart::Dom(days)),
        (None, Some(CountField::Every(n)), None) => Some(DatePart::DomEvery(n)),
        (None, None, Some((days, workdays))) => Some(DatePart::Dow { days, workdays }),
        (None, Some(CountField::Text(days)), Some((dow, _))) => {
            Some(DatePart::DomDow { days, dow })
        }
        (Some(CountField::Text(months)), None, None) => Some(DatePart::Month(months)),
        (Some(CountField::Every(n)), None, None) => Some(DatePart::MonthEvery(n)),
        (Some(CountField::Text(months)), Some(CountField::Text(days)), None) => {
            Some(DatePart::MonthDom { months, days })
        }
        (Some(CountField::Text(months)), None, Some((days, _))) => {
            Some(DatePart::MonthDow { months, days })
        }
        // 步长与其它约束组合、日 + 周 + 月三重约束语义绕口，回退表达式原文。
        _ => return Err(()),
    })
}

/// 日字段：单值 / 列表 / 范围。
fn describe_day_numbers(field: &str, lang: Lang) -> Option<String> {
    if let Some((from, to)) = number_range(field) {
        return Some(format!("{from}–{to}"));
    }
    let values = number_list(field)?;
    Some(join_list(
        values.iter().map(ToString::to_string).collect(),
        lang,
    ))
}

/// 月字段：单值 / 列表 / 范围（用数字，避免再引入 12 个月份名）。
fn describe_month_numbers(field: &str, lang: Lang) -> Option<String> {
    if let Some((from, to)) = number_range(field) {
        return Some(format!("{from}–{to}"));
    }
    let values = number_list(field)?;
    Some(join_list(
        values.iter().map(ToString::to_string).collect(),
        lang,
    ))
}

/// 周字段：单值 / 列表 / 范围；`1-5` 识别为工作日。
fn describe_weekdays(field: &str, lang: Lang) -> Option<(String, bool)> {
    if field == "1-5" {
        return Some((
            i18n::t(lang, "tools.cron_parser.desc_weekday_workdays").to_string(),
            true,
        ));
    }
    if let Some((from, to)) = number_range(field) {
        return Some((
            format!("{}–{}", weekday_label(from, lang), weekday_label(to, lang)),
            false,
        ));
    }
    let values = number_list(field)?;
    let names = values
        .into_iter()
        .map(|value| weekday_label(value, lang))
        .collect::<Vec<_>>();
    Some((join_list(names, lang), false))
}

/// 约束形态 → 可拼进句子的短语。
fn date_text(date: &DatePart, lang: Lang) -> String {
    match date {
        DatePart::Dom(days) => i18n::t_with(
            lang,
            "tools.cron_parser.desc_constraint_dom",
            &[("days", days.as_str())],
        ),
        DatePart::DomEvery(n) => i18n::t_with(
            lang,
            "tools.cron_parser.desc_every_n_days",
            &[("n", &n.to_string())],
        ),
        DatePart::MonthEvery(n) => i18n::t_with(
            lang,
            "tools.cron_parser.desc_every_n_months",
            &[("n", &n.to_string())],
        ),
        DatePart::Dow { days, workdays } => {
            if *workdays {
                i18n::t(lang, "tools.cron_parser.desc_constraint_workdays").to_string()
            } else {
                i18n::t_with(
                    lang,
                    "tools.cron_parser.desc_constraint_dow",
                    &[("days", days.as_str())],
                )
            }
        }
        DatePart::DomDow { days, dow } => i18n::t_with(
            lang,
            "tools.cron_parser.desc_constraint_dom_dow",
            &[("days", days.as_str()), ("dow", dow.as_str())],
        ),
        DatePart::Month(months) => i18n::t_with(
            lang,
            "tools.cron_parser.desc_constraint_month",
            &[("months", months.as_str())],
        ),
        DatePart::MonthDom { months, days } => i18n::t_with(
            lang,
            "tools.cron_parser.desc_constraint_month_dom",
            &[("months", months.as_str()), ("days", days.as_str())],
        ),
        DatePart::MonthDow { months, days } => i18n::t_with(
            lang,
            "tools.cron_parser.desc_constraint_month_dow",
            &[("months", months.as_str()), ("days", days.as_str())],
        ),
    }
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
    fn describe_covers_common_field_combinations() {
        assert_eq!(
            describe("30 * * * *", false, Lang::ZhCn),
            i18n::t_with(
                Lang::ZhCn,
                "tools.cron_parser.desc_minute_of_hour",
                &[("minute", "30")]
            )
        );
        assert!(describe("*/15 * * * *", false, Lang::ZhCn).contains("15"));
        assert!(describe("0 */2 * * *", false, Lang::ZhCn).contains('2'));

        let range = describe("*/15 9-17 * * 1-5", false, Lang::ZhCn);
        assert!(range.contains("09") && range.contains("17") && range.contains("15"));
        let workdays = i18n::t(Lang::ZhCn, "tools.cron_parser.desc_weekday_workdays");
        assert!(range.contains(workdays), "{range}");

        let list = describe("0 9,17 * * *", false, Lang::ZhCn);
        assert!(list.contains("09:00") && list.contains("17:00"), "{list}");

        let weekday_list = describe("0 0 * * 1,3,5", false, Lang::ZhCn);
        let monday = i18n::t(Lang::ZhCn, WEEKDAY_KEYS[1]);
        let wednesday = i18n::t(Lang::ZhCn, WEEKDAY_KEYS[3]);
        let friday = i18n::t(Lang::ZhCn, WEEKDAY_KEYS[5]);
        assert!(
            weekday_list.contains(monday)
                && weekday_list.contains(wednesday)
                && weekday_list.contains(friday),
            "{weekday_list}"
        );
        assert!(describe("0 0 * * 1-5", false, Lang::ZhCn).contains(workdays));

        let separator = i18n::t(Lang::ZhCn, "tools.cron_parser.desc_list_sep");
        let day_list = format!("1{separator}15");
        let month_list = format!("1{separator}7");
        assert!(describe("0 0 1,15 * *", false, Lang::ZhCn).contains(&day_list));
        assert!(describe("0 0 * 1,7 *", false, Lang::ZhCn).contains(&month_list));
        assert!(describe("*/10 * * * * *", true, Lang::ZhCn).contains("10"));

        let every_days = describe("0 0 */2 * *", false, Lang::EnUs);
        assert!(
            every_days.contains("2 days") && every_days.contains("00:00"),
            "{every_days}"
        );
        assert!(!every_days.contains("*/2"), "{every_days}");
        let every_months = describe("0 0 * */2 *", false, Lang::EnUs);
        assert!(
            every_months.contains("2 months")
                && every_months.contains("every day")
                && every_months.contains("00:00"),
            "{every_months}"
        );
        assert!(!every_months.contains("*/2"), "{every_months}");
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
