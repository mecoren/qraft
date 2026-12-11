//! 43 工具目录与图标映射。
//!
//! 元数据生成物与 GPUI 壳共用：`src-tauri/qraft-gpui/src/catalog/generated.rs`
//! 由 `scripts/gen-gpui-catalog.mjs` 从 `src/lib/tool-catalog.ts` 生成。这里直接
//! 复用同一份源，不复制、不手改；rune 尚未移植的 PDF/Office/Markdown 与两个
//! 特殊页（设置/扩展）不进入 43 项工具集。

pub mod icons;

#[path = "../../../../src-tauri/qraft-gpui/src/catalog/generated.rs"]
#[allow(dead_code)]
mod generated;

pub use generated::{Category, Entry};

use crate::i18n::Lang;

/// 工具集数量（与 GPUI 版交付口径一致）。
pub const TOOL_COUNT: usize = 43;

/// 共享目录已有、但 rune 壳尚未移植实现的工具。
const NOT_PORTED_TOOL_IDS: &[&str] = &["markdown_editor", "pdf_editor", "office_editor"];

fn is_portable(entry: &Entry) -> bool {
    entry.special.is_none()
        && !generated::CUT_TOOL_IDS.contains(&entry.id)
        && !NOT_PORTED_TOOL_IDS.contains(&entry.id)
}

pub fn name(entry: &Entry, lang: Lang) -> &'static str {
    if lang.is_zh() {
        entry.name_zh
    } else {
        entry.name_en
    }
}

pub fn description(entry: &Entry, lang: Lang) -> &'static str {
    if lang.is_zh() {
        entry.description_zh
    } else {
        entry.description_en
    }
}

pub fn category_label(category: Category, lang: Lang) -> &'static str {
    if lang.is_zh() {
        category.label_zh()
    } else {
        category.label_en()
    }
}

pub fn category_icon(category: Category) -> &'static rune::Icon {
    icons::by_name(category.icon()).unwrap_or(&icons::CodeXml)
}

pub fn icon(entry: &Entry) -> &'static rune::Icon {
    icons::by_name(entry.icon).unwrap_or(&icons::CodeXml)
}

/// 43 项可执行/可进入的工具，按目录顺序。
pub fn tools() -> impl Iterator<Item = &'static Entry> {
    generated::ENTRIES.iter().filter(|entry| is_portable(entry))
}

pub fn by_id(id: &str) -> Option<&'static Entry> {
    generated::ENTRIES.iter().find(|entry| entry.id == id)
}

/// 某分类下的工具。
pub fn by_category(category: Category) -> impl Iterator<Item = &'static Entry> {
    tools().filter(move |entry| entry.category == category)
}

/// 工具是否已在本壳交付（43 项 + 特殊页）。
pub fn is_available(id: &str) -> bool {
    by_id(id).is_some_and(is_portable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_exactly_43_tools() {
        assert_eq!(tools().count(), TOOL_COUNT);
    }

    #[test]
    fn every_tool_has_an_icon() {
        for entry in tools() {
            assert!(
                icons::by_name(entry.icon).is_some(),
                "missing icon for {}: {}",
                entry.id,
                entry.icon
            );
        }
    }

    #[test]
    fn categories_cover_every_tool() {
        let mut total = 0;
        for category in Category::ALL {
            total += by_category(*category).count();
            assert!(
                icons::by_name(category.icon()).is_some(),
                "missing category icon {}",
                category.icon()
            );
        }
        assert_eq!(total, TOOL_COUNT);
    }

    #[test]
    fn original_planning_ids_exist() {
        for id in [
            "base64_codec",
            "json_formatter",
            "hash_calculator",
            "text_compare",
            "folder_analyzer",
            "color_converter",
            "cron_parser",
            "uuid_generator",
        ] {
            assert!(by_id(id).is_some(), "missing {id}");
        }
        assert!(!is_available("pdf_editor"));
        assert!(!is_available("office_editor"));
        assert!(!is_available("markdown_editor"));
    }
}
