//! GPUI 壳的偏好存储（`prefs.json`）。
//!
//! Tauri 的收藏 / 最近使用 / 主题 / 侧栏状态存在 `WebView2` `localStorage`；
//! GPUI 不能读 localStorage 作为主存储，因此用同目录 `prefs.json`。
//! 首次导入（LevelDB 只读）在 M1 后续批次接入；解析失败一律回退默认值，
//! 不阻塞启动，也不改写 Tauri 已发布的数据文件。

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

/// 带路径的偏好存储；写盘为同目录临时文件 + rename。
pub struct PrefsStore {
    path: PathBuf,
    data: Prefs,
}

impl PrefsStore {
    /// 读取 `prefs.json`；不存在或解析失败时回退默认值。
    ///
    /// 解析失败的文件不会被覆盖，除非调用方显式 `save()`；启动路径应保持
    /// 只读，避免把用户的半截文件当成默认值写回。
    pub fn load(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let data = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Prefs>(&raw).ok())
            .unwrap_or_default();
        Self { path, data }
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
        let Ok(json) = serde_json::to_vec_pretty(&self.data) else {
            return;
        };
        write_atomic(&self.path, &json, None);
    }

    /// 后台写盘：调用方在 UI 事件里使用，避免每次点击偏好都同步落盘。
    ///
    /// 每次调用递增全局代次，只有最新代次允许 rename；旧线程若已被超越
    /// 直接丢弃临时文件，因此并发写不会把较旧快照覆盖到新快照上。
    pub fn save_async(&self) {
        use std::sync::atomic::{AtomicU64, Ordering};

        static SAVE_SEQ: AtomicU64 = AtomicU64::new(0);

        let Ok(json) = serde_json::to_vec_pretty(&self.data) else {
            return;
        };
        let path = self.path.clone();
        let seq = SAVE_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
        std::thread::spawn(move || {
            write_atomic(&path, &json, Some((&SAVE_SEQ, seq)));
        });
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
}
