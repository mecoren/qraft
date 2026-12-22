//! GPUI 壳的偏好存储（`prefs.json`）。
//!
//! Tauri 的收藏 / 最近使用 / 主题 / 侧栏状态存在 `WebView2` `localStorage`；
//! GPUI 不能读 localStorage 作为主存储，因此用同目录 `prefs.json`。
//! 两侧通过 `config.json` 的 `tool_prefs.shell_ui` 快照同步：快照带
//! `updatedAt` / `source`，启动时采用更新时间较新的一份，保存时写回。
//! 解析失败一律回退默认值，不阻塞启动，也不改写 Tauri 已发布的数据文件。

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const PREFS_VERSION: u32 = 1;
const MAX_RECENTS: usize = 12;

/// `prefs.json` 根结构。字段用 camelCase，便于将来手动导入/导出。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Prefs {
    #[serde(default = "prefs_version")]
    pub version: u32,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_palette")]
    pub palette: String,
    /// light / dark / system
    #[serde(default = "default_theme_mode")]
    pub theme_mode: String,
    #[serde(default)]
    pub sidebar_collapsed: bool,
    #[serde(default)]
    pub favorites: Vec<String>,
    #[serde(default)]
    pub recents: Vec<String>,
    /// 侧栏展开的分类 id（与 Tauri `uiStore.expandedCategories` 同语义，默认全收起）。
    #[serde(default)]
    pub expanded_categories: Vec<String>,
    /// 剪贴板智能检测默认关闭（与 Tauri `smartDetectionEnabled` 一致：opt-in）。
    #[serde(default)]
    pub smart_detection: bool,
    /// 界面字体族；空串表示使用系统默认。
    #[serde(default)]
    pub font_ui: String,
    /// 代码字体族；空串表示由主题选择等宽字体。
    #[serde(default)]
    pub font_mono: String,
    /// 字号档位：small / standard / large / xlarge / xxlarge。
    #[serde(default = "default_font_scale")]
    pub font_scale: String,
    /// 字重档位：light / regular / medium / semibold / bold。
    #[serde(default = "default_font_weight")]
    pub font_weight: String,
    /// 预留：窗口 label → 尺寸/位置；M1 窗口态落地后使用。
    #[serde(default)]
    pub windows: HashMap<String, serde_json::Value>,
    /// 最后修改时间（Unix 毫秒），用于与 Tauri 快照做最后写入者胜出。
    #[serde(default)]
    pub updated_at: u64,
    /// 最后写入方：gpui / tauri；空字符串按旧数据兼容处理。
    #[serde(default)]
    pub source: String,
}

const fn prefs_version() -> u32 {
    PREFS_VERSION
}

fn default_language() -> String {
    "zh-CN".to_string()
}

fn default_palette() -> String {
    "daylight".to_string()
}

fn default_theme_mode() -> String {
    "light".to_string()
}

fn default_font_scale() -> String {
    "standard".to_string()
}

fn default_font_weight() -> String {
    "regular".to_string()
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            version: PREFS_VERSION,
            language: default_language(),
            palette: default_palette(),
            theme_mode: default_theme_mode(),
            sidebar_collapsed: false,
            favorites: Vec::new(),
            recents: Vec::new(),
            expanded_categories: Vec::new(),
            smart_detection: false,
            font_ui: String::new(),
            font_mono: String::new(),
            font_scale: default_font_scale(),
            font_weight: default_font_weight(),
            windows: HashMap::new(),
            updated_at: 0,
            source: String::new(),
        }
    }
}

impl Prefs {
    /// 切换收藏；返回切换后的状态。
    pub fn toggle_favorite(&mut self, tool_id: &str) -> bool {
        if let Some(index) = self.favorites.iter().position(|id| id == tool_id) {
            self.favorites.remove(index);
            false
        } else {
            self.favorites.push(tool_id.to_string());
            true
        }
    }

    pub fn is_favorite(&self, tool_id: &str) -> bool {
        self.favorites.iter().any(|id| id == tool_id)
    }

    /// 最近使用置顶并去重，上限 12（与 `uiStore` 一致）。
    pub fn push_recent(&mut self, tool_id: &str) {
        self.recents.retain(|id| id != tool_id);
        self.recents.insert(0, tool_id.to_string());
        self.recents.truncate(MAX_RECENTS);
    }
}

/// Rune 偏好备份的版本上限（与 `apps/desktop-rune/src/prefs.rs` 的 `PREFS_VERSION` 同步）。
pub const RUNE_PREFS_VERSION: u32 = 1;

/// 从 Rune 备份解析出的编辑器展示设置（映射到 `config.json#editor.display`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuneEditorImport {
    pub minimap: bool,
    pub word_wrap: bool,
    pub insert_spaces: bool,
    pub tab_size: u32,
}

/// 从 Rune 偏好 JSON / `prefs.json` 解析出的跨壳迁移载荷。
#[derive(Debug, Clone)]
pub struct RuneBackup {
    pub prefs: Prefs,
    pub editor: RuneEditorImport,
    /// 已转换为 GPUI 显示格式（`Ctrl+Shift+F`）的快捷键；仅含本壳认识的动作。
    pub shortcuts: Vec<(String, String)>,
    pub max_history: Option<usize>,
    pub confirm_on_clear: Option<bool>,
    pub custom_accent: Option<String>,
}

/// 一次 Rune → GPUI 迁移的摘要（设置页 Toast 与测试断言用）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuneImportSummary {
    pub favorites: usize,
    pub recents: usize,
    pub shortcuts: usize,
    pub language: String,
    pub palette: String,
}

/// Rune 导出/落盘 JSON 的解析视图；字段与 Rune `Prefs` 的 camelCase 键一致。
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct RunePrefsFile {
    language: String,
    palette: String,
    sidebar_collapsed: bool,
    favorites: Vec<String>,
    recents: Vec<String>,
    expanded_categories: Vec<String>,
    smart_detection: bool,
    font_scale: String,
    font_family: String,
    code_font_family: String,
    font_weight: String,
    custom_accent: String,
    editor_minimap: Option<bool>,
    editor_word_wrap: Option<bool>,
    editor_insert_spaces: Option<bool>,
    editor_tab_size: Option<u8>,
    history_max: Option<u32>,
    confirm_clear_history: Option<bool>,
    shortcuts: std::collections::BTreeMap<String, String>,
}

/// 只保留目录中仍存在、未砍掉且不是默认欢迎页的工具 id，并去重。
fn filter_tool_ids(ids: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for id in ids {
        let valid = crate::catalog::find(&id).is_some_and(|entry| {
            !crate::catalog::is_cut(entry.id) && entry.id != crate::catalog::DEFAULT_TOOL_ID
        });
        if valid && !out.iter().any(|existing| existing == &id) {
            out.push(id);
        }
    }
    out
}

/// Rune 快捷键（`mod+shift+k` / `comma` / `escape`）→ GPUI 显示格式（`Ctrl+Shift+K`）。
fn convert_rune_shortcut(chord: &str) -> Option<String> {
    let parts: Vec<&str> = chord
        .split('+')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    let (key_raw, modifiers) = parts.split_last()?;

    let (mut ctrl, mut alt, mut shift, mut sup) = (false, false, false, false);
    for modifier in modifiers {
        match modifier.to_ascii_lowercase().as_str() {
            "mod" | "ctrl" | "control" => ctrl = true,
            "alt" | "option" => alt = true,
            "shift" => shift = true,
            "meta" | "cmd" | "command" | "super" | "platform" | "win" => sup = true,
            _ => return None,
        }
    }

    let lower = key_raw.to_ascii_lowercase();
    let key = match lower.as_str() {
        "comma" => ",".to_string(),
        "period" | "dot" => ".".to_string(),
        "slash" => "/".to_string(),
        "backslash" => "\\".to_string(),
        "semicolon" => ";".to_string(),
        "quote" | "apostrophe" => "'".to_string(),
        "backtick" | "grave" => "`".to_string(),
        "minus" => "-".to_string(),
        "equal" | "equals" => "=".to_string(),
        "bracketleft" | "leftbracket" => "[".to_string(),
        "bracketright" | "rightbracket" => "]".to_string(),
        "space" => "Space".to_string(),
        "enter" | "return" => "Enter".to_string(),
        "escape" | "esc" => "Esc".to_string(),
        "tab" => "Tab".to_string(),
        "backspace" => "Backspace".to_string(),
        "delete" | "del" => "Delete".to_string(),
        "insert" | "ins" => "Insert".to_string(),
        "home" => "Home".to_string(),
        "end" => "End".to_string(),
        "pageup" => "PageUp".to_string(),
        "pagedown" => "PageDown".to_string(),
        "up" | "arrowup" => "Up".to_string(),
        "down" | "arrowdown" => "Down".to_string(),
        "left" | "arrowleft" => "Left".to_string(),
        "right" | "arrowright" => "Right".to_string(),
        other if other.len() == 1 => other.to_ascii_uppercase(),
        other if other.starts_with('f') && other[1..].chars().all(|ch| ch.is_ascii_digit()) => {
            other.to_ascii_uppercase()
        }
        _ => return None,
    };

    let mut combo = String::new();
    if ctrl {
        combo.push_str("Ctrl+");
    }
    if alt {
        combo.push_str("Alt+");
    }
    if shift {
        combo.push_str("Shift+");
    }
    if sup {
        combo.push_str("Super+");
    }
    combo.push_str(&key);
    Some(combo)
}

/// 壳层认识的快捷键动作 id（与 GPUI `QraftShell::SHORTCUT_FIELDS` / NSH `SHORTCUT_DEFAULTS` 对齐）。
/// 放在共享文件内避免 NSH ext 通过 `#[path]` 编译时引用 GPUI 专属 `crate::ui` 模块。
const KNOWN_SHORTCUT_ACTIONS: [&str; 27] = [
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
];

/// 解析 Rune 偏好导出 JSON / `prefs.json`。
///
/// 要求存在 `version` 且不高于 [`RUNE_PREFS_VERSION`]，未来版本直接拒绝；
/// 只读解析，不接触 Rune 数据目录。未知工具 id 会被过滤，快捷键转换为
/// GPUI 显示格式，编辑器/历史字段作为返回值附带，由调用方写入共享配置。
///
/// # Errors
/// JSON 非法、缺少/不支持 `version` 或字段类型不匹配时返回可读错误。
pub fn parse_rune_backup(text: &str) -> Result<RuneBackup, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|error| format!("invalid JSON: {error}"))?;
    let version = value
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| "missing version field".to_string())?;
    if version > u64::from(RUNE_PREFS_VERSION) {
        return Err(format!(
            "unsupported Rune preferences version {version} (max {RUNE_PREFS_VERSION})"
        ));
    }
    let file: RunePrefsFile = serde_json::from_value(value)
        .map_err(|error| format!("invalid Rune preferences: {error}"))?;

    let defaults = Prefs::default();
    let palette = if file.palette.trim().is_empty() {
        defaults.palette
    } else {
        file.palette
    };
    let theme_mode = match palette.as_str() {
        "obsidian" | "deep-sea" | "twilight" | "emerald-night" => "dark",
        "system" | "custom" => palette.as_str(),
        _ => "light",
    };
    let prefs = Prefs {
        version: PREFS_VERSION,
        language: if file.language.trim().is_empty() {
            defaults.language
        } else {
            file.language
        },
        palette: palette.clone(),
        theme_mode: theme_mode.to_string(),
        sidebar_collapsed: file.sidebar_collapsed,
        favorites: filter_tool_ids(file.favorites),
        recents: filter_tool_ids(file.recents)
            .into_iter()
            .take(MAX_RECENTS)
            .collect(),
        expanded_categories: file.expanded_categories,
        smart_detection: file.smart_detection,
        font_ui: file.font_family,
        font_mono: file.code_font_family,
        font_scale: if file.font_scale.trim().is_empty() {
            defaults.font_scale
        } else {
            file.font_scale
        },
        font_weight: if file.font_weight.trim().is_empty() {
            defaults.font_weight
        } else {
            file.font_weight
        },
        windows: HashMap::new(),
        updated_at: 0,
        source: String::new(),
    };
    let mut shortcuts: Vec<(String, String)> = file
        .shortcuts
        .iter()
        .filter(|(action, _)| KNOWN_SHORTCUT_ACTIONS.contains(&action.as_str()))
        .filter_map(|(action, chord)| {
            convert_rune_shortcut(chord).map(|combo| (action.clone(), combo))
        })
        .collect();
    shortcuts.sort_by(|left, right| left.0.cmp(&right.0));
    let editor = RuneEditorImport {
        minimap: file.editor_minimap.unwrap_or(true),
        word_wrap: file.editor_word_wrap.unwrap_or(true),
        insert_spaces: file.editor_insert_spaces.unwrap_or(true),
        tab_size: u32::from(file.editor_tab_size.unwrap_or(2).clamp(1, 8)),
    };
    let max_history = file
        .history_max
        .map(|value| usize::try_from(value).unwrap_or(usize::MAX))
        .filter(|value| *value > 0 && *value <= 10_000);
    let custom_accent = (palette == "custom" && !file.custom_accent.trim().is_empty())
        .then_some(file.custom_accent);
    Ok(RuneBackup {
        prefs,
        editor,
        shortcuts,
        max_history,
        confirm_on_clear: file.confirm_clear_history,
        custom_accent,
    })
}

/// Rune 壳数据目录（只读）：优先 `QRAFT_RUNE_DATA_DIR`，否则与 Rune 自身同样解析。
pub fn rune_data_dir() -> PathBuf {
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

/// 只读读取 `<dir>/prefs.json` 并解析；不写回 Rune 目录。
///
/// # Errors
/// 文件缺失/不可读或内容非法时返回可读错误。
pub fn read_rune_backup_dir(dir: &Path) -> Result<RuneBackup, String> {
    let path = dir.join("prefs.json");
    let text = std::fs::read_to_string(&path)
        .map_err(|error| format!("failed to read {}: {error}", path.display()))?;
    parse_rune_backup(&text)
}

/// Tauri 写入 `config.json` 的跨壳偏好快照（`tool_prefs.shell_ui`）。
///
/// 字段全部可选：旧版本可能只写其中一部分，缺失项保持 GPUI 默认值。
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
struct ShellPrefsSnapshot {
    favorites: Vec<String>,
    recents: Vec<String>,
    sidebar_collapsed: bool,
    expanded_categories: Vec<String>,
    smart_detection: bool,
    palette: String,
    theme_mode: String,
    font_ui: String,
    font_mono: String,
    font_scale: String,
    font_weight: String,
    updated_at: u64,
    source: String,
}

impl Prefs {
    /// 从共享快照构造偏好；空字段回退默认值。
    #[allow(clippy::field_reassign_with_default)]
    fn from_snapshot(snapshot: ShellPrefsSnapshot) -> Self {
        let mut prefs = Self::default();
        prefs.favorites = snapshot.favorites;
        prefs.recents = snapshot.recents.into_iter().take(MAX_RECENTS).collect();
        prefs.sidebar_collapsed = snapshot.sidebar_collapsed;
        prefs.expanded_categories = snapshot.expanded_categories;
        prefs.smart_detection = snapshot.smart_detection;
        if !snapshot.palette.is_empty() {
            prefs.palette = snapshot.palette;
        }
        if !snapshot.theme_mode.is_empty() {
            prefs.theme_mode = snapshot.theme_mode;
        }
        prefs.font_ui = snapshot.font_ui;
        prefs.font_mono = snapshot.font_mono;
        if !snapshot.font_scale.is_empty() {
            prefs.font_scale = snapshot.font_scale;
        }
        if !snapshot.font_weight.is_empty() {
            prefs.font_weight = snapshot.font_weight;
        }
        prefs.updated_at = snapshot.updated_at;
        prefs.source = if snapshot.source.is_empty() {
            "tauri".to_string()
        } else {
            snapshot.source
        };
        prefs
    }

    /// 序列化为共享快照；`updatedAt` / `source` 由保存路径盖章。
    fn to_snapshot(&self) -> ShellPrefsSnapshot {
        ShellPrefsSnapshot {
            favorites: self.favorites.clone(),
            recents: self.recents.clone(),
            sidebar_collapsed: self.sidebar_collapsed,
            expanded_categories: self.expanded_categories.clone(),
            smart_detection: self.smart_detection,
            palette: self.palette.clone(),
            theme_mode: self.theme_mode.clone(),
            font_ui: self.font_ui.clone(),
            font_mono: self.font_mono.clone(),
            font_scale: self.font_scale.clone(),
            font_weight: self.font_weight.clone(),
            updated_at: self.updated_at,
            source: self.source.clone(),
        }
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

/// 读取 `config.json` 的 `tool_prefs.shell_ui` 快照。
fn import_from_config_path(path: &Path) -> Option<Prefs> {
    let raw = std::fs::read_to_string(path).ok()?;
    let config: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let snapshot = config.get("tool_prefs")?.get("shell_ui")?;
    let snapshot: ShellPrefsSnapshot = serde_json::from_value(snapshot.clone()).ok()?;
    Some(Prefs::from_snapshot(snapshot))
}

/// 把 GPUI 偏好写入共享快照；已有更新快照时让位，避免旧值覆盖新值。
fn sync_snapshot_to_config_path(path: &Path, data: &Prefs) {
    let Ok(snapshot) = serde_json::to_value(data.to_snapshot()) else {
        return;
    };
    let mut config = std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    if !config.is_object() {
        config = serde_json::json!({});
    }
    let existing = config
        .get("tool_prefs")
        .and_then(|value| value.get("shell_ui"))
        .and_then(|value| value.get("updatedAt"))
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    if data.updated_at < existing {
        return;
    }
    let Some(root) = config.as_object_mut() else {
        return;
    };
    let tool_prefs = root
        .entry("tool_prefs")
        .or_insert_with(|| serde_json::json!({}));
    if !tool_prefs.is_object() {
        *tool_prefs = serde_json::json!({});
    }
    if let Some(map) = tool_prefs.as_object_mut() {
        map.insert("shell_ui".to_string(), snapshot);
    }
    let Ok(json) = serde_json::to_vec_pretty(&config) else {
        return;
    };
    write_atomic(path, &json, None);
}

/// 带路径的偏好存储；写盘为同目录临时文件 + rename。
pub struct PrefsStore {
    path: PathBuf,
    config_path: Option<PathBuf>,
    data: Prefs,
}

impl PrefsStore {
    /// 读取 `prefs.json`；本地与共享快照谁更新用谁。
    ///
    /// 解析失败的文件不会被覆盖，除非调用方显式 `save()`；启动路径应保持
    /// 只读，避免把用户的半截文件当成默认值写回。
    pub fn load(path: impl Into<PathBuf>) -> Self {
        let config_path = if cfg!(test) {
            None
        } else {
            Some(qraft_runtime::paths::config_path())
        };
        Self::load_with_config(path, config_path)
    }

    /// 测试/多档案入口：显式指定共享 `config.json` 路径。
    pub fn load_with_config(path: impl Into<PathBuf>, config_path: Option<PathBuf>) -> Self {
        let path = path.into();
        let local = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Prefs>(&raw).ok());
        let imported = config_path.as_deref().and_then(import_from_config_path);
        let data = match (local, imported) {
            (Some(local), Some(imported)) if imported.updated_at > local.updated_at => imported,
            (Some(local), _) => local,
            (None, Some(imported)) => imported,
            (None, None) => Prefs::default(),
        };
        Self {
            path,
            config_path,
            data,
        }
    }

    pub const fn data(&self) -> &Prefs {
        &self.data
    }

    pub const fn data_mut(&mut self) -> &mut Prefs {
        &mut self.data
    }

    #[allow(dead_code)] // 诊断/后续导入导出
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 把解析好的 Rune 备份合并进本壳偏好：保留 GPUI 专属窗口表，
    /// `updatedAt` / `source` 在下次 `save()` 统一盖章；返回迁移摘要。
    pub fn apply_rune_backup(&mut self, backup: &RuneBackup) -> RuneImportSummary {
        let windows = std::mem::take(&mut self.data.windows);
        let updated_at = self.data.updated_at;
        let source = self.data.source.clone();
        self.data = Prefs {
            windows,
            updated_at,
            source,
            ..backup.prefs.clone()
        };
        RuneImportSummary {
            favorites: self.data.favorites.len(),
            recents: self.data.recents.len(),
            shortcuts: backup.shortcuts.len(),
            language: self.data.language.clone(),
            palette: self.data.palette.clone(),
        }
    }

    /// 原子写盘；失败只记日志，不阻断 UI。
    pub fn save(&self) {
        let data = self.stamped();
        let Ok(json) = serde_json::to_vec_pretty(&data) else {
            return;
        };
        write_atomic(&self.path, &json, None);
        self.sync_config(&data);
    }

    /// 后台写盘：调用方在 UI 事件里使用，避免每次点击偏好都同步落盘。
    ///
    /// 每次调用递增全局代次，只有最新代次允许 rename；旧线程若已被超越
    /// 直接丢弃临时文件，因此并发写不会把较旧快照覆盖到新快照上。
    pub fn save_async(&self) {
        use std::sync::atomic::{AtomicU64, Ordering};

        static SAVE_SEQ: AtomicU64 = AtomicU64::new(0);

        let data = self.stamped();
        let Ok(json) = serde_json::to_vec_pretty(&data) else {
            return;
        };
        let path = self.path.clone();
        let config_path = self.config_path.clone();
        let seq = SAVE_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
        std::thread::spawn(move || {
            write_atomic(&path, &json, Some((&SAVE_SEQ, seq)));
            // 代次已被更新写超越时，连共享快照也放弃，避免旧值后写。
            if SAVE_SEQ.load(Ordering::SeqCst) != seq {
                return;
            }
            if let Some(config_path) = config_path {
                sync_snapshot_to_config_path(&config_path, &data);
            }
        });
    }

    /// 保存时盖章：每次写盘都刷新 `updatedAt`，让另一侧能判断新旧。
    fn stamped(&self) -> Prefs {
        let mut data = self.data.clone();
        data.updated_at = now_ms();
        data.source = "gpui".to_string();
        data
    }

    fn sync_config(&self, data: &Prefs) {
        if let Some(path) = self.config_path.as_deref() {
            sync_snapshot_to_config_path(path, data);
        }
    }
}

/// 同目录临时文件 + rename；`stale` 为 `(代次计数器, 本代次)` 时，
/// 写前/rename 前各检查一次，被更新代次超越则放弃。
fn write_atomic(path: &Path, json: &[u8], stale: Option<(&std::sync::atomic::AtomicU64, u64)>) {
    use std::sync::atomic::Ordering;

    if let Some((seq, mine)) = stale
        && seq.load(Ordering::SeqCst) != mine
    {
        return;
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = if let Some((_, seq)) = stale {
        path.with_extension(format!("json.{seq}.tmp"))
    } else {
        path.with_extension("json.tmp")
    };
    if std::fs::write(&tmp, json).is_err() {
        return;
    }
    if let Some((seq, mine)) = stale
        && seq.load(Ordering::SeqCst) != mine
    {
        let _ = std::fs::remove_file(&tmp);
        return;
    }
    if std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_stable() {
        let prefs = Prefs::default();
        assert_eq!(prefs.language, "zh-CN");
        assert_eq!(prefs.palette, "daylight");
        assert_eq!(prefs.favorites, Vec::<String>::new());
        assert!(!prefs.sidebar_collapsed);
    }

    #[test]
    fn favorites_toggle_and_recents_cap() {
        let mut prefs = Prefs::default();
        assert!(prefs.toggle_favorite("base64_codec"));
        assert!(prefs.is_favorite("base64_codec"));
        assert!(!prefs.toggle_favorite("base64_codec"));
        assert!(!prefs.is_favorite("base64_codec"));

        for index in 0..20 {
            prefs.push_recent(&format!("tool_{index}"));
        }
        assert_eq!(prefs.recents.len(), MAX_RECENTS);
        assert_eq!(prefs.recents[0], "tool_19");
        prefs.push_recent("tool_19");
        assert_eq!(prefs.recents.len(), MAX_RECENTS);
        assert_eq!(prefs.recents[0], "tool_19");
    }

    #[test]
    fn snapshot_maps_tauri_prefs_and_falls_back_for_empty_fields() {
        let prefs = Prefs::from_snapshot(ShellPrefsSnapshot {
            favorites: vec!["base64_codec".to_string()],
            recents: (0..20).map(|index| format!("tool_{index}")).collect(),
            sidebar_collapsed: true,
            expanded_categories: vec!["text".to_string()],
            smart_detection: true,
            palette: "obsidian".to_string(),
            theme_mode: "dark".to_string(),
            font_ui: "Inter".to_string(),
            font_mono: "JetBrains Mono".to_string(),
            font_scale: "large".to_string(),
            font_weight: "semibold".to_string(),
            updated_at: 42,
            source: "tauri".to_string(),
        });
        assert_eq!(prefs.favorites, vec!["base64_codec"]);
        assert_eq!(prefs.recents.len(), MAX_RECENTS);
        assert!(prefs.sidebar_collapsed);
        assert!(prefs.smart_detection);
        assert_eq!(prefs.palette, "obsidian");
        assert_eq!(prefs.theme_mode, "dark");
        assert_eq!(prefs.font_ui, "Inter");
        assert_eq!(prefs.font_scale, "large");
        assert_eq!(prefs.font_weight, "semibold");
        assert_eq!(prefs.updated_at, 42);
        assert_eq!(prefs.source, "tauri");

        let empty = Prefs::from_snapshot(ShellPrefsSnapshot::default());
        assert_eq!(empty.palette, "daylight");
        assert_eq!(empty.theme_mode, "light");
        assert_eq!(empty.font_scale, "standard");
        assert_eq!(empty.font_weight, "regular");
    }

    #[test]
    fn store_roundtrips_and_recovers_from_corruption() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("prefs.json");
        let mut store = PrefsStore::load(&path);
        store.data_mut().sidebar_collapsed = true;
        store.data_mut().toggle_favorite("json_formatter");
        store.save();

        let reloaded = PrefsStore::load(&path);
        assert!(reloaded.data().sidebar_collapsed);
        assert!(reloaded.data().is_favorite("json_formatter"));

        std::fs::write(&path, "not json").unwrap();
        let recovered = PrefsStore::load(&path);
        assert_eq!(recovered.data().language, "zh-CN");
    }

    #[test]
    fn newer_shared_snapshot_wins_and_save_stamps_gpui_source() {
        let dir = tempfile::tempdir().unwrap();
        let prefs_path = dir.path().join("prefs.json");
        let config_path = dir.path().join("config.json");
        std::fs::write(
            &config_path,
            serde_json::json!({
                "version": 1,
                "tool_prefs": {
                    "shell_ui": {
                        "favorites": ["uuid_generator"],
                        "palette": "obsidian",
                        "updatedAt": 200,
                        "source": "tauri"
                    }
                }
            })
            .to_string(),
        )
        .unwrap();

        let store = PrefsStore::load_with_config(&prefs_path, Some(config_path.clone()));
        assert!(store.data().is_favorite("uuid_generator"));
        assert_eq!(store.data().palette, "obsidian");

        store.save();
        let config: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&config_path).unwrap()).unwrap();
        assert_eq!(config["tool_prefs"]["shell_ui"]["source"], "gpui");
        assert_eq!(
            config["tool_prefs"]["shell_ui"]["favorites"],
            serde_json::json!(["uuid_generator"])
        );
        assert!(
            config["tool_prefs"]["shell_ui"]["updatedAt"]
                .as_u64()
                .unwrap()
                >= 200
        );
    }

    #[test]
    fn stale_gpui_save_does_not_overwrite_newer_shared_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        let prefs_path = dir.path().join("prefs.json");
        let config_path = dir.path().join("config.json");
        std::fs::write(
            &config_path,
            serde_json::json!({
                "tool_prefs": {
                    "shell_ui": {
                        "favorites": ["json_formatter"],
                        "updatedAt": u64::MAX,
                        "source": "tauri"
                    }
                }
            })
            .to_string(),
        )
        .unwrap();

        let mut store = PrefsStore::load_with_config(&prefs_path, Some(config_path.clone()));
        store.data_mut().toggle_favorite("base64_codec");
        store.save();

        let config: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&config_path).unwrap()).unwrap();
        assert_eq!(
            config["tool_prefs"]["shell_ui"]["favorites"],
            serde_json::json!(["json_formatter"])
        );
        assert_eq!(config["tool_prefs"]["shell_ui"]["source"], "tauri");
    }

    #[test]
    fn imports_rune_backup_preserves_gpui_windows_and_published_keys() {
        let dir = tempfile::tempdir().unwrap();
        let rune_dir = dir.path().join("rune");
        std::fs::create_dir_all(&rune_dir).unwrap();
        let rune_text = serde_json::json!({
            "version": 1,
            "language": "en-US",
            "palette": "emerald-night",
            "customAccent": "#112233",
            "sidebarCollapsed": true,
            "favorites": ["base64_codec", "unknown_tool", "base64_codec"],
            "recents": ["json_formatter", "unknown_tool"],
            "expandedCategories": ["text"],
            "smartDetection": true,
            "fontScale": "large",
            "fontFamily": "Inter",
            "codeFontFamily": "JetBrains Mono",
            "fontWeight": "semibold",
            "editorMinimap": false,
            "editorWordWrap": false,
            "editorInsertSpaces": false,
            "editorTabSize": 4,
            "historyMax": 320,
            "confirmClearHistory": false,
            "shortcuts": {
                "open_command_palette": "mod+shift+k",
                "toggle_settings": "mod+comma",
                "navigate_edit_back": "alt+left",
                "diff_prev_change": "f7",
                "unknown_action": "mod+x"
            }
        })
        .to_string();
        std::fs::write(rune_dir.join("prefs.json"), &rune_text).unwrap();

        let backup = read_rune_backup_dir(&rune_dir).expect("parse Rune backup");
        assert_eq!(backup.prefs.language, "en-US");
        assert_eq!(backup.prefs.palette, "emerald-night");
        assert_eq!(backup.prefs.theme_mode, "dark");
        assert!(backup.prefs.sidebar_collapsed);
        assert_eq!(backup.prefs.favorites, vec!["base64_codec"]);
        assert_eq!(backup.prefs.recents, vec!["json_formatter"]);
        assert_eq!(backup.prefs.expanded_categories, vec!["text"]);
        assert!(backup.prefs.smart_detection);
        assert_eq!(backup.prefs.font_ui, "Inter");
        assert_eq!(backup.prefs.font_mono, "JetBrains Mono");
        assert_eq!(backup.prefs.font_scale, "large");
        assert_eq!(backup.prefs.font_weight, "semibold");
        assert_eq!(
            backup.editor,
            RuneEditorImport {
                minimap: false,
                word_wrap: false,
                insert_spaces: false,
                tab_size: 4,
            }
        );
        assert_eq!(backup.max_history, Some(320));
        assert_eq!(backup.confirm_on_clear, Some(false));
        assert!(backup.custom_accent.is_none());
        assert_eq!(
            backup.shortcuts,
            vec![
                ("diff_prev_change".to_string(), "F7".to_string()),
                ("navigate_edit_back".to_string(), "Alt+Left".to_string()),
                (
                    "open_command_palette".to_string(),
                    "Ctrl+Shift+K".to_string()
                ),
                ("toggle_settings".to_string(), "Ctrl+,".to_string()),
            ]
        );

        let mut store = PrefsStore::load(dir.path().join("prefs.json"));
        store
            .data_mut()
            .windows
            .insert("main".to_string(), serde_json::json!({"x": 10}));
        let summary = store.apply_rune_backup(&backup);
        assert_eq!(summary.favorites, 1);
        assert_eq!(summary.recents, 1);
        assert_eq!(summary.shortcuts, 4);
        assert_eq!(summary.language, "en-US");
        assert_eq!(summary.palette, "emerald-night");
        assert!(store.data().is_favorite("base64_codec"));
        assert!(!store.data().is_favorite("unknown_tool"));

        store.save();
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.path().join("prefs.json")).unwrap())
                .unwrap();
        assert_eq!(saved["windows"]["main"]["x"], 10);
        assert_eq!(saved["source"], "gpui");
        assert!(saved["updatedAt"].as_u64().unwrap() > 0);
        assert_eq!(saved["version"], PREFS_VERSION);
        assert_eq!(saved["fontUi"], "Inter");
        assert_eq!(saved["fontMono"], "JetBrains Mono");
    }

    #[test]
    fn rune_backup_rejects_missing_or_future_version_and_bad_json() {
        assert!(parse_rune_backup("{not json").is_err());
        assert!(parse_rune_backup("{\"palette\":\"daylight\"}").is_err());
        assert!(
            parse_rune_backup("{\"version\":999}").is_err(),
            "未来版本必须拒绝"
        );
        let custom = parse_rune_backup(
            "{\"version\":1,\"palette\":\"custom\",\"customAccent\":\"#0a0b0c\"}",
        )
        .expect("custom palette");
        assert_eq!(custom.prefs.theme_mode, "custom");
        assert_eq!(custom.custom_accent.as_deref(), Some("#0a0b0c"));
    }

    #[test]
    fn local_newer_than_shared_snapshot_keeps_local_values() {
        let dir = tempfile::tempdir().unwrap();
        let prefs_path = dir.path().join("prefs.json");
        let config_path = dir.path().join("config.json");
        std::fs::write(
            &prefs_path,
            serde_json::json!({
                "favorites": ["nanoid_generator"],
                "updatedAt": 300,
                "source": "gpui"
            })
            .to_string(),
        )
        .unwrap();
        std::fs::write(
            &config_path,
            serde_json::json!({
                "tool_prefs": {
                    "shell_ui": {
                        "favorites": ["uuid_generator"],
                        "updatedAt": 100,
                        "source": "tauri"
                    }
                }
            })
            .to_string(),
        )
        .unwrap();

        let store = PrefsStore::load_with_config(&prefs_path, Some(config_path));
        assert!(store.data().is_favorite("nanoid_generator"));
        assert!(!store.data().is_favorite("uuid_generator"));
    }
}
