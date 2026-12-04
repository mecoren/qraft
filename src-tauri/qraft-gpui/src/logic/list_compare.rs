//! 列表比对：交集/并集/仅 A/仅 B，保留首次出现顺序与来源计数。

use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Intersection,
    Union,
    OnlyA,
    OnlyB,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub value: String,
    pub count: usize,
}

struct Side {
    order: Vec<String>,
    values: HashMap<String, String>,
    counts: HashMap<String, usize>,
}

impl Side {
    fn parse(text: &str, case_sensitive: bool, trim: bool) -> Self {
        let mut side = Self {
            order: Vec::new(),
            values: HashMap::new(),
            counts: HashMap::new(),
        };
        for line in text.split('\n') {
            let raw = if trim { line.trim() } else { line };
            if raw.is_empty() {
                continue;
            }
            let key = if case_sensitive {
                raw.to_string()
            } else {
                raw.to_lowercase()
            };
            if side.values.insert(key.clone(), raw.to_string()).is_none() {
                side.order.push(key.clone());
            }
            *side.counts.entry(key).or_insert(0) += 1;
        }
        side
    }

    fn contains(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    fn value(&self, key: &str) -> String {
        self.values.get(key).cloned().unwrap_or_default()
    }

    fn count(&self, key: &str) -> usize {
        self.counts.get(key).copied().unwrap_or(0)
    }
}

/// 与 TS `compareListsWithCounts` 同序同口径。
pub fn compare(
    a_text: &str,
    b_text: &str,
    mode: Mode,
    case_sensitive: bool,
    trim: bool,
) -> Vec<Row> {
    let a = Side::parse(a_text, case_sensitive, trim);
    let b = Side::parse(b_text, case_sensitive, trim);

    match mode {
        Mode::Intersection => a
            .order
            .iter()
            .filter(|key| b.contains(key))
            .map(|key| Row {
                value: a.value(key),
                count: a.count(key),
            })
            .collect(),
        Mode::Union => {
            let mut rows: Vec<Row> = a
                .order
                .iter()
                .map(|key| Row {
                    value: a.value(key),
                    count: a.count(key),
                })
                .collect();
            for key in &b.order {
                if !a.contains(key) {
                    rows.push(Row {
                        value: b.value(key),
                        // 并集里 B 侧独有项的计数按 TS 口径回退为 1。
                        count: 1,
                    });
                }
            }
            rows
        }
        Mode::OnlyA => a
            .order
            .iter()
            .filter(|key| !b.contains(key))
            .map(|key| Row {
                value: a.value(key),
                count: a.count(key),
            })
            .collect(),
        Mode::OnlyB => b
            .order
            .iter()
            .filter(|key| !a.contains(key))
            .map(|key| Row {
                value: b.value(key),
                count: b.count(key),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(|row| row.value.as_str()).collect()
    }

    #[test]
    fn compares_all_modes() {
        let a = "apple\nbanana\ncherry";
        let b = "banana\ncherry\norange";
        assert_eq!(
            values(&compare(a, b, Mode::Intersection, true, true)),
            vec!["banana", "cherry"]
        );
        assert_eq!(
            values(&compare(a, b, Mode::Union, true, true)),
            vec!["apple", "banana", "cherry", "orange"]
        );
        assert_eq!(
            values(&compare(a, b, Mode::OnlyA, true, true)),
            vec!["apple"]
        );
        assert_eq!(
            values(&compare(a, b, Mode::OnlyB, true, true)),
            vec!["orange"]
        );
    }

    #[test]
    fn honors_case_and_trim() {
        assert_eq!(
            values(&compare(
                "Apple\nx",
                "apple\ny",
                Mode::Intersection,
                false,
                true
            )),
            vec!["Apple"]
        );
        assert_eq!(
            compare("a \nx", "a\ny", Mode::Intersection, true, false).len(),
            0
        );
        assert_eq!(
            values(&compare("a \nx", "a \ny", Mode::Intersection, true, false)),
            vec!["a "]
        );
    }

    #[test]
    fn counts_use_source_side() {
        let rows = compare("x\nx\ny", "x\nz", Mode::Intersection, true, true);
        assert_eq!(
            rows,
            vec![Row {
                value: "x".into(),
                count: 2
            }]
        );
        let only_b = compare("", "z\nz", Mode::OnlyB, true, true);
        assert_eq!(
            only_b,
            vec![Row {
                value: "z".into(),
                count: 2
            }]
        );
    }
}
