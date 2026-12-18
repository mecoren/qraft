//! 窗口状态持久化：`.window-state.json`（与 Tauri window-state 插件 / GPUI 同格式）。
//!
//! 主窗口 entry 使用 label `main`；保存 width/height/x/y 等物理像素字段，
//! 还原时按当前像素比换算为逻辑点，避免跨壳切换时窗口跑出屏幕。窗口几何
//! 由 TSX 侧 `currentWindow().state()` 读取后传入，这里只负责合并写盘。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const MAIN_WINDOW_LABEL: &str = "main";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WindowStateEntry {
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub x: Option<f32>,
    #[serde(default)]
    pub y: Option<f32>,
    #[serde(default)]
    pub prev_x: Option<f32>,
    #[serde(default)]
    pub prev_y: Option<f32>,
    #[serde(default)]
    pub maximized: bool,
    #[serde(default = "default_visible")]
    pub visible: bool,
    #[serde(default)]
    pub decorated: bool,
    #[serde(default)]
    pub fullscreen: bool,
}

const fn default_visible() -> bool {
    true
}

impl Default for WindowStateEntry {
    fn default() -> Self {
        Self {
            width: 1200.,
            height: 800.,
            x: None,
            y: None,
            prev_x: None,
            prev_y: None,
            maximized: false,
            visible: true,
            decorated: false,
            fullscreen: false,
        }
    }
}

/// 来自 TSX 的窗口几何快照（物理像素，与共享文件格式一致）。
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WindowSnapshot {
    pub width: f32,
    pub height: f32,
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub maximized: bool,
    pub fullscreen: bool,
}

/// 共享窗口状态文件路径。
pub fn window_state_path() -> PathBuf {
    qraft_runtime::paths::data_dir().join(".window-state.json")
}

fn read_entries(path: &Path) -> BTreeMap<String, WindowStateEntry> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

/// 读取上次保存的主窗口状态（无则 None）。
pub fn saved_entry() -> Option<WindowStateEntry> {
    read_entries(&window_state_path())
        .get(MAIN_WINDOW_LABEL)
        .cloned()
}

/// 把主窗口快照合并写回共享 `.window-state.json`（保留其它 label 的 entry）。
///
/// # Errors
///
/// 创建目录或写入失败时返回可读错误。
pub fn save_snapshot(snapshot: WindowSnapshot) -> Result<(), String> {
    let path = window_state_path();
    let mut entries = read_entries(&path);
    let previous = entries.get(MAIN_WINDOW_LABEL).cloned().unwrap_or_default();
    let entry = WindowStateEntry {
        width: snapshot.width.max(1.0),
        height: snapshot.height.max(1.0),
        x: snapshot.x,
        y: snapshot.y,
        prev_x: snapshot.x,
        prev_y: snapshot.y,
        maximized: snapshot.maximized,
        fullscreen: snapshot.fullscreen,
        visible: true,
        decorated: previous.decorated,
    };
    entries.insert(MAIN_WINDOW_LABEL.to_owned(), entry);
    let json = serde_json::to_vec_pretty(&entries).map_err(|error| error.to_string())?;
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, &json).is_err() {
        return Err("写入窗口状态失败".to_owned());
    }
    if std::fs::rename(&tmp, &path).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return Err("写入窗口状态失败".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_window_entry_matches_design_size() {
        let entry = WindowStateEntry::default();
        assert_eq!((entry.width, entry.height), (1200., 800.));
        assert!(entry.visible);
        assert!(!entry.maximized);
    }
}
