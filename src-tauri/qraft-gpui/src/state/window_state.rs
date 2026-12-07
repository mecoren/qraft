//! `.window-state.json` 读写（Tauri `window-state` 插件同格式）。
//!
//! GPUI 壳与 Tauri 壳共用数据目录，窗口状态必须能互相读取：键是窗口 label
//! （`main` / `popout-<toolId>`），字段名与插件一致。与插件的行为差异：
//! - 写盘为临时文件 + rename（插件是直接 `fs::write`）；
//! - 关闭 popout 时删除自己的 entry，启动时再 prune 一次，避免文件无限膨胀；
//! - `maximized` / `fullscreen` 时保留 `prev_x/prev_y` 作为还原位置与尺寸。
//!
//! 读写失败一律不阻断 UI：解析失败回退空表，保存失败只记日志。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui::{Bounds, Pixels, Window, WindowBounds, point, px, size};
use serde::{Deserialize, Serialize};

/// 主窗口 label（与 Tauri `main` 一致）。
pub const MAIN_WINDOW_LABEL: &str = "main";
/// popout 窗口 label 前缀；`popout-<toolId>`。
pub const POPOUT_LABEL_PREFIX: &str = "popout-";
/// 状态文件名（Tauri 插件默认值）。
pub const WINDOW_STATE_FILE: &str = ".window-state.json";

const MIN_WIDTH: f32 = 800.;
const MIN_HEIGHT: f32 = 600.;
const SAVE_INTERVAL: Duration = Duration::from_millis(250);

/// 单个窗口的持久化状态。字段与 Tauri 插件一致，整数/浮点都能反序列化。
// 字段与 Tauri 插件 JSON 一一对应，bool 数量由外部契约决定，不合并成位标记。
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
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

impl WindowStateEntry {
    /// 还原位置：最大化/全屏时优先 `prev_x/prev_y`，否则 `x/y`。
    const fn restore_origin(&self) -> Option<(f32, f32)> {
        match (self.prev_x, self.prev_y, self.x, self.y) {
            (Some(x), Some(y), _, _) if self.maximized || self.fullscreen => Some((x, y)),
            (_, _, Some(x), Some(y)) => Some((x, y)),
            _ => None,
        }
    }

    /// 插件存物理像素，GPUI 布局用逻辑像素；按显示器缩放换算后还原。
    fn restore_size(&self, scale: f32) -> gpui::Size<Pixels> {
        let scale = scale.max(1.0);
        size(
            px((self.width / scale).max(MIN_WIDTH)),
            px((self.height / scale).max(MIN_HEIGHT)),
        )
    }

    /// 生成用于 `WindowOptions::window_bounds` 的值。
    pub fn window_bounds(&self, fallback: Bounds<Pixels>, scale: f32) -> WindowBounds {
        let scale = scale.max(1.0);
        let windowed = self.restore_origin().map_or(fallback, |(x, y)| Bounds {
            origin: point(px(x / scale), px(y / scale)),
            size: self.restore_size(scale),
        });
        if self.fullscreen {
            WindowBounds::Fullscreen(windowed)
        } else if self.maximized {
            WindowBounds::Maximized(windowed)
        } else {
            WindowBounds::Windowed(windowed)
        }
    }
}

/// 窗口状态文件；所有窗口共用一个实例（放在 `Rc<RefCell<_>>` 里）。
#[derive(Debug)]
pub struct WindowStateStore {
    path: PathBuf,
    entries: BTreeMap<String, WindowStateEntry>,
    last_save: Option<Instant>,
    dirty: bool,
}

impl WindowStateStore {
    /// 读取状态文件；不存在或损坏时返回空表，不改写磁盘。
    pub fn load(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let entries = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<BTreeMap<String, WindowStateEntry>>(&raw).ok())
            .unwrap_or_default();
        Self {
            path,
            entries,
            last_save: None,
            dirty: false,
        }
    }

    /// 数据目录下的默认路径（`%APPDATA%\cn.wait.qraft\.window-state.json`）。
    pub fn default_path() -> PathBuf {
        qraft_runtime::paths::config_dir().join(WINDOW_STATE_FILE)
    }

    pub fn get(&self, label: &str) -> Option<&WindowStateEntry> {
        self.entries.get(label)
    }

    /// 记录窗口当前几何。最大化/全屏时保留已有的还原位置与还原尺寸。
    pub fn record_window(&mut self, label: &str, window: &Window) {
        // 与 Tauri window-state 插件一致：文件里存物理像素。
        let scale = window.scale_factor().max(1.0);
        let bounds = window.bounds();
        let bounds = Bounds {
            origin: point(bounds.origin.x * scale, bounds.origin.y * scale),
            size: size(bounds.size.width * scale, bounds.size.height * scale),
        };
        let maximized = window.is_maximized();
        let fullscreen = window.is_fullscreen();
        let entry = self.entries.entry(label.to_string()).or_default();

        if !maximized && !fullscreen {
            entry.width = bounds.size.width.as_f32();
            entry.height = bounds.size.height.as_f32();
            entry.prev_x = Some(bounds.origin.x.as_f32());
            entry.prev_y = Some(bounds.origin.y.as_f32());
        }
        if !fullscreen {
            // 全屏时 `bounds()` 是整个屏幕，不能当作窗口位置写回。
            entry.x = Some(bounds.origin.x.as_f32());
            entry.y = Some(bounds.origin.y.as_f32());
        }
        entry.maximized = maximized;
        entry.fullscreen = fullscreen;
        entry.visible = true;
        entry.decorated = false;
        self.dirty = true;
    }

    /// 立即写盘；时间戳用于节流判断，写入失败不改变内存状态。
    pub fn save(&mut self) {
        let Ok(json) = serde_json::to_vec_pretty(&self.entries) else {
            return;
        };
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = self.path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() && std::fs::rename(&tmp, &self.path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        self.last_save = Some(Instant::now());
        self.dirty = false;
    }

    /// 拖动/缩放窗口会持续触发；250ms 内最多写一次，尾帧由关闭钩子兜底。
    pub fn save_throttled(&mut self) {
        if !self.dirty {
            return;
        }
        if self
            .last_save
            .is_some_and(|last| last.elapsed() < SAVE_INTERVAL)
        {
            return;
        }
        self.save();
    }

    /// 关闭 popout 时删除 entry。
    pub fn remove(&mut self, label: &str) {
        if self.entries.remove(label).is_some() {
            self.dirty = true;
        }
    }

    /// 启动时清理未打开的 popout；主窗口与 `keep` 中的 label 保留。
    ///
    /// 返回是否有条目被删除，调用方可决定是否立即写盘。
    pub fn prune_popouts(&mut self, keep: &[&str]) -> bool {
        let before = self.entries.len();
        self.entries.retain(|label, _| {
            !label.starts_with(POPOUT_LABEL_PREFIX) || keep.contains(&label.as_str())
        });
        let changed = self.entries.len() != before;
        self.dirty |= changed;
        changed
    }

    #[allow(dead_code)] // 诊断/测试读取
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// 系统当前 DPI 缩放（窗口创建前用于把插件存的物理像素换算成逻辑像素）。
#[must_use]
pub fn system_scale() -> f32 {
    #[cfg(windows)]
    {
        // SAFETY: GetDpiForSystem 无参数、无副作用。
        let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() };
        f32::from(u16::try_from(dpi).unwrap_or(96)) / 96.
    }
    #[cfg(not(windows))]
    {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r#"{
      "main": {
        "width": 1200,
        "height": 800,
        "x": -8,
        "y": -8,
        "prev_x": 97,
        "prev_y": 143,
        "maximized": true,
        "visible": true,
        "decorated": false,
        "fullscreen": false
      },
      "popout-base64_codec": {
        "width": 900,
        "height": 640,
        "x": 40,
        "y": 60,
        "maximized": false
      }
    }"#;

    #[test]
    fn parses_tauri_plugin_format() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(WINDOW_STATE_FILE);
        std::fs::write(&path, FIXTURE).unwrap();

        let store = WindowStateStore::load(&path);
        let main = store.get(MAIN_WINDOW_LABEL).expect("main entry");
        assert!(main.maximized);
        assert_eq!(main.prev_x, Some(97.));
        assert_eq!(main.restore_origin(), Some((97., 143.)));
        assert_eq!(main.width, 1200.);

        let popout = store.get("popout-base64_codec").expect("popout entry");
        assert!(!popout.maximized);
        assert_eq!(popout.restore_origin(), Some((40., 60.)));
    }

    #[test]
    fn maximized_restores_previous_bounds() {
        let entry = WindowStateEntry {
            maximized: true,
            x: Some(-8.),
            y: Some(-8.),
            prev_x: Some(97.),
            prev_y: Some(143.),
            width: 1200.,
            height: 800.,
            ..Default::default()
        };
        let fallback = Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(1200.), px(800.)),
        };
        match entry.window_bounds(fallback, 1.0) {
            WindowBounds::Maximized(bounds) => {
                assert_eq!(bounds.origin.x.as_f32(), 97.);
                assert_eq!(bounds.origin.y.as_f32(), 143.);
                assert_eq!(bounds.size.width.as_f32(), 1200.);
            }
            other => panic!("expected maximized, got {other:?}"),
        }
    }

    #[test]
    fn missing_entry_uses_fallback() {
        let entry = WindowStateEntry {
            x: None,
            y: None,
            ..Default::default()
        };
        let fallback = Bounds {
            origin: point(px(11.), px(22.)),
            size: size(px(1200.), px(800.)),
        };
        match entry.window_bounds(fallback, 1.0) {
            WindowBounds::Windowed(bounds) => {
                assert_eq!(bounds.origin.x.as_f32(), 11.);
                assert_eq!(bounds.origin.y.as_f32(), 22.);
            }
            other => panic!("expected windowed, got {other:?}"),
        }
    }

    #[test]
    fn prune_removes_stale_popouts_and_keeps_main() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(WINDOW_STATE_FILE);
        std::fs::write(&path, FIXTURE).unwrap();

        let mut store = WindowStateStore::load(&path);
        assert!(store.prune_popouts(&[]));
        assert!(store.get(MAIN_WINDOW_LABEL).is_some());
        assert!(store.get("popout-base64_codec").is_none());

        store.save();
        let reloaded = WindowStateStore::load(&path);
        assert!(reloaded.get(MAIN_WINDOW_LABEL).is_some());
        assert!(reloaded.get("popout-base64_codec").is_none());
    }

    #[test]
    fn prune_keeps_open_popouts() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(WINDOW_STATE_FILE);
        std::fs::write(&path, FIXTURE).unwrap();

        let mut store = WindowStateStore::load(&path);
        assert!(!store.prune_popouts(&["popout-base64_codec"]));
        assert!(store.get("popout-base64_codec").is_some());
    }

    #[test]
    fn remove_marks_dirty_and_deletes_entry() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(WINDOW_STATE_FILE);
        std::fs::write(&path, FIXTURE).unwrap();

        let mut store = WindowStateStore::load(&path);
        store.remove("popout-base64_codec");
        assert!(store.get("popout-base64_codec").is_none());
        store.save();

        let reloaded = WindowStateStore::load(&path);
        assert!(reloaded.get("popout-base64_codec").is_none());
    }

    #[test]
    fn corrupted_file_falls_back_to_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(WINDOW_STATE_FILE);
        std::fs::write(&path, "not json").unwrap();

        let store = WindowStateStore::load(&path);
        assert!(store.get(MAIN_WINDOW_LABEL).is_none());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "not json");
    }
}
