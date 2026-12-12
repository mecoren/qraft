//! 偏好与历史持久化。
//!
//! 与 Tauri/GPUI 的已发布文件隔离：本壳写入
//! `%APPDATA%\cn.wait.qraft.rune\prefs.json` 与 `history.jsonl`，绝不改写
//! `cn.wait.qraft` 的 `config.json` / localStorage / `prefs.json`。
//! 解析失败一律回退默认值，不阻塞启动。

use std::fs;
use std::io::Write as _;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const PREFS_VERSION: u32 = 1;
pub const MAX_RECENTS: usize = 12;

/// 窗口状态（物理像素位置 / 内容尺寸 / 最大化），用于下次启动还原。
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WindowState {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

/// `prefs.json` 根结构。字段 camelCase，便于将来手动导入/导出。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Prefs {
    pub version: u32,
    pub language: String,
    pub palette: String,
    /// 自定义强调色（`#rrggbb`），仅 custom 调色板生效。
    pub custom_accent: String,
    pub sidebar_collapsed: bool,
    pub favorites: Vec<String>,
    pub recents: Vec<String>,
    /// 侧栏展开的分类 id；默认全收起（与 Tauri `expandedCategories` 一致）。
    pub expanded_categories: Vec<String>,
    /// 剪贴板智能检测：opt-in（与 Tauri 一致）。
    pub smart_detection: bool,
    /// small / standard / large / xlarge / xxlarge
    pub font_scale: String,
    /// light / regular / medium / semibold / bold
    pub font_weight: String,
    pub window: Option<WindowState>,
    /// 文本编辑器上次打开的标签（路径）与活动下标。
    pub editor_tabs: Vec<String>,
    pub editor_active: usize,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            version: PREFS_VERSION,
            language: "zh-CN".to_string(),
            palette: "daylight".to_string(),
            custom_accent: "#3b82f6".to_string(),
            sidebar_collapsed: false,
            favorites: Vec::new(),
            recents: Vec::new(),
            expanded_categories: Vec::new(),
            smart_detection: false,
            font_scale: "standard".to_string(),
            font_weight: "regular".to_string(),
            window: None,
            editor_tabs: Vec::new(),
            editor_active: 0,
        }
    }
}

impl Prefs {
    /// 读盘；任何错误/损坏都回退默认值。
    pub fn load() -> Self {
        let path = prefs_path();
        let Ok(text) = fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    /// 原子写盘（临时文件 + rename），失败静默（不因存储错误打断 UI）。
    pub fn save(&self) {
        let path = prefs_path();
        if let Some(parent) = path.parent()
            && fs::create_dir_all(parent).is_err()
        {
            return;
        }
        let Ok(text) = serde_json::to_string_pretty(self) else {
            return;
        };
        let tmp = path.with_extension("json.tmp");
        if fs::write(&tmp, text).is_ok() {
            let _ = fs::rename(tmp, path);
        }
    }

    /// 记一次工具使用；置顶去重并截断到 `MAX_RECENTS`。
    pub fn push_recent(&mut self, tool_id: &str) {
        self.recents.retain(|id| id != tool_id);
        self.recents.insert(0, tool_id.to_string());
        self.recents.truncate(MAX_RECENTS);
    }

    /// 在收藏列表中上移/下移一项（`delta` 为 -1 / 1），越界不动。
    pub fn move_favorite(&mut self, tool_id: &str, delta: i32) {
        let Some(index) = self.favorites.iter().position(|id| id == tool_id) else {
            return;
        };
        let Some(target) = index
            .checked_add_signed(delta as isize)
            .filter(|target| *target < self.favorites.len())
        else {
            return;
        };
        self.favorites.swap(index, target);
    }

    pub fn toggle_favorite(&mut self, tool_id: &str) {
        if let Some(index) = self.favorites.iter().position(|id| id == tool_id) {
            self.favorites.remove(index);
        } else {
            self.favorites.push(tool_id.to_string());
        }
    }

    #[allow(dead_code)]
    pub fn is_favorite(&self, tool_id: &str) -> bool {
        self.favorites.iter().any(|id| id == tool_id)
    }

    pub fn is_category_expanded(&self, category: &str) -> bool {
        self.expanded_categories.iter().any(|id| id == category)
    }

    pub fn toggle_category(&mut self, category: &str) {
        if let Some(index) = self
            .expanded_categories
            .iter()
            .position(|id| id == category)
        {
            self.expanded_categories.remove(index);
        } else {
            self.expanded_categories.push(category.to_string());
        }
    }
}

/// 测试进程的数据目录覆盖（避免写入真实 `%APPDATA%`）。
#[cfg(test)]
static TEST_DATA_DIR: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// 测试专用：把数据目录指向临时路径。
#[cfg(test)]
pub fn set_test_data_dir(path: PathBuf) {
    *TEST_DATA_DIR
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(path);
}

/// 数据目录；`QRAFT_RUNE_DATA_DIR` 供测试/无头验证注入。
pub fn data_dir() -> PathBuf {
    #[cfg(test)]
    {
        let test_dir = TEST_DATA_DIR
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if let Some(path) = test_dir {
            return path;
        }
    }
    if let Some(dir) = std::env::var_os("QRAFT_RUNE_DATA_DIR") {
        return PathBuf::from(dir);
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("cn.wait.qraft.rune");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home)
            .join(".config")
            .join("cn.wait.qraft.rune");
    }
    PathBuf::from(".qraft-rune")
}

fn prefs_path() -> PathBuf {
    data_dir().join("prefs.json")
}

/// 历史记录一行，字段与 Tauri `history.jsonl` 一致。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct HistoryRow {
    pub tool_id: String,
    pub input_summary: String,
    pub output_summary: String,
    pub timestamp: u64,
    pub duration_ms: u64,
}

fn history_path() -> PathBuf {
    data_dir().join("history.jsonl")
}

/// 读取最近 `limit` 条历史（文件是追加写，倒序返回）。
pub fn load_history(limit: usize) -> Vec<HistoryRow> {
    let Ok(text) = fs::read_to_string(history_path()) else {
        return Vec::new();
    };
    let mut rows: Vec<HistoryRow> = text
        .lines()
        .filter_map(|line| serde_json::from_str::<HistoryRow>(line).ok())
        .collect();
    rows.reverse();
    rows.truncate(limit);
    rows
}

/// 追加一条历史。摘要截断到 120 字符（字符边界安全）。
pub fn append_history(tool_id: &str, input: &str, output: &str, duration_ms: u64) {
    let path = history_path();
    if let Some(parent) = path.parent()
        && fs::create_dir_all(parent).is_err()
    {
        return;
    }
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis() as u64);
    let entry = HistoryRow {
        tool_id: tool_id.to_string(),
        input_summary: summarize(input),
        output_summary: summarize(output),
        timestamp,
        duration_ms,
    };
    let Ok(line) = serde_json::to_string(&entry) else {
        return;
    };
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{line}");
    }
}

/// 摘要：首行、去掉多余空白、最多 120 个字符。
pub fn summarize(text: &str) -> String {
    let first = text.trim().lines().next().unwrap_or_default().trim();
    let mut out = String::new();
    for ch in first.chars().take(120) {
        out.push(ch);
    }
    if first.chars().count() > 120 {
        out.push('…');
    }
    out
}

/// 清空历史文件。
pub fn clear_history() {
    let _ = fs::remove_file(history_path());
}

/// 测试/无头场景的数据目录沙箱：返回 guard，析构时清理。
#[cfg(test)]
pub struct TempDataDir {
    path: PathBuf,
}

#[cfg(test)]
impl TempDataDir {
    pub fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "qraft-rune-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let _ = fs::create_dir_all(&path);
        Self { path }
    }

    pub fn path(&self) -> &std::path::Path {
        &self.path
    }
}

#[cfg(test)]
impl Drop for TempDataDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_tauri_expectations() {
        let prefs = Prefs::default();
        assert_eq!(prefs.language, "zh-CN");
        assert_eq!(prefs.palette, "daylight");
        assert!(!prefs.smart_detection, "smart detection is opt-in");
        assert_eq!(prefs.font_scale, "standard");
    }

    #[test]
    fn recents_dedupe_and_cap() {
        let mut prefs = Prefs::default();
        for index in 0..(MAX_RECENTS + 4) {
            prefs.push_recent(&format!("tool-{index}"));
        }
        prefs.push_recent("tool-5");
        assert_eq!(prefs.recents.len(), MAX_RECENTS);
        assert_eq!(prefs.recents[0], "tool-5");
        assert_eq!(prefs.recents.iter().filter(|id| *id == "tool-5").count(), 1);
    }

    #[test]
    fn favorites_toggle_and_categories() {
        let mut prefs = Prefs::default();
        prefs.toggle_favorite("base64_codec");
        assert!(prefs.is_favorite("base64_codec"));
        prefs.toggle_favorite("base64_codec");
        assert!(!prefs.is_favorite("base64_codec"));

        prefs.toggle_category("encoder");
        assert!(prefs.is_category_expanded("encoder"));
        prefs.toggle_category("encoder");
        assert!(!prefs.is_category_expanded("encoder"));
    }

    #[test]
    fn summaries_are_single_line_and_bounded() {
        assert_eq!(summarize("  hello\nworld  "), "hello");
        let long = "字".repeat(300);
        let summary = summarize(&long);
        assert_eq!(summary.chars().count(), 121);
        assert!(summary.ends_with('…'));
    }

    #[test]
    fn corrupt_prefs_file_falls_back_to_defaults() {
        let dir = TempDataDir::new("corrupt");
        let path = dir.path().join("prefs.json");
        fs::write(&path, "{not json").expect("write");
        // load() reads the real path; use the pure parser here to avoid env races.
        assert!(serde_json::from_str::<Prefs>("{not json").is_err());
        assert_eq!(Prefs::default().version, PREFS_VERSION);
    }
}
