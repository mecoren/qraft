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

/// 系统高对比配色（Windows Contrast Themes / forced-colors）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemContrast {
    pub active: bool,
    pub window: String,
    pub text: String,
    pub highlight: String,
    pub highlight_text: String,
    pub disabled: String,
    pub button: String,
    pub button_text: String,
    pub link: String,
}

impl SystemContrast {
    fn inactive() -> Self {
        Self {
            active: false,
            window: String::new(),
            text: String::new(),
            highlight: String::new(),
            highlight_text: String::new(),
            disabled: String::new(),
            button: String::new(),
            button_text: String::new(),
            link: String::new(),
        }
    }
}

/// 高对比预设：便于截图 / 自动化走查，不修改整机主题。
pub fn contrast_preset(name: &str) -> Option<SystemContrast> {
    let (window, text, highlight, highlight_text, disabled, button, button_text, link) = match name
        .to_ascii_lowercase()
        .as_str()
    {
        "black" | "night-sky" | "nightsky" => (
            "#000000", "#ffffff", "#d6b4fd", "#2b2b2b", "#a6a6a6", "#000000", "#ffffff", "#8080ff",
        ),
        "aquatic" => (
            "#202020", "#ffffff", "#8ee3f0", "#263b50", "#a6a6a6", "#202020", "#ffffff", "#75e9fc",
        ),
        "desert" => (
            "#fffaef", "#3d3d3d", "#903909", "#fff5e3", "#6d6d6d", "#fffaef", "#3d3d3d", "#1c5e75",
        ),
        "dusk" => (
            "#2d3236", "#ffffff", "#a1bfde", "#212d3b", "#a6a6a6", "#2d3236", "#ffffff", "#70ebde",
        ),
        _ => return None,
    };
    Some(SystemContrast {
        active: true,
        window: window.to_owned(),
        text: text.to_owned(),
        highlight: highlight.to_owned(),
        highlight_text: highlight_text.to_owned(),
        disabled: disabled.to_owned(),
        button: button.to_owned(),
        button_text: button_text.to_owned(),
        link: link.to_owned(),
    })
}

/// 读取当前系统高对比配色；未开启高对比时返回 `active=false`。
pub fn system_contrast() -> SystemContrast {
    if let Ok(name) = std::env::var("QRAFT_NSH_HIGH_CONTRAST")
        && let Some(preset) = contrast_preset(&name)
    {
        return preset;
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Graphics::Gdi::GetSysColor;
        use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SPI_GETHIGHCONTRAST, SystemParametersInfoW,
        };

        let mut contrast = HIGHCONTRASTW {
            cbSize: u32::try_from(std::mem::size_of::<HIGHCONTRASTW>()).unwrap_or(0),
            dwFlags: 0,
            lpszDefaultScheme: std::ptr::null_mut(),
        };
        // SAFETY: the API fills the HIGHCONTRASTW whose size `cbSize` reports.
        let read = unsafe {
            SystemParametersInfoW(
                SPI_GETHIGHCONTRAST,
                contrast.cbSize,
                (&raw mut contrast).cast(),
                0,
            )
        } != 0;
        if read && contrast.dwFlags & HCF_HIGHCONTRASTON != 0 {
            let color = |index: i32| {
                // SAFETY: GetSysColor is a read-only query for a standard COLOR_* index.
                let packed = unsafe { GetSysColor(index) };
                format!(
                    "#{:02x}{:02x}{:02x}",
                    packed & 0xff,
                    (packed >> 8) & 0xff,
                    (packed >> 16) & 0xff
                )
            };
            return SystemContrast {
                active: true,
                window: color(5),
                text: color(8),
                highlight: color(13),
                highlight_text: color(14),
                disabled: color(17),
                button: color(15),
                button_text: color(18),
                link: color(26),
            };
        }
    }
    SystemContrast::inactive()
}

/// JSON 形式供 TSX 主题构建使用。
pub fn system_contrast_json() -> String {
    serde_json::to_string(&system_contrast()).unwrap_or_else(|_| r#"{"active":false}"#.to_owned())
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

    #[test]
    fn contrast_presets_expose_all_system_colors() {
        let night = contrast_preset("night-sky").expect("night sky preset");
        assert!(night.active);
        assert_eq!(night.window, "#000000");
        assert_eq!(night.text, "#ffffff");
        assert_eq!(night.highlight, "#d6b4fd");
        assert_eq!(night.highlight_text, "#2b2b2b");
        assert!(contrast_preset("unknown").is_none());
        let json = serde_json::to_string(&night).expect("json");
        assert!(json.contains("\"highlightText\":\"#2b2b2b\""));
    }
}
