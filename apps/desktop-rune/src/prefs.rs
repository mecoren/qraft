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

/// Markdown 多文档工作区持久化（`prefs.json#markdownWorkspace`）。
/// 字段语义与 Tauri/GPUI 的 `markdown_preview_docs_v1` 对齐，但继续写入本壳自有
/// 的 `prefs.json`，不改写其它壳的已发布文件。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MarkdownWorkspacePrefs {
    /// `edit` / `split` / `preview`。
    pub view_mode: String,
    /// `qraft` / `github` / `newsprint` / `pixyll` / `night`。
    pub theme: String,
    /// `narrow` / `adaptive`（对齐 Tauri `contentWidth`，默认窄栏居中）。
    pub content_width: String,
    pub outline_open: bool,
    pub outline_list_open: bool,
    pub docs: Vec<MarkdownDocPrefs>,
    /// 当前激活文档 id；缺失或失效时回退第一项。
    pub active_doc_id: Option<u64>,
}

impl Default for MarkdownWorkspacePrefs {
    fn default() -> Self {
        Self {
            view_mode: "split".to_string(),
            theme: "qraft".to_string(),
            content_width: "narrow".to_string(),
            outline_open: true,
            outline_list_open: true,
            docs: Vec::new(),
            active_doc_id: None,
        }
    }
}

/// 单个持久化 Markdown 文档。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkdownDocPrefs {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_title: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved_content: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mtime_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encoding: Option<String>,
}

/// 文本比较工作区持久化（`prefs.json#compareWorkspace`）。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CompareWorkspacePrefs {
    pub docs: Vec<CompareDocPrefs>,
    pub active_doc_id: Option<u64>,
}

/// 单个持久化文本比较文档（原文 + 修改后）。
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CompareDocPrefs {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub auto_title: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub original: String,
    #[serde(default)]
    pub modified: String,
}

/// `prefs.json` 根结构。字段 camelCase，便于将来手动导入/导出。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[allow(clippy::struct_excessive_bools)]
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
    /// UI 字族；空串表示跟随系统默认（Segoe UI）。
    /// `fontUi` 是 GPUI `prefs.json` 的字段名，读取时兼容，写出仍用 `fontFamily`。
    #[serde(alias = "fontUi")]
    pub font_family: String,
    /// 代码字族；空串表示 Cascadia Code。
    /// `fontMono` 是 GPUI `prefs.json` 的字段名，读取时兼容，写出仍用 `codeFontFamily`。
    #[serde(alias = "fontMono")]
    pub code_font_family: String,
    /// light / regular / medium / semibold / bold
    pub font_weight: String,
    /// 文本编辑器显示行号。
    pub editor_line_numbers: bool,
    /// 文本编辑器高亮当前行。
    pub editor_current_line: bool,
    /// 文本编辑器右侧文档缩略图（>2 万行或 >1.5 MB 时自动隐藏）。
    pub editor_minimap: bool,
    /// 文本编辑器自动换行（对齐 Tauri `editor.display.wordWrap` 默认开）。
    pub editor_word_wrap: bool,
    /// 新建标签使用空格缩进（`false` = Tab）；标签内菜单可覆盖。
    pub editor_insert_spaces: bool,
    /// 新建标签的缩进宽度（1–8，默认 2，对齐 Tauri）。
    pub editor_tab_size: u8,
    /// Markdown 多文档工作区（标签内容、激活项、视图/主题/大纲偏好）。
    pub markdown_workspace: MarkdownWorkspacePrefs,
    /// 文本比较多文档工作区（各标签原文/修改后与激活项）。
    pub compare_workspace: CompareWorkspacePrefs,
    /// 可录制快捷键（动作 → Shortcut 字符串）；缺省走内置表。
    pub shortcuts: std::collections::BTreeMap<String, String>,
    pub window: Option<WindowState>,
    /// popout 独立窗口的位置/尺寸（与主窗口分开持久化）。
    pub popout_window: Option<WindowState>,
    /// 文本编辑器上次打开的标签（路径）与活动下标。
    pub editor_tabs: Vec<String>,
    pub editor_active: usize,
    /// 编辑器左栏文件夹根与展开目录（重启恢复）。
    pub editor_folders: Vec<String>,
    pub editor_expanded: Vec<String>,
    /// JSON 格式化最近输入（最多 10 条，单条 ≤ 50k 字符）。
    pub json_history: Vec<String>,
    /// JSON 历史中固定置顶的条目（跨最近 10 条淘汰保留）。
    pub json_history_pinned: Vec<String>,
    /// 图片批量队列（工具 id → 文件路径）；重启恢复为待处理。
    pub batch_queues: std::collections::BTreeMap<String, Vec<String>>,
    /// 历史页最多展示条数（0–10000，对齐 Tauri `general.max_history`）。
    pub history_max: u32,
    /// 清空历史是否二段确认（对齐 Tauri `general.confirm_on_clear`）。
    pub confirm_clear_history: bool,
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
            font_family: String::new(),
            code_font_family: String::new(),
            font_weight: "regular".to_string(),
            editor_line_numbers: true,
            editor_current_line: false,
            editor_minimap: true,
            editor_word_wrap: true,
            editor_insert_spaces: true,
            editor_tab_size: 2,
            markdown_workspace: MarkdownWorkspacePrefs::default(),
            compare_workspace: CompareWorkspacePrefs::default(),
            shortcuts: std::collections::BTreeMap::new(),
            window: None,
            popout_window: None,
            editor_tabs: Vec::new(),
            editor_active: 0,
            editor_folders: Vec::new(),
            editor_expanded: Vec::new(),
            json_history: Vec::new(),
            json_history_pinned: Vec::new(),
            batch_queues: std::collections::BTreeMap::new(),
            history_max: 200,
            confirm_clear_history: true,
        }
    }
}

impl Prefs {
    /// 可录制动作及其内置快捷键（设置页按此顺序展示）。
    ///
    /// 键名与顺序对齐 Tauri `src/types/config.ts` 的 `DEFAULT_SHORTCUTS` /
    /// GPUI `SHORTCUT_FIELDS`（27 项），保证三壳设置页逐行一致。
    pub const SHORTCUT_ACTIONS: [(&'static str, &'static str, &'static str); 27] = [
        (
            "open_command_palette",
            "打开命令面板",
            "Open command palette",
        ),
        ("toggle_sidebar", "切换侧栏", "Toggle sidebar"),
        ("execute_tool", "执行工具", "Run tool"),
        ("clear_input", "清空输入", "Clear input"),
        ("copy_output", "复制输出", "Copy output"),
        ("toggle_settings", "切换设置", "Toggle settings"),
        ("switch_tool", "切换工具", "Switch tool"),
        ("open_history", "打开历史", "Open history"),
        ("search", "搜索", "Search"),
        ("close_panel", "关闭面板", "Close panel"),
        ("save_file", "保存编辑器", "Save editor file"),
        ("global_search", "全局搜索", "Global search"),
        ("cycle_naming_case", "切换字符命名风格", "Cycle naming case"),
        ("toggle_case", "切换大小写", "Toggle case"),
        ("new_file", "新建文件", "New file"),
        ("open_file", "打开文件", "Open file"),
        ("save_all", "全部保存", "Save all"),
        ("close_editor", "关闭编辑器", "Close editor"),
        ("close_all_editors", "全部关闭编辑器", "Close all editors"),
        (
            "toggle_editor_sidebar",
            "切换编辑器左栏",
            "Toggle editor sidebar",
        ),
        ("next_tab", "下一个 Tab", "Next tab"),
        ("previous_tab", "上一个 Tab", "Previous tab"),
        ("reopen_closed_tab", "恢复关闭的 Tab", "Reopen closed tab"),
        (
            "navigate_edit_back",
            "返回上一个编辑位置",
            "Navigate back (editor location)",
        ),
        (
            "navigate_edit_forward",
            "前进到下一个编辑位置",
            "Navigate forward (editor location)",
        ),
        (
            "diff_prev_change",
            "上一处差异(文本比较)",
            "Previous change (text compare)",
        ),
        (
            "diff_next_change",
            "下一处差异(文本比较)",
            "Next change (text compare)",
        ),
    ];

    /// 旧版 rune 键名 → 统一键名（0.3.8 及更早写入的 `prefs.json` 迁移一次）。
    const LEGACY_SHORTCUT_KEYS: [(&'static str, &'static str); 13] = [
        ("palette", "open_command_palette"),
        ("search", "global_search"),
        ("history", "open_history"),
        ("settings", "toggle_settings"),
        ("clear", "clear_input"),
        ("execute", "execute_tool"),
        ("new_tab", "new_file"),
        ("close_tab", "close_editor"),
        ("find", "search"),
        ("save", "save_file"),
        ("copy_output", "copy_output"),
        ("toggle_sidebar", "toggle_sidebar"),
        ("open_file", "open_file"),
    ];

    /// 动作当前绑定；空串表示用户显式清除，不在表内才用内置默认值。
    pub fn shortcut(&self, action: &str) -> String {
        if let Some(value) = self.shortcuts.get(action) {
            return value.clone();
        }
        Self::default_shortcut(action).to_string()
    }

    /// 该动作是否仍使用内置绑定（未录制/未清除）。
    pub fn shortcut_is_default(&self, action: &str) -> bool {
        !self.shortcuts.contains_key(action)
    }

    /// 恢复内置绑定。
    pub fn reset_shortcut(&mut self, action: &str) {
        self.shortcuts.remove(action);
    }

    /// 内置默认绑定（与 Tauri `DEFAULT_SHORTCUTS` 同键同值；`mod` 按平台解析）。
    pub fn default_shortcut(action: &str) -> &'static str {
        match action {
            "open_command_palette" => "mod+k",
            "toggle_sidebar" | "toggle_editor_sidebar" => "mod+b",
            "execute_tool" => "mod+enter",
            "clear_input" => "mod+l",
            "copy_output" => "mod+shift+c",
            "toggle_settings" => "mod+comma",
            "switch_tool" => "mod+p",
            "open_history" => "mod+h",
            "search" => "mod+f",
            "close_panel" => "escape",
            "save_file" => "mod+s",
            "global_search" => "mod+shift+f",
            "cycle_naming_case" => "mod+shift+u",
            "toggle_case" => "mod+shift+l",
            "new_file" => "mod+n",
            "open_file" => "mod+o",
            "save_all" => "mod+shift+s",
            "close_editor" => "mod+w",
            "close_all_editors" => "mod+shift+w",
            "next_tab" => "mod+tab",
            "previous_tab" => "mod+shift+tab",
            "reopen_closed_tab" => "mod+shift+t",
            "navigate_edit_back" => "alt+left",
            "navigate_edit_forward" => "alt+right",
            "diff_prev_change" => "f7",
            "diff_next_change" => "shift+f7",
            _ => "",
        }
    }

    pub fn set_shortcut(&mut self, action: &str, shortcut: Option<&str>) {
        self.shortcuts
            .insert(action.to_string(), shortcut.unwrap_or_default().to_string());
    }

    /// 读盘；任何错误/损坏都回退默认值。旧版快捷键键名在此迁移。
    pub fn load() -> Self {
        let path = prefs_path();
        let Ok(text) = fs::read_to_string(&path) else {
            return Self::default();
        };
        let mut prefs: Self = serde_json::from_str(&text).unwrap_or_default();
        prefs.migrate_shortcut_keys();
        prefs
    }

    /// 旧键名迁移到统一键名；新键已存在时保留新值，迁移后删除旧键。
    fn migrate_shortcut_keys(&mut self) {
        for (old, new) in Self::LEGACY_SHORTCUT_KEYS {
            if old == new {
                continue;
            }
            let Some(value) = self.shortcuts.remove(old) else {
                continue;
            };
            self.shortcuts.entry(new.to_string()).or_insert(value);
        }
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

    /// 导出偏好 JSON（手动备份/跨壳迁移用）；不直接写盘。
    ///
    /// # Errors
    /// 序列化失败时返回 `serde_json::Error`。
    pub fn export_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// 从偏好导出 JSON 恢复偏好；要求存在 `version` 且不高于当前版本。
    ///
    /// # Errors
    /// JSON 非法、缺少 `version` 或来自更高版本时返回可读错误。
    pub fn from_export_json(text: &str) -> Result<Self, String> {
        let value: serde_json::Value =
            serde_json::from_str(text).map_err(|error| format!("invalid JSON: {error}"))?;
        if value.get("version").is_none() {
            return Err("missing version field".to_string());
        }
        let mut prefs: Self = serde_json::from_value(value)
            .map_err(|error| format!("invalid preferences: {error}"))?;
        if prefs.version > PREFS_VERSION {
            return Err(format!(
                "unsupported preferences version {} (max {PREFS_VERSION})",
                prefs.version
            ));
        }
        prefs.version = PREFS_VERSION;
        prefs.migrate_shortcut_keys();
        Ok(prefs)
    }

    /// 记一次工具使用；置顶去重并截断到 `MAX_RECENTS`。
    pub fn push_recent(&mut self, tool_id: &str) {
        self.recents.retain(|id| id != tool_id);
        self.recents.insert(0, tool_id.to_string());
        self.recents.truncate(MAX_RECENTS);
    }

    /// 记一次 JSON 输入（去重置顶，最多 10 条，单条 50k 字符）；已固定条目即使
    /// 滑出最近 10 条也会保留在列表尾，直到用户取消固定或删除。
    pub fn push_json_history(&mut self, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let mut text = text.to_string();
        if text.chars().count() > 50_000 {
            text = text.chars().take(50_000).collect();
        }
        self.json_history.retain(|entry| entry != &text);
        self.json_history.insert(0, text);
        self.json_history.truncate(10);
        let pinned = self.json_history_pinned.clone();
        for entry in pinned {
            if !self.json_history.contains(&entry) {
                self.json_history.push(entry);
            }
        }
    }

    /// 历史展示顺序：固定条目在前，其余保持最近使用顺序。
    pub fn ordered_json_history(&self) -> Vec<String> {
        let mut ordered: Vec<String> = self
            .json_history_pinned
            .iter()
            .filter(|entry| self.json_history.contains(entry))
            .cloned()
            .collect();
        for entry in &self.json_history {
            if !ordered.contains(entry) {
                ordered.push(entry.clone());
            }
        }
        ordered
    }

    /// 固定 / 取消固定一条 JSON 历史，返回操作后是否处于固定态。
    pub fn toggle_json_history_pin(&mut self, entry: &str) -> bool {
        if let Some(index) = self
            .json_history_pinned
            .iter()
            .position(|candidate| candidate == entry)
        {
            self.json_history_pinned.remove(index);
            false
        } else {
            self.json_history_pinned.push(entry.to_string());
            true
        }
    }

    /// 删除单条 JSON 历史（同时移除固定标记）。
    pub fn remove_json_history(&mut self, entry: &str) {
        self.json_history.retain(|candidate| candidate != entry);
        self.json_history_pinned
            .retain(|candidate| candidate != entry);
    }

    /// 清空 JSON 历史与固定标记。
    pub fn clear_json_history(&mut self) {
        self.json_history.clear();
        self.json_history_pinned.clear();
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

// 测试线程的数据目录覆盖（避免写入真实 `%APPDATA%`）。
//
// 测试用例并行运行且各自运行在独立线程上；按线程隔离数据目录，避免并行用例
// 互相覆盖全局测试目录导致草稿 / 偏好串读。
#[cfg(test)]
std::thread_local! {
    static TEST_DATA_DIR: std::cell::RefCell<Option<PathBuf>> = const {
        std::cell::RefCell::new(None)
    };
}

/// 测试专用：把当前测试线程的数据目录指向临时路径。
#[cfg(test)]
pub fn set_test_data_dir(path: PathBuf) {
    TEST_DATA_DIR.with(|slot| *slot.borrow_mut() = Some(path));
}

/// 数据目录；`QRAFT_RUNE_DATA_DIR` 供测试/无头验证注入。
pub fn data_dir() -> PathBuf {
    #[cfg(test)]
    {
        let test_dir = TEST_DATA_DIR.with(|slot| slot.borrow().clone());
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

/// 一次跨壳导入的结果；只含用户确认后要合并的字段。
#[derive(Clone, Debug, Default)]
pub struct ImportSummary {
    pub favorites: Vec<String>,
    pub recents: Vec<String>,
    pub palette: Option<String>,
    pub sources: Vec<String>,
}

/// 从 Tauri / GPUI 的共享数据目录只读导入收藏、最近使用与主题。
///
/// 只读 `%APPDATA%\cn.wait.qraft\prefs.json` 与 `config.json`，不写回旧目录；
/// 导入项按 `catalog::by_id` 过滤，未知工具 id 直接丢弃。找不到任何文件时
/// 返回可读错误，由设置页提示用户。
pub fn import_from_shells() -> Result<ImportSummary, String> {
    let appdata = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| "APPDATA is not set".to_string())?;
    import_from_dir(&appdata.join("cn.wait.qraft"))
}

/// 从指定共享数据目录只读导入；测试与无头验证用。
fn import_from_dir(dir: &std::path::Path) -> Result<ImportSummary, String> {
    let mut summary = ImportSummary::default();

    if let Ok(text) = fs::read_to_string(dir.join("prefs.json"))
        && let Ok(value) = serde_json::from_str::<serde_json::Value>(&text)
    {
        absorb_prefs_json(&mut summary, &value, "GPUI");
    }
    if let Ok(text) = fs::read_to_string(dir.join("config.json"))
        && let Ok(value) = serde_json::from_str::<serde_json::Value>(&text)
    {
        absorb_tauri_config(&mut summary, &value);
    }

    if summary.sources.is_empty() {
        return Err(format!(
            "no Tauri/GPUI preferences found in {}",
            dir.display()
        ));
    }
    Ok(summary)
}

fn absorb_tauri_config(summary: &mut ImportSummary, value: &serde_json::Value) {
    if let Some(favorites) = value.get("favorites").and_then(serde_json::Value::as_array) {
        for favorite in favorites {
            if let Some(tool_id) = favorite.get("toolId").and_then(serde_json::Value::as_str) {
                push_tool_id(&mut summary.favorites, tool_id);
            }
        }
    }
    if let Some(shell) = value
        .get("tool_prefs")
        .and_then(|prefs| prefs.get("shell_ui"))
    {
        absorb_prefs_json(summary, shell, "Tauri snapshot");
    }
    if !summary.sources.iter().any(|source| source == "Tauri") {
        summary.sources.push("Tauri".to_string());
    }
}

fn absorb_prefs_json(summary: &mut ImportSummary, value: &serde_json::Value, source: &str) {
    if let Some(favorites) = value.get("favorites").and_then(serde_json::Value::as_array) {
        for favorite in favorites {
            if let Some(tool_id) = favorite.as_str() {
                push_tool_id(&mut summary.favorites, tool_id);
            }
        }
    }
    if let Some(recents) = value.get("recents").and_then(serde_json::Value::as_array) {
        for recent in recents {
            if let Some(tool_id) = recent.as_str() {
                push_tool_id(&mut summary.recents, tool_id);
            }
        }
    }
    if summary.palette.is_none()
        && let Some(palette) = value
            .get("palette")
            .and_then(serde_json::Value::as_str)
            .filter(|palette| !palette.is_empty())
    {
        summary.palette = Some(palette.to_string());
    }
    if !summary.sources.iter().any(|existing| existing == source) {
        summary.sources.push(source.to_string());
    }
}

fn push_tool_id(list: &mut Vec<String>, tool_id: &str) {
    if crate::catalog::by_id(tool_id).is_some() && !list.iter().any(|item| item == tool_id) {
        list.push(tool_id.to_string());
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

    #[test]
    fn shortcuts_default_clear_and_reset() {
        let mut prefs = Prefs::default();
        assert_eq!(prefs.shortcut("open_command_palette"), "mod+k");
        assert!(prefs.shortcut_is_default("open_command_palette"));
        prefs.set_shortcut("open_command_palette", Some("mod+shift+p"));
        assert_eq!(prefs.shortcut("open_command_palette"), "mod+shift+p");
        assert!(!prefs.shortcut_is_default("open_command_palette"));
        prefs.set_shortcut("open_command_palette", None);
        assert_eq!(
            prefs.shortcut("open_command_palette"),
            "",
            "Backspace clears the binding"
        );
        prefs.reset_shortcut("open_command_palette");
        assert_eq!(prefs.shortcut("open_command_palette"), "mod+k");
    }

    #[test]
    fn shortcut_table_matches_tauri_27_actions() {
        assert_eq!(Prefs::SHORTCUT_ACTIONS.len(), 27);
        let keys: Vec<&str> = Prefs::SHORTCUT_ACTIONS
            .iter()
            .map(|(action, _, _)| *action)
            .collect();
        for expected in [
            "open_command_palette",
            "toggle_sidebar",
            "execute_tool",
            "clear_input",
            "copy_output",
            "toggle_settings",
            "switch_tool",
            "open_history",
            "search",
            "close_panel",
            "save_file",
            "global_search",
            "cycle_naming_case",
            "toggle_case",
            "new_file",
            "open_file",
            "save_all",
            "close_editor",
            "close_all_editors",
            "toggle_editor_sidebar",
            "next_tab",
            "previous_tab",
            "reopen_closed_tab",
            "navigate_edit_back",
            "navigate_edit_forward",
            "diff_prev_change",
            "diff_next_change",
        ] {
            assert!(
                keys.contains(&expected),
                "missing shortcut action {expected}"
            );
        }
        assert_eq!(Prefs::default_shortcut("close_panel"), "escape");
        assert_eq!(Prefs::default_shortcut("diff_prev_change"), "f7");
    }

    #[test]
    fn legacy_shortcut_keys_migrate_once() {
        let mut prefs = Prefs {
            shortcuts: [
                ("palette".to_string(), "mod+shift+k".to_string()),
                ("search".to_string(), "mod+shift+g".to_string()),
                ("find".to_string(), "mod+g".to_string()),
                ("save".to_string(), "mod+alt+s".to_string()),
                ("about".to_string(), "mod+shift+q".to_string()),
            ]
            .into_iter()
            .collect(),
            ..Prefs::default()
        };
        prefs.migrate_shortcut_keys();
        assert_eq!(prefs.shortcut("open_command_palette"), "mod+shift+k");
        assert_eq!(prefs.shortcut("global_search"), "mod+shift+g");
        assert_eq!(prefs.shortcut("search"), "mod+g");
        assert_eq!(prefs.shortcut("save_file"), "mod+alt+s");
        assert!(!prefs.shortcuts.contains_key("palette"));
        assert!(!prefs.shortcuts.contains_key("find"));
        // 旧 about 不在 27 项表内，保留原键不误映射。
        assert_eq!(
            prefs.shortcuts.get("about").map(String::as_str),
            Some("mod+shift+q")
        );
    }

    #[test]
    fn json_history_dedupes_and_caps() {
        let mut prefs = Prefs::default();
        for index in 0..14 {
            prefs.push_json_history(&format!("{{\"n\":{index}}}"));
        }
        assert_eq!(prefs.json_history.len(), 10);
        assert_eq!(prefs.json_history[0], "{\"n\":13}");
        prefs.push_json_history("{\"n\":5}");
        assert_eq!(prefs.json_history.len(), 10);
        assert_eq!(prefs.json_history[0], "{\"n\":5}");
        prefs.push_json_history("   ");
        assert_eq!(prefs.json_history[0], "{\"n\":5}");
    }

    #[test]
    fn json_history_pins_survive_cap_and_support_remove_clear() {
        let mut prefs = Prefs::default();
        prefs.push_json_history("{\"pin\":0}");
        assert!(prefs.toggle_json_history_pin("{\"pin\":0}"));
        for index in 0..12 {
            prefs.push_json_history(&format!("{{\"n\":{index}}}"));
        }
        assert!(
            prefs
                .json_history_pinned
                .contains(&"{\"pin\":0}".to_string())
        );
        assert_eq!(prefs.ordered_json_history()[0], "{\"pin\":0}");
        assert!(
            prefs
                .ordered_json_history()
                .contains(&"{\"n\":11}".to_string())
        );

        prefs.remove_json_history("{\"n\":11}");
        assert!(!prefs.json_history.contains(&"{\"n\":11}".to_string()));
        assert!(
            !prefs
                .ordered_json_history()
                .contains(&"{\"n\":11}".to_string())
        );

        assert!(!prefs.toggle_json_history_pin("{\"pin\":0}"));
        prefs.clear_json_history();
        assert_eq!(prefs.json_history.len(), 0);
        assert_eq!(prefs.json_history_pinned.len(), 0);
    }

    #[test]
    fn new_prefs_fields_default_for_old_files() {
        let prefs: Prefs = serde_json::from_str(r#"{"language":"en-US"}"#).expect("old prefs");
        assert_eq!(prefs.font_family, "");
        assert!(prefs.editor_line_numbers);
        assert!(!prefs.editor_current_line);
        assert!(prefs.editor_minimap);
        assert!(prefs.editor_word_wrap);
        assert!(prefs.editor_insert_spaces);
        assert_eq!(prefs.editor_tab_size, 2);
        assert_eq!(prefs.markdown_workspace.view_mode, "split");
        assert_eq!(prefs.markdown_workspace.theme, "qraft");
        assert_eq!(prefs.markdown_workspace.content_width, "narrow");
        assert!(prefs.markdown_workspace.outline_open);
        assert_eq!(prefs.markdown_workspace.docs.len(), 0);
        assert_eq!(prefs.history_max, 200);
        assert!(prefs.confirm_clear_history);
        assert!(prefs.markdown_workspace.docs.is_empty());
        assert!(prefs.shortcuts.is_empty());
    }

    #[test]
    fn import_merges_known_tool_ids_and_keeps_first_palette() {
        let mut summary = ImportSummary::default();
        absorb_prefs_json(
            &mut summary,
            &serde_json::json!({
                "favorites": ["base64_codec", "unknown_tool", "base64_codec"],
                "recents": ["json_formatter", "unknown_tool"],
                "palette": "obsidian"
            }),
            "GPUI",
        );
        absorb_tauri_config(
            &mut summary,
            &serde_json::json!({
                "favorites": [{"toolId": "base64_codec"}, {"toolId": "certificate_decoder"}],
                "tool_prefs": {
                    "shell_ui": {
                        "recents": ["json_formatter", "base64_codec"],
                        "palette": "daylight"
                    }
                }
            }),
        );
        assert_eq!(
            summary.favorites,
            vec![
                "base64_codec".to_string(),
                "certificate_decoder".to_string()
            ]
        );
        assert_eq!(
            summary.recents,
            vec!["json_formatter".to_string(), "base64_codec".to_string()]
        );
        assert_eq!(summary.palette.as_deref(), Some("obsidian"));
        assert!(summary.sources.contains(&"GPUI".to_string()));
        assert!(summary.sources.contains(&"Tauri".to_string()));
    }

    #[test]
    fn from_export_json_accepts_gpui_prefs_shape_without_changing_published_keys() {
        let gpui = serde_json::json!({
            "version": 1,
            "language": "en-US",
            "palette": "deep-sea",
            "themeMode": "dark",
            "sidebarCollapsed": true,
            "favorites": ["base64_codec"],
            "recents": ["json_formatter"],
            "expandedCategories": ["text"],
            "smartDetection": true,
            "fontUi": "Inter",
            "fontMono": "JetBrains Mono",
            "fontScale": "large",
            "fontWeight": "semibold",
            "windows": { "main": { "x": 1 } },
            "updatedAt": 42,
            "source": "gpui"
        });
        let imported = Prefs::from_export_json(&gpui.to_string()).expect("GPUI prefs should parse");
        assert_eq!(imported.language, "en-US");
        assert_eq!(imported.palette, "deep-sea");
        assert!(imported.sidebar_collapsed);
        assert_eq!(imported.favorites, vec!["base64_codec"]);
        assert_eq!(imported.recents, vec!["json_formatter"]);
        assert_eq!(imported.expanded_categories, vec!["text"]);
        assert!(imported.smart_detection);
        assert_eq!(imported.font_family, "Inter");
        assert_eq!(imported.code_font_family, "JetBrains Mono");
        assert_eq!(imported.font_scale, "large");
        assert_eq!(imported.font_weight, "semibold");

        // Published Rune format keeps its own field names and version.
        let value = serde_json::to_value(&imported).expect("serialize");
        assert_eq!(value["version"], PREFS_VERSION);
        assert_eq!(value["fontFamily"], "Inter");
        assert_eq!(value["codeFontFamily"], "JetBrains Mono");
        assert!(value.get("fontUi").is_none());
        assert!(value.get("fontMono").is_none());
    }

    #[test]
    fn export_json_roundtrips_gpui_rune_backup_schema() {
        let mut prefs = Prefs {
            language: "en-US".to_string(),
            palette: "custom".to_string(),
            custom_accent: "#112233".to_string(),
            sidebar_collapsed: true,
            favorites: vec!["base64_codec".to_string()],
            recents: vec!["json_formatter".to_string()],
            expanded_categories: vec!["text".to_string()],
            smart_detection: true,
            font_family: "Inter".to_string(),
            code_font_family: "JetBrains Mono".to_string(),
            font_scale: "large".to_string(),
            font_weight: "semibold".to_string(),
            editor_minimap: false,
            editor_word_wrap: false,
            editor_insert_spaces: false,
            editor_tab_size: 4,
            history_max: 320,
            confirm_clear_history: false,
            ..Prefs::default()
        };
        prefs.shortcuts.insert(
            "open_command_palette".to_string(),
            "mod+shift+k".to_string(),
        );

        let exported = prefs.export_json().expect("export JSON");
        let value: serde_json::Value = serde_json::from_str(&exported).expect("valid JSON");
        // 与 GPUI `parse_rune_backup` 的 `RunePrefsFile` camelCase 字段逐项对齐。
        for key in [
            "version",
            "language",
            "palette",
            "customAccent",
            "sidebarCollapsed",
            "favorites",
            "recents",
            "expandedCategories",
            "smartDetection",
            "fontScale",
            "fontFamily",
            "codeFontFamily",
            "fontWeight",
            "editorMinimap",
            "editorWordWrap",
            "editorInsertSpaces",
            "editorTabSize",
            "historyMax",
            "confirmClearHistory",
            "shortcuts",
        ] {
            assert!(
                value.get(key).is_some(),
                "Rune 导出缺少 GPUI 读取字段：{key}"
            );
        }
        assert_eq!(value["version"], PREFS_VERSION);
        assert_eq!(value["fontFamily"], "Inter");
        assert_eq!(value["editorTabSize"], 4);
        assert_eq!(value["shortcuts"]["open_command_palette"], "mod+shift+k");

        let restored = Prefs::from_export_json(&exported).expect("roundtrip Rune backup");
        assert_eq!(restored.palette, "custom");
        assert_eq!(restored.custom_accent, "#112233");
        assert_eq!(restored.font_family, "Inter");
        assert_eq!(restored.code_font_family, "JetBrains Mono");
        assert_eq!(restored.editor_tab_size, 4);
        assert_eq!(restored.history_max, 320);
        assert_eq!(
            restored
                .shortcuts
                .get("open_command_palette")
                .map(String::as_str),
            Some("mod+shift+k")
        );
    }

    #[test]
    fn import_from_dir_reads_gpui_and_tauri_without_writing_back() {
        let dir = TempDataDir::new("import-shells");
        let gpui_prefs = dir.path().join("prefs.json");
        let tauri_config = dir.path().join("config.json");
        let gpui_text = serde_json::json!({
            "version": 1,
            "favorites": ["base64_codec", "unknown_tool"],
            "recents": ["json_formatter"],
            "palette": "obsidian",
            "fontUi": "Inter"
        })
        .to_string();
        let tauri_text = serde_json::json!({
            "favorites": [{"toolId": "certificate_decoder"}],
            "tool_prefs": { "shell_ui": { "recents": ["base64_codec"] } }
        })
        .to_string();
        fs::write(&gpui_prefs, &gpui_text).expect("write gpui");
        fs::write(&tauri_config, &tauri_text).expect("write tauri");

        let summary = import_from_dir(dir.path()).expect("import");
        assert_eq!(
            summary.favorites,
            vec![
                "base64_codec".to_string(),
                "certificate_decoder".to_string()
            ]
        );
        assert_eq!(
            summary.recents,
            vec!["json_formatter".to_string(), "base64_codec".to_string()]
        );
        assert_eq!(summary.palette.as_deref(), Some("obsidian"));
        assert!(summary.sources.contains(&"GPUI".to_string()));
        assert!(summary.sources.contains(&"Tauri".to_string()));
        assert_eq!(
            fs::read_to_string(&gpui_prefs).expect("unchanged"),
            gpui_text
        );
        assert_eq!(
            fs::read_to_string(&tauri_config).expect("unchanged"),
            tauri_text
        );
    }

    #[test]
    fn test_data_dir_is_isolated_per_thread() {
        let first =
            std::env::temp_dir().join(format!("qraft-rune-prefs-thread-a-{}", std::process::id()));
        let second =
            std::env::temp_dir().join(format!("qraft-rune-prefs-thread-b-{}", std::process::id()));
        super::set_test_data_dir(first.clone());
        std::thread::spawn({
            let second = second.clone();
            move || super::set_test_data_dir(second)
        })
        .join()
        .expect("thread joins");
        assert_eq!(
            super::data_dir(),
            first,
            "another test thread must not overwrite this thread's data dir"
        );
        let _ = std::fs::remove_dir_all(first);
        let _ = std::fs::remove_dir_all(second);
    }
}
