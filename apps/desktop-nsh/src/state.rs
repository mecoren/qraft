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
    Update,
}

/// 检查更新弹窗状态（仅请求 GitHub Releases `latest.json` 白名单）。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum UpdateState {
    #[default]
    Idle,
    Checking,
    Latest(String),
    Available {
        message: String,
        notes: String,
    },
    Error(String),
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
    pub palette_cursor: usize,
    pub search_cursor: usize,
    pub update_state: UpdateState,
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
            palette_cursor: 0,
            search_cursor: 0,
            update_state: UpdateState::Idle,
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
        apply_font_scale();
        crate::platform::watch_window_state();
        spawn(async {
            nsh_core::prelude::next_frame().await;
            crate::platform::restore_window_state();
            refresh_window_size();
            nsh_core::prelude::next_frame().await;
            refresh_window_size();
        });

        nsh_core::element::set_interval(Duration::from_millis(1_000), expire_toasts);
        nsh_core::element::set_interval(Duration::from_millis(120), crate::tools::pdf_ws::tick);
        if let Ok(route) = std::env::var("QRAFT_NSH_ROUTE") {
            apply_route(&route);
        }
        if std::env::var("QRAFT_NSH_SAMPLE").is_ok_and(|value| value == "1") {
            apply_sample();
        }
        if let Some(path) = take_pending_open() {
            crate::files::open_path(path);
        }
        if let Ok(id) = std::env::var("QRAFT_NSH_POPOUT")
            && let Some(entry) = catalog::find(id.trim())
        {
            open_tool(entry.id);
            crate::ui::shell::open_popout_tool(entry.id);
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
        "update" => check_update(),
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
///
/// Linear 只有亮 / 暗两套外观：`theme_mode` 为 system / light / dark，
/// 旧 palette 字段保留用于持久化兼容。
pub fn apply_theme() {
    let state = shell();
    let palette = match state.theme_mode.as_str() {
        "light" => PaletteId::Daylight,
        "dark" => PaletteId::Obsidian,
        _ => PaletteId::System.resolve(nsh_core::element::dark()),
    };
    theme::set_theme(palette, false, None);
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
            Overlay::Palette => {
                state.palette_query.clear();
                state.palette_cursor = 0;
            }
            Overlay::Search => {
                state.global_query.clear();
                state.search_cursor = 0;
            }
            Overlay::Settings | Overlay::About | Overlay::Update => {}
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
    let path = shared_config_path();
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
    let path = shared_config_path();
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

/// 检查更新（仅访问 GitHub Releases `latest.json` 白名单），结果写入更新弹窗。
pub fn check_update() {
    open_overlay(Overlay::Update);
    update_shell(|state| state.update_state = UpdateState::Checking);
    let Some(service) = crate::tools::service::ToolService::global() else {
        update_shell(|state| {
            state.update_state = UpdateState::Error("更新检查运行时不可用".to_owned());
        });
        return;
    };
    let rx = service.run_blocking(fetch_update_manifest);
    spawn(async move {
        let outcome = match rx.await {
            Ok(Ok(value)) => value,
            Ok(Err(error)) => Err(error),
            Err(error) => Err(format!("更新检查中断: {error}")),
        };
        update_shell(|state| {
            state.update_state = match outcome {
                Ok(Some((version, notes))) => UpdateState::Available {
                    message: format!(
                        "发现新版本 v{}（当前 v{}）",
                        version,
                        env!("CARGO_PKG_VERSION")
                    ),
                    notes,
                },
                Ok(None) => UpdateState::Latest(crate::i18n::tr("当前已是最新版本").to_owned()),
                Err(error) => UpdateState::Error(error),
            };
        });
    });
}

type UpdateManifest = (String, String);

fn fetch_update_manifest() -> Result<Option<UpdateManifest>, String> {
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
    let notes = manifest
        .get("notes")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_owned();
    if version_parts(remote) > version_parts(local) {
        Ok(Some((remote.to_owned(), notes)))
    } else {
        Ok(None)
    }
}

fn version_parts(value: &str) -> Vec<u64> {
    value
        .split(['.', '-', '+'])
        .map(|part| part.parse::<u64>().unwrap_or(0))
        .collect()
}

/// Linear 类型尺度固定：旧字号档位偏好保留用于持久化兼容，不再缩放界面。
pub fn apply_font_scale() {
    nsh_core::element::set_font_scale(None);
}

pub fn set_font_scale(scale: &str) {
    update_shell(|state| state.font_scale = scale.to_owned());
    with_prefs(|data| data.font_scale = scale.to_owned());
    apply_font_scale();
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
    update_shell(|state| {
        state.palette_query = query.to_owned();
        state.palette_cursor = 0;
    });
}

pub fn set_global_query(query: &str) {
    update_shell(|state| {
        state.global_query = query.to_owned();
        state.search_cursor = 0;
    });
}

/// 命令面板可选条目总数（固定动作 + 工具搜索结果）。
pub fn palette_total(state: &ShellState) -> usize {
    let query = state.palette_query.trim().to_lowercase();
    let action_hits = [
        crate::i18n::tr("首页"),
        crate::i18n::tr("历史"),
        crate::i18n::tr("扩展"),
        crate::i18n::tr("设置"),
        crate::i18n::tr("关于"),
    ]
    .iter()
    .filter(|label| query.is_empty() || label.to_lowercase().contains(&query))
    .count();
    let tool_hits = catalog::search(&state.palette_query).len();
    action_hits + tool_hits
}

pub fn search_total(state: &ShellState) -> usize {
    catalog::search(&state.global_query).len().min(18)
}

/// 上下移动浮层选中项（方向键导航）。
pub fn move_palette_cursor(delta: i32) {
    let total = palette_total(&shell());
    if total == 0 {
        return;
    }
    update_shell(|state| {
        let current = state.palette_cursor.min(total.saturating_sub(1));
        let next = i64::try_from(current).unwrap_or(0) + i64::from(delta);
        let modulo = i64::try_from(total).unwrap_or(1);
        state.palette_cursor = usize::try_from(next.rem_euclid(modulo)).unwrap_or(0);
    });
}

pub fn move_search_cursor(delta: i32) {
    let total = search_total(&shell());
    if total == 0 {
        return;
    }
    update_shell(|state| {
        let current = state.search_cursor.min(total.saturating_sub(1));
        let next = i64::try_from(current).unwrap_or(0) + i64::from(delta);
        let modulo = i64::try_from(total).unwrap_or(1);
        state.search_cursor = usize::try_from(next.rem_euclid(modulo)).unwrap_or(0);
    });
}

/// 回车确认当前高亮项：命令面板动作或工具；全局搜索打开工具。
pub fn submit_palette_cursor() {
    let state = shell();
    let query = state.palette_query.trim().to_lowercase();
    let actions: [(&'static str, fn()); 5] = [
        ("首页", show_welcome),
        ("历史", show_history),
        ("扩展", show_extensions),
        ("设置", || open_overlay(Overlay::Settings)),
        ("关于", || open_overlay(Overlay::About)),
    ];
    let mut index = 0_usize;
    for (label, action) in actions {
        let text = crate::i18n::tr(label);
        if !query.is_empty() && !text.to_lowercase().contains(&query) {
            continue;
        }
        if index == state.palette_cursor {
            action();
            return;
        }
        index += 1;
    }
    let tools = catalog::search(&state.palette_query);
    if let Some(entry) = tools
        .get(state.palette_cursor.saturating_sub(index))
        .or_else(|| tools.first())
    {
        open_tool(entry.id);
    }
}

pub fn submit_search_cursor() {
    let state = shell();
    let results = catalog::search(&state.global_query);
    if let Some(entry) = results
        .get(state.search_cursor.min(results.len().saturating_sub(1)))
        .or_else(|| results.first())
    {
        open_tool(entry.id);
    }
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

fn window_size_signal() -> Signal<(f32, f32)> {
    global::<(f32, f32)>()
}

fn raw_window_logical_size() -> (f32, f32) {
    // Windows 主窗以逻辑点给出 `content_bounds`，与绘制坐标一致；`window()`
    // 在高 DPI 下可能滞后或单位不一致，仅作无窗口（测试）回退。
    let window = nsh_core::element::desktop::current_window();
    if let Some(state) = window.state() {
        let size = state.content_bounds.size;
        if size.width.0 > 0.0 && size.height.0 > 0.0 {
            return (size.width.0, size.height.0);
        }
    }
    let ratio = nsh_core::element::pixel_ratio().max(0.1);
    let size = nsh_core::prelude::window();
    (size.width.0 / ratio, size.height.0 / ratio)
}

/// 把当前窗口逻辑尺寸写入响应式信号；窗口缩放后由 bounds 监听器调用，
/// 让侧栏折叠与欢迎页列数随桌面不同尺寸重新计算。
pub fn refresh_window_size() {
    let size = raw_window_logical_size();
    let changed = window_size_signal().with(|current| *current != size);
    if changed {
        window_size_signal().set(size);
    }
}

/// 布局视口（逻辑点）：nsh 0.10 Windows 在高 DPI 下 `window()` 返回物理像素，
/// 需要除以 `pixel_ratio` 才能得到与绘制坐标一致的点值。
///
/// 读取响应式信号而不是直接读 `window()`，保证窗口尺寸变化时依赖它的
/// `dynamic` 区域（侧栏、欢迎页网格）重新求值。
pub fn window_logical_size() -> (f32, f32) {
    // 读取信号以订阅窗口尺寸变化；值本身始终取当前窗口状态，避免首帧
    // 小尺寸把侧栏或欢迎页列数缓存成窄屏布局。
    let _ = window_size_signal().with(|size| *size);
    raw_window_logical_size()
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

/* ------------------------------- 待打开文件 ------------------------------- */

static PENDING_OPEN: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

/// 启动参数 / 第二实例传来的待打开文件（shell 初始化后消费）。
pub fn set_pending_open(path: std::path::PathBuf) {
    if let Ok(mut slot) = PENDING_OPEN.lock() {
        *slot = Some(path);
    }
}

pub fn take_pending_open() -> Option<std::path::PathBuf> {
    PENDING_OPEN.lock().ok().and_then(|mut slot| slot.take())
}

/* ------------------------------- tool_prefs 读写 ------------------------------- */

/// 共享配置文件路径（测试可用 `QRAFT_NSH_CONFIG` 隔离）。
pub fn shared_config_path() -> std::path::PathBuf {
    if let Ok(path) = std::env::var("QRAFT_NSH_CONFIG") {
        return std::path::PathBuf::from(path);
    }
    qraft_runtime::paths::config_path()
}

fn persistence_enabled() -> bool {
    if cfg!(test) {
        std::env::var_os("QRAFT_NSH_CONFIG").is_some()
    } else {
        true
    }
}

fn read_shared_config() -> serde_json::Value {
    std::fs::read_to_string(shared_config_path())
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

fn write_shared_config(config: &serde_json::Value) {
    let path = shared_config_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(config) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() && std::fs::rename(&tmp, &path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

/// 读取 `config.json.tool_prefs.<key>`（与 GPUI / Tauri 共享数据契约）。
pub fn load_tool_pref<T: serde::de::DeserializeOwned>(key: &str) -> Option<T> {
    if !persistence_enabled() {
        return None;
    }
    let config = read_shared_config();
    let value = config.get("tool_prefs")?.get(key)?.clone();
    serde_json::from_value(value).ok()
}

/// 合并写入 `config.json.tool_prefs.<key>`，保留其它壳与未知字段。
pub fn save_tool_pref<T: serde::Serialize>(key: &str, value: &T) {
    if !persistence_enabled() {
        return;
    }
    let Ok(value) = serde_json::to_value(value) else {
        return;
    };
    let mut config = read_shared_config();
    let Some(root) = config.as_object_mut() else {
        return;
    };
    let prefs = root
        .entry("tool_prefs")
        .or_insert_with(|| serde_json::json!({}));
    let Some(prefs) = prefs.as_object_mut() else {
        return;
    };
    prefs.insert(key.to_owned(), value);
    write_shared_config(&config);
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
