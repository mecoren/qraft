//! 工具目录（只读数据）：直接复用 GPUI 生成物，禁止第四份硬编码。
//!
//! 真相源 `apps/desktop-tauri/src/lib/tool-catalog.ts` →
//! `apps/desktop-gpui/src/catalog/generated.rs`（`#[path]` 编译进本壳）。
//! 目录含 46 个工具 + 2 个特殊页（extensions / settings）。

#![allow(dead_code)]

#[path = "../../../../desktop-gpui/src/catalog/generated.rs"]
mod generated;

#[allow(unused_imports)]
pub use generated::{CUT_TOOL_IDS, Category, DEFAULT_TOOL_ID, ENTRIES, Entry};

use crate::i18n::{self, Lang};

/// 是否属于已砍掉工具（与 GPUI `catalog::is_cut` 同口径，NSH 共享 GPUI `prefs.rs` 需要）。
pub fn is_cut(id: &str) -> bool {
    CUT_TOOL_IDS.contains(&id)
}

/// 按 id 查条目（48 项线性查找，避免维护第二份索引）。
pub fn find(id: &str) -> Option<&'static Entry> {
    ENTRIES.iter().find(|entry| entry.id == id)
}

/// 全部非 special 工具（46 个）。
pub fn tools() -> impl Iterator<Item = &'static Entry> {
    ENTRIES.iter().filter(|entry| entry.special.is_none())
}

/// 全部工具（与 `tools()` 同义，保留 GPUI 命名习惯）。
pub fn visible_tools() -> impl Iterator<Item = &'static Entry> {
    tools()
}

/// 目录名。
pub fn name(entry: &Entry, lang: Lang) -> &'static str {
    match lang {
        Lang::ZhCn => entry.name_zh,
        Lang::EnUs => entry.name_en,
    }
}

/// 当前语言目录名。
pub fn display_name(entry: &Entry) -> &'static str {
    name(entry, i18n::current())
}

/// 当前语言目录描述。
pub fn display_description(entry: &Entry) -> &'static str {
    match i18n::current() {
        Lang::ZhCn => entry.description_zh,
        Lang::EnUs => entry.description_en,
    }
}

/// 分类显示名。
pub fn category_label(category: Category, lang: Lang) -> &'static str {
    match lang {
        Lang::ZhCn => category.label_zh(),
        Lang::EnUs => category.label_en(),
    }
}

/// 当前语言分类名。
pub fn display_category_label(category: Category) -> &'static str {
    category_label(category, i18n::current())
}

/// 分类图标名（Lucide 路径名）。
pub const fn category_icon(category: Category) -> &'static str {
    category.icon()
}

/// 工具是否匹配查询词（名称 / 描述 / id / keywords，忽略大小写）。
pub fn matches(entry: &Entry, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return true;
    }
    [
        entry.id,
        entry.name_zh,
        entry.name_en,
        entry.description_zh,
        entry.description_en,
    ]
    .iter()
    .any(|field| field.to_lowercase().contains(&query))
        || entry
            .keywords
            .iter()
            .any(|keyword| keyword.to_lowercase().contains(&query))
}

/// 与前端/GUI 同口径的模糊得分：子串命中最高档，否则子序列 + 词首/连续奖励。
fn is_word_boundary(prev: Option<char>, cur: char) -> bool {
    cur.is_ascii_alphanumeric() && prev.is_none_or(|prev| !prev.is_ascii_alphanumeric())
}

fn fuzzy_score(query: &str, target: &str) -> Option<i32> {
    if query.is_empty() {
        return Some(0);
    }
    let query = query.to_lowercase();
    let target = target.to_lowercase();
    let query_chars: Vec<char> = query.chars().collect();
    let target_chars: Vec<char> = target.chars().collect();
    if query_chars.len() > target_chars.len() {
        return None;
    }
    let t_len = i32::try_from(target_chars.len()).ok()?;

    if let Some(byte_index) = target.find(&query) {
        let index = i32::try_from(target[..byte_index].chars().count()).ok()?;
        return Some(100 + (40 - index * 4).max(0) + (20 - t_len / 5).max(0));
    }

    let mut score = 0_i32;
    let mut cursor = 0_usize;
    let mut last_matched: Option<usize> = None;
    let mut run = 0_i32;
    for (query_index, query_char) in query_chars.iter().enumerate() {
        let found = target_chars[cursor..]
            .iter()
            .position(|candidate| candidate == query_char)
            .map(|offset| cursor + offset)?;
        if query_index > 0 && Some(found) == last_matched.map(|last| last + 1) {
            run += 1;
            score += 4 * run;
        } else {
            run = 0;
            score += 1;
        }
        if is_word_boundary(
            found.checked_sub(1).map(|index| target_chars[index]),
            *query_char,
        ) {
            score += 6;
        }
        if found == 0 {
            score += 4;
        }
        if let Some(last) = last_matched
            && found > last + 9
        {
            score -= 2;
        }
        last_matched = Some(found);
        cursor = found + 1;
    }
    score += (12 - t_len / 12).max(0);
    Some(score)
}

/// 全目录模糊搜索（按相关度降序，同分保持目录顺序）。
pub fn search(query: &str) -> Vec<&'static Entry> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return ENTRIES.iter().collect();
    }
    let mut scored: Vec<(&'static Entry, i32)> = ENTRIES
        .iter()
        .filter_map(|entry| {
            let target = format!(
                "{} {} {} {} {}",
                entry.name_zh,
                entry.name_en,
                entry.description_zh,
                entry.description_en,
                entry.keywords.join(" ")
            );
            fuzzy_score(&query, &target).map(|score| (entry, score))
        })
        .collect();
    scored.sort_by_key(|(_, score)| std::cmp::Reverse(*score));
    scored.into_iter().map(|(entry, _)| entry).collect()
}

/// 某分类下的全部工具。
pub fn by_category(category: Category) -> Vec<&'static Entry> {
    visible_tools()
        .filter(|entry| entry.category == category)
        .collect()
}

/// 是否为特殊页（设置 / 扩展）。
pub fn is_special(entry: &Entry) -> bool {
    entry.special.is_some()
}

/// 默认窗口尺寸兜底。
pub fn popout_size(entry: &Entry) -> (f32, f32) {
    entry.popout_size.map_or((900., 640.), |(width, height)| {
        (width as f32, height as f32)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_46_tools_and_2_specials() {
        assert_eq!(ENTRIES.len(), 48);
        assert_eq!(tools().count(), 46);
        assert_eq!(ENTRIES.iter().filter(|entry| is_special(entry)).count(), 2);
    }

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<_> = ENTRIES.iter().map(|entry| entry.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), ENTRIES.len());
    }

    #[test]
    fn every_category_has_tools() {
        for category in Category::ALL {
            assert!(
                !by_category(*category).is_empty(),
                "empty category {category:?}"
            );
        }
    }

    #[test]
    fn search_finds_json_formatter() {
        let results = search("json");
        assert!(results.iter().any(|entry| entry.id == "json_formatter"));
        assert!(search("不存在的工具xyz").is_empty());
    }

    #[test]
    fn default_tool_exists() {
        assert!(find(DEFAULT_TOOL_ID).is_some());
    }
}
