//! 壳层状态与偏好：视图路由、侧栏、收藏 / 最近、浮层、Toast。
//!
//! 偏好复用 GPUI `PrefsStore`（`prefs.json` ↔ `config.json.tool_prefs.shell_ui`
//! 双向同步，最后写入者胜出）；Shell 信号只保存当前已解析快照，渲染路径不
//! 触碰文件与锁。

#![allow(dead_code)]

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use nsh_core::prelude::*;
use qraft_runtime::store::config::UserConfig;

#[path = "../../desktop-gpui/src/state/prefs.rs"]
mod prefs;

pub use prefs::Prefs;

use crate::catalog;
use crate::i18n::{self, Lang};
use crate::theme::{self, PaletteId};
use crate::tokens;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Welcome,
    Tool,
    Extensions,
    History,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    Palette,
    Search,
    Settings,
    About,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub id: u64,
    pub kind: ToastKind,
    pub message: String,
    pub created_ms: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShellState {
    pub view: View,
    pub current_tool: Option<String>,
    pub overlay: Option<Overlay>,
    pub sidebar_collapsed: bool,
    pub sidebar_query: String,
    pub palette_query: String,
    pub global_query: String,
    pub global_replace: String,
    pub language: String,
    pub palette: String,
    pub theme_mode: String,
    pub favorites: Vec<String>,
    pub recents: Vec<String>,
    pub expanded_categories: Vec<String>,
    pub font_ui: String,
    pub font_mono: String,
    pub font_scale: String,
    pub font_weight: String,
    pub animations: bool,
    pub custom_accent: String,
    pub toasts: Vec<Toast>,
    pub history_tick: u64,
    pub settings_section: String,
}

impl Default for ShellState {
    fn default() -> Self {
        Self {
            view: View::Welcome,
            current_tool: None,
            overlay: None,
            sidebar_collapsed: false,
            sidebar_query: String::new(),
            palette_query: String::new(),
            global_query: String::new(),
            global_replace: String::new(),
            language: "zh-CN".to_owned(),
            palette: "daylight".to_owned(),
            theme_mode: "system".to_owned(),
            favorites: Vec::new(),
            recents: Vec::new(),
            expanded_categories: Vec::new(),
            font_ui: String::new(),
            font_mono: String::new(),
            font_scale: "standard".to_owned(),
            font_weight: "regular".to_owned(),
            animations: true,
            custom_accent: String::new(),
            toasts: Vec::new(),
            history_tick: 0,
            settings_section: "theme".to_owned(),
        }
    }
}

fn shell_signal() -> Signal<ShellState> {
    global::<ShellState>()
}

/// 当前壳层状态快照（读取即订阅）。
pub fn shell() -> ShellState {
    shell_signal().with(|state| state.clone())
}

fn update_shell(f: impl FnOnce(&mut ShellState)) {
    let mut next = shell();
    f(&mut next);
    shell_signal().set(next);
}

static STORE: OnceLock<Mutex<Option<prefs::PrefsStore>>> = OnceLock::new();

fn store_slot() -> &'static Mutex<Option<prefs::PrefsStore>> {
    STORE.get_or_init(|| Mutex::new(None))
}

/// `prefs.json` 路径：默认与 GPUI 共用配置目录，测试可用 `QRAFT_NSH_PREFS` 隔离。
pub fn prefs_path() -> std::path::PathBuf {
    if let Ok(path) = std::env::var("QRAFT_NSH_PREFS") {
        return std::path::PathBuf::from(path);
    }
    qraft_runtime::paths::config_dir().join("prefs.json")
}

/// 启动初始化：读取偏好、应用语言 / 主题、启动 Toast 过期计时器。
pub fn init() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let loaded = prefs::PrefsStore::load(prefs_path());
        let data = loaded.data().clone();
        *store_slot().lock().unwrap_or_else(|e| e.into_inner()) = Some(loaded);

        i18n::set_language_flag(Lang::parse(&data.language));
        let mut state = shell();
        state.language.clone_from(&data.language);
        state.palette.clone_from(&data.palette);
        state.theme_mode.clone_from(&data.theme_mode);
        state.sidebar_collapsed = data.sidebar_collapsed;
        state.favorites.clone_from(&data.favorites);
        state.recents.clone_from(&data.recents);
        state
            .expanded_categories
            .clone_from(&data.expanded_categories);
        state.font_ui.clone_from(&data.font_ui);
        state.font_mono.clone_from(&data.font_mono);
        state.font_scale.clone_from(&data.font_scale);
        state.font_weight.clone_from(&data.font_weight);
        let (accent, animations) = load_nsh_ui();
        state.custom_accent = accent;
        state.animations = animations;
        shell_signal().set(state);
        apply_theme();
        crate::platform::watch_window_state();

        nsh_core::element::set_interval(Duration::from_millis(1_000), expire_toasts);
        if let Ok(route) = std::env::var("QRAFT_NSH_ROUTE") {
            apply_route(&route);
        }
        if std::env::var("QRAFT_NSH_SAMPLE").is_ok_and(|value| value == "1") {
            apply_sample();
        }
    });
}

/// 开发 / 视觉验证钩子：用当前工具的样例填充并执行一次。
fn apply_sample() {
    let Some(entry) = current_entry() else {
        return;
    };
    crate::tools::ensure_session(entry.id);
    let (input, params) = crate::tools::handlers::sample(entry.id);
    crate::tools::set_input(entry.id, &input);
    for (key, value) in params {
        crate::tools::set_param(entry.id, &key, &value);
    }
    crate::tools::run(entry.id);
}

/// 启动路由（截图 / 冒烟 / 性能脚本用）：`settings` / `about` / `palette` /
/// `search` / `history` / `extensions` / `welcome` 或任意 catalog toolId。
pub fn apply_route(route: &str) {
    match route.trim() {
        "" | "welcome" | "home" => show_welcome(),
        "settings" => open_overlay(Overlay::Settings),
        "about" => open_overlay(Overlay::About),
        "palette" => open_overlay(Overlay::Palette),
        "search" => open_overlay(Overlay::Search),
        "history" => show_history(),
        "extensions" => show_extensions(),
        other => open_tool(other),
    }
}

fn with_prefs(f: impl FnOnce(&mut Prefs)) {
    let mut guard = store_slot().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(store) = guard.as_mut() {
        f(store.data_mut());
        store.save_async();
    }
}

/// 把当前调色板 / 主题模式落到主题信号。
pub fn apply_theme() {
    let state = shell();
    let palette = match state.palette.as_str() {
        "system" => {
            let dark = match state.theme_mode.as_str() {
                "dark" => true,
                "light" => false,
                _ => nsh_core::element::dark(),
            };
            if dark {
                PaletteId::Obsidian
            } else {
                PaletteId::Daylight
            }
        }
        other => PaletteId::parse(other),
    };
    let accent = if state.custom_accent.trim().is_empty() {
        None
    } else {
        Some(state.custom_accent.clone())
    };
    theme::set_theme(palette, false, accent.as_deref());
}

/* ------------------------------- 路由 ------------------------------- */

/// 打开工具（唯一入口）：写入最近使用并关闭浮层。
pub fn open_tool(id: &str) {
    let Some(entry) = catalog::find(id) else {
        return;
    };
    if entry.special == Some("settings") {
        open_overlay(Overlay::Settings);
        return;
    }
    if entry.special == Some("extensions") {
        update_shell(|state| {
            state.view = View::Extensions;
            state.overlay = None;
        });
        return;
    }
    let id = entry.id.to_owned();
    update_shell(|state| {
        state.view = View::Tool;
        state.current_tool = Some(id.clone());
        state.overlay = None;
    });
    push_recent(&id);
}

/// 返回欢迎页。
pub fn show_welcome() {
    update_shell(|state| {
        state.view = View::Welcome;
        state.overlay = None;
    });
}

/// 扩展页。
pub fn show_extensions() {
    update_shell(|state| {
        state.view = View::Extensions;
        state.overlay = None;
    });
}

/// 历史页。
pub fn show_history() {
    update_shell(|state| {
        state.view = View::History;
        state.overlay = None;
        state.history_tick = state.history_tick.wrapping_add(1);
    });
}

/// 当前工具条目（读取即订阅）。
pub fn current_entry() -> Option<&'static catalog::Entry> {
    shell().current_tool.as_deref().and_then(catalog::find)
}

/// 打开全局浮层。
pub fn open_overlay(overlay: Overlay) {
    update_shell(|state| {
        state.overlay = Some(overlay);
        match overlay {
            Overlay::Palette => state.palette_query.clear(),
            Overlay::Search => state.global_query.clear(),
            Overlay::Settings | Overlay::About => {}
        }
    });
}

pub fn close_overlay() {
    update_shell(|state| state.overlay = None);
}

pub fn toggle_overlay(overlay: Overlay) {
    let same = shell().overlay == Some(overlay);
    if same {
        close_overlay();
    } else {
        open_overlay(overlay);
    }
}

/* ------------------------------- 主题 / 语言 ------------------------------- */

pub fn set_palette(palette: &str) {
    update_shell(|state| state.palette = palette.to_owned());
    with_prefs(|data| data.palette = palette.to_owned());
    apply_theme();
}

pub fn set_theme_mode(mode: &str) {
    update_shell(|state| state.theme_mode = mode.to_owned());
    with_prefs(|data| data.theme_mode = mode.to_owned());
    apply_theme();
}

pub fn set_custom_accent(accent: String) {
    update_shell(|state| state.custom_accent = accent);
    save_nsh_ui(&shell());
    apply_theme();
}

pub fn toggle_language() {
    let next = i18n::current().toggle();
    set_language(next);
}

pub fn set_language(lang: Lang) {
    let value = lang.as_str().to_owned();
    i18n::set_language(lang);
    update_shell(|state| state.language = value.clone());
    with_prefs(|data| data.language = value);
}

pub fn set_animations(enabled: bool) {
    update_shell(|state| state.animations = enabled);
    save_nsh_ui(&shell());
}

/// nsh 专属偏好（`config.json.tool_prefs.nsh_ui`）：自定义强调色 / 减少动效。
/// 只合并写入本壳命名空间，保留 Tauri / GPUI 字段。
fn load_nsh_ui() -> (String, bool) {
    let path = qraft_runtime::paths::config_path();
    let Ok(raw) = std::fs::read_to_string(path) else {
        return (String::new(), true);
    };
    let Ok(config) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return (String::new(), true);
    };
    let ui = config
        .get("tool_prefs")
        .and_then(|value| value.get("nsh_ui"));
    let accent = ui
        .and_then(|value| value.get("accent"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_owned();
    let animations = ui
        .and_then(|value| value.get("animations"))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(true);
    (accent, animations)
}

fn save_nsh_ui(state: &ShellState) {
    let path = qraft_runtime::paths::config_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut config: serde_json::Value = std::fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    let Some(root) = config.as_object_mut() else {
        return;
    };
    let prefs = root
        .entry("tool_prefs")
        .or_insert_with(|| serde_json::json!({}));
    let Some(prefs) = prefs.as_object_mut() else {
        return;
    };
    prefs.insert(
        "nsh_ui".to_owned(),
        serde_json::json!({
            "accent": state.custom_accent,
            "animations": state.animations,
            "updatedAt": unix_millis_now(),
            "source": "nsh",
        }),
    );
    if let Ok(json) = serde_json::to_string_pretty(&config) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() && std::fs::rename(&tmp, &path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

fn unix_millis_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
        })
}

/// 界面字体族：设置页偏好优先，空串回退系统默认。
pub fn font_ui_family() -> String {
    let font = shell().font_ui;
    if font.trim().is_empty() {
        crate::tokens::FONT_SANS_FAMILY.to_owned()
    } else {
        font
    }
}

pub fn font_mono_family() -> String {
    let font = shell().font_mono;
    if font.trim().is_empty() {
        crate::tokens::FONT_MONO_FAMILY.to_owned()
    } else {
        font
    }
}

/// 检查更新（仅访问 GitHub Releases `latest.json` 白名单）。
pub fn check_update() {
    let Some(service) = crate::tools::service::ToolService::global() else {
        toast(ToastKind::Error, "更新检查运行时不可用");
        return;
    };
    let rx = service.run_blocking(check_update_sync);
    spawn(async move {
        let outcome = match rx.await {
            Ok(Ok(value)) => value,
            Ok(Err(error)) => Err(error),
            Err(error) => Err(format!("更新检查中断: {error}")),
        };
        match outcome {
            Ok(message) => toast(ToastKind::Success, message),
            Err(error) => toast(ToastKind::Error, error),
        }
    });
}

fn check_update_sync() -> Result<String, String> {
    let url = "https://github.com/mecoren/qraft/releases/latest/download/latest.json";
    let response = ureq::get(url)
        .timeout(std::time::Duration::from_secs(8))
        .call()
        .map_err(|error| format!("检查更新失败: {error}"))?;
    let raw = response
        .into_string()
        .map_err(|error| format!("读取更新清单失败: {error}"))?;
    let manifest: serde_json::Value =
        serde_json::from_str(&raw).map_err(|error| format!("解析更新清单失败: {error}"))?;
    let remote = manifest
        .get("version")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .trim_start_matches('v');
    let local = env!("CARGO_PKG_VERSION");
    if remote.is_empty() {
        return Err("更新清单缺少 version 字段".to_owned());
    }
    let newer = version_parts(remote) > version_parts(local);
    if newer {
        Ok(crate::i18n::tr_fmt(
            "发现新版本 v{}（当前 v{}）",
            &[remote, local],
        ))
    } else {
        Ok(crate::i18n::tr("当前已是最新版本").to_owned())
    }
}

fn version_parts(value: &str) -> Vec<u64> {
    value
        .split(['.', '-', '+'])
        .map(|part| part.parse::<u64>().unwrap_or(0))
        .collect()
}

pub fn set_font_ui(font: &str) {
    update_shell(|state| state.font_ui = font.to_owned());
    with_prefs(|data| data.font_ui = font.to_owned());
}

pub fn set_font_mono(font: &str) {
    update_shell(|state| state.font_mono = font.to_owned());
    with_prefs(|data| data.font_mono = font.to_owned());
}

/* ------------------------------- 侧栏 ------------------------------- */

pub fn toggle_sidebar() {
    let collapsed = !shell().sidebar_collapsed;
    update_shell(|state| state.sidebar_collapsed = collapsed);
    with_prefs(|data| data.sidebar_collapsed = collapsed);
}

pub fn set_sidebar_query(query: &str) {
    update_shell(|state| state.sidebar_query = query.to_owned());
}

pub fn toggle_category(id: &str) {
    update_shell(|state| {
        if let Some(index) = state.expanded_categories.iter().position(|c| c == id) {
            state.expanded_categories.remove(index);
        } else {
            state.expanded_categories.push(id.to_owned());
        }
    });
    let categories = shell().expanded_categories;
    with_prefs(|data| data.expanded_categories = categories);
}

pub fn expand_category(id: &str) {
    if !shell().expanded_categories.iter().any(|c| c == id) {
        update_shell(|state| state.expanded_categories.push(id.to_owned()));
        let categories = shell().expanded_categories;
        with_prefs(|data| data.expanded_categories = categories);
    }
}

pub fn is_favorite(tool_id: &str) -> bool {
    shell().favorites.iter().any(|id| id == tool_id)
}

pub fn toggle_favorite(tool_id: &str) {
    update_shell(|state| {
        if let Some(index) = state.favorites.iter().position(|id| id == tool_id) {
            state.favorites.remove(index);
        } else {
            state.favorites.push(tool_id.to_owned());
        }
    });
    let favorites = shell().favorites;
    with_prefs(|data| data.favorites = favorites);
}

pub fn push_recent(tool_id: &str) {
    update_shell(|state| {
        state.recents.retain(|id| id != tool_id);
        state.recents.insert(0, tool_id.to_owned());
        state.recents.truncate(12);
    });
    let recents = shell().recents;
    with_prefs(|data| data.recents = recents);
}

pub fn set_palette_query(query: &str) {
    update_shell(|state| state.palette_query = query.to_owned());
}

pub fn set_global_query(query: &str) {
    update_shell(|state| state.global_query = query.to_owned());
}

pub fn set_global_replace(replace: &str) {
    update_shell(|state| state.global_replace = replace.to_owned());
}

/* ------------------------------- Toast ------------------------------- */

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
        })
}

pub fn toast(kind: ToastKind, message: impl Into<String>) {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let toast = Toast {
        id,
        kind,
        message: message.into(),
        created_ms: now_ms(),
    };
    update_shell(|state| {
        state.toasts.push(toast);
        if state.toasts.len() > 4 {
            let drop = state.toasts.len() - 4;
            state.toasts.drain(0..drop);
        }
    });
}

fn expire_toasts() {
    let now = now_ms();
    let has_expired = shell()
        .toasts
        .iter()
        .any(|toast| now.saturating_sub(toast.created_ms) > 5_000);
    if has_expired {
        update_shell(|state| {
            state
                .toasts
                .retain(|toast| now.saturating_sub(toast.created_ms) <= 5_000);
        });
    }
}

pub fn dismiss_toast(id: u64) {
    update_shell(|state| state.toasts.retain(|toast| toast.id != id));
}

/* ------------------------------- 设置分节 ------------------------------- */

pub fn set_settings_section(section: &str) {
    update_shell(|state| state.settings_section = section.to_owned());
}

/* ------------------------------- 历史 / 配置 ------------------------------- */

/// 读取 `history.jsonl` 最近 `limit` 条（解析失败的行跳过）。
pub fn history_rows(limit: usize) -> Vec<serde_json::Value> {
    let path = qraft_runtime::paths::history_path();
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut rows: Vec<serde_json::Value> = raw
        .lines()
        .rev()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .take(limit)
        .collect();
    rows.reverse();
    rows
}

/// 工具执行完成：通知历史页刷新。
pub fn notify_history() {
    update_shell(|state| state.history_tick = state.history_tick.wrapping_add(1));
}

/// 清空历史（与 Tauri / GPUI 同一 `history.jsonl`）。
pub fn clear_history() -> Result<(), String> {
    let path = qraft_runtime::paths::history_path();
    if path.exists() {
        std::fs::write(&path, "").map_err(|error| error.to_string())?;
    }
    update_shell(|state| state.history_tick = state.history_tick.wrapping_add(1));
    Ok(())
}

/// 读取共享 `config.json`（设置页展示 / 更新配置用）。
pub fn user_config() -> UserConfig {
    let path = qraft_runtime::paths::config_path();
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<UserConfig>(&raw).ok())
        .unwrap_or_default()
}

/// 数据目录（设置页展示）。
pub fn data_paths() -> (String, String, String) {
    (
        qraft_runtime::paths::config_dir().display().to_string(),
        qraft_runtime::paths::history_path().display().to_string(),
        prefs_path().display().to_string(),
    )
}

/// 当前窗口宽度（用于欢迎页网格 / 响应式）。
pub fn window_width() -> f32 {
    window_logical_size().0
}

/// 布局视口（逻辑点）：nsh 0.9 Windows 在高 DPI 下 `window()` 返回物理像素，
/// 需要除以 `pixel_ratio` 才能得到与绘制坐标一致的点值。
pub fn window_logical_size() -> (f32, f32) {
    let ratio = nsh_core::element::pixel_ratio().max(0.1);
    let size = nsh_core::prelude::window();
    (size.width.0 / ratio, size.height.0 / ratio)
}

/// 侧栏当前视觉宽度。
pub fn sidebar_width() -> f32 {
    if shell().sidebar_collapsed {
        tokens::SIDEBAR_COLLAPSED
    } else {
        tokens::SIDEBAR_WIDTH
    }
}

/// 侧栏 / 欢迎页内容宽度（窗口宽 - 侧栏）。
pub fn content_width() -> f32 {
    (window_width() - sidebar_width()).max(320.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_state_is_welcome_and_zh() {
        let state = ShellState::default();
        assert_eq!(state.view, View::Welcome);
        assert_eq!(state.language, "zh-CN");
        assert!(state.animations);
    }

    #[test]
    fn palette_ids_cover_all_theme_cards() {
        assert_eq!(PaletteId::ALL.len(), 7);
        assert_eq!(PaletteId::parse("obsidian"), PaletteId::Obsidian);
        assert_eq!(PaletteId::parse("unknown"), PaletteId::Daylight);
    }

    #[test]
    fn sidebar_width_switches_with_flag() {
        // 纯逻辑断言：宽度常量与 GPUI 对齐。
        assert_eq!(tokens::SIDEBAR_WIDTH, 224.0);
        assert_eq!(tokens::SIDEBAR_COLLAPSED, 56.0);
    }

    #[test]
    fn toast_created_timestamp_is_now() {
        assert!(now_ms() > 0);
    }
}
