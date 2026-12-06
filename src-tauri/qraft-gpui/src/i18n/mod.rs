//! Qraft 自有 i18n（不依赖运行时文件）。
//!
//! 源仍是 `src/i18n/locales/*.json`；`scripts/gen-gpui-i18n.mjs` 在构建前
//! 合并主 locale 与工具片段并生成静态表。运行时只做二分查找，缺失键返回
//! key 本身（与 i18next 的 `parseMissingKeyHandler` 同口径）。
//!
//! 注意：gpui-component 自带一套 rust-i18n 文案，切语言时要另行调用
//! `component::set_locale`；两套表互不替代。

// M1 才接入完整查表/插值调用；M0 先让 codegen 产物与纯逻辑可测。
#![allow(dead_code)]

use std::sync::atomic::{AtomicU8, Ordering};

pub mod generated {
    pub mod en_us;
    pub mod zh_cn;
}

/// 界面语言。zh-CN 是源语言，en-US 缺失键回退到 zh。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Lang {
    #[default]
    ZhCn,
    EnUs,
}

impl Lang {
    /// 与 config.json `general.language` 一致的 BCP-47 标识。
    pub const fn code(self) -> &'static str {
        match self {
            Self::ZhCn => "zh-CN",
            Self::EnUs => "en-US",
        }
    }

    /// 解析配置值；未知值回退 zh-CN。
    // 配置读取在 M1 接线；当前先保留解析入口与单测。
    #[allow(dead_code)]
    pub fn from_code(code: &str) -> Self {
        match code {
            "en-US" | "en" => Self::EnUs,
            _ => Self::ZhCn,
        }
    }

    fn table(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::ZhCn => generated::zh_cn::KEYS,
            Self::EnUs => generated::en_us::KEYS,
        }
    }
}

/// 进程级当前语言；壳层切换语言时写入，公共组件（配置区/状态栏）读取。
///
/// 工具视图在渲染时拿到显式 `lang`，仅跨工具共享的公共件需要这个全局值。
static CURRENT_LANG: AtomicU8 = AtomicU8::new(0);

/// 写入当前界面语言（与 `component::set_locale` 同步调用）。
pub fn set_current(lang: Lang) {
    CURRENT_LANG.store(
        match lang {
            Lang::ZhCn => 0,
            Lang::EnUs => 1,
        },
        Ordering::Relaxed,
    );
}

/// 读取当前界面语言；未设置时回退 zh-CN。
pub fn current() -> Lang {
    if CURRENT_LANG.load(Ordering::Relaxed) == 1 {
        Lang::EnUs
    } else {
        Lang::ZhCn
    }
}

/// 查表；未命中返回可见占位，再由调用方决定是否显示。
pub fn t(lang: Lang, key: &str) -> &'static str {
    let table = lang.table();
    table
        .binary_search_by(|(candidate, _)| candidate.cmp(&key))
        .map_or_else(
            |_| {
                // 生成器已保证 en 的每个 key 都有值；这里只可能是调用方写了
                // 不存在的 key。开发期打日志，发布期返回可见占位让遗漏自暴露。
                tracing::warn!(key, lang = lang.code(), "missing i18n key");
                "<missing>"
            },
            |index| table[index].1,
        )
}

/// 带 `{{name}}` 占位符的简单插值；工具文案只需要这一档。
///
/// 生成物沿用 i18next 的双花括号语法（`{{count}}`）；同时兼容单花括号，
/// 避免新增文案混用两种写法时出现 `{value}` 这类残留括号。
pub fn t_with(lang: Lang, key: &str, args: &[(&str, &str)]) -> String {
    let mut text = t(lang, key).to_string();
    for (name, value) in args {
        text = text.replace(&format!("{{{{{name}}}}}"), value);
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_tables_are_sorted_and_unique() {
        for table in [generated::zh_cn::KEYS, generated::en_us::KEYS] {
            for pair in table.windows(2) {
                assert!(pair[0].0 < pair[1].0, "keys must be sorted: {}", pair[0].0);
            }
        }
    }

    #[test]
    fn both_languages_have_the_same_keys() {
        assert_eq!(generated::zh_cn::KEY_COUNT, generated::en_us::KEY_COUNT);
    }

    #[test]
    fn sample_shell_and_tool_keys_exist() {
        let zh = t(Lang::ZhCn, "chrome.toast.tool_failed");
        assert!(zh.contains("工具"));
        let en = t(Lang::EnUs, "chrome.toast.tool_failed");
        assert!(en.to_lowercase().contains("tool"));
    }

    #[test]
    fn interpolation_replaces_double_braces_without_stray_braces() {
        // 生成物是 i18next 的 `{{name}}` 语法；替换后不允许残留花括号。
        let text = t_with(
            Lang::ZhCn,
            "tools.base64_codec.saved_to_path",
            &[("path", "C:/tmp/a.txt")],
        );
        assert_eq!(text, "已保存: C:/tmp/a.txt");
        assert!(!text.contains('{') && !text.contains('}'));
    }

    #[test]
    fn language_codes_roundtrip() {
        assert_eq!(Lang::from_code("en-US"), Lang::EnUs);
        assert_eq!(Lang::from_code("en"), Lang::EnUs);
        assert_eq!(Lang::from_code("zh-CN"), Lang::ZhCn);
        assert_eq!(Lang::from_code("fr"), Lang::ZhCn);
        assert_eq!(Lang::EnUs.code(), "en-US");
    }

    #[test]
    fn missing_key_is_visible() {
        assert_eq!(t(Lang::ZhCn, "definitely.not.a.key"), "<missing>");
    }

    #[test]
    fn interpolation_replaces_named_arguments() {
        let text = t_with(
            Lang::ZhCn,
            "chrome.toast.tool_failed",
            &[("message", "boom")],
        );
        assert!(text.contains("boom"));
        assert!(!text.contains("{{message}}"));
    }
}
