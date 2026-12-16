//! 双语 i18n：直接复用 GPUI 生成的 2342 条中英静态表（单一源）。
//!
//! 源语言为 zh-CN；en-US 由 `scripts/gen-gpui-i18n.mjs` 从
//! `apps/desktop/src/i18n/locales` 生成。nsh 侧新增文案优先使用既有 key；
//! 少数 nsh 专属文案（原生壳说明等）在 `EXTRA_EN` 表中成对登记，由
//! `scripts/check-nsh-parity.mjs` 扫描缺失。

#![allow(dead_code)]

use std::cell::Cell;

use nsh_core::prelude::*;

#[path = "../../desktop-gpui/src/i18n/generated/en_us.rs"]
mod en_us;
#[path = "../../desktop-gpui/src/i18n/generated/zh_cn.rs"]
mod zh_cn;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    ZhCn,
    EnUs,
}

impl Lang {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ZhCn => "zh-CN",
            Self::EnUs => "en-US",
        }
    }

    pub fn parse(value: &str) -> Self {
        if value.to_ascii_lowercase().starts_with("en") {
            Self::EnUs
        } else {
            Self::ZhCn
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::ZhCn => Self::EnUs,
            Self::EnUs => Self::ZhCn,
        }
    }
}

thread_local! {
    static CURRENT: Cell<Lang> = const { Cell::new(Lang::ZhCn) };
    static REVISION: Cell<u64> = const { Cell::new(0) };
}

fn revision_signal() -> Signal<u64> {
    global::<u64>()
}

pub fn current() -> Lang {
    CURRENT.with(Cell::get)
}

pub fn is_english() -> bool {
    current() == Lang::EnUs
}

/// 只改语言标志（启动恢复阶段，不触碰信号 owner）。
pub fn set_language_flag(lang: Lang) {
    CURRENT.with(|cell| cell.set(lang));
}

/// 设置页切换语言：改标志并触发整棵树重建。
pub fn set_language(lang: Lang) {
    set_language_flag(lang);
    let next = revision_signal().with(|value| value.wrapping_add(1));
    revision_signal().set(next);
}

/// 读取并订阅语言修订号；应用根调用以在切换语言时重建文案。
pub fn revision() -> u64 {
    revision_signal().with(|value| *value)
}

fn lookup(table: &'static [(&'static str, &'static str)], key: &str) -> Option<&'static str> {
    table
        .binary_search_by(|(candidate, _)| (*candidate).cmp(key))
        .ok()
        .map(|index| table[index].1)
}

/// nsh 专属新增文案（键为中文原文，en 为英文）。只放 GPUI 表里没有的条目。
const EXTRA: &[(&str, &str)] = &[
    (
        "Native Shell 0.9 · 无 WebView · 单进程",
        "Native Shell 0.9 · no WebView · single process",
    ),
    (
        "工具目录与 GPUI / Tauri 同源",
        "Tool catalog shared with GPUI / Tauri",
    ),
    (
        "数据目录与 GPUI / Tauri 共用",
        "Data directory shared with GPUI / Tauri",
    ),
    ("nsh Kit 自绘控件", "Custom controls on nsh Kit"),
    ("运行中…", "Running…"),
    ("执行", "Run"),
    ("清空", "Clear"),
    ("复制结果", "Copy result"),
    ("已复制", "Copied"),
    ("输入", "Input"),
    ("输出", "Output"),
    ("配置", "Configuration"),
    ("结果", "Result"),
    ("参数", "Parameters"),
    ("就绪", "Ready"),
    ("错误", "Error"),
    ("成功", "Success"),
    ("字符", "Characters"),
    ("行", "Lines"),
    ("字节", "Bytes"),
    ("耗时", "Elapsed"),
    ("在这里输入或粘贴内容…", "Type or paste content here…"),
    ("结果会显示在这里", "The result appears here"),
    ("暂无历史记录", "No history yet"),
    ("清空历史", "Clear history"),
    ("历史", "History"),
    ("扩展", "Extensions"),
    ("主题", "Theme"),
    ("外观", "Appearance"),
    ("常规", "General"),
    ("关于", "About"),
    ("关闭", "Close"),
    ("取消", "Cancel"),
    ("确定", "OK"),
    ("保存", "Save"),
    ("打开文件", "Open file"),
    ("另存为", "Save as"),
    ("选择文件", "Choose file"),
    ("未选择文件", "No file selected"),
    ("运行失败", "Run failed"),
    ("请输入内容", "Enter some content"),
    ("复制", "Copy"),
    ("粘贴", "Paste"),
    ("设置", "Settings"),
    ("语言", "Language"),
    ("简体中文", "简体中文"),
    ("English", "English"),
    ("字体", "Font"),
    ("界面字体", "UI font"),
    ("代码字体", "Code font"),
    ("字号", "Font size"),
    ("减少动效", "Reduce motion"),
    ("跟随系统", "System"),
    ("深色", "Dark"),
    ("浅色", "Light"),
    ("主题模式", "Theme mode"),
    ("数据", "Data"),
    ("配置目录", "Config directory"),
    ("历史文件", "History file"),
    ("偏好文件", "Preferences file"),
    ("重置", "Reset"),
    ("搜索工具、设置与页面", "Search tools, settings and pages"),
    ("命令面板", "Command palette"),
    ("转到工具", "Go to tool"),
    ("切换侧栏", "Toggle sidebar"),
    ("打开设置", "Open settings"),
    ("打开关于", "Open about"),
    ("首页", "Home"),
    ("所有工具", "All tools"),
    ("收藏", "Favorites"),
    ("最近使用", "Recents"),
    ("无收藏", "No favorites yet"),
    ("无最近使用", "No recent tools"),
    ("收藏 / 取消收藏", "Favorite / Unfavorite"),
    ("克隆", "Clone"),
    ("待实现", "Not implemented"),
    ("内置", "Built-in"),
    ("更新检查", "Check for updates"),
    ("检查更新", "Check for updates"),
    ("当前已是最新版本", "You are up to date"),
    ("本地优先，无遥测", "Local-first, no telemetry"),
    ("版本", "Version"),
    ("许可", "License"),
    ("技术栈", "Stack"),
    ("项目主页", "Project homepage"),
    ("取消", "Cancel"),
    ("确认清空历史？", "Clear history?"),
    ("历史已清空", "History cleared"),
    ("窗口", "Window"),
    ("打开", "Open"),
    ("已保存", "Saved"),
    ("打开文本文件", "Open text file"),
    ("保存文本文件", "Save text file"),
];

/// nsh 侧使用、但 GPUI 生成表尚未收录的 dotted key（中英成对）。
const EXTRA_KEYS: &[(&str, &str, &str)] = &[
    ("settings.theme_mode", "主题模式", "Theme mode"),
    ("settings.accent_label", "自定义强调色", "Custom accent"),
    ("settings.accent_placeholder", "#RRGGBB", "#RRGGBB"),
    (
        "settings.font_family_hint",
        "留空使用系统字体",
        "Leave empty to use the system font",
    ),
    ("chrome.titlebar.tool", "当前工具", "Current tool"),
];

fn lookup_extra_key(key: &str, lang: Lang) -> Option<&'static str> {
    EXTRA_KEYS
        .iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, zh, en)| match lang {
            Lang::ZhCn => *zh,
            Lang::EnUs => *en,
        })
}

/// 解析静态 key / 中文原文；en 模式逐级查表，未命中回退原文。
pub fn tr(key: &'static str) -> &'static str {
    match current() {
        Lang::ZhCn => lookup(zh_cn::KEYS, key)
            .or_else(|| lookup_extra_key(key, Lang::ZhCn))
            .unwrap_or(key),
        Lang::EnUs => lookup(en_us::KEYS, key)
            .or_else(|| lookup_extra_key(key, Lang::EnUs))
            .or_else(|| EXTRA.iter().find(|(zh, _)| *zh == key).map(|(_, en)| *en))
            .unwrap_or(key),
    }
}

/// 解析动态文案：`{{name}}` 占位符按顺序替换为参数。
pub fn tr_fmt(key: &'static str, args: &[&str]) -> String {
    let mut out = tr(key).to_owned();
    for arg in args {
        for marker in ["{{count}}", "{{query}}", "{{message}}", "{}"] {
            if let Some(index) = out.find(marker) {
                out.replace_range(index..index + marker.len(), arg);
                break;
            }
        }
    }
    out
}

/// 运行期字符串（错误/工具输出）：en 模式查表，未命中按 `{}` 模板匹配。
pub fn tr_dynamic(text: &str) -> String {
    if current() != Lang::EnUs {
        return text.to_owned();
    }
    if let Some(value) = lookup(en_us::KEYS, text) {
        return value.to_owned();
    }
    for (zh, en) in EXTRA {
        if *zh == text {
            return (*en).to_owned();
        }
    }
    text.to_owned()
}

/// 工具目录的本地化辅助。
pub fn pick<'a>(zh: &'a str, en: &'a str) -> &'a str {
    match current() {
        Lang::ZhCn => zh,
        Lang::EnUs => en,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zh_table_has_gpui_keys() {
        assert!(lookup(zh_cn::KEYS, "chrome.welcome.greeting").is_some());
        assert!(lookup(en_us::KEYS, "chrome.welcome.greeting").is_some());
    }

    #[test]
    fn language_switch_changes_lookup() {
        set_language_flag(Lang::EnUs);
        assert_eq!(tr("chrome.welcome.greeting"), "Welcome to Qraft");
        set_language_flag(Lang::ZhCn);
        assert_ne!(tr("chrome.welcome.greeting"), "Welcome to Qraft");
    }

    #[test]
    fn extra_keys_are_bilingual() {
        set_language_flag(Lang::EnUs);
        assert_eq!(tr("执行"), "Run");
        set_language_flag(Lang::ZhCn);
        assert_eq!(tr("执行"), "执行");
    }

    #[test]
    fn fmt_replaces_first_placeholder() {
        set_language_flag(Lang::ZhCn);
        let out = tr_fmt("chrome.sidebar.search_empty", &["json"]);
        assert!(out.contains("json"));
    }
}
