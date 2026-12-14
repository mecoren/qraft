//! Cron 表达式自然语言描述（zh-CN / en-US）。
//!
//! 覆盖 Qraft 的 8 个常用预设与常见分/时/日/月/周形态；无法可靠描述的
//! 组合回退为「自定义表达式」并附原文，避免给出误导性的近似描述。
//! 纯函数，供 `tools::run::cron` 在输出首行展示。

use crate::i18n::{Lang, bi};

/// 描述结果；`None` 表示该字段组合不在可描述范围内。
struct TimeText {
    /// 单一时刻（如 `09:30`），用于与日期约束拼成「每周一 09:30」。
    single: Option<String>,
    /// 不含日期约束的分句（如「每 5 分钟」）。
    phrase: String,
}

/// 生成自然语言描述。
#[must_use]
pub fn describe(expression: &str, include_seconds: bool, lang: Lang) -> String {
    let fields: Vec<&str> = expression.split_whitespace().collect();
    let rest = if include_seconds && fields.len() == 6 {
        &fields[1..]
    } else {
        fields.as_slice()
    };
    if rest.len() != 5 {
        return custom(expression, lang);
    }
    let [minute, hour, dom, month, dow] = [rest[0], rest[1], rest[2], rest[3], rest[4]];

    // 6 段表达式仅「每 N 秒、其余全 *」单独描述；其余按分钟级近似会失真，走通用路径。
    if include_seconds
        && fields.len() == 6
        && let Some(n) = step(fields[0])
        && minute == "*"
        && hour == "*"
        && dom == "*"
        && month == "*"
        && dow == "*"
    {
        return format_lang(lang, format!("每 {n} 秒"), format!("Every {n} seconds"));
    }

    if let Some(text) = preset(rest, lang) {
        return text;
    }

    let Some(time) = time_text(minute, hour, lang) else {
        return custom(expression, lang);
    };
    let Some(date) = date_text(dom, month, dow, lang) else {
        return custom(expression, lang);
    };
    match date {
        None => time.phrase,
        Some(date) => match time.single {
            Some(time) => combine(&date, &time, lang),
            None => format_lang(
                lang,
                format!("{}（{}）", time.phrase, date),
                format!("{} ({})", time.phrase, date),
            ),
        },
    }
}

fn custom(expression: &str, lang: Lang) -> String {
    format_lang(
        lang,
        format!("自定义 Cron 表达式：{expression}"),
        format!("Custom cron expression: {expression}"),
    )
}

fn format_lang(lang: Lang, zh: String, en: String) -> String {
    if lang.is_zh() { zh } else { en }
}

fn preset(rest: &[&str], lang: Lang) -> Option<String> {
    let text = match rest {
        ["*", "*", "*", "*", "*"] => bi(lang, "每分钟", "Every minute"),
        ["*/5", "*", "*", "*", "*"] => bi(lang, "每 5 分钟", "Every 5 minutes"),
        ["0", "*", "*", "*", "*"] => bi(lang, "每小时整点", "Every hour"),
        ["0", "0", "*", "*", "*"] => bi(lang, "每天 00:00", "Every day at 00:00"),
        ["0", "9", "*", "*", "1-5"] => bi(lang, "工作日 09:00", "Weekdays at 09:00"),
        ["0", "0", "*", "*", "0"] => bi(lang, "每周日 00:00", "Sundays at 00:00"),
        ["0", "0", "1", "*", "*"] => bi(lang, "每月 1 日 00:00", "Monthly on day 1 at 00:00"),
        ["0", "0", "1", "1", "*"] => bi(lang, "每年 1 月 1 日 00:00", "Yearly on Jan 1 at 00:00"),
        _ => return None,
    };
    Some(text.to_string())
}

fn time_text(minute: &str, hour: &str, lang: Lang) -> Option<TimeText> {
    if minute == "*" && hour == "*" {
        return Some(TimeText {
            single: None,
            phrase: bi(lang, "每分钟", "Every minute").to_string(),
        });
    }

    if hour == "*" {
        if minute == "0" {
            return Some(TimeText {
                single: None,
                phrase: bi(lang, "每小时整点", "Every hour").to_string(),
            });
        }
        if let Some(n) = step(minute) {
            return Some(TimeText {
                single: None,
                phrase: format_lang(lang, format!("每 {n} 分钟"), format!("Every {n} minutes")),
            });
        }
        if let Some((from, to)) = range(minute) {
            return Some(TimeText {
                single: None,
                phrase: format_lang(
                    lang,
                    format!("每小时第 {from}–{to} 分"),
                    format!("Every minute from :{from:02} to :{to:02}"),
                ),
            });
        }
        let minutes = list(minute)?;
        let joined = join_numbers(&minutes, lang);
        return Some(TimeText {
            single: None,
            phrase: format_lang(
                lang,
                format!("每小时第 {joined} 分"),
                format!("At minute {joined} of every hour"),
            ),
        });
    }

    if let Some(n) = step(hour) {
        if minute == "*" || minute == "0" {
            return Some(TimeText {
                single: None,
                phrase: format_lang(lang, format!("每 {n} 小时"), format!("Every {n} hours")),
            });
        }
        if let Ok(minute) = minute.parse::<u32>() {
            return Some(TimeText {
                single: None,
                phrase: format_lang(
                    lang,
                    format!("每 {n} 小时的第 {minute} 分"),
                    format!("Every {n} hours at minute {minute}"),
                ),
            });
        }
        return None;
    }

    if let Some((from, to)) = range(hour) {
        let from = format!("{from:02}");
        let to = format!("{to:02}");
        if minute == "*" {
            return Some(TimeText {
                single: None,
                phrase: format_lang(
                    lang,
                    format!("{from}:00–{to}:59 每分钟"),
                    format!("Every minute from {from}:00 to {to}:59"),
                ),
            });
        }
        if let Some(n) = step(minute) {
            return Some(TimeText {
                single: None,
                phrase: format_lang(
                    lang,
                    format!("{from}:00–{to}:59 每 {n} 分钟"),
                    format!("Every {n} minutes from {from}:00 to {to}:59"),
                ),
            });
        }
        if list(minute) == Some(vec![0]) {
            return Some(TimeText {
                single: None,
                phrase: format_lang(
                    lang,
                    format!("{from}:00–{to}:00 每小时"),
                    format!("Hourly from {from}:00 to {to}:00"),
                ),
            });
        }
        let minutes = list(minute)?;
        let joined = join_numbers(&minutes, lang);
        return Some(TimeText {
            single: None,
            phrase: format_lang(
                lang,
                format!("{from}:00–{to}:59 的第 {joined} 分"),
                format!("At minute {joined} from {from}:00 to {to}:59"),
            ),
        });
    }

    let hours = list(hour)?;
    if minute == "*" {
        return Some(TimeText {
            single: None,
            phrase: format_lang(
                lang,
                format!("{} 点内每分钟", join_numbers(&hours, lang)),
                format!("Every minute during hours {}", join_numbers(&hours, lang)),
            ),
        });
    }
    let minutes = list(minute)?;
    let mut times = Vec::new();
    for hour in &hours {
        for minute in &minutes {
            times.push(format!("{hour:02}:{minute:02}"));
        }
    }
    if hours.len() == 1 && minutes.len() == 1 {
        let time = times[0].clone();
        return Some(TimeText {
            single: Some(time.clone()),
            phrase: format_lang(lang, format!("每天 {time}"), format!("Every day at {time}")),
        });
    }
    Some(TimeText {
        single: None,
        phrase: format_lang(
            lang,
            format!("每天 {}", times.join("、")),
            format!("Every day at {}", times.join(", ")),
        ),
    })
}

// `None` 表示无日期约束，`Some(None)` 表示该组合不可描述；三态用嵌套 Option 最直接。
#[allow(clippy::option_option)]
fn date_text(dom: &str, month: &str, dow: &str, lang: Lang) -> Option<Option<String>> {
    if dom == "*" && month == "*" && dow == "*" {
        return Some(None);
    }

    if month == "*" && dom == "*" {
        if dow == "1-5" {
            return Some(Some(bi(lang, "工作日", "Workdays").to_string()));
        }
        if let Some((from, to)) = range(dow) {
            return Some(Some(format_lang(
                lang,
                format!("每周{}至{}", weekday(from, lang), weekday(to, lang)),
                format!(
                    "Every {} through {}",
                    weekday(from, lang),
                    weekday(to, lang)
                ),
            )));
        }
        let days = list(dow)?;
        return Some(Some(format_lang(
            lang,
            format!("每周{}", join_weekdays(&days, lang)),
            format!("Every {}", join_weekdays(&days, lang)),
        )));
    }

    if month == "*" && dow == "*" {
        if let Some(n) = step(dom) {
            return Some(Some(format_lang(
                lang,
                format!("每 {n} 天"),
                format!("Every {n} days"),
            )));
        }
        let days = day_text(dom, lang)?;
        return Some(Some(format_lang(
            lang,
            format!("每月 {days} 日"),
            format!("Monthly on day {days}"),
        )));
    }

    if dow == "*" {
        if let Some(n) = step(month) {
            return Some(Some(format_lang(
                lang,
                format!("每 {n} 个月"),
                format!("Every {n} months"),
            )));
        }
        let months = day_text(month, lang)?;
        if dom == "*" {
            return Some(Some(format_lang(
                lang,
                format!("每年 {months} 月"),
                format!("Every year in month {months}"),
            )));
        }
        let days = day_text(dom, lang)?;
        return Some(Some(format_lang(
            lang,
            format!("每年 {months} 月 {days} 日"),
            format!("Yearly on {months}/{days}"),
        )));
    }

    None
}

fn combine(date: &str, time: &str, lang: Lang) -> String {
    if lang.is_zh() {
        format!("{date} {time}")
    } else {
        format!("{date} at {time}")
    }
}

fn step(field: &str) -> Option<u32> {
    field
        .strip_prefix("*/")
        .and_then(|value| value.parse::<u32>().ok())
        .filter(|value| *value > 0)
}

fn range(field: &str) -> Option<(u32, u32)> {
    let (from, to) = field.split_once('-')?;
    Some((from.parse().ok()?, to.parse().ok()?))
}

fn list(field: &str) -> Option<Vec<u32>> {
    field
        .split(',')
        .map(|part| part.trim().parse::<u32>().ok())
        .collect()
}

fn day_text(field: &str, lang: Lang) -> Option<String> {
    if let Some((from, to)) = range(field) {
        return Some(format_lang(
            lang,
            format!("{from}–{to}"),
            format!("{from}–{to}"),
        ));
    }
    let values = list(field)?;
    Some(join_numbers(&values, lang))
}

fn join_numbers(values: &[u32], lang: Lang) -> String {
    let sep = if lang.is_zh() { "、" } else { ", " };
    values
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(sep)
}

fn join_weekdays(values: &[u32], lang: Lang) -> String {
    let sep = if lang.is_zh() { "、" } else { ", " };
    values
        .iter()
        .map(|value| weekday(*value, lang))
        .collect::<Vec<_>>()
        .join(sep)
}

fn weekday(value: u32, lang: Lang) -> &'static str {
    match value % 7 {
        0 => bi(lang, "周日", "Sunday"),
        1 => bi(lang, "周一", "Monday"),
        2 => bi(lang, "周二", "Tuesday"),
        3 => bi(lang, "周三", "Wednesday"),
        4 => bi(lang, "周四", "Thursday"),
        5 => bi(lang, "周五", "Friday"),
        _ => bi(lang, "周六", "Saturday"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_presets_in_both_languages() {
        assert_eq!(describe("*/5 * * * *", false, Lang::ZhCn), "每 5 分钟");
        assert_eq!(
            describe("*/5 * * * *", false, Lang::EnUs),
            "Every 5 minutes"
        );
        assert_eq!(describe("0 9 * * 1-5", false, Lang::ZhCn), "工作日 09:00");
        assert_eq!(
            describe("0 9 * * 1-5", false, Lang::EnUs),
            "Weekdays at 09:00"
        );
        assert_eq!(
            describe("0 0 1 1 *", false, Lang::EnUs),
            "Yearly on Jan 1 at 00:00"
        );
    }

    #[test]
    fn describes_common_daily_and_weekly_forms() {
        assert_eq!(describe("30 9 * * *", false, Lang::ZhCn), "每天 09:30");
        assert_eq!(
            describe("30 9 * * 1", false, Lang::EnUs),
            "Every Monday at 09:30"
        );
        assert_eq!(
            describe("0 0 15 * *", false, Lang::ZhCn),
            "每月 15 日 00:00"
        );
        assert_eq!(
            describe("0 8 * * 1,3,5", false, Lang::EnUs),
            "Every Monday, Wednesday, Friday at 08:00"
        );
    }

    #[test]
    fn describes_seconds_and_falls_back_for_complex_forms() {
        assert_eq!(
            describe("*/10 * * * * *", true, Lang::EnUs),
            "Every 10 seconds"
        );
        assert!(
            describe("1-5/2 9 1,15 1,6 1-5", false, Lang::ZhCn).starts_with("自定义 Cron 表达式：")
        );
    }
}
