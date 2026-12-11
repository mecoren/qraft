//! Cron 表达式解析与未来执行时间计算。
//!
//! 支持标准 5 段（分 时 日 月 周）与 6 段（秒 分 时 日 月 周）；
//! 字段语法：`*`、`*/n`、`a`、`a-b`、`a,b,c`、`a-b/n`。周日可写 0 或 7。
//! 日与周同时受限时按标准 Cron 的「或」语义。

use chrono::{DateTime, Datelike, Local, TimeZone, Timelike};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CronError(pub &'static str);

#[derive(Debug, Clone)]
pub struct Schedule {
    seconds: Vec<u32>,
    minutes: Vec<u32>,
    hours: Vec<u32>,
    days: Vec<u32>,
    months: Vec<u32>,
    weekdays: Vec<u32>,
    dom_restricted: bool,
    dow_restricted: bool,
    with_seconds: bool,
}

impl Schedule {
    pub fn parse(expression: &str, include_seconds: bool) -> Result<Self, CronError> {
        let fields: Vec<&str> = expression.split_whitespace().collect();
        let expected = if include_seconds { 6 } else { 5 };
        if fields.len() != expected {
            return Err(CronError(if include_seconds {
                "tools.cron_parser.error_seconds_required"
            } else {
                "tools.cron_parser.error_five_parts_required"
            }));
        }
        let (second, rest) = if include_seconds {
            (fields[0], &fields[1..])
        } else {
            ("0", fields.as_slice())
        };
        Ok(Self {
            seconds: parse_field(second, 0, 59)?,
            minutes: parse_field(rest[0], 0, 59)?,
            hours: parse_field(rest[1], 0, 23)?,
            days: parse_field(rest[2], 1, 31)?,
            months: parse_field(rest[3], 1, 12)?,
            weekdays: parse_field(rest[4], 0, 7)?
                .into_iter()
                .map(|value| value % 7)
                .collect(),
            dom_restricted: rest[2] != "*" && rest[2] != "?",
            dow_restricted: rest[4] != "*" && rest[4] != "?",
            with_seconds: include_seconds,
        })
    }

    pub fn matches<Tz: TimeZone>(&self, time: &DateTime<Tz>) -> bool {
        if !self.seconds.contains(&time.second())
            || !self.minutes.contains(&time.minute())
            || !self.hours.contains(&time.hour())
            || !self.months.contains(&time.month())
        {
            return false;
        }
        let dom = self.days.contains(&time.day());
        let dow = self
            .weekdays
            .contains(&time.weekday().num_days_from_sunday());
        if self.dom_restricted && self.dow_restricted {
            dom || dow
        } else {
            dom && dow
        }
    }

    /// 从 `after` 之后开始，返回接下来 `count` 个执行时间。
    pub fn upcoming(&self, after: DateTime<Local>, count: usize) -> Vec<DateTime<Local>> {
        self.upcoming_in(after, count)
    }

    /// 任意时区：从 `after` 之后开始，返回接下来 `count` 个执行时间。
    pub fn upcoming_in<Tz: TimeZone>(
        &self,
        after: DateTime<Tz>,
        count: usize,
    ) -> Vec<DateTime<Tz>> {
        let mut result = Vec::with_capacity(count);
        let step = self.step();
        let mut cursor = self.start_cursor(after.clone()) + step;
        let limit = after + chrono::Duration::days(366 * 3);
        while result.len() < count && cursor <= limit {
            if self.matches(&cursor) {
                result.push(cursor.clone());
            }
            cursor += step;
        }
        result
    }

    /// 任意时区：从 `before` 之前开始，返回最近 `count` 个执行时间（由近到远）。
    pub fn previous_in<Tz: TimeZone>(
        &self,
        before: DateTime<Tz>,
        count: usize,
    ) -> Vec<DateTime<Tz>> {
        let mut result = Vec::with_capacity(count);
        let step = self.step();
        let mut cursor = self.start_cursor(before.clone()) - step;
        let limit = before - chrono::Duration::days(366 * 3);
        while result.len() < count && cursor >= limit {
            if self.matches(&cursor) {
                result.push(cursor.clone());
            }
            cursor -= step;
        }
        result
    }

    const fn step(&self) -> chrono::Duration {
        if self.with_seconds {
            chrono::Duration::seconds(1)
        } else {
            chrono::Duration::minutes(1)
        }
    }

    /// 对齐到秒 / 分的起点，避免从当前秒数开始漏掉本分钟。
    fn start_cursor<Tz: TimeZone>(&self, time: DateTime<Tz>) -> DateTime<Tz> {
        if self.with_seconds {
            time.with_nanosecond(0).unwrap_or(time)
        } else {
            time.with_second(0).unwrap_or(time)
        }
    }
}

fn parse_field(field: &str, min: u32, max: u32) -> Result<Vec<u32>, CronError> {
    let mut values = Vec::new();
    for part in field.split(',') {
        let (range, step) = match part.split_once('/') {
            Some((range, step)) => (
                range,
                step.parse::<u32>()
                    .map_err(|_| CronError("tools.cron_parser.error_invalid_expression"))?,
            ),
            None => (part, 1),
        };
        if step == 0 {
            return Err(CronError("tools.cron_parser.error_invalid_expression"));
        }
        let (start, end) = if range == "*" {
            (min, max)
        } else if let Some((start, end)) = range.split_once('-') {
            (
                start
                    .parse()
                    .map_err(|_| CronError("tools.cron_parser.error_invalid_expression"))?,
                end.parse()
                    .map_err(|_| CronError("tools.cron_parser.error_invalid_expression"))?,
            )
        } else {
            let value: u32 = range
                .parse()
                .map_err(|_| CronError("tools.cron_parser.error_invalid_expression"))?;
            (value, value)
        };
        if start < min || end > max || start > end {
            return Err(CronError("tools.cron_parser.error_invalid_expression"));
        }
        let mut value = start;
        while value <= end {
            values.push(value);
            value += step;
        }
    }
    values.sort_unstable();
    values.dedup();
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn parses_steps_ranges_and_lists() {
        assert_eq!(parse_field("*/15", 0, 59).unwrap(), vec![0, 15, 30, 45]);
        assert_eq!(parse_field("1-3", 0, 59).unwrap(), vec![1, 2, 3]);
        assert_eq!(parse_field("1,5,9", 0, 59).unwrap(), vec![1, 5, 9]);
        assert!(parse_field("60", 0, 59).is_err());
        assert!(parse_field("5-1", 0, 59).is_err());
    }

    #[test]
    fn validates_field_count() {
        assert!(Schedule::parse("* * * * *", false).is_ok());
        assert!(Schedule::parse("* * * *", false).is_err());
        assert!(Schedule::parse("* * * * * *", true).is_ok());
        assert!(Schedule::parse("* * * * *", true).is_err());
    }

    #[test]
    fn matches_dom_and_dow_with_or_semantics() {
        let schedule = Schedule::parse("0 0 1 * 1", false).unwrap();
        let monday = Local.with_ymd_and_hms(2026, 6, 1, 0, 0, 0).unwrap();
        assert!(schedule.matches(&monday));
    }

    #[test]
    fn computes_upcoming_daily() {
        let schedule = Schedule::parse("0 0 * * *", false).unwrap();
        let start = Local.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
        let upcoming = schedule.upcoming(start, 2);
        assert_eq!(upcoming.len(), 2);
        assert_eq!(upcoming[0].hour(), 0);
        assert_eq!(upcoming[0].day(), 2);
    }
}
