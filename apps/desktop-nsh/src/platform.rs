//! 平台持久化：`.window-state.json`（与 Tauri window-state 插件 / GPUI 同格式）。
//!
//! 主窗口 entry 使用 label `main`；保存 width/height/x/y 等物理像素字段，
//! 还原时按当前像素比换算为逻辑点，避免跨壳切换时窗口跑出屏幕。

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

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

pub fn window_state_path() -> PathBuf {
    qraft_runtime::paths::data_dir().join(".window-state.json")
}

fn read_entries(path: &std::path::Path) -> BTreeMap<String, WindowStateEntry> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

/// 创建主窗口前读取上次是否最大化。
pub fn saved_window_maximized() -> bool {
    read_entries(&window_state_path())
        .get(MAIN_WINDOW_LABEL)
        .is_some_and(|entry| entry.maximized)
}

/// 创建主窗口前读取共享 `.window-state.json` 的逻辑尺寸（无则 None）。
pub fn saved_window_size_physical() -> Option<(f32, f32)> {
    let entries = read_entries(&window_state_path());
    let entry = entries.get(MAIN_WINDOW_LABEL)?;
    Some((entry.width, entry.height))
}

/// 启动时还原主窗口位置 / 尺寸 / 最大化（保留供后续窗口引用恢复）。
pub fn restore_window_state() {
    let entries = read_entries(&window_state_path());
    let Some(entry) = entries.get(MAIN_WINDOW_LABEL) else {
        return;
    };
    let scale = nsh_core::element::pixel_ratio().max(0.5);
    let width = (entry.width / scale).clamp(720., 2400.);
    let height = (entry.height / scale).clamp(480., 1600.);
    let x = entry
        .prev_x
        .or(entry.x)
        .map(|value| (value / scale).max(0.0));
    let y = entry
        .prev_y
        .or(entry.y)
        .map(|value| (value / scale).max(0.0));
    let frame = nsh_core::desktop::WindowFrame {
        x: x.map(nsh_core::geometry::px),
        y: y.map(nsh_core::geometry::px),
        width: Some(nsh_core::geometry::px(width)),
        height: Some(nsh_core::geometry::px(height)),
        animated: Some(false),
    };
    let window = nsh_core::element::desktop::current_window();
    window.set_bounds(frame);
    if entry.maximized {
        window.set_mode(nsh_core::desktop::WindowMode::Maximized);
    }
}

/// 把当前主窗口状态写回共享 `.window-state.json`（保留其它 label 的 entry）。
pub fn save_window_state() {
    let window = nsh_core::element::desktop::current_window();
    let Some(state) = window.state() else {
        return;
    };
    let scale = state.scale_factor.max(0.5);
    let bounds = state.bounds;
    let content = state.content_bounds;
    let mut entries = read_entries(&window_state_path());
    let previous = entries.get(MAIN_WINDOW_LABEL).cloned().unwrap_or_default();
    let entry = WindowStateEntry {
        width: (content.size.width.0 * scale).max(1.0),
        height: (content.size.height.0 * scale).max(1.0),
        x: Some(bounds.origin.x.0 * scale),
        y: Some(bounds.origin.y.0 * scale),
        prev_x: Some(bounds.origin.x.0 * scale),
        prev_y: Some(bounds.origin.y.0 * scale),
        maximized: matches!(state.mode, nsh_core::desktop::WindowMode::Maximized),
        fullscreen: matches!(state.mode, nsh_core::desktop::WindowMode::FullScreen),
        visible: true,
        decorated: previous.decorated,
    };
    entries.insert(MAIN_WINDOW_LABEL.to_owned(), entry);
    let Ok(json) = serde_json::to_vec_pretty(&entries) else {
        return;
    };
    let path = window_state_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, json).is_ok() && std::fs::rename(&tmp, &path).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

/// 注册窗口移动/缩放节流保存（250 ms）；关闭时由主窗口关闭回调兜底。
pub fn watch_window_state() {
    use std::sync::Mutex;
    static LAST: std::sync::OnceLock<Mutex<Option<Instant>>> = std::sync::OnceLock::new();
    let last = LAST.get_or_init(|| Mutex::new(None));
    let window = nsh_core::element::desktop::current_window();
    // 监听窗口移动/缩放并节流落盘；尺寸还原在 main 创建窗口前从同一文件读取。
    nsh_core::prelude::spawn(async move {
        nsh_core::prelude::next_frame().await;
        let save_window = nsh_core::element::desktop::current_window();
        save_window.on_bounds_change(|_| {
            crate::state::refresh_window_size();
            let Ok(mut guard) = last.lock() else {
                return;
            };
            if guard.is_some_and(|at| at.elapsed() < Duration::from_millis(250)) {
                return;
            }
            *guard = Some(Instant::now());
            save_window_state();
        });
    });
    let _ = window;
}
