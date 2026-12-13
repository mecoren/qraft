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
