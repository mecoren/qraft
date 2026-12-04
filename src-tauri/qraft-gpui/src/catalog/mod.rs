//! 工具目录（只读数据）。
//!
//! 真相源是 `src/lib/tool-catalog.ts`；`scripts/gen-gpui-catalog.mjs` 用
//! TypeScript AST 生成 `generated.rs`。GPUI 侧不重新定义 id/名称/分类，
//! 避免与前端、qraft-core 产生第四份漂移。

// M2/M3 才用到 backend/heavy/popout 元数据；生成物先整体保留。
#![allow(dead_code)]

mod generated;

use crate::i18n::Lang;

pub use generated::{CUT_TOOL_IDS, Category, DEFAULT_TOOL_ID, ENTRIES, Entry};

/// 按 id 查条目；目录只有 48 项，线性查找比维护排序表更不易错。
pub fn find(id: &str) -> Option<&'static Entry> {
    ENTRIES.iter().find(|entry| entry.id == id)
}

/// 全部非 special 工具（46 个，含 GPUI 本版砍掉/暂缓的 3 个）。
pub fn tools() -> impl Iterator<Item = &'static Entry> {
    ENTRIES.iter().filter(|entry| entry.special.is_none())
}

/// GPUI 本版实际交付的工具（43 个）。
pub fn visible_tools() -> impl Iterator<Item = &'static Entry> {
    tools().filter(|entry| !is_cut(entry.id))
}

/// 是否属于本版砍掉/暂缓的工具（pdf/office/markdown）。
pub fn is_cut(id: &str) -> bool {
    CUT_TOOL_IDS.contains(&id)
}

/// 目录名；英文缺失时生成器已回退中文。
pub const fn name(entry: &Entry, lang: Lang) -> &'static str {
    match lang {
        Lang::ZhCn => entry.name_zh,
        Lang::EnUs => entry.name_en,
    }
}

/// 目录描述；英文缺失时生成器已回退中文。
pub const fn description(entry: &Entry, lang: Lang) -> &'static str {
    match lang {
        Lang::ZhCn => entry.description_zh,
        Lang::EnUs => entry.description_en,
    }
}

/// popout 窗口尺寸；缺省 900×640（与 `src/lib/popout-window.ts` 一致）。
#[allow(clippy::cast_precision_loss)] // 窗口尺寸恒在数百像素内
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
        assert_eq!(visible_tools().count(), 43);
    }

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<_> = ENTRIES.iter().map(|entry| entry.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), ENTRIES.len());
    }

    #[test]
    fn cut_tools_exist_and_are_hidden() {
        for id in CUT_TOOL_IDS {
            assert!(find(id).is_some(), "{id} missing from catalog");
            assert!(is_cut(id));
            assert!(visible_tools().all(|entry| entry.id != *id));
        }
    }

    #[test]
    fn default_tool_is_present() {
        assert!(find(DEFAULT_TOOL_ID).is_some());
    }

    #[test]
    fn popout_size_matches_catalog() {
        let compare = find("text_compare").expect("text_compare");
        assert_eq!(popout_size(compare), (1100., 720.));
        let base64 = find("base64_codec").expect("base64_codec");
        assert_eq!(popout_size(base64), (900., 640.));
    }

    #[test]
    fn english_names_are_populated() {
        let base64 = find("base64_codec").expect("base64_codec");
        assert_eq!(name(base64, Lang::EnUs), "Base64 Converter");
        assert_eq!(name(base64, Lang::ZhCn), "Base64 转换器");
    }
}
