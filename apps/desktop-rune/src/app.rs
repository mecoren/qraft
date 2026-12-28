//! 应用状态与根视图：页面路由、全局浮层、Toast、快捷键与持久化。
//!
//! 视图是纯函数 `fn(&QraftApp, &mut Cx<QraftApp>) -> El`；所有交互通过
//! `on_press*` 处理器改状态，下一帧重建。主题按当前系统亮暗 + 调色板每帧派生，
//! 不做缓存失效管理，避免托盘/系统主题切换时的陈旧状态。

use std::time::Duration;

use rune::{
    AppHandle, ColorScheme, Curve, Cx, Easing, El, ImageCache, Key, KeyEvent, TextEdit, Titlebar,
    Tx, Waker, col, row,
};

use crate::catalog;
use crate::i18n::{Lang, bi};
use crate::prefs::{Prefs, WindowState};
use crate::theme::{PaletteId, Theme, parse_accent};
use crate::tools::editor::EditorWorkspace;
use crate::tools::{ToolState, ToolStore};
use crate::ui::{self, glyph};

/// 进程启动时刻；`QRAFT_RUNE_TIMING=1` 时打印各阶段耗时。
pub static PROCESS_START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

fn timing() -> bool {
    static TIMING: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *TIMING.get_or_init(|| std::env::var_os("QRAFT_RUNE_TIMING").is_some())
}

/// 启动耗时输出：debug 走 stderr，release（GUI 子系统无控制台）写入文件。
/// 路径可用 `QRAFT_RUNE_TIMING_FILE` 覆盖，默认 `%TEMP%\qraft-rune-start.log`。
pub fn timing_trace(message: &str) {
    if !timing() {
        return;
    }
    #[cfg(debug_assertions)]
    eprintln!("{message}");
    let path = std::env::var_os("QRAFT_RUNE_TIMING_FILE").map_or_else(
        || std::env::temp_dir().join("qraft-rune-start.log"),
        std::path::PathBuf::from,
    );
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        use std::io::Write as _;
        let _ = writeln!(file, "{message}");
    }
}

fn elapsed_ms() -> f64 {
    PROCESS_START
        .get()
        .map_or(0.0, |start| start.elapsed().as_secs_f64() * 1000.0)
}

/// 页面路由（设置/关于是浮层，不占页面）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Welcome,
    Tool,
    History,
    Extensions,
}

/// 全局浮层，同一时刻最多一个。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    Settings,
    About,
    Palette,
    Search,
}

/// 标题栏工具菜单（文本编辑器 / Markdown 编辑器）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitlebarMenu {
    File,
    View,
}

/// popout 与主窗口之间交换的工具快照（同进程静态槽）。
#[derive(Clone)]
pub struct ToolHandoff {
    pub tool_id: &'static str,
    pub input: String,
    pub second: String,
    pub output: String,
    pub status: Option<String>,
    pub values: std::collections::BTreeMap<String, serde_json::Value>,
    pub texts: std::collections::BTreeMap<String, String>,
    pub numbers: std::collections::BTreeMap<String, f64>,
}

static OPEN_HANDOFF: std::sync::Mutex<Option<ToolHandoff>> = std::sync::Mutex::new(None);
static CLOSE_HANDOFF: std::sync::Mutex<Option<ToolHandoff>> = std::sync::Mutex::new(None);

/// popout 实时同步槽：`epoch` 单调递增，`origin` 是发布窗口 id（防回环）。
struct SyncSlot {
    tool_id: &'static str,
    epoch: u64,
    origin: u64,
    handoff: ToolHandoff,
}

static SYNC_SLOT: std::sync::Mutex<Option<SyncSlot>> = std::sync::Mutex::new(None);
static SYNC_EPOCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static POPOUT_ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static NEXT_WINDOW_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// 实时同步的文本上限（超出走关闭时快照回写，避免高频哈希大文件）。
const SYNC_TEXT_LIMIT: usize = 1_000_000;
/// 指纹检查间隔：双窗同步验收 ≤100ms，留一帧余量取 80ms。
const SYNC_INTERVAL: std::time::Duration = std::time::Duration::from_millis(80);

/// 设置分区。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsSection {
    #[default]
    Theme,
    Font,
    General,
    Tools,
    Shortcuts,
}

/// 关于页页签。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AboutTab {
    #[default]
    Info,
    Changelog,
    Licenses,
    Components,
}

/// 主题/Kit 缓存：调色板、系统亮暗、强调色与材质任一变化才重建。
pub struct ThemeCache {
    pub palette: PaletteId,
    pub dark: bool,
    pub accent: Option<rune::Color>,
    pub translucent: bool,
    pub increased_contrast: bool,
    pub contrast: Option<rune::SystemContrast>,
    pub theme: Theme,
    pub kit: rune_kit::Kit,
}

/// Toast 类型：决定左侧色条与图标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Info,
    Error,
    Warning,
}

/// Markdown 预览图片灯箱：点击预览中的本地图片打开。
#[derive(Clone)]
pub struct MarkdownImagePreview {
    pub title: String,
    pub image: rune::Image,
}

/// 一条 Toast。停留计时可被悬停暂停，暂停时长记在 `remaining`。
pub struct Toast {
    pub id: u64,
    pub title: String,
    pub body: String,
    pub kind: ToastKind,
    pub hovered: bool,
    /// 悬停期间到期：不立即移除，等鼠标离开再退场。
    pub expired: bool,
    /// 悬停暂停时剩余的停留时长。
    pub remaining: Duration,
    /// 计时器代次：重排计时后旧线程自动作废。
    pub timer: u64,
    pub expire_at: Option<std::time::Instant>,
}

impl Toast {
    /// 自动消失前的停留时间（与 GPUI `TOAST_DWELL` 一致）。
    pub const DWELL: Duration = Duration::from_secs(4);
}

/// 编辑器状态栏当前展开的菜单（同一时间只开一个）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorMenu {
    Encoding,
    Eol,
    Indent,
    Language,
}

/// 根状态。
#[allow(clippy::use_self, clippy::struct_excessive_bools)]
pub struct QraftApp {
    pub prefs: Prefs,
    pub lang: Lang,
    pub palette: PaletteId,
    pub custom_accent: Option<rune::Color>,
    pub page: Page,
    pub current_tool: Option<&'static str>,
    pub overlay: Option<Overlay>,
    /// 标题栏工具菜单展开状态（File / View）。
    pub titlebar_menu: Option<TitlebarMenu>,
    pub settings_section: SettingsSection,
    pub about_tab: AboutTab,
    /// 关于 → 更新日志展开的版本（默认第一项）。
    pub about_version_open: Option<usize>,
    /// 关于 → 开源组件来源页签：0 前端 / 1 Rust。
    pub about_component_tab: usize,
    pub tools: ToolStore,
    pub search_query: TextEdit,
    pub palette_query: TextEdit,
    /// 侧栏实时过滤输入。
    pub sidebar_query: TextEdit,
    /// 设置页自定义强调色输入（`#RRGGBB`）。
    pub accent_input: TextEdit,
    pub accent_invalid: bool,
    /// 设置页历史条数上限输入（0–10000）与非法态。
    pub history_max_input: TextEdit,
    pub history_max_invalid: bool,
    pub toasts: Vec<Toast>,
    pub next_toast: u64,
    pub next_toast_timer: u64,
    pub handle: Option<AppHandle<QraftApp>>,
    /// 剪贴板建议（最多 3 条：工具 id + 原因），由窗口激活时刷新。
    pub clipboard_detections: Vec<crate::logic::clipboard_detect::Detection>,
    /// 触发建议的剪贴板原文，打开建议工具时填入输入框。
    pub clipboard_text: String,
    /// 外部文件拖入窗口悬停中（整窗拖放反馈）。
    pub drag_files_over: bool,
    /// 拖入文件将落入的目标工具（由当前工具或扩展名推导）。
    pub drag_drop_target: Option<&'static str>,
    /// 命令面板当前选中项。
    pub palette_selected: Option<usize>,
    /// 搜索模式：false = 工具，true = 功能（工具 + 设置 + 页面）。
    pub search_feature_mode: bool,
    /// 文本搜索当前页（每页 50 条命中）。
    pub search_page: usize,
    /// 历史页清空确认。
    pub history_confirm: bool,
    /// 设置页「从 Tauri/GPUI 导入」二次确认。
    pub import_confirm: bool,
    /// 历史页缓存（进入页面时读取一次，渲染不再读盘）。
    pub history_rows: Vec<crate::prefs::HistoryRow>,
    /// 历史页右键菜单（记录时间戳 + 指针位置）。
    pub history_menu: Option<(u64, rune::PointerPress)>,
    pub history_loaded: bool,
    pub history_selected: usize,
    /// 上次应用的 UI 缩放（字体档位），避免每帧重复调用 `cx.zoom`。
    pub applied_scale: std::cell::Cell<f32>,
    /// 系统「减少动效」：为 true 时侧栏折叠直接落到终态（GPUI 同口径）。
    pub reduced_motion: std::cell::Cell<bool>,
    /// 主题与 rune-kit 的派生缓存（避免每帧 30+ 次 token 查找与 Kit 分配）。
    pub theme_cache: std::cell::RefCell<Option<ThemeCache>>,
    /// 图片解码缓存（二维码/图片/PDF/预览），由 setup 注入 waker。
    pub image_cache: Option<std::rc::Rc<ImageCache>>,
    /// Markdown 预览本地图片的 Image 句柄缓存（保持解码中的句柄存活，避免每帧重复请求）。
    pub markdown_images:
        std::rc::Rc<std::cell::RefCell<std::collections::BTreeMap<String, rune::Image>>>,
    /// Markdown 预览图片灯箱（点击本地图片打开；Esc/遮罩/关闭按钮退出）。
    pub markdown_image: Option<MarkdownImagePreview>,
    /// 图片灯箱的缩放/平移状态（rune-kit `ImageZoom`）。
    pub image_zoom: rune_kit::ImageZoom,
    /// `KaTeX` 后台渲染完成通知（`rune-kit` math）。
    pub math_client: rune_kit::math::Client,
    /// 最近一次窗口位置/尺寸事件，关闭时写入 prefs。
    pub window_state: Option<WindowState>,
    /// 文本搜索选项（大小写 / 整词 / 正则 / 替换）。
    pub search_options: SearchOptions,
    /// 文本编辑器多标签工作区。
    pub editor: EditorWorkspace,
    /// 手动更新检查状态。
    pub update: crate::update::UpdateStatus,
    /// 更新模态与下载状态。
    pub update_modal: bool,
    pub update_download: crate::update::UpdateDownload,
    /// 侧栏当前宽度（折叠动画在 224↔56 之间插值）。
    pub sidebar_width: f32,
    /// 侧栏动画代次，连续切换时旧线程自动作废。
    pub sidebar_generation: u64,
    /// 侧栏工具行右键菜单：工具 id + 打开位置。
    pub sidebar_menu: Option<(&'static str, rune::PointerPress)>,
    /// 编辑器标签右键菜单（标签 id + 指针位置）。
    pub tab_menu: Option<(u64, rune::PointerPress)>,
    /// Markdown 标签右键菜单（标签下标 + 指针位置）。
    pub markdown_tab_menu: Option<(usize, rune::PointerPress)>,
    /// JSON 文档标签右键菜单（标签下标 + 指针位置）。
    pub json_tab_menu: Option<(usize, rune::PointerPress)>,
    /// 编辑器文件夹树右键菜单：路径 + 是否目录 + 打开位置。
    pub editor_tree_menu: Option<(std::path::PathBuf, bool, rune::PointerPress)>,
    /// 树内新建 / 重命名的输入模态。
    pub tree_prompt: crate::tools::editor::TreePrompt,
    /// 树内删除确认：路径 + 是否目录。
    pub tree_delete: Option<(std::path::PathBuf, bool)>,
    /// 设置页当前展开的下拉（字族选择）。
    pub settings_select: Option<&'static str>,
    /// 编辑器状态栏菜单与子菜单展开状态。
    pub editor_menu: Option<EditorMenu>,
    pub editor_encoding_reopen_open: bool,
    pub editor_encoding_save_open: bool,
    pub editor_indent_width_open: bool,
    pub editor_language_group: Option<usize>,
    /// 快捷键录制器状态（每个动作一个）。
    pub shortcut_recorders:
        std::collections::BTreeMap<&'static str, rune_kit::ShortcutRecorderState>,
    /// 独立工具窗口（popout）；主窗口为 false。
    pub popout: bool,
    /// 进程内窗口 id（实时同步 origin）。
    pub window_id: u64,
    /// 已应用/已发布的同步 epoch。
    pub sync_seen: u64,
    /// 上次发布时的工具状态指纹。
    pub sync_fingerprint: u64,
    /// 上次指纹检查时间（400ms 节流）。
    pub sync_checked_at: Option<std::time::Instant>,
    /// 用户已请求关闭窗口，正在逐个确认脏标签。
    pub close_requested: bool,
    /// Markdown 有未保存更改，关闭前等待确认。
    pub markdown_close_pending: bool,
    /// 工具配置栏折叠（窄高窗口下给主区让出高度；会话内保持）。
    pub config_collapsed: bool,
}

/// 全局搜索文本模式的选项与替换输入。
// bool 选项各自独立，组合使用；拆成枚举只会让调用点更啰嗦。
#[allow(clippy::struct_excessive_bools)]
pub struct SearchOptions {
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub regex: bool,
    pub show_replace: bool,
    pub replace: TextEdit,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            case_sensitive: false,
            whole_word: false,
            regex: false,
            show_replace: false,
            replace: TextEdit::new(""),
        }
    }
}

impl Default for QraftApp {
    fn default() -> Self {
        let prefs = Prefs::load();
        let sidebar_width = if prefs.sidebar_collapsed {
            ui::SIDEBAR_COLLAPSED
        } else {
            ui::SIDEBAR_WIDTH
        };
        let lang = Lang::from_code(&prefs.language);
        let palette = PaletteId::from_str(&prefs.palette);
        let custom_accent = parse_accent(&prefs.custom_accent);
        let accent_input = TextEdit::new(
            crate::theme::normalize_accent(&prefs.custom_accent)
                .unwrap_or_else(|| prefs.custom_accent.clone()),
        );
        let history_max_input = TextEdit::new(prefs.history_max.to_string());
        let shortcut_recorders = Prefs::SHORTCUT_ACTIONS
            .iter()
            .map(|(action, _, _)| {
                let chord = prefs.shortcut(action);
                (
                    *action,
                    rune_kit::ShortcutRecorderState::new(chord.parse::<rune::Shortcut>().ok()),
                )
            })
            .collect();
        Self {
            prefs,
            lang,
            palette,
            custom_accent,
            page: Page::Welcome,
            current_tool: None,
            overlay: None,
            titlebar_menu: None,
            settings_section: SettingsSection::default(),
            about_tab: AboutTab::default(),
            about_version_open: Some(0),
            about_component_tab: 0,
            tools: ToolStore::default(),
            search_query: TextEdit::new(""),
            palette_query: TextEdit::new(""),
            sidebar_query: TextEdit::new(""),
            accent_input,
            accent_invalid: false,
            history_max_input,
            history_max_invalid: false,
            toasts: Vec::new(),
            next_toast: 1,
            next_toast_timer: 1,
            handle: None,
            clipboard_detections: Vec::new(),
            clipboard_text: String::new(),
            drag_files_over: false,
            drag_drop_target: None,
            palette_selected: None,
            search_feature_mode: false,
            search_page: 0,
            history_confirm: false,
            import_confirm: false,
            history_rows: Vec::new(),
            history_menu: None,
            history_loaded: false,
            history_selected: 0,
            applied_scale: std::cell::Cell::new(1.0),
            reduced_motion: std::cell::Cell::new(false),
            theme_cache: std::cell::RefCell::new(None),
            image_cache: None,
            markdown_images: std::rc::Rc::new(std::cell::RefCell::new(
                std::collections::BTreeMap::new(),
            )),
            markdown_image: None,
            image_zoom: rune_kit::ImageZoom::new(),
            math_client: rune_kit::math::Client::default(),
            window_state: None,
            search_options: SearchOptions::default(),
            editor: EditorWorkspace::default(),
            update: crate::update::UpdateStatus::default(),
            update_modal: false,
            update_download: crate::update::UpdateDownload::Idle,
            sidebar_width,
            sidebar_generation: 0,
            sidebar_menu: None,
            tab_menu: None,
            markdown_tab_menu: None,
            json_tab_menu: None,
            editor_tree_menu: None,
            tree_prompt: crate::tools::editor::TreePrompt::default(),
            tree_delete: None,
            settings_select: None,
            editor_menu: None,
            editor_encoding_reopen_open: false,
            editor_encoding_save_open: false,
            editor_indent_width_open: false,
            editor_language_group: None,
            shortcut_recorders,
            popout: false,
            window_id: NEXT_WINDOW_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            sync_seen: 0,
            sync_fingerprint: 0,
            sync_checked_at: None,
            close_requested: false,
            markdown_close_pending: false,
            config_collapsed: false,
        }
    }
}

impl QraftApp {
    /// 当前主题（system 按系统亮暗解析）。
    pub fn theme(&self, system_dark: bool) -> Theme {
        Theme::build(self.palette, system_dark, self.custom_accent)
    }

    /// 当前字号档位对应的整体缩放系数（与 Tauri `FONT_SIZE_LEVELS` 一致）。
    pub fn font_scale(&self) -> f32 {
        match self.prefs.font_scale.as_str() {
            "small" => 0.875,
            "large" => 1.125,
            "xlarge" => 1.25,
            "xxlarge" => 1.375,
            _ => 1.0,
        }
    }

    /// 切换字号档位并持久化；下一帧由 `view` 调用 `cx.zoom` 应用。
    pub fn set_font_scale(&mut self, scale: &str) {
        if matches!(scale, "small" | "standard" | "large" | "xlarge" | "xxlarge") {
            self.prefs.font_scale = scale.to_string();
            self.prefs.save();
        }
    }

    /// 切换字重档位并持久化；`ui::set_font_weight` 在下一帧重建文本样式时生效。
    pub fn set_font_weight(&mut self, weight: &str) {
        if matches!(weight, "light" | "regular" | "medium" | "semibold" | "bold") {
            self.prefs.font_weight = weight.to_string();
            self.prefs.save();
        }
    }

    /// 设置自定义强调色；非法 hex 不落库，保持上一次有效值。
    pub fn set_custom_accent(&mut self, value: &str) -> bool {
        let Some(normalized) = crate::theme::normalize_accent(value) else {
            return false;
        };
        self.custom_accent = parse_accent(&normalized);
        self.prefs.custom_accent = normalized;
        self.prefs.save();
        true
    }

    /// 从本壳导出的 `prefs.json` 恢复偏好；保留当前窗口几何，避免窗口跳动。
    ///
    /// # Errors
    /// JSON 非法、缺少 `version` 或版本高于当前支持版本时返回可读错误。
    pub fn import_prefs_json(&mut self, text: &str) -> Result<(), String> {
        let mut imported = Prefs::from_export_json(text)?;
        imported.window = self.prefs.window;
        imported.popout_window = self.prefs.popout_window;
        let lang = Lang::from_code(&imported.language);
        let palette = PaletteId::from_str(&imported.palette);
        let accent = parse_accent(&imported.custom_accent);
        self.lang = lang;
        crate::i18n::install_rune_labels(lang);
        self.palette = palette;
        self.custom_accent = accent;
        ui::set_font_weight(&imported.font_weight);
        if let Some(handle) = &self.handle {
            handle.set_color_scheme(color_scheme(palette));
        }
        self.prefs = imported;
        self.prefs.save();
        Ok(())
    }

    /// 从 Tauri/GPUI 只读导入收藏、最近使用与主题；二次确认由设置页按钮控制。
    pub fn import_shell_prefs(&mut self) {
        let lang = self.lang;
        match crate::prefs::import_from_shells() {
            Ok(summary) => {
                let mut added_favorites = 0;
                for tool_id in summary.favorites {
                    if !self.prefs.favorites.contains(&tool_id) {
                        self.prefs.favorites.push(tool_id);
                        added_favorites += 1;
                    }
                }
                let mut added_recents = 0;
                for tool_id in summary.recents {
                    if !self.prefs.recents.contains(&tool_id) {
                        self.prefs.recents.push(tool_id);
                        added_recents += 1;
                    }
                }
                self.prefs.recents.truncate(crate::prefs::MAX_RECENTS);
                if let Some(palette) = summary.palette {
                    self.set_palette(PaletteId::from_str(&palette));
                }
                self.prefs.save();
                self.notify(
                    bi(lang, "已导入", "Imported").to_string(),
                    format!(
                        "{added_favorites} {} / {added_recents} {}",
                        bi(lang, "收藏", "favorites"),
                        bi(lang, "最近使用", "recents")
                    ),
                );
            }
            Err(error) => {
                self.notify_error(bi(lang, "导入失败", "Import failed").to_string(), error);
            }
        }
        self.import_confirm = false;
    }

    /// 切主题并持久化。
    pub fn set_palette(&mut self, palette: PaletteId) {
        if let Some(handle) = &self.handle {
            handle.set_color_scheme(color_scheme(palette));
        }
        self.palette = palette;
        self.prefs.palette = palette.as_str().to_string();
        self.prefs.save();
    }

    /// 解析后的界面/代码字族栈（CSS 家族列表）。
    pub fn font_families(&self) -> (String, String) {
        let sans = if self.prefs.font_family.trim().is_empty() {
            "Segoe UI Variable Text, Segoe UI, Microsoft YaHei UI, sans-serif".to_string()
        } else {
            format!(
                "{}, Segoe UI, Microsoft YaHei UI, sans-serif",
                self.prefs.font_family
            )
        };
        let mono = if self.prefs.code_font_family.trim().is_empty() {
            "Cascadia Code, Consolas, ui-monospace".to_string()
        } else {
            format!(
                "{}, Cascadia Code, Consolas, ui-monospace",
                self.prefs.code_font_family
            )
        };
        (sans, mono)
    }

    /// 应用字族设置并持久化（字族切换会重排全部窗口）。
    pub fn apply_fonts(&self, tx: &mut Tx) {
        let (sans, mono) = self.font_families();
        tx.set_font_families(sans, mono);
        self.prefs.save();
    }

    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
        crate::i18n::install_rune_labels(lang);
        self.prefs.language = lang.code().to_string();
        self.prefs.save();
    }

    pub fn toggle_sidebar(&mut self) {
        self.prefs.sidebar_collapsed = !self.prefs.sidebar_collapsed;
        self.prefs.save();
        self.animate_sidebar();
    }

    /// 侧栏 224↔56 的 167ms 折叠动画（与 GPUI 版同节奏）。
    fn animate_sidebar(&mut self) {
        let target = if self.prefs.sidebar_collapsed {
            ui::SIDEBAR_COLLAPSED
        } else {
            ui::SIDEBAR_WIDTH
        };
        let from = self.sidebar_width;
        if (from - target).abs() < f32::EPSILON {
            return;
        }
        if self.reduced_motion.get() {
            self.sidebar_width = target;
            return;
        }
        let Some(handle) = self.handle.clone() else {
            self.sidebar_width = target;
            return;
        };
        self.sidebar_generation = self.sidebar_generation.wrapping_add(1);
        let generation = self.sidebar_generation;
        let spawned = rune::task::spawn("qraft sidebar animation", move || {
            let start = std::time::Instant::now();
            let duration = Duration::from_millis(167);
            loop {
                let t = (start.elapsed().as_secs_f32() / duration.as_secs_f32()).min(1.0);
                // ease-out-quint：与 Argus 侧栏折叠节奏一致（末段收敛更慢）。
                let eased = 1.0 - (1.0 - t).powi(5);
                let width = (target - from).mul_add(eased, from);
                handle.update_if(move |app: &mut Self, _tx| {
                    if app.sidebar_generation == generation {
                        app.sidebar_width = width;
                        true
                    } else {
                        false
                    }
                });
                if t >= 1.0 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(16));
            }
        });
        if spawned.is_err() {
            self.sidebar_width = target;
        }
    }

    pub fn toggle_category(&mut self, category: &str) {
        self.prefs.toggle_category(category);
        self.prefs.save();
    }

    pub fn toggle_favorite(&mut self, tool_id: &str) {
        self.prefs.toggle_favorite(tool_id);
        self.prefs.save();
    }

    pub fn open_tool(&mut self, tool_id: &'static str) {
        if !catalog::is_available(tool_id) {
            return;
        }
        crate::tools::editor::clear_hover(self);
        if self.current_tool == Some("text_editor") && tool_id != "text_editor" {
            crate::tools::editor::persist_drafts(self);
        }
        if self.current_tool == Some("markdown_editor") && tool_id != "markdown_editor" {
            crate::tools::documents::persist_markdown_workspace(self);
        }
        self.current_tool = Some(tool_id);
        self.page = Page::Tool;
        self.overlay = None;
        self.titlebar_menu = None;
        self.markdown_tab_menu = None;
        self.json_tab_menu = None;
        self.prefs.push_recent(tool_id);
        self.prefs.save();
        self.tools.ensure(tool_id);
        if tool_id == "text_editor" {
            crate::tools::editor::ensure_restored(self);
        }
        if tool_id == "markdown_editor" {
            crate::tools::documents::ensure_markdown_loaded(self);
        }
        if crate::tools::batch::is_batch_tool(tool_id) {
            crate::tools::batch::restore(self, tool_id);
        }
    }

    pub fn open_page(&mut self, page: Page) {
        if self.current_tool == Some("text_editor") {
            crate::tools::editor::persist_drafts(self);
        }
        self.page = page;
        self.overlay = None;
        self.titlebar_menu = None;
        self.history_confirm = false;
        if page == Page::History {
            self.refresh_history();
        }
    }

    /// 打开历史页并聚焦选中行：方向键 / Home / End / Page 键走历史页的 `on_key`，
    /// Enter 由聚焦行的 `press_on_return` 激活。
    pub fn open_history_page(&mut self, tx: &mut Tx) {
        self.open_page(Page::History);
        if let Some(record) = self.history_rows.first() {
            let key = format!("history-row-{}", record.timestamp);
            tx.focus_when_shown(key, true);
        }
    }

    /// 重新读取历史（进入历史页 / 清空后）。
    pub fn refresh_history(&mut self) {
        self.history_rows = crate::prefs::load_history(self.prefs.history_max as usize);
        self.history_selected = 0;
        self.history_loaded = true;
    }

    pub fn open_overlay(&mut self, overlay: Overlay) {
        self.overlay = Some(overlay);
        self.titlebar_menu = None;
        self.history_confirm = false;
        self.palette_selected = if overlay == Overlay::Search {
            Some(0)
        } else {
            None
        };
        if overlay == Overlay::Search {
            self.search_query = TextEdit::new("");
            self.search_page = 0;
        } else if overlay == Overlay::Palette {
            self.palette_query = TextEdit::new("");
        } else if overlay == Overlay::About {
            self.about_tab = AboutTab::Info;
            self.about_version_open = Some(0);
            self.about_component_tab = 0;
        }
    }

    pub fn close_overlay(&mut self) {
        self.overlay = None;
    }

    /// 更新下载/安装进行中禁止关闭更新模态，避免误触中断安装流程。
    pub const fn update_modal_busy(&self) -> bool {
        matches!(
            self.update_download,
            crate::update::UpdateDownload::Downloading(_)
                | crate::update::UpdateDownload::Installing
        )
    }

    /// 关闭更新模态；下载/安装进行中返回 `false` 且保持打开。
    pub fn close_update_modal(&mut self) -> bool {
        if self.update_modal_busy() {
            return false;
        }
        self.update_modal = false;
        true
    }

    /// 复制文本并提示（统一走 Toast，与 GPUI 版 70 处复制点一致）。
    pub fn copy_with_toast(&mut self, tx: &mut Tx, text: &str, label: impl Into<String>) {
        tx.copy(text.to_string());
        self.notify(bi(self.lang, "已复制", "Copied").to_string(), label.into());
    }

    /// 弹一条成功 Toast（复制/保存等），4 秒停留，最多保留 4 条。
    pub fn notify(&mut self, title: String, body: String) {
        self.notify_kind(title, body, ToastKind::Success);
    }

    /// 警告提示（黄色色条 + 警示三角，用于无匹配等非错误提醒）。
    pub fn notify_warning(&mut self, title: String, body: String) {
        self.notify_kind(title, body, ToastKind::Warning);
    }

    /// 失败提示（红色色条 + 警示图标）。
    pub fn notify_error(&mut self, title: String, body: String) {
        self.notify_kind(title, body, ToastKind::Error);
    }

    /// 中性信息提示（蓝色色条）。
    pub fn notify_info(&mut self, title: String, body: String) {
        self.notify_kind(title, body, ToastKind::Info);
    }

    /// 按类型弹 Toast；悬停暂停停留计时（对齐 GPUI toast 生命周期）。
    pub fn notify_kind(&mut self, title: String, body: String, kind: ToastKind) {
        let id = self.next_toast;
        self.next_toast += 1;
        self.toasts.push(Toast {
            id,
            title,
            body,
            kind,
            hovered: false,
            expired: false,
            remaining: Toast::DWELL,
            timer: 0,
            expire_at: Some(std::time::Instant::now() + Toast::DWELL),
        });
        while self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
        self.schedule_toast_expiry(id, Toast::DWELL);
    }

    fn schedule_toast_expiry(&mut self, id: u64, after: Duration) {
        let Some(handle) = self.handle.clone() else {
            return;
        };
        let timer = self.next_toast_timer;
        self.next_toast_timer = self.next_toast_timer.wrapping_add(1);
        if let Some(toast) = self.toasts.iter_mut().find(|toast| toast.id == id) {
            toast.timer = timer;
            toast.expire_at = std::time::Instant::now().checked_add(after);
        }
        rune::task::spawn_after("qraft toast expiry", after, move || {
            handle.update(move |app: &mut Self, tx| {
                let Some(index) = app.toasts.iter().position(|toast| toast.id == id) else {
                    return;
                };
                if app.toasts[index].timer != timer {
                    return;
                }
                if app.toasts[index].hovered {
                    app.toasts[index].expired = true;
                    app.toasts[index].expire_at = None;
                    return;
                }
                app.toasts.remove(index);
                tx.animated();
            });
        })
        .ok();
    }

    /// 悬停暂停 / 恢复一条 Toast 的停留计时。
    pub fn set_toast_hovered(&mut self, id: u64, hovered: bool) {
        let Some(index) = self.toasts.iter().position(|toast| toast.id == id) else {
            return;
        };
        if self.toasts[index].hovered == hovered {
            return;
        }
        let now = std::time::Instant::now();
        if hovered {
            let toast = &mut self.toasts[index];
            toast.hovered = true;
            if let Some(at) = toast.expire_at.take() {
                toast.remaining = at.saturating_duration_since(now);
            }
            return;
        }

        let toast = &mut self.toasts[index];
        toast.hovered = false;
        if toast.expired || toast.remaining.is_zero() {
            self.toasts.remove(index);
            return;
        }
        let remaining = toast.remaining;
        self.schedule_toast_expiry(id, remaining);
    }

    /// 刷新当前工具状态（切工具时懒创建）。
    pub fn tool_state(&mut self, tool_id: &'static str) -> &mut ToolState {
        if tool_id == "text_compare" {
            crate::tools::compare::ensure_loaded(self);
        }
        self.tools.ensure(tool_id)
    }

    /// 外部文件拖入反馈：解析文件将落到的工具（当前文件类工具优先，其次按扩展名路由）。
    pub fn drop_target_tool(&self, path: Option<&std::path::Path>) -> &'static str {
        if let Some(tool_id) = self.current_tool
            && crate::tools::fields::file_picker(tool_id).is_some()
        {
            return tool_id;
        }
        if let Some(path) = path
            && let Some(tool_id) = crate::tools::documents::tool_for_path(path)
        {
            return tool_id;
        }
        "text_editor"
    }

    /// 打开文件对话框：按扩展名路由到文本编辑器 / Markdown / PDF / Office。
    pub fn open_file_dialog(&self, tx: &mut Tx) {
        let options = rune::FileDialogOptions {
            title: bi(self.lang, "打开文件", "Open file").to_string(),
            ..rune::FileDialogOptions::default()
        }
        .filter(
            "Supported files",
            &[
                "txt", "md", "markdown", "mdx", "json", "yaml", "yml", "toml", "xml", "csv", "log",
                "rs", "ts", "tsx", "js", "css", "html", "pdf", "docx", "xlsx", "pptx", "doc",
                "xls", "ppt",
            ],
        );
        tx.open_file(
            options,
            move |app: &mut Self, result: rune::FileDialogResult, _tx: &mut Tx| {
                if let Ok(Some(path)) = result {
                    let tool_id =
                        crate::tools::documents::tool_for_path(&path).unwrap_or("text_editor");
                    app.open_tool(tool_id);
                    app.set_file(tool_id, path);
                }
            },
        );
    }

    /// 把文件送入当前工具；文档工具与文本编辑器同时载入内容。
    pub fn set_file(&mut self, tool_id: &'static str, path: std::path::PathBuf) {
        // 单文件接管时清空批量队列，避免两套结果并存。
        if crate::tools::batch::is_batch_tool(tool_id) {
            crate::tools::batch::reset(self, tool_id);
        }
        if crate::tools::documents::is_document_tool(tool_id) {
            crate::tools::documents::open_path(self, tool_id, path);
            return;
        }
        if tool_id == "text_editor" {
            crate::tools::editor::open_file(self, path.clone());
        }
        if tool_id == "folder_analyzer" {
            let mode = if path.is_file() { "file" } else { "scan" };
            self.tool_state(tool_id)
                .set_value("mode", serde_json::Value::String(mode.to_string()));
        }
        self.tool_state(tool_id).file = Some(path);
        if tool_id == "hash_calculator" {
            self.tool_state(tool_id)
                .set_value("source", serde_json::Value::String("file".to_string()));
        }
        if tool_id == "qrcode_tool" {
            self.tool_state(tool_id)
                .set_value("mode", serde_json::Value::String("scan".to_string()));
            if self.current_tool == Some(tool_id) {
                crate::tools::execute_current(self);
            }
        }
    }

    /// 把一个工具的输出作为另一个工具的输入（send-to）。
    ///
    /// `side` 1 表示送入第二个输入区（文本比较的 B 侧）。
    pub fn send_to(&mut self, tool_id: &'static str, text: String, side: u8) {
        if !catalog::is_available(tool_id) {
            return;
        }
        // 文本编辑器走独立标签承载（Tauri openDroppedText 同口径），不覆盖当前标签正文。
        if tool_id == "text_editor" && side == 0 {
            self.open_tool(tool_id);
            let title = bi(self.lang, "来自其他工具", "From another tool").to_string();
            if let Some(index) = self
                .editor
                .tabs
                .iter()
                .position(|tab| tab.path.is_none() && tab.name == title)
            {
                crate::tools::editor::switch(self, index);
            } else {
                crate::tools::editor::new_tab(self);
                if let Some(tab) = self.editor.tabs.get_mut(self.editor.active) {
                    tab.name = title;
                }
            }
            self.tool_state("text_editor").input = TextEdit::new(text.clone());
            if let Some(tab) = self.editor.tabs.get_mut(self.editor.active) {
                tab.text = text;
            }
            self.notify_info(
                bi(self.lang, "已发送", "Sent").to_string(),
                crate::catalog::by_id(tool_id).map_or_else(
                    || tool_id.to_string(),
                    |entry| catalog::name(entry, self.lang).to_string(),
                ),
            );
            return;
        }
        self.open_tool(tool_id);
        let state = self.tool_state(tool_id);
        if side == 1 {
            state.second = TextEdit::new(text);
        } else {
            state.input = TextEdit::new(text);
            if tool_id == "hash_calculator" {
                state.set_value("source", serde_json::Value::String("text".to_string()));
                state.file = None;
            }
        }
        self.notify_info(
            bi(self.lang, "已发送", "Sent").to_string(),
            crate::catalog::by_id(tool_id).map_or_else(
                || tool_id.to_string(),
                |entry| catalog::name(entry, self.lang).to_string(),
            ),
        );
    }

    /// 采集当前工具状态（popout 打开/关闭时交接）。
    fn tool_handoff(&self, tool_id: &'static str) -> ToolHandoff {
        let Some(state) = self.tools.get(tool_id) else {
            return ToolHandoff {
                tool_id,
                input: String::new(),
                second: String::new(),
                output: String::new(),
                status: None,
                values: std::collections::BTreeMap::new(),
                texts: std::collections::BTreeMap::new(),
                numbers: std::collections::BTreeMap::new(),
            };
        };
        let values = state
            .snapshot_values()
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect();
        let texts = state
            .texts
            .iter()
            .map(|(key, edit)| ((*key).to_string(), edit.text.clone()))
            .collect();
        let numbers = state
            .numbers
            .iter()
            .filter_map(|(key, number)| number.value().map(|value| ((*key).to_string(), value)))
            .collect();
        ToolHandoff {
            tool_id,
            input: state.input.text.clone(),
            second: state.second.text.clone(),
            output: state.output_text.clone(),
            status: state.status.clone(),
            values,
            texts,
            numbers,
        }
    }

    /// 应用交接快照（只覆盖本工具已有字段，避免把未知键写进状态）。
    ///
    /// 不切换页面：popout 关闭回写时主窗口可能停在别的工具/页面，内容静默合并进工具状态。
    fn apply_handoff(&mut self, handoff: ToolHandoff) {
        let state = self.tool_state(handoff.tool_id);
        state.input = TextEdit::new(handoff.input.clone());
        state.second = TextEdit::new(handoff.second);
        state.output_text.clone_from(&handoff.output);
        state.output = TextEdit::new(handoff.output);
        state.status = handoff.status;
        for (key, value) in handoff.values {
            if let Some(existing) = state.values.keys().find(|candidate| **candidate == key) {
                state.values.insert(existing, value);
            }
        }
        for (key, text) in handoff.texts {
            if let Some(existing) = state.texts.keys().find(|candidate| **candidate == key) {
                state.texts.insert(existing, TextEdit::new(text));
            }
        }
        for (key, value) in handoff.numbers {
            if let Some(existing) = state.numbers.keys().find(|candidate| **candidate == key) {
                state
                    .numbers
                    .insert(existing, rune_kit::NumberFieldState::new(Some(value)));
            }
        }
        if handoff.tool_id == "text_editor"
            && let Some(tab) = self.editor.tabs.get_mut(self.editor.active)
        {
            tab.text = handoff.input;
        }
    }

    /// 实时同步：本地指纹变化即发布，本地无改动时应用对方的较新快照。
    ///
    /// 只影响工具状态、不切换页面；大文本（> `SYNC_TEXT_LIMIT`）跳过轮询，
    /// 依赖 popout 关闭时的快照回写。返回 `true` 表示可见状态被远端更新。
    fn sync_tool_state(&mut self) -> bool {
        let popout_active = self.popout || POPOUT_ACTIVE.load(std::sync::atomic::Ordering::Relaxed);
        if !popout_active {
            return false;
        }
        let Some(tool_id) = self.current_tool else {
            return false;
        };
        let now = std::time::Instant::now();
        let due = self
            .sync_checked_at
            .is_none_or(|checked| now.duration_since(checked) >= SYNC_INTERVAL);
        if due {
            self.sync_checked_at = Some(now);
            let size = self
                .tools
                .get(tool_id)
                .map_or(0, |state| state.input.text.len() + state.second.text.len());
            if size > SYNC_TEXT_LIMIT {
                return false;
            }
            let fingerprint = self.tool_fingerprint(tool_id);
            if fingerprint != self.sync_fingerprint {
                let epoch = SYNC_EPOCH.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                let handoff = self.tool_handoff(tool_id);
                {
                    let mut slot = SYNC_SLOT
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    *slot = Some(SyncSlot {
                        tool_id,
                        epoch,
                        origin: self.window_id,
                        handoff,
                    });
                }
                self.sync_fingerprint = fingerprint;
                self.sync_seen = epoch;
                return false;
            }
        }
        let remote = {
            let slot = SYNC_SLOT
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            match slot.as_ref() {
                Some(entry)
                    if entry.tool_id == tool_id
                        && entry.epoch > self.sync_seen
                        && entry.origin != self.window_id =>
                {
                    Some((entry.epoch, entry.handoff.clone()))
                }
                _ => None,
            }
        };
        let Some((epoch, handoff)) = remote else {
            return false;
        };
        let visible = self.current_tool == Some(handoff.tool_id) && self.overlay.is_none();
        self.apply_handoff(handoff);
        self.sync_seen = epoch;
        self.sync_fingerprint = self.tool_fingerprint(tool_id);
        visible
    }

    /// 工具状态指纹（文本 + 输出状态 + 字段值）；仅在同步节流点调用。
    fn tool_fingerprint(&self, tool_id: &'static str) -> u64 {
        use std::hash::{Hash as _, Hasher as _};

        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        if let Some(state) = self.tools.get(tool_id) {
            state.input.text.hash(&mut hasher);
            state.second.text.hash(&mut hasher);
            state.output_text.hash(&mut hasher);
            state.status.hash(&mut hasher);
            for (key, value) in state.snapshot_values() {
                key.hash(&mut hasher);
                value.to_string().hash(&mut hasher);
            }
        }
        hasher.finish()
    }

    /// 在独立窗口中打开当前工具。
    pub fn open_popout(&mut self, tool_id: &'static str) {
        if self.popout || !catalog::is_available(tool_id) {
            return;
        }
        let entry = catalog::by_id(tool_id);
        let name = entry.map_or(tool_id, |entry| catalog::name(entry, self.lang));
        let size = entry
            .and_then(|entry| entry.popout_size)
            .map_or((900.0, 640.0), |(width, height)| {
                (width as f32, height as f32)
            });
        let title: &'static str = Box::leak(format!("Qraft — {name}").into_boxed_str());
        POPOUT_ACTIVE.store(true, std::sync::atomic::Ordering::Relaxed);
        let handoff = self.tool_handoff(tool_id);
        {
            let mut slot = OPEN_HANDOFF
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *slot = Some(handoff);
        }
        let saved_popout = self.prefs.popout_window;
        let (sans, mono) = self.font_families();
        let spec = rune::AppSpec {
            min_size: Some((640.0, 480.0)),
            families: (
                Box::leak(sans.into_boxed_str()),
                Box::leak(mono.into_boxed_str()),
            ),
            on_key: Some(Self::on_key),
            setup: Some(setup_images),
            poll: Some(poll),
            ..rune::AppSpec::new(title, size, Self::default, view)
        };
        let mut window_options = rune::WindowOptions::default();
        if let Some(state) = saved_popout {
            window_options = window_options.position((state.x, state.y));
            if state.width >= 400 && state.height >= 300 {
                window_options = window_options.physical_size((state.width, state.height));
            }
        }
        let mut app = rune::App::new(spec)
            .titlebar(Titlebar::new(32.0))
            .window_options(window_options)
            .color_scheme(color_scheme(self.palette))
            .ambient_fps(60.0)
            .unfocused_fps(30.0)
            .recover_panics_with(|app, report, cx| {
                window_panic_fallback(app, report, cx.system_dark())
            })
            .on_panic(|_app, report, _tx| log_panic(report))
            .capture_panic_location(true)
            .on_close_request(Self::on_close_request);
        if force_cpu_render() {
            app = app.cpu_first(rune::CpuFirst::Only).wheel_glide(false);
        }
        app = app.on_close(|app: &mut Self, _tx| {
            let window = app.window_state;
            let handoff = app.current_tool.map(|tool_id| app.tool_handoff(tool_id));
            // 弹出窗持有的是打开时的偏好快照；关闭时重读磁盘再只写 popout 字段，
            // 避免覆盖主窗口这段时间写入的偏好。
            app.prefs = crate::prefs::Prefs::load();
            if let Some(state) = window {
                app.prefs.popout_window = Some(state);
            }
            POPOUT_ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
            *SYNC_SLOT
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
            if let Some(handoff) = handoff {
                let mut slot = CLOSE_HANDOFF
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                *slot = Some(handoff);
            }
            app.prefs.save();
            app.math_client.rest();
        });
        let handle = app.handle();
        let mut state = Self {
            handle: Some(handle),
            popout: true,
            lang: self.lang,
            palette: self.palette,
            custom_accent: self.custom_accent,
            current_tool: Some(tool_id),
            page: Page::Tool,
            ..Self::default()
        };
        state.tools.ensure(tool_id);
        if tool_id == "text_editor" {
            crate::tools::editor::ensure_restored(&mut state);
        }
        if let Some(handoff) = OPEN_HANDOFF
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
            && handoff.tool_id == tool_id
        {
            state.apply_handoff(handoff);
        }
        let window = rune::WindowSpec::from_app(format!("popout-{tool_id}"), app).state(state);
        rune::open_window(window);
        self.notify_info(
            bi(self.lang, "已在新窗口打开", "Opened in a new window").to_string(),
            name.to_string(),
        );
    }

    /// 打开剪贴板建议的工具并填入剪贴板文本。
    pub fn open_clipboard_suggestion(&mut self, tool_id: &'static str) {
        let text = std::mem::take(&mut self.clipboard_text);
        self.clipboard_detections.clear();
        self.open_tool(tool_id);
        if !text.is_empty() {
            let state = self.tool_state(tool_id);
            state.input = TextEdit::new(text);
        }
    }

    /// 处理二次启动转发的启动参数：相对路径按调用方 cwd 解析，仅打开存在的文件。
    /// 没有可打开文件时把已有窗口带到前台（`on_open_args` 存在时 rune 不再自动 reopen）。
    pub fn open_launch_args(&mut self, launch: &rune::LaunchArgs) {
        let cwd = launch.cwd().map(std::path::Path::to_path_buf);
        for arg in launch.args() {
            let raw = std::path::PathBuf::from(arg.as_os_str());
            let path = if raw.is_absolute() {
                raw
            } else if let Some(cwd) = &cwd {
                cwd.join(raw)
            } else {
                raw
            };
            if !path.is_file() {
                continue;
            }
            let tool_id = crate::tools::documents::tool_for_path(&path).unwrap_or("text_editor");
            self.open_tool(tool_id);
            self.set_file(tool_id, path);
        }
        // 二次启动转发文件后也必须把已有窗口带到前台（Tauri 同口径）。
        if let Some(handle) = &self.handle {
            handle.focus();
        }
    }

    /// 当前工具是否接受 Ctrl+V 剪贴板图片粘贴（二维码读取与生成页均接受，粘贴后切到读取）。
    pub(crate) fn clipboard_image_tool(&self) -> Option<&'static str> {
        let tool_id = self.current_tool?;
        let accepts = matches!(
            tool_id,
            "image_converter"
                | "png_compressor"
                | "image_metadata"
                | "color_blindness_simulator"
                | "qrcode_tool"
        );
        accepts.then_some(tool_id)
    }

    /// 读取剪贴板图片并作为当前图片工具的文件输入（写入本壳隔离数据目录）。
    fn paste_clipboard_image(&self, tx: &mut Tx) {
        let Some(tool_id) = self.clipboard_image_tool() else {
            return;
        };
        tx.read_clipboard(move |app: &mut Self, content, _tx: &mut Tx| {
            let Some(image) = content.image() else {
                app.notify_info(
                    bi(app.lang, "剪贴板中没有图片", "No image in clipboard").to_string(),
                    bi(
                        app.lang,
                        "复制一张图片后再按 Ctrl+V",
                        "Copy an image and press Ctrl+V",
                    )
                    .to_string(),
                );
                return;
            };
            let bytes = image.png().to_vec();
            let (width, height) = image.size();
            let path = crate::prefs::data_dir().join("clipboard.png");
            if let Some(parent) = path.parent()
                && let Err(error) = std::fs::create_dir_all(parent)
            {
                app.notify_error(
                    bi(app.lang, "粘贴图片失败", "Paste image failed").to_string(),
                    error.to_string(),
                );
                return;
            }
            if let Err(error) = std::fs::write(&path, &bytes) {
                app.notify_error(
                    bi(app.lang, "粘贴图片失败", "Paste image failed").to_string(),
                    error.to_string(),
                );
                return;
            }
            app.set_file(tool_id, path);
            app.notify(
                bi(app.lang, "已粘贴剪贴板图片", "Clipboard image pasted").to_string(),
                format!("{width} × {height} · {} B", bytes.len()),
            );
        });
    }

    /// 把当前按键规范化为 `Shortcut` 的显示格式，用于和录制结果比较。
    fn event_chord(event: &KeyEvent) -> Option<String> {
        use rune::Key;

        let key = match &event.key {
            Key::Command(character) => match character {
                ' ' => "space".to_string(),
                ',' => "comma".to_string(),
                '.' => "period".to_string(),
                '/' => "slash".to_string(),
                ';' => "semicolon".to_string(),
                '\'' => "quote".to_string(),
                '-' => "minus".to_string(),
                '=' => "equal".to_string(),
                '[' => "bracketleft".to_string(),
                ']' => "bracketright".to_string(),
                '\\' => "backslash".to_string(),
                '`' => "backquote".to_string(),
                other => other.to_ascii_lowercase().to_string(),
            },
            Key::Text(text) if text.chars().count() == 1 => {
                let character = text.chars().next()?;
                match character {
                    ' ' => "space".to_string(),
                    ',' => "comma".to_string(),
                    '.' => "period".to_string(),
                    '/' => "slash".to_string(),
                    other => other.to_ascii_lowercase().to_string(),
                }
            }
            Key::Enter => "enter".to_string(),
            Key::Escape => "escape".to_string(),
            Key::Backspace => "backspace".to_string(),
            Key::Delete => "delete".to_string(),
            Key::Tab => "tab".to_string(),
            Key::Up => "up".to_string(),
            Key::Down => "down".to_string(),
            Key::Left => "left".to_string(),
            Key::Right => "right".to_string(),
            Key::Home => "home".to_string(),
            Key::End => "end".to_string(),
            Key::PageUp => "pageup".to_string(),
            Key::PageDown => "pagedown".to_string(),
            Key::Function(number) => format!("f{number}"),
            _ => return None,
        };

        let mut parts = Vec::new();
        if event.mods.ctrl || (!cfg!(target_os = "macos") && event.mods.cmd) {
            parts.push("ctrl");
        }
        if event.mods.alt {
            parts.push("alt");
        }
        if event.mods.shift {
            parts.push("shift");
        }
        if event.mods.logo || (cfg!(target_os = "macos") && event.mods.cmd) {
            parts.push("super");
        }
        parts.push(&key);
        Some(parts.join("+"))
    }

    /// 当前按键是否命中用户改过的绑定；内置绑定仍由 `on_key` 的原有分支处理。
    fn custom_shortcut_action(&self, event: &KeyEvent) -> Option<&'static str> {
        let chord = Self::event_chord(event)?;
        for (action, _, _) in Prefs::SHORTCUT_ACTIONS {
            let Some(binding) = self.prefs.shortcuts.get(action) else {
                continue;
            };
            if binding.is_empty() {
                continue;
            }
            let Ok(shortcut) = binding.parse::<rune::Shortcut>() else {
                continue;
            };
            if shortcut.to_string() == chord {
                return Some(action);
            }
        }
        None
    }

    /// 执行一个可录制动作；返回是否消费按键。
    pub fn run_shortcut_action(&mut self, action: &str, tx: &mut Tx) -> bool {
        let editor_active = self.overlay.is_none() && self.current_tool == Some("text_editor");
        match action {
            "open_command_palette" | "switch_tool" => {
                self.open_overlay(Overlay::Palette);
                tx.focus_when_shown("input", true);
            }
            "global_search" => {
                self.open_overlay(Overlay::Search);
                tx.focus_when_shown("input", true);
            }
            "open_history" => self.open_history_page(tx),
            "toggle_settings" => {
                self.open_overlay(Overlay::Settings);
                tx.focus_when_shown("settings-close", true);
            }
            "clear_input" if self.overlay.is_none() => crate::tools::clear_current(self),
            "copy_output" if self.overlay.is_none() && self.page == Page::Tool => {
                crate::tools::copy_output(self, tx);
            }
            "toggle_sidebar" => {
                if editor_active {
                    crate::tools::editor::toggle_sidebar(self);
                } else {
                    self.toggle_sidebar();
                }
            }
            "toggle_editor_sidebar" if editor_active => {
                crate::tools::editor::toggle_sidebar(self);
            }
            "open_file" if self.overlay.is_none() => self.open_file_dialog(tx),
            "execute_tool"
                if !self
                    .current_tool
                    .is_some_and(crate::tools::documents::is_document_tool) =>
            {
                crate::tools::execute_current(self);
            }
            "new_file" if editor_active => crate::tools::editor::new_tab(self),
            "new_file"
                if self.overlay.is_none() && self.current_tool == Some("markdown_editor") =>
            {
                crate::tools::documents::new_markdown(self);
            }
            "save_all" if editor_active => crate::tools::editor::save_all(self, tx),
            "save_all"
                if self.overlay.is_none() && self.current_tool == Some("markdown_editor") =>
            {
                crate::tools::documents::save_all_markdown(self, tx);
            }
            "close_editor" if editor_active => {
                let index = self.editor.active;
                crate::tools::editor::request_close(self, index);
            }
            "close_editor"
                if self.overlay.is_none() && self.current_tool == Some("markdown_editor") =>
            {
                crate::tools::documents::close_markdown(self);
            }
            "close_all_editors" if editor_active => crate::tools::editor::close_all_editors(self),
            "next_tab" if editor_active => crate::tools::editor::cycle_tab(self, true),
            "previous_tab" if editor_active => crate::tools::editor::cycle_tab(self, false),
            "next_tab"
                if self.overlay.is_none() && self.current_tool == Some("markdown_editor") =>
            {
                if let Some(index) = crate::tools::documents::cycle_markdown_tab(self, true) {
                    tx.scroll_into_view(format!("markdown-tab-{index}"));
                }
            }
            "previous_tab"
                if self.overlay.is_none() && self.current_tool == Some("markdown_editor") =>
            {
                if let Some(index) = crate::tools::documents::cycle_markdown_tab(self, false) {
                    tx.scroll_into_view(format!("markdown-tab-{index}"));
                }
            }
            "next_tab" if self.overlay.is_none() && self.current_tool == Some("pdf_editor") => {
                if let Some(index) = crate::tools::documents::cycle_pdf_tab(self, true) {
                    tx.scroll_into_view(format!("pdf-tab-{index}"));
                }
            }
            "previous_tab" if self.overlay.is_none() && self.current_tool == Some("pdf_editor") => {
                if let Some(index) = crate::tools::documents::cycle_pdf_tab(self, false) {
                    tx.scroll_into_view(format!("pdf-tab-{index}"));
                }
            }
            "next_tab" if self.overlay.is_none() && self.current_tool == Some("office_editor") => {
                if let Some(index) = crate::tools::documents::cycle_office_tab(self, true) {
                    tx.scroll_into_view(format!("office-tab-{index}"));
                }
            }
            "previous_tab"
                if self.overlay.is_none() && self.current_tool == Some("office_editor") =>
            {
                if let Some(index) = crate::tools::documents::cycle_office_tab(self, false) {
                    tx.scroll_into_view(format!("office-tab-{index}"));
                }
            }
            "reopen_closed_tab" if editor_active => {
                crate::tools::editor::reopen_closed(self);
            }
            "navigate_edit_back" if editor_active => {
                crate::tools::editor::nav_back(self);
            }
            "navigate_edit_forward" if editor_active => {
                crate::tools::editor::nav_forward(self);
            }
            "cycle_naming_case" if editor_active => {
                crate::tools::editor::cycle_naming_case_selection(self);
            }
            "toggle_case" if editor_active => {
                crate::tools::editor::toggle_case_selection(self);
            }
            "diff_prev_change" if self.current_tool == Some("text_compare") => {
                if let Some(row) = crate::tools::run::compare_step(self, false) {
                    tx.scroll_into_view(format!("compare-row-{row}"));
                }
            }
            "diff_next_change" if self.current_tool == Some("text_compare") => {
                if let Some(row) = crate::tools::run::compare_step(self, true) {
                    tx.scroll_into_view(format!("compare-row-{row}"));
                }
            }
            "search" if editor_active => {
                self.editor.find.open = true;
                tx.focus_when_shown("editor-find-input", true);
            }
            "search" if self.overlay.is_none() && self.current_tool == Some("markdown_editor") => {
                crate::tools::documents::open_markdown_find(self);
                tx.focus_when_shown("markdown-find-input", true);
            }
            "search" if self.overlay.is_none() => {
                self.open_overlay(Overlay::Search);
                tx.focus_when_shown("input", true);
            }
            "close_panel" => {
                if !self.close_top_panel() {
                    return false;
                }
            }
            "save_file" if self.overlay.is_none() => {
                if self.current_tool == Some("markdown_editor") {
                    crate::tools::documents::save_markdown(self, tx, false);
                } else if editor_active {
                    crate::tools::editor::save_active(self, tx);
                } else {
                    return false;
                }
            }
            _ => return false,
        }
        true
    }

    /// 关闭最上层面板：确认框 → 更新模态 → 浮层 → 编辑器查找/标签菜单。
    pub fn close_top_panel(&mut self) -> bool {
        if self.titlebar_menu.is_some() {
            self.titlebar_menu = None;
            return true;
        }
        if self.tree_prompt.open {
            crate::tools::editor::cancel_prompt(self);
            return true;
        }
        if self.tree_delete.is_some() {
            crate::tools::editor::cancel_delete(self);
            return true;
        }
        if self.editor.pending_close.is_some() {
            crate::tools::editor::cancel_close(self);
            return true;
        }
        if self.current_tool == Some("markdown_editor")
            && let Some(state) = self.tools.get_mut("markdown_editor")
        {
            if state.markdown_rename.is_some() {
                state.markdown_rename = None;
                return true;
            }
            if state.markdown_close_confirm.is_some() {
                state.markdown_close_confirm = None;
                return true;
            }
        }
        if self.update_modal {
            self.close_update_modal();
            return true;
        }
        if self.overlay.is_some() {
            self.close_overlay();
            return true;
        }
        if self.current_tool == Some("text_editor") && self.editor.goto.open {
            crate::tools::editor::close_goto(self);
            return true;
        }
        if self.current_tool == Some("text_editor") && self.editor.find.open {
            self.editor.find.open = false;
            return true;
        }
        if self.editor.tabs_menu_open {
            self.editor.tabs_menu_open = false;
            return true;
        }
        false
    }

    /// 窗口关闭请求：先确认 Markdown 草稿，再逐个确认文本编辑器脏标签。
    fn on_close_request(app: &mut Self, _tx: &mut Tx) -> rune::CloseResponse {
        crate::tools::editor::persist_drafts(app);
        crate::tools::documents::persist_markdown_workspace(app);
        if crate::tools::documents::markdown_dirty(app) {
            app.close_requested = true;
            app.markdown_close_pending = true;
            return rune::CloseResponse::Defer;
        }
        if let Some(index) = crate::tools::editor::first_dirty_tab(app) {
            app.close_requested = true;
            app.editor.pending_close = Some(index);
            return rune::CloseResponse::Defer;
        }
        rune::CloseResponse::Close
    }

    /// 全局快捷键；返回 true 表示消费。
    pub fn on_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        // 图片灯箱是模态：按键先由 rune-kit Preview 自身处理（缩放/Esc 关闭），不穿透到壳层。
        if self.markdown_image.is_some() {
            return false;
        }
        // 全局快捷键不响应按键连发；仅保留列表/历史的上下翻页方向键连发。
        if tx.key_repeat()
            && (event.mods.cmd
                || event.mods.ctrl
                || event.mods.alt
                || event.mods.shift
                || !matches!(event.key, Key::Up | Key::Down | Key::PageUp | Key::PageDown))
        {
            return false;
        }
        if let Some(action) = self.custom_shortcut_action(event)
            && self.run_shortcut_action(action, tx)
        {
            return true;
        }
        if self.overlay.is_none() && self.current_tool == Some("text_editor") {
            let primary_mod = event.mods.cmd || event.mods.ctrl;
            if self.editor.completion.open {
                match event.key {
                    Key::Up => {
                        crate::tools::editor::completion_step(self, false);
                        if let Some(selected) = self
                            .editor
                            .completion
                            .items
                            .get(self.editor.completion.selected)
                            .map(|_| self.editor.completion.selected)
                        {
                            tx.scroll_into_view(format!("editor-completion-{selected}"));
                        }
                        return true;
                    }
                    Key::Down => {
                        crate::tools::editor::completion_step(self, true);
                        if let Some(selected) = self
                            .editor
                            .completion
                            .items
                            .get(self.editor.completion.selected)
                            .map(|_| self.editor.completion.selected)
                        {
                            tx.scroll_into_view(format!("editor-completion-{selected}"));
                        }
                        return true;
                    }
                    Key::Tab if event.mods.shift => {
                        crate::tools::editor::completion_step(self, false);
                        if let Some(selected) = self
                            .editor
                            .completion
                            .items
                            .get(self.editor.completion.selected)
                            .map(|_| self.editor.completion.selected)
                        {
                            tx.scroll_into_view(format!("editor-completion-{selected}"));
                        }
                        return true;
                    }
                    Key::Tab | Key::Enter => {
                        if crate::tools::editor::accept_completion(self) {
                            tx.focus("text-editor-code", true);
                            return true;
                        }
                    }
                    Key::Escape => {
                        crate::tools::editor::close_completion(self);
                        tx.focus("text-editor-code", true);
                        return true;
                    }
                    _ => {}
                }
            }
            let completion_chord = primary_mod
                && !event.mods.alt
                && !event.mods.shift
                && (matches!(event.key, Key::Command(' '))
                    || matches!(&event.key, Key::Text(text) if text == " "));
            if completion_chord {
                let _ = crate::tools::editor::open_completion(self);
                return true;
            }
        }

        let primary = event.mods.cmd;
        let shift = event.mods.shift;
        match event.key {
            Key::Command('v')
                if primary
                    && !shift
                    && self.overlay.is_none()
                    && self.page == Page::Tool
                    && self.clipboard_image_tool().is_some() =>
            {
                self.paste_clipboard_image(tx);
                true
            }
            Key::Down
                if self.overlay.is_none()
                    && self.page == Page::History
                    && !self.history_rows.is_empty() =>
            {
                self.history_selected =
                    (self.history_selected + 1).min(self.history_rows.len() - 1);
                if let Some(record) = self.history_rows.get(self.history_selected) {
                    tx.scroll_into_view(format!("history-row-{}", record.timestamp));
                }
                true
            }
            Key::Up
                if self.overlay.is_none()
                    && self.page == Page::History
                    && !self.history_rows.is_empty() =>
            {
                self.history_selected = self.history_selected.saturating_sub(1);
                if let Some(record) = self.history_rows.get(self.history_selected) {
                    tx.scroll_into_view(format!("history-row-{}", record.timestamp));
                }
                true
            }
            Key::Home
                if self.overlay.is_none()
                    && self.page == Page::History
                    && !self.history_rows.is_empty() =>
            {
                self.history_selected = 0;
                if let Some(record) = self.history_rows.first() {
                    tx.scroll_into_view(format!("history-row-{}", record.timestamp));
                }
                true
            }
            Key::End
                if self.overlay.is_none()
                    && self.page == Page::History
                    && !self.history_rows.is_empty() =>
            {
                self.history_selected = self.history_rows.len() - 1;
                if let Some(record) = self.history_rows.get(self.history_selected) {
                    tx.scroll_into_view(format!("history-row-{}", record.timestamp));
                }
                true
            }
            Key::PageDown
                if self.overlay.is_none()
                    && self.page == Page::History
                    && !self.history_rows.is_empty() =>
            {
                self.history_selected =
                    (self.history_selected + 10).min(self.history_rows.len() - 1);
                if let Some(record) = self.history_rows.get(self.history_selected) {
                    tx.scroll_into_view(format!("history-row-{}", record.timestamp));
                }
                true
            }
            Key::PageUp
                if self.overlay.is_none()
                    && self.page == Page::History
                    && !self.history_rows.is_empty() =>
            {
                self.history_selected = self.history_selected.saturating_sub(10);
                if let Some(record) = self.history_rows.get(self.history_selected) {
                    tx.scroll_into_view(format!("history-row-{}", record.timestamp));
                }
                true
            }
            Key::Enter
                if self.overlay.is_none()
                    && self.page == Page::History
                    && !self.history_rows.is_empty() =>
            {
                let tool_id = self.history_rows[self.history_selected].tool_id.clone();
                if let Some(entry) = crate::catalog::by_id(&tool_id) {
                    self.open_tool(entry.id);
                }
                true
            }
            Key::Escape if self.titlebar_menu.is_some() => {
                self.titlebar_menu = None;
                true
            }
            Key::Escape if self.tree_prompt.open => {
                crate::tools::editor::cancel_prompt(self);
                true
            }
            Key::Escape if self.tree_delete.is_some() => {
                crate::tools::editor::cancel_delete(self);
                true
            }
            Key::Escape if self.editor.pending_close.is_some() => {
                crate::tools::editor::cancel_close(self);
                true
            }
            Key::Escape if self.editor.history.is_some() => {
                crate::tools::editor::close_history(self);
                true
            }
            Key::Escape
                if self.overlay.is_none()
                    && self.current_tool == Some("markdown_editor")
                    && self
                        .tools
                        .get("markdown_editor")
                        .is_some_and(|state| state.markdown_rename.is_some()) =>
            {
                crate::tools::documents::cancel_markdown_rename(self);
                true
            }
            Key::Escape
                if self.overlay.is_none()
                    && self.current_tool == Some("markdown_editor")
                    && self
                        .tools
                        .get("markdown_editor")
                        .is_some_and(|state| state.markdown_close_confirm.is_some()) =>
            {
                crate::tools::documents::cancel_markdown_tab_close(self);
                true
            }
            Key::Escape if self.update_modal => {
                self.close_update_modal();
                true
            }
            Key::Escape if self.overlay.is_some() => {
                self.close_overlay();
                true
            }
            Key::Escape
                if self.overlay.is_none()
                    && self.current_tool == Some("markdown_editor")
                    && self
                        .tools
                        .get("markdown_editor")
                        .is_some_and(|state| state.markdown_find.open) =>
            {
                crate::tools::documents::close_markdown_find(self);
                tx.focus("markdown-source-editor", true);
                true
            }
            Key::Escape
                if self.overlay.is_none()
                    && self.current_tool == Some("text_editor")
                    && self.editor.goto.open =>
            {
                crate::tools::editor::close_goto(self);
                true
            }
            Key::Escape
                if self.overlay.is_none()
                    && self.current_tool == Some("text_editor")
                    && self.editor.find.open =>
            {
                self.editor.find.open = false;
                true
            }
            Key::Command('g')
                if primary
                    && !shift
                    && self.overlay.is_none()
                    && self.current_tool == Some("text_editor") =>
            {
                if self
                    .editor
                    .active_tab()
                    .is_none_or(|tab| tab.large.is_none())
                {
                    crate::tools::editor::open_goto(self);
                    tx.focus_when_shown("editor-goto-input", true);
                }
                true
            }
            Key::Command('f')
                if primary
                    && !shift
                    && self.prefs.shortcut_is_default("search")
                    && self.overlay.is_none()
                    && self.current_tool == Some("text_editor") =>
            {
                if self
                    .editor
                    .active_tab()
                    .is_some_and(|tab| tab.large.is_some())
                {
                    let index = self.editor.active;
                    if let Some(state) = self.editor.tabs[index].large.as_mut() {
                        state.search_open = true;
                    }
                    tx.focus_when_shown("large-search-input", true);
                } else {
                    self.editor.find.open = true;
                    tx.focus_when_shown("editor-find-input", true);
                }
                true
            }
            Key::Command('f')
                if primary
                    && !shift
                    && self.prefs.shortcut_is_default("search")
                    && self.overlay.is_none()
                    && self.current_tool == Some("markdown_editor") =>
            {
                crate::tools::documents::open_markdown_find(self);
                tx.focus_when_shown("markdown-find-input", true);
                true
            }
            Key::Command('f')
                if primary
                    && !shift
                    && self.prefs.shortcut_is_default("search")
                    && self.overlay.is_none()
                    && self.current_tool != Some("text_editor")
                    && self.current_tool != Some("markdown_editor") =>
            {
                self.open_overlay(Overlay::Search);
                tx.focus_when_shown("input", true);
                true
            }
            Key::Command('s')
                if primary
                    && !shift
                    && self.prefs.shortcut_is_default("save_file")
                    && self.overlay.is_none()
                    && self.current_tool == Some("text_editor") =>
            {
                crate::tools::editor::save_active(self, tx);
                true
            }
            Key::Command('s')
                if primary
                    && shift
                    && self.prefs.shortcut_is_default("save_all")
                    && self.overlay.is_none()
                    && self.current_tool == Some("text_editor") =>
            {
                crate::tools::editor::save_all(self, tx);
                true
            }
            Key::Command('s')
                if primary
                    && !shift
                    && self.prefs.shortcut_is_default("save_file")
                    && self.overlay.is_none()
                    && self.current_tool == Some("markdown_editor") =>
            {
                crate::tools::documents::save_markdown(self, tx, false);
                true
            }
            Key::Command('s')
                if primary
                    && shift
                    && self.prefs.shortcut_is_default("save_all")
                    && self.overlay.is_none()
                    && self.current_tool == Some("markdown_editor") =>
            {
                crate::tools::documents::save_all_markdown(self, tx);
                true
            }
            Key::Command('b')
                if primary
                    && !shift
                    && self.overlay.is_none()
                    && self.current_tool == Some("markdown_editor") =>
            {
                let rich = self.tools.get("markdown_editor").is_some_and(|state| {
                    state.markdown_view_mode == crate::tools::documents::MarkdownViewMode::Rich
                });
                if rich {
                    crate::tools::documents::markdown_rich_toggle_mark(self, rune::Mark::Bold);
                } else {
                    let placeholder = bi(self.lang, "粗体", "bold");
                    crate::tools::documents::markdown_wrap(self, "**", "**", placeholder);
                }
                true
            }
            Key::Command('1')
                if primary
                    && event.mods.alt
                    && self.overlay.is_none()
                    && self.current_tool == Some("markdown_editor") =>
            {
                let rich = self.tools.get("markdown_editor").is_some_and(|state| {
                    state.markdown_view_mode == crate::tools::documents::MarkdownViewMode::Rich
                });
                if rich {
                    crate::tools::documents::markdown_rich_toggle_block(
                        self,
                        rune::Block::Heading(1),
                    );
                } else {
                    crate::tools::documents::markdown_prefix(self, "# ");
                }
                true
            }
            Key::Command('2')
                if primary
                    && event.mods.alt
                    && self.overlay.is_none()
                    && self.current_tool == Some("markdown_editor") =>
            {
                let rich = self.tools.get("markdown_editor").is_some_and(|state| {
                    state.markdown_view_mode == crate::tools::documents::MarkdownViewMode::Rich
                });
                if rich {
                    crate::tools::documents::markdown_rich_toggle_block(
                        self,
                        rune::Block::Heading(2),
                    );
                } else {
                    crate::tools::documents::markdown_prefix(self, "## ");
                }
                true
            }
            Key::Command(digit @ '1'..='9')
                if event.mods.alt
                    && !event.mods.ctrl
                    && !event.mods.cmd
                    && !event.mods.shift
                    && !event.mods.logo
                    && self.overlay.is_none()
                    && self.current_tool == Some("text_editor") =>
            {
                let number = digit.to_digit(10).map_or(1, |value| value as usize);
                crate::tools::editor::select_tab_number(self, number)
            }
            Key::Command('w')
                if primary
                    && !shift
                    && self.prefs.shortcut_is_default("close_editor")
                    && self.overlay.is_none()
                    && self.current_tool == Some("text_editor") =>
            {
                let index = self.editor.active;
                crate::tools::editor::request_close(self, index);
                true
            }
            Key::Command('w')
                if primary
                    && !shift
                    && self.prefs.shortcut_is_default("close_editor")
                    && self.overlay.is_none()
                    && self.current_tool == Some("markdown_editor") =>
            {
                crate::tools::documents::close_markdown(self);
                true
            }
            Key::Command('w')
                if primary
                    && shift
                    && self.prefs.shortcut_is_default("close_all_editors")
                    && self.overlay.is_none()
                    && self.current_tool == Some("text_editor") =>
            {
                crate::tools::editor::close_all_editors(self);
                true
            }
            Key::Command('t')
                if primary
                    && shift
                    && self.prefs.shortcut_is_default("reopen_closed_tab")
                    && self.overlay.is_none()
                    && self.current_tool == Some("text_editor") =>
            {
                crate::tools::editor::reopen_closed(self);
                true
            }
            Key::Tab
                if primary
                    && !shift
                    && self.prefs.shortcut_is_default("next_tab")
                    && self.overlay.is_none()
                    && self.current_tool == Some("pdf_editor") =>
            {
                if let Some(index) = crate::tools::documents::cycle_pdf_tab(self, true) {
                    tx.scroll_into_view(format!("pdf-tab-{index}"));
                }
                true
            }
            Key::Tab
                if primary
                    && shift
                    && self.prefs.shortcut_is_default("previous_tab")
                    && self.overlay.is_none()
                    && self.current_tool == Some("pdf_editor") =>
            {
                if let Some(index) = crate::tools::documents::cycle_pdf_tab(self, false) {
                    tx.scroll_into_view(format!("pdf-tab-{index}"));
                }
                true
            }
            Key::Tab
                if primary
                    && !shift
                    && self.prefs.shortcut_is_default("next_tab")
                    && self.overlay.is_none()
                    && self.current_tool == Some("office_editor") =>
            {
                if let Some(index) = crate::tools::documents::cycle_office_tab(self, true) {
                    tx.scroll_into_view(format!("office-tab-{index}"));
                }
                true
            }
            Key::Tab
                if primary
                    && shift
                    && self.prefs.shortcut_is_default("previous_tab")
                    && self.overlay.is_none()
                    && self.current_tool == Some("office_editor") =>
            {
                if let Some(index) = crate::tools::documents::cycle_office_tab(self, false) {
                    tx.scroll_into_view(format!("office-tab-{index}"));
                }
                true
            }
            Key::Tab
                if primary
                    && !shift
                    && self.prefs.shortcut_is_default("next_tab")
                    && self.overlay.is_none()
                    && self.current_tool == Some("markdown_editor") =>
            {
                if let Some(index) = crate::tools::documents::cycle_markdown_tab(self, true) {
                    tx.scroll_into_view(format!("markdown-tab-{index}"));
                }
                true
            }
            Key::Tab
                if primary
                    && shift
                    && self.prefs.shortcut_is_default("previous_tab")
                    && self.overlay.is_none()
                    && self.current_tool == Some("markdown_editor") =>
            {
                if let Some(index) = crate::tools::documents::cycle_markdown_tab(self, false) {
                    tx.scroll_into_view(format!("markdown-tab-{index}"));
                }
                true
            }
            Key::Tab
                if primary
                    && !shift
                    && self.prefs.shortcut_is_default("next_tab")
                    && self.overlay.is_none()
                    && self.current_tool == Some("text_editor") =>
            {
                crate::tools::editor::cycle_tab(self, true);
                true
            }
            Key::Tab
                if primary
                    && shift
                    && self.prefs.shortcut_is_default("previous_tab")
                    && self.overlay.is_none()
                    && self.current_tool == Some("text_editor") =>
            {
                crate::tools::editor::cycle_tab(self, false);
                true
            }
            Key::Left
                if event.mods.alt
                    && self.prefs.shortcut_is_default("navigate_edit_back")
                    && self.overlay.is_none()
                    && self.current_tool == Some("text_editor") =>
            {
                crate::tools::editor::nav_back(self);
                true
            }
            Key::Right
                if event.mods.alt
                    && self.prefs.shortcut_is_default("navigate_edit_forward")
                    && self.overlay.is_none()
                    && self.current_tool == Some("text_editor") =>
            {
                crate::tools::editor::nav_forward(self);
                true
            }
            Key::Command('u')
                if primary
                    && shift
                    && self.prefs.shortcut_is_default("cycle_naming_case")
                    && self.overlay.is_none()
                    && self.current_tool == Some("text_editor") =>
            {
                crate::tools::editor::cycle_naming_case_selection(self);
                true
            }
            Key::Command('l')
                if primary
                    && shift
                    && self.prefs.shortcut_is_default("toggle_case")
                    && self.overlay.is_none()
                    && self.current_tool == Some("text_editor") =>
            {
                crate::tools::editor::toggle_case_selection(self);
                true
            }
            Key::Function(7)
                if self.prefs.shortcut_is_default("diff_prev_change")
                    && self.current_tool == Some("text_compare") =>
            {
                if let Some(row) = crate::tools::run::compare_step(self, false) {
                    tx.scroll_into_view(format!("compare-row-{row}"));
                }
                true
            }
            Key::Function(12)
                if self.overlay.is_none() && self.current_tool == Some("text_editor") =>
            {
                crate::tools::editor::goto_definition(self);
                true
            }
            Key::Function(7)
                if shift
                    && self.prefs.shortcut_is_default("diff_next_change")
                    && self.current_tool == Some("text_compare") =>
            {
                if let Some(row) = crate::tools::run::compare_step(self, true) {
                    tx.scroll_into_view(format!("compare-row-{row}"));
                }
                true
            }
            Key::Command('n')
                if primary
                    && !shift
                    && self.prefs.shortcut_is_default("new_file")
                    && self.overlay.is_none()
                    && self.current_tool == Some("text_editor") =>
            {
                crate::tools::editor::new_tab(self);
                true
            }
            Key::Command('n')
                if primary
                    && !shift
                    && self.prefs.shortcut_is_default("new_file")
                    && self.overlay.is_none()
                    && self.current_tool == Some("markdown_editor") =>
            {
                crate::tools::documents::new_markdown(self);
                true
            }
            Key::Command('k' | 'p')
                if primary
                    && !shift
                    && (self.prefs.shortcut_is_default("open_command_palette")
                        || self.prefs.shortcut_is_default("switch_tool")) =>
            {
                self.open_overlay(Overlay::Palette);
                tx.focus_when_shown("input", true);
                true
            }
            Key::Command('h')
                if primary && !shift && self.prefs.shortcut_is_default("open_history") =>
            {
                self.open_history_page(tx);
                true
            }
            Key::Command('a') if primary && shift => {
                self.open_overlay(Overlay::About);
                tx.focus_when_shown("about-close", true);
                true
            }
            Key::Command('l')
                if primary
                    && !shift
                    && self.prefs.shortcut_is_default("clear_input")
                    && self.overlay.is_none() =>
            {
                crate::tools::clear_current(self);
                true
            }
            Key::Command('c')
                if primary
                    && shift
                    && self.prefs.shortcut_is_default("copy_output")
                    && self.overlay.is_none()
                    && self.page == Page::Tool =>
            {
                crate::tools::copy_output(self, tx);
                true
            }
            Key::Command('b')
                if primary
                    && !shift
                    && self.prefs.shortcut_is_default("toggle_sidebar")
                    && self.overlay.is_none() =>
            {
                if self.current_tool == Some("text_editor") {
                    crate::tools::editor::toggle_sidebar(self);
                } else {
                    self.toggle_sidebar();
                }
                true
            }
            Key::Command('f')
                if primary && shift && self.prefs.shortcut_is_default("global_search") =>
            {
                self.open_overlay(Overlay::Search);
                tx.focus_when_shown("input", true);
                true
            }
            Key::Command('b')
                if primary && shift && self.prefs.shortcut_is_default("toggle_sidebar") =>
            {
                self.toggle_sidebar();
                true
            }
            Key::Enter
                if (event.mods.ctrl || primary)
                    && self.prefs.shortcut_is_default("execute_tool") =>
            {
                if !self
                    .current_tool
                    .is_some_and(crate::tools::documents::is_document_tool)
                {
                    crate::tools::execute_current(self);
                }
                true
            }
            Key::Command('o') if primary && self.prefs.shortcut_is_default("open_file") => {
                self.open_file_dialog(tx);
                true
            }
            Key::Command(',') if primary && self.prefs.shortcut_is_default("toggle_settings") => {
                self.open_overlay(Overlay::Settings);
                tx.focus_when_shown("settings-close", true);
                true
            }
            _ => false,
        }
    }
}

/// 检测原因 i18n 键 → 当前语言文案（剪贴板条与命令面板共用）。
pub fn detection_reason(lang: crate::i18n::Lang, key: &str) -> String {
    match key {
        "chrome.detect.reason_pem" => bi(
            lang,
            "剪贴板是一张证书",
            "The clipboard holds a certificate",
        ),
        "chrome.detect.reason_key_pem" => bi(
            lang,
            "剪贴板是一段 PEM 密钥",
            "The clipboard holds a PEM key",
        ),
        "chrome.detect.reason_jwt" => bi(lang, "剪贴板是一个 JWT", "The clipboard holds a JWT"),
        "chrome.detect.reason_timestamp" => bi(
            lang,
            "剪贴板像时间戳",
            "The clipboard looks like a timestamp",
        ),
        "chrome.detect.reason_hash" => {
            bi(lang, "剪贴板像哈希值", "The clipboard looks like a hash")
        }
        "chrome.detect.reason_url" => bi(lang, "剪贴板是一个 URL", "The clipboard holds a URL"),
        "chrome.detect.reason_json" => bi(lang, "剪贴板是 JSON", "The clipboard holds JSON"),
        "chrome.detect.reason_base64" => {
            bi(lang, "剪贴板像 Base64", "The clipboard looks like Base64")
        }
        "chrome.detect.reason_url_encoded" => bi(
            lang,
            "剪贴板像 URL 编码文本",
            "The clipboard looks URL-encoded",
        ),
        _ => bi(lang, "检测到可处理的内容", "Clipboard content detected"),
    }
    .to_string()
}

/// 剪贴板建议条：最多 3 个可点击 chip（对齐 Tauri/GPUI `ClipboardDetectBar`）。
fn clipboard_bar(app: &QraftApp, theme: &Theme) -> El {
    let lang = app.lang;
    let mut chips = row()
        .items_center()
        .gap(6.0)
        .min_w(0.0)
        .flex_wrap()
        .grow(1.0);
    for detection in app.clipboard_detections.iter().take(3) {
        let tool_id = detection.tool_id;
        let entry = crate::catalog::by_id(tool_id);
        let reason = detection_reason(lang, detection.reason);
        let name = entry.map_or(tool_id, |entry| crate::catalog::name(entry, lang));
        chips = chips.child(
            rune::row()
                .key(format!("clipboard-chip-{tool_id}"))
                .role("button")
                .label(format!("{reason} {name}"))
                .focusable(true)
                .press_on_return()
                .h(22.0)
                .items_center()
                .gap(4.0)
                .px(8.0)
                .radius(6.0)
                .fill(theme.background)
                .border(1.0, theme.border)
                .hover(ui::hover_fill(theme))
                .press(ui::press_fill(theme))
                .cursor(rune::Cursor::Pointer)
                .on_press(move |app: &mut QraftApp| app.open_clipboard_suggestion(tool_id))
                .child(rune::text(reason).font(ui::small()).color(theme.foreground))
                .child(
                    rune::text("·")
                        .font(ui::small())
                        .color(theme.muted_foreground),
                )
                .child(
                    rune::text(name)
                        .font(ui::small_medium())
                        .color(theme.foreground),
                ),
        );
    }
    rune::row()
        .key("clipboard-bar")
        .w_full()
        .items_center()
        .gap(8.0)
        .px(16.0)
        .py(6.0)
        .fill(theme.surface(theme.background))
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
        .child(glyph(
            &crate::catalog::icons::Sparkles,
            14.0,
            theme.muted_foreground,
        ))
        .child(
            rune::text(bi(lang, "检测到剪贴板内容:", "Detected clipboard content:"))
                .font(ui::small())
                .color(theme.muted_foreground),
        )
        .child(chips)
        .child(
            rune::el()
                .key("clipboard-dismiss")
                .role("button")
                .label(bi(lang, "忽略", "Dismiss").to_string())
                .focusable(true)
                .press_on_return()
                .size(22.0, 22.0)
                .center()
                .radius(6.0)
                .hover(theme.foreground.alpha(0.08))
                .cursor(rune::Cursor::Pointer)
                .on_press(|app: &mut QraftApp| {
                    app.clipboard_detections.clear();
                    app.clipboard_text.clear();
                })
                .child(glyph(
                    &crate::catalog::icons::X,
                    14.0,
                    theme.muted_foreground,
                )),
        )
}

/// 整窗文件拖放反馈：拖入窗口时提示将载入/打开的目标工具；inert 确保不拦截 drop。
fn drop_overlay(app: &QraftApp, theme: &Theme) -> El {
    let lang = app.lang;
    let target = app.drag_drop_target.or(app.current_tool);
    let name = target.and_then(crate::catalog::by_id).map_or_else(
        || bi(lang, "当前工具", "current tool"),
        |entry| crate::catalog::name(entry, lang),
    );
    let title = if lang.is_zh() {
        format!("释放以载入 {name}")
    } else {
        format!("Drop to open in {name}")
    };
    let hint = bi(
        lang,
        "文件将打开到对应工具；支持一次拖入多个文件",
        "Files open in the matching tool; multiple files are supported",
    );
    col()
        .key("drop-overlay")
        .inert()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(
            theme
                .background
                .alpha(if theme.light { 0.78 } else { 0.84 }),
        )
        .child(
            col()
                .key("drop-overlay-card")
                .w(420.0)
                .items_center()
                .gap(8.0)
                .px(24.0)
                .py(22.0)
                .radius(14.0)
                .fill(theme.card)
                .border(2.0, theme.primary)
                .box_shadow(theme.overlay_shadow())
                .child(glyph(&catalog::icons::Upload, 28.0, theme.primary))
                .child(rune::text(title).font(ui::title()).color(theme.foreground))
                .child(
                    rune::text(hint.to_string())
                        .font(ui::small())
                        .color(theme.muted_foreground)
                        .max_w(360.0)
                        .wrap(),
                ),
        )
}

/// 根视图。
/// 页面级渲染 panic 边界键：内容区兜底只替换该边界，标题栏与侧栏继续渲染。
pub const PAGE_PANIC_KEY: &str = "page-content";

/// 被 panic 恢复捕获的错误写入数据目录 `panic.log`（debug 同时走 stderr），便于现场定位。
fn log_panic(report: &rune::PanicReport) {
    let line = format!(
        "{} phase={:?} context={} {}",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
        report.phase(),
        report.context().unwrap_or("-"),
        report.details().replace('\n', " | ")
    );
    #[cfg(debug_assertions)]
    eprintln!("qraft panic: {line}");
    let path = crate::prefs::data_dir().join("panic.log");
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        use std::io::Write as _;
        let _ = writeln!(file, "{line}");
    }
}

/// 兜底卡片的重试按钮：页面级清对应边界，窗口级清整窗 panic 状态。
fn panic_retry_button(key: &'static str, theme: &Theme, lang: Lang, page: bool) -> El {
    row()
        .key(key)
        .role("button")
        .label(bi(lang, "重试", "Retry").to_string())
        .focusable(true)
        .press_on_return()
        .h(28.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(theme.primary)
        .hover(theme.primary.alpha(0.88))
        .press(theme.primary.alpha(0.78))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .cursor(rune::Cursor::Pointer)
        .child(
            rune::text(bi(lang, "重试", "Retry"))
                .font(ui::small_medium())
                .color(theme.primary_foreground),
        )
        .on_press(move |_: &mut QraftApp, tx: &mut Tx| {
            if page {
                tx.recover_panic_at(PAGE_PANIC_KEY);
            } else {
                tx.recover_panic();
            }
        })
}

/// 内容区 panic 兜底：外壳（标题栏/侧栏）保持可用，内容区给错误摘要与重试。
pub fn page_panic_fallback(theme: &Theme, lang: Lang, report: &rune::PanicReport) -> El {
    col()
        .key("page-panic-fallback")
        .w_full()
        .h_full()
        .min_h(0.0)
        .items_center()
        .justify_center()
        .padding(24.0)
        .child(
            col()
                .max_w(520.0)
                .items_start()
                .gap(10.0)
                .child(ui::icon_box(
                    &catalog::icons::CircleAlert,
                    36.0,
                    17.0,
                    theme
                        .destructive
                        .alpha(if theme.light { 0.1 } else { 0.16 }),
                    theme.destructive,
                ))
                .child(
                    rune::text(bi(lang, "页面渲染出错", "This page failed to render"))
                        .font(ui::title())
                        .color(theme.foreground),
                )
                .child(
                    rune::text(report.details())
                        .font(ui::small())
                        .color(theme.ink_2)
                        .max_lines(5)
                        .wrap(),
                )
                .child(panic_retry_button("page-panic-retry", theme, lang, true)),
        )
}

/// 整窗 panic 兜底（`recover_panics_with`）：错误摘要 + 重新载入，避免整窗白屏/退出。
pub fn window_panic_fallback(app: &QraftApp, report: &rune::PanicReport, system_dark: bool) -> El {
    let theme = app.theme(system_dark);
    let lang = app.lang;
    col()
        .key("window-panic-fallback")
        .w_full()
        .h_full()
        .items_center()
        .justify_center()
        .padding(24.0)
        .fill(theme.surface(theme.background))
        .child(
            col()
                .max_w(560.0)
                .items_start()
                .gap(10.0)
                .child(ui::icon_box(
                    &catalog::icons::CircleAlert,
                    36.0,
                    17.0,
                    theme
                        .destructive
                        .alpha(if theme.light { 0.1 } else { 0.16 }),
                    theme.destructive,
                ))
                .child(
                    rune::text(bi(
                        lang,
                        "Qraft 遇到内部错误",
                        "Qraft hit an internal error",
                    ))
                    .font(ui::title())
                    .color(theme.foreground),
                )
                .child(
                    rune::text(report.details())
                        .font(ui::small())
                        .color(theme.ink_2)
                        .max_lines(8)
                        .wrap(),
                )
                .child(panic_retry_button(
                    "window-panic-retry",
                    &theme,
                    lang,
                    false,
                )),
        )
}

pub fn view(app: &QraftApp, cx: &mut Cx<QraftApp>) -> El {
    let first_frame = if timing() {
        static FIRST_VIEW: std::sync::atomic::AtomicBool =
            std::sync::atomic::AtomicBool::new(false);
        static VIEW_COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let count = VIEW_COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if count == 0 {
            timing_trace(&format!(
                "rune-start: first frame presented at {:.1} ms",
                elapsed_ms()
            ));
        }
        !FIRST_VIEW.swap(true, std::sync::atomic::Ordering::Relaxed)
    } else {
        false
    };
    let mut stage = std::time::Instant::now();
    let stage_trace = |label: &str, stage: &mut std::time::Instant| {
        if first_frame {
            timing_trace(&format!(
                "rune-start: view {label} {:.2} ms",
                stage.elapsed().as_secs_f64() * 1000.0
            ));
            *stage = std::time::Instant::now();
        }
    };
    let system_dark = cx.system_dark();
    app.reduced_motion.set(cx.is_reduced_motion());
    crate::ui::set_font_weight(&app.prefs.font_weight);
    let scale = app.font_scale();
    if (app.applied_scale.get() - scale).abs() > f32::EPSILON {
        cx.zoom(scale);
        app.applied_scale.set(scale);
    }
    let translucent = cx.window_backdrop().is_active();
    let increased_contrast = cx.system_increased_contrast();
    let system_contrast = cx.system_contrast();
    let mut cache = app.theme_cache.borrow_mut();
    let rebuild = cache.as_ref().is_none_or(|previous| {
        previous.palette != app.palette
            || previous.dark != system_dark
            || previous.accent != app.custom_accent
            || previous.translucent != translucent
            || previous.increased_contrast != increased_contrast
            || previous.contrast != system_contrast
    });
    if rebuild {
        *cache = None;
    }
    let current = cache.get_or_insert_with(|| {
        let mut theme = app.theme(system_dark);
        if let Some(contrast) = system_contrast {
            theme.apply_system_contrast(contrast);
        }
        theme.translucent = translucent;
        ThemeCache {
            palette: app.palette,
            dark: system_dark,
            accent: app.custom_accent,
            translucent,
            increased_contrast,
            contrast: system_contrast,
            kit: theme.kit_accessible(increased_contrast, system_contrast.map(|c| c.highlight)),
            theme,
        }
    });
    // Argus 同口径 2px 环 / 3px 外扩；90% 主题色保证焦点指示与背景对比度 ≥3:1（WCAG 2.4.11）。
    cx.focus_ring(2.0, 3.0, current.theme.ring.alpha(0.9));
    // 悬浮提示：Tauri TooltipContent / GPUI tooltip() 同口径（420px 换行）。
    cx.help_look(crate::ui::help_look(&current.theme));
    let (theme, kit) = (&current.theme, &current.kit);
    // 窗控符号显式跟随当前主题前景色：headless 场景与系统配色切换时也与自绘标题栏一致。
    cx.caption_color(theme.foreground);
    let (width, height) = cx.window_size();
    stage_trace("theme", &mut stage);

    let mut layers: Vec<El> = Vec::new();
    let titlebar = ui::titlebar::render(app, theme, kit, cx, &mut layers);
    stage_trace("titlebar", &mut stage);
    let sidebar_width = app.sidebar_width;
    let sidebar = ui::sidebar::render(app, theme, kit, sidebar_width);
    stage_trace("sidebar", &mut stage);

    let main = match app.page {
        Page::Welcome => ui::welcome::render(app, theme, kit, width),
        Page::Tool => {
            let content_width = if app.popout {
                width
            } else {
                width - sidebar_width
            };
            ui::tool_panel::render(app, theme, kit, content_width, height, cx, &mut layers)
        }
        Page::History => ui::history::render_page(app, theme, kit),
        Page::Extensions => ui::extensions::render_page(app, theme, kit),
    };
    stage_trace("page", &mut stage);

    // 页面切换：250ms 淡入 + 24px 位移（WinUI 页面转场，GPUI 同口径）。
    let page_key = match app.page {
        Page::Welcome => "page-welcome".to_string(),
        Page::Tool => format!("page-tool-{}", app.current_tool.unwrap_or("")),
        Page::History => "page-history".to_string(),
        Page::Extensions => "page-extensions".to_string(),
    };
    let page = col()
        .key(page_key)
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .w_full()
        .transition(rune::Transition::offset(24.0, 0.0).combined(rune::Transition::opacity()))
        .transition_motion(
            rune::Curve::tween(0.25, rune::Easing::cubic(0.23, 1.0, 0.32, 1.0)),
            rune::Curve::tween(0.167, rune::Easing::EASE_OUT),
        )
        .child(rune::panic_boundary(
            PAGE_PANIC_KEY,
            (
                app.page as u8,
                app.current_tool.unwrap_or(""),
                app.lang.is_zh(),
                app.palette.as_str(),
            ),
            || main,
            |report| page_panic_fallback(theme, app.lang, report),
        ));

    // 剪贴板建议条只在内容列上方，不横跨侧栏（对齐 GPUI RegionKind::Content）。
    let main = if app.clipboard_detections.is_empty() {
        page
    } else {
        col()
            .grow(1.0)
            .min_h(0.0)
            .min_w(0.0)
            .w_full()
            .child(clipboard_bar(app, theme))
            .child(page)
    };

    let body = if app.popout {
        rune::row()
            .key("app-body")
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .child(main)
    } else {
        rune::row()
            .key("app-body")
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .child(sidebar)
            .child(main)
    };

    let base = col()
        .key("app-root")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(theme.surface(theme.background))
        .child(titlebar)
        .child(body)
        .on_window_focus(|app: &mut QraftApp, focused, tx| {
            if focused && app.prefs.smart_detection {
                tx.read_clipboard(|app: &mut QraftApp, content, _tx| {
                    let text = content.text().to_string();
                    let detections = crate::logic::clipboard_detect::detect(&text);
                    if detections.is_empty() {
                        app.clipboard_detections.clear();
                        app.clipboard_text.clear();
                    } else {
                        app.clipboard_detections = detections;
                        app.clipboard_text = text;
                    }
                });
            }
        })
        .on_drop_hover_within(|app: &mut QraftApp, over, tx| {
            let target = over.then(|| {
                tx.drag_paths().and_then(|paths| paths.first()).map_or_else(
                    || app.drop_target_tool(None),
                    |path| app.drop_target_tool(Some(path)),
                )
            });
            app.drag_drop_target = target;
            if app.drag_files_over != over {
                app.drag_files_over = over;
                tx.animated();
            }
        })
        .on_drop_files(|app: &mut QraftApp, files, _tx| {
            app.drag_files_over = false;
            app.drag_drop_target = None;
            if files.is_empty() {
                return;
            }
            if app.current_tool == Some("markdown_editor")
                && files
                    .iter()
                    .all(|path| crate::tools::documents::is_markdown_image_path(path))
            {
                let mut inserted = 0_usize;
                for path in files {
                    if crate::tools::documents::insert_markdown_image_file(app, path) {
                        inserted += 1;
                    }
                }
                if inserted > 0 {
                    let lang = app.lang;
                    app.notify_info(
                        bi(lang, "已插入图片", "Images inserted").to_string(),
                        format!("{inserted}"),
                    );
                    crate::tools::documents::persist_markdown_workspace(app);
                    return;
                }
            }
            if let Some(tool_id) = app.current_tool
                && crate::tools::fields::file_picker(tool_id).is_some()
            {
                if files.len() > 1 && crate::tools::batch::is_batch_tool(tool_id) {
                    crate::tools::batch::set_paths(app, tool_id, files.to_vec());
                } else {
                    for path in files {
                        app.set_file(tool_id, path.clone());
                    }
                }
            } else {
                for path in files {
                    let tool_id = app.drop_target_tool(Some(path));
                    app.open_tool(tool_id);
                    app.set_file(tool_id, path.clone());
                }
            }
        });

    let mut overlays = layers;
    if app.drag_files_over {
        overlays.push(drop_overlay(app, theme));
    }
    if let Some(overlay) = app.overlay {
        let element = match overlay {
            Overlay::Settings => ui::settings::render(app, theme, kit, cx, &mut overlays),
            Overlay::About => ui::about::render(app, theme, kit, cx),
            Overlay::Palette => ui::palette::render(app, theme, kit, cx),
            Overlay::Search => ui::search::render(app, theme, kit, cx),
        };
        overlays.push(element);
    }
    if let Some(modal) = ui::update_modal::render(app, theme, kit, app.lang, cx) {
        overlays.push(modal);
    }
    if let Some(modal) = ui::editor_close::render(app, theme, kit, app.lang) {
        overlays.push(modal);
    }
    if let Some(modal) = ui::editor_history::render(app, theme, kit, app.lang) {
        overlays.push(modal);
    }
    if let Some(modal) = ui::tree_dialog::render(app, theme, kit, app.lang) {
        overlays.push(modal);
    }
    if let Some((tool_id, press)) = app.sidebar_menu
        && let Some(entry) = catalog::by_id(tool_id)
    {
        let favorite = app.prefs.is_favorite(tool_id);
        let index = app.prefs.favorites.iter().position(|id| id == tool_id);
        let count = app.prefs.favorites.len();
        let menu = rune_kit::context_menu("sidebar-tool-menu", rune::el(), Some(press))
            .label(catalog::name(entry, app.lang).to_string())
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "在新窗口打开", "Open in new window"))
                    .key("sidebar-popout")
                    .on_select(move |app: &mut QraftApp| {
                        app.sidebar_menu = None;
                        app.open_popout(tool_id);
                    }),
            )
            .separator()
            .item(
                rune_kit::MenuItem::new(bi(
                    app.lang,
                    if favorite { "取消收藏" } else { "收藏" },
                    if favorite { "Unfavorite" } else { "Favorite" },
                ))
                .key("sidebar-favorite")
                .on_select(move |app: &mut QraftApp| {
                    app.toggle_favorite(tool_id);
                    app.sidebar_menu = None;
                }),
            )
            .separator()
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "上移", "Move up"))
                    .key("sidebar-move-up")
                    .disabled(index.is_none_or(|index| index == 0))
                    .on_select(move |app: &mut QraftApp| {
                        app.prefs.move_favorite(tool_id, -1);
                        app.prefs.save();
                        app.sidebar_menu = None;
                    }),
            )
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "下移", "Move down"))
                    .key("sidebar-move-down")
                    .disabled(index.is_none_or(|index| index + 1 >= count))
                    .on_select(move |app: &mut QraftApp| {
                        app.prefs.move_favorite(tool_id, 1);
                        app.prefs.save();
                        app.sidebar_menu = None;
                    }),
            )
            .on_close(|app: &mut QraftApp| app.sidebar_menu = None);
        let trigger = menu.build(kit, &mut overlays);
        overlays.push(trigger);
    }
    if let Some((path, is_dir, press)) = app.editor_tree_menu.clone() {
        let is_root = app.editor.tree.roots().iter().any(|root| root == &path);
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let new_file_parent = path.clone();
        let new_folder_parent = path.clone();
        let rename_path = path.clone();
        let delete_path = path.clone();
        let copy_path = path.clone();
        let reveal_path = path.clone();
        let menu = rune_kit::context_menu("editor-tree-menu", rune::el(), Some(press))
            .label(name)
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "新建文件", "New file"))
                    .key("tree-new-file")
                    .disabled(!is_dir)
                    .on_select_tx(move |app: &mut QraftApp, tx| {
                        app.editor_tree_menu = None;
                        crate::tools::editor::begin_create(app, new_file_parent.clone(), false, tx);
                    }),
            )
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "新建文件夹", "New folder"))
                    .key("tree-new-folder")
                    .disabled(!is_dir)
                    .on_select_tx(move |app: &mut QraftApp, tx| {
                        app.editor_tree_menu = None;
                        crate::tools::editor::begin_create(
                            app,
                            new_folder_parent.clone(),
                            true,
                            tx,
                        );
                    }),
            )
            .separator()
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "重命名", "Rename"))
                    .key("tree-rename")
                    .on_select_tx(move |app: &mut QraftApp, tx| {
                        app.editor_tree_menu = None;
                        crate::tools::editor::begin_rename(app, rename_path.clone(), tx);
                    }),
            )
            .separator()
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "复制路径", "Copy path"))
                    .key("tree-copy-path")
                    .on_select_tx(move |app: &mut QraftApp, tx| {
                        app.editor_tree_menu = None;
                        let text = copy_path.to_string_lossy().into_owned();
                        app.copy_with_toast(tx, &text, bi(app.lang, "路径已复制", "Path copied"));
                    }),
            )
            .item(
                rune_kit::MenuItem::new(bi(
                    app.lang,
                    "在资源管理器中显示",
                    "Reveal in file manager",
                ))
                .key("tree-reveal")
                .on_select_tx(move |app: &mut QraftApp, tx| {
                    app.editor_tree_menu = None;
                    if let Err(error) = tx.reveal_path(&reveal_path) {
                        app.notify_error(
                            bi(app.lang, "无法打开文件管理器", "Cannot open file manager")
                                .to_string(),
                            error.to_string(),
                        );
                    }
                }),
            )
            .separator()
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "删除", "Delete"))
                    .key("tree-delete")
                    .danger(true)
                    .disabled(is_root)
                    .on_select(move |app: &mut QraftApp| {
                        app.editor_tree_menu = None;
                        crate::tools::editor::request_delete(app, delete_path.clone(), is_dir);
                    }),
            );
        let menu = if is_root {
            menu.separator().item(
                rune_kit::MenuItem::new(bi(app.lang, "关闭文件夹", "Close folder"))
                    .key("tree-close-root")
                    .on_select(move |app: &mut QraftApp| {
                        app.editor_tree_menu = None;
                        crate::tools::editor::close_root(app, &path);
                    }),
            )
        } else {
            menu
        };
        let menu = menu.on_close(|app: &mut QraftApp| app.editor_tree_menu = None);
        let trigger = menu.build(kit, &mut overlays);
        overlays.push(trigger);
    }
    if let Some((tab_id, press)) = app.tab_menu
        && let Some(tab) = app.editor.tabs.iter().find(|tab| tab.id == tab_id)
    {
        let pinned = tab.pinned;
        let name = tab.name.clone();
        let tab_path = tab.path.clone();
        let has_path = tab_path.is_some();
        let close_id = tab_id;
        let others_id = tab_id;
        let right_id = tab_id;
        let pin_id = tab_id;
        let save_id = tab_id;
        let copy_path = tab_path.clone();
        let reveal_path = tab_path;
        let history_id = tab_id;
        let compare_selected = app.editor.compare_selection == Some(tab_id);
        let compare_pair = app
            .editor
            .compare_selection
            .filter(|id| *id != tab_id)
            .and_then(|id| {
                app.editor
                    .tabs
                    .iter()
                    .find(|tab| tab.id == id)
                    .map(|tab| (id, tab.name.clone()))
            });
        let mut menu = rune_kit::context_menu("editor-tab-menu", rune::el(), Some(press))
            .label(name)
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "关闭", "Close"))
                    .key("tab-close")
                    .danger(true)
                    .on_select(move |app: &mut QraftApp| {
                        app.tab_menu = None;
                        if let Some(index) = app.editor.tabs.iter().position(|t| t.id == close_id) {
                            crate::tools::editor::request_close(app, index);
                        }
                    }),
            )
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "关闭其他", "Close others"))
                    .key("tab-close-others")
                    .danger(true)
                    .on_select(move |app: &mut QraftApp| {
                        app.tab_menu = None;
                        if let Some(index) = app.editor.tabs.iter().position(|t| t.id == others_id)
                        {
                            crate::tools::editor::close_others(app, index);
                        }
                    }),
            )
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "关闭右侧", "Close to the right"))
                    .key("tab-close-right")
                    .danger(true)
                    .on_select(move |app: &mut QraftApp| {
                        app.tab_menu = None;
                        if let Some(index) = app.editor.tabs.iter().position(|t| t.id == right_id) {
                            crate::tools::editor::close_right(app, index);
                        }
                    }),
            )
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "关闭已保存", "Close saved"))
                    .key("tab-close-saved")
                    .danger(true)
                    .on_select(|app: &mut QraftApp| {
                        app.tab_menu = None;
                        crate::tools::editor::close_saved(app);
                    }),
            )
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "全部关闭", "Close all"))
                    .key("tab-close-all")
                    .danger(true)
                    .on_select(|app: &mut QraftApp| {
                        app.tab_menu = None;
                        crate::tools::editor::close_all_editors(app);
                    }),
            )
            .separator()
            .item(
                rune_kit::MenuItem::new(bi(
                    app.lang,
                    if pinned { "取消固定" } else { "固定" },
                    if pinned { "Unpin" } else { "Pin" },
                ))
                .key("tab-pin")
                .checked(pinned)
                .on_select(move |app: &mut QraftApp| {
                    app.tab_menu = None;
                    if let Some(index) = app.editor.tabs.iter().position(|t| t.id == pin_id) {
                        crate::tools::editor::toggle_pin(app, index);
                    }
                }),
            )
            .separator()
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "保存", "Save"))
                    .key("tab-save")
                    .disabled(!has_path)
                    .on_select_tx(move |app: &mut QraftApp, tx| {
                        app.tab_menu = None;
                        crate::tools::editor::save_tab(app, tx, save_id);
                    }),
            )
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "历史版本", "File history"))
                    .key("tab-history")
                    .disabled(!has_path)
                    .on_select(move |app: &mut QraftApp| {
                        app.tab_menu = None;
                        crate::tools::editor::open_history(app, history_id);
                    }),
            )
            .item(
                rune_kit::MenuItem::new(bi(
                    app.lang,
                    if compare_selected {
                        "取消对比基准"
                    } else {
                        "设为对比基准"
                    },
                    if compare_selected {
                        "Clear compare base"
                    } else {
                        "Set as compare base"
                    },
                ))
                .key("tab-compare-base")
                .checked(compare_selected)
                .on_select(move |app: &mut QraftApp| {
                    app.tab_menu = None;
                    crate::tools::editor::toggle_compare_selection(app, tab_id);
                }),
            );
        if let Some((_, left_name)) = compare_pair {
            menu = menu.item(
                rune_kit::MenuItem::new(format!(
                    "{} {left_name}",
                    bi(app.lang, "与基准对比", "Compare with")
                ))
                .key("tab-compare-with")
                .on_select(move |app: &mut QraftApp| {
                    app.tab_menu = None;
                    crate::tools::editor::compare_with_selected(app, tab_id);
                }),
            );
        }
        let menu = menu
            .separator()
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "复制路径", "Copy path"))
                    .key("tab-copy-path")
                    .disabled(!has_path)
                    .on_select_tx(move |app: &mut QraftApp, tx| {
                        app.tab_menu = None;
                        if let Some(path) = &copy_path {
                            let text = path.to_string_lossy().into_owned();
                            app.copy_with_toast(
                                tx,
                                &text,
                                bi(app.lang, "路径已复制", "Path copied"),
                            );
                        }
                    }),
            )
            .item(
                rune_kit::MenuItem::new(bi(
                    app.lang,
                    "在资源管理器中显示",
                    "Reveal in file manager",
                ))
                .key("tab-reveal")
                .disabled(!has_path)
                .on_select_tx(move |app: &mut QraftApp, tx| {
                    app.tab_menu = None;
                    if let Some(path) = &reveal_path
                        && let Err(error) = tx.reveal_path(path)
                    {
                        app.notify_error(
                            bi(app.lang, "无法打开文件管理器", "Cannot open file manager")
                                .to_string(),
                            error.to_string(),
                        );
                    }
                }),
            )
            .on_close(|app: &mut QraftApp| app.tab_menu = None);
        let trigger = menu.build(kit, &mut overlays);
        overlays.push(trigger);
    }
    if let Some((timestamp, press)) = app.history_menu
        && let Some(record) = app
            .history_rows
            .iter()
            .find(|row| row.timestamp == timestamp)
    {
        let tool_id = record.tool_id.clone();
        let tool_name = catalog::by_id(&tool_id).map_or_else(
            || tool_id.clone(),
            |entry| catalog::name(entry, app.lang).to_string(),
        );
        let input_summary = record.input_summary.clone();
        let output_summary = record.output_summary.clone();
        let can_open = catalog::by_id(&tool_id).is_some();
        let mut menu = rune_kit::context_menu("history-item-menu", rune::el(), Some(press))
            .label(tool_name)
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "复制输入", "Copy input"))
                    .key("history-copy-input")
                    .disabled(input_summary.is_empty())
                    .on_select_tx(move |app: &mut QraftApp, tx: &mut Tx| {
                        app.history_menu = None;
                        app.copy_with_toast(tx, &input_summary, bi(app.lang, "输入", "Input"));
                    }),
            )
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "复制输出", "Copy output"))
                    .key("history-copy-output")
                    .disabled(output_summary.is_empty())
                    .on_select_tx(move |app: &mut QraftApp, tx: &mut Tx| {
                        app.history_menu = None;
                        app.copy_with_toast(tx, &output_summary, bi(app.lang, "输出", "Output"));
                    }),
            );
        if can_open {
            menu = menu.separator().item(
                rune_kit::MenuItem::new(bi(app.lang, "打开工具", "Open tool"))
                    .key("history-open-tool")
                    .on_select(move |app: &mut QraftApp| {
                        app.history_menu = None;
                        if let Some(entry) = catalog::by_id(&tool_id) {
                            app.open_tool(entry.id);
                        }
                    }),
            );
        }
        let menu = menu.on_close(|app: &mut QraftApp| app.history_menu = None);
        let trigger = menu.build(kit, &mut overlays);
        overlays.push(trigger);
    }
    if let Some((index, press)) = app.json_tab_menu
        && let Some(tool_id) = app.current_tool
        && let Some(state) = app.tools.get(tool_id)
        && let Some(doc) = state.docs.get(index)
    {
        let title = doc.title.clone();
        let pinned = doc.pinned;
        let display = if pinned {
            format!("★ {title}")
        } else {
            title
        };
        let menu = rune_kit::context_menu("json-tab-menu", rune::el(), Some(press))
            .label(display)
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "激活", "Activate"))
                    .key("json-tab-activate")
                    .on_select(move |app: &mut QraftApp| {
                        app.json_tab_menu = None;
                        if let Some(tool_id) = app.current_tool {
                            app.tool_state(tool_id).switch_doc(index);
                        }
                    }),
            )
            .item(
                rune_kit::MenuItem::new(bi(
                    app.lang,
                    if pinned { "取消固定" } else { "固定" },
                    if pinned { "Unpin" } else { "Pin" },
                ))
                .key("json-tab-pin")
                .checked(pinned)
                .on_select(move |app: &mut QraftApp| {
                    app.json_tab_menu = None;
                    if let Some(tool_id) = app.current_tool {
                        app.tool_state(tool_id).toggle_doc_pin(index);
                    }
                }),
            )
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "重命名", "Rename"))
                    .key("json-tab-rename")
                    .on_select(move |app: &mut QraftApp| {
                        app.json_tab_menu = None;
                        if let Some(tool_id) = app.current_tool {
                            app.tool_state(tool_id).start_doc_rename(index);
                        }
                    }),
            )
            .separator()
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "关闭", "Close"))
                    .key("json-tab-close-menu")
                    .danger(true)
                    .on_select(move |app: &mut QraftApp| {
                        app.json_tab_menu = None;
                        if let Some(tool_id) = app.current_tool {
                            app.tool_state(tool_id).request_close_doc(index);
                        }
                    }),
            )
            .on_close(|app: &mut QraftApp| app.json_tab_menu = None);
        let trigger = menu.build(kit, &mut overlays);
        overlays.push(trigger);
    }
    if let Some((index, press)) = app.markdown_tab_menu
        && let Some(state) = app.tools.get("markdown_editor")
        && let Some(tab) = state.markdown_tabs.get(index)
    {
        let tab_id = tab.id;
        let title = crate::tools::documents::markdown_tab_display_title(state, index);
        let pinned = tab.pinned;
        let menu = rune_kit::context_menu("markdown-tab-menu", rune::el(), Some(press))
            .label(title)
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "激活", "Activate"))
                    .key("markdown-tab-activate")
                    .on_select(move |app: &mut QraftApp| {
                        app.markdown_tab_menu = None;
                        if let Some(index) = app.tools.get("markdown_editor").and_then(|state| {
                            state.markdown_tabs.iter().position(|tab| tab.id == tab_id)
                        }) {
                            crate::tools::documents::switch_markdown_tab(app, index);
                        }
                    }),
            )
            .item(
                rune_kit::MenuItem::new(bi(
                    app.lang,
                    if pinned { "取消固定" } else { "固定" },
                    if pinned { "Unpin" } else { "Pin" },
                ))
                .key("markdown-tab-pin")
                .checked(pinned)
                .on_select(move |app: &mut QraftApp| {
                    app.markdown_tab_menu = None;
                    if let Some(index) = app.tools.get("markdown_editor").and_then(|state| {
                        state.markdown_tabs.iter().position(|tab| tab.id == tab_id)
                    }) {
                        crate::tools::documents::toggle_markdown_pin(app, index);
                    }
                }),
            )
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "重命名", "Rename"))
                    .key("markdown-tab-rename")
                    .on_select(move |app: &mut QraftApp| {
                        app.markdown_tab_menu = None;
                        if let Some(index) = app.tools.get("markdown_editor").and_then(|state| {
                            state.markdown_tabs.iter().position(|tab| tab.id == tab_id)
                        }) {
                            crate::tools::documents::start_markdown_rename(app, index);
                        }
                    }),
            )
            .separator()
            .item(
                rune_kit::MenuItem::new(bi(app.lang, "关闭", "Close"))
                    .key("markdown-tab-close-menu")
                    .danger(true)
                    .on_select(move |app: &mut QraftApp| {
                        app.markdown_tab_menu = None;
                        if let Some(index) = app.tools.get("markdown_editor").and_then(|state| {
                            state.markdown_tabs.iter().position(|tab| tab.id == tab_id)
                        }) {
                            crate::tools::documents::request_close_markdown_tab(app, index);
                        }
                    }),
            )
            .on_close(|app: &mut QraftApp| app.markdown_tab_menu = None);
        let trigger = menu.build(kit, &mut overlays);
        overlays.push(trigger);
    }
    overlays.push(ui::toast::render(app, theme, kit));
    if let Some(preview) = &app.markdown_image {
        let natural = preview
            .image
            .intrinsic_size()
            .or_else(|| preview.image.size().map(|[w, h]| [w as f32, h as f32]))
            .unwrap_or([640.0, 400.0]);
        let lightbox = rune_kit::Preview::new(
            |app: &mut QraftApp| &mut app.image_zoom,
            natural,
            rune::el().pixels_fit(preview.image.pixels(), rune::SurfaceFit::Fit),
        )
        .label(preview.title.clone())
        .labels(
            bi(app.lang, "缩小", "Zoom out").to_string(),
            bi(app.lang, "适应窗口", "Fit").to_string(),
            bi(app.lang, "放大", "Zoom in").to_string(),
            bi(app.lang, "关闭", "Close").to_string(),
        )
        .on_close(|app: &mut QraftApp, _tx| {
            app.markdown_image = None;
        })
        .build(
            &app.image_zoom,
            kit,
            [width, height],
            app.reduced_motion.get(),
        );
        overlays.push(lightbox);
    }

    // 悬停节拍统一为 Argus 规格（进入 167ms 减速、离开 100ms 减速）；元素自带的
    // hover_motion 优先，其余 hover 站点与 rune-kit 控件继承这里。
    rune_kit::root(
        base.hover_motion_within(
            Curve::tween(0.167, Easing::EASE_OUT),
            Curve::tween(0.1, Easing::EASE_OUT),
        ),
        overlays,
    )
}

/// 主窗口入口所需的最小 spec 场景（无头截图用）。
type Scene = (&'static str, fn(&mut QraftApp));

/// 无头 PDF 场景同步打开样例：异步加载会在场景写入页签状态之后才恢复标签快照，
/// 把 `pdf_side_tab` 等场景设置覆盖回默认值。
fn load_pdf_scene(app: &mut QraftApp) {
    app.open_tool("pdf_editor");
    let Ok(path) = std::env::var("QRAFT_RUNE_PDF_SAMPLE") else {
        return;
    };
    let path = std::path::PathBuf::from(path);
    let Ok(bytes) = std::fs::read(&path) else {
        return;
    };
    let title = path.file_name().map_or_else(
        || "document.pdf".to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let _ = crate::tools::documents::open_pdf_bytes(app, title, Some(path), bytes);
}

/// 无头 Markdown 场景：重置为单标签文档，避免受本机持久化工作区影响。
fn markdown_scene(app: &mut QraftApp, source: Option<&str>) {
    app.open_tool("markdown_editor");
    let lang = app.lang;
    let text = source.map_or_else(
        || crate::tools::documents::markdown_sample(lang).to_string(),
        str::to_string,
    );
    let title = crate::tools::documents::derive_markdown_title(&text)
        .unwrap_or_else(|| "untitled.md".to_string());
    let state = app.tool_state("markdown_editor");
    state.markdown_tabs = vec![crate::tools::documents::MarkdownTab {
        id: 1,
        title,
        auto_title: Some("md-1".to_string()),
        pinned: false,
        path: None,
        text: TextEdit::new(text.clone()),
        saved_text: text.clone(),
        saved_mtime: None,
        encoding: "utf-8".to_string(),
    }];
    state.markdown_active_tab = 0;
    state.markdown_next_id = 2;
    state.input = TextEdit::new(text.clone());
    state.saved_text = text;
    state.file = None;
    state.error = None;
    state.status = None;
    state.markdown_close_confirm = None;
    state.markdown_rename = None;
    state.markdown_outline_open = true;
    state.markdown_outline_list_open = true;
    state.markdown_active_outline = None;
    state.markdown_view_mode = crate::tools::documents::MarkdownViewMode::Split;
    state.markdown_theme = crate::tools::documents::MarkdownTheme::Qraft;
    state.markdown_find = crate::tools::editor::FindOptions::default();
    state.markdown_external.clear();
    state.markdown_conflict = None;
    state.markdown_mtime_checked = None;
}

pub const SCENES: &[Scene] = &[
    ("welcome", |app| {
        app.page = Page::Welcome;
    }),
    ("light", |app| {
        app.palette = PaletteId::Daylight;
    }),
    ("dark", |app| {
        app.palette = PaletteId::Obsidian;
    }),
    ("base64", |app| app.open_tool("base64_codec")),
    ("json", |app| app.open_tool("json_formatter")),
    ("image", |app| app.open_tool("image_metadata")),
    ("large", |app| {
        app.prefs.font_scale = "large".to_string();
    }),
    ("color", |app| {
        app.open_tool("color_converter");
        let state = app.tool_state("color_converter");
        state.input = TextEdit::new("#3b82f6");
    }),
    ("qr", |app| {
        app.open_tool("qrcode_tool");
        let state = app.tool_state("qrcode_tool");
        state.set_value("mode", serde_json::json!("generate"));
        state.input = TextEdit::new("https://qraft.dev");
    }),
    ("qr-scan", |app| {
        app.open_tool("qrcode_tool");
        app.tool_state("qrcode_tool")
            .set_value("mode", serde_json::json!("scan"));
    }),
    ("base64-file", |app| {
        app.open_tool("base64_codec");
        app.tool_state("base64_codec")
            .set_value("mode", serde_json::json!("file"));
    }),
    ("markdown", |app| {
        let source = "# Qraft Markdown\n\n**粗体**、*斜体*、`行内代码` 与 [链接](https://qraft.dev)。\n\n- 任务一\n- 任务二\n\n| 名称 | 值 |\n| --- | --- |\n| 主题 | 7 套 |\n\n```rust\nfn main() {\n    println!(\"hello\");\n}\n```\n";
        markdown_scene(app, Some(source));
    }),
    ("markdown-image", |app| {
        let source = "# 图片预览\n\n本地图片在预览中直接渲染，点击可打开灯箱缩放/平移（Esc 关闭）。\n\n![Qraft 示例图](demo.png)\n\n- 支持相对/绝对本地路径与 file://\n- 远程图片默认不联网，仅显示 alt 文本\n\n| 能力 | 状态 |\n| --- | --- |\n| 本地图片 | 已支持 |\n| 灯箱缩放 | 已支持 |\n";
        markdown_scene(app, Some(source));
        let root = std::env::temp_dir().join("qraft-rune-markdown-image-demo");
        let _ = std::fs::create_dir_all(&root);
        let png_path = root.join("demo.png");
        let mut img = image::RgbaImage::new(320, 150);
        for (x, y, px) in img.enumerate_pixels_mut() {
            let wave = x * 255 / 320;
            let shade = 40 + (y * 80 / 150);
            *px = image::Rgba([wave as u8, (120 + shade / 2) as u8, 235, 255]);
        }
        let _ = img.save(&png_path);
        let md_path = root.join("demo.md");
        let state = app.tool_state("markdown_editor");
        state.markdown_tabs[0].path = Some(md_path.clone());
        state.file = Some(md_path);
        state.markdown_view_mode = crate::tools::documents::MarkdownViewMode::Preview;
    }),
    ("markdown-rich", |app| {
        let source = "# Mermaid + KaTeX\n\n```mermaid\ngraph TD\n  A[输入] --> B{校验}\n  B -->|通过| C[输出]\n  B -->|失败| D[报错]\n```\n\n$$\nE = mc^2\n$$\n";
        markdown_scene(app, Some(source));
    }),
    ("markdown-html", |app| {
        let source = "# Inline HTML

A <b>bold</b> and <i>italic</i> word, a <a href=\"https://qraft.dev\">link</a>,<br>and <code>inline code</code>.

<ul><li>first</li><li>second <strong>strong</strong></li></ul>

<script>alert(1)</script>
";
        markdown_scene(app, Some(source));
    }),
    ("markdown-math", |app| {
        let source =
            "# KaTeX\n\nHello $x^2$ world. Display:\n\n$$\n\\int_0^1 x^2 dx = \\frac{1}{3}\n$$\n";
        markdown_scene(app, Some(source));
    }),
    ("markdown-tabs", |app| {
        markdown_scene(app, None);
        let (first, title) = {
            let state = app.tool_state("markdown_editor");
            (state.input.text.clone(), "Qraft Markdown".to_string())
        };
        let second = "# 发布说明\n\n## 新功能\n\n- Markdown 多文档标签\n- 大纲导航与预览主题\n- 富文本与 HTML 源码复制\n";
        let state = app.tool_state("markdown_editor");
        state.markdown_tabs = vec![
            crate::tools::documents::MarkdownTab {
                id: 1,
                title,
                auto_title: Some("md-1".to_string()),
                pinned: true,
                path: None,
                text: TextEdit::new(first.clone()),
                saved_text: first,
                saved_mtime: None,
                encoding: "utf-8".to_string(),
            },
            crate::tools::documents::MarkdownTab {
                id: 2,
                title: "发布说明.md".to_string(),
                auto_title: None,
                pinned: false,
                path: Some(std::path::PathBuf::from("docs/发布说明.md")),
                text: TextEdit::new(second),
                saved_text: second.to_string(),
                saved_mtime: None,
                encoding: "utf-8".to_string(),
            },
        ];
        state.markdown_active_tab = 0;
        state.markdown_next_id = 3;
        state.markdown_theme = crate::tools::documents::MarkdownTheme::Github;
    }),
    ("markdown-preview", |app| {
        markdown_scene(app, None);
        let state = app.tool_state("markdown_editor");
        state.markdown_view_mode = crate::tools::documents::MarkdownViewMode::Preview;
        state.markdown_theme = crate::tools::documents::MarkdownTheme::Night;
        state.markdown_outline_open = false;
    }),
    ("markdown-wysiwyg", |app| {
        let source = "# Qraft Rich Editor\n\n所见即所得的基础块：**粗体**、*斜体*、`行内代码` 与 [链接](https://qraft.dev)。\n\n> 引用块保留段落语义\n\n- 列表一\n- 列表二\n\n```rust\nfn main() {\n    println!(\"rich\");\n}\n```\n\n---\n\n编辑后自动同步回 Markdown 源码。\n";
        markdown_scene(app, Some(source));
        crate::tools::documents::set_markdown_view_mode(
            app,
            crate::tools::documents::MarkdownViewMode::Rich,
        );
    }),
    ("markdown-task", |app| {
        let source = "---\ntitle: Qraft 任务清单\nauthor: Qraft\n---\n\n# 发布检查\n\n> [!NOTE]\n> 任务框可直接在预览中勾选并写回源码。\n\n> [!WARNING]\n> 表格、公式与图片仍请使用源码/分屏。\n\n- [ ] 校验 install 包\n- [x] 更新四壳评分\n  - [ ] 补充截图矩阵\n\n## 结论\n\n全部完成后写入验收记录。\n";
        markdown_scene(app, Some(source));
        let state = app.tool_state("markdown_editor");
        state.markdown_view_mode = crate::tools::documents::MarkdownViewMode::Preview;
        state.markdown_outline_open = true;
    }),
    ("markdown-find", |app| {
        let source = "# Markdown 查找替换\n\nalpha beta alpha gamma\n\n- alpha task\n- delta alpha\n\n`alpha` 在行内代码中同样命中。\n";
        markdown_scene(app, Some(source));
        {
            let state = app.tool_state("markdown_editor");
            state.markdown_find.open = true;
            state.markdown_find.query = TextEdit::new("alpha");
            state.markdown_find.replace = TextEdit::new("omega");
            state.markdown_find.show_replace = true;
        }
        crate::tools::documents::markdown_find_step(app, true);
    }),
    ("markdown-external", |app| {
        let source = "# 外部修改演示\n\n文件已在磁盘上被其他程序改写，可选择重新载入或保留本地内容。\n\n- 本地草稿仍保留\n- 磁盘版本未被覆盖\n";
        markdown_scene(app, Some(source));
        let root = std::env::temp_dir().join("qraft-rune-markdown-external-demo");
        let _ = std::fs::create_dir_all(&root);
        let path = root.join("external.md");
        let _ = std::fs::write(&path, source);
        let state = app.tool_state("markdown_editor");
        state.markdown_tabs[0].path = Some(path.clone());
        state.file = Some(path);
        state.markdown_external.insert(1);
    }),
    ("markdown-conflict", |app| {
        let source = "# 保存冲突演示\n\n本地草稿与磁盘版本不一致，保存前需要选择覆盖、重新载入或取消。\n\n- 磁盘快照保持不变\n- 覆盖保存会写入当前草稿\n";
        markdown_scene(app, Some(source));
        let root = std::env::temp_dir().join("qraft-rune-markdown-conflict-demo");
        let _ = std::fs::create_dir_all(&root);
        let path = root.join("conflict.md");
        let _ = std::fs::write(&path, "# 磁盘版本\n");
        let state = app.tool_state("markdown_editor");
        state.markdown_tabs[0].path = Some(path.clone());
        state.file = Some(path);
        state.markdown_conflict = Some(1);
    }),
    ("editor-language", |app| {
        app.open_tool("text_editor");
        let text =
            "fn format_json() {}\nfn format_text() {}\nfn main() {\n    let alpha = 1;\n    format";
        {
            let state = app.tool_state("text_editor");
            state.input = TextEdit::new(text);
            state.input.set_selection(text.len(), text.len());
            state.input.focused = true;
        }
        if let Some(tab) = app.editor.tabs.first_mut() {
            tab.text = text.to_string();
            tab.language = Some("rust".to_string());
        }
        let _ = crate::tools::editor::open_completion(app);
    }),
    ("editor-completion", |app| {
        app.open_tool("text_editor");
        let text = "let alphabet = 1;\nlet alpha = 2;\nlet alpine = 3;\nal";
        {
            let state = app.tool_state("text_editor");
            state.input = TextEdit::new(text);
            state.input.set_selection(text.len(), text.len());
            state.input.focused = true;
            if let Some(tab) = app.editor.tabs.first_mut() {
                tab.text = text.to_string();
            }
        }
        let _ = crate::tools::editor::open_completion(app);
    }),
    ("pdf", |app| {
        load_pdf_scene(app);
    }),
    ("pdf-continuous", |app| {
        load_pdf_scene(app);
        app.tool_state("pdf_editor").pdf_continuous = true;
    }),
    ("pdf-form", |app| {
        load_pdf_scene(app);
        app.tool_state("pdf_editor").pdf_side_tab = 1;
    }),
    ("pdf-mark", |app| {
        load_pdf_scene(app);
        app.tool_state("pdf_editor").pdf_side_tab = 2;
        app.tool_state("pdf_editor").pdf_overlay_text = TextEdit::new("Reviewed");
        crate::tools::documents::add_pdf_overlay(
            app,
            crate::logic::pdf_overlay::OverlayKind::Highlight,
            0.12,
            0.16,
            0.4,
            0.05,
        );
        crate::tools::documents::add_pdf_overlay(
            app,
            crate::logic::pdf_overlay::OverlayKind::Text,
            0.12,
            0.24,
            0.3,
            0.05,
        );
    }),
    ("image-batch", |app| {
        app.open_tool("image_converter");
        crate::tools::batch::set_paths(
            app,
            "image_converter",
            vec![
                std::path::PathBuf::from("sample-photo.png"),
                std::path::PathBuf::from("screenshot.webp"),
                std::path::PathBuf::from("diagram.jpg"),
            ],
        );
    }),
    ("office", |app| {
        app.open_tool("office_editor");
        if let Ok(path) = std::env::var("QRAFT_RUNE_OFFICE_SAMPLE") {
            app.set_file("office_editor", std::path::PathBuf::from(path));
        }
    }),
    ("office-word", |app| {
        use crate::logic::office::{OfficeDoc, WordBlock, WordDoc};
        use crate::logic::office_layout::{
            Alignment, LayoutBlock, LayoutCell, LayoutParagraph, OfficeLayout, Run, RunStyle,
            WordLayout,
        };
        app.open_tool("office_editor");
        let doc = OfficeDoc::Word(WordDoc {
            blocks: vec![
                WordBlock::Heading {
                    level: 1,
                    text: "Qraft 版式还原".to_string(),
                },
                WordBlock::Paragraph("这是一段按 Word 样式渲染的正文。".to_string()),
                WordBlock::Table(vec![
                    vec!["项目".to_string(), "数值".to_string()],
                    vec!["版式".to_string(), "100%".to_string()],
                ]),
            ],
            truncated: false,
        });
        let run = |text: &str, style: RunStyle| Run {
            text: text.to_string(),
            style,
            image: None,
            image_width_pt: None,
            image_height_pt: None,
        };
        let blocks = vec![
            LayoutBlock::Paragraph(LayoutParagraph {
                level: 1,
                align: Alignment::Center,
                runs: vec![run(
                    "Qraft 版式还原",
                    RunStyle {
                        bold: true,
                        size_half_points: Some(32),
                        color: Some("#1F4E79".to_string()),
                        ..RunStyle::default()
                    },
                )],
                ..LayoutParagraph::default()
            }),
            LayoutBlock::Paragraph(LayoutParagraph {
                runs: vec![
                    run("这是一段", RunStyle::default()),
                    run(
                        "按 Word 样式",
                        RunStyle {
                            bold: true,
                            italic: true,
                            ..RunStyle::default()
                        },
                    ),
                    run("渲染的正文。", RunStyle::default()),
                ],
                ..LayoutParagraph::default()
            }),
            LayoutBlock::Table {
                rows: vec![
                    vec![
                        LayoutCell {
                            span: 1,
                            v_merge: crate::logic::office_layout::VMerge::None,
                            shading: Some("#DDEBF7".to_string()),
                            paragraphs: vec![LayoutParagraph {
                                runs: vec![run(
                                    "项目",
                                    RunStyle {
                                        bold: true,
                                        ..RunStyle::default()
                                    },
                                )],
                                ..LayoutParagraph::default()
                            }],
                        },
                        LayoutCell {
                            span: 1,
                            v_merge: crate::logic::office_layout::VMerge::None,
                            shading: Some("#DDEBF7".to_string()),
                            paragraphs: vec![LayoutParagraph {
                                runs: vec![run(
                                    "数值",
                                    RunStyle {
                                        bold: true,
                                        ..RunStyle::default()
                                    },
                                )],
                                ..LayoutParagraph::default()
                            }],
                        },
                    ],
                    vec![
                        LayoutCell {
                            span: 1,
                            v_merge: crate::logic::office_layout::VMerge::None,
                            shading: None,
                            paragraphs: vec![LayoutParagraph {
                                runs: vec![run("版式", RunStyle::default())],
                                ..LayoutParagraph::default()
                            }],
                        },
                        LayoutCell {
                            span: 1,
                            v_merge: crate::logic::office_layout::VMerge::None,
                            shading: None,
                            paragraphs: vec![LayoutParagraph {
                                runs: vec![run("100%", RunStyle::default())],
                                ..LayoutParagraph::default()
                            }],
                        },
                    ],
                ],
                col_widths: vec![2400, 2400],
            },
        ];
        let state = app.tool_state("office_editor");
        state.document = Some(crate::tools::documents::LoadedDocument::Office(doc));
        state.document_ext = "docx".to_string();
        state.office_layout = Some(OfficeLayout {
            word: Some(WordLayout {
                blocks,
                images: std::collections::BTreeMap::new(),
                truncated: false,
            }),
            sheets: Vec::new(),
        });
    }),
    ("office-slides", |app| {
        use crate::logic::office::{OfficeDoc, Slide, SlidesDoc};
        app.open_tool("office_editor");
        let doc = OfficeDoc::Slides(SlidesDoc {
            slides: vec![
                Slide {
                    title: "Qraft 第 53 轮交付".to_string(),
                    lines: vec![
                        "Markdown 基础所见即所得".to_string(),
                        "Office / PDF 阅读工作流".to_string(),
                        "工具长尾与可访问性".to_string(),
                    ],
                    images: Vec::new(),
                },
                Slide {
                    title: "四壳评分同步".to_string(),
                    lines: vec!["Rune 功能与 UI 对齐证据".to_string()],
                    images: Vec::new(),
                },
            ],
            truncated: false,
        });
        let state = app.tool_state("office_editor");
        state.document = Some(crate::tools::documents::LoadedDocument::Office(doc));
        state.document_ext = "pptx".to_string();
        state.slide_index = 0;
    }),
    ("office-sheet", |app| {
        use crate::logic::office::{OfficeDoc, SheetData, Workbook};
        app.open_tool("office_editor");
        let rows: Vec<Vec<String>> = (1..=30)
            .map(|row| {
                (1..=8)
                    .map(|column| format!("R{row}C{column}"))
                    .collect::<Vec<_>>()
            })
            .collect();
        let doc = OfficeDoc::Sheet(Workbook {
            sheets: vec![SheetData {
                name: "Metrics".to_string(),
                total_rows: rows.len(),
                total_cols: 8,
                rows,
                truncated: false,
            }],
            truncated: false,
        });
        let state = app.tool_state("office_editor");
        state.document = Some(crate::tools::documents::LoadedDocument::Office(doc));
        state.document_ext = "xlsx".to_string();
        state.office_layout = Some(crate::logic::office_layout::OfficeLayout {
            word: None,
            sheets: vec![crate::logic::office_layout::SheetLayout {
                col_widths: vec![14.0, 10.0, 12.0, 9.0, 11.0, 9.0, 10.0, 12.0],
                merges: vec![crate::logic::office_layout::MergeRange {
                    row: 2,
                    col: 0,
                    row_span: 1,
                    col_span: 2,
                }],
                formatted_cells: std::collections::BTreeMap::new(),
            }],
        });
    }),
    ("settings", |app| {
        app.page = Page::Welcome;
        app.overlay = Some(Overlay::Settings);
    }),
    ("settings-font", |app| {
        app.page = Page::Welcome;
        app.overlay = Some(Overlay::Settings);
        app.settings_section = SettingsSection::Font;
    }),
    ("settings-custom", |app| {
        app.page = Page::Welcome;
        app.overlay = Some(Overlay::Settings);
        app.set_palette(PaletteId::Custom);
    }),
    ("about", |app| {
        app.page = Page::Welcome;
        app.overlay = Some(Overlay::About);
    }),
    ("update", |app| {
        app.page = Page::Welcome;
        app.overlay = Some(Overlay::About);
        app.update = crate::update::UpdateStatus::Available(crate::update::UpdateInfo {
            version: "0.3.9".to_string(),
            notes: Some("修复拖放与快捷键录制；新增编辑器行号与多光标。".to_string()),
            published: None,
            url: None,
            signature: None,
        });
        app.update_modal = true;
    }),
    ("about-changelog", |app| {
        app.page = Page::Welcome;
        app.overlay = Some(Overlay::About);
        app.about_tab = AboutTab::Changelog;
    }),
    ("about-components", |app| {
        app.page = Page::Welcome;
        app.overlay = Some(Overlay::About);
        app.about_tab = AboutTab::Components;
    }),
    ("palette", |app| {
        app.page = Page::Welcome;
        app.overlay = Some(Overlay::Palette);
    }),
    ("search", |app| {
        app.page = Page::Welcome;
        app.overlay = Some(Overlay::Search);
        app.search_query = TextEdit::new("json");
        app.search_feature_mode = true;
    }),
    ("duplicates", |app| {
        app.open_tool("duplicate_detector");
        let state = app.tool_state("duplicate_detector");
        state.input = TextEdit::new("alpha\nbeta\nalpha\ngamma\nbeta\n");
        state.output_text = "alpha\nbeta\ngamma".to_string();
        state.output = TextEdit::new(state.output_text.clone());
        state.status = Some("5 lines · 4 duplicated · 2 removed".to_string());
    }),
    ("textproc", |app| {
        app.open_tool("json_minifier");
        let state = app.tool_state("json_minifier");
        let input = "  hello, 世界!  \nURL: https://example.com/a b\n";
        state.input = TextEdit::new(input);
        if let Ok(output) = crate::logic::text_ops::Transform::TrimLines.apply(input) {
            state.status = Some(format!("{} B → {} B", input.len(), output.len()));
            state.output_text.clone_from(&output);
            state.output = TextEdit::new(output);
        }
    }),
    ("editor", |app| {
        app.open_tool("text_editor");
        app.editor.tabs[0].path = Some(std::path::PathBuf::from("main.rs"));
        app.editor.tabs[0].name = "main.rs".to_string();
        app.tool_state("text_editor").input = TextEdit::new(
            "fn main() {
    let greeting = \"hello\";
    println!(\"{greeting}\");
}
",
        );
        crate::tools::editor::new_tab(app);
        app.tool_state("text_editor").input = TextEdit::new("alpha beta\nalpha gamma\n");
        crate::tools::editor::switch(app, 0);
    }),
    ("editor-fold", |app| {
        app.open_tool("text_editor");
        app.editor.tabs[0].path = Some(std::path::PathBuf::from("main.rs"));
        app.editor.tabs[0].name = "main.rs".to_string();
        app.tool_state("text_editor").input = TextEdit::new(
            "fn main() {
    let greeting = \"hello\";
    println!(\"{greeting}\");
}
",
        );
        app.editor.tabs[0].folded.insert(0);
    }),
    ("editor-tabs", |app| {
        app.open_tool("text_editor");
        let names = [
            "main.rs",
            "lib.rs",
            "mod.rs",
            "api.rs",
            "config.rs",
            "README.md",
            "util.rs",
        ];
        for (index, name) in names.iter().enumerate() {
            if index > 0 {
                crate::tools::editor::new_tab(app);
            }
            app.editor.tabs[index].name = (*name).to_string();
            app.editor.tabs[index].path = Some(std::path::PathBuf::from(name));
            let stem = name.trim_end_matches(".rs");
            app.tool_state("text_editor").input = TextEdit::new(format!(
                "// {name}\nfn {stem}() {{\n    println!(\"{stem}\");\n}}\n"
            ));
        }
        // 只有活动标签保持未保存状态，其余标签标记为已保存，避免演示场景满屏脏点。
        crate::tools::editor::switch(app, 0);
        for (index, tab) in app.editor.tabs.iter_mut().enumerate() {
            if index != 0 {
                tab.saved = tab.text.clone();
            }
        }
        app.editor.tabs_menu_open = true;
    }),
    ("editor-large", |app| {
        use std::fmt::Write as _;
        app.open_tool("text_editor");
        let root = std::env::temp_dir().join("qraft-rune-editor-large-demo");
        let _ = std::fs::create_dir_all(&root);
        let path = root.join("server.log");
        let mut text = String::new();
        for line in 1..=300_u32 {
            let _ = writeln!(
                text,
                "2026-12-15T09:{:02}:{:02}Z INFO worker-{} handled request in {}ms",
                line % 60,
                (line * 7) % 60,
                line % 8,
                (line * 13) % 240
            );
        }
        let _ = std::fs::write(&path, text);
        crate::tools::editor::open_large(app, path);
        let active = app.editor.active;
        if let Some(state) = app.editor.tabs[active].large.as_mut() {
            state.search_open = true;
            state.search = TextEdit::new("worker-3");
            state.goto = TextEdit::new("120");
            state.selected_line = Some(120);
        }
    }),
    ("editor-find", |app| {
        app.open_tool("text_editor");
        app.tool_state("text_editor").input = TextEdit::new(
            "alpha beta
alpha gamma
",
        );
        app.editor.find.open = true;
        app.editor.find.show_replace = true;
        app.editor.find.query = TextEdit::new("alpha");
        app.editor.find.replace = TextEdit::new("gamma");
    }),
    ("editor-minimap", |app| {
        use std::fmt::Write as _;
        app.open_tool("text_editor");
        let mut text = String::from("// Qraft minimap demo\n");
        for line in 1..=80_u32 {
            let indent = "    ".repeat((line % 4) as usize);
            let _ = writeln!(
                text,
                "{indent}fn worker_{line:02}() -> u32 {{ {} }}",
                line * 3
            );
        }
        app.tool_state("text_editor").input = TextEdit::new(text);
        app.editor.find.open = true;
        app.editor.find.query = TextEdit::new("worker_2");
        app.editor.find.case_sensitive = true;
    }),
    ("editor-goto", |app| {
        use std::fmt::Write as _;
        app.open_tool("text_editor");
        let mut text = String::new();
        for line in 1..=40_u32 {
            let _ = writeln!(text, "line {line}: qraft editor navigation");
        }
        app.tool_state("text_editor").input = TextEdit::new(text);
        app.editor.goto.open = true;
        app.editor.goto.input = TextEdit::new("24");
    }),
    ("editor-tree", |app| {
        app.open_tool("text_editor");
        let root = std::env::temp_dir().join("qraft-rune-editor-tree-demo");
        let _ = std::fs::create_dir_all(root.join("src"));
        let _ = std::fs::write(root.join("README.md"), "# Qraft\n");
        let _ = std::fs::write(
            root.join("main.rs"),
            "fn main() {\n    println!(\"hi\");\n}\n",
        );
        let _ = std::fs::write(
            root.join("src").join("lib.rs"),
            "pub fn add(left: i32, right: i32) -> i32 {\n    left + right\n}\n",
        );
        let _ = std::fs::write(root.join("src").join("util.rs"), "// utility\n");
        app.editor.tree.add_root(&root);
        app.editor.tree.expand(&root.join("src"));
        app.tool_state("text_editor").input =
            TextEdit::new("fn main() {\n    println!(\"hi\");\n}\n");
        if let Some(tab) = app.editor.tabs.first_mut() {
            tab.path = Some(root.join("main.rs"));
            tab.name = "main.rs".to_string();
            tab.text = "fn main() {\n    println!(\"hi\");\n}\n".to_string();
            tab.saved = tab.text.clone();
        }
        app.editor.active = 0;
    }),
    ("editor-tree-menu", |app| {
        app.open_tool("text_editor");
        let root = std::env::temp_dir().join("qraft-rune-editor-tree-menu-demo");
        let _ = std::fs::create_dir_all(root.join("src"));
        let _ = std::fs::write(
            root.join("main.rs"),
            "fn main() {}
",
        );
        app.editor.tree.add_root(&root);
        app.editor_tree_menu = Some((root, true, rune::PointerPress { x: 420.0, y: 780.0 }));
    }),
    ("editor-dirty", |app| {
        app.open_tool("text_editor");
        let root = std::env::temp_dir().join("qraft-rune-editor-dirty-demo");
        let _ = std::fs::create_dir_all(&root);
        let path = root.join("main.rs");
        let saved = "fn main() {\n    println!(\"hi\");\n}\n";
        let _ = std::fs::write(&path, saved);
        crate::tools::editor::open_path(app, path, saved);
        app.tool_state("text_editor").input =
            TextEdit::new("fn main() {\n    println!(\"hello\");\n}\n");
        app.editor.pending_close = Some(app.editor.active);
    }),
    ("editor-external", |app| {
        app.open_tool("text_editor");
        let root = std::env::temp_dir().join("qraft-rune-editor-external-demo");
        let _ = std::fs::create_dir_all(&root);
        let path = root.join("config.rs");
        let saved = "pub const NAME: &str = \"qraft\";\n";
        let _ = std::fs::write(&path, saved);
        crate::tools::editor::open_path(app, path.clone(), saved);
        app.editor.tree.add_root(&root);
        app.editor.external_change = Some(path);
    }),
    ("search-text", |app| {
        app.open_tool("text_editor");
        let state = app.tool_state("text_editor");
        state.input = TextEdit::new("alpha beta\nsecond alpha line\ngamma delta\n");
        app.search_query = TextEdit::new("alpha");
        app.search_feature_mode = false;
        app.overlay = Some(Overlay::Search);
    }),
    ("history", |app| {
        app.open_page(Page::History);
    }),
    ("extensions", |app| {
        app.open_page(Page::Extensions);
    }),
    ("en", |app| {
        app.set_lang(Lang::EnUs);
    }),
    ("titlebar-menu", |app| {
        app.open_tool("text_editor");
        app.titlebar_menu = Some(TitlebarMenu::File);
    }),
    ("compare", |app| {
        app.open_tool("text_compare");
        let state = app.tool_state("text_compare");
        state.input = TextEdit::new("alpha\nbeta\ngamma\ndelta\n");
        state.second = TextEdit::new("alpha\nBETA\ngamma\ndelta\nepsilon\n");
        let input = format!("{}\n---\n{}", state.input.text, state.second.text);
        let values = state.snapshot_values();
        if let Some(compare) = crate::tools::run::build_compare(&input, &values) {
            state.compare = Some(compare);
            state.status = Some("+2 -1".to_string());
        }
    }),
    ("compare-inline", |app| {
        app.open_tool("text_compare");
        let state = app.tool_state("text_compare");
        state.input = TextEdit::new("alpha\nbeta\ngamma\ndelta\n");
        state.second = TextEdit::new("alpha\nBETA\ngamma\ndelta\nepsilon\n");
        state.compare_inline = true;
        let input = format!("{}\n---\n{}", state.input.text, state.second.text);
        let values = state.snapshot_values();
        if let Some(compare) = crate::tools::run::build_compare(&input, &values) {
            state.compare = Some(compare);
            state.status = Some("+2 -1".to_string());
        }
    }),
    ("json-tree", |app| {
        app.open_tool("json_formatter");
        let state = app.tool_state("json_formatter");
        state.set_value("view", serde_json::json!("tree"));
        state.output_text =
            r##"{"name":"qraft","version":"0.3.8","tools":46,"themes":["daylight","obsidian"],"nested":{"ok":true},"site":"https://example.com","bg":"#ff8800","created":"2026-12-22T01:02:03Z"}"##
                .to_string();
        state.output = TextEdit::new(state.output_text.clone());
        state.json_tree_expanded.insert("$.themes".to_string());
        state.json_tree_expanded.insert("$.nested".to_string());
    }),
    ("regex-table", |app| {
        app.open_tool("regex_tester");
        let state = app.tool_state("regex_tester");
        state.input = TextEdit::new("key=value other=two\nthird=3\n");
        state.set_value(
            "pattern",
            serde_json::json!("(?P<name>\\w+)=(?P<value>\\w+)"),
        );
        state.set_value("codegen", serde_json::json!("rust"));
        state.output_text = r"Pattern: /(?P<name>\w+)=(?P<value>\w+)/   2 matches

#   position  line:col  match       captures
1   0..9      1:1       key=value   name=key; value=value
2   10..19    1:11      other=two   name=other; value=two"
            .to_string();
        state.output = TextEdit::new(state.output_text.clone());
        state.status = Some("2 matches".to_string());
    }),
    ("clipboard", |app| {
        app.clipboard_text = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.signature".to_string();
        app.clipboard_detections = vec![
            crate::logic::clipboard_detect::Detection {
                tool_id: "jwt_parser",
                reason: "chrome.detect.reason_jwt",
            },
            crate::logic::clipboard_detect::Detection {
                tool_id: "timestamp_converter",
                reason: "chrome.detect.reason_timestamp",
            },
            crate::logic::clipboard_detect::Detection {
                tool_id: "json_formatter",
                reason: "chrome.detect.reason_json",
            },
        ];
    }),
    ("toast", |app| {
        app.notify_kind(
            bi(app.lang, "已复制", "Copied").to_string(),
            "SGVsbG8sIFFyYWZ0IQ==".to_string(),
            ToastKind::Success,
        );
        app.notify_kind(
            bi(app.lang, "保存失败", "Save failed").to_string(),
            r"permission denied: C:\Windows\System32\config".to_string(),
            ToastKind::Error,
        );
        app.notify_kind(
            bi(app.lang, "历史已清空", "History cleared").to_string(),
            "history.jsonl removed".to_string(),
            ToastKind::Info,
        );
    }),
    ("settings-tools", |app| {
        app.page = Page::Welcome;
        app.overlay = Some(Overlay::Settings);
        app.settings_section = SettingsSection::Tools;
    }),
    ("settings-general", |app| {
        app.page = Page::Welcome;
        app.overlay = Some(Overlay::Settings);
        app.settings_section = SettingsSection::General;
    }),
    ("folder-file", |app| {
        app.open_tool("folder_analyzer");
        let root = std::env::temp_dir().join("qraft-rune-folder-file-demo");
        let _ = std::fs::create_dir_all(&root);
        let path = root.join("sample.rs");
        let _ = std::fs::write(
            &path,
            "fn main() {\n    let message = \"Qraft folder inspect\";\n    println!(\"{message}\");\n}\n",
        );
        let values: std::collections::BTreeMap<&'static str, serde_json::Value> = [
            ("mode", serde_json::json!("file")),
            ("include_hidden", serde_json::json!(false)),
        ]
        .into_iter()
        .collect();
        let (outcome, report) = crate::tools::media::folder_analyze_with_report(
            Some(&path),
            &values,
            &crate::tools::run::RunControl::detached(),
        );
        let preview = report
            .as_ref()
            .and_then(|report| report.file.as_ref())
            .map(|file| file.preview.join("\n"))
            .unwrap_or_default();
        let state = app.tool_state("folder_analyzer");
        state.set_value("mode", serde_json::json!("file"));
        state.file = Some(path);
        if let Ok(outcome) = outcome {
            state.output_text.clone_from(&outcome.text);
            state.output = TextEdit::new(outcome.text);
            state.status = outcome.status;
        }
        state.folder_report = report;
        if !preview.is_empty() {
            state.texts.insert("folder_preview", TextEdit::new(preview));
        }
    }),
    ("json-repair", |app| {
        let lang = app.lang;
        app.open_tool("json_formatter");
        let state = app.tool_state("json_formatter");
        state.input = TextEdit::new("{\"a\": 1,}");
        state.repair_report = Some(
            bi(
                lang,
                "已修复 1 处并写回输入",
                "Repaired 1 issue(s), written back to input",
            )
            .to_string(),
        );
        state.output_text = "{\n  \"a\": 1\n}".to_string();
        state.output = TextEdit::new(state.output_text.clone());
    }),
];

/// 无头截图/固定 runner 矩阵可覆盖窗口尺寸（`QRAFT_RUNE_SNAP_SIZE=960x640`）。
fn snapshot_size() -> (f32, f32) {
    std::env::var("QRAFT_RUNE_SNAP_SIZE")
        .ok()
        .and_then(|value| {
            let (width, height) = value.split_once('x')?;
            let width = width.trim().parse::<f32>().ok()?;
            let height = height.trim().parse::<f32>().ok()?;
            (width >= 400.0 && height >= 300.0).then_some((width, height))
        })
        .unwrap_or((1200.0, 800.0))
}

/// 主窗口 spec（`main.rs` 与测试共用）。
pub fn spec() -> rune::AppSpec<QraftApp> {
    rune::AppSpec {
        scenes: SCENES,
        min_size: Some((800.0, 600.0)),
        families: ("Segoe UI Variable Text", "Cascadia Code"),
        on_key: Some(QraftApp::on_key),
        setup: Some(setup_images),
        poll: Some(poll),
        ..rune::AppSpec::new("Qraft", snapshot_size(), QraftApp::default, view)
    }
}

/// 命令行/文件关联传入的文本文件（第一个存在的路径）。
fn launch_file() -> Option<std::path::PathBuf> {
    rune::extra_args()
        .iter()
        .map(std::path::PathBuf::from)
        .find(|path| path.is_file())
}

/// 注入图片缓存需要的 waker（窗口首帧前调用一次）。
fn setup_images(app: &mut QraftApp, waker: Waker) {
    app.math_client.set_waker(waker.clone());
    app.image_cache = Some(std::rc::Rc::new(ImageCache::new(waker)));
}

/// 每帧轮询：`KaTeX` 后台渲染、编辑器外部修改（2s 节流）与 popout 关闭回写。
fn poll(app: &mut QraftApp, seconds: f64, tx: &mut Tx) -> bool {
    let mut changed = app.math_client.changed();
    if app.markdown_image.is_some() {
        changed |= app.image_zoom.poll(seconds, tx);
    }
    changed |= app.sync_tool_state();
    // 启动期（文件关联/拖放）打开的大文件在窗口就绪后才启动行索引。
    changed |= crate::tools::large_file::resume_pending(app);
    if app.current_tool == Some("text_editor") && app.overlay.is_none() {
        changed |= crate::tools::editor::poll_external(app);
    }
    if app.current_tool == Some("markdown_editor") && app.overlay.is_none() {
        changed |= crate::tools::documents::poll_markdown_external(app);
    }
    changed |= crate::tools::documents::poll_markdown_autosave(app);
    changed |= crate::tools::compare::poll_autosave(app);
    if !app.popout
        && let Some(handoff) = CLOSE_HANDOFF
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    {
        // 主窗口停在别的工具/浮层时也静默合并，但不抢走当前页面。
        let visible = app.current_tool == Some(handoff.tool_id)
            && app.page == Page::Tool
            && app.overlay.is_none();
        app.apply_handoff(handoff);
        changed |= visible;
    }
    changed
}

/// 是否走 CPU-first 不透明渲染（默认）。
///
/// 本机旧 AMD 驱动（< 32.0.31007.5012）上 Rune 的 DX12 合成路径会触发 `amdxc64.dll`
/// 后台线程持续空转（idle CPU ~100%）；主窗口与 popout 默认保持 `CpuFirst::Only` 并关闭
/// 滚轮滑行。驱动升级后可设 `QRAFT_RUNE_GPU=1` 切回 GPU（对应 orbit 的
/// `ORBIT_RUNE_CPU=1` 反向开关）。
fn force_cpu_render() -> bool {
    std::env::var_os("QRAFT_RUNE_GPU").is_none()
}

/// 运行入口参数（`main.rs` 只做装配）。
pub fn run(mut initial: QraftApp) {
    crate::i18n::install_rune_labels(initial.lang);
    if let Some(path) = launch_file() {
        let tool_id = crate::tools::documents::tool_for_path(&path).unwrap_or("text_editor");
        initial.open_tool(tool_id);
        initial.set_file(tool_id, path);
    }
    if timing() {
        timing_trace(&format!("rune-start: enter run at {:.1} ms", elapsed_ms()));
    }
    let saved_window = initial.prefs.window;
    let mut window_options = rune::WindowOptions::default();
    if let Some(state) = saved_window {
        window_options = window_options.position((state.x, state.y));
        if state.width >= 400 && state.height >= 300 {
            window_options = window_options.physical_size((state.width, state.height));
        }
    }
    let (sans, mono) = initial.font_families();
    let mut spec = spec();
    spec.families = (
        Box::leak(sans.into_boxed_str()),
        Box::leak(mono.into_boxed_str()),
    );
    let mut app = rune::App::new(spec)
        .titlebar(Titlebar::new(32.0))
        .window_options(window_options)
        .maximized(saved_window.is_some_and(|state| state.maximized))
        .color_scheme(color_scheme(initial.palette))
        .ambient_fps(60.0)
        .unfocused_fps(30.0)
        .recover_panics_with(|app, report, cx| window_panic_fallback(app, report, cx.system_dark()))
        .on_panic(|_app, report, _tx| log_panic(report))
        .capture_panic_location(true)
        .on_close_request(QraftApp::on_close_request)
        .on_open_args(|app: &mut QraftApp, launch, _tx: &mut Tx| {
            app.open_launch_args(&launch);
        });
    if force_cpu_render() {
        app = app.cpu_first(rune::CpuFirst::Only).wheel_glide(false);
    }
    if timing() {
        timing_trace(&format!(
            "rune-start: app created at {:.1} ms",
            elapsed_ms()
        ));
    }
    let handle = app.handle();
    let mut app = app.init(move || {
        let mut state = initial;
        state.handle = Some(handle);
        state
    });
    app = app
        .on_placement(|app, placement, _tx| {
            app.window_state = Some(window_state_from(&placement));
            false
        })
        .on_close(|app, _tx| {
            if let Some(state) = app.window_state {
                if app.popout {
                    app.prefs.popout_window = Some(state);
                } else {
                    app.prefs.window = Some(state);
                }
            }
            app.prefs.save();
            app.math_client.rest();
        });
    app.run();
}

/// Linear 外观模式映射到原生标题栏/材质：System 跟随系统，Daylight 亮色，其余暗色。
const fn color_scheme(palette: PaletteId) -> ColorScheme {
    match palette {
        PaletteId::System => ColorScheme::System,
        PaletteId::Daylight => ColorScheme::Light,
        _ => ColorScheme::Dark,
    }
}

/// 把一次 placement 事件转成持久化结构；最大化时保存系统记录的还原框。
pub fn window_state_from(placement: &rune::WindowPlacement) -> WindowState {
    let (position, size) = if placement.maximized {
        placement
            .restore
            .unwrap_or((placement.position, placement.content_size))
    } else {
        (placement.position, placement.content_size)
    };
    WindowState {
        x: position.0,
        y: position.1,
        width: size.0,
        height: size.1,
        maximized: placement.maximized,
    }
}

#[cfg(test)]
mod handoff_tests {
    use super::*;

    /// 交接测试只读写临时目录，避免污染真实 `%APPDATA%`。
    fn isolated_app() -> QraftApp {
        let dir = std::env::temp_dir().join(format!(
            "qraft-rune-handoff-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |duration| duration.as_nanos())
        ));
        let _ = std::fs::create_dir_all(&dir);
        crate::prefs::set_test_data_dir(dir);
        QraftApp::default()
    }

    #[test]
    fn handoff_roundtrip_keeps_fields_without_navigation() {
        let mut source = isolated_app();
        source.open_tool("base64_codec");
        let state = source.tool_state("base64_codec");
        state.input = TextEdit::new("hello");
        state.second = TextEdit::new("second");
        state.output_text = "aGVsbG8=".to_string();
        state.status = Some("ok".to_string());
        let handoff = source.tool_handoff("base64_codec");

        let mut target = isolated_app();
        target.open_tool("json_formatter");
        target.apply_handoff(handoff);

        assert_eq!(
            target.current_tool,
            Some("json_formatter"),
            "popout 回写不得抢走主窗口页面"
        );
        let state = target.tools.get("base64_codec").expect("handoff state");
        assert_eq!(state.input.text, "hello");
        assert_eq!(state.second.text, "second");
        assert_eq!(state.output_text, "aGVsbG8=");
        assert_eq!(state.status.as_deref(), Some("ok"));
    }

    static SYNC_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn sync_guard() -> std::sync::MutexGuard<'static, ()> {
        let guard = SYNC_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *SYNC_SLOT
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        SYNC_EPOCH.store(0, std::sync::atomic::Ordering::Relaxed);
        guard
    }

    fn popout_app(tool_id: &'static str, window_id: u64) -> QraftApp {
        let mut app = isolated_app();
        app.popout = true;
        app.window_id = window_id;
        app.open_tool(tool_id);
        app.sync_checked_at = None;
        app
    }

    #[test]
    fn sync_publishes_and_pulls_between_windows() {
        let _guard = sync_guard();
        let mut main = popout_app("base64_codec", 1);
        main.sync_tool_state();

        let mut popout = popout_app("base64_codec", 2);
        popout.sync_tool_state();

        main.tool_state("base64_codec").input = TextEdit::new("from main");
        main.sync_checked_at = None;
        main.sync_tool_state();
        popout.sync_checked_at = None;
        popout.sync_tool_state();
        assert_eq!(
            popout.tools.get("base64_codec").expect("state").input.text,
            "from main"
        );

        popout.tool_state("base64_codec").input = TextEdit::new("from popout");
        popout.sync_checked_at = None;
        popout.sync_tool_state();
        main.sync_checked_at = None;
        main.sync_tool_state();
        assert_eq!(
            main.tools.get("base64_codec").expect("state").input.text,
            "from popout"
        );
    }

    #[test]
    fn sync_does_not_echo_back_to_publisher() {
        let _guard = sync_guard();
        let mut main = popout_app("base64_codec", 11);
        main.sync_tool_state();
        let mut popout = popout_app("base64_codec", 12);
        popout.sync_tool_state();

        main.tool_state("base64_codec").input = TextEdit::new("hello");
        main.sync_checked_at = None;
        main.sync_tool_state();
        popout.sync_checked_at = None;
        popout.sync_tool_state();
        let epoch_after_pull = SYNC_EPOCH.load(std::sync::atomic::Ordering::Relaxed);

        // 拉取后本窗口指纹与快照一致：再次轮询不得回发。
        popout.sync_checked_at = None;
        popout.sync_tool_state();
        assert_eq!(
            SYNC_EPOCH.load(std::sync::atomic::Ordering::Relaxed),
            epoch_after_pull
        );
    }

    #[test]
    fn sync_skips_oversized_text() {
        let _guard = sync_guard();
        let mut popout = popout_app("base64_codec", 21);
        popout.tool_state("base64_codec").input = TextEdit::new("x".repeat(SYNC_TEXT_LIMIT + 1));
        popout.sync_checked_at = None;
        assert!(!popout.sync_tool_state());
        assert!(
            SYNC_SLOT
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .is_none()
        );
    }

    #[test]
    fn sync_interval_fits_100ms_budget() {
        assert!(
            SYNC_INTERVAL <= std::time::Duration::from_millis(100),
            "双窗同步要求 ≤100ms，当前 {SYNC_INTERVAL:?}"
        );
    }

    #[test]
    fn handoff_ignores_unknown_keys() {
        let mut source = isolated_app();
        source.open_tool("base64_codec");
        let state = source.tool_state("base64_codec");
        state.values.insert("mode", serde_json::json!("encode"));
        let mut handoff = source.tool_handoff("base64_codec");
        handoff
            .values
            .insert("not_a_field".to_string(), serde_json::json!(1));
        handoff.texts.insert("ghost".to_string(), "x".to_string());

        let mut target = isolated_app();
        target.apply_handoff(handoff);
        let state = target.tools.get("base64_codec").expect("state");
        assert!(!state.values.contains_key("not_a_field"));
        assert!(!state.texts.contains_key("ghost"));
    }
}
