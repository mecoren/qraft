//! 应用根视图：标题栏 + 侧栏 + 主内容 + 全局浮层。
//!
//! M1 交付：壳层导航、侧栏搜索、命令面板、设置/关于、palette 切换、
//! 窗口状态、单实例与 popout。工具视图从 M3 起按台账接入；工具目录与
//! 主题都已用生成物，这里不硬编码任何 toolId 名称。

// gpui 事件处理器统一使用 `&mut Context` 签名（与仓库现有工具一致），
// 即便个别分支只读；视图分支用 `if let/else` 表达错误/正常两态更直观。
#![allow(clippy::needless_pass_by_ref_mut, clippy::option_if_let_else)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::{Duration, Instant};

use gpui::component::color_picker::{ColorPickerEvent, ColorPickerState};
use gpui::component::input::{InputEvent, InputState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{SelectEvent, SelectState};
use gpui::component::{ActiveTheme, Icon, IndexPath, Theme, ThemeMode};
use gpui::{
    Animation, AnimationExt as _, AnyWindowHandle, AppContext as _, Bounds, Context, Entity,
    Focusable, Hsla, InteractiveElement, IntoElement, ParentElement, Point, Render, Rgba,
    StatefulInteractiveElement, Styled, Subscription, TestSupportExt, Window, WindowBounds,
    WindowOptions, div, px, size,
};

use crate::catalog::{self, Entry};
use crate::i18n::{self, Lang};
use crate::logic::naming;
use crate::service::tools::ToolService;
use crate::state::actions;
use crate::state::prefs::PrefsStore;
use crate::state::shared::ShellShared;
use crate::state::window_state::POPOUT_LABEL_PREFIX;
use crate::theme::{self, PaletteId};
use crate::ui::regions::{RegionKind, Regions};
use crate::ui::tools::ToolView;

/// 主窗口默认尺寸（与 `tauri.conf.json` 的 main window 对齐）。
pub const DEFAULT_WINDOW_SIZE: (f32, f32) = (1200., 800.);

/// 更新清单地址（与 `tauri.conf.json` 的 updater endpoint 一致）。
const UPDATE_LATEST_URL: &str =
    "https://github.com/mecoren/qraft/releases/latest/download/latest.json";

/// 原子进度里表示「总长度未知」的哨兵值（百分比有效范围 0..=100）。
const UNKNOWN_PROGRESS: u8 = 255;

/// 工具视图常驻上限；超过后按 LRU 淘汰（编辑器与 popout 中的视图不淘汰）。
const TOOL_VIEW_CACHE_CAP: usize = 8;

/// 语义化版本比较：远程版本是否比本地新。
fn is_newer_version(remote: &str, local: &str) -> bool {
    fn parts(version: &str) -> Vec<u64> {
        version
            .trim_start_matches('v')
            .split(['.', '-', '+'])
            .map(|part| part.parse::<u64>().unwrap_or(0))
            .collect()
    }
    parts(remote) > parts(local)
}

/// 历史页的一行（与 `history.jsonl` 字段一致，`tool_id` 已收窄为 String）。
#[derive(Clone, Debug)]
pub struct HistoryRow {
    pub tool_id: String,
    pub input_summary: String,
    pub output_summary: String,
    pub timestamp: u64,
    pub duration_ms: u64,
}

/// 页面路由。设置/关于是浮层，不再占用 View（与 Tauri 的 view 字段语义对齐）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Welcome,
    Tool,
    Extensions,
    History,
}

/// 同一时刻最多一个的全局浮层（M2 的模态栈在这里接入）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    CommandPalette,
    Settings,
    About,
    Search,
}

/// 命令面板固定操作；与 Tauri `CommandPalette` 的动作顺序保持一致。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteAction {
    Home,
    History,
    Settings,
    Popout,
    ClearHistory,
}

/// 浮层与窗口边缘的留白（与 Tauri `useDialogWindow` 的 margin 一致）。
pub const OVERLAY_MARGIN: f32 = 16.;
/// 两侧留白之和；预计算避免 clippy 对 `margin * 2` 的浮点融合提示。
const OVERLAY_INSET: f32 = OVERLAY_MARGIN * 2.;

/// 浮层矩形：窗口客户区内的绝对坐标与尺寸（px）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverlayRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl OverlayRect {
    /// 视口居中，尺寸先按最小 / 视口上限收敛（与 `initialRect` 同口径）。
    pub fn centered(viewport: (f32, f32), default_size: (f32, f32), min_size: (f32, f32)) -> Self {
        let width = default_size
            .0
            .clamp(min_size.0, (viewport.0 - OVERLAY_INSET).max(min_size.0));
        let height = default_size
            .1
            .clamp(min_size.1, (viewport.1 - OVERLAY_INSET).max(min_size.1));
        let x = ((viewport.0 - width) / 2.).max(OVERLAY_MARGIN);
        let y = ((viewport.1 - height) / 2.).max(OVERLAY_MARGIN);
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// 尺寸与新位置共同收敛到视口内（窗口缩放后同样调用）。
    pub fn clamped(self, viewport: (f32, f32), min_size: (f32, f32)) -> Self {
        let max_width = (viewport.0 - OVERLAY_INSET).max(min_size.0);
        let max_height = (viewport.1 - OVERLAY_INSET).max(min_size.1);
        let width = self.width.clamp(min_size.0, max_width);
        let height = self.height.clamp(min_size.1, max_height);
        let x = self.x.clamp(
            OVERLAY_MARGIN,
            (viewport.0 - width - OVERLAY_MARGIN).max(OVERLAY_MARGIN),
        );
        let y = self.y.clamp(
            OVERLAY_MARGIN,
            (viewport.1 - height - OVERLAY_MARGIN).max(OVERLAY_MARGIN),
        );
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// 四角缩放方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayCorner {
    NorthWest,
    NorthEast,
    SouthWest,
    SouthEast,
}

impl OverlayCorner {
    const fn moves_left(self) -> bool {
        matches!(self, Self::NorthWest | Self::SouthWest)
    }

    const fn moves_top(self) -> bool {
        matches!(self, Self::NorthWest | Self::NorthEast)
    }
}

/// 浮层拖动：移动或四角缩放；`start` 为按下时的窗口坐标。
#[derive(Clone, Copy, Debug)]
struct OverlayDrag {
    corner: Option<OverlayCorner>,
    start: Point<gpui::Pixels>,
    rect: OverlayRect,
}

/// 浮层的最小尺寸；命令面板 / 搜索为固定尺寸，返回 `None`。
const fn overlay_min_size(overlay: Overlay) -> Option<(f32, f32)> {
    match overlay {
        Overlay::Settings => Some(crate::ui::settings::MIN_SIZE),
        Overlay::About => Some(crate::ui::about::MIN_SIZE),
        Overlay::CommandPalette | Overlay::Search => None,
    }
}

/// 拖动后的矩形：只移动位置，尺寸保持不变。
fn moved_rect(
    rect: OverlayRect,
    delta: (f32, f32),
    viewport: (f32, f32),
    min_size: (f32, f32),
) -> OverlayRect {
    OverlayRect {
        x: rect.x + delta.0,
        y: rect.y + delta.1,
        ..rect
    }
    .clamped(viewport, min_size)
}

/// 四角缩放后的矩形：固定对边/对角，移动边受最小尺寸与视口上限约束。
fn resized_rect(
    rect: OverlayRect,
    corner: OverlayCorner,
    delta: (f32, f32),
    viewport: (f32, f32),
    min_size: (f32, f32),
) -> OverlayRect {
    let anchor_right = rect.x + rect.width;
    let anchor_bottom = rect.y + rect.height;
    let move_left = corner.moves_left();
    let move_top = corner.moves_top();

    let left = if move_left { rect.x + delta.0 } else { rect.x };
    let top = if move_top { rect.y + delta.1 } else { rect.y };
    let right = if move_left {
        anchor_right
    } else {
        anchor_right + delta.0
    };
    let bottom = if move_top {
        anchor_bottom
    } else {
        anchor_bottom + delta.1
    };

    let max_width = (viewport.0 - OVERLAY_INSET).max(min_size.0);
    let max_height = (viewport.1 - OVERLAY_INSET).max(min_size.1);
    let width = (right - left).clamp(min_size.0, max_width);
    let height = (bottom - top).clamp(min_size.1, max_height);
    let x = if move_left { right - width } else { left };
    let y = if move_top { bottom - height } else { top };
    OverlayRect {
        x,
        y,
        width,
        height,
    }
    .clamped(viewport, min_size)
}

/// Toast 类型；颜色映射见 `toast_layer`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

/// 一条 Toast；右下角显示，停留 4s 后消失，悬停时暂停计时。
#[derive(Clone, Debug)]
pub struct Toast {
    pub id: u64,
    pub text: String,
    /// 可选第二行描述（复制内容预览、错误详情等）。
    pub detail: Option<String>,
    pub kind: ToastKind,
    /// 退场动画进行中（此时不再响应悬停）。
    pub leaving: bool,
    /// 指针停在 Toast 上：暂停消失计时。
    pub hovered: bool,
    /// 悬停时冻结的剩余停留时间。
    remaining: Duration,
    /// 未悬停时的消失时刻。
    deadline: Instant,
    /// 计时代次；悬停 / 恢复时自增，用来作废旧的后台计时。
    epoch: u64,
}

/// 更新检查结果（可用版本附带发布日期与安装包大小）。
#[derive(Clone, Debug)]
pub enum UpdateStatus {
    Latest,
    Available(UpdateAvailability),
    Failed,
}

/// 远端可用版本信息。
#[derive(Clone, Debug)]
pub struct UpdateAvailability {
    pub version: String,
    pub published: Option<String>,
    pub size: Option<u64>,
    /// 更新说明（latest.json `notes`）。
    pub notes: Option<String>,
    /// 当前平台安装包地址（手动下载模式使用）。
    pub url: Option<String>,
    /// latest.json 的 minisign 签名（base64 包裹的签名文件）；缺失时只能手动下载。
    pub signature: Option<String>,
}

/// 设置页左侧菜单。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsMenu {
    Theme,
    Font,
    General,
    Tools,
    Shortcuts,
}

impl SettingsMenu {
    /// 由生成索引的 `menuId` 映射回设置菜单。
    fn from_id(id: &str) -> Option<Self> {
        match id {
            "theme" => Some(Self::Theme),
            "font" => Some(Self::Font),
            "general" => Some(Self::General),
            "tools" => Some(Self::Tools),
            "shortcuts" => Some(Self::Shortcuts),
            _ => None,
        }
    }

    pub const ALL: [Self; 5] = [
        Self::Theme,
        Self::Font,
        Self::General,
        Self::Tools,
        Self::Shortcuts,
    ];

    /// 与生成索引 `menu_id` 一致的稳定 id。
    pub const fn id(self) -> &'static str {
        match self {
            Self::Theme => "theme",
            Self::Font => "font",
            Self::General => "general",
            Self::Tools => "tools",
            Self::Shortcuts => "shortcuts",
        }
    }
}

/// 切换界面语言时保留状态（未保存内容 / Tab / 草稿）的工具集合。
const PRESERVED_TOOL_VIEWS: [&str; 6] = [
    "text_editor",
    "markdown_editor",
    "pdf_editor",
    "office_editor",
    "text_compare",
    "json_formatter",
];

/// 设置字段锚点的近似滚动偏移（逻辑像素）。
///
/// 设置区不是 uniform list，无法按行精确测量；按生成索引顺序估算行高，
/// 足以把目标字段滚入视口，并配合整卡高亮提示落点。
fn settings_anchor_offset(menu: SettingsMenu, anchor: &str) -> f32 {
    let anchor_tab = tools_tab_for_anchor(anchor);
    let index = catalog::SETTING_FIELDS
        .iter()
        .filter(|field| field.menu_id == menu.id())
        .filter(|field| {
            menu != SettingsMenu::Tools || tools_tab_for_anchor(field.key) == anchor_tab
        })
        .position(|field| field.key == anchor)
        .unwrap_or(0);
    let row_height = match menu {
        SettingsMenu::Theme => 120.,
        SettingsMenu::Font => 86.,
        SettingsMenu::General | SettingsMenu::Tools => 64.,
        SettingsMenu::Shortcuts => 44.,
    };
    let index = f32::from(u16::try_from(index).unwrap_or(0));
    index.mul_add(row_height, 24.)
}

/// 工具设置字段的锚点 → 二级标签页：`json_formatter:` 归 JSON，其余归编辑器。
fn tools_tab_for_anchor(anchor: &str) -> ToolsTab {
    if anchor.starts_with("json_formatter:") {
        ToolsTab::Json
    } else {
        ToolsTab::Editor
    }
}

/// 「工具设置」内的二级标签页。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolsTab {
    Editor,
    Json,
}

/// 关于页左侧菜单。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AboutSection {
    Info,
    Changelog,
    Licenses,
    Components,
    Capabilities,
}

impl AboutSection {
    pub const ALL: [Self; 5] = [
        Self::Info,
        Self::Changelog,
        Self::Licenses,
        Self::Components,
        Self::Capabilities,
    ];
}

/// 全局搜索模式：功能（工具/页面/设置）或编辑器文本。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchMode {
    Feature,
    Text,
}

/// 一条全局搜索结果。
#[derive(Clone, Debug)]
pub struct SearchResult {
    pub title: String,
    pub subtitle: String,
    pub icon: &'static str,
    pub action: SearchAction,
    /// 结果类型：决定分组标题（与 Tauri `SearchEntryKind` 同序）。
    pub kind: SearchResultKind,
    /// 行尾徽标：工具类别 / 设置分区 / 页面。
    pub group: String,
}

/// 功能搜索的结果类型（顺序即分组顺序）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SearchResultKind {
    Tool,
    ToolSection,
    Setting,
    SettingField,
    Page,
}

impl SearchResultKind {
    /// 分组标题的 i18n 键。
    pub const fn group_key(self) -> &'static str {
        match self {
            Self::Tool => "chrome.search_dialog.group_tool",
            Self::ToolSection => "chrome.search_dialog.group_tool_section",
            Self::Setting => "chrome.search_dialog.group_setting",
            Self::SettingField => "chrome.search_dialog.group_setting_field",
            Self::Page => "chrome.search_dialog.group_page",
        }
    }
}

/// 文本搜索的单行命中。
#[derive(Clone, Debug)]
pub struct TextSearchMatch {
    pub line: u64,
    pub content: String,
}

/// 文本搜索的按文件分组（分组标题 + 该文件已加载的命中行）。
#[derive(Clone, Debug)]
pub struct TextSearchGroup {
    pub tab_id: u64,
    pub title: String,
    /// 文件内全部命中数。
    pub count: usize,
    /// 已加载命中数小于总数时为真（显示「前 N / 共 M 行」）。
    pub truncated: bool,
    pub matches: Vec<TextSearchMatch>,
}

/// 文本搜索每批加载的命中数（与 Tauri `MATCH_BATCH_SIZE` 一致）。
pub const MATCH_BATCH_SIZE: usize = 50;

/// 文本搜索缓存键与结果（同一渲染内 `text_groups` / `has_more` / 展平列表共用）。
#[derive(Clone, Debug)]
struct TextSearchCache {
    query: String,
    case_sensitive: bool,
    regex: bool,
    whole_word: bool,
    loaded: usize,
    groups: Vec<TextSearchGroup>,
}

/// 搜索结果的激活动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchAction {
    OpenTool(&'static str),
    /// 打开文本编辑器并跳到指定 Tab 的命中行（全局文本搜索）。
    EditorLocation {
        tab_id: u64,
        line: u64,
    },
    Welcome,
    Extensions,
    History,
    Settings {
        menu: SettingsMenu,
        /// 设置字段锚点（`SETTING_FIELDS.key`）；分区级结果为空。
        anchor: Option<&'static str>,
    },
    About(AboutSection),
}

/// 窗口形态：主窗口有侧栏；popout 只显示工具页。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowMode {
    Main,
    Popout(&'static str),
}

/// 侧栏一行在方向键导航中的位置。
///
/// `list_index` 是侧栏滚动容器的直接子元素下标；底部入口与顶栏按钮不在
/// 滚动容器内，为 `None`。
#[derive(Clone)]
pub struct SidebarNavItem {
    pub focus_key: String,
    pub list_index: Option<usize>,
}

#[allow(clippy::struct_excessive_bools)]
pub struct QraftShell {
    prefs: PrefsStore,
    shared: ShellShared,
    view: View,
    current_tool: Option<&'static Entry>,
    lang: Lang,
    palette: PaletteId,
    sidebar_collapsed: bool,
    /// 侧栏当前视觉宽度（逻辑像素）。折叠/展开期间由壳层逐帧插值；
    /// 缓存区域不按内容测量，导航区域的宽度必须由壳层显式传入。
    sidebar_visual_width: f32,
    /// 侧栏宽度过渡：`(epoch, from_width)`；首次启动为 `None`，不播放入场动画。
    sidebar_transition: Option<(u64, f32)>,
    /// 侧栏/设置导航行的 Tab 焦点句柄（按稳定 key 缓存，避免每帧重建）。
    row_focus: std::cell::RefCell<HashMap<String, gpui::FocusHandle>>,
    /// 侧栏可见行顺序（渲染期回填）：方向键导航与滚动定位。
    sidebar_nav: std::cell::RefCell<Vec<SidebarNavItem>>,
    /// 侧栏搜索框；输入即过滤，Esc 清空（浮层关闭由 overlay 捕获）。
    search: Entity<InputState>,
    /// 命令面板搜索框；每次打开重置。
    palette_input: Entity<InputState>,
    search_query: String,
    palette_query: String,
    palette_selection: usize,
    /// 首次方向键前不高亮任何行（Tauri 命令面板语义）。
    palette_selection_active: bool,
    overlay: Option<Overlay>,
    overlay_focus: gpui::FocusHandle,
    /// 打开浮层前的焦点，关闭时归还（Tauri Dialog 的焦点恢复语义）。
    overlay_return_focus: Option<gpui::FocusHandle>,
    /// 窗口是否在前台：后台轮询降频，避免最小化时持续唤醒。
    window_active: bool,
    /// 根视图焦点：无输入控件聚焦时承接全局快捷键，避免搜索框光标常驻闪烁。
    root_focus: gpui::FocusHandle,
    /// 设置 / 关于浮层在窗口内的位置与尺寸；关闭后保留，窗口缩放时收敛。
    settings_rect: Option<OverlayRect>,
    about_rect: Option<OverlayRect>,
    overlay_drag: Option<OverlayDrag>,
    /// 正在播放退场动画的浮层；动画结束才清空。
    overlay_leaving: Option<Overlay>,
    /// 浮层退场代次；快速重开时作废旧动画的清理任务。
    overlay_exit_epoch: u64,
    /// 当前工具视图实体；未接入 M3 的工具为 None（显示占位）。
    tool_view: Option<Entity<ToolView>>,
    /// 页面切换动效代次；每次切换 +1，驱动 Content 区的 250ms 淡入/位移。
    page_epoch: u64,
    /// 按 toolId 常驻的工具视图（与 Tauri keepalive 对齐，切走保留输入）。
    tool_views: HashMap<&'static str, Entity<ToolView>>,
    /// 工具视图 LRU 顺序（队尾最新）；超过容量时从队头淘汰。
    tool_view_order: Vec<&'static str>,
    /// 工具卡悬停进度（id → 200ms 过渡）；欢迎页 / 扩展页共用。
    card_hover: HashMap<&'static str, crate::ui::motion::HoverTransition>,
    /// 工具卡图标的最近一次播放（id → 播放戳）；与悬停进度同步清理。
    card_icon_plays: HashMap<&'static str, crate::ui::icon_motion::IconPlay>,
    /// 悬停刷新任务的启动时刻：`Some` 表示有任务在跑；超过 2s 仍是 `Some`
    /// 说明任务在窗口尚未就绪时退出且没来得及清标记（启动瞬间指针已在卡片上），
    /// 下次 hover 视为陈旧标记并重开任务。
    card_hover_refreshing: Option<Instant>,
    /// 标题栏 / 内容 / 浮层 / Toast 的 cached view 槽位。
    pub(crate) regions: Regions,
    /// 历史页数据；打开页面时异步载入，清空后重新载入。
    history: Arc<Vec<HistoryRow>>,
    history_loading: bool,
    history_task: Option<gpui::Task<()>>,
    /// 历史页键盘导航：当前选中行与列表焦点。
    history_selection: usize,
    history_focus: gpui::FocusHandle,
    /// 剪贴板检测条的命中建议；空表示不显示。
    clipboard: Vec<crate::logic::clipboard_detect::Detection>,
    /// 检测到的剪贴板原文；点击 chip 时交给目标工具预填。
    clipboard_text: String,
    clipboard_task: Option<gpui::Task<()>>,
    /// 待消费的 handoff（工具 id + 原文 + 文本比较接收侧）；目标工具激活时取走。
    handoff: Option<(&'static str, String, u8)>,
    /// 右下角 Toast 队列。
    toasts: Vec<Toast>,
    #[allow(dead_code)]
    toast_seq: u64,
    mode: WindowMode,
    /// 窗口是否使用 Mica；Opaque 回退时结构层保持不透明（与改动前观感一致）。
    surface_translucent: bool,
    /// 当前窗口句柄；字号档位变化时用于更新 content zoom。
    window_handle: AnyWindowHandle,
    /// 上次观察到的窗口最大化状态；变化时刷新标题栏窗控图标。
    window_maximized: bool,
    tracked: bool,
    _search_sub: Subscription,
    _palette_sub: Subscription,
    #[allow(dead_code)] // 持有订阅，Drop 时取消窗口 bounds 监听
    bounds_sub: Option<Subscription>,
    /// 窗口激活/失活：重新聚焦时重跑剪贴板检测（Tauri 同语义）。
    activation_sub: Option<Subscription>,
    /// 系统亮暗变化时重新应用「跟随系统」主题。
    appearance_sub: Option<Subscription>,
    /// `config.json` 快照；设置页读写，启动时加载。
    config: qraft_runtime::store::config::UserConfig,
    /// 系统字体族（启动时枚举一次）。
    fonts: Vec<String>,
    /// 设置页当前菜单 / 工具设置页签。
    settings_menu: SettingsMenu,
    /// 通用：清空历史前是否确认。
    confirm_on_clear: bool,
    /// 全局搜索命中设置分区时,目标分区卡片高亮闪烁 ~1.2s。
    settings_highlight: bool,
    /// 设置表单校验错误（最大历史数 / JSON 缩进）；空表示无错误。
    settings_error: Option<String>,
    /// 全局搜索命中的设置字段锚点；用于滚动到对应行。
    settings_anchor: Option<&'static str>,
    /// JSON 工具设置：是否使用 Tab 缩进。
    json_use_tabs: bool,
    settings_tools_tab: ToolsTab,
    /// 正在录制的快捷键字段（settings.shortcuts 的键名）。
    capturing_shortcut: Option<&'static str>,
    /// 设置页快捷键草稿:Tauri 表单提交后才写入 config;关闭设置即丢弃未保存改动
    shortcut_draft: Option<qraft_runtime::store::config::ShortcutBinding>,
    /// 关于页当前分区与展开的版本（默认展开最新一条）。
    about_section: AboutSection,
    about_expanded: Option<usize>,
    /// 关于 → 开源组件：前端 / Rust 页签与展开行。
    about_components_rust: bool,
    about_component_expanded: Option<usize>,
    /// 全局搜索：输入、替换输入、模式与选中项。
    global_input: Entity<InputState>,
    global_replace_input: Entity<InputState>,
    global_query: String,
    global_mode: SearchMode,
    global_selection: usize,
    /// 文本搜索已加载的命中数（「加载更多」每次 `+MATCH_BATCH_SIZE`）。
    global_loaded: usize,
    global_show_replace: bool,
    global_case_sensitive: bool,
    global_regex: bool,
    global_whole_word: bool,
    /// 文本搜索缓存：一次渲染只扫描一遍全部编辑器缓冲。
    text_cache: std::cell::RefCell<Option<TextSearchCache>>,
    /// 各列表的滚动句柄：主题滚动条 + 键盘选中项滚动到可见。
    settings_scroll: gpui::ScrollHandle,
    sidebar_scroll: gpui::ScrollHandle,
    rail_scroll: gpui::ScrollHandle,
    welcome_scroll: gpui::ScrollHandle,
    extensions_scroll: gpui::ScrollHandle,
    palette_scroll: gpui::ScrollHandle,
    search_scroll: gpui::ScrollHandle,
    history_scroll: gpui::UniformListScrollHandle,
    _global_sub: Subscription,
    _global_replace_sub: Subscription,
    /// 设置页输入控件与下拉（持久 Entity，打开时不重建）。
    max_history_input: Entity<InputState>,
    json_indent_input: Entity<InputState>,
    accent_input: Entity<InputState>,
    /// 自定义强调色的取色器（仅 Custom 调色板下渲染）。
    accent_picker: Entity<ColorPickerState>,
    /// 强调色 HEX 输入是否非法（设置页内联提示）。
    accent_invalid: bool,
    language_select: Entity<SelectState<SearchableVec<String>>>,
    font_ui_select: Entity<SelectState<SearchableVec<String>>>,
    font_mono_select: Entity<SelectState<SearchableVec<String>>>,
    editor_font_size_select: Entity<SelectState<SearchableVec<String>>>,
    editor_tab_size_select: Entity<SelectState<SearchableVec<String>>>,
    editor_insert_spaces_select: Entity<SelectState<SearchableVec<String>>>,
    /// 系统字体列表是否已枚举（后台 DirectWrite；加载期间设置页仍可用）。
    fonts_loaded: bool,
    fonts_loading: bool,
    /// 持有后台字体枚举任务；字段本身只用于保活（丢弃即取消）。
    #[allow(dead_code)]
    fonts_task: Option<gpui::Task<()>>,
    _settings_subs: Vec<Subscription>,
    /// 强调色输入 / 取色器订阅（随 shell 生命周期）。
    _accent_subs: Vec<Subscription>,
    /// 更新检查：进行中标志、结果与后台任务。
    update_checking: bool,
    update_status: Option<UpdateStatus>,
    update_task: Option<gpui::Task<()>>,
    /// 自动安装：下载/验签/启动安装器期间置位；失败信息展示在更新弹窗。
    update_installing: bool,
    /// 下载百分比；`None` 表示服务器未给长度（不确定进度条）。
    update_progress: Option<u8>,
    /// 后台下载期间轮询进度并刷新界面的任务。
    update_progress_task: Option<gpui::Task<()>>,
    update_install_error: Option<String>,
}

impl QraftShell {
    /// 测试/多窗口注入入口；`prefs.json` 路径由调用方决定。
    #[allow(clippy::too_many_lines)]
    pub fn with_prefs(
        prefs: PrefsStore,
        shared: ShellShared,
        mode: WindowMode,
        window: &mut Window,
        cx: &mut Context<Self>,
        initial_tool: Option<Entity<ToolView>>,
    ) -> Self {
        crate::boot::startup::mark("shell:start");
        // 证据/开发覆盖：QRAFT_GPUI_THEME=light|dark 优先于 prefs.json；
        // 正式设置页写回 prefs.palette。
        let palette = std::env::var("QRAFT_GPUI_PALETTE").map_or_else(
            |_| match std::env::var("QRAFT_GPUI_THEME").as_deref() {
                Ok("dark") => PaletteId::Obsidian,
                Ok("light") => PaletteId::Daylight,
                _ => PaletteId::from_str(&prefs.data().palette),
            },
            |id| PaletteId::from_str(&id),
        );
        // 共享 `config.json` 的 `general.language` 是 Tauri / GPUI 共同的真相源；
        // 仅在缺失时回退 `prefs.json`，避免 Tauri 改英文后 GPUI 首启仍显示中文。
        let config = load_user_config(&qraft_runtime::paths::config_path());
        let lang = resolved_startup_language(&prefs.data().language, &config.general.language);
        let resolved_palette = palette.resolve(appearance_dark(window.appearance()));
        apply_theme(cx, resolved_palette);
        // 显式暗色调色板时同步 DWM 暗色，Mica 才不会透出亮底。
        crate::platform::apply_window_dark_mode(window, resolved_palette.is_dark());
        apply_typography(&prefs, cx);
        let scale = font_scale_factor(&prefs);
        window.set_rem_size(px(15.0 * scale));
        gpui::component::set_locale(lang.code());
        i18n::set_current(lang);
        crate::boot::startup::mark("shell:theme");

        crate::ui::tools::config::set_editor_font_size(config.editor.display.font_size);
        crate::state::actions::apply_config(cx, &config.shortcuts);
        // 自定义调色板启动时应用已保存的 accent；否则主题停留在生成物的默认蓝。
        if palette == PaletteId::Custom
            && let Some(value) = parse_accent_hex(&config.theme.accent_color)
        {
            apply_accent_tokens(Theme::global_mut(cx), value);
            sync_base(cx);
        }
        crate::boot::startup::mark("shell:config");
        // 首帧不枚举系统字体：设置页第一次打开时才展开下拉候选。
        let saved_ui_font = prefs.data().font_ui.clone();
        let saved_mono_font = prefs.data().font_mono.clone();

        let font_items = |first: &str, saved: &str| -> Vec<String> {
            let mut items = vec![first.to_string()];
            if !saved.is_empty() {
                items.push(saved.to_string());
            }
            items
        };
        let ui_font_items = font_items(i18n::t(lang, "settings.font_ui_default"), &saved_ui_font);
        let mono_font_items = font_items(
            i18n::t(lang, "settings.font_mono_default"),
            &saved_mono_font,
        );
        let ui_font_index = prefs.data().font_ui.is_empty().then_some(0).or_else(|| {
            ui_font_items
                .iter()
                .position(|item| item == &prefs.data().font_ui)
        });
        let mono_font_index = prefs.data().font_mono.is_empty().then_some(0).or_else(|| {
            mono_font_items
                .iter()
                .position(|item| item == &prefs.data().font_mono)
        });
        let language_items = vec!["简体中文".to_string(), "English".to_string()];
        let language_index = usize::from(lang == Lang::EnUs);

        let font_sizes: Vec<String> = ["11", "12", "13", "14", "15", "16", "18"]
            .iter()
            .map(ToString::to_string)
            .collect();
        let editor_font_size = config.editor.display.font_size.to_string();
        let font_size_index = font_sizes
            .iter()
            .position(|item| item == &editor_font_size)
            .unwrap_or(2);
        let tab_sizes: Vec<String> = ["2", "4", "8"].iter().map(ToString::to_string).collect();
        let editor_tab_size = config.editor.display.tab_size.to_string();
        let tab_size_index = tab_sizes
            .iter()
            .position(|item| item == &editor_tab_size)
            .unwrap_or(0);
        let confirm_on_clear_initial = config.general.confirm_on_clear;
        let json_indent_style = config
            .tool_prefs
            .get("json_formatter")
            .and_then(|value| value.get("values"))
            .and_then(|value| value.get("indent"))
            .cloned();
        let (json_use_tabs_initial, json_indent_initial) = match &json_indent_style {
            Some(serde_json::Value::Number(number)) => {
                (false, number.as_u64().unwrap_or(2).to_string())
            }
            Some(value) => (
                value
                    .get("useTabs")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false),
                value
                    .get("size")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(2)
                    .to_string(),
            ),
            None => (false, "2".to_string()),
        };

        let mut select = |items: Vec<String>, index: usize| {
            cx.new(|cx| {
                SelectState::new(
                    SearchableVec::new(items),
                    Some(IndexPath::default().row(index)),
                    window,
                    cx,
                )
            })
        };
        let language_select = select(language_items, language_index);
        let font_ui_select = select(ui_font_items, ui_font_index.unwrap_or(0));
        let font_mono_select = select(mono_font_items, mono_font_index.unwrap_or(0));
        let editor_font_size_select = select(font_sizes, font_size_index);
        let editor_tab_size_select = select(tab_sizes, tab_size_index);
        let spaces_label = i18n::t(lang, "settings.editor_indent_spaces");
        let editor_insert_spaces_select = select(
            vec![
                spaces_label.to_string(),
                i18n::t(lang, "settings.editor_indent_tabs").to_string(),
            ],
            usize::from(!config.editor.display.insert_spaces),
        );

        let max_history_input = cx.new(|cx| {
            let mut state = InputState::new(window, cx);
            state.set_value(config.general.max_history.to_string(), window, cx);
            state
        });
        let json_indent_input = cx.new(|cx| {
            let mut state = InputState::new(window, cx);
            state.set_value(json_indent_initial.clone(), window, cx);
            state
        });
        let accent_input = cx.new(|cx| {
            let mut state = InputState::new(window, cx);
            state.set_value(config.theme.accent_color.clone(), window, cx);
            state
        });
        let accent_picker = cx.new(|cx| ColorPickerState::new(window, cx));
        if let Some(accent) = parse_accent_hex(&config.theme.accent_color) {
            accent_picker.update(cx, |picker, cx| {
                picker.set_value(Hsla::from(gpui::rgb(accent)), window, cx);
            });
        }
        let accent_input_sub = cx.subscribe_in(
            &accent_input,
            window,
            |this: &mut Self, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.on_accent_input(window, cx);
                }
            },
        );
        let accent_picker_sub = cx.subscribe_in(
            &accent_picker,
            window,
            |this: &mut Self, _, event: &ColorPickerEvent, window, cx| {
                if let ColorPickerEvent::Change(Some(color)) = event {
                    let rgba = Rgba::from(*color);
                    let hex = format!(
                        "#{:02X}{:02X}{:02X}",
                        channel_byte(rgba.r),
                        channel_byte(rgba.g),
                        channel_byte(rgba.b)
                    );
                    this.accent_input.update(cx, |input, cx| {
                        input.set_value(hex, window, cx);
                    });
                    this.on_accent_input(window, cx);
                }
            },
        );
        let global_input = cx.new(|cx| {
            let placeholder = match default_search_mode() {
                SearchMode::Text => "chrome.search_dialog.placeholder_text",
                SearchMode::Feature => "chrome.search_dialog.placeholder_global",
            };
            InputState::new(window, cx).placeholder(i18n::t(lang, placeholder))
        });
        let global_replace_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "chrome.search_dialog.replace_placeholder"))
        });
        let global_sub = cx.subscribe(&global_input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.global_query = this.global_input.read(cx).value().to_string();
                this.global_selection = 0;
                this.global_loaded = MATCH_BATCH_SIZE;
                this.refresh_region(RegionKind::Overlay, cx);
            }
        });
        let global_replace_sub = cx.subscribe(
            &global_replace_input,
            |_this, _, _event: &InputEvent, _cx| {},
        );
        crate::boot::startup::mark("shell:controls");

        let default_ui_font = i18n::t(lang, "settings.font_ui_default");
        let default_mono_font = i18n::t(lang, "settings.font_mono_default");
        let settings_subs = vec![
            cx.subscribe(
                &font_ui_select,
                move |this, _, event: &SelectEvent<SearchableVec<String>>, cx| {
                    if let SelectEvent::Confirm(Some(value)) = event {
                        let name = if value == default_ui_font {
                            String::new()
                        } else {
                            value.clone()
                        };
                        this.set_fonts(Some(name), None, None, None, cx);
                    }
                },
            ),
            cx.subscribe(
                &font_mono_select,
                move |this, _, event: &SelectEvent<SearchableVec<String>>, cx| {
                    if let SelectEvent::Confirm(Some(value)) = event {
                        let name = if value == default_mono_font {
                            String::new()
                        } else {
                            value.clone()
                        };
                        this.set_fonts(None, Some(name), None, None, cx);
                    }
                },
            ),
            cx.subscribe_in(
                &language_select,
                window,
                |this, _, event: &SelectEvent<SearchableVec<String>>, window, cx| {
                    if let SelectEvent::Confirm(Some(value)) = event {
                        let lang = if value == "English" {
                            Lang::EnUs
                        } else {
                            Lang::ZhCn
                        };
                        this.set_language(lang, window, cx);
                        this.set_config_value(
                            "general.language",
                            serde_json::Value::String(lang.code().to_string()),
                            window,
                            cx,
                        );
                    }
                },
            ),
            cx.subscribe_in(
                &editor_font_size_select,
                window,
                |this, _, event: &SelectEvent<SearchableVec<String>>, window, cx| {
                    if let SelectEvent::Confirm(Some(value)) = event
                        && let Ok(size) = value.parse::<u32>()
                    {
                        this.set_editor_display(
                            "fontSize",
                            serde_json::Value::from(size),
                            window,
                            cx,
                        );
                    }
                },
            ),
            cx.subscribe_in(
                &editor_tab_size_select,
                window,
                |this, _, event: &SelectEvent<SearchableVec<String>>, window, cx| {
                    if let SelectEvent::Confirm(Some(value)) = event
                        && let Ok(size) = value.parse::<u32>()
                    {
                        this.set_editor_display(
                            "tabSize",
                            serde_json::Value::from(size),
                            window,
                            cx,
                        );
                    }
                },
            ),
            cx.subscribe_in(
                &editor_insert_spaces_select,
                window,
                move |this, _, event: &SelectEvent<SearchableVec<String>>, window, cx| {
                    if let SelectEvent::Confirm(Some(value)) = event {
                        this.set_editor_display(
                            "insertSpaces",
                            serde_json::Value::from(value == spaces_label),
                            window,
                            cx,
                        );
                    }
                },
            ),
        ];

        let search = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "chrome.sidebar.search_placeholder"))
        });
        let palette_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(i18n::t(lang, "chrome.palette.placeholder"))
        });

        let search_sub = cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.search_query = this.search.read(cx).value().to_string();
                this.refresh_region(RegionKind::Navigation, cx);
            }
        });
        let palette_sub = cx.subscribe(&palette_input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.palette_query = this.palette_input.read(cx).value().to_string();
                this.palette_selection = 0;
                this.palette_selection_active = false;
                this.refresh_region(RegionKind::Overlay, cx);
            }
        });

        let (view, current_tool) = match mode {
            WindowMode::Main => (View::Welcome, None),
            WindowMode::Popout(id) => (View::Tool, catalog::find(id)),
        };
        let overlay_focus = cx.focus_handle();
        let root_focus = cx.focus_handle();
        let history_focus = cx.focus_handle().tab_stop(true);
        let popout_id = match mode {
            WindowMode::Popout(id) => Some(id),
            WindowMode::Main => None,
        };

        let mut shell = Self {
            view,
            current_tool,
            lang,
            palette,
            sidebar_collapsed: prefs.data().sidebar_collapsed,
            sidebar_visual_width: if prefs.data().sidebar_collapsed {
                crate::ui::sidebar::SIDEBAR_COLLAPSED
            } else {
                crate::ui::sidebar::SIDEBAR_WIDTH
            },
            sidebar_transition: None,
            row_focus: std::cell::RefCell::new(HashMap::new()),
            sidebar_nav: std::cell::RefCell::new(Vec::new()),
            search,
            palette_input,
            search_query: String::new(),
            palette_query: String::new(),
            palette_selection: 0,
            palette_selection_active: false,
            overlay: None,
            overlay_focus,
            overlay_return_focus: None,
            window_active: window.is_window_active(),
            root_focus,
            settings_rect: None,
            about_rect: None,
            overlay_drag: None,
            overlay_leaving: None,
            overlay_exit_epoch: 0,
            tool_view: None,
            page_epoch: 0,
            tool_views: HashMap::new(),
            tool_view_order: Vec::new(),
            card_hover: HashMap::new(),
            card_icon_plays: HashMap::new(),
            card_hover_refreshing: None,
            regions: Regions::default(),
            history: Arc::new(Vec::new()),
            history_loading: false,
            history_task: None,
            history_selection: 0,
            history_focus,
            clipboard: Vec::new(),
            clipboard_text: String::new(),
            clipboard_task: None,
            handoff: None,
            toasts: Vec::new(),
            toast_seq: 0,
            mode,
            surface_translucent: matches!(
                crate::platform::window_background(),
                gpui::WindowBackgroundAppearance::MicaBackdrop
            ),
            window_handle: window.window_handle(),
            window_maximized: window.is_maximized(),
            tracked: false,
            _search_sub: search_sub,
            _palette_sub: palette_sub,
            bounds_sub: None,
            activation_sub: None,
            appearance_sub: None,
            config,
            fonts: Vec::new(),
            settings_menu: match std::env::var("QRAFT_GPUI_SETTINGS_MENU").as_deref() {
                Ok("font") => SettingsMenu::Font,
                Ok("general") => SettingsMenu::General,
                Ok("tools") => SettingsMenu::Tools,
                Ok("shortcuts") => SettingsMenu::Shortcuts,
                _ => SettingsMenu::Theme,
            },
            confirm_on_clear: confirm_on_clear_initial,
            settings_highlight: false,
            settings_error: None,
            settings_anchor: None,
            json_use_tabs: json_use_tabs_initial,
            settings_tools_tab: ToolsTab::Editor,
            capturing_shortcut: None,
            shortcut_draft: None,
            about_section: match std::env::var("QRAFT_GPUI_ABOUT_SECTION").as_deref() {
                Ok("changelog") => AboutSection::Changelog,
                Ok("licenses") => AboutSection::Licenses,
                Ok("components") => AboutSection::Components,
                Ok("capabilities") => AboutSection::Capabilities,
                _ => AboutSection::Info,
            },
            about_expanded: Some(0),
            about_components_rust: false,
            about_component_expanded: None,
            global_input,
            global_replace_input,
            global_query: String::new(),
            global_mode: default_search_mode(),
            global_selection: 0,
            global_loaded: MATCH_BATCH_SIZE,
            global_show_replace: false,
            global_case_sensitive: false,
            global_regex: false,
            global_whole_word: false,
            text_cache: std::cell::RefCell::new(None),
            settings_scroll: gpui::ScrollHandle::default(),
            sidebar_scroll: gpui::ScrollHandle::default(),
            rail_scroll: gpui::ScrollHandle::default(),
            welcome_scroll: gpui::ScrollHandle::default(),
            extensions_scroll: gpui::ScrollHandle::default(),
            palette_scroll: gpui::ScrollHandle::default(),
            search_scroll: gpui::ScrollHandle::default(),
            history_scroll: gpui::UniformListScrollHandle::default(),
            _global_sub: global_sub,
            _global_replace_sub: global_replace_sub,
            max_history_input,
            json_indent_input,
            accent_input,
            accent_picker,
            accent_invalid: false,
            language_select,
            font_ui_select,
            font_mono_select,
            editor_font_size_select,
            editor_tab_size_select,
            editor_insert_spaces_select,
            fonts_loaded: false,
            fonts_loading: false,
            fonts_task: None,
            _settings_subs: settings_subs,
            _accent_subs: vec![accent_input_sub, accent_picker_sub],
            update_checking: false,
            update_status: None,
            update_task: None,
            update_installing: false,
            update_progress: None,
            update_progress_task: None,
            update_install_error: None,
            prefs,
            shared,
        };
        crate::boot::startup::mark("shell:struct");
        shell.track_window(window, cx);
        crate::boot::startup::mark("shell:track-window");
        // 与 Tauri 一致：窗口重新激活时重跑剪贴板智能检测并重显建议条。
        shell.activation_sub = Some(cx.observe_window_activation(window, |this, window, cx| {
            let active = window.is_window_active();
            this.window_active = active;
            // 窗口失焦/最小化时暂停当前工具的后台轮询，重新激活时恢复；
            // 浮层遮住工具时由 open/close_overlay 负责暂停与恢复。
            if this.view == View::Tool
                && this.overlay.is_none()
                && let Some(view) = this.tool_view.clone()
            {
                view.update(cx, |view, cx| view.set_active(active, window, cx));
            }
            if active {
                // 系统「减少动画」可能在使用期间被切换：激活时重读一次。
                let app: &mut gpui::App = cx;
                gpui::base::apply_system_reduce_motion(app);
                this.refresh_clipboard_on_activation(window, cx);
            }
        }));
        if let Some((id, view)) = popout_id.zip(initial_tool) {
            shell.tool_views.insert(id, view);
        }
        if let Some(id) = popout_id {
            let view = shell.ensure_tool_view(id, window, cx);
            shell.tool_view = Some(view);
        }
        if popout_id.is_none() {
            // popout 关闭后由共享钩子通知主窗恢复工具视图。
            let weak = cx.entity().downgrade();
            *shell.shared.popout_closed_hook.borrow_mut() = Some(Box::new(move |app| {
                let _ = weak.update(app, Self::reconcile_popouts);
            }));

            // 关闭主窗前同步落盘编辑器工作区，避免最后约 2 秒的编辑丢失。
            let weak = cx.entity().downgrade();
            *shell.shared.close_flush_hook.borrow_mut() = Some(Box::new(move |app| {
                let _ = weak.update(app, Self::flush_workspace);
            }));
        }

        // 与 Tauri 一致：智能检测是 opt-in，关闭时零剪贴板读取。
        if !shell.is_popout() && shell.is_smart_detection_enabled() {
            shell.start_clipboard_watch(window, cx);
        }
        if !shell.is_popout() {
            shell.start_forward_watch(window, cx);
        }

        // 文件关联/命令行：按扩展名路由到文档工具，其余进文本编辑器。
        // 多文件启动时全部交给 open_path；文本编辑器会各自开 Tab，单文档工具
        // 保留最后一个（与当前单文档模型一致）。
        for path in crate::boot::pending::take() {
            shell.open_path(path, window, cx);
        }

        // 证据/开发覆盖：启动即进入指定工具或浮层，截图脚本不必抢焦点。
        if let Ok(id) = std::env::var("QRAFT_GPUI_TOOL")
            && let Some(entry) = catalog::find(&id)
            && !catalog::is_cut(entry.id)
        {
            let view = shell.ensure_tool_view(entry.id, window, cx);
            shell.current_tool = Some(entry);
            shell.view = View::Tool;
            shell.tool_view = Some(view);
        }
        if let Ok(overlay) = std::env::var("QRAFT_GPUI_OVERLAY") {
            let overlay = match overlay.as_str() {
                "palette" => Some(Overlay::CommandPalette),
                "settings" => Some(Overlay::Settings),
                "about" => Some(Overlay::About),
                "search" => Some(Overlay::Search),
                _ => None,
            };
            // 与设置按钮同一路径：证据/开发直接开设置页时也补全字体列表。
            if matches!(overlay, Some(Overlay::Settings)) {
                shell.ensure_fonts_loaded(window, cx);
            }
            shell.overlay = overlay;
        }
        crate::boot::startup::mark("shell:initial-view");
        // 证据/开发：启动即聚焦指定行（工具卡/主题卡等），用于截图核对焦点环。
        if let Ok(key) = std::env::var("QRAFT_GPUI_FOCUS") {
            let focus = shell.row_focus(key.clone(), cx);
            focus.focus(window, cx);
            // 首帧元素尚未挂载焦点句柄时再聚焦一次，并通知重绘焦点环。
            let handle = window.window_handle();
            cx.spawn_in(window, async move |this, async_cx| {
                async_cx
                    .background_executor()
                    .timer(std::time::Duration::from_millis(200))
                    .await;
                let _ = handle.update(async_cx, |_, window, cx| {
                    let _ = this.update(cx, |shell, cx| {
                        let focus = shell.row_focus(key, cx);
                        focus.focus(window, cx);
                        cx.notify();
                    });
                });
            })
            .detach();
        }
        // 证据/开发：启动即发起更新检查（网络失败也会显示失败态）。
        if std::env::var("QRAFT_GPUI_CHECK_UPDATE").is_ok() {
            shell.check_update(window, cx);
        }
        // 证据/开发：首帧后自动打开当前工具的 popout（验证共享实体与回写）。
        if std::env::var("QRAFT_GPUI_POPOUT").is_ok() && popout_id.is_none() {
            let handle = window.window_handle();
            cx.spawn_in(window, async move |this, async_cx| {
                async_cx
                    .background_executor()
                    .timer(std::time::Duration::from_millis(600))
                    .await;
                let _ = handle.update(async_cx, |_, window, cx| {
                    let _ = this.update(cx, |shell, cx| {
                        shell.open_popout_current(window, cx);
                    });
                });
            })
            .detach();
        }
        if !shell.is_popout() && std::env::var_os("QRAFT_GPUI_CYCLE_TOOLS").is_some() {
            Self::start_cycle_watch(window, cx);
        }

        if !shell.is_popout() {
            if shell.overlay.is_some() {
                let handle = shell.overlay_focus.clone();
                window.focus(&handle, cx);
            } else {
                shell.focus_root(window, cx);
            }
        }
        crate::boot::startup::mark("shell:ready");
        // 每个窗口（主窗 / popout）都登记 Toast 接收方，按活动窗口路由。
        crate::ui::toast_bus::install(window.window_handle(), cx.entity().downgrade(), cx);
        shell
    }

    pub const fn current_tool(&self) -> Option<&'static Entry> {
        self.current_tool
    }

    pub const fn lang(&self) -> Lang {
        self.lang
    }

    pub const fn sidebar_collapsed(&self) -> bool {
        self.sidebar_collapsed
    }

    /// 侧栏宽度过渡状态：`(epoch, from_width)`；`None` 表示直接使用目标宽度。
    #[cfg(test)]
    pub const fn sidebar_transition(&self) -> Option<(u64, f32)> {
        self.sidebar_transition
    }

    pub const fn view(&self) -> View {
        self.view
    }

    pub fn search_query(&self) -> &str {
        &self.search_query
    }

    pub const fn palette_selection(&self) -> usize {
        self.palette_selection
    }

    pub const fn palette_selection_active(&self) -> bool {
        self.palette_selection_active
    }

    pub const fn overlay(&self) -> Option<Overlay> {
        self.overlay
    }

    /// 正在播放退场动画的浮层（渲染与测试使用；逻辑上已关闭）。
    #[allow(dead_code)] // 无头测试断言退场槽位
    pub const fn overlay_leaving(&self) -> Option<Overlay> {
        self.overlay_leaving
    }

    pub const fn overlay_focus(&self) -> &gpui::FocusHandle {
        &self.overlay_focus
    }

    /// 设置 / 关于浮层的当前矩形；其它浮层固定居中，返回 `None`。
    pub fn overlay_rect(&self, overlay: Overlay, viewport: (f32, f32)) -> Option<OverlayRect> {
        let (default_size, min_size, stored) = match overlay {
            Overlay::Settings => (
                crate::ui::settings::DEFAULT_SIZE,
                crate::ui::settings::MIN_SIZE,
                self.settings_rect,
            ),
            Overlay::About => (
                crate::ui::about::DEFAULT_SIZE,
                crate::ui::about::MIN_SIZE,
                self.about_rect,
            ),
            Overlay::CommandPalette | Overlay::Search => return None,
        };
        Some(
            stored
                .unwrap_or_else(|| OverlayRect::centered(viewport, default_size, min_size))
                .clamped(viewport, min_size),
        )
    }

    /// 标题栏按下：记录拖动起点与当前矩形。
    pub fn begin_overlay_move(
        &mut self,
        overlay: Overlay,
        position: Point<gpui::Pixels>,
        viewport: (f32, f32),
        cx: &mut Context<Self>,
    ) {
        if let Some(rect) = self.overlay_rect(overlay, viewport) {
            self.overlay_drag = Some(OverlayDrag {
                corner: None,
                start: position,
                rect,
            });
            cx.notify();
        }
    }

    /// 四角手柄按下：记录缩放方向与当前矩形。
    pub fn begin_overlay_resize(
        &mut self,
        overlay: Overlay,
        corner: OverlayCorner,
        position: Point<gpui::Pixels>,
        viewport: (f32, f32),
        cx: &mut Context<Self>,
    ) {
        if let Some(rect) = self.overlay_rect(overlay, viewport) {
            self.overlay_drag = Some(OverlayDrag {
                corner: Some(corner),
                start: position,
                rect,
            });
            cx.notify();
        }
    }

    /// 指针移动：按拖动 / 缩放模式更新当前浮层矩形并重绘。
    pub fn update_overlay_drag(
        &mut self,
        position: Point<gpui::Pixels>,
        viewport: (f32, f32),
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = self.overlay_drag else {
            return;
        };
        let Some(overlay) = self.overlay else {
            self.overlay_drag = None;
            return;
        };
        let Some(min_size) = overlay_min_size(overlay) else {
            return;
        };
        let delta = (
            (position.x - drag.start.x).as_f32(),
            (position.y - drag.start.y).as_f32(),
        );
        let rect = match drag.corner {
            None => moved_rect(drag.rect, delta, viewport, min_size),
            Some(corner) => resized_rect(drag.rect, corner, delta, viewport, min_size),
        };
        match overlay {
            Overlay::Settings => self.settings_rect = Some(rect),
            Overlay::About => self.about_rect = Some(rect),
            Overlay::CommandPalette | Overlay::Search => {}
        }
        cx.notify();
    }

    /// 当前是否有浮层拖动 / 缩放在进行。
    pub const fn is_overlay_dragging(&self) -> bool {
        self.overlay_drag.is_some()
    }

    /// 指针抬起 / 关闭浮层：结束拖动。
    pub fn end_overlay_drag(&mut self, cx: &mut Context<Self>) {
        if self.overlay_drag.take().is_some() {
            cx.notify();
        }
    }

    pub const fn tool_view(&self) -> Option<&Entity<ToolView>> {
        self.tool_view.as_ref()
    }

    /// 关闭窗口前把当前工具（文本编辑器）的工作区同步落盘。
    fn flush_workspace(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = self.tool_view.clone() {
            view.update(cx, super::tools::ToolView::flush_workspace);
        }
    }

    /// 全局 Ctrl+Enter：转发给当前工具视图。
    pub fn tool_shortcut_execute(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.tool_view.clone() else {
            return;
        };
        view.update(cx, |view, cx| view.shortcut_execute(window, cx));
    }

    /// 全局 Ctrl+L：转发给当前工具视图。
    pub fn tool_shortcut_clear_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.tool_view.clone() else {
            return;
        };
        view.update(cx, |view, cx| view.shortcut_clear_input(window, cx));
    }

    /// 全局 Ctrl+Shift+C：转发给当前工具视图。
    pub fn tool_shortcut_copy_output(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.tool_view.clone() else {
            return;
        };
        view.update(cx, ToolView::shortcut_copy_output);
    }

    /// 全局 Ctrl+V：只转发给图片类工具（剪贴板无图片时工具内部提示）。
    pub fn tool_shortcut_paste_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.tool_view.clone() else {
            return;
        };
        let lang = self.lang;
        view.update(cx, |view, cx| view.shortcut_paste_image(lang, window, cx));
    }

    /// 命名风格启用列表与循环顺序；空配置回退 Tauri 默认。
    fn naming_lists(&self) -> (Vec<String>, Vec<String>) {
        let config = &self.config.editor.naming_convention;
        let enabled = if config.enabled.is_empty() {
            naming::DEFAULT_ENABLED
                .iter()
                .map(|value| (*value).to_string())
                .collect()
        } else {
            config.enabled.clone()
        };
        let order = if config.order.is_empty() {
            naming::DEFAULT_ORDER
                .iter()
                .map(|value| (*value).to_string())
                .collect()
        } else {
            config.order.clone()
        };
        (enabled, order)
    }

    /// 设置页读取：命名风格启用列表。
    pub fn naming_enabled(&self) -> Vec<String> {
        self.naming_lists().0
    }

    /// 设置页读取：命名风格循环顺序。
    pub fn naming_order(&self) -> Vec<String> {
        self.naming_lists().1
    }

    /// 设置页：启用 / 停用一种命名风格并持久化。
    pub fn toggle_naming_enabled(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (mut enabled, order) = self.naming_lists();
        if let Some(index) = enabled.iter().position(|value| value == id) {
            enabled.remove(index);
        } else {
            enabled.push(id.to_string());
        }
        self.save_naming(&enabled, &order, window, cx);
    }

    /// 设置页：调整循环顺序（up/down）并持久化。
    pub fn move_naming_order(
        &mut self,
        index: usize,
        delta: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (enabled, mut order) = self.naming_lists();
        let Some(target) = index.checked_add_signed(delta) else {
            return;
        };
        if target >= order.len() || target == index {
            return;
        }
        order.swap(index, target);
        self.save_naming(&enabled, &order, window, cx);
    }

    fn save_naming(
        &mut self,
        enabled: &[String],
        order: &[String],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.config
            .editor
            .naming_convention
            .enabled
            .clone_from(&enabled.to_vec());
        self.config
            .editor
            .naming_convention
            .order
            .clone_from(&order.to_vec());
        self.set_config_value(
            "editor.namingConvention",
            serde_json::json!({ "enabled": enabled, "order": order }),
            window,
            cx,
        );
        cx.notify();
    }

    /// 全局「切换字符命名风格」：转发给当前文本编辑器。
    pub fn tool_cycle_naming_case(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.tool_view.clone() else {
            return;
        };
        let (enabled, order) = self.naming_lists();
        view.update(cx, |view, cx| {
            view.editor_cycle_naming_case(&enabled, &order, window, cx);
        });
    }

    /// 全局「切换大小写」：转发给当前文本编辑器。
    pub fn tool_toggle_case(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.tool_view.clone() else {
            return;
        };
        view.update(cx, |view, cx| view.editor_toggle_case(window, cx));
    }

    /// F7 / Shift+F7：文本比较差异导航。
    pub fn tool_diff_navigate(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(view) = self.tool_view.clone() else {
            return;
        };
        view.update(cx, |view, cx| view.compare_navigate(forward, cx));
    }

    /// 取常驻的工具视图；首次打开时创建并缓存。
    ///
    /// 缓存上限 `TOOL_VIEW_CACHE_CAP`：优先淘汰最久未用且可安全丢弃的视图。
    /// 当前工具、popout 中的工具与文本编辑器（全局搜索直接读取其实体）不淘汰。
    fn ensure_tool_view(
        &mut self,
        id: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<ToolView> {
        if let Some(view) = self.tool_views.get(id).cloned() {
            self.touch_tool_view(id);
            return view;
        }
        self.evict_tool_views();
        let lang = self.lang;
        let view = cx.new(|cx| ToolView::create(id, lang, window, cx));
        self.tool_views.insert(id, view.clone());
        self.touch_tool_view(id);
        view
    }

    /// 把工具视图移到 LRU 队尾。
    fn touch_tool_view(&mut self, id: &'static str) {
        self.tool_view_order.retain(|entry| *entry != id);
        self.tool_view_order.push(id);
    }

    /// 淘汰最久未用的可丢弃视图；没有可淘汰项时提前停止。
    fn evict_tool_views(&mut self) {
        while self.tool_views.len() >= TOOL_VIEW_CACHE_CAP {
            let Some(index) = self
                .tool_view_order
                .iter()
                .position(|id| self.can_evict_tool_view(id))
            else {
                break;
            };
            let id = self.tool_view_order.remove(index);
            self.tool_views.remove(id);
        }
    }

    /// 当前工具、popout 工具与文本编辑器不能丢：前者正在显示，后者持有
    /// 编辑器 Tab/未保存缓冲，且全局搜索直接读取其实体。
    fn can_evict_tool_view(&self, id: &'static str) -> bool {
        if id == "text_editor" {
            return false;
        }
        if self.current_tool.is_some_and(|entry| entry.id == id) {
            return false;
        }
        !self.shared.popouts.borrow().contains_key(id)
    }

    pub const fn palette(&self) -> PaletteId {
        self.palette
    }

    pub const fn search_input(&self) -> &Entity<InputState> {
        &self.search
    }

    pub const fn palette_input(&self) -> &Entity<InputState> {
        &self.palette_input
    }

    #[cfg(test)]
    pub fn search_handle(&self, cx: &gpui::App) -> gpui::FocusHandle {
        self.search.read(cx).focus_handle(cx)
    }

    #[cfg(test)]
    pub fn cached_tool_ids(&self) -> Vec<&'static str> {
        let mut ids = self.tool_views.keys().copied().collect::<Vec<_>>();
        ids.sort_unstable();
        ids
    }

    #[cfg(test)]
    pub const fn page_epoch_value(&self) -> u64 {
        self.page_epoch
    }

    pub const fn is_popout(&self) -> bool {
        matches!(self.mode, WindowMode::Popout(_))
    }

    /// 全局快捷键 / 工具动作是否可执行：popout 不挂这些动作，浮层打开时
    /// 也不得穿透（导航、执行、清空输入等会改到被遮住的页面）。
    const fn can_run_global_actions(&self) -> bool {
        !self.is_popout() && self.overlay.is_none()
    }

    pub(crate) const fn settings_scroll(&self) -> &gpui::ScrollHandle {
        &self.settings_scroll
    }

    pub(crate) const fn sidebar_scroll(&self) -> &gpui::ScrollHandle {
        &self.sidebar_scroll
    }

    pub(crate) const fn rail_scroll(&self) -> &gpui::ScrollHandle {
        &self.rail_scroll
    }

    pub(crate) const fn welcome_scroll(&self) -> &gpui::ScrollHandle {
        &self.welcome_scroll
    }

    pub(crate) const fn extensions_scroll(&self) -> &gpui::ScrollHandle {
        &self.extensions_scroll
    }

    pub(crate) const fn palette_scroll(&self) -> &gpui::ScrollHandle {
        &self.palette_scroll
    }

    pub(crate) const fn search_scroll(&self) -> &gpui::ScrollHandle {
        &self.search_scroll
    }

    pub(crate) const fn history_scroll(&self) -> &gpui::UniformListScrollHandle {
        &self.history_scroll
    }

    /// 工具卡当前悬停进度（0 = 静止，1 = 悬停终态）。
    pub(crate) fn card_hover_value(&self, id: &'static str) -> f32 {
        let Some(transition) = self.card_hover.get(&id) else {
            return 0.;
        };
        #[cfg(test)]
        {
            transition.target()
        }
        #[cfg(not(test))]
        {
            transition.current(std::time::Instant::now())
        }
    }

    /// 窗口是否使用 Mica 半透明表面。
    pub const fn surface_translucent(&self) -> bool {
        self.surface_translucent
    }

    /// 取（或创建）一个可 Tab 聚焦的行焦点句柄；侧栏/设置/关于共用。
    pub fn row_focus(&self, key: impl Into<String>, cx: &gpui::App) -> gpui::FocusHandle {
        let key = key.into();
        let mut handles = self.row_focus.borrow_mut();
        handles
            .entry(key)
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }

    /// 登记侧栏可见行顺序（每帧渲染期回填，方向键导航用）。
    pub(crate) fn set_sidebar_nav(&self, items: Vec<SidebarNavItem>) {
        *self.sidebar_nav.borrow_mut() = items;
    }

    /// 行内方向键（无修饰键）在侧栏可见行间移动焦点；返回是否已处理。
    ///
    /// 带 Ctrl/Alt/Shift 的组合留给行自身（如未来的批量选择），不参与导航。
    pub(crate) fn row_navigates(
        &self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let modifiers = event.keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.shift || modifiers.platform {
            return false;
        }
        self.navigate_sidebar(&event.keystroke.key, window, cx)
    }

    /// 侧栏方向键导航：Up/Down/Home/End/PageUp/PageDown 在可见行间移动焦点。
    ///
    /// 语义对齐 Argus 列表：越界钳制不循环，移动后把行滚入可视区；返回
    /// `false` 表示该键未处理，交给行的 Enter/Space/Tab 逻辑。
    pub(crate) fn navigate_sidebar(
        &self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !matches!(key, "up" | "down" | "home" | "end" | "pageup" | "pagedown") {
            return false;
        }
        let items = self.sidebar_nav.borrow().clone();
        if items.is_empty() {
            return false;
        }
        let last = items.len() - 1;
        let current = items.iter().position(|item| {
            self.row_focus(item.focus_key.clone(), cx)
                .is_focused(window)
        });
        // 焦点不在任何行上（例如刚点过空白处）：向下/翻页落在首行，向上落在末行。
        let Some(index) = current else {
            let index = match key {
                "up" | "pageup" | "end" => last,
                _ => 0,
            };
            self.focus_sidebar_row(&items[index], window, cx);
            return true;
        };
        // 可视页步长：行高 32px + 2px 间距，留一行重叠便于上下文连续。
        let page = {
            let height = f32::from(self.sidebar_scroll.bounds().size.height);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            // 高度为非负像素，行数远小于 usize::MAX
            let rows = (height / 34.).floor() as usize;
            rows.saturating_sub(1).max(1)
        };
        let next = match key {
            "up" => index.saturating_sub(1),
            "down" => (index + 1).min(last),
            "home" => 0,
            "end" => last,
            "pageup" => index.saturating_sub(page),
            _ => (index + page).min(last),
        };
        self.focus_sidebar_row(&items[next], window, cx);
        true
    }

    /// 聚焦侧栏行并把滚动容器内的行滚入可视区。
    fn focus_sidebar_row(
        &self,
        item: &SidebarNavItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let handle = self.row_focus(item.focus_key.clone(), cx);
        window.focus(&handle, cx);
        if let Some(index) = item.list_index {
            self.sidebar_scroll.scroll_to_item(index);
        }
    }

    /// 从侧栏搜索框把焦点移到列表首行（Argus：↓ 离开搜索框进入列表）。
    pub(crate) fn focus_first_sidebar_row(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let items = self.sidebar_nav.borrow().clone();
        let Some(item) = items.iter().find(|item| item.list_index.is_some()) else {
            return false;
        };
        self.focus_sidebar_row(item, window, cx);
        true
    }

    /// 当前工具是否有独立窗口打开（主窗据此显示占位并让出实体渲染权）。
    pub fn current_tool_popout_open(&self) -> bool {
        self.current_tool
            .is_some_and(|entry| self.shared.popouts.borrow().contains_key(entry.id))
    }

    pub fn is_favorite(&self, id: &str) -> bool {
        self.prefs.data().is_favorite(id)
    }

    pub fn favorites(&self) -> &[String] {
        &self.prefs.data().favorites
    }

    pub fn recents(&self) -> &[String] {
        &self.prefs.data().recents
    }

    /// 收藏工具条目（保留收藏顺序，忽略已不存在的 id）。
    pub fn favorite_entries(&self) -> Vec<&'static Entry> {
        self.favorites()
            .iter()
            .filter_map(|id| catalog::find(id))
            .filter(|entry| !catalog::is_cut(entry.id) && entry.id != catalog::DEFAULT_TOOL_ID)
            .collect()
    }

    pub fn is_category_expanded(&self, category: &str) -> bool {
        self.prefs
            .data()
            .expanded_categories
            .iter()
            .any(|id| id == category)
    }

    pub fn toggle_category(&mut self, category: &'static str, cx: &mut Context<Self>) {
        let expanded = &mut self.prefs.data_mut().expanded_categories;
        if let Some(index) = expanded.iter().position(|id| id == category) {
            expanded.remove(index);
        } else {
            expanded.push(category.to_string());
        }
        self.prefs.save_async();
        self.refresh_region(RegionKind::Navigation, cx);
    }

    pub fn expand_category(&mut self, category: &'static str, cx: &mut Context<Self>) {
        if !self.is_category_expanded(category) {
            self.prefs
                .data_mut()
                .expanded_categories
                .push(category.to_string());
            self.prefs.save_async();
            cx.notify();
        }
    }

    /// 收藏排序：在当前收藏列表中上移/下移一位。
    pub fn move_favorite(&mut self, id: &str, delta: isize, cx: &mut Context<Self>) {
        let favorites = &mut self.prefs.data_mut().favorites;
        let Some(index) = favorites.iter().position(|item| item == id) else {
            return;
        };
        let next = index.saturating_add_signed(delta);
        if next < favorites.len() && next != index {
            favorites.swap(index, next);
            self.prefs.save_async();
            cx.notify();
        }
    }

    pub const fn is_smart_detection_enabled(&self) -> bool {
        self.prefs.data().smart_detection
    }

    pub fn set_smart_detection(
        &mut self,
        enabled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.prefs.data_mut().smart_detection = enabled;
        self.prefs.save_async();
        if enabled {
            self.start_clipboard_watch(window, cx);
        } else {
            self.clipboard_task = None;
            self.clipboard.clear();
            self.clipboard_text.clear();
            // Content 是 cached view：不刷新时关闭检测后建议条仍留在画面上。
            self.refresh_region(RegionKind::Content, cx);
        }
        cx.notify();
    }

    pub fn search_results(&self) -> Vec<&'static Entry> {
        catalog::search_catalog(&self.search_query)
    }

    pub fn palette_results(&self) -> Vec<&'static Entry> {
        catalog::search_catalog(&self.palette_query)
    }

    /// 命令面板当前查询（供高亮命中拆分）。
    pub fn palette_query(&self) -> &str {
        &self.palette_query
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        let from = self.sidebar_visual_width;
        self.sidebar_collapsed = !self.sidebar_collapsed;
        let target = if self.sidebar_collapsed {
            crate::ui::sidebar::SIDEBAR_COLLAPSED
        } else {
            crate::ui::sidebar::SIDEBAR_WIDTH
        };
        // 减少动效：直接切换；否则用单调 epoch 触发一次 167ms 宽度过渡。
        self.sidebar_transition = if cx.reduce_motion() {
            None
        } else {
            let epoch = self.sidebar_transition.map_or(1, |(epoch, _)| epoch + 1);
            Some((epoch, from))
        };
        if cfg!(test) || cx.reduce_motion() {
            // 无头测试不等待逐帧动画；直接落终态。
            self.sidebar_visual_width = target;
        }
        self.prefs.data_mut().sidebar_collapsed = self.sidebar_collapsed;
        self.prefs.save_async();
        // 侧栏是独立缓存区域；折叠动画期间由壳层逐帧插值导航区域宽度，
        // 缓存区域不会跟随子元素动画自行改变布局。
        self.refresh_region(RegionKind::Navigation, cx);
        self.refresh_region(RegionKind::Content, cx);
        cx.notify();
        if self.sidebar_transition.is_some() && !cfg!(test) {
            const FRAMES: u8 = 12;
            const FRAMES_F: f32 = 12.;

            let handle = self.window_handle;
            cx.spawn(async move |this, cx| {
                let ease = gpui::ease_out_quint();
                let step = crate::ui::motion::SIDEBAR_COLLAPSE / u32::from(FRAMES);
                for frame in 1..=FRAMES {
                    cx.background_executor().timer(step).await;
                    let progress = ease(f32::from(frame) / FRAMES_F);
                    let ok = handle.update(cx, |_, _, cx| {
                        this.update(cx, |this, cx| {
                            this.sidebar_visual_width = (target - from).mul_add(progress, from);
                            cx.notify();
                        })
                        .is_ok()
                    });
                    if ok.is_err() {
                        return;
                    }
                }
                let _ = this.update(cx, |this, cx| {
                    this.sidebar_visual_width = target;
                    this.sidebar_transition = None;
                    this.refresh_region(RegionKind::Navigation, cx);
                    this.refresh_region(RegionKind::Content, cx);
                    cx.notify();
                });
            })
            .detach();
        }
    }

    pub fn open_tool(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        if catalog::is_cut(id) {
            return;
        }
        // 卡片随页面切换卸载，不会补发 hover-out；清掉悬停进度，返回时从静止开始。
        self.reset_card_hover();
        if let Some(previous) = self.tool_view.clone() {
            previous.update(cx, |view, cx| view.set_active(false, window, cx));
        }
        self.current_tool = catalog::find(id);
        self.view = View::Tool;
        self.overlay = None;
        let view = self.ensure_tool_view(id, window, cx);
        view.update(cx, |view, cx| view.set_active(true, window, cx));
        if let Some((text, side)) = self.take_handoff(id) {
            view.update(cx, |view, cx| view.apply_handoff(text, side, window, cx));
        }
        // 同一 ToolView 实体不能同时由主窗与 popout 渲染；popout 打开时主窗让位。
        self.tool_view = (!self.shared.popouts.borrow().contains_key(id)).then_some(view);
        self.prefs.data_mut().push_recent(id);
        self.prefs.save_async();
        // 打开工具不把焦点留在侧栏搜索：键盘输入属于工具主区。
        self.focus_root(window, cx);
        // 缓存区域需要显式刷新；侧栏高亮与标题栏工具名也随工具切换。
        self.begin_page_transition(cx);
        self.refresh_region(RegionKind::Titlebar, cx);
        self.refresh_region(RegionKind::Navigation, cx);
        self.refresh_region(RegionKind::Content, cx);
        cx.notify();
    }

    /// 打开目录条目：special 页（设置 / 扩展）走页面路由，其余走工具。
    pub fn open_entry(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        match catalog::find(id).and_then(|entry| entry.special) {
            Some("settings") => self.open_overlay(Overlay::Settings, window, cx),
            Some("extensions") => self.show_extensions(window, cx),
            Some(_) => {}
            None => self.open_tool(id, window, cx),
        }
    }

    pub fn show_welcome(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pause_current_tool(window, cx);
        self.reset_card_hover();
        self.view = View::Welcome;
        self.overlay = None;
        self.focus_root(window, cx);
        self.begin_page_transition(cx);
        self.refresh_region(RegionKind::Titlebar, cx);
        self.refresh_region(RegionKind::Navigation, cx);
        self.refresh_region(RegionKind::Content, cx);
        cx.notify();
    }

    pub fn show_extensions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pause_current_tool(window, cx);
        self.reset_card_hover();
        self.view = View::Extensions;
        self.overlay = None;
        self.focus_root(window, cx);
        self.begin_page_transition(cx);
        self.refresh_region(RegionKind::Titlebar, cx);
        self.refresh_region(RegionKind::Navigation, cx);
        self.refresh_region(RegionKind::Content, cx);
        cx.notify();
    }

    /// 打开历史页；数据从 `history.jsonl` 异步读取（不阻塞首帧）。
    pub fn show_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pause_current_tool(window, cx);
        self.reset_card_hover();
        self.view = View::History;
        self.overlay = None;
        self.history_selection = 0;
        // 历史页的方向键/Enter 绑定在列表上：直接聚焦列表。
        let history = self.history_focus.clone();
        window.focus(&history, cx);
        self.begin_page_transition(cx);
        self.refresh_region(RegionKind::Titlebar, cx);
        self.refresh_region(RegionKind::Navigation, cx);
        self.refresh_region(RegionKind::Content, cx);
        self.reload_history(window, cx);
        cx.notify();
    }

    /// 离开工具页时暂停当前工具的后台计时；工具实体仍保留输入状态。
    fn pause_current_tool(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.tool_view.clone() {
            view.update(cx, |view, cx| view.set_active(false, window, cx));
        }
    }

    /// 推进页面切换动效代次；减少动效时直接落终态（不动 Content 包装）。
    fn begin_page_transition(&mut self, cx: &Context<Self>) {
        if !cx.reduce_motion() {
            self.page_epoch = self.page_epoch.wrapping_add(1);
        }
    }

    pub fn reload_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(service) = ToolService::global() else {
            self.history_loading = false;
            self.refresh_region(RegionKind::Content, cx);
            return;
        };
        self.history_loading = true;
        self.history_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let entries = service.history(200).await;
            let rows: Vec<HistoryRow> = entries
                .into_iter()
                .map(|entry| HistoryRow {
                    tool_id: entry.tool_id,
                    input_summary: entry.input_summary,
                    output_summary: entry.output_summary,
                    timestamp: entry.timestamp,
                    duration_ms: entry.duration_ms,
                })
                .collect();
            let _ = this.update_in(async_cx, |this, _, cx| {
                this.history = Arc::new(rows);
                this.history_loading = false;
                this.refresh_region(RegionKind::Content, cx);
            });
        }));
        self.refresh_region(RegionKind::Content, cx);
    }

    /// 清空历史文件并同步界面（失败时保留原列表）。
    pub fn clear_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(service) = ToolService::global() else {
            return;
        };
        self.history_loading = true;
        self.history_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let cleared = service.clear_history().await.is_ok();
            let _ = this.update_in(async_cx, |this, _, cx| {
                if cleared {
                    this.history = Arc::new(Vec::new());
                }
                this.history_loading = false;
                this.refresh_region(RegionKind::Content, cx);
            });
        }));
        self.refresh_region(RegionKind::Content, cx);
    }

    pub const fn history_rows(&self) -> &Arc<Vec<HistoryRow>> {
        &self.history
    }

    pub const fn history_loading(&self) -> bool {
        self.history_loading
    }

    pub const fn history_selection(&self) -> usize {
        self.history_selection
    }

    pub const fn history_focus(&self) -> &gpui::FocusHandle {
        &self.history_focus
    }

    /// 历史页方向键：在行间移动选中；空列表不动。
    pub fn move_history_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count = self.history.len();
        if count == 0 {
            return;
        }
        let next = self
            .history_selection
            .saturating_add_signed(delta)
            .min(count - 1);
        if next != self.history_selection {
            self.history_selection = next;
            self.history_scroll
                .scroll_to_item(next, gpui::ScrollStrategy::Nearest);
            self.refresh_region(RegionKind::Content, cx);
        }
    }

    /// 历史页 Enter：打开选中行对应的工具。
    pub fn confirm_history_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.history.get(self.history_selection) else {
            return;
        };
        let Some(entry) = catalog::find(&row.tool_id) else {
            return;
        };
        self.open_tool(entry.id, window, cx);
    }

    /// 性能证据钩子：`QRAFT_GPUI_CYCLE_TOOLS=id1,id2,...` 时按 900ms 节拍
    /// 在同一进程内循环打开工具，用于长会话 RSS/缓存上限采样；默认不启用。
    fn start_cycle_watch(window: &mut Window, cx: &mut Context<Self>) {
        let list = std::env::var("QRAFT_GPUI_CYCLE_TOOLS").unwrap_or_default();
        let ids: Vec<&'static str> = list
            .split(',')
            .filter_map(|id| catalog::find(id.trim()).map(|entry| entry.id))
            .collect();
        if ids.is_empty() {
            return;
        }
        cx.spawn_in(window, async move |this, async_cx| {
            let mut step = 0_usize;
            loop {
                async_cx
                    .background_executor()
                    .timer(std::time::Duration::from_millis(900))
                    .await;
                let id = ids[step % ids.len()];
                let opened = this
                    .update_in(async_cx, |this, window, cx| {
                        this.open_tool(id, window, cx);
                    })
                    .is_ok();
                if !opened {
                    break;
                }
                if let Ok(path) = std::env::var("QRAFT_GPUI_SESSION_TRACE_FILE") {
                    use std::io::Write as _;
                    if let Ok(mut file) = std::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(path)
                    {
                        let _ = writeln!(file, "cycle {} {}", step + 1, id);
                    }
                }
                step += 1;
            }
        })
        .detach();
    }

    /// 轮询第二实例转发的文件参数（1s 一次），在文本编辑器中打开。
    #[allow(clippy::unused_self)]
    fn start_forward_watch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, async_cx| {
            loop {
                async_cx
                    .background_executor()
                    .timer(std::time::Duration::from_millis(1000))
                    .await;
                // 后台/最小化时再等 3s 降频；重新激活后立即恢复 1s 轮询。
                let active = this
                    .read_with(async_cx, |shell, _| shell.window_active)
                    .unwrap_or(true);
                if !active {
                    async_cx
                        .background_executor()
                        .timer(std::time::Duration::from_millis(3000))
                        .await;
                }
                let executor = async_cx.background_executor().clone();
                let paths = executor
                    .spawn(async { crate::boot::forward::drain() })
                    .await;
                if paths.is_empty() {
                    continue;
                }
                let alive = this
                    .update_in(async_cx, |this, window, cx| {
                        for path in paths {
                            this.open_path(path, window, cx);
                        }
                        window.activate_window();
                        cx.notify();
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();
    }

    /// 打开外部路径：PDF / Office / Markdown 进对应工具，其余进文本编辑器。
    fn open_path(&mut self, path: std::path::PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = Self::tool_id_for_path(&path) {
            self.open_tool(id, window, cx);
            if let Some(view) = self.tool_view.clone() {
                view.update(cx, |view, cx| view.open_document_path(&path, window, cx));
            }
            return;
        }
        self.open_path_in_editor(path, window, cx);
    }

    /// 在文本编辑器中打开路径；自动切换到文本编辑器。
    fn open_path_in_editor(
        &mut self,
        path: std::path::PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.current_tool.map(|entry| entry.id) != Some(catalog::DEFAULT_TOOL_ID) {
            self.open_tool(catalog::DEFAULT_TOOL_ID, window, cx);
        }
        if let Some(view) = &self.tool_view {
            view.update(cx, |view, cx| {
                view.open_editor_path(path, window, cx);
            });
        }
    }

    /// 外部路径 → 文档工具 id；未知扩展名返回 `None`（走文本编辑器）。
    fn tool_id_for_path(path: &std::path::Path) -> Option<&'static str> {
        let extension = path.extension()?.to_string_lossy().to_ascii_lowercase();
        match extension.as_str() {
            "pdf" => Some("pdf_editor"),
            "docx" | "docm" | "doc" | "xlsx" | "xlsm" | "xlsb" | "ods" | "pptx" | "pptm"
            | "ppt" => Some("office_editor"),
            "md" | "markdown" | "mdx" => Some("markdown_editor"),
            _ => None,
        }
    }

    /// 智能检测读取：启用时读一次剪贴板；之后仅在窗口重新激活时刷新
    /// （与 Tauri 的 focus 触发一致，不做周期轮询，关闭态零剪贴板访问）。
    fn start_clipboard_watch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::env::var_os("QRAFT_GPUI_CLIP_TRACE").is_some() {
            eprintln!("clipboard-watch: started");
        }
        self.clipboard_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let executor = async_cx.background_executor().clone();
            let text = executor
                .spawn(async { read_clipboard_text().unwrap_or_default() })
                .await;
            if std::env::var_os("QRAFT_GPUI_CLIP_TRACE").is_some() {
                eprintln!("clipboard-watch: read {} chars", text.chars().count());
            }
            if text.is_empty() {
                return;
            }
            let detections = crate::logic::clipboard_detect::detect(&text);
            let _ = this.update_in(async_cx, |this, _, cx| {
                this.clipboard = detections;
                this.clipboard_text = text;
                this.refresh_region(RegionKind::Content, cx);
            });
        }));
    }

    pub fn dismiss_clipboard(&mut self, cx: &mut Context<Self>) {
        self.clipboard.clear();
        self.refresh_region(RegionKind::Content, cx);
    }

    /// 窗口重新激活：智能检测开启时立即重读剪贴板，重显关闭过的建议条。
    fn refresh_clipboard_on_activation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_popout() || !self.is_smart_detection_enabled() {
            return;
        }
        if std::env::var_os("QRAFT_GPUI_CLIP_TRACE").is_some() {
            eprintln!("clipboard: activation refresh");
        }
        cx.spawn_in(window, async move |this, async_cx| {
            let executor = async_cx.background_executor().clone();
            let text = executor
                .spawn(async { read_clipboard_text().unwrap_or_default() })
                .await;
            if text.is_empty() {
                return;
            }
            let detections = crate::logic::clipboard_detect::detect(&text);
            let _ = this.update_in(async_cx, |this, _, cx| {
                this.clipboard = detections;
                this.clipboard_text = text;
                this.refresh_region(RegionKind::Content, cx);
            });
        })
        .detach();
    }

    /// 当前检测到的剪贴板原文（未启用/无命中时为空）。
    pub fn detected_text(&self) -> &str {
        &self.clipboard_text
    }

    /// 为工具设置待预填文本；工具激活时经 `take_handoff` 消费。
    pub fn request_handoff(&mut self, tool_id: &'static str, text: String) {
        self.request_handoff_side(tool_id, text, 0);
    }

    /// 带接收侧语义的 handoff；`side` 仅文本比较使用（0 修改后 / 1 修改前）。
    pub fn request_handoff_side(&mut self, tool_id: &'static str, text: String, side: u8) {
        self.handoff = Some((tool_id, text, side));
    }

    /// 取走指定工具待预填文本（只消费一次）。
    pub fn take_handoff(&mut self, tool_id: &str) -> Option<(String, u8)> {
        if self
            .handoff
            .as_ref()
            .is_some_and(|(id, _, _)| *id == tool_id)
        {
            self.handoff.take().map(|(_, text, side)| (text, side))
        } else {
            None
        }
    }

    pub fn toasts(&self) -> &[Toast] {
        &self.toasts
    }

    /// 剪贴板检测建议（命令面板首组；最多 3 条）。
    pub fn clipboard_detections(&self) -> &[crate::logic::clipboard_detect::Detection] {
        &self.clipboard
    }

    /// 右下角 Toast：250ms 滑入，停留 2.5s，167ms 退场；悬停暂停停留计时。
    pub fn push_toast(
        &mut self,
        text: impl Into<String>,
        kind: ToastKind,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        self.push_toast_with_detail(text, None, kind, window, cx);
    }

    /// 带第二行描述的 Toast（与 Tauri `showAlert(title, { description })` 同构）。
    pub fn push_toast_with_detail(
        &mut self,
        text: impl Into<String>,
        detail: Option<String>,
        kind: ToastKind,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        // 与 Argus 一致：最多同时 4 条，超出时先退掉最旧的一条。
        while self.toasts.len() >= 4 {
            self.toasts.remove(0);
        }
        self.toast_seq += 1;
        let id = self.toast_seq;
        self.toasts.push(Toast {
            id,
            text: text.into(),
            detail,
            kind,
            leaving: false,
            hovered: false,
            remaining: crate::ui::motion::TOAST_DWELL,
            deadline: Instant::now() + crate::ui::motion::TOAST_DWELL,
            epoch: 0,
        });
        self.refresh_region(RegionKind::Toast, cx);
        self.schedule_toast_dismiss(id, crate::ui::motion::TOAST_DWELL, window, cx);
    }

    /// 清空工具卡悬停进度；页面切换后卡片已卸载，不会补发 hover-out。
    fn reset_card_hover(&mut self) {
        self.card_hover.clear();
        self.card_icon_plays.clear();
        self.card_hover_refreshing = None;
    }

    /// 工具卡图标的当前播放戳；无播放或已结束时返回 `None` 供静止渲染。
    pub(crate) fn card_icon_play(&self, id: &str) -> Option<&crate::ui::icon_motion::IconPlay> {
        self.card_icon_plays.get(id)
    }

    /// 记录指针进入 / 离开某张工具卡，启动或反向 200ms 过渡，并在进入时
    /// 播放一次图标动效（Argus `icon_motion`）。
    pub(crate) fn set_hovered_card(
        &mut self,
        id: &'static str,
        icon: &'static str,
        hovered: bool,
        cx: &mut Context<Self>,
    ) {
        let target = if hovered { 1. } else { 0. };
        let existing = self
            .card_hover
            .get(&id)
            .map(crate::ui::motion::HoverTransition::target);
        if existing == Some(target) {
            return;
        }
        if !hovered && existing.is_none() {
            return;
        }

        let now = std::time::Instant::now();
        let from = self.card_hover_value(id);
        let reduced = cfg!(test) || cx.reduce_motion();
        if reduced {
            if target > 0. {
                self.card_hover.insert(
                    id,
                    crate::ui::motion::HoverTransition::new(target, target, now),
                );
            } else {
                self.card_hover.remove(&id);
            }
        } else {
            self.card_hover.insert(
                id,
                crate::ui::motion::HoverTransition::new(from, target, now),
            );
        }

        // 指针进入时播放一次图标动效；减少动效下不记录播放，图标保持静止。
        if target > 0. && !cx.reduce_motion() {
            let play =
                crate::ui::icon_motion::next_play(self.card_icon_plays.get(&id), icon, now, false);
            self.card_icon_plays.insert(id, play);
        }

        // 工具卡位于缓存的 Content 区域，必须显式刷新该区域才能看到过渡。
        self.refresh_region(RegionKind::Content, cx);
        cx.notify();
        if !reduced {
            self.spawn_card_hover_frames(cx);
        }
    }

    /// 悬停动画帧：所有卡片共用一个任务，每 16ms 刷新 Content 区域，直到全部
    /// 过渡落定。过渡按绝对时间取值，刷新频率不会随卡片数量增加。
    fn spawn_card_hover_frames(&mut self, cx: &mut Context<Self>) {
        if cfg!(test) || cx.reduce_motion() {
            return;
        }
        if let Some(started) = self.card_hover_refreshing
            && started.elapsed() < Duration::from_secs(2)
        {
            return;
        }
        self.card_hover_refreshing = Some(Instant::now());

        let handle = self.window_handle;
        cx.spawn(async move |this, cx| {
            let frame = std::time::Duration::from_millis(16);
            loop {
                cx.background_executor().timer(frame).await;
                let mut pending = true;
                let ok = handle.update(cx, |_, _, cx| {
                    this.update(cx, |this, cx| {
                        let now = std::time::Instant::now();
                        this.card_hover.retain(|_, transition| {
                            !transition.settled(now) || transition.target() > 0.
                        });
                        pending = this
                            .card_hover
                            .values()
                            .any(|transition| !transition.settled(now));
                        this.refresh_region(RegionKind::Content, cx);
                        cx.notify();
                        if !pending {
                            this.card_hover_refreshing = None;
                        }
                    })
                    .is_ok()
                });
                if ok.is_err() || !pending {
                    return;
                }
            }
        })
        .detach();
    }

    /// 悬停 / 离开 Toast：冻结或恢复剩余停留时间，并重建计时任务。
    fn set_toast_hovered(
        &mut self,
        id: u64,
        hovered: bool,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let mut resume = None;
        if let Some(toast) = self.toasts.iter_mut().find(|toast| toast.id == id) {
            if toast.leaving || toast.hovered == hovered {
                return;
            }
            toast.hovered = hovered;
            toast.epoch += 1;
            if hovered {
                toast.remaining = toast.deadline.saturating_duration_since(Instant::now());
            } else {
                toast.deadline = Instant::now() + toast.remaining;
                resume = Some(toast.remaining);
            }
        }
        if let Some(remaining) = resume {
            self.schedule_toast_dismiss(id, remaining, window, cx);
        }
    }

    /// 为一条 Toast 安排停留计时；到时进入退场动画，再真正移除。
    fn schedule_toast_dismiss(
        &mut self,
        id: u64,
        delay: Duration,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let Some(epoch) = self
            .toasts
            .iter_mut()
            .find(|toast| toast.id == id)
            .map(|toast| {
                toast.epoch += 1;
                toast.epoch
            })
        else {
            return;
        };
        cx.spawn_in(window, async move |this, async_cx| {
            async_cx.background_executor().timer(delay).await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(index) = this
                    .toasts
                    .iter()
                    .position(|toast| toast.id == id && toast.epoch == epoch)
                else {
                    return;
                };
                if this.toasts[index].hovered {
                    return;
                }
                this.toasts[index].leaving = true;
                this.refresh_region(RegionKind::Toast, cx);
                Self::finish_toast_removal(id, window, cx);
            });
        })
        .detach();
    }

    /// 退场动画结束后从队列移除。
    fn finish_toast_removal(id: u64, window: &mut gpui::Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, async_cx| {
            async_cx
                .background_executor()
                .timer(crate::ui::motion::TOAST_EXIT)
                .await;
            let _ = this.update_in(async_cx, |this, _, cx| {
                this.toasts.retain(|toast| toast.id != id);
                this.refresh_region(RegionKind::Toast, cx);
            });
        })
        .detach();
    }

    pub fn toggle_favorite(&mut self, id: &'static str, cx: &mut Context<Self>) {
        self.prefs.data_mut().toggle_favorite(id);
        self.prefs.save_async();
        cx.notify();
    }

    pub fn set_palette(&mut self, palette: PaletteId, window: &mut Window, cx: &mut Context<Self>) {
        self.palette = palette;
        self.prefs.data_mut().palette = palette.as_str().to_string();
        let resolved = palette.resolve(appearance_dark(window.appearance()));
        self.prefs.data_mut().theme_mode = if resolved.is_dark() { "dark" } else { "light" }.into();
        self.prefs.save_async();
        apply_theme(cx, resolved);
        apply_typography(&self.prefs, cx);
        if palette == PaletteId::Custom
            && let Some(value) = parse_accent_hex(&self.config.theme.accent_color)
        {
            apply_accent_tokens(Theme::global_mut(cx), value);
            sync_base(cx);
        }
        crate::platform::apply_window_dark_mode(window, resolved.is_dark());
        self.refresh_all_regions(cx);
        cx.notify();
    }

    /// 设置字体族/字号档位/字重并立即应用（持久化到 `prefs.json`）。
    pub fn set_fonts(
        &mut self,
        font_ui: Option<String>,
        font_mono: Option<String>,
        font_scale: Option<String>,
        font_weight: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let data = self.prefs.data_mut();
        if let Some(value) = font_ui {
            data.font_ui = value;
        }
        if let Some(value) = font_mono {
            data.font_mono = value;
        }
        if let Some(value) = font_scale {
            data.font_scale = value;
        }
        if let Some(value) = font_weight {
            data.font_weight = value;
        }
        self.prefs.save_async();
        apply_typography(&self.prefs, cx);
        let handle = self.window_handle;
        let rem = 15.0 * font_scale_factor(&self.prefs);
        let _ = handle.update(cx, |_, window, _| window.set_rem_size(px(rem)));
        self.refresh_all_regions(cx);
        cx.notify();
    }

    /// 从 Rune 默认数据目录只读导入偏好，并在设置页弹出结果 Toast。
    pub fn import_rune_prefs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dir = crate::state::prefs::rune_data_dir();
        if let Err(error) = self.import_rune_prefs_from_dir(&dir, window, cx) {
            let message = if matches!(self.lang, Lang::EnUs) {
                format!("Import from Rune failed: {error}")
            } else {
                format!("从 Rune 导入失败：{error}")
            };
            self.push_toast(message, ToastKind::Error, window, cx);
        }
    }

    /// 从指定目录只读导入 Rune `prefs.json` 并立即应用，返回迁移摘要。
    ///
    /// 保留 GPUI 自己的 `windows` 窗口几何；主题/语言/字体/侧栏/收藏/最近使用
    /// 写入本壳偏好，编辑器展示、快捷键与通用项同步到共享 `config.json`，
    /// 不写回 Rune 数据目录。错误以可读字符串返回；设置页入口负责弹错误 Toast。
    ///
    /// # Errors
    ///
    /// Rune 目录缺 `prefs.json`、JSON 非法或版本不受支持时返回可读错误。
    #[allow(clippy::too_many_lines)]
    pub fn import_rune_prefs_from_dir(
        &mut self,
        dir: &std::path::Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<crate::state::prefs::RuneImportSummary, String> {
        let backup = crate::state::prefs::read_rune_backup_dir(dir)?;
        let previous_sidebar = self.sidebar_collapsed;
        let previous_smart = self.is_smart_detection_enabled();
        let previous_lang = self.lang;
        let summary = self.prefs.apply_rune_backup(&backup);

        if let Some(accent) = &backup.custom_accent
            && let Some(value) = parse_accent_hex(accent)
        {
            let normalized = format!("#{value:06X}");
            self.config.theme.accent_color.clone_from(&normalized);
            self.accent_input.update(cx, |state, cx| {
                state.set_value(normalized.clone(), window, cx);
            });
            self.accent_picker.update(cx, |picker, cx| {
                picker.set_value(Hsla::from(gpui::rgb(value)), window, cx);
            });
            self.set_config_value(
                "theme.accent_color",
                serde_json::Value::String(normalized),
                window,
                cx,
            );
        }

        let palette = PaletteId::from_str(&backup.prefs.palette);
        self.set_palette(palette, window, cx);

        let lang = Lang::from_code(&backup.prefs.language);
        if lang != previous_lang {
            let row = usize::from(matches!(lang, Lang::EnUs));
            self.language_select.update(cx, |state, cx| {
                state.set_selected_index(Some(IndexPath::default().row(row)), window, cx);
            });
            self.set_language(lang, window, cx);
        }
        if self.config.general.language != lang.code() {
            self.config.general.language = lang.code().to_string();
            self.set_config_value(
                "general.language",
                serde_json::Value::String(lang.code().to_string()),
                window,
                cx,
            );
        }

        self.set_fonts(
            Some(backup.prefs.font_ui.clone()),
            Some(backup.prefs.font_mono.clone()),
            Some(backup.prefs.font_scale.clone()),
            Some(backup.prefs.font_weight.clone()),
            cx,
        );

        if self.prefs.data().sidebar_collapsed != previous_sidebar {
            self.toggle_sidebar(cx);
        }
        if self.is_smart_detection_enabled() != previous_smart {
            let enabled = self.is_smart_detection_enabled();
            self.set_smart_detection(enabled, window, cx);
        }

        let mut shortcuts_value = serde_json::to_value(&self.config.shortcuts).unwrap_or_default();
        if let Some(object) = shortcuts_value.as_object_mut() {
            for (action, combo) in &backup.shortcuts {
                object.insert(action.clone(), serde_json::Value::String(combo.clone()));
            }
        }
        if let Ok(updated) = serde_json::from_value(shortcuts_value.clone()) {
            self.config.shortcuts = updated;
            self.set_config_value("shortcuts", shortcuts_value, window, cx);
            actions::apply_config(cx, &self.config.shortcuts);
        }

        let display = backup.editor;
        if self.config.editor.display.minimap != display.minimap {
            self.set_editor_display(
                "minimap",
                serde_json::Value::Bool(display.minimap),
                window,
                cx,
            );
        }
        if self.config.editor.display.word_wrap != display.word_wrap {
            self.set_editor_display(
                "wordWrap",
                serde_json::Value::Bool(display.word_wrap),
                window,
                cx,
            );
        }
        if self.config.editor.display.insert_spaces != display.insert_spaces {
            self.set_editor_display(
                "insertSpaces",
                serde_json::Value::Bool(display.insert_spaces),
                window,
                cx,
            );
        }
        if self.config.editor.display.tab_size != display.tab_size {
            self.set_editor_display(
                "tabSize",
                serde_json::Value::from(display.tab_size),
                window,
                cx,
            );
        }

        if let Some(limit) = backup.max_history
            && self.config.general.max_history != limit
        {
            self.config.general.max_history = limit;
            self.max_history_input.update(cx, |state, cx| {
                state.set_value(limit.to_string(), window, cx);
            });
            self.set_config_value(
                "general.max_history",
                serde_json::Value::from(limit),
                window,
                cx,
            );
        }
        if let Some(confirm) = backup.confirm_on_clear
            && self.confirm_on_clear != confirm
        {
            self.confirm_on_clear = confirm;
            self.config.general.confirm_on_clear = confirm;
            self.set_config_value(
                "general.confirm_on_clear",
                serde_json::Value::Bool(confirm),
                window,
                cx,
            );
        }

        self.refresh_all_regions(cx);
        cx.notify();
        let message = if matches!(lang, Lang::EnUs) {
            format!(
                "Imported {} favorites, {} recents, {} shortcuts from Rune",
                summary.favorites, summary.recents, summary.shortcuts
            )
        } else {
            format!(
                "已从 Rune 导入 {} 个收藏、{} 条最近记录、{} 项快捷键",
                summary.favorites, summary.recents, summary.shortcuts
            )
        };
        self.push_toast(message, ToastKind::Success, window, cx);
        Ok(summary)
    }

    /// 安装系统外观监听（跟随系统主题）；由窗口创建方在实体建立后调用一次。
    pub fn install_appearance_observer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        self.appearance_sub = Some(window.observe_window_appearance(move |window, cx| {
            let _ = this.update(cx, |shell, cx| {
                if shell.palette == PaletteId::System {
                    let resolved = shell.palette.resolve(appearance_dark(window.appearance()));
                    apply_theme(cx, resolved);
                    apply_typography(&shell.prefs, cx);
                    crate::platform::apply_window_dark_mode(window, resolved.is_dark());
                    shell.refresh_all_regions(cx);
                    cx.notify();
                }
            });
        }));
    }

    /// `config.json` 当前快照（设置页渲染）。
    pub const fn user_config(&self) -> &qraft_runtime::store::config::UserConfig {
        &self.config
    }

    pub const fn settings_highlight(&self) -> bool {
        self.settings_highlight
    }

    pub fn settings_error(&self) -> Option<&str> {
        self.settings_error.as_deref()
    }

    pub const fn settings_anchor(&self) -> Option<&'static str> {
        self.settings_anchor
    }

    /// 当前设置内容滚动偏移（锚点验收专用）。
    #[cfg(test)]
    pub fn settings_scroll_offset(&self) -> f32 {
        f32::from(self.settings_scroll.offset().y)
    }

    pub const fn settings_menu(&self) -> SettingsMenu {
        self.settings_menu
    }

    pub fn set_settings_menu(&mut self, menu: SettingsMenu, cx: &mut Context<Self>) {
        self.settings_menu = menu;
        self.capturing_shortcut = None;
        self.settings_highlight = false;
        self.settings_anchor = None;
        self.refresh_region(RegionKind::Overlay, cx);
        cx.notify();
    }

    pub const fn settings_tools_tab(&self) -> ToolsTab {
        self.settings_tools_tab
    }

    pub fn set_settings_tools_tab(&mut self, tab: ToolsTab, cx: &mut Context<Self>) {
        self.settings_tools_tab = tab;
        cx.notify();
    }

    pub const fn capturing_shortcut(&self) -> Option<&'static str> {
        self.capturing_shortcut
    }

    pub const fn global_mode(&self) -> SearchMode {
        self.global_mode
    }

    pub fn global_query(&self) -> &str {
        &self.global_query
    }

    pub const fn global_selection(&self) -> usize {
        self.global_selection
    }

    pub const fn global_show_replace(&self) -> bool {
        self.global_show_replace
    }

    pub const fn global_case_sensitive(&self) -> bool {
        self.global_case_sensitive
    }

    pub const fn global_regex(&self) -> bool {
        self.global_regex
    }

    pub const fn global_whole_word(&self) -> bool {
        self.global_whole_word
    }

    /// 文本模式启用正则且当前表达式无法编译；用于禁用态与错误提示。
    pub fn global_regex_invalid(&self) -> bool {
        if self.global_mode != SearchMode::Text || !self.global_regex {
            return false;
        }
        let query = self.global_query.trim();
        !query.is_empty() && regex::Regex::new(query).is_err()
    }

    /// 顶部输入框（功能/文本模式共用）。
    pub const fn global_input(&self) -> &Entity<InputState> {
        &self.global_input
    }

    pub const fn global_replace_input(&self) -> &Entity<InputState> {
        &self.global_replace_input
    }

    pub fn open_search_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.overlay_leaving = None;
        self.overlay_exit_epoch += 1;
        self.overlay = Some(Overlay::Search);
        // 与 Tauri 一致：每次打开都以文本模式、空查询、无过滤器挂载。
        self.global_mode = default_search_mode();
        self.global_query.clear();
        self.global_selection = 0;
        self.global_loaded = MATCH_BATCH_SIZE;
        self.global_show_replace = false;
        self.global_case_sensitive = false;
        self.global_regex = false;
        self.global_whole_word = false;
        self.global_input.update(cx, |state, cx| {
            state.set_value("", window, cx);
            state.set_placeholder(search_placeholder(self.global_mode), window, cx);
        });
        let handle = self.global_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    pub fn set_search_mode(
        &mut self,
        mode: SearchMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.global_mode = mode;
        self.global_selection = 0;
        self.global_loaded = MATCH_BATCH_SIZE;
        // 模式切换保留查询与大小写/正则设置（Tauri 组件内状态切换同语义）。
        self.global_input.update(cx, |state, cx| {
            state.set_placeholder(search_placeholder(mode), window, cx);
        });
        cx.notify();
    }

    pub fn toggle_search_replace(&mut self, cx: &mut Context<Self>) {
        self.global_show_replace = !self.global_show_replace;
        cx.notify();
    }

    pub fn toggle_search_case(&mut self, cx: &mut Context<Self>) {
        self.global_case_sensitive = !self.global_case_sensitive;
        cx.notify();
    }

    pub fn toggle_search_regex(&mut self, cx: &mut Context<Self>) {
        self.global_regex = !self.global_regex;
        cx.notify();
    }

    pub fn toggle_search_whole_word(&mut self, cx: &mut Context<Self>) {
        self.global_whole_word = !self.global_whole_word;
        cx.notify();
    }

    pub fn move_global_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count = self.global_results(cx).len();
        if count == 0 {
            return;
        }
        let next = self
            .global_selection
            .saturating_add_signed(delta)
            .min(count - 1);
        if next != self.global_selection {
            self.global_selection = next;
            if let Some(index) = self.search_child_index(next, cx) {
                self.search_scroll.scroll_to_item(index);
            }
            cx.notify();
        }
    }

    pub fn confirm_global_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(result) = self.global_results(cx).get(self.global_selection).cloned() {
            let query = self.global_query.clone();
            self.activate_search_result(result.action, &query, window, cx);
        }
    }

    pub fn activate_search_result(
        &mut self,
        action: SearchAction,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.overlay = None;
        match action {
            SearchAction::OpenTool(id) => {
                self.open_entry(id, window, cx);
            }
            SearchAction::EditorLocation { tab_id, line } => {
                self.open_tool("text_editor", window, cx);
                if let Some(view) = &self.tool_view {
                    let case_sensitive = self.global_case_sensitive;
                    let regex = self.global_regex;
                    let whole_word = self.global_whole_word;
                    view.update(cx, |view, cx| {
                        view.editor_jump_to_search_match(
                            tab_id,
                            line,
                            query,
                            case_sensitive,
                            regex,
                            whole_word,
                            window,
                            cx,
                        );
                    });
                }
            }
            SearchAction::Welcome => self.show_welcome(window, cx),
            SearchAction::Extensions => self.show_extensions(window, cx),
            SearchAction::History => self.show_history(window, cx),
            SearchAction::Settings { menu, anchor } => {
                // open_overlay 会把分区重置为默认值，命中分区要在其后写入。
                self.open_overlay(Overlay::Settings, window, cx);
                self.settings_menu = menu;
                self.settings_anchor = anchor;
                if menu == SettingsMenu::Tools
                    && let Some(anchor) = anchor
                {
                    self.settings_tools_tab = tools_tab_for_anchor(anchor);
                }
                if let Some(anchor) = anchor {
                    let offset = settings_anchor_offset(menu, anchor);
                    self.settings_scroll
                        .set_offset(gpui::Point::new(px(0.), px(offset)));
                }
                self.settings_highlight = true;
                self.refresh_region(RegionKind::Overlay, cx);
                let epoch = self.overlay_exit_epoch;
                cx.spawn_in(window, async move |this, async_cx| {
                    async_cx
                        .background_executor()
                        .timer(std::time::Duration::from_millis(1200))
                        .await;
                    let _ = this.update_in(async_cx, |this, _, cx| {
                        if this.overlay == Some(Overlay::Settings)
                            && this.overlay_exit_epoch == epoch
                            && this.settings_highlight
                        {
                            this.settings_highlight = false;
                            this.settings_anchor = None;
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
            SearchAction::About(section) => {
                self.open_overlay(Overlay::About, window, cx);
                self.about_section = section;
                self.refresh_region(RegionKind::Overlay, cx);
            }
        }
        cx.notify();
    }

    /// 生成索引部分：页面 / 工具内部区块 / 设置字段。
    #[allow(clippy::too_many_lines)]
    fn feature_index_results(lang: Lang, query: &str, results: &mut Vec<SearchResult>) {
        // 生成索引：页面（含关键词；与 Tauri `PAGE_ENTRIES` 同源）。
        for page in catalog::PAGE_ENTRIES {
            let title = pick_lang(lang, page.title_zh, page.title_en);
            let desc = pick_lang(lang, page.desc_zh, page.desc_en);
            let action = match page.view {
                "welcome" => SearchAction::Welcome,
                "history" => SearchAction::History,
                "extensions" => SearchAction::Extensions,
                "settings" => SearchAction::Settings {
                    menu: SettingsMenu::Theme,
                    anchor: None,
                },
                "about" => SearchAction::About(AboutSection::Info),
                _ => continue,
            };
            let icon = match page.view {
                "welcome" => "layout-grid",
                "history" => "clock-arrow-down",
                "extensions" => "puzzle",
                "settings" => "settings",
                _ => "info",
            };
            if !query.is_empty() && search_score(&[title, desc], page.keywords, query).is_none() {
                continue;
            }
            results.push(SearchResult {
                title: title.to_string(),
                subtitle: desc.to_string(),
                icon,
                action,
                kind: SearchResultKind::Page,
                group: i18n::t(lang, "chrome.search_dialog.group_page").to_string(),
            });
        }

        // 工具内部区块（配置 / 输入 / 输出 / 结果等）。
        for anchor in catalog::TOOL_ANCHORS {
            let Some(tool) = catalog::find(anchor.tool_id) else {
                continue;
            };
            let title = pick_lang(lang, anchor.title_zh, anchor.title_en);
            let desc = pick_lang(lang, anchor.desc_zh, anchor.desc_en);
            if !query.is_empty()
                && search_score(
                    &[title, desc, catalog::name(tool, lang)],
                    anchor.keywords,
                    query,
                )
                .is_none()
            {
                continue;
            }
            results.push(SearchResult {
                title: format!("{} · {}", catalog::name(tool, lang), title),
                subtitle: if desc.is_empty() {
                    catalog::description(tool, lang).to_string()
                } else {
                    desc.to_string()
                },
                icon: tool.icon,
                action: SearchAction::OpenTool(tool.id),
                kind: SearchResultKind::ToolSection,
                group: catalog::name(tool, lang).to_string(),
            });
        }

        for menu in SettingsMenu::ALL {
            let (icon, key) = match menu {
                SettingsMenu::Theme => ("palette", "settings.theme_title"),
                SettingsMenu::Font => ("type", "settings.font_title"),
                SettingsMenu::General => ("sliders-horizontal", "settings.general_title"),
                SettingsMenu::Tools => ("wrench", "settings.tools_title"),
                SettingsMenu::Shortcuts => ("keyboard", "settings.shortcut_title"),
            };
            let title = i18n::t(lang, key);
            if search_score(&[title], &[], query).is_some() {
                results.push(SearchResult {
                    title: format!("{} · {}", i18n::t(lang, "settings.title"), title),
                    subtitle: i18n::t(lang, "settings.theme_desc").to_string(),
                    icon,
                    action: SearchAction::Settings { menu, anchor: None },
                    kind: SearchResultKind::Setting,
                    group: i18n::t(lang, "chrome.search_dialog.group_setting").to_string(),
                });
            }
        }

        // 设置字段（可跳到对应分区）：来自生成索引。
        for field in catalog::SETTING_FIELDS {
            let Some(menu) = SettingsMenu::from_id(field.menu_id) else {
                continue;
            };
            let title = pick_lang(lang, field.title_zh, field.title_en);
            let desc = pick_lang(lang, field.desc_zh, field.desc_en);
            if !query.is_empty() && search_score(&[title, desc], field.keywords, query).is_none() {
                continue;
            }
            let menu_key = match menu {
                SettingsMenu::Theme => "settings.theme_title",
                SettingsMenu::Font => "settings.font_title",
                SettingsMenu::General => "settings.general_title",
                SettingsMenu::Tools => "settings.tools_title",
                SettingsMenu::Shortcuts => "settings.shortcut_title",
            };
            results.push(SearchResult {
                title: format!("{} · {}", i18n::t(lang, menu_key), title),
                subtitle: desc.to_string(),
                icon: "settings",
                action: SearchAction::Settings {
                    menu,
                    anchor: Some(field.key),
                },
                kind: SearchResultKind::SettingField,
                group: i18n::t(lang, menu_key).to_string(),
            });
        }
    }

    pub fn global_results(&self, cx: &gpui::App) -> Vec<SearchResult> {
        if self.global_mode == SearchMode::Text {
            return self.text_search_results(cx);
        }
        let query = self.global_query.trim().to_lowercase();
        let mut results = Vec::new();
        let lang = self.lang;

        for entry in catalog::visible_tools() {
            if !query.is_empty() && catalog_fuzzy_score(entry, &query).is_none() {
                continue;
            }
            let category_key = format!("catalog.categories.{}", entry.category.id());
            results.push(SearchResult {
                title: catalog::name(entry, lang).to_string(),
                subtitle: catalog::description(entry, lang).to_string(),
                icon: entry.icon,
                action: SearchAction::OpenTool(entry.id),
                kind: SearchResultKind::Tool,
                group: i18n::t(lang, &category_key).to_string(),
            });
        }

        Self::feature_index_results(lang, &query, &mut results);

        for section in AboutSection::ALL {
            let (icon, key) = match section {
                AboutSection::Info => ("info", "chrome.about.nav_info"),
                AboutSection::Changelog => ("clock-arrow-down", "chrome.about.nav_changelog"),
                AboutSection::Licenses => ("book-open", "chrome.about.nav_licenses"),
                AboutSection::Components => ("code", "chrome.about.nav_components"),
                AboutSection::Capabilities => ("list-checks", "chrome.about.nav_capabilities"),
            };
            let title = i18n::t(lang, key);
            if search_score(&[title], &[], &query).is_some() {
                results.push(SearchResult {
                    title: format!("{} · {}", i18n::t(lang, "chrome.about.title"), title),
                    subtitle: i18n::t(lang, "chrome.about.info_desc").to_string(),
                    icon,
                    action: SearchAction::About(section),
                    kind: SearchResultKind::Page,
                    group: i18n::t(lang, "chrome.search_dialog.group_page").to_string(),
                });
            }
        }

        // 与 Tauri `SEARCH_ENTRY_KINDS` 同序：工具 → 工具区块 → 设置 → 设置项 → 页面；
        // 同一类内按模糊相关度降序（同分保持生成顺序）。
        results.sort_by_key(|result| {
            let score = if query.is_empty() {
                0
            } else {
                search_score(
                    &[
                        result.title.as_str(),
                        result.subtitle.as_str(),
                        result.group.as_str(),
                    ],
                    &[],
                    &query,
                )
                .unwrap_or(0)
            };
            (result.kind, std::cmp::Reverse(score))
        });
        results
    }

    /// 文本模式：按文件分组搜索全部打开的编辑器 Tab（带一次渲染内缓存）。
    ///
    /// 缓存键覆盖查询词与匹配选项；编辑器内容在搜索面板关闭期间变化时，
    /// 由 `open_overlay` / `close_overlay` 主动失效。
    pub fn text_groups(&self, cx: &gpui::App) -> Vec<TextSearchGroup> {
        let key = (
            self.global_query.trim().to_string(),
            self.global_case_sensitive,
            self.global_regex,
            self.global_whole_word,
            self.global_loaded,
        );
        if let Some(cache) = self.text_cache.borrow().as_ref()
            && cache.query == key.0
            && cache.case_sensitive == key.1
            && cache.regex == key.2
            && cache.whole_word == key.3
            && cache.loaded == key.4
        {
            return cache.groups.clone();
        }
        let groups = self.compute_text_groups(cx);
        *self.text_cache.borrow_mut() = Some(TextSearchCache {
            query: key.0,
            case_sensitive: key.1,
            regex: key.2,
            whole_word: key.3,
            loaded: key.4,
            groups: groups.clone(),
        });
        groups
    }

    /// 丢弃文本搜索缓存（编辑器内容或匹配口径可能已变化）。
    fn invalidate_text_cache(&self) {
        *self.text_cache.borrow_mut() = None;
    }

    /// 计算文本搜索分组（无缓存）；每批加载 `global_loaded` 行。
    fn compute_text_groups(&self, cx: &gpui::App) -> Vec<TextSearchGroup> {
        let Some(view) = self.tool_views.get("text_editor") else {
            return Vec::new();
        };
        let needle = self.global_query.trim().to_string();
        if needle.is_empty() {
            return Vec::new();
        }
        let mut pattern_text = if self.global_regex {
            needle
        } else {
            regex::escape(&needle)
        };
        if self.global_whole_word {
            pattern_text = format!(r"\b(?:{pattern_text})\b");
        }
        let Ok(pattern) = regex::RegexBuilder::new(&pattern_text)
            .case_insensitive(!self.global_case_sensitive)
            .build()
        else {
            return Vec::new();
        };

        let mut loaded = 0usize;
        let mut groups = Vec::new();
        for (tab_id, title, buffer) in view.read(cx).editor_buffers(cx) {
            let mut count = 0usize;
            let mut matches = Vec::new();
            for (index, line) in buffer.lines().enumerate() {
                if !pattern.is_match(line) {
                    continue;
                }
                count += 1;
                if loaded < self.global_loaded {
                    matches.push(TextSearchMatch {
                        line: u64::try_from(index + 1).unwrap_or(1),
                        content: line.trim().to_string(),
                    });
                    loaded += 1;
                }
            }
            if count > 0 {
                let truncated = matches.len() < count;
                groups.push(TextSearchGroup {
                    tab_id,
                    title,
                    count,
                    truncated,
                    matches,
                });
            }
        }
        groups
    }

    /// 当前文本编辑器打开的 Tab 数（区分「未打开文件」与「无匹配」）。
    pub fn editor_tab_count(&self, cx: &gpui::App) -> usize {
        self.tool_views
            .get("text_editor")
            .map_or(0, |view| view.read(cx).editor_buffers(cx).len())
    }

    /// 文本搜索是否还有未加载命中（驱动「加载更多」按钮）。
    pub fn text_search_has_more(&self, cx: &gpui::App) -> bool {
        self.text_groups(cx).iter().any(|group| group.truncated)
    }

    /// 「加载更多」：再展开一批命中（与 Tauri `MATCH_BATCH_SIZE` 同口径）。
    pub fn load_more_text(&mut self, cx: &mut Context<Self>) {
        self.global_loaded = self.global_loaded.saturating_add(MATCH_BATCH_SIZE);
        cx.notify();
    }

    /// 文本模式：把分组结果展平为可选中列表（顺序与面板渲染一致）。
    fn text_search_results(&self, cx: &gpui::App) -> Vec<SearchResult> {
        let mut results = Vec::new();
        for group in self.text_groups(cx) {
            for hit in group.matches {
                results.push(SearchResult {
                    title: hit.content,
                    subtitle: format!("{} · {}", group.title, hit.line),
                    icon: "file-text",
                    action: SearchAction::EditorLocation {
                        tab_id: group.tab_id,
                        line: hit.line,
                    },
                    // 文本模式列表由 `text_groups` 直接渲染，这两个字段只满足
                    // 选中序号映射的构造要求。
                    kind: SearchResultKind::Tool,
                    group: String::new(),
                });
            }
        }
        results
    }

    /// 文本模式「替换该文件」：只替换指定 Tab，返回替换次数。
    pub fn replace_global_in_file(
        &mut self,
        tab_id: u64,
        title: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> usize {
        // 与搜索结果匹配保持一致：查询先 trim，替换文本保持原样。
        let needle = self.global_input.read(cx).value().trim().to_string();
        let replacement = self.global_replace_input.read(cx).value().to_string();
        if needle.is_empty() {
            return 0;
        }
        let Some(view) = self.tool_views.get("text_editor").cloned() else {
            return 0;
        };
        let (case_sensitive, regex_mode, whole_word) = (
            self.global_case_sensitive,
            self.global_regex,
            self.global_whole_word,
        );
        let replaced = view.update(cx, |view, cx| {
            view.replace_editor_tab(
                tab_id,
                &needle,
                &replacement,
                case_sensitive,
                regex_mode,
                whole_word,
                window,
                cx,
            )
        });
        self.invalidate_text_cache();
        let lang = self.lang;
        if replaced > 0 {
            let message = i18n::t_with(
                lang,
                "chrome.search_dialog.replace_file_done",
                &[("title", title), ("count", &replaced.to_string())],
            );
            self.push_toast(message, ToastKind::Success, window, cx);
        } else {
            let message = i18n::t_with(
                lang,
                "chrome.search_dialog.replace_file_none",
                &[("title", title)],
            );
            self.push_toast(message, ToastKind::Warning, window, cx);
        }
        cx.notify();
        replaced
    }

    /// 文本模式「全部替换」：替换当前文本编辑器缓冲区，并汇总文件/次数。
    pub fn replace_global(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 与搜索结果匹配保持一致：查询先 trim，替换文本保持原样。
        let needle = self.global_input.read(cx).value().trim().to_string();
        let replacement = self.global_replace_input.read(cx).value().to_string();
        if needle.is_empty() {
            return;
        }
        let groups = self.text_groups(cx);
        let Some(view) = self.tool_views.get("text_editor").cloned() else {
            return;
        };
        let (case_sensitive, regex_mode, whole_word) = (
            self.global_case_sensitive,
            self.global_regex,
            self.global_whole_word,
        );
        let mut files = 0usize;
        let mut count = 0usize;
        for group in &groups {
            let replaced = view.update(cx, |view, cx| {
                view.replace_editor_tab(
                    group.tab_id,
                    &needle,
                    &replacement,
                    case_sensitive,
                    regex_mode,
                    whole_word,
                    window,
                    cx,
                )
            });
            if replaced > 0 {
                files += 1;
                count += replaced;
            }
        }
        self.invalidate_text_cache();
        let lang = self.lang;
        if count > 0 {
            let message = i18n::t_with(
                lang,
                "chrome.search_dialog.replace_all_done",
                &[("files", &files.to_string()), ("count", &count.to_string())],
            );
            self.push_toast(message, ToastKind::Success, window, cx);
        } else {
            self.push_toast(
                i18n::t(lang, "chrome.search_dialog.replace_all_none"),
                ToastKind::Warning,
                window,
                cx,
            );
        }
        cx.notify();
    }

    pub const fn about_section(&self) -> AboutSection {
        self.about_section
    }

    pub fn set_about_section(&mut self, section: AboutSection, cx: &mut Context<Self>) {
        self.about_section = section;
        cx.notify();
    }

    pub const fn about_expanded(&self) -> Option<usize> {
        self.about_expanded
    }

    pub const fn about_components_rust(&self) -> bool {
        self.about_components_rust
    }

    pub const fn about_component_expanded(&self) -> Option<usize> {
        self.about_component_expanded
    }

    pub fn set_about_components_rust(&mut self, rust: bool, cx: &mut Context<Self>) {
        self.about_components_rust = rust;
        self.about_component_expanded = None;
        cx.notify();
    }

    pub fn toggle_about_component(&mut self, index: usize, cx: &mut Context<Self>) {
        self.about_component_expanded = if self.about_component_expanded == Some(index) {
            None
        } else {
            Some(index)
        };
        cx.notify();
    }

    pub fn toggle_about_version(&mut self, index: usize, cx: &mut Context<Self>) {
        self.about_expanded = if self.about_expanded == Some(index) {
            None
        } else {
            Some(index)
        };
        cx.notify();
    }

    pub fn font_scale(&self) -> &str {
        &self.prefs.data().font_scale
    }

    pub fn font_weight(&self) -> &str {
        &self.prefs.data().font_weight
    }

    pub fn begin_shortcut_capture(&mut self, key: &'static str, cx: &mut Context<Self>) {
        self.capturing_shortcut = Some(key);
        cx.notify();
    }

    /// Esc 取消录制，保留原有键位。
    pub fn cancel_shortcut_capture(&mut self, cx: &mut Context<Self>) {
        self.capturing_shortcut = None;
        cx.notify();
    }

    pub const fn max_history_input(&self) -> &Entity<InputState> {
        &self.max_history_input
    }

    pub const fn json_indent_input(&self) -> &Entity<InputState> {
        &self.json_indent_input
    }

    #[allow(dead_code)]
    pub const fn accent_input(&self) -> &Entity<InputState> {
        &self.accent_input
    }

    pub const fn language_select(&self) -> &Entity<SelectState<SearchableVec<String>>> {
        &self.language_select
    }

    pub const fn font_ui_select(&self) -> &Entity<SelectState<SearchableVec<String>>> {
        &self.font_ui_select
    }

    pub const fn font_mono_select(&self) -> &Entity<SelectState<SearchableVec<String>>> {
        &self.font_mono_select
    }

    pub const fn editor_font_size_select(&self) -> &Entity<SelectState<SearchableVec<String>>> {
        &self.editor_font_size_select
    }

    pub const fn editor_tab_size_select(&self) -> &Entity<SelectState<SearchableVec<String>>> {
        &self.editor_tab_size_select
    }

    pub const fn editor_insert_spaces_select(&self) -> &Entity<SelectState<SearchableVec<String>>> {
        &self.editor_insert_spaces_select
    }

    /// 快捷键默认表（与 `src/types/config.ts` 的 `DEFAULT_SHORTCUTS` 一致）。
    pub const SHORTCUT_FIELDS: [(&'static str, &'static str); 27] = [
        ("open_command_palette", "settings.sc_open_command_palette"),
        ("toggle_sidebar", "settings.sc_toggle_sidebar"),
        ("execute_tool", "settings.sc_execute_tool"),
        ("clear_input", "settings.sc_clear_input"),
        ("copy_output", "settings.sc_copy_output"),
        ("toggle_settings", "settings.sc_toggle_settings"),
        ("switch_tool", "settings.sc_switch_tool"),
        ("open_history", "settings.sc_open_history"),
        ("search", "settings.sc_search"),
        ("close_panel", "settings.sc_close_panel"),
        ("save_file", "settings.sc_save_file"),
        ("global_search", "settings.sc_global_search"),
        ("cycle_naming_case", "settings.sc_cycle_naming_case"),
        ("toggle_case", "settings.sc_toggle_case"),
        ("new_file", "settings.sc_new_file"),
        ("open_file", "settings.sc_open_file"),
        ("save_all", "settings.sc_save_all"),
        ("close_editor", "settings.sc_close_editor"),
        ("close_all_editors", "settings.sc_close_all_editors"),
        ("toggle_editor_sidebar", "settings.sc_toggle_editor_sidebar"),
        ("next_tab", "settings.sc_next_tab"),
        ("previous_tab", "settings.sc_previous_tab"),
        ("reopen_closed_tab", "settings.sc_reopen_closed_tab"),
        ("navigate_edit_back", "settings.sc_navigate_edit_back"),
        ("navigate_edit_forward", "settings.sc_navigate_edit_forward"),
        ("diff_prev_change", "settings.sc_diff_prev_change"),
        ("diff_next_change", "settings.sc_diff_next_change"),
    ];

    /// 当前快捷键值；空串表示未绑定。
    pub fn shortcut_value(&self, key: &str) -> &str {
        match key {
            "open_command_palette" => &self.config.shortcuts.open_command_palette,
            "toggle_sidebar" => &self.config.shortcuts.toggle_sidebar,
            "execute_tool" => &self.config.shortcuts.execute_tool,
            "clear_input" => &self.config.shortcuts.clear_input,
            "copy_output" => &self.config.shortcuts.copy_output,
            "toggle_settings" => &self.config.shortcuts.toggle_settings,
            "switch_tool" => &self.config.shortcuts.switch_tool,
            "open_history" => &self.config.shortcuts.open_history,
            "search" => &self.config.shortcuts.search,
            "close_panel" => &self.config.shortcuts.close_panel,
            "save_file" => &self.config.shortcuts.save_file,
            "global_search" => &self.config.shortcuts.global_search,
            "cycle_naming_case" => &self.config.shortcuts.cycle_naming_case,
            "toggle_case" => &self.config.shortcuts.toggle_case,
            "new_file" => &self.config.shortcuts.new_file,
            "open_file" => &self.config.shortcuts.open_file,
            "save_all" => &self.config.shortcuts.save_all,
            "close_editor" => &self.config.shortcuts.close_editor,
            "close_all_editors" => &self.config.shortcuts.close_all_editors,
            "toggle_editor_sidebar" => &self.config.shortcuts.toggle_editor_sidebar,
            "next_tab" => &self.config.shortcuts.next_tab,
            "previous_tab" => &self.config.shortcuts.previous_tab,
            "reopen_closed_tab" => &self.config.shortcuts.reopen_closed_tab,
            "navigate_edit_back" => &self.config.shortcuts.navigate_edit_back,
            "navigate_edit_forward" => &self.config.shortcuts.navigate_edit_forward,
            "diff_prev_change" => &self.config.shortcuts.diff_prev_change,
            "diff_next_change" => &self.config.shortcuts.diff_next_change,
            _ => "",
        }
    }

    /// 写入设置页的快捷键草稿（`Ctrl+Shift+F` 形式）；空串表示解绑。
    ///
    /// 与 Tauri 表单一致:编辑先落草稿,「保存快捷键」才写入 config 并重建键位;
    /// 关闭设置面板会丢弃草稿,不会留下未确认的全局热键。
    pub fn set_shortcut(
        &mut self,
        key: &'static str,
        combo: String,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.capturing_shortcut = None;
        if self.shortcut_draft.is_none() {
            self.shortcut_draft = Some(self.config.shortcuts.clone());
        }
        let Some(draft) = self.shortcut_draft.as_mut() else {
            return;
        };
        let target = match key {
            "open_command_palette" => &mut draft.open_command_palette,
            "toggle_sidebar" => &mut draft.toggle_sidebar,
            "execute_tool" => &mut draft.execute_tool,
            "clear_input" => &mut draft.clear_input,
            "copy_output" => &mut draft.copy_output,
            "toggle_settings" => &mut draft.toggle_settings,
            "switch_tool" => &mut draft.switch_tool,
            "open_history" => &mut draft.open_history,
            "search" => &mut draft.search,
            "close_panel" => &mut draft.close_panel,
            "save_file" => &mut draft.save_file,
            "global_search" => &mut draft.global_search,
            "cycle_naming_case" => &mut draft.cycle_naming_case,
            "toggle_case" => &mut draft.toggle_case,
            "new_file" => &mut draft.new_file,
            "open_file" => &mut draft.open_file,
            "save_all" => &mut draft.save_all,
            "close_editor" => &mut draft.close_editor,
            "close_all_editors" => &mut draft.close_all_editors,
            "toggle_editor_sidebar" => &mut draft.toggle_editor_sidebar,
            "next_tab" => &mut draft.next_tab,
            "previous_tab" => &mut draft.previous_tab,
            "reopen_closed_tab" => &mut draft.reopen_closed_tab,
            "navigate_edit_back" => &mut draft.navigate_edit_back,
            "navigate_edit_forward" => &mut draft.navigate_edit_forward,
            "diff_prev_change" => &mut draft.diff_prev_change,
            "diff_next_change" => &mut draft.diff_next_change,
            _ => return,
        };
        *target = combo;
        cx.notify();
    }

    /// 设置页显示的快捷键值:优先草稿,没有草稿时读已保存配置。
    pub fn shortcut_edit_value(&self, key: &'static str) -> &str {
        if let Some(draft) = self.shortcut_draft.as_ref() {
            return match key {
                "open_command_palette" => &draft.open_command_palette,
                "toggle_sidebar" => &draft.toggle_sidebar,
                "execute_tool" => &draft.execute_tool,
                "clear_input" => &draft.clear_input,
                "copy_output" => &draft.copy_output,
                "toggle_settings" => &draft.toggle_settings,
                "switch_tool" => &draft.switch_tool,
                "open_history" => &draft.open_history,
                "search" => &draft.search,
                "close_panel" => &draft.close_panel,
                "save_file" => &draft.save_file,
                "global_search" => &draft.global_search,
                "cycle_naming_case" => &draft.cycle_naming_case,
                "toggle_case" => &draft.toggle_case,
                "new_file" => &draft.new_file,
                "open_file" => &draft.open_file,
                "save_all" => &draft.save_all,
                "close_editor" => &draft.close_editor,
                "close_all_editors" => &draft.close_all_editors,
                "toggle_editor_sidebar" => &draft.toggle_editor_sidebar,
                "next_tab" => &draft.next_tab,
                "previous_tab" => &draft.previous_tab,
                "reopen_closed_tab" => &draft.reopen_closed_tab,
                "navigate_edit_back" => &draft.navigate_edit_back,
                "navigate_edit_forward" => &draft.navigate_edit_forward,
                "diff_prev_change" => &draft.diff_prev_change,
                "diff_next_change" => &draft.diff_next_change,
                _ => "",
            };
        }
        self.shortcut_value(key)
    }

    /// 「保存快捷键」:把草稿写入 config(整体覆盖 `shortcuts`),并重建全局键位。
    pub fn save_shortcuts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.shortcut_draft.take() else {
            self.push_toast(
                i18n::t(self.lang, "settings.no_changes_toast"),
                ToastKind::Info,
                window,
                cx,
            );
            return;
        };
        self.config.shortcuts = draft;
        let payload = serde_json::to_value(&self.config.shortcuts).unwrap_or_default();
        self.set_config_value("shortcuts", payload, window, cx);
        crate::state::actions::apply_config(cx, &self.config.shortcuts);
        self.push_toast(
            i18n::t(self.lang, "settings.shortcuts_saved_toast"),
            ToastKind::Success,
            window,
            cx,
        );
        cx.notify();
    }

    /// 保存通用设置（最大历史数）。
    pub fn save_general(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.max_history_input.read(cx).value().to_string();
        let Ok(limit) = raw.trim().parse::<usize>() else {
            self.settings_error =
                Some(i18n::t(self.lang, "settings.max_history_error").to_string());
            cx.notify();
            return;
        };
        self.settings_error = None;
        self.config.general.max_history = limit;
        self.set_config_value(
            "general.max_history",
            serde_json::Value::from(limit),
            window,
            cx,
        );
        self.config.general.confirm_on_clear = self.confirm_on_clear;
        self.set_config_value(
            "general.confirm_on_clear",
            serde_json::Value::Bool(self.confirm_on_clear),
            window,
            cx,
        );
        self.push_toast(
            i18n::t(self.lang, "settings.saved_toast"),
            ToastKind::Success,
            window,
            cx,
        );
    }

    /// 写入编辑器展示项（`editor.display.*`）。
    pub fn set_editor_display(
        &mut self,
        key: &'static str,
        value: serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let display = &mut self.config.editor.display;
        match key {
            "bracketPairColorization" => {
                display.bracket_pair_colorization = value.as_bool().unwrap_or(true);
            }
            "stickyScroll" => display.sticky_scroll = value.as_bool().unwrap_or(true),
            "indentationGuides" => display.indentation_guides = value.as_bool().unwrap_or(true),
            "wordWrap" => display.word_wrap = value.as_bool().unwrap_or(true),
            "minimap" => display.minimap = value.as_bool().unwrap_or(true),
            "hover" => display.hover = value.as_bool().unwrap_or(false),
            "insertSpaces" => display.insert_spaces = value.as_bool().unwrap_or(true),
            "fontSize" => {
                display.font_size = value
                    .as_u64()
                    .map_or(13, |n| u32::try_from(n).unwrap_or(13));
                crate::ui::tools::config::set_editor_font_size(display.font_size);
            }
            "tabSize" => {
                display.tab_size = value.as_u64().map_or(2, |n| u32::try_from(n).unwrap_or(2));
            }
            _ => return,
        }
        let path = match key {
            "bracketPairColorization" => "editor.display.bracketPairColorization",
            "stickyScroll" => "editor.display.stickyScroll",
            "indentationGuides" => "editor.display.indentationGuides",
            "wordWrap" => "editor.display.wordWrap",
            "minimap" => "editor.display.minimap",
            "hover" => "editor.display.hover",
            "insertSpaces" => "editor.display.insertSpaces",
            "fontSize" => "editor.display.fontSize",
            "tabSize" => "editor.display.tabSize",
            _ => return,
        };
        // 文本编辑器可能被缓存但当前不在前台：按 tool_views 取实体，不能只看
        // `tool_view`（否则在其它工具页改设置对编辑器无效）。
        if let Some(view) = self.tool_views.get("text_editor").cloned() {
            let display = self.config.editor.display.clone();
            match key {
                "indentationGuides" => view.update(cx, |view, cx| {
                    view.editor_set_indent_guides(display.indentation_guides, window, cx);
                }),
                "bracketPairColorization" => view.update(cx, |view, cx| {
                    view.editor_set_bracket_pair_colorization(
                        display.bracket_pair_colorization,
                        cx,
                    );
                }),
                "stickyScroll" => view.update(cx, |view, cx| {
                    view.editor_set_sticky_scroll(display.sticky_scroll, cx);
                }),
                "minimap" => view.update(cx, |view, cx| {
                    view.editor_set_minimap(display.minimap, cx);
                }),
                "hover" => view.update(cx, |view, cx| {
                    view.editor_set_hover(display.hover, cx);
                }),
                "wordWrap" | "tabSize" | "insertSpaces" => view.update(cx, |view, cx| {
                    view.editor_set_display_defaults(
                        display.word_wrap,
                        usize::try_from(display.tab_size).unwrap_or(2),
                        display.insert_spaces,
                        window,
                        cx,
                    );
                }),
                _ => {}
            }
        }
        self.set_config_value(path, value, window, cx);
        cx.notify();
    }

    pub const fn confirm_on_clear(&self) -> bool {
        self.confirm_on_clear
    }

    pub fn toggle_confirm_on_clear(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        // 与 Tauri 表单一致：开关只改草稿，保存时才写 config.json。
        self.confirm_on_clear = !self.confirm_on_clear;
        cx.notify();
    }

    pub const fn json_use_tabs(&self) -> bool {
        self.json_use_tabs
    }

    pub fn toggle_json_use_tabs(&mut self, cx: &mut Context<Self>) {
        self.json_use_tabs = !self.json_use_tabs;
        cx.notify();
    }

    /// 保存 JSON 格式化器设置：`tool_prefs.json_formatter` 整槽写入（与 Tauri 同口径）。
    pub fn save_json_prefs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.json_indent_input.read(cx).value().to_string();
        let size = match raw.trim().parse::<u64>() {
            Ok(size) if size <= 8 => size,
            _ => {
                self.settings_error =
                    Some(i18n::t(self.lang, "settings.json_indent_error").to_string());
                cx.notify();
                return;
            }
        };
        self.settings_error = None;
        let value = serde_json::json!({
            "values": {
                "indent": { "useTabs": self.json_use_tabs, "size": size }
            }
        });
        self.config
            .tool_prefs
            .insert("json_formatter".to_string(), value.clone());
        self.set_config_value("tool_prefs.json_formatter", value, window, cx);
        self.push_toast(
            i18n::t(self.lang, "settings.saved_toast"),
            ToastKind::Success,
            window,
            cx,
        );
    }

    /// 重置通用设置为默认值（最大历史数 / 清空确认）。
    pub fn reset_general(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 与 Tauri 一致：Reset 只还原表单，不写回 config.json；Save 才持久化。
        let defaults = qraft_runtime::store::config::GeneralConfig::default();
        self.confirm_on_clear = defaults.confirm_on_clear;
        self.max_history_input.update(cx, |state, cx| {
            state.set_value(defaults.max_history.to_string(), window, cx);
        });
        cx.notify();
    }

    /// 恢复全部快捷键默认值。
    pub fn reset_shortcuts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let defaults = qraft_runtime::store::config::ShortcutBinding::default();
        let pairs = [
            (
                "open_command_palette",
                defaults.open_command_palette.clone(),
            ),
            ("toggle_sidebar", defaults.toggle_sidebar.clone()),
            ("execute_tool", defaults.execute_tool.clone()),
            ("clear_input", defaults.clear_input.clone()),
            ("copy_output", defaults.copy_output.clone()),
            ("toggle_settings", defaults.toggle_settings.clone()),
            ("switch_tool", defaults.switch_tool.clone()),
            ("open_history", defaults.open_history.clone()),
            ("search", defaults.search.clone()),
            ("close_panel", defaults.close_panel.clone()),
            ("save_file", defaults.save_file.clone()),
            ("global_search", defaults.global_search.clone()),
            ("cycle_naming_case", defaults.cycle_naming_case.clone()),
            ("toggle_case", defaults.toggle_case.clone()),
            ("new_file", defaults.new_file.clone()),
            ("open_file", defaults.open_file.clone()),
            ("save_all", defaults.save_all.clone()),
            ("close_editor", defaults.close_editor.clone()),
            ("close_all_editors", defaults.close_all_editors.clone()),
            (
                "toggle_editor_sidebar",
                defaults.toggle_editor_sidebar.clone(),
            ),
            ("next_tab", defaults.next_tab.clone()),
            ("previous_tab", defaults.previous_tab.clone()),
            ("reopen_closed_tab", defaults.reopen_closed_tab.clone()),
            ("navigate_edit_back", defaults.navigate_edit_back.clone()),
            (
                "navigate_edit_forward",
                defaults.navigate_edit_forward.clone(),
            ),
            ("diff_prev_change", defaults.diff_prev_change.clone()),
            ("diff_next_change", defaults.diff_next_change.clone()),
        ];
        self.config.shortcuts = defaults;
        self.shortcut_draft = None;
        for (key, value) in pairs {
            self.set_config_value(
                match key {
                    "toggle_sidebar" => "shortcuts.toggle_sidebar",
                    "execute_tool" => "shortcuts.execute_tool",
                    "clear_input" => "shortcuts.clear_input",
                    "copy_output" => "shortcuts.copy_output",
                    "toggle_settings" => "shortcuts.toggle_settings",
                    "switch_tool" => "shortcuts.switch_tool",
                    "open_history" => "shortcuts.open_history",
                    "search" => "shortcuts.search",
                    "close_panel" => "shortcuts.close_panel",
                    "save_file" => "shortcuts.save_file",
                    "global_search" => "shortcuts.global_search",
                    "cycle_naming_case" => "shortcuts.cycle_naming_case",
                    "toggle_case" => "shortcuts.toggle_case",
                    "new_file" => "shortcuts.new_file",
                    "open_file" => "shortcuts.open_file",
                    "save_all" => "shortcuts.save_all",
                    "close_editor" => "shortcuts.close_editor",
                    "close_all_editors" => "shortcuts.close_all_editors",
                    "toggle_editor_sidebar" => "shortcuts.toggle_editor_sidebar",
                    "next_tab" => "shortcuts.next_tab",
                    "previous_tab" => "shortcuts.previous_tab",
                    "reopen_closed_tab" => "shortcuts.reopen_closed_tab",
                    "navigate_edit_back" => "shortcuts.navigate_edit_back",
                    "navigate_edit_forward" => "shortcuts.navigate_edit_forward",
                    "diff_prev_change" => "shortcuts.diff_prev_change",
                    "diff_next_change" => "shortcuts.diff_next_change",
                    _ => "shortcuts.open_command_palette",
                },
                serde_json::Value::String(value),
                window,
                cx,
            );
        }
        crate::state::actions::apply_config(cx, &self.config.shortcuts);
        self.push_toast(
            i18n::t(self.lang, "settings.shortcuts_saved_toast"),
            ToastKind::Success,
            window,
            cx,
        );
        cx.notify();
    }

    /// 自定义强调色取色器（仅 Custom 调色板渲染）。
    #[allow(dead_code)]
    pub const fn accent_picker(&self) -> &Entity<ColorPickerState> {
        &self.accent_picker
    }

    #[allow(dead_code)]
    pub const fn accent_invalid(&self) -> bool {
        self.accent_invalid
    }

    /// HEX 输入变化：校验 → 同步取色器 → Custom 模式下实时应用。
    fn on_accent_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.accent_input.read(cx).value().trim().to_string();
        let parsed = parse_accent_hex(&raw);
        self.accent_invalid = parsed.is_none();
        if let Some(accent) = parsed {
            self.accent_picker.update(cx, |picker, cx| {
                picker.set_value(Hsla::from(gpui::rgb(accent)), window, cx);
            });
            if self.palette() == PaletteId::Custom {
                self.apply_accent(window, cx);
            }
        }
        cx.notify();
    }

    /// 应用自定义 accent 色（#RGB / #RRGGBB）；写入 `config.theme.accent_color`
    /// 并按 Tauri 规则派生前景与 hover 底色。
    pub fn apply_accent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.accent_input.read(cx).value().trim().to_string();
        let Some(value) = parse_accent_hex(&raw) else {
            self.push_toast(
                i18n::t(self.lang, "settings.accent_invalid"),
                ToastKind::Error,
                window,
                cx,
            );
            return;
        };
        let normalized = format!("#{value:06X}");
        self.config.theme.accent_color.clone_from(&normalized);
        self.set_config_value(
            "theme.accent_color",
            serde_json::Value::String(normalized),
            window,
            cx,
        );
        let resolved = self.palette.resolve(appearance_dark(window.appearance()));
        apply_theme(cx, resolved);
        crate::platform::apply_window_dark_mode(window, resolved.is_dark());
        apply_accent_tokens(Theme::global_mut(cx), value);
        sync_base(cx);
        cx.notify();
    }

    /// 剪贴板智能检测开关（立即生效并持久化）。
    pub fn toggle_smart_detection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let enabled = !self.is_smart_detection_enabled();
        self.set_smart_detection(enabled, window, cx);
    }

    pub fn fonts(&self) -> &[String] {
        &self.fonts
    }

    /// 写入单个配置键；先更新内存快照再异步落盘（失败时记录日志）。
    #[allow(clippy::unused_self)]
    pub fn set_config_value(
        &mut self,
        key: &'static str,
        value: serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // 测试进程共享同一 ToolService/真实配置目录；单元测试只验证内存态，
        // 由用例自身断言 `self.config`，不得把临时偏好写进用户真实 config.json。
        if cfg!(test) {
            return;
        }
        if let Some(service) = ToolService::global() {
            cx.spawn_in(window, async move |this, async_cx| {
                let result = service.config_set(key, value).await;
                if let Err(error) = result {
                    tracing::warn!(?error, key, "failed to persist config");
                    return;
                }
                let fresh = service.config_all().await;
                let _ = this.update_in(async_cx, |this, _window, cx| {
                    crate::ui::tools::config::set_editor_font_size(fresh.editor.display.font_size);
                    this.config = fresh;
                    cx.notify();
                });
            })
            .detach();
        }
    }

    pub fn set_language(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<Self>) {
        self.lang = lang;
        self.prefs.data_mut().language = lang.code().to_string();
        self.prefs.save_async();
        self.search.update(cx, |state, cx| {
            state.set_placeholder(
                i18n::t(lang, "chrome.sidebar.search_placeholder"),
                window,
                cx,
            );
        });
        self.palette_input.update(cx, |state, cx| {
            state.set_placeholder(i18n::t(lang, "chrome.palette.placeholder"), window, cx);
        });
        gpui::component::set_locale(lang.code());
        i18n::set_current(lang);
        // 文档/编辑类工具保留未保存内容与 Tab：只刷新缓存文案；其余轻量工具重建。
        let mut kept = HashMap::new();
        for (id, view) in self.tool_views.drain() {
            if PRESERVED_TOOL_VIEWS.contains(&id) {
                view.update(cx, |view, cx| view.relocalize(lang, window, cx));
                kept.insert(id, view);
            }
        }
        self.tool_views = kept;
        self.tool_view_order
            .retain(|id| self.tool_views.contains_key(id));
        if let Some(entry) = self.current_tool {
            if let Some(view) = self.tool_views.get(entry.id).cloned() {
                self.tool_view = Some(view);
            } else {
                let view = self.ensure_tool_view(entry.id, window, cx);
                self.tool_view = Some(view);
            }
        }
        self.refresh_all_regions(cx);
        cx.notify();
    }

    pub const fn update_checking(&self) -> bool {
        self.update_checking
    }

    /// 当前平台在 `latest.json` 中的平台键（与 Tauri updater 命名一致）。
    pub const fn update_platform_key() -> &'static str {
        #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
        {
            "windows-x86_64"
        }
        #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
        {
            "windows-aarch64"
        }
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            "darwin-aarch64"
        }
        #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
        {
            "darwin-x86_64"
        }
        #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
        {
            "linux-aarch64"
        }
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        {
            "linux-x86_64"
        }
        #[cfg(not(any(
            all(
                target_os = "windows",
                any(target_arch = "x86_64", target_arch = "aarch64")
            ),
            all(
                target_os = "macos",
                any(target_arch = "x86_64", target_arch = "aarch64")
            ),
            all(
                target_os = "linux",
                any(target_arch = "x86_64", target_arch = "aarch64")
            ),
        )))]
        {
            "unknown"
        }
    }

    /// 当前平台键前缀（`windows` / `darwin` / `linux`），用于匹配 `-nsis` 等变体。
    const fn update_platform_prefix() -> &'static str {
        #[cfg(target_os = "windows")]
        {
            "windows-"
        }
        #[cfg(target_os = "macos")]
        {
            "darwin-"
        }
        #[cfg(target_os = "linux")]
        {
            "linux-"
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
        {
            ""
        }
    }

    /// 更新弹窗是否应显示：检查到新版本（「稍后再说」清空状态即关闭）。
    pub const fn update_dialog_open(&self) -> bool {
        matches!(
            self.update_status.as_ref(),
            Some(UpdateStatus::Available(_))
        )
    }

    /// 下载进度百分比；`None` 表示服务器未提供长度（不确定态）。
    pub const fn update_progress(&self) -> Option<u8> {
        self.update_progress
    }

    pub const fn update_status(&self) -> Option<&UpdateStatus> {
        self.update_status.as_ref()
    }

    pub const fn update_installing(&self) -> bool {
        self.update_installing
    }

    pub fn update_install_error(&self) -> Option<&str> {
        self.update_install_error.as_deref()
    }

    /// 下载并安装更新：latest.json 提供 url + minisign 签名，验签通过后静默运行
    /// 安装器并退出应用。没有签名时不做任何执行，界面会退回手动下载。
    pub fn install_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.update_installing {
            return;
        }
        let Some(UpdateStatus::Available(info)) = self.update_status.clone() else {
            return;
        };
        let (Some(url), Some(signature)) = (info.url.clone(), info.signature.clone()) else {
            self.update_install_error =
                Some(i18n::t(self.lang, "settings.install_failed_no_signature").to_string());
            cx.notify();
            return;
        };
        self.update_installing = true;
        self.update_install_error = None;
        self.update_progress = Some(0);
        cx.notify();

        // 后台下载把百分比写进原子量；UI 任务每 80ms 取一次并重绘，
        // 避免为每个数据块跨线程唤醒主线程（GitHub 下载可达数千块）。
        let progress = Arc::new(AtomicU8::new(0));
        let finished = Arc::new(AtomicBool::new(false));
        let progress_writer = Arc::clone(&progress);
        let finished_writer = Arc::clone(&finished);

        self.update_progress_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            loop {
                async_cx
                    .background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
                if finished.load(Ordering::Relaxed) {
                    break;
                }
                let raw = progress.load(Ordering::Relaxed);
                let _ = this.update_in(async_cx, |this, _, cx| {
                    this.update_progress = (raw != UNKNOWN_PROGRESS).then_some(raw);
                    cx.notify();
                });
            }
        }));

        self.update_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let version = info.version.clone();
            let result = async_cx
                .background_executor()
                .spawn(async move {
                    let result = crate::boot::updater::download_and_install_with_progress(
                        &version,
                        &url,
                        &signature,
                        |downloaded, total| {
                            let percent = crate::boot::updater::progress_percent(downloaded, total)
                                .unwrap_or(UNKNOWN_PROGRESS);
                            progress_writer.store(percent, Ordering::Relaxed);
                        },
                    );
                    finished_writer.store(true, Ordering::Relaxed);
                    result
                })
                .await;
            match result {
                Ok(()) => {
                    // 安装器已启动；退出当前进程让安装器替换 exe。
                    std::process::exit(0);
                }
                Err(error) => {
                    let _ = this.update_in(async_cx, |this, window, cx| {
                        this.update_installing = false;
                        this.update_progress = None;
                        this.update_install_error = Some(error.clone());
                        this.push_toast(
                            i18n::t_with(
                                this.lang,
                                "settings.install_failed_toast",
                                &[("message", &error)],
                            ),
                            ToastKind::Error,
                            window,
                            cx,
                        );
                        cx.notify();
                    });
                }
            }
        }));
        cx.notify();
    }

    /// 关闭「发现新版本」提示（「稍后再说」）；安装期间禁止关闭。
    pub fn dismiss_update(&mut self, cx: &mut Context<Self>) {
        if self.update_installing {
            return;
        }
        self.update_status = None;
        self.update_install_error = None;
        self.update_progress = None;
        cx.notify();
    }

    /// 检查 GitHub Releases 的 `latest.json`；只读版本号，不自动下载。
    pub fn check_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.update_checking || self.update_installing {
            return;
        }
        self.update_checking = true;
        self.update_status = None;
        self.update_progress = None;
        self.update_install_error = None;
        self.update_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let remote = async_cx
                .background_executor()
                .spawn(async {
                    let response = ureq::get(UPDATE_LATEST_URL)
                        .timeout(std::time::Duration::from_secs(6))
                        .call()
                        .ok()?;
                    let body = response.into_string().ok()?;
                    let json: serde_json::Value = serde_json::from_str(&body).ok()?;
                    let version = json.get("version")?.as_str()?.to_string();
                    let published = json
                        .get("pub_date")
                        .and_then(serde_json::Value::as_str)
                        .map(ToString::to_string);
                    let platforms = json.get("platforms").and_then(serde_json::Value::as_object);
                    let platform = platforms.and_then(|platforms| {
                        platforms.get(Self::update_platform_key()).or_else(|| {
                            platforms
                                .iter()
                                .find(|(key, _)| key.starts_with(Self::update_platform_prefix()))
                                .map(|(_, value)| value)
                        })
                    });
                    let size = platform
                        .and_then(|platform| platform.get("size"))
                        .and_then(serde_json::Value::as_u64);
                    let url = platform
                        .and_then(|platform| platform.get("url"))
                        .and_then(serde_json::Value::as_str)
                        .map(ToString::to_string);
                    let signature = platform
                        .and_then(|platform| platform.get("signature"))
                        .and_then(serde_json::Value::as_str)
                        .map(ToString::to_string);
                    let notes = json
                        .get("notes")
                        .and_then(serde_json::Value::as_str)
                        .map(ToString::to_string);
                    Some(UpdateAvailability {
                        version,
                        published,
                        size,
                        notes,
                        url,
                        signature,
                    })
                })
                .await;
            let status = match remote {
                Some(info) if is_newer_version(&info.version, env!("CARGO_PKG_VERSION")) => {
                    UpdateStatus::Available(info)
                }
                Some(_) => UpdateStatus::Latest,
                None => UpdateStatus::Failed,
            };
            let _ = this.update_in(async_cx, |this, _, cx| {
                this.update_checking = false;
                this.update_status = Some(status);
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// 注册 / 撤销便携版文件关联（HKCU，用户级、可逆）。
    pub fn toggle_file_associations(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let result = if crate::boot::file_assoc::is_registered() {
            crate::boot::file_assoc::unregister()
        } else {
            std::env::current_exe()
                .map_err(|error| error.to_string())
                .and_then(|exe| crate::boot::file_assoc::register(&exe))
        };
        match result {
            Ok(()) => self.push_toast(
                i18n::t(self.lang, "chrome.about.file_assoc_done"),
                ToastKind::Success,
                window,
                cx,
            ),
            Err(error) => self.push_toast(
                i18n::t_with(
                    self.lang,
                    "chrome.about.file_assoc_failed",
                    &[("message", &error)],
                ),
                ToastKind::Error,
                window,
                cx,
            ),
        }
        cx.notify();
    }

    pub fn open_overlay(&mut self, overlay: Overlay, window: &mut Window, cx: &mut Context<Self>) {
        // 与 Tauri 的 keyed 重挂载一致：每次打开都回到默认分区。
        match overlay {
            Overlay::Settings => {
                self.ensure_fonts_loaded(window, cx);
                self.settings_menu = SettingsMenu::Theme;
                self.settings_tools_tab = ToolsTab::Editor;
                self.settings_highlight = false;
                self.settings_anchor = None;
                self.capturing_shortcut = None;
                self.shortcut_draft = None;
            }
            Overlay::About => {
                self.about_section = AboutSection::Info;
                self.about_expanded = Some(0);
                self.about_components_rust = false;
                self.about_component_expanded = None;
            }
            Overlay::CommandPalette | Overlay::Search => {
                self.invalidate_text_cache();
            }
        }
        // 记录打开前的焦点，关闭时归还；浮层自身焦点不作为归还目标。
        self.overlay_return_focus = window
            .focused(cx)
            .filter(|handle| handle != &self.overlay_focus);
        // 重开时立刻结束上一次退场，避免两层浮层叠加。
        self.overlay_leaving = None;
        self.overlay_exit_epoch += 1;
        self.overlay = Some(overlay);
        self.overlay_drag = None;
        // 浮层遮住当前工具时暂停其后台轮询；关闭浮层后恢复（见 close_overlay）。
        if self.view == View::Tool
            && let Some(view) = self.tool_view.clone()
        {
            view.update(cx, |view, cx| view.set_active(false, window, cx));
        }
        let handle = self.overlay_focus.clone();
        window.focus(&handle, cx);
        self.redraw_region(RegionKind::Overlay, cx);
        // 浮层区域不缓存渲染树：同时通知壳层，确保首次打开就按新状态重建。
        cx.notify();
    }

    /// 首次打开设置页时枚举系统字体并补全两个下拉；之后复用缓存。
    fn ensure_fonts_loaded(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.fonts_loaded || self.fonts_loading {
            return;
        }
        // 测试环境没有 DirectWrite 后台线程的必要：同步取 gpui 字体表，
        // 保证设置页断言稳定（生产路径必须走后台枚举）。
        #[cfg(test)]
        {
            let fonts = cx.text_system().all_font_names();
            self.apply_font_list(&fonts, window, cx);
            self.fonts_loaded = true;
        }
        #[cfg(all(not(test), windows))]
        {
            self.fonts_loading = true;
            self.fonts_task = Some(cx.spawn_in(window, async move |this, async_cx| {
                let fonts = async_cx
                    .background_executor()
                    .spawn(async { crate::platform::installed_font_families() })
                    .await;
                let _ = this.update_in(async_cx, |this, window, cx| {
                    this.fonts_loading = false;
                    this.fonts_loaded = true;
                    this.apply_font_list(&fonts, window, cx);
                    cx.notify();
                });
            }));
        }
        // macOS/Linux 的 gpui 字体表已经来自系统字体服务（CoreText/fontconfig），
        // 直接同步读取即可；不需要再维护一套平台枚举。
        #[cfg(all(not(test), not(windows)))]
        {
            let fonts = cx.text_system().all_font_names();
            self.apply_font_list(&fonts, window, cx);
            self.fonts_loaded = true;
        }
    }

    /// 写入字体候选：UI 字体按字母序；等宽字体按 Tauri 关键词评分优先。
    fn apply_font_list(&mut self, fonts: &[String], window: &mut Window, cx: &mut Context<Self>) {
        let lang = self.lang;
        let saved_mono = self.prefs.data().font_mono.clone();
        let ui_items =
            font_select_items(fonts, i18n::t(lang, "settings.font_ui_default"), false, "");
        let mono_items = font_select_items(
            fonts,
            i18n::t(lang, "settings.font_mono_default"),
            true,
            &saved_mono,
        );
        self.fonts = fonts.to_vec();
        self.font_ui_select.update(cx, |state, cx| {
            state.set_items(SearchableVec::new(ui_items), window, cx);
        });
        self.font_mono_select.update(cx, |state, cx| {
            state.set_items(SearchableVec::new(mono_items), window, cx);
        });
    }

    /// 关闭当前浮层：先播 167ms 缩放 + 100ms 淡出，动画结束才清掉退场槽位。
    pub fn close_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 更新下载/安装期间禁止关掉关于页（Tauri 模态同语义）。
        if self.update_installing && self.overlay == Some(Overlay::About) {
            return;
        }
        self.overlay_drag = None;
        // 设置面板关闭即丢弃未保存的快捷键草稿(Tauri 表单同语义)。
        self.shortcut_draft = None;
        self.settings_highlight = false;
        self.settings_anchor = None;
        let Some(overlay) = self.overlay.take() else {
            return;
        };
        // 关闭后编辑器内容可能继续变化，下次打开重新扫描。
        self.invalidate_text_cache();
        // 浮层关闭后恢复当前工具的后台轮询。
        if self.view == View::Tool
            && let Some(view) = self.tool_view.clone()
        {
            view.update(cx, |view, cx| view.set_active(true, window, cx));
        }
        let return_focus = self
            .overlay_return_focus
            .take()
            .unwrap_or_else(|| self.root_focus.clone());
        window.focus(&return_focus, cx);
        self.overlay_exit_epoch += 1;
        if cx.reduce_motion() {
            self.overlay_leaving = None;
            self.redraw_region(RegionKind::Overlay, cx);
            cx.notify();
            return;
        }
        self.overlay_leaving = Some(overlay);
        let epoch = self.overlay_exit_epoch;
        self.redraw_region(RegionKind::Overlay, cx);
        cx.notify();
        cx.spawn_in(window, async move |this, async_cx| {
            async_cx
                .background_executor()
                .timer(crate::ui::motion::PANEL_EXIT_SCALE)
                .await;
            let _ = this.update_in(async_cx, |this, _, cx| {
                if this.overlay_exit_epoch == epoch {
                    this.overlay_leaving = None;
                    this.refresh_region(RegionKind::Overlay, cx);
                }
            });
        })
        .detach();
    }

    /// 关闭当前浮层；历史/扩展页返回当前工具或欢迎页（`Esc` / `close_panel`）。
    pub fn close_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.overlay.is_some() {
            self.close_overlay(window, cx);
            return;
        }
        if !matches!(self.view, View::History | View::Extensions) {
            return;
        }
        if let Some(id) = self.current_tool.map(|entry| entry.id) {
            let view = self.ensure_tool_view(id, window, cx);
            self.tool_view = Some(view);
            self.view = View::Tool;
        } else {
            self.view = View::Welcome;
        }
        self.focus_root(window, cx);
        self.begin_page_transition(cx);
        self.refresh_region(RegionKind::Titlebar, cx);
        self.refresh_region(RegionKind::Navigation, cx);
        self.refresh_region(RegionKind::Content, cx);
        cx.notify();
    }

    /// Ctrl+K。打开时清空查询并聚焦输入框；再按一次关闭。
    pub fn toggle_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.overlay == Some(Overlay::CommandPalette) {
            self.close_overlay(window, cx);
            return;
        }
        self.overlay_leaving = None;
        self.overlay_exit_epoch += 1;
        self.overlay = Some(Overlay::CommandPalette);
        self.palette_query.clear();
        self.palette_selection = 0;
        self.palette_selection_active = false;
        self.palette_input.update(cx, |state, cx| {
            state.set_value("", window, cx);
        });
        let handle = self.palette_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        self.redraw_region(RegionKind::Overlay, cx);
    }

    /// 命令面板固定操作；与 Tauri 一致排序：弹出当前工具 → 主页 → 设置 → 历史 → 清空历史。
    /// 有查询词时按本地化标签过滤（与 Tauri `fuzzyRank` 的可见效果对齐）。
    pub fn palette_actions(&self) -> Vec<PaletteAction> {
        let mut actions = Vec::new();
        if !self.is_popout() && self.current_tool.is_some() {
            actions.push(PaletteAction::Popout);
        }
        actions.push(PaletteAction::Home);
        actions.push(PaletteAction::Settings);
        actions.push(PaletteAction::History);
        actions.push(PaletteAction::ClearHistory);

        let query = self.palette_query.trim().to_lowercase();
        if query.is_empty() {
            return actions;
        }
        actions.retain(|action| {
            let (key, english) = match action {
                PaletteAction::Home => ("chrome.palette.back_home", "home welcome"),
                PaletteAction::History => ("chrome.palette.open_history", "history"),
                PaletteAction::Settings => ("chrome.palette.open_settings", "settings preferences"),
                PaletteAction::Popout => ("chrome.palette.popout_current", "popout window"),
                PaletteAction::ClearHistory => ("chrome.palette.clear_history", "clear history"),
            };
            i18n::t(self.lang, key).to_lowercase().contains(&query) || english.contains(&query)
        });
        actions
    }

    /// 命令面板固定操作数量。
    pub fn palette_action_count(&self) -> usize {
        self.palette_actions().len()
    }

    /// 命令面板「逻辑选中行」→ 滚动容器直接子元素索引。
    ///
    /// 列表由分组标题 + 行 + 空态交错组成；`ScrollHandle::scroll_to_item`
    /// 只认直接子元素，因此必须把选中的检测行/工具行/动作行换算成子索引。
    fn palette_child_index(&self, selected: usize) -> Option<usize> {
        palette_child_index_for(
            self.clipboard_detections().len(),
            self.palette_results().len(),
            self.palette_action_count(),
            selected,
        )
    }

    /// 全局搜索「逻辑选中行」→ 滚动容器直接子元素索引（文本模式含文件分组头，
    /// 功能模式含类别分组头）。
    fn search_child_index(&self, selected: usize, cx: &gpui::App) -> Option<usize> {
        self.global_results(cx).get(selected)?;
        if self.global_mode == SearchMode::Text {
            let counts = self
                .text_groups(cx)
                .iter()
                .map(|group| group.matches.len())
                .collect::<Vec<_>>();
            return text_search_child_index(&counts, selected);
        }
        let results = self.global_results(cx);
        let mut headers = 1; // 第一组标题
        for pair in results[..=selected].windows(2) {
            if pair[0].kind != pair[1].kind {
                headers += 1;
            }
        }
        Some(selected + headers)
    }

    pub fn move_palette_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count =
            self.clipboard.len() + self.palette_results().len() + self.palette_action_count();
        if count == 0 {
            return;
        }
        if !self.palette_selection_active {
            self.palette_selection_active = true;
            self.palette_selection = if delta > 0 { 0 } else { count - 1 };
            if let Some(index) = self.palette_child_index(self.palette_selection) {
                self.palette_scroll.scroll_to_item(index);
            }
            self.refresh_region(RegionKind::Overlay, cx);
            return;
        }
        let next = self
            .palette_selection
            .saturating_add_signed(delta)
            .min(count - 1);
        if next != self.palette_selection {
            self.palette_selection = next;
            if let Some(index) = self.palette_child_index(next) {
                self.palette_scroll.scroll_to_item(index);
            }
            self.refresh_region(RegionKind::Overlay, cx);
        }
    }

    pub fn confirm_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.palette_selection_active {
            return;
        }
        let clipboard_len = self.clipboard.len();
        if self.palette_selection < clipboard_len {
            let detection = self.clipboard[self.palette_selection];
            let text = self.clipboard_text.clone();
            if !text.is_empty() {
                self.request_handoff(detection.tool_id, text);
            }
            self.overlay = None;
            self.open_tool(detection.tool_id, window, cx);
            return;
        }

        let after_clipboard = self.palette_selection - clipboard_len;
        let results = self.palette_results();
        if let Some(entry) = results.get(after_clipboard) {
            let id = entry.id;
            self.overlay = None;
            // 命令面板同时收纳设置 / 扩展等特殊页；统一走 open_entry，
            // 否则键盘确认会把特殊页当作工具创建出 Empty 占位。
            self.open_entry(id, window, cx);
            return;
        }

        let action_index = after_clipboard.saturating_sub(results.len());
        let Some(action) = self.palette_actions().get(action_index).copied() else {
            return;
        };
        self.overlay = None;
        match action {
            PaletteAction::Home => self.show_welcome(window, cx),
            PaletteAction::History => self.show_history(window, cx),
            PaletteAction::Settings => self.open_overlay(Overlay::Settings, window, cx),
            PaletteAction::Popout => self.open_popout_current(window, cx),
            PaletteAction::ClearHistory => {
                self.redraw_region(RegionKind::Overlay, cx);
                self.clear_history(window, cx);
            }
        }
    }

    /// 命令面板操作行的点击入口；`index` 是操作在操作区的序号。
    pub fn run_palette_action(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.palette_selection = self.clipboard.len() + self.palette_results().len() + index;
        self.palette_selection_active = true;
        self.confirm_palette(window, cx);
    }

    /// 打开当前工具的 popout；已打开则提到前台（单实例）。
    pub fn open_popout_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_popout() {
            return;
        }
        if let Some(entry) = self.current_tool {
            self.open_popout(entry, window, cx);
        }
    }

    pub fn open_popout(
        &mut self,
        entry: &'static Entry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(handle) = self.shared.popouts.borrow().get(entry.id).copied() {
            let activated = handle
                .update(cx, |_, window, _| window.activate_window())
                .is_ok();
            if activated {
                return;
            }
            // 句柄对应的窗口已关闭（异常路径），清掉后重新创建。
            self.shared.popouts.borrow_mut().remove(entry.id);
        }

        let label = format!("{POPOUT_LABEL_PREFIX}{}", entry.id);
        let (width, height) = catalog::popout_size(entry);
        let fallback = Bounds::centered(None, size(px(width), px(height)), cx);
        let scale = crate::state::window_state::system_scale();
        let window_bounds = self
            .shared
            .window_state
            .borrow()
            .get(&label)
            .map_or(WindowBounds::Windowed(fallback), |state| {
                state.window_bounds(fallback, scale)
            });

        let options = WindowOptions {
            window_bounds: Some(window_bounds),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some(catalog::name(entry, self.lang).into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            app_owns_titlebar_drag: true,
            window_background: crate::platform::window_background(),
            window_min_size: Some(size(px(480.), px(360.))),
            inactive_frame_interval: None,
            ..Default::default()
        };

        // 主窗与 popout 渲染同一个 ToolView 实体：关闭弹窗后内容天然保留，
        // 不需要按工具做快照回写（Tauri 侧经 localStorage rehydrate 达到同一效果）。
        let tool_view = self.ensure_tool_view(entry.id, window, cx);
        let shared = self.shared.clone();
        let prefs_path = prefs_path();
        let mode = WindowMode::Popout(entry.id);
        let task = gpui::open_window(options, cx, move |window, cx| {
            cx.new(|cx| {
                Self::with_prefs(
                    PrefsStore::load(&prefs_path),
                    shared,
                    mode,
                    window,
                    cx,
                    Some(tool_view),
                )
            })
        });
        let entry_id = entry.id;
        cx.spawn(async move |this, cx| match task.await {
            Ok((handle, _view)) => {
                let updated = this.update(cx, |this, cx| {
                    this.shared.popouts.borrow_mut().insert(entry_id, handle);
                    if this
                        .current_tool
                        .is_some_and(|current| current.id == entry_id)
                    {
                        this.tool_view = None;
                    }
                    cx.notify();
                });
                if updated.is_err() {
                    tracing::warn!(tool_id = entry_id, "shell dropped before popout opened");
                }
            }
            Err(error) => {
                tracing::error!(?error, tool_id = entry_id, "failed to open popout");
            }
        })
        .detach();
    }

    /// popout 关闭后重新对账：清掉失效句柄，并在当前工具不再有弹窗时恢复视图。
    fn reconcile_popouts(&mut self, cx: &mut Context<Self>) {
        let current = self.current_tool.map(|entry| entry.id);
        let current_has_popout =
            current.is_some_and(|id| self.shared.popouts.borrow().contains_key(id));
        if current_has_popout {
            self.tool_view = None;
        } else if let Some(id) = current
            && self.tool_view.is_none()
        {
            self.tool_view = self.tool_views.get(id).cloned();
        }
        cx.notify();
    }

    /// 注册窗口几何持久化与关闭清理；每个 shell 只执行一次。
    fn track_window(&mut self, window: &mut Window, cx: &Context<Self>) {
        if self.tracked {
            return;
        }
        self.tracked = true;

        let label = self.window_label();
        let shared = self.shared.clone();
        self.bounds_sub = Some(cx.observe_window_bounds(window, move |this, window, cx| {
            let maximized = window.is_maximized();
            if this.window_maximized != maximized {
                this.window_maximized = maximized;
                this.refresh_region(RegionKind::Titlebar, cx);
            }
            let mut state = shared.window_state.borrow_mut();
            state.record_window(&label, window);
            state.save_throttled();
        }));

        let label = self.window_label();
        let shared = self.shared.clone();
        let popout_id = match self.mode {
            WindowMode::Main => None,
            WindowMode::Popout(id) => Some(id),
        };
        window.on_window_should_close(cx, move |window, cx| {
            if let Some(hook) = shared.close_flush_hook.borrow().as_ref() {
                hook(cx);
            }
            let mut state = shared.window_state.borrow_mut();
            state.record_window(&label, window);
            if let Some(id) = popout_id {
                state.remove(&label);
                shared.popouts.borrow_mut().remove(id);
            }
            state.save();
            drop(state);
            if popout_id.is_some()
                && let Some(hook) = shared.popout_closed_hook.borrow().as_ref()
            {
                hook(cx);
            }
            true
        });
    }

    /// 聚焦根视图：全局快捷键可用，同时不产生输入光标闪烁。
    fn focus_root(&self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.root_focus.clone();
        window.focus(&handle, cx);
    }

    fn window_label(&self) -> String {
        match self.mode {
            WindowMode::Main => "main".to_string(),
            WindowMode::Popout(id) => format!("{POPOUT_LABEL_PREFIX}{id}"),
        }
    }
}

impl QraftShell {
    /// 区域视图的实际内容；`ui::regions::Region` 通过 shell 实体转发到这里。
    pub(crate) fn render_region(
        &mut self,
        kind: RegionKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        match kind {
            RegionKind::Titlebar => {
                crate::ui::titlebar::render(self, window, cx).into_any_element()
            }
            RegionKind::Navigation => crate::ui::sidebar::render(self, window, cx),
            RegionKind::Content => {
                let content = match self.view {
                    View::Welcome => {
                        crate::ui::welcome::render(self, window, cx).into_any_element()
                    }
                    View::Tool => crate::ui::tool_panel::render(self, cx),
                    View::Extensions => crate::ui::extensions::render(self, cx).into_any_element(),
                    View::History => {
                        crate::ui::history::render(self, window, cx).into_any_element()
                    }
                };
                // 剪贴板检测条在内容区顶部（侧栏右侧），与 Tauri 一致。
                let mut column = div()
                    .size_full()
                    .min_h_0()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .overflow_hidden();
                if let Some(bar) = clipboard_bar(self, cx) {
                    column = column.child(bar);
                }
                let page = column.child(content).into_any_element();
                if self.page_epoch == 0 || cx.reduce_motion() {
                    page
                } else {
                    // WinUI 页面切换：250ms 24px 水平位移。绘制期变换补丁未随
                    // gpui-kit 1.0 迁移，这里改用相对定位偏移。只包 View 页面，
                    // Settings/About 已有自己的浮层动效。
                    div()
                        .size_full()
                        .min_h_0()
                        .child(page)
                        .with_animation(
                            gpui::SharedString::from(format!("qraft-page-{}", self.page_epoch)),
                            Animation::new(crate::ui::motion::PAGE_TRANSITION)
                                .with_easing(gpui::ease_out_quint()),
                            |this, progress| this.relative().left(px(24.0 * (1.0 - progress))),
                        )
                        .into_any_element()
                }
            }
            RegionKind::Overlay => {
                if let Some(overlay) = self.overlay {
                    crate::ui::overlays::render(self, overlay, false, window, cx)
                } else if let Some(overlay) = self.overlay_leaving {
                    // 退场中的浮层只负责画面，不再接收键盘 / 拖拽交互。
                    crate::ui::overlays::render(self, overlay, true, window, cx)
                } else {
                    div().into_any_element()
                }
            }
            RegionKind::Toast => toast_layer(self, cx),
        }
    }
}

/// 退出时把尚未落盘的偏好同步写一次（`save_async` 可能仍在后台线程）。
impl Drop for QraftShell {
    fn drop(&mut self) {
        self.prefs.save();
    }
}

impl Render for QraftShell {
    #[allow(clippy::too_many_lines)]
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::boot::startup::first_frame();
        // 与 Tauri `bg-background-layer` 一致：结构层按主题透明度叠加在 Mica 上；
        // Opaque 回退（Win10 / --opaque-window）保持实色，避免透出窗口底色。
        let base_alpha = if self.surface_translucent() {
            crate::theme::layer_alpha(self.palette(), "layer-base").unwrap_or(1.)
        } else {
            1.
        };
        let background = cx.theme().background.opacity(base_alpha);
        let is_popout = self.is_popout();

        let titlebar = self.region(
            RegionKind::Titlebar,
            gpui::StyleRefinement::default()
                .w_full()
                .h(px(crate::ui::titlebar::TITLEBAR_HEIGHT))
                .flex_shrink_0(),
            cx,
        );
        // 主窗内容区是浮在框架上的一张圆角「纸面」（Arke 式带留白纸面）：
        // 右侧与底部留 4px 缝隙、8px 圆角、表面色与发丝描边；popout 保持满幅。
        let content = if is_popout {
            self.region(
                RegionKind::Content,
                gpui::StyleRefinement::default()
                    .flex_1()
                    .min_w_0()
                    .min_h_0(),
                cx,
            )
        } else {
            let theme = cx.theme();
            // `region()` 返回的 cached view 样式只参与布局，不绘制背景/圆角/描边，
            // 纸面视觉必须由普通 div 承载，否则内容区看不到这一圈发丝线。
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .rounded(px(8.))
                .overflow_hidden()
                .bg(theme.popover)
                .border_1()
                .border_color(theme.border)
                .child(
                    self.region(
                        RegionKind::Content,
                        gpui::StyleRefinement::default()
                            .flex_1()
                            .min_w_0()
                            .min_h_0(),
                        cx,
                    ),
                )
                .into_any_element()
        };
        // 浮层与 Toast 始终占位为独立区域：打开/关闭只刷新该区域，不重建壳层。
        // 无内容时不创建 cached view，避免首帧为两个空区域付创建/布局成本；
        // 首次需要时再按需建立，之后保持复用。
        let overlay =
            if self.is_popout() || (self.overlay.is_none() && self.overlay_leaving.is_none()) {
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .into_any_element()
            } else {
                self.region(
                    RegionKind::Overlay,
                    gpui::StyleRefinement::default()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                    cx,
                )
            };
        let toast = if self.toasts.is_empty() {
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .into_any_element()
        } else {
            self.region(
                RegionKind::Toast,
                gpui::StyleRefinement::default()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                cx,
            )
        };
        // 侧栏是独立区域：搜索/展开分类只刷新它，不重建内容与工具视图。
        // 缓存视图不按内容测量，宽度必须显式给出（否则导航区域布局宽为 0，
        // 内容会压在侧栏上）。
        let navigation = self.region(
            RegionKind::Navigation,
            gpui::StyleRefinement::default()
                .w(px(self.sidebar_visual_width))
                .h_full()
                .flex_shrink_0(),
            cx,
        );

        // 壳层框架：主窗为「全高侧栏 + 右侧列（标题行 / 纸面内容）」，popout 只有
        // 满幅标题行与内容。侧栏列贯穿窗口全高，其品牌行与右侧标题行同高对齐。
        let body = if is_popout {
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .flex_col()
                .child(titlebar)
                .child(content)
        } else {
            let right = div()
                .flex()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .flex_col()
                .child(titlebar)
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .min_w_0()
                        .pr(px(4.))
                        .pb(px(4.))
                        .child(content),
                );
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .child(navigation)
                .child(right)
        };

        let mut root = div()
            .id("qraft-root")
            .track_focus(&self.root_focus)
            .key_context(actions::KEY_CONTEXT)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(background);

        root = root
            .child(body)
            .on_action(cx.listener(|this, _: &actions::ToggleSidebar, _, cx| {
                if this.can_run_global_actions() {
                    this.toggle_sidebar(cx);
                }
            }))
            .on_action(
                cx.listener(|this, _: &actions::ToggleCommandPalette, window, cx| {
                    if this.can_run_global_actions() {
                        this.toggle_command_palette(window, cx);
                    }
                }),
            )
            .on_action(cx.listener(|this, _: &actions::OpenSettings, window, cx| {
                if this.can_run_global_actions() {
                    this.open_overlay(Overlay::Settings, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &actions::OpenAbout, window, cx| {
                if this.can_run_global_actions() {
                    this.open_overlay(Overlay::About, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &actions::FocusSearch, window, cx| {
                if this.can_run_global_actions() {
                    this.open_search_dialog(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &actions::OpenHistory, window, cx| {
                if this.can_run_global_actions() {
                    this.show_history(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &actions::ClosePanel, window, cx| {
                if this.can_run_global_actions() {
                    this.close_panel(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &actions::ExecuteTool, window, cx| {
                if this.can_run_global_actions() {
                    this.tool_shortcut_execute(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &actions::ClearInput, window, cx| {
                if this.can_run_global_actions() {
                    this.tool_shortcut_clear_input(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &actions::CopyOutput, _, cx| {
                if this.can_run_global_actions() {
                    this.tool_shortcut_copy_output(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &actions::PasteImage, window, cx| {
                if this.can_run_global_actions() {
                    this.tool_shortcut_paste_image(window, cx);
                }
            }))
            .on_action(
                cx.listener(|this, _: &actions::CycleNamingCase, window, cx| {
                    if this.can_run_global_actions() {
                        this.tool_cycle_naming_case(window, cx);
                    }
                }),
            )
            .on_action(cx.listener(|this, _: &actions::ToggleCase, window, cx| {
                if this.can_run_global_actions() {
                    this.tool_toggle_case(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &actions::DiffPrevChange, _, cx| {
                if this.can_run_global_actions() {
                    this.tool_diff_navigate(false, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &actions::DiffNextChange, _, cx| {
                if this.can_run_global_actions() {
                    this.tool_diff_navigate(true, cx);
                }
            }))
            .on_action(
                cx.listener(|this, action: &actions::SendToTool, window, cx| {
                    if this.is_popout() {
                        return;
                    }
                    let Some(entry) = catalog::find(&action.tool_id) else {
                        return;
                    };
                    this.request_handoff_side(entry.id, action.text.to_string(), action.side);
                    this.open_tool(entry.id, window, cx);
                }),
            )
            // 外部文件拖入窗口时的整窗提示（工具自身的 dropzone 另有更强高亮）。
            .drag_over::<gpui::ExternalPaths>(|style, _, _, cx| {
                let theme = cx.theme();
                style.bg(theme::token_for(theme.background, "selected").unwrap_or(theme.accent))
            })
            .on_drop::<gpui::ExternalPaths>({
                let entity = cx.entity();
                move |paths, window, cx| {
                    entity.update(cx, |shell, cx| {
                        // 自带 dropzone 的工具在视图内处理拖放；其余位置按扩展名路由。
                        const SELF_DROP_TOOLS: [&str; 9] = [
                            "qrcode_tool",
                            "image_converter",
                            "png_compressor",
                            "image_metadata",
                            "color_blindness_simulator",
                            "video_to_gif",
                            "pdf_editor",
                            "office_editor",
                            "markdown_editor",
                        ];
                        if shell
                            .current_tool
                            .is_some_and(|entry| SELF_DROP_TOOLS.contains(&entry.id))
                        {
                            return;
                        }
                        for path in paths.paths().iter().filter(|path| path.is_file()) {
                            shell.open_path(path.clone(), window, cx);
                        }
                    });
                }
            })
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                if let Some(field) = this.capturing_shortcut() {
                    if key == "escape" {
                        this.cancel_shortcut_capture(cx);
                    } else if matches!(key, "backspace" | "delete")
                        && !event.keystroke.modifiers.control
                        && !event.keystroke.modifiers.alt
                        && !event.keystroke.modifiers.shift
                        && !event.keystroke.modifiers.platform
                    {
                        this.set_shortcut(field, String::new(), window, cx);
                    } else if let Some(combo) = combo_from_keystroke(&event.keystroke) {
                        this.set_shortcut(field, combo, window, cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                if key == "escape"
                    && this.overlay.is_none()
                    && this.overlay_leaving.is_none()
                    && matches!(this.view, View::History | View::Extensions)
                {
                    this.close_panel(window, cx);
                    cx.stop_propagation();
                }
            }));

        if !self.is_popout() {
            root = root.child(overlay);
        }
        root = root.child(toast);

        root
    }
}

/// 剪贴板检测条：命中建议最多 3 个 chip + 关闭。
#[allow(clippy::too_many_lines)]
fn clipboard_bar(shell: &QraftShell, cx: &Context<QraftShell>) -> Option<gpui::AnyElement> {
    if shell.clipboard.is_empty() {
        return None;
    }
    let theme = cx.theme();
    let lang = shell.lang();
    let hover = theme.accent;
    let primary = theme.muted_foreground;
    let bar_background = theme.background;

    let mut chips = div()
        .flex()
        .min_w_0()
        .flex_wrap()
        .items_center()
        .gap(px(6.));
    for detection in shell.clipboard.iter().take(3) {
        let tool_id = detection.tool_id;
        let reason = i18n::t(lang, detection.reason);
        let name = catalog::find(tool_id).map_or(tool_id, |entry| catalog::name(entry, lang));
        chips = chips.child(
            div()
                .id(format!("clipboard-chip-{tool_id}"))
                .role(gpui::Role::Button)
                .aria_label(format!("{reason} {name}"))
                .flex_shrink_0()
                .h(px(22.))
                .flex()
                .items_center()
                .gap(px(4.))
                .px(px(8.))
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .text_size(gpui::rems(12.0 / 15.0))
                .hover(move |style| style.bg(hover))
                .on_click(cx.listener(move |this, _, window, cx| {
                    // 与 Tauri 一致：先写 handoff 原文再切工具，目标工具激活时预填。
                    let text = this.detected_text().to_string();
                    if !text.is_empty() {
                        this.request_handoff(tool_id, text);
                    }
                    this.open_tool(tool_id, window, cx);
                }))
                .child(reason.to_string())
                .child(div().text_color(theme.muted_foreground).child("·"))
                .child(
                    div()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(name.to_string()),
                ),
        );
    }

    Some(
        div()
            .id("clipboard-detect-bar")
            .test_support()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(16.))
            .py(px(6.))
            .border_b_1()
            .border_color(theme.border)
            .bg(bar_background)
            .child(
                Icon::empty()
                    .path(crate::ui::icon_path("clipboard-check"))
                    .size(px(14.))
                    .text_color(primary),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t(lang, "chrome.detect.bar_label")),
            )
            .child(chips)
            .child(div().flex_1())
            .child(
                div()
                    .id("clipboard-detect-dismiss")
                    .role(gpui::Role::Button)
                    .flex_shrink_0()
                    .size(px(22.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.))
                    .aria_label(i18n::t(lang, "chrome.detect.bar_dismiss"))
                    .hover(move |style| style.bg(hover))
                    .on_click(cx.listener(|this, _, _, cx| this.dismiss_clipboard(cx)))
                    .child(
                        Icon::empty()
                            .path(crate::ui::icon_path("x"))
                            .size(px(14.))
                            .text_color(theme.muted_foreground),
                    ),
            )
            .into_any_element(),
    )
}

/// 右下角 Toast 层；与 Tauri sonner 的定位/宽度/自动消失对齐。
#[allow(clippy::too_many_lines)]
fn toast_layer(shell: &QraftShell, cx: &Context<QraftShell>) -> gpui::AnyElement {
    let theme = cx.theme();
    let mut layer = div()
        .absolute()
        .right(px(20.))
        .bottom(px(20.))
        .flex()
        .flex_col()
        .items_end()
        .gap(px(8.));

    for toast in shell.toasts() {
        let (icon, color) = match toast.kind {
            ToastKind::Info => ("info", theme.primary),
            ToastKind::Success => ("circle-check", theme.success),
            ToastKind::Warning => ("triangle-alert", theme.warning),
            ToastKind::Error => ("circle-alert", theme.danger),
        };
        let toast_id = toast.id;
        // 与 Tauri sonner 对齐：356px 双行卡片、左 4px 类型色条、20px 图标、
        // shadow-lg、圆角 12、内边距 16。
        let toast_el = div()
            .id(format!("toast-{toast_id}"))
            .relative()
            .w(px(356.))
            .max_w(px(356.))
            .flex()
            .items_start()
            .gap(px(14.))
            .p(px(16.))
            .overflow_hidden()
            .rounded(px(12.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .shadow(crate::theme::palette_shadow())
            .text_color(theme.foreground)
            .on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                this.set_toast_hovered(toast_id, *hovered, window, cx);
            }))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(4.))
                    .bg(color),
            )
            .child(
                Icon::empty()
                    .path(crate::ui::icon_path(icon))
                    .size(px(20.))
                    .text_color(color),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(gpui::rems(14.0 / 15.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .line_height(px(14.))
                            .child(toast.text.clone()),
                    )
                    .children(toast.detail.clone().map(|detail| {
                        div()
                            .text_size(gpui::rems(14.0 / 15.0))
                            .line_height(px(18.))
                            .text_color(theme.muted_foreground)
                            .child(detail)
                    })),
            );

        // 入场 250ms ease-out 滑入淡入；退场 167ms 滑出淡出。
        // `reduce_motion` 时直接呈现终态，不启用动画。
        let toast_el: gpui::AnyElement = if cx.reduce_motion() {
            toast_el.into_any_element()
        } else if toast.leaving {
            toast_el
                .with_animation(
                    format!("toast-out-{toast_id}"),
                    Animation::new(crate::ui::motion::TOAST_EXIT),
                    |this, progress| {
                        this.opacity(1.0 - progress)
                            .relative()
                            .top(px(-16.0 * progress))
                    },
                )
                .into_any_element()
        } else {
            toast_el
                .with_animation(
                    format!("toast-in-{toast_id}"),
                    Animation::new(crate::ui::motion::TOAST_ENTER)
                        .with_easing(gpui::ease_out_quint()),
                    |this, progress| {
                        this.opacity(progress)
                            .relative()
                            .top(px(-16.0 * (1.0 - progress)))
                    },
                )
                .into_any_element()
        };
        layer = layer.child(toast_el);
    }

    layer.into_any_element()
}

/// 读取系统剪贴板文本；不可用时返回 `None`。
fn read_clipboard_text() -> Option<String> {
    let mut clipboard = arboard::Clipboard::new().ok()?;
    clipboard.get_text().ok()
}

/// 正式启动与 popout 共用的 prefs 路径。
/// 系统外观是否深色（GPUI 只提供枚举，没有便捷方法）。
const fn appearance_dark(appearance: gpui::WindowAppearance) -> bool {
    matches!(
        appearance,
        gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark
    )
}

/// 启动语言：共享 `config.general.language` 优先（与 Tauri 同源），
/// 仅当配置缺失/为空时回退 `prefs.json`。
fn resolved_startup_language(prefs_language: &str, config_language: &str) -> Lang {
    if config_language.trim().is_empty() {
        Lang::from_code(prefs_language)
    } else {
        Lang::from_code(config_language)
    }
}

/// 同步读取 `config.json`；解析失败回退默认值（写回仍走 runtime 的原子存储）。
///
/// 读取后做一次**只读修补**：空语言 / 空 accent / 0 字号视为缺失，回退到默认值，
/// 避免旧版或半写文件让设置页显示空字段。空快捷键与 `max_history = 0` 是用户
/// 明确选择的禁用 / 不限制语义，原样保留（缺失字段由 serde 默认值补齐）。
fn load_user_config(path: &std::path::Path) -> qraft_runtime::store::config::UserConfig {
    let Some(raw) = std::fs::read_to_string(path).ok() else {
        return normalize_user_config(qraft_runtime::store::config::UserConfig::default());
    };
    let Some(config) = serde_json::from_str::<qraft_runtime::store::config::UserConfig>(&raw).ok()
    else {
        return normalize_user_config(qraft_runtime::store::config::UserConfig::default());
    };
    normalize_user_config(config)
}

fn normalize_user_config(
    mut config: qraft_runtime::store::config::UserConfig,
) -> qraft_runtime::store::config::UserConfig {
    if config.general.language.is_empty() {
        config.general.language = "zh-CN".to_string();
    }
    if config.general.font_size == 0 {
        config.general.font_size = 14;
    }
    if config.theme.accent_color.is_empty() {
        config.theme.accent_color = "#3B82F6".to_string();
    }
    if config.editor.display.font_size == 0 {
        config.editor.display.font_size = 13;
    }
    if config.editor.display.tab_size == 0 {
        config.editor.display.tab_size = 2;
    }

    config
}

/// 字号档位对应的缩放比例（Tauri 5 档字号；Linear 默认 15px 基准）。
pub fn font_scale_factor(prefs: &PrefsStore) -> f32 {
    match prefs.data().font_scale.as_str() {
        "small" => 0.875,
        "large" => 1.125,
        "xlarge" => 1.25,
        "xxlarge" => 1.375,
        _ => 1.0,
    }
}

/// 应用字体族/字号档位/字重（`prefs.json` 的字体设置；行高跟随固定类型尺度）。
pub fn apply_typography(prefs: &PrefsStore, cx: &mut gpui::App) {
    static DEFAULT_FAMILIES: std::sync::OnceLock<(gpui::SharedString, gpui::SharedString)> =
        std::sync::OnceLock::new();
    let data = prefs.data();
    let weight = match data.font_weight.as_str() {
        "light" => gpui::FontWeight::LIGHT,
        "medium" => gpui::FontWeight::MEDIUM,
        "semibold" => gpui::FontWeight::SEMIBOLD,
        "bold" => gpui::FontWeight::BOLD,
        _ => gpui::FontWeight::NORMAL,
    };
    let rem = 15.0 * font_scale_factor(prefs);
    // 首次调用记录主题默认字体族；用户选「默认」时恢复，而不是保留上一次选择。
    let (default_ui, default_mono) = DEFAULT_FAMILIES
        .get_or_init(|| {
            let theme = Theme::global(cx);
            (theme.font_family.clone(), theme.mono_font_family.clone())
        })
        .clone();

    let theme = Theme::global_mut(cx);
    theme.font_size = px(rem);
    theme.font_family = if data.font_ui.is_empty() {
        default_ui
    } else {
        data.font_ui.clone().into()
    };
    theme.mono_font_family = if data.font_mono.is_empty() {
        default_mono
    } else {
        data.font_mono.clone().into()
    };
    crate::ui::root_plugin::set_ui_font_weight(weight);
    crate::ui::root_plugin::set_ui_rem_size(rem);
    sync_base(cx);
}

/// 生成索引的双语字段按当前语言取值。
fn pick_lang<'a>(lang: Lang, zh: &'a str, en: &'a str) -> &'a str {
    if lang == Lang::EnUs { en } else { zh }
}

/// 标题 / 说明 / 关键词的模糊匹配得分（空查询恒命中，0 分）。
fn search_score(texts: &[&str], keywords: &[&str], query: &str) -> Option<i32> {
    if query.is_empty() {
        return Some(0);
    }
    let query = query.to_lowercase();
    let mut best: Option<i32> = None;
    for text in texts.iter().copied().chain(keywords.iter().copied()) {
        let target = text.to_lowercase();
        if let Some(score) = catalog::fuzzy_score(&query, &target) {
            best = Some(best.map_or(score, |current| current.max(score)));
        }
    }
    best
}

/// 工具目录条目的模糊得分：名称 / 描述 / id / 关键词任一命中。
fn catalog_fuzzy_score(entry: &'static catalog::Entry, query: &str) -> Option<i32> {
    if query.is_empty() {
        return Some(0);
    }
    let query = query.to_lowercase();
    let keywords = entry.keywords.join(" ");
    let mut best: Option<i32> = None;
    for field in [
        entry.id,
        entry.name_zh,
        entry.name_en,
        entry.description_zh,
        entry.description_en,
        keywords.as_str(),
    ] {
        if let Some(score) = catalog::fuzzy_score(&query, &field.to_lowercase()) {
            best = Some(best.map_or(score, |current| current.max(score)));
        }
    }
    best
}

/// 把 GPUI keystroke 转成设置页的 `Ctrl+Shift+F` 形式；纯修饰键返回 `None`。
pub fn combo_from_keystroke(keystroke: &gpui::Keystroke) -> Option<String> {
    let key = keystroke.key.as_str();
    if matches!(
        key,
        "control" | "ctrl" | "alt" | "shift" | "platform" | "super" | "fn" | "meta"
    ) {
        return None;
    }
    let mut combo = String::new();
    if keystroke.modifiers.control {
        combo.push_str("Ctrl+");
    }
    if keystroke.modifiers.alt {
        combo.push_str("Alt+");
    }
    if keystroke.modifiers.shift {
        combo.push_str("Shift+");
    }
    if keystroke.modifiers.platform {
        combo.push_str("Super+");
    }
    let name = match key {
        "escape" => "Esc".to_string(),
        "enter" => "Enter".to_string(),
        "tab" => "Tab".to_string(),
        "space" => "Space".to_string(),
        "up" => "Up".to_string(),
        "down" => "Down".to_string(),
        "left" => "Left".to_string(),
        "right" => "Right".to_string(),
        "backspace" => "Backspace".to_string(),
        "delete" => "Delete".to_string(),
        "home" => "Home".to_string(),
        "end" => "End".to_string(),
        "pageup" => "PageUp".to_string(),
        "pagedown" => "PageDown".to_string(),
        other => other.to_uppercase(),
    };
    combo.push_str(&name);
    Some(combo)
}

/// `#RGB` / `#RRGGBB` / `RRGGBB` → 0xRRGGBB；长度或十六进制非法返回 `None`。
///
/// 与 Tauri `parseHexColor` 一致：三位缩写按位展开（`#F0A` → `#FF00AA`）。
pub fn parse_accent_hex(raw: &str) -> Option<u32> {
    let hex = raw.trim().trim_start_matches('#');
    let expanded = match hex.len() {
        3 => hex.chars().flat_map(|c| [c, c]).collect::<String>(),
        6 => hex.to_string(),
        _ => return None,
    };
    u32::from_str_radix(&expanded, 16).ok()
}

/// 按 WCAG 对比度选择 accent 之上的前景色（近白 / 近黑，取对比度更高者）。
fn accent_foreground(value: u32) -> Hsla {
    let accent = Hsla::from(gpui::rgb(value));
    theme::primary_foreground_for(accent)
}

/// 把自定义 accent 写进主题：primary / ring / sidebar 主色与可读前景，
/// 并按 Tauri `deriveCustomPalette` 派生 hover 底色（15% / 20% 透明 accent）。
fn apply_accent_tokens(theme: &mut Theme, value: u32) {
    let accent = Hsla::from(gpui::rgb(value));
    let foreground = accent_foreground(value);
    let ring = theme::accessible_focus_ring(accent, theme.background);
    theme.primary = accent;
    theme.primary_foreground = foreground;
    theme.ring = ring;
    theme.sidebar_primary = accent;
    theme.sidebar_primary_foreground = foreground;
    theme.button_primary = accent;
    theme.button_primary_hover = accent;
    theme.button_primary_active = accent;
    theme.button_primary_foreground = foreground;
    theme.accent = accent.opacity(0.15);
    theme.sidebar_accent = accent.opacity(0.2);
    theme.tokens.primary = accent.into();
    theme.tokens.ring = ring.into();
    theme.tokens.button_primary = accent.into();
    theme.tokens.button_primary_hover = accent.into();
    theme.tokens.button_primary_active = accent.into();
    theme.tokens.button_primary_foreground = foreground.into();
}

/// f32 通道（0..1）→ u8（取整并钳制）。
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn channel_byte(value: f32) -> u8 {
    (value.clamp(0., 1.) * 255.).round() as u8
}

pub fn prefs_path() -> PathBuf {
    // 证据/测试可用 `QRAFT_GPUI_PREFS` 指向隔离文件，避免改写真实用户偏好。
    if let Ok(path) = std::env::var("QRAFT_GPUI_PREFS") {
        return PathBuf::from(path);
    }
    qraft_runtime::paths::config_dir().join("prefs.json")
}

/// 全局搜索默认模式：Tauri `Ctrl+Shift+F` 每次以文本模式打开；
/// `QRAFT_GPUI_SEARCH_MODE=feature` 仅供截图/调试改用功能模式。
fn default_search_mode() -> SearchMode {
    if std::env::var("QRAFT_GPUI_SEARCH_MODE").as_deref() == Ok("feature") {
        SearchMode::Feature
    } else {
        SearchMode::Text
    }
}

/// 两种模式的输入框占位文案（Tauri 按模式切换 placeholder）。
fn search_placeholder(mode: SearchMode) -> &'static str {
    match mode {
        SearchMode::Text => i18n::t(i18n::current(), "chrome.search_dialog.placeholder_text"),
        SearchMode::Feature => i18n::t(i18n::current(), "chrome.search_dialog.placeholder_global"),
    }
}

/// 命令面板逻辑选中行 → 滚动容器直接子元素索引。
///
/// 子元素顺序：检测标题 + 检测行；工具标题 + 工具行（无结果时为空态）；
/// 动作标题 + 动作行。标题与空态都占一个子元素，因此不能直接用选中行号。
const fn palette_child_index_for(
    clipboard: usize,
    results: usize,
    actions: usize,
    selected: usize,
) -> Option<usize> {
    if selected >= clipboard + results + actions {
        return None;
    }
    let mut offset = 0;
    if clipboard > 0 {
        offset += 1;
        if selected < clipboard {
            return Some(offset + selected);
        }
        offset += clipboard;
    } else if results == 0 {
        offset += 1; // 空态占位
    }
    if results > 0 {
        offset += 1;
        if selected < clipboard + results {
            return Some(offset + (selected - clipboard));
        }
        offset += results;
    }
    Some(offset + 1 + (selected - clipboard - results))
}

/// 文本搜索逻辑选中行 → 直接子元素索引；`counts` 为每个文件分组的命中数，
/// 空分组不渲染标题与行。
fn text_search_child_index(counts: &[usize], selected: usize) -> Option<usize> {
    let mut child = 0;
    let mut row = 0;
    for count in counts.iter().copied().filter(|count| *count > 0) {
        child += 1; // 文件分组标题
        if selected < row + count {
            return Some(child + (selected - row));
        }
        row += count;
        child += count;
    }
    None
}

/// 等宽字体优先关键字（与 Tauri `MONO_FONT_PRIORITY_HINTS` 一致）。
const MONO_FONT_HINTS: [&str; 18] = [
    "mono",
    "code",
    "console",
    "terminal",
    "jetbrains",
    "cascadia",
    "consolas",
    "courier",
    "fira",
    "hack",
    "iosevka",
    "menlo",
    "monaco",
    "operator",
    "sarasa",
    "sf mono",
    "source code",
    "ubuntu mono",
];

/// 字体族名命中等宽关键字的数量 ×10（Tauri `scoreMonoFontFamily`）。
fn mono_font_score(family: &str) -> usize {
    let lower = family.to_lowercase();
    MONO_FONT_HINTS
        .iter()
        .filter(|hint| lower.contains(*hint))
        .count()
        * 10
}

/// 构造字体下拉候选：默认项在首位；等宽模式只保留疑似等宽字体并按评分降序，
/// 同时保证已保存但未命中的字体仍可见（避免下拉值失联）。
fn font_select_items(
    fonts: &[String],
    default_label: &str,
    mono: bool,
    saved: &str,
) -> Vec<String> {
    let mut items = vec![default_label.to_string()];
    let saved_missing = !saved.is_empty()
        && !fonts
            .iter()
            .any(|family| family.eq_ignore_ascii_case(saved));
    if mono && saved_missing {
        items.push(saved.to_string());
    }
    if mono {
        let mut candidates = fonts
            .iter()
            .filter(|family| mono_font_score(family) > 0)
            .collect::<Vec<_>>();
        candidates.sort_by(|left, right| {
            mono_font_score(right)
                .cmp(&mono_font_score(left))
                .then_with(|| left.to_lowercase().cmp(&right.to_lowercase()))
        });
        items.extend(candidates.into_iter().cloned());
    } else {
        items.extend(fonts.iter().cloned());
    }
    items
}

/// 把 Qraft token 应用到 gpui-component 的全局 Theme。
pub fn apply_theme(cx: &mut gpui::App, palette: PaletteId) {
    Theme::change(
        if palette.is_dark() {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );

    let t = Theme::global_mut(cx);
    // Linear 几何：chip 6、row-icon 7、panel 14；组件默认半径 6，大浮层 14。
    t.radius = px(6.);
    t.radius_lg = px(14.);
    t.font_size = px(15.);
    t.mono_font_size = px(11.);
    macro_rules! set {
        ($field:ident, $token:literal) => {
            if let Some(color) = theme::token(palette, $token) {
                t.$field = color;
            }
        };
    }
    set!(background, "background");
    set!(foreground, "foreground");
    set!(popover, "card");
    if let Some(color) = theme::token(palette, "primary").or_else(|| theme::token(palette, "ring"))
    {
        t.primary = color;
        t.button_primary = color;
        t.button_primary_hover = color;
        t.button_primary_active = color;
        t.button_primary_foreground = theme::token(palette, "primary-foreground").unwrap_or(color);
        let foreground = t.button_primary_foreground;
        t.tokens.primary = color.into();
        t.tokens.ring = color.into();
        t.tokens.button_primary = color.into();
        t.tokens.button_primary_hover = color.into();
        t.tokens.button_primary_active = color.into();
        t.tokens.button_primary_foreground = foreground.into();
    }
    set!(primary_foreground, "primary-foreground");
    set!(secondary, "secondary");
    set!(secondary_foreground, "secondary-foreground");
    set!(muted, "muted");
    set!(muted_foreground, "muted-foreground");
    set!(accent, "accent");
    set!(accent_foreground, "accent-foreground");
    set!(danger, "destructive");
    set!(danger_foreground, "destructive-foreground");
    set!(success, "success");
    set!(warning, "warning");
    set!(info, "info");
    set!(border, "border");
    set!(input, "input");
    set!(ring, "ring");
    set!(sidebar, "sidebar");
    set!(sidebar_foreground, "sidebar-foreground");
    set!(sidebar_accent, "sidebar-accent");
    set!(sidebar_accent_foreground, "sidebar-accent-foreground");
    set!(sidebar_border, "sidebar-border");
    set!(sidebar_primary, "sidebar-primary");
    set!(sidebar_primary_foreground, "sidebar-primary-foreground");
    // CSS 的 --bg-titlebar 是 color-mix；M1 先用 sidebar 基色，M2 再加图层混合。
    set!(title_bar, "sidebar");
    set!(title_bar_border, "border");
    // Linear 交互态层级：hover 5% / selected 8% / pressed 12%，全部按白色（亮色墨）透明度导出。
    if let Some(hover) = theme::token(palette, "hover") {
        t.secondary_hover = hover;
        t.list_hover = hover;
    }
    if let Some(selected) = theme::token(palette, "selected") {
        t.list_active = selected;
    }
    if let Some(pressed) = theme::token(palette, "pressed") {
        t.secondary_active = pressed;
        t.list_active_border = pressed;
    }

    if let Some(color) = theme::token(palette, "scrollbar-slider-bg") {
        t.scrollbar = color;
    }
    if let Some(contrast) = crate::platform::system_contrast() {
        theme::apply_high_contrast(t, &contrast);
    }
    gpui::base::Theme::global_mut(cx).scrollbar = scrollbar_theme(palette);
    sync_base(cx);
}

/// 重建 Base 主题投影，同时保留 [`apply_theme`] 安装的自定义滚动条主题。
///
/// `Theme::sync_base` 会用组件默认样式整体替换 Base 全局（含不透明轨道底色），
/// 直接调用会把 Tauri 风格的细滚动条覆盖掉。
fn sync_base(cx: &mut gpui::App) {
    let scrollbar = gpui::base::Theme::global(cx).scrollbar;
    Theme::sync_base(cx);
    gpui::base::Theme::global_mut(cx).scrollbar = scrollbar;
}

/// 滚动条主题：Tauri `--scrollbar-slider-*` 颜色 + Argus 尺寸与常显。
///
/// 尺寸/显隐对齐 Argus：10px 槽、4px 圆角滑块（hover/active 6px）、最短
/// 17px、常显无淡出；从 `apply_theme` 拆出以控制主题函数长度。
fn scrollbar_theme(palette: PaletteId) -> gpui::base::ScrollbarTheme {
    let mut styles = gpui::base::ScrollbarStyles::default()
        .track(|track| track.width(px(10.)))
        .track_hover(|track| track.width(px(10.)))
        .track_active(|track| track.width(px(10.)))
        .thumb(|thumb| {
            thumb
                .width(px(4.))
                .inset(px(3.))
                .radius(px(2.))
                .min_length(px(17.))
        })
        .thumb_hover(|thumb| {
            thumb
                .width(px(6.))
                .inset(px(2.))
                .radius(px(3.))
                .min_length(px(17.))
        })
        .thumb_active(|thumb| {
            thumb
                .width(px(6.))
                .inset(px(2.))
                .radius(px(3.))
                .min_length(px(17.))
        });
    if let Some(color) = theme::token(palette, "scrollbar-slider-bg") {
        styles = styles.thumb(move |thumb| thumb.bg(color));
    }
    if let Some(color) = theme::token(palette, "scrollbar-slider-hover-bg") {
        styles = styles.thumb_hover(move |thumb| thumb.bg(color));
    }
    if let Some(color) = theme::token(palette, "scrollbar-slider-active-bg") {
        styles = styles.thumb_active(move |thumb| thumb.bg(color));
    }
    gpui::base::ScrollbarTheme::new()
        .with_mode(gpui::base::ScrollbarMode::Always)
        .with_motion(
            gpui::base::ScrollbarMotion::default()
                .with_enter(Duration::ZERO)
                .with_exit(Duration::ZERO)
                .with_expand(Duration::ZERO),
        )
        .with_styles(styles)
}

/// 供视图读取当前语言；避免每个 view 重复传 Lang。
pub fn label(shell: &QraftShell, key: &str) -> &'static str {
    i18n::t(shell.lang(), key)
}

/// 测试辅助：临时目录里的共享状态，避免读写真实的 `%APPDATA%`。
#[cfg(test)]
pub fn test_shared(dir: &std::path::Path) -> ShellShared {
    let path = dir.join("window-state.json");
    let mut state = crate::state::window_state::WindowStateStore::load(&path);
    state.prune_popouts(&[]);
    ShellShared {
        window_state: std::rc::Rc::new(std::cell::RefCell::new(state)),
        popouts: std::rc::Rc::new(std::cell::RefCell::new(std::collections::HashMap::new())),
        popout_closed_hook: std::rc::Rc::new(std::cell::RefCell::new(None)),
        close_flush_hook: std::rc::Rc::new(std::cell::RefCell::new(None)),
    }
}

#[cfg(test)]
mod tests {
    //! 壳层路由/侧栏宽度/快捷键/设置浮层的无头断言；prefs 与窗口态都注入临时目录。

    use gpui::component::ActiveTheme as _;
    use gpui::test::TestWindowExt as _;
    use gpui::{
        AppContext as _, Entity, EntityInputHandler as _, TestAppContext, WindowHandle, point, px,
        size,
    };

    use super::{
        AboutSection, HistoryRow, OVERLAY_MARGIN, Overlay, OverlayCorner, OverlayRect, QraftShell,
        SearchAction, SettingsMenu, ToastKind, UpdateAvailability, UpdateStatus, View, moved_rect,
        resized_rect,
    };
    use crate::state::actions;
    use crate::state::prefs::PrefsStore;

    /// 编辑器工作区路径是进程级环境变量；Rust 测试默认并行，四个编辑器用例必须串行。
    static EDITOR_WORKSPACE_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// 在测试期间设置 `QRAFT_GPUI_EDITOR_WORKSPACE`，Drop 时恢复并释放互斥锁。
    ///
    /// 用 RAII 而不是用例末尾手动 `remove_var`，保证断言 panic 时也不会把路径
    /// 泄漏给后续用例。锁中毒时复用内层 guard，避免一个失败导致其余用例连锁 panic。
    struct EditorWorkspaceEnv {
        _guard: std::sync::MutexGuard<'static, ()>,
    }

    impl EditorWorkspaceEnv {
        fn new(path: &std::path::Path) -> Self {
            let guard = EDITOR_WORKSPACE_TEST_LOCK
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            // SAFETY: 变量只被编辑器读取；互斥锁保证本进程内四个用例串行。
            unsafe { std::env::set_var("QRAFT_GPUI_EDITOR_WORKSPACE", path) };
            Self { _guard: guard }
        }
    }

    impl Drop for EditorWorkspaceEnv {
        fn drop(&mut self) {
            // SAFETY: 仍持有互斥锁，且变量只被编辑器读取。
            unsafe { std::env::remove_var("QRAFT_GPUI_EDITOR_WORKSPACE") };
        }
    }

    #[test]
    fn overlay_rect_centers_in_viewport_and_respects_margins() {
        let rect = OverlayRect::centered((1200., 800.), (880., 620.), (520., 400.));
        assert_eq!(
            rect,
            OverlayRect {
                x: 160.,
                y: 90.,
                width: 880.,
                height: 620.
            }
        );

        // 小视口：尺寸收敛到视口 - 两侧留白，位置贴住留白。
        let rect = OverlayRect::centered((600., 500.), (880., 620.), (520., 400.));
        assert_eq!(rect.width, 568.);
        assert_eq!(rect.height, 468.);
        assert_eq!(rect.x, OVERLAY_MARGIN);
        assert_eq!(rect.y, OVERLAY_MARGIN);
    }

    #[test]
    fn overlay_drag_moves_within_viewport() {
        let rect = OverlayRect {
            x: 100.,
            y: 80.,
            width: 880.,
            height: 620.,
        };
        let moved = moved_rect(rect, (40., -20.), (1200., 800.), (520., 400.));
        assert_eq!(moved.x, 140.);
        assert_eq!(moved.y, 60.);

        // 越界后夹在视口留白内。
        let moved = moved_rect(rect, (-500., 500.), (1200., 800.), (520., 400.));
        assert_eq!(moved.x, OVERLAY_MARGIN);
        assert_eq!(moved.y, 800. - 620. - OVERLAY_MARGIN);
    }

    #[test]
    fn overlay_corner_resize_anchors_opposite_edges_and_clamps() {
        let rect = OverlayRect {
            x: 100.,
            y: 80.,
            width: 880.,
            height: 620.,
        };

        // 右下角放大：左上角不动。
        let resized = resized_rect(
            rect,
            OverlayCorner::SouthEast,
            (20., 30.),
            (1400., 1000.),
            (520., 400.),
        );
        assert_eq!(
            resized,
            OverlayRect {
                x: 100.,
                y: 80.,
                width: 900.,
                height: 650.
            }
        );

        // 左上角缩小越过最小尺寸：固定右下角，宽高停在最小值。
        let resized = resized_rect(
            rect,
            OverlayCorner::NorthWest,
            (900., 700.),
            (1200., 800.),
            (520., 400.),
        );
        assert_eq!(resized.width, 520.);
        assert_eq!(resized.height, 400.);
        assert_eq!(resized.x + resized.width, 980.);
        assert_eq!(resized.y + resized.height, 700.);
    }

    #[gpui::test]
    fn settings_overlay_drag_updates_and_ends(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.open_overlay(Overlay::Settings, window, cx);
                let vp = crate::ui::tools::config::viewport_size(window);
                let before = this.overlay_rect(Overlay::Settings, vp).expect("rect");
                this.begin_overlay_move(
                    Overlay::Settings,
                    gpui::point(px(before.x), px(before.y)),
                    vp,
                    cx,
                );
                assert!(this.is_overlay_dragging());
                this.update_overlay_drag(gpui::point(px(before.x + 40.), px(before.y)), vp, cx);
                let moved = this.overlay_rect(Overlay::Settings, vp).expect("rect");
                let expected = moved_rect(before, (40., 0.), vp, crate::ui::settings::MIN_SIZE);
                assert_eq!(moved, expected);
                assert_eq!(moved.width, before.width);
                this.end_overlay_drag(cx);
                assert!(!this.is_overlay_dragging());
            });
        });
    }

    #[gpui::test]
    fn font_scale_and_weight_prefs_apply_to_rem_and_weight(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        cx.update(|cx| {
            shell.update(cx, |this, cx| {
                this.set_fonts(
                    None,
                    None,
                    Some("large".to_string()),
                    Some("semibold".to_string()),
                    cx,
                );
                assert_eq!(this.font_scale(), "large");
                assert_eq!(this.font_weight(), "semibold");
                assert!(
                    (crate::ui::shell::font_scale_factor(&this.prefs) - 1.125).abs() < f32::EPSILON
                );
                assert_eq!(
                    crate::ui::root_plugin::ui_font_weight(),
                    gpui::FontWeight::SEMIBOLD
                );
            });
        });
        let rem = cx.update_window(any, |_, window, _| window.rem_size());
        assert_eq!(
            rem.expect("window update"),
            px(15.0 * 1.125),
            "large 字号档位按 15px 基准放大到 16.875px"
        );
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(
                window.rem_size(),
                px(15.0 * 1.125),
                "根插件保持字号档位写入的 rem 基准"
            );
        });
        cx.update(|cx| {
            shell.update(cx, |this, cx| {
                this.set_fonts(
                    None,
                    None,
                    Some("standard".to_string()),
                    Some("regular".to_string()),
                    cx,
                );
                assert_eq!(
                    crate::ui::root_plugin::ui_font_weight(),
                    gpui::FontWeight::NORMAL
                );
            });
        });
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(window.rem_size(), px(15.), "恢复 standard 为 15px 基准");
        });
    }

    #[gpui::test]
    fn ui_font_family_applies_to_theme_and_resets_to_default(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (_handle, shell) = open_shell(cx, dir.path());
        cx.update(|cx| {
            let default_ui = cx.theme().font_family.clone();
            let default_mono = cx.theme().mono_font_family.clone();
            shell.update(cx, |this, cx| {
                this.set_fonts(
                    Some("Consolas".to_string()),
                    Some("Cascadia Mono".to_string()),
                    None,
                    None,
                    cx,
                );
                assert_eq!(cx.theme().font_family, "Consolas");
                assert_eq!(cx.theme().mono_font_family, "Cascadia Mono");
                this.set_fonts(Some(String::new()), Some(String::new()), None, None, cx);
                assert_eq!(cx.theme().font_family, default_ui);
                assert_eq!(cx.theme().mono_font_family, default_mono);
            });
        });
    }

    /// 设置页「工具设置」里的下拉行必须保持一行：说明列吃满剩余宽度、
    /// 控件贴右缘。曾因文本列 flex 基准为 0 导致标签压成竖排、行高暴涨。
    #[gpui::test]
    fn settings_select_rows_keep_label_inline_and_control_right_aligned(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());

        let _ = cx.update_window(handle.into(), |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.open_overlay(Overlay::Settings, window, cx);
                this.set_settings_menu(SettingsMenu::Tools, cx);
            });
            window.draw(cx).clear(cx);

            let row = window
                .try_find("settings-select-row-editor-font-size")
                .expect("font size row")
                .bounds();
            let label = window
                .try_find("settings-select-row-label-editor-font-size")
                .expect("label")
                .bounds();
            let control = window
                .try_find("settings-select-row-control-editor-font-size")
                .expect("control")
                .bounds();

            assert!(
                label.size.height.as_f32() <= 48.,
                "label must stay one or two lines, got {label:?}"
            );
            assert!(
                label.size.width.as_f32() > row.size.width.as_f32() * 0.6,
                "label column must take the remaining width, row {row:?} label {label:?}"
            );
            let right_gap = row.right() - control.right();
            assert!(
                right_gap.as_f32() <= 13.0,
                "control must sit at the right edge, gap {right_gap:?}"
            );
        });
    }

    /// 欢迎页工具卡按 auto-fill 列数整行铺满：固定宽 + flex-wrap 在逐个
    /// 等分后亚像素取整差一点点，会把最后一列挤到下一行（4→3 掉列）。
    #[gpui::test]
    fn welcome_tool_grid_fills_computed_columns(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, _shell) = open_shell(cx, dir.path());

        let _ = cx.update_window(handle.into(), |_, window, cx| {
            window.draw(cx).clear(cx);
            let origin_y = |id: &str| {
                window
                    .try_find(format!("tool-card-{id}"))
                    .unwrap_or_else(|| panic!("tool card {id}"))
                    .bounds()
                    .origin
                    .y
                    .as_f32()
            };
            // 1600 × 1200 测试窗：内容宽 1344，按 360 步长取 3 列。
            let first_row = ["base64_codec", "certificate_decoder", "public_key_decoder"];
            let first = origin_y(first_row[0]);
            for id in &first_row[1..] {
                assert!(
                    (origin_y(id) - first).abs() < 0.5,
                    "{id} must stay on the first row"
                );
            }
            assert!(origin_y("gzip_codec") > first + 10.);
        });
    }

    /// 读取编辑器的查找栏/Tab 状态。
    fn editor_test_state(shell: &Entity<QraftShell>, cx: &gpui::App) -> (bool, usize) {
        shell
            .read(cx)
            .tool_view()
            .expect("text editor view")
            .read(cx)
            .editor_test_state(cx)
    }

    fn open_shell(
        cx: &mut TestAppContext,
        dir: &std::path::Path,
    ) -> (WindowHandle<gpui::base::Root>, Entity<QraftShell>) {
        cx.update(|cx| {
            gpui::init(cx);
            actions::init(cx);
        });
        let prefs_path = dir.join("prefs.json");
        let shared = super::test_shared(dir);
        let shell_slot = std::rc::Rc::new(std::cell::RefCell::new(None));
        let content_slot = shell_slot.clone();
        let handle = cx.open_window(size(px(1600.), px(1200.)), move |window, cx| {
            let content = cx.new(|cx| {
                QraftShell::with_prefs(
                    PrefsStore::load(prefs_path),
                    shared,
                    super::WindowMode::Main,
                    window,
                    cx,
                    None,
                )
            });
            *content_slot.borrow_mut() = Some(content.clone());
            gpui::base::Root::new(content, window, cx)
        });
        let content = shell_slot
            .borrow()
            .clone()
            .expect("open_shell built content");
        (handle, content)
    }

    #[gpui::test]
    fn shell_routes_tools_and_collapses_sidebar(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());

        let _ = cx.update_window(handle.into(), |_, window, cx| {
            window.draw(cx).clear(cx);

            let sidebar = window
                .try_find("qraft-sidebar")
                .expect("sidebar must render")
                .bounds();
            assert!((sidebar.size.width.as_f32() - crate::ui::sidebar::SIDEBAR_WIDTH).abs() < 0.5);
            assert!(window.try_find("welcome-page").is_some());

            shell.update(cx, |this, cx| {
                this.open_tool("base64_codec", window, cx);
            });
            window.draw(cx).clear(cx);

            assert_eq!(
                shell.read(cx).current_tool().map(|entry| entry.id),
                Some("base64_codec")
            );
            assert!(window.try_find("tool-panel").is_some());
            assert!(window.try_find("welcome-page").is_none());
            assert_eq!(shell.read(cx).overlay(), None);

            shell.update(cx, QraftShell::toggle_sidebar);
            window.draw(cx).clear(cx);
            // 折叠宽度 167ms 过渡：推进时钟后再取布局。
            cx.background_executor()
                .advance_clock(std::time::Duration::from_millis(200));
            window.draw(cx).clear(cx);
            let collapsed = window
                .try_find("qraft-sidebar")
                .expect("sidebar must render collapsed")
                .bounds();
            assert!((collapsed.size.width.as_f32() - 56.).abs() < 0.5);
        });
    }

    #[gpui::test]
    fn tool_views_stay_alive_when_switching(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let _ = cx.update_window(handle.into(), |_, window, cx| {
            let first = shell.update(cx, |this, cx| {
                this.open_tool("base64_codec", window, cx);
                this.tool_view().expect("base64 view").entity_id()
            });
            shell.update(cx, |this, cx| this.open_tool("uuid_generator", window, cx));
            let again = shell.update(cx, |this, cx| {
                this.open_tool("base64_codec", window, cx);
                this.tool_view().expect("base64 view").entity_id()
            });
            assert_eq!(first, again, "工具视图必须常驻，切走再切回不重建");
        });
    }

    #[gpui::test]
    fn editor_background_analysis_debounces_for_large_documents(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("editor-workspace.json");
        let _workspace_env = EditorWorkspaceEnv::new(&workspace);
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let broken = format!("fn broken( {{\n{}", "    let value = 1;\n".repeat(5000));
        assert!(broken.len() > 64 * 1024, "样例须超过异步分析阈值");

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_tool("text_editor", window, cx));
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone();
            tool.update(cx, |view, cx| {
                view.editor_new_tab(window, cx);
                view.editor_test_set_language("rust");
                view.editor_test_set_text_cursor(&broken, 0, window, cx);
            });
        });

        let tool = cx.update(|cx| {
            shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone()
        });
        let _ = cx.update_window(any, |_, _window, cx| {
            tool.update(cx, |view, cx| view.editor_test_insert_text(" ", cx));
        });
        cx.run_until_parked();
        let (dirty, text_len) = cx.update(|cx| {
            let view = tool.read(cx);
            (
                view.editor_test_analysis_dirty(),
                view.editor_test_text(cx).len(),
            )
        });
        assert!(
            dirty,
            "输入后分析缓存应等待去抖回写（当前长度 {text_len}，原始 {}）",
            broken.len()
        );

        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
        cx.run_until_parked();
        assert!(
            cx.update(|cx| tool.read(cx).editor_test_analysis_dirty()),
            "未到 120ms 去抖窗口不应回写分析结果"
        );

        cx.executor()
            .advance_clock(std::time::Duration::from_millis(30));
        for _ in 0..4 {
            cx.run_until_parked();
        }
        let (dirty, diagnostics) = cx.update(|cx| {
            let view = tool.read(cx);
            (
                view.editor_test_analysis_dirty(),
                view.editor_test_diagnostics(cx),
            )
        });
        assert!(!dirty, "到点且后台任务完成后分析缓存应清脏");
        assert!(diagnostics > 0, "语法错误文档应回写诊断");
    }

    #[gpui::test]
    fn editor_background_analysis_drops_superseded_and_closed_tabs(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("editor-workspace.json");
        let _workspace_env = EditorWorkspaceEnv::new(&workspace);
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let broken = format!("fn broken( {{\n{}", "    let value = 1;\n".repeat(5000));
        let valid = "fn value() -> usize { 1 }\n".repeat(5000);

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_tool("text_editor", window, cx));
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone();
            tool.update(cx, |view, cx| {
                view.editor_new_tab(window, cx);
                view.editor_test_set_language("rust");
                view.editor_test_set_text_cursor(&broken, 0, window, cx);
            });
        });
        let tool = cx.update(|cx| {
            shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone()
        });
        let _ = cx.update_window(any, |_, window, cx| {
            tool.update(cx, |view, cx| {
                // 第一次输入调度 broken 文档的后台分析。
                view.editor_test_insert_text(" ", cx);
                // 去抖窗口内改写为合法文档并再次输入：旧任务应被替换，最终只回写新版本。
                view.editor_test_set_text_cursor(&valid, 0, window, cx);
                view.editor_test_insert_text(" ", cx);
            });
        });
        assert!(
            cx.update(|cx| tool.read(cx).editor_test_analysis_dirty()),
            "最新输入应重新进入去抖等待"
        );
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(150));
        for _ in 0..4 {
            cx.run_until_parked();
        }
        let (dirty, diagnostics) = cx.update(|cx| {
            let view = tool.read(cx);
            (
                view.editor_test_analysis_dirty(),
                view.editor_test_diagnostics(cx),
            )
        });
        assert!(!dirty, "最新版本的后台分析应完成");
        assert_eq!(diagnostics, 0, "被替换的 broken 文档结果不得回写");

        // 关闭 Tab 后未完成的去抖任务应丢弃结果且不 panic。
        let _ = cx.update_window(any, |_, window, cx| {
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone();
            tool.update(cx, |view, cx| {
                view.editor_new_tab(window, cx);
                view.editor_test_set_language("rust");
                view.editor_test_set_text_cursor(&broken, 0, window, cx);
                view.editor_test_insert_text(" ", cx);
                view.editor_test_force_close_active(cx);
                assert_eq!(view.editor_test_state(cx).1, 1, "仅关闭刚打开的大文档 Tab");
            });
        });
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(150));
        for _ in 0..4 {
            cx.run_until_parked();
        }
        let tabs = cx.update(|cx| tool.read(cx).editor_test_state(cx).1);
        assert_eq!(tabs, 1, "关闭的 Tab 不应被后台任务重新创建");
    }

    #[gpui::test]
    fn editor_display_toggles_render_minimap_sticky_and_bracket_colors(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("editor-workspace.json");
        let _workspace_env = EditorWorkspaceEnv::new(&workspace);
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let text = format!(
            "fn main() {{\n{}}}\n",
            "    let value = [1, 2];\n".repeat(120)
        );

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_tool("text_editor", window, cx));
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone();
            tool.update(cx, |view, cx| {
                view.editor_new_tab(window, cx);
                let editor = view.text_editor_mut().expect("editor view");
                editor.set_minimap(true, cx);
                editor.set_sticky_scroll(true, cx);
                editor.set_bracket_pair_colorization(true, cx);
                editor.test_set_text_cursor(&text, 0, window, cx);
            });
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("editor-minimap").is_some(),
                "Minimap 应显示"
            );
            assert!(
                window.try_find("editor-sticky-scroll").is_none(),
                "顶部时不应显示吸顶条"
            );
        });

        // 滚动到中部后吸顶条出现；打开/关闭设置项立即反映到 DOM 断言。
        let _ = cx.update_window(any, |_, window, cx| {
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone();
            let count = tool.update(cx, |view, cx| {
                let editor = view.text_editor_mut().expect("editor view");
                editor.test_scroll_active_y(-400.0, cx);
                editor.test_bracket_color_count(cx)
            });
            assert!(count >= 8, "配对着色应有至少 4 对括号，实际 {count}");
            // 延迟滚排在下一帧布局生效，第二帧吸顶条读取新偏移。
            window.draw(cx).clear(cx);
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("editor-sticky-scroll").is_some(),
                "滚动到函数体内应显示吸顶条"
            );

            shell.update(cx, |this, cx| {
                this.set_editor_display("minimap", serde_json::Value::Bool(false), window, cx);
                this.set_editor_display("stickyScroll", serde_json::Value::Bool(false), window, cx);
                this.set_editor_display(
                    "bracketPairColorization",
                    serde_json::Value::Bool(false),
                    window,
                    cx,
                );
            });
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("editor-minimap").is_none(),
                "关闭 Minimap 后应隐藏"
            );
            assert!(
                window.try_find("editor-sticky-scroll").is_none(),
                "关闭吸顶滚动后应隐藏"
            );
            let count = tool.update(cx, |view, cx| {
                view.text_editor_mut()
                    .map_or(0, |editor| editor.test_bracket_color_count(cx))
            });
            assert_eq!(count, 0, "关闭括号配对着色后应清空装饰");
        });
    }

    #[gpui::test]
    fn editor_minimap_click_scrolls_active_editor(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("editor-workspace.json");
        let _workspace_env = EditorWorkspaceEnv::new(&workspace);
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);
        let text = format!(
            "fn main() {{
{}}}
",
            "    let value = [1, 2];
"
            .repeat(120)
        );
        let tool = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("text_editor", window, cx));
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone();
            tool.update(cx, |view, cx| {
                view.editor_new_tab(window, cx);
                let editor = view.text_editor_mut().expect("editor view");
                editor.set_minimap(true, cx);
                editor.test_set_text_cursor(&text, 0, window, cx);
            });
            window.draw(cx).clear(cx);
            tool
        });
        let target = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            let bounds = window.try_find("editor-minimap").expect("minimap").bounds();
            point(
                bounds.origin.x + bounds.size.width / 2.,
                bounds.origin.y + bounds.size.height * 0.8,
            )
        });
        visual.simulate_click(target, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            let y = tool.update(cx, |view, cx| {
                view.text_editor_mut()
                    .expect("editor view")
                    .test_scroll_y(cx)
            });
            assert!(y < -10.0, "点击 Minimap 下部应滚动编辑器，实际 y={y}");
        });
    }

    #[gpui::test]
    #[allow(clippy::too_many_lines)]
    fn markdown_tabs_outline_and_theme_controls(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| {
                this.open_tool("markdown_editor", window, cx);
            });
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("markdown view").clone();
            view.update(cx, |this, cx| {
                let md = this.markdown_mut().expect("markdown view");
                md.test_set_outline_open(true, cx);
                md.test_set_document("# Title One\n\n## Section Two\n\nbody text\n", window, cx);
            });
            window.draw(cx).clear(cx);
            assert!(window.try_find("md-doc-tabs").is_some(), "文档标签栏");
            assert!(window.try_find("md-outline-panel").is_some(), "大纲面板");
            assert!(window.try_find("md-outline-item-0").is_some(), "一级标题");
            assert!(window.try_find("md-outline-item-1").is_some(), "二级标题");
            assert!(window.try_find("md-view-split").is_some(), "分屏模式按钮");
            assert!(window.try_find("md-outline-toggle").is_some(), "大纲开关");
            assert!(window.try_find("md-theme-select").is_some(), "排版主题下拉");
            assert!(window.try_find("md-copy-rich").is_some(), "复制富文本按钮");
            let outline = view.update(cx, |this, cx| {
                this.markdown_mut().expect("markdown view").test_outline(cx)
            });
            assert_eq!(outline.len(), 2);
            assert_eq!(outline[1].1, "Section Two");
            view
        });

        // 点击大纲项：选中对应标题并跳转源码光标。
        let outline_item = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("md-outline-item-1")
                .expect("outline item")
                .bounds()
                .center()
        });
        visual.simulate_click(outline_item, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            let (active, cursor) = view.update(cx, |this, cx| {
                let md = this.markdown_mut().expect("markdown view");
                (md.test_active_outline(), md.test_cursor_offset(cx))
            });
            assert_eq!(active, Some(1));
            assert!(cursor > 0, "大纲跳转应把光标移到二级标题行");
        });

        // 点击 + 新建第二个文档标签。
        let new_button = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("md-new-tab")
                .expect("new tab button")
                .bounds()
                .center()
        });
        visual.simulate_click(new_button, gpui::Modifiers::default());
        visual.run_until_parked();
        let second_id = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            let tabs = view.update(cx, |this, _| {
                this.markdown_mut().expect("markdown view").test_tabs()
            });
            assert_eq!(tabs.len(), 2);
            assert_eq!(
                view.update(cx, |this, _| this
                    .markdown_mut()
                    .expect("markdown view")
                    .test_active()),
                1
            );
            let id = tabs[1].0.clone();
            assert!(
                window.try_find(format!("md-tab-{id}")).is_some(),
                "新标签应出现在标签栏"
            );
            id
        });

        // 固定第二个标签：固定标签排到最前。
        let pin_button = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find(format!("md-tab-pin-{second_id}"))
                .expect("pin button")
                .bounds()
                .center()
        });
        visual.simulate_click(pin_button, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|_window, cx| {
            let (tabs, order) = view.update(cx, |this, _| {
                let md = this.markdown_mut().expect("markdown view");
                (md.test_tabs(), md.test_display_ids())
            });
            assert!(tabs[1].2, "第二个标签应变为固定");
            assert_eq!(order[0], tabs[1].0, "固定标签应排到最前");
        });

        // 脏文档 / 固定标签关闭被拦截；确认关闭后移除标签并切回前一个文档。
        visual.update(|window, cx| {
            view.update(cx, |this, cx| {
                let md = this.markdown_mut().expect("markdown view");
                md.test_type_text("dirty content", window, cx);
                md.test_close_active(window, cx);
                assert_eq!(md.test_tabs().len(), 2, "脏文档不得静默关闭");
                md.test_set_document("# Clean\n", window, cx);
            });
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("md-doc-close-dialog").is_some(),
                "关闭固定标签应显示确认条"
            );
            assert!(
                window.try_find("md-doc-close-save").is_none(),
                "固定标签确认只提供关闭 / 取消"
            );
        });
        let close_button = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find(format!("md-tab-close-{second_id}"))
                .expect("close button")
                .bounds()
                .center()
        });
        visual.simulate_click(close_button, gpui::Modifiers::default());
        visual.run_until_parked();
        let discard_button = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.try_find("md-doc-close-dialog").is_some());
            window
                .try_find("md-doc-close-discard")
                .expect("discard button")
                .bounds()
                .center()
        });
        visual.simulate_click(discard_button, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            let (tabs, active) = view.update(cx, |this, _| {
                let md = this.markdown_mut().expect("markdown view");
                (md.test_tabs(), md.test_active())
            });
            assert_eq!(tabs.len(), 1);
            assert_eq!(active, 0);
            assert!(window.try_find("md-doc-close-dialog").is_none());
        });

        // 工具栏按钮切换大纲显隐与排版主题。
        let outline_toggle = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("md-outline-toggle")
                .expect("outline toggle")
                .bounds()
                .center()
        });
        visual.simulate_click(outline_toggle, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("md-outline-panel").is_none(),
                "关闭大纲后应隐藏"
            );
            view.update(cx, |this, cx| {
                this.markdown_mut()
                    .expect("markdown view")
                    .test_set_theme(4, cx);
                this.markdown_mut()
                    .expect("markdown view")
                    .test_set_outline_open(true, cx);
            });
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("md-outline-panel").is_some(),
                "重新打开大纲"
            );
        });
    }

    #[gpui::test]
    fn markdown_front_matter_alerts_and_task_toggle(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);
        let source = "---\ntitle: Demo\ntags: [a, b]\n---\n# Title\n\n<b>bold</b>\n\n> [!NOTE]\n> body\n\n- [ ] task\n";

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("markdown_editor", window, cx));
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("markdown view").clone();
            view.update(cx, |this, cx| {
                this.markdown_mut()
                    .expect("markdown view")
                    .test_set_document(source, window, cx);
            });
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("md-front-matter").is_some(),
                "front matter 应显示属性卡片"
            );
            assert!(window.try_find("md-task-0").is_some(), "任务框应可点击");
            view
        });

        let task = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("md-task-0")
                .expect("task marker")
                .bounds()
                .center()
        });
        visual.simulate_click(task, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            let text = view.update(cx, |this, cx| {
                this.markdown_mut()
                    .expect("markdown view")
                    .test_document_text(cx)
            });
            assert!(text.contains("- [x] task"), "点击任务框应回写源码: {text}");
            assert!(
                text.starts_with("---\ntitle: Demo"),
                "front matter 原样保留"
            );
        });
    }

    #[gpui::test]
    fn markdown_table_cell_grid_edit_writes_source(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);
        let source = "| Name | Value |\n| --- | ---: |\n| Alpha | 1 |\n";

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("markdown_editor", window, cx));
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("markdown view").clone();
            view.update(cx, |this, cx| {
                this.markdown_mut()
                    .expect("markdown view")
                    .test_set_document(source, window, cx);
            });
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("md-table-0-1-0").is_some(),
                "表格单元可点击"
            );
            view
        });

        let cell = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("md-table-0-1-0")
                .expect("table cell")
                .bounds()
                .center()
        });
        visual.simulate_click(cell, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("md-table-editor").is_some(),
                "点击表格单元应出现内联编辑框"
            );
        });
        visual.simulate_keystrokes("ctrl-a");
        visual.simulate_input("Beta");
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("md-table-editor").is_none(),
                "回车提交表格编辑"
            );
            let text = view.update(cx, |this, cx| {
                this.markdown_mut()
                    .expect("markdown view")
                    .test_document_text(cx)
            });
            assert!(
                text.contains("| Beta | 1 |"),
                "表格单元编辑应回写 Markdown 源码: {text}"
            );
            assert!(text.contains("| --- | ---: |"), "对齐行保持不变");
        });
    }

    #[gpui::test]
    fn markdown_html_block_inline_edit_writes_source(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);
        let source = "<div class=\"box\">raw</div>\n\n# Tail\n";

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("markdown_editor", window, cx));
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("markdown view").clone();
            view.update(cx, |this, cx| {
                this.markdown_mut()
                    .expect("markdown view")
                    .test_set_document(source, window, cx);
            });
            window.draw(cx).clear(cx);
            assert!(window.try_find("md-html-0").is_some(), "HTML 块可点击");
            view
        });

        let block = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("md-html-0")
                .expect("html block")
                .bounds()
                .center()
        });
        visual.simulate_click(block, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("md-html-editor").is_some(),
                "点击 HTML 块应出现内联编辑框"
            );
        });
        visual.simulate_keystrokes("ctrl-a");
        visual.simulate_input("<div>edited</div>");
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("md-html-editor").is_none(),
                "回车提交 HTML 块编辑"
            );
            let text = view.update(cx, |this, cx| {
                this.markdown_mut()
                    .expect("markdown view")
                    .test_document_text(cx)
            });
            assert!(
                text.contains("<div>edited</div>"),
                "HTML 块编辑应回写 Markdown 源码: {text}"
            );
            assert!(text.contains("# Tail"), "后续标题保持不变: {text}");
        });
    }

    #[gpui::test]
    #[allow(clippy::too_many_lines)]
    fn markdown_tab_context_menu_rename_and_statusbar(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("markdown_editor", window, cx));
            let view = shell.read(cx).tool_view().expect("markdown view").clone();
            view.update(cx, |this, cx| {
                this.markdown_mut()
                    .expect("markdown view")
                    .test_set_document("# 标题 One\n\nhello world\n", window, cx);
            });
            window.draw(cx).clear(cx);
            view
        });

        // 状态栏：光标 / 统计 / 编码 / 大小；选区出现时追加选区统计。
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.try_find("md-statusbar").is_some(), "状态栏");
            assert!(window.try_find("md-status-cursor").is_some(), "光标行列");
            assert!(window.try_find("md-stats-words").is_some(), "字数汇总");
            assert!(window.try_find("md-status-encoding").is_some(), "编码");
            assert!(window.try_find("md-status-size").is_some(), "大小");
            let stats = view.update(cx, |this, _| {
                this.markdown_mut().expect("markdown view").test_stats()
            });
            assert_eq!(stats.0, 5, "标题=2 + One/hello/world 三个拉丁词");
            let (start, end) = {
                let text = view.update(cx, |this, cx| {
                    this.markdown_mut()
                        .expect("markdown view")
                        .test_document_text(cx)
                });
                (text.find("标题").unwrap(), text.find('\n').unwrap())
            };
            view.update(cx, |this, cx| {
                this.markdown_mut()
                    .expect("markdown view")
                    .test_set_selection(start..end, cx);
            });
            window.draw(cx).clear(cx);
            assert!(window.try_find("md-status-selection").is_some(), "选区统计");
        });

        // 标签右键菜单 → 重命名。
        let tab_id = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            view.update(cx, |this, _| {
                this.markdown_mut().expect("markdown view").test_tabs()[0]
                    .0
                    .clone()
            })
        });
        let tab_center = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find(format!("md-tab-{tab_id}"))
                .expect("markdown tab")
                .bounds()
                .center()
        });
        visual.simulate_mouse_down(
            tab_center,
            gpui::MouseButton::Right,
            gpui::Modifiers::default(),
        );
        visual.simulate_mouse_up(
            tab_center,
            gpui::MouseButton::Right,
            gpui::Modifiers::default(),
        );
        visual.run_until_parked();

        let rename_item = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("md-tab-menu-rename")
                .expect("right-click menu rename item")
                .bounds()
                .center()
        });
        visual.simulate_click(rename_item, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            view.update(cx, |this, cx| {
                this.markdown_mut()
                    .expect("markdown view")
                    .test_set_rename_input("Renamed Doc", window, cx);
            });
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("md-doc-rename-dialog").is_some(),
                "重命名条"
            );
        });
        let rename_confirm = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("md-doc-rename-confirm")
                .expect("rename confirm")
                .bounds()
                .center()
        });
        visual.simulate_click(rename_confirm, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            let tabs = view.update(cx, |this, _| {
                this.markdown_mut().expect("markdown view").test_tabs()
            });
            assert_eq!(tabs[0].1, "Renamed Doc");
            assert!(window.try_find("md-doc-rename-dialog").is_none());
            // 改名后内容变化不再覆盖标题。
            view.update(cx, |this, cx| {
                let md = this.markdown_mut().expect("markdown view");
                md.test_type_text("# Another Title\n", window, cx);
            });
            let tabs = view.update(cx, |this, _| {
                this.markdown_mut().expect("markdown view").test_tabs()
            });
            assert_eq!(tabs[0].0, tab_id);
            assert_eq!(tabs[0].1, "Renamed Doc");
        });
    }

    #[gpui::test]
    #[allow(clippy::too_many_lines)]
    fn markdown_dirty_close_confirm_save_and_discard(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let saved_path = dir.path().join("saved.md");
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("markdown_editor", window, cx));
            let view = shell.read(cx).tool_view().expect("markdown view").clone();
            view.update(cx, |this, cx| {
                let md = this.markdown_mut().expect("markdown view");
                md.test_set_document("# Draft\n", window, cx);
                md.test_bind_path(&saved_path, cx);
                md.test_type_text("# Draft\n\nchanged content\n", window, cx);
                md.test_close_active(window, cx);
            });
            window.draw(cx).clear(cx);
            view
        });

        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.try_find("md-doc-close-dialog").is_some());
            assert!(window.try_find("md-doc-close-cancel").is_some());
            assert!(window.try_find("md-doc-close-discard").is_some());
            assert!(window.try_find("md-doc-close-save").is_some(), "三选确认");
        });

        // 取消：保留标签与内容。
        let cancel = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("md-doc-close-cancel")
                .expect("cancel")
                .bounds()
                .center()
        });
        visual.simulate_click(cancel, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.try_find("md-doc-close-dialog").is_none());
            view.update(cx, |this, cx| {
                let md = this.markdown_mut().expect("markdown view");
                assert_eq!(md.test_tabs().len(), 1);
                assert_eq!(md.test_document_text(cx), "# Draft\n\nchanged content\n");
                assert!(md.test_dirty());
                md.test_close_active(window, cx);
            });
            window.draw(cx).clear(cx);
        });

        // 不保存：丢弃内容并关闭；仅剩一个空白草稿。
        let discard = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("md-doc-close-discard")
                .expect("discard")
                .bounds()
                .center()
        });
        visual.simulate_click(discard, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            let (tabs, text, dirty) = view.update(cx, |this, cx| {
                let md = this.markdown_mut().expect("markdown view");
                (md.test_tabs(), md.test_document_text(cx), md.test_dirty())
            });
            assert_eq!(tabs.len(), 1);
            assert!(text.is_empty(), "关闭后应补一个空白草稿");
            assert!(!dirty);
            view.update(cx, |this, cx| {
                let md = this.markdown_mut().expect("markdown view");
                md.test_set_document("# Save\n\nbody\n", window, cx);
                md.test_bind_path(&saved_path, cx);
                md.test_type_text("# Save\n\nupdated content\n", window, cx);
                md.test_close_active(window, cx);
            });
            window.draw(cx).clear(cx);
            assert!(window.try_find("md-doc-close-save").is_some());
        });

        // 保存并关闭：写盘成功后收起文档。
        let save = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("md-doc-close-save")
                .expect("save and close")
                .bounds()
                .center()
        });
        visual.simulate_click(save, gpui::Modifiers::default());
        for _ in 0..100 {
            visual.run_until_parked();
            if std::fs::read_to_string(&saved_path)
                .is_ok_and(|text| text == "# Save\n\nupdated content\n")
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            let (tabs, text) = view.update(cx, |this, cx| {
                let md = this.markdown_mut().expect("markdown view");
                (md.test_tabs(), md.test_document_text(cx))
            });
            assert_eq!(tabs.len(), 1);
            assert!(text.is_empty(), "保存成功后关闭并补空白草稿");
            assert!(window.try_find("md-doc-close-dialog").is_none());
        });
        assert_eq!(
            std::fs::read_to_string(&saved_path).expect("saved markdown"),
            "# Save\n\nupdated content\n"
        );
    }

    #[gpui::test]
    #[allow(clippy::too_many_lines)]
    fn markdown_first_use_injects_sample_document(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("markdown_editor", window, cx));
            let view = shell.read(cx).tool_view().expect("markdown view").clone();
            view.update(cx, |this, cx| {
                this.markdown_mut()
                    .expect("markdown view")
                    .test_inject_sample(window, cx);
            });
            window.draw(cx).clear(cx);
            view
        });

        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            let tabs = view.update(cx, |this, _| {
                this.markdown_mut().expect("markdown view").test_tabs()
            });
            assert_eq!(tabs.len(), 1);
            assert_eq!(tabs[0].1, "Qraft Markdown 预览");
            assert!(tabs[0].3, "示例文档按 Tauri 语义视为未保存草稿");
            let (text, stats) = view.update(cx, |this, cx| {
                let md = this.markdown_mut().expect("markdown view");
                (md.test_document_text(cx), md.test_stats())
            });
            assert!(text.starts_with("# Qraft Markdown 预览"));
            assert!(text.contains("```mermaid"));
            assert!(stats.0 > 10);
            assert!(window.try_find("md-statusbar").is_some());
        });
    }

    /// 外部修改冲突：首次保存拦截、冲突条展示四选，覆盖后写盘并收起提示条。
    #[gpui::test]
    fn markdown_external_conflict_requires_choice_and_overwrites(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("conflict.md");
        std::fs::write(&path, "# Original\n").unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);
        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("markdown_editor", window, cx));
            let view = shell.read(cx).tool_view().expect("markdown view").clone();
            view.update(cx, |this, cx| {
                let md = this.markdown_mut().expect("markdown view");
                md.test_set_document("# Original\n", window, cx);
                md.test_bind_path(&path, cx);
                md.test_type_text("# Local edit\n", window, cx);
            });
            window.draw(cx).clear(cx);
            view
        });
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&path, "# Disk edit\n").unwrap();
        visual.update(|window, cx| {
            view.update(cx, |this, cx| {
                let md = this.markdown_mut().expect("markdown view");
                md.test_save(window, cx);
                assert!(md.test_conflict(), "disk change must open conflict bar");
            });
            window.draw(cx).clear(cx);
            assert!(window.try_find("md-conflict-bar").is_some());
            assert!(window.try_find("md-conflict-overwrite").is_some());
            assert!(window.try_find("md-conflict-reload").is_some());
            assert!(window.try_find("md-conflict-compare").is_some());
            assert!(window.try_find("md-conflict-cancel").is_some());
            assert_eq!(std::fs::read_to_string(&path).unwrap(), "# Disk edit\n");
        });
        let overwrite = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("md-conflict-overwrite")
                .expect("overwrite")
                .bounds()
                .center()
        });
        visual.simulate_click(overwrite, gpui::Modifiers::default());
        for _ in 0..100 {
            visual.run_until_parked();
            if std::fs::read_to_string(&path).is_ok_and(|text| text == "# Local edit\n") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# Local edit\n");
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.try_find("md-conflict-bar").is_none());
        });
    }

    /// 语言切换的 relocalize 保留当前文档内容并更新视图语言。
    #[gpui::test]
    fn markdown_relocalize_keeps_document_and_updates_language(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_tool("markdown_editor", window, cx));
            let tool = shell.read(cx).tool_view().expect("markdown view").clone();
            tool.update(cx, |view, cx| {
                let md = view.markdown_mut().expect("markdown view");
                md.test_set_document("# 保留内容\n\n- item\n", window, cx);
                md.relocalize(crate::i18n::Lang::EnUs, window, cx);
                assert_eq!(md.test_lang(), crate::i18n::Lang::EnUs);
                assert_eq!(md.test_document_text(cx), "# 保留内容\n\n- item\n");
            });
        });
    }

    #[test]
    fn global_search_scores_tools_and_features_with_fuzzy_matching() {
        let entry = crate::catalog::find("json_formatter").expect("json formatter");
        assert!(
            super::catalog_fuzzy_score(entry, "jsf").is_some(),
            "abbreviation must fuzzy-match tool id"
        );
        assert!(super::catalog_fuzzy_score(entry, "zzzzz").is_none());
        assert!(super::search_score(&["JSON 格式化器", "格式化 JSON 数据"], &[], "json").is_some());
        let high = super::search_score(&["JSON 格式化器"], &[], "json").unwrap();
        let low = super::search_score(&["j_s_o_n unrelated"], &[], "json").unwrap_or(0);
        assert!(high >= low);
    }

    /// 大纲宽度/显隐偏好还原并夹取；宽度超出范围回退边界值。
    #[gpui::test]
    fn markdown_outline_prefs_restore_and_clamp(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_tool("markdown_editor", window, cx));
            let tool = shell.read(cx).tool_view().expect("markdown view").clone();
            tool.update(cx, |view, cx| {
                let markdown = view.markdown_mut().expect("markdown view");
                markdown.test_apply_ui_prefs(
                    serde_json::json!({
                        "outlineWidth": 320.0,
                        "outlineOpen": true,
                        "outlineListOpen": false
                    }),
                    window,
                    cx,
                );
                assert_eq!(markdown.test_outline_prefs(), (320.0, true, false));

                markdown.test_apply_ui_prefs(
                    serde_json::json!({ "outlineWidth": 9999.0, "outlineOpen": false }),
                    window,
                    cx,
                );
                assert_eq!(markdown.test_outline_prefs(), (420.0, false, true));
            });
            window.draw(cx).clear(cx);
        });
    }

    #[gpui::test]
    fn editor_ctrl_f_opens_workspace_find_bar(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("editor-workspace.json");
        let _workspace_env = EditorWorkspaceEnv::new(&workspace);
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_tool("text_editor", window, cx));
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone();
            tool.update(cx, |view, cx| view.editor_new_tab(window, cx));
            tool.update(cx, |view, cx| view.editor_new_tab(window, cx));
            window.draw(cx).clear(cx);
            tool.update(cx, |view, cx| view.editor_test_focus(window, cx));
        });

        // 编辑器内 Ctrl+F：应打开工作区查找栏而不是 gpui-base 的内置 Search。
        cx.simulate_keystrokes(any, "ctrl-f");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let (find_visible, tabs) = editor_test_state(&shell, cx);
            assert!(find_visible, "Ctrl+F 应打开查找栏");
            assert_eq!(tabs, 2);
        });

        // Esc 关闭查找栏。
        cx.simulate_keystrokes(any, "escape");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert!(!editor_test_state(&shell, cx).0, "Esc 应关闭查找栏");
        });

        // 同一编辑器用例内验证折叠候选：避免新增测试再次占用全局 workspace 环境变量。
        let _ = cx.update_window(any, |_, window, cx| {
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone();
            tool.update(cx, |view, cx| {
                view.editor_test_set_language("json");
                view.editor_test_set_text_cursor(
                    "{\n  \"outer\": {\n    \"inner\": [1, 2, 3]\n  }\n}",
                    0,
                    window,
                    cx,
                );
            });
            window.draw(cx).clear(cx);
            tool.update(cx, |view, cx| {
                view.editor_test_fold_all(cx);
                let candidates = view.editor_test_fold_candidates(cx);
                assert!(candidates > 0, "JSON 嵌套应产生折叠候选，实际 {candidates}");
            });
        });
    }

    #[gpui::test]
    fn editor_language_service_goto_definition_and_diagnostics(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("editor-workspace.json");
        let _workspace_env = EditorWorkspaceEnv::new(&workspace);
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let source = "fn helper() {}\nfn main() {\n    helper();\n}\nfn broken( {\n";
        let call_offset = source.find("helper();").expect("call site") + 2;

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_tool("text_editor", window, cx));
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone();
            tool.update(cx, |view, cx| {
                view.editor_new_tab(window, cx);
                view.editor_test_set_language("rust");
                view.editor_test_set_text_cursor(source, call_offset, window, cx);
            });
            window.draw(cx).clear(cx);
            tool.update(cx, |view, cx| {
                assert!(
                    view.editor_test_goto_definition(cx),
                    "F12 应命中 helper 定义"
                );
            });
            let selection = tool
                .read(cx)
                .editor_test_selection(cx)
                .expect("definition selection");
            assert_eq!(&source[selection], "helper");
            assert!(tool.read(cx).editor_test_diagnostics(cx) > 0);
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("editor-diagnostics-badge").is_some(),
                "状态栏应显示诊断徽标"
            );
        });
    }

    /// 选中下一次 / 全部出现、行命令与多光标输入的主路径。
    #[gpui::test]
    #[allow(clippy::too_many_lines)] // 一个用例覆盖 6 条命令，拆开重复搭建窗口
    fn editor_multi_cursor_select_next_and_select_all(cx: &mut TestAppContext) {
        fn prepare(
            cx: &mut TestAppContext,
            any: gpui::AnyWindowHandle,
            shell: &Entity<QraftShell>,
            text: &str,
            language: Option<&str>,
        ) {
            let _ = cx.update_window(any, |_, window, cx| {
                shell.update(cx, |this, cx| this.open_tool("text_editor", window, cx));
                let tool = shell
                    .read(cx)
                    .tool_view()
                    .expect("text editor view")
                    .clone();
                tool.update(cx, |view, cx| {
                    view.editor_new_tab(window, cx);
                    if let Some(language) = language {
                        view.editor_test_set_language(language);
                    }
                    view.editor_test_set_text_cursor(text, 0, window, cx);
                });
                window.draw(cx).clear(cx);
                tool.update(cx, |view, cx| view.editor_test_focus(window, cx));
            });
        }
        fn text_now(
            cx: &mut TestAppContext,
            any: gpui::AnyWindowHandle,
            shell: &Entity<QraftShell>,
        ) -> String {
            cx.update_window(any, |_, window, cx| {
                window.draw(cx).clear(cx);
                shell
                    .read(cx)
                    .tool_view()
                    .expect("text editor view")
                    .read(cx)
                    .editor_test_text(cx)
            })
            .expect("read editor text")
        }
        fn selection_now(
            cx: &mut TestAppContext,
            any: gpui::AnyWindowHandle,
            shell: &Entity<QraftShell>,
        ) -> Option<std::ops::Range<usize>> {
            cx.update_window(any, |_, window, cx| {
                window.draw(cx).clear(cx);
                shell
                    .read(cx)
                    .tool_view()
                    .expect("text editor view")
                    .read(cx)
                    .editor_test_selection(cx)
            })
            .expect("read editor selection")
        }

        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("editor-workspace.json");
        let _workspace_env = EditorWorkspaceEnv::new(&workspace);
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        #[cfg(target_os = "macos")]
        let (select_next, select_all, delete_line, move_down, select_all_text, toggle_comment) = (
            "cmd-d",
            "cmd-shift-l",
            "cmd-shift-k",
            "ctrl-cmd-down",
            "cmd-a",
            "cmd-/",
        );
        #[cfg(not(target_os = "macos"))]
        let (select_next, select_all, delete_line, move_down, select_all_text, toggle_comment) = (
            "ctrl-d",
            "ctrl-shift-l",
            "ctrl-shift-k",
            "alt-down",
            "ctrl-a",
            "ctrl-/",
        );

        prepare(cx, any, &shell, "foo bar foo baz foo", None);
        cx.simulate_keystrokes(any, select_next);
        cx.simulate_keystrokes(any, select_next);
        assert_eq!(
            selection_now(cx, any, &shell),
            Some(0..3),
            "活动选区保持第一处，追加的第二处靠输入结果验证"
        );
        cx.simulate_input(any, "X");
        assert_eq!(
            text_now(cx, any, &shell),
            "X bar X baz foo",
            "选中下一次出现应追加多光标"
        );

        prepare(cx, any, &shell, "foo bar foo baz foo", None);
        cx.simulate_keystrokes(any, select_all);
        cx.simulate_input(any, "Y");
        assert_eq!(
            text_now(cx, any, &shell),
            "Y bar Y baz Y",
            "选中全部出现应覆盖三处"
        );

        // 行命令同样走 action 分发：删行、下移、按语言注释。
        prepare(cx, any, &shell, "a\nb\nc", None);
        cx.simulate_keystrokes(any, delete_line);
        assert_eq!(text_now(cx, any, &shell), "b\nc", "删除行应移除当前行");
        cx.simulate_keystrokes(any, move_down);
        assert_eq!(text_now(cx, any, &shell), "c\nb", "下移行应与下一行交换");

        prepare(cx, any, &shell, "fn main() {}\nlet x = 1;", Some("rust"));
        cx.simulate_keystrokes(any, select_all_text);
        cx.simulate_keystrokes(any, toggle_comment);
        assert_eq!(
            text_now(cx, any, &shell),
            "// fn main() {}\n// let x = 1;",
            "切换注释应按 rust 语言加行注释"
        );
    }

    #[gpui::test]
    fn editor_indent_picker_supports_arrow_enter_and_escape(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("editor-workspace.json");
        let _workspace_env = EditorWorkspaceEnv::new(&workspace);
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_tool("text_editor", window, cx));
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone();
            tool.update(cx, |view, cx| {
                view.editor_new_tab(window, cx);
                view.editor_test_set_indent(true, 2, window, cx);
                view.editor_test_focus(window, cx);
                view.editor_test_open_indent_picker(window, cx);
            });
            window.draw(cx).clear(cx);
            let index = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .read(cx)
                .editor_test_picker_index();
            assert_eq!(index, Some(1), "缩进浮层初始应高亮 2 空格");
        });

        // 初始高亮 2 空格；Down 到 4 空格，Enter 应用。
        cx.simulate_keystrokes(any, "down");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let index = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .read(cx)
                .editor_test_picker_index();
            assert_eq!(index, Some(2), "Down 应把高亮移到 4 空格");
        });
        cx.simulate_keystrokes(any, "enter");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let indent = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .read(cx)
                .editor_test_indent();
            assert_eq!(indent, Some((true, 4)), "Down+Enter 应应用 4 空格缩进");
        });

        // Esc 关闭浮层，不改变当前值。
        let _ = cx.update_window(any, |_, window, cx| {
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone();
            tool.update(cx, |view, cx| {
                view.editor_test_open_indent_picker(window, cx);
            });
            window.draw(cx).clear(cx);
        });
        cx.simulate_keystrokes(any, "escape");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let indent = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .read(cx)
                .editor_test_indent();
            assert_eq!(indent, Some((true, 4)), "Esc 不应修改缩进");
        });
    }

    #[gpui::test]
    fn editor_language_picker_navigates_while_filter_input_is_focused(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("editor-workspace.json");
        let _workspace_env = EditorWorkspaceEnv::new(&workspace);
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_tool("text_editor", window, cx));
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone();
            tool.update(cx, |view, cx| {
                view.editor_new_tab(window, cx);
                view.editor_test_focus(window, cx);
                view.editor_test_open_language_picker(window, cx);
            });
            window.draw(cx).clear(cx);
        });

        // 自动检测 → 纯文本 → JSON；Enter 应用 JSON（输入框保持焦点时也生效）。
        cx.simulate_keystrokes(any, "down down enter");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let language = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .read(cx)
                .editor_test_language();
            assert_eq!(language.as_deref(), Some("json"), "语言浮层应支持键盘选择");
        });
    }

    #[gpui::test]
    fn text_compare_editors_receive_line_and_word_decorations(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_tool("text_compare", window, cx));
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text compare view")
                .clone();
            tool.update(cx, |view, cx| {
                view.compare_test_set_documents("a\nb\nc\n", "a\nB\nc\n", window, cx);
            });
            window.draw(cx).clear(cx);
            let ranges = tool
                .read(cx)
                .compare_test_decoration_ranges(cx)
                .expect("decorations");
            assert_eq!(ranges.0, vec![2..4, 2..3], "左侧应标记整行 + 词级区间");
            assert_eq!(ranges.1, vec![2..4, 2..3], "右侧应标记整行 + 词级区间");
        });
    }

    #[gpui::test]
    fn text_compare_synchronizes_vertical_scrolling(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let text = (0..300)
            .map(|index| format!("line {index}"))
            .collect::<Vec<_>>()
            .join("\n");

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_tool("text_compare", window, cx));
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text compare view")
                .clone();
            tool.update(cx, |view, cx| {
                view.compare_test_set_documents(&text, &text, window, cx);
                view.compare_test_set_original_scroll(-600., cx);
            });
            window.draw(cx).clear(cx);
        });

        let _ = cx.update_window(any, |_, window, cx| {
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text compare view")
                .clone();
            tool.update(cx, crate::ui::tools::ToolView::compare_test_sync_scroll);
            window.draw(cx).clear(cx);
            let (left, right) = tool
                .read(cx)
                .compare_test_scroll_offsets(cx)
                .expect("scroll offsets");
            assert!(left < 0., "原始侧应已滚动");
            assert!((left - right).abs() < 1., "修改侧应跟随原始侧滚动");
        });
    }

    #[gpui::test]
    fn sidebar_search_filters_tools_and_clear_restores(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let handle = shell.read(cx).search_handle(cx);
            window.focus(&handle, cx);
        });
        cx.simulate_input(any, "qqqqqqqq");

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).search_query(), "qqqqqqqq");
            // 没有任何名称/描述/keywords 能子序列命中（最多出现一个 q）。
            assert!(window.try_find("sidebar-search-empty").is_some());
            assert!(window.try_find("tool-base64_codec").is_none());
        });

        cx.simulate_keystrokes(any, "ctrl-a backspace");
        cx.simulate_input(any, "base64");

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).search_query(), "base64");
            assert!(window.try_find("tool-base64_codec").is_some());
            assert!(window.try_find("tool-json_formatter").is_none());
        });
    }

    #[gpui::test]
    fn sidebar_search_commits_ime_composition(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let input = cx.update(|cx| shell.read(cx).search_input().clone());

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let focus = shell.read(cx).search_handle(cx);
            window.focus(&focus, cx);
            input.update(cx, |input, cx| {
                input.replace_and_mark_text_in_range(None, "nihao", Some(5..5), window, cx);
            });
        });

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(
                shell.read(cx).search_query(),
                "",
                "未上屏的 IME 组合文本不应写入查询值"
            );
            input.update(cx, |input, cx| {
                input.replace_text_in_range(None, "你好", window, cx);
            });
            assert_eq!(input.read(cx).value().as_ref(), "你好");
        });
        cx.run_until_parked();
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).search_query(), "你好");
        });
    }

    #[gpui::test]
    fn high_contrast_system_colors_apply_to_shell(cx: &mut TestAppContext) {
        let Some(contrast) = crate::platform::system_contrast() else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let (handle, _shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let theme = cx.theme();
            assert_eq!(theme.background, contrast.window);
            assert_eq!(theme.foreground, contrast.text);
            assert_eq!(theme.primary, contrast.highlight);
            assert_eq!(theme.border, contrast.text);
            assert!(window.try_find("welcome-page").is_some());
        });
    }

    #[gpui::test]
    fn sidebar_rows_are_tab_focusable(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let search = shell.read(cx).search_handle(cx);
            window.focus(&search, cx);
        });
        cx.simulate_keystrokes(any, "tab");

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let focused = window.focused(cx).expect("Tab should move focus");
            let first_row = shell
                .read(cx)
                .row_focus("sidebar-nav-sidebar-all-tools", cx);
            assert_eq!(focused, first_row, "first Tab stop should be 所有工具");
        });
    }

    #[gpui::test]
    fn sidebar_arrow_keys_move_focus_and_clamp(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let first = shell
                .read(cx)
                .row_focus("sidebar-nav-sidebar-all-tools", cx);
            window.focus(&first, cx);
        });

        // Down：所有工具 → 固定文本编辑器。
        cx.simulate_keystrokes(any, "down");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let focused = window.focused(cx).expect("down 应移动焦点");
            assert_eq!(
                focused,
                shell
                    .read(cx)
                    .row_focus("sidebar-nav-sidebar-text-editor", cx)
            );
        });

        // End：最后一行是底部「关于」。
        cx.simulate_keystrokes(any, "end");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let focused = window.focused(cx).expect("end 应移动焦点");
            assert_eq!(
                focused,
                shell.read(cx).row_focus("sidebar-footer-sidebar-about", cx)
            );
        });

        // 末行继续 Down：钳制不越界。
        cx.simulate_keystrokes(any, "down");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let focused = window.focused(cx).expect("焦点应保持在末行");
            assert_eq!(
                focused,
                shell.read(cx).row_focus("sidebar-footer-sidebar-about", cx)
            );
        });

        // Home：回到首行；PageDown 再落到末行（可视页步进后钳制）。
        cx.simulate_keystrokes(any, "home");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let focused = window.focused(cx).expect("home 应移动焦点");
            assert_eq!(
                focused,
                shell
                    .read(cx)
                    .row_focus("sidebar-nav-sidebar-all-tools", cx)
            );
        });
        cx.simulate_keystrokes(any, "pagedown");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let focused = window.focused(cx).expect("pagedown 应移动焦点");
            assert_eq!(
                focused,
                shell.read(cx).row_focus("sidebar-footer-sidebar-about", cx)
            );
        });
        cx.simulate_keystrokes(any, "pageup");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let focused = window.focused(cx).expect("pageup 应移动焦点");
            assert_eq!(
                focused,
                shell
                    .read(cx)
                    .row_focus("sidebar-nav-sidebar-all-tools", cx)
            );
        });
    }

    #[gpui::test]
    fn sidebar_and_titlebar_expose_accessible_names(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, _shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let sidebar = window.try_find("qraft-sidebar").expect("sidebar");
            assert_eq!(sidebar.role(), Some(gpui::Role::Navigation));
            assert_eq!(sidebar.label(), Some("工具导航"));
            for id in ["window-minimize", "window-maximize", "window-close"] {
                let control = window.try_find(id).expect(id);
                assert_eq!(control.role(), Some(gpui::Role::Button));
                assert!(
                    control
                        .label()
                        .is_some_and(|label| !label.trim().is_empty()),
                    "{id} 缺少可访问名称"
                );
            }
        });
    }

    #[gpui::test]
    fn sidebar_search_down_enters_list(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let search = shell.read(cx).search_handle(cx);
            window.focus(&search, cx);
        });
        cx.simulate_keystrokes(any, "down");

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let focused = window.focused(cx).expect("down 应离开搜索框");
            assert_eq!(
                focused,
                shell
                    .read(cx)
                    .row_focus("sidebar-nav-sidebar-all-tools", cx)
            );
        });
    }

    /// 展开分类让侧栏内容超出可视高度时，列表行必须保持 32px 并由滚动容器承接溢出，
    /// 不能被 flex 压扁（曾缺少 `flex_shrink_0`，数据越多行越矮）。
    #[gpui::test]
    fn sidebar_rows_keep_height_when_list_overflows(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            shell.update(cx, |this, cx| {
                for category in crate::catalog::Category::ALL {
                    this.toggle_category(category.id(), cx);
                }
            });
            window.draw(cx).clear(cx);

            let sidebar = window.try_find("qraft-sidebar").expect("sidebar").bounds();
            let row_height = |id: &'static str| {
                window
                    .try_find(id)
                    .unwrap_or_else(|| panic!("{id} must render"))
                    .bounds()
                    .size
                    .height
                    .as_f32()
            };
            for id in ["sidebar-all-tools", "category-encoder", "tool-base64_codec"] {
                assert!(
                    (row_height(id) - 32.).abs() < 0.5,
                    "{id} 行高被压缩: {}",
                    row_height(id)
                );
            }
            // 侧栏仍占满全高，底部入口固定在窗口底边。
            let about = window.try_find("sidebar-about").expect("about").bounds();
            assert!((about.bottom() - sidebar.bottom()).as_f32().abs() < 12.0);
        });
    }

    #[gpui::test]
    fn editor_tab_menu_shows_save_shortcut_hint(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("editor-workspace.json");
        let _workspace_env = EditorWorkspaceEnv::new(&workspace);
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_tool("text_editor", window, cx));
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone();
            tool.update(cx, |view, cx| view.editor_new_tab(window, cx));
            window.draw(cx).clear(cx);
        });

        let mut visual = gpui::VisualTestContext::from_window(any, cx);
        let center = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("editor-tab-1")
                .expect("editor tab")
                .bounds()
                .center()
        });

        // 右键在 Tab 上：菜单在 deferred 回调里构建，下一帧绘制出来。
        visual.simulate_mouse_down(center, gpui::MouseButton::Right, gpui::Modifiers::default());
        visual.simulate_mouse_up(center, gpui::MouseButton::Right, gpui::Modifiers::default());
        visual.run_until_parked();

        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            let hint = window
                .try_find("editor-menu-shortcut-hint")
                .expect("保存菜单项应显示快捷键提示");
            assert_eq!(hint.label(), Some("Ctrl+S"));
            // 菜单打开期间 Tooltip 延迟被拉长，避免提示盖在菜单上。
            assert!(
                gpui::component::tooltip::TooltipDefaults::global(cx).show_delay()
                    > std::time::Duration::from_millis(500)
            );
        });

        // 点击菜单外关闭：菜单实体释放后恢复默认 Tooltip 延迟。
        visual.simulate_click(
            gpui::point(gpui::px(600.), gpui::px(600.)),
            gpui::Modifiers::default(),
        );
        visual.run_until_parked();
        // 再画两帧，让上一帧持有点的菜单实体真正释放。
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("editor-menu-shortcut-hint").is_none(),
                "点击菜单外应关闭菜单"
            );
        });
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        visual.run_until_parked();
        visual.update(|_, cx| {
            assert_eq!(
                gpui::component::tooltip::TooltipDefaults::global(cx).show_delay(),
                gpui::component::tooltip::TooltipDefaults::new().show_delay()
            );
        });
    }

    #[gpui::test]
    fn editor_move_tab_respects_pinned_group(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("editor-workspace.json");
        let _workspace_env = EditorWorkspaceEnv::new(&workspace);
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_tool("text_editor", window, cx));
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone();
            tool.update(cx, |view, cx| {
                view.editor_new_tab(window, cx);
                view.editor_new_tab(window, cx);
                view.editor_new_tab(window, cx);
                let editor = view.text_editor_mut().expect("editor view");
                let ids = editor.test_tab_ids();
                assert_eq!(ids.len(), 3);

                // 非固定 Tab 拖到固定 Tab 之前：被钳制到固定区之后。
                editor.test_toggle_pin(0, cx);
                editor.test_move_tab(2, 0, cx);
                assert_eq!(editor.test_tab_ids(), vec![ids[0], ids[2], ids[1]]);
                assert_eq!(editor.test_display_tab_ids(), vec![ids[0], ids[2], ids[1]]);

                // 固定 Tab 之间可互换，固定组始终保持在前。
                editor.test_toggle_pin(1, cx);
                editor.test_move_tab(1, 0, cx);
                assert_eq!(editor.test_tab_ids(), vec![ids[2], ids[0], ids[1]]);
                assert_eq!(editor.test_display_tab_ids(), vec![ids[2], ids[0], ids[1]]);

                // 激活项跟随被拖动的 Tab。
                editor.test_select_tab(1);
                let active_before = editor.test_tab_ids()[editor.test_active_index()];
                editor.test_move_tab(1, 2, cx);
                assert_eq!(
                    editor.test_tab_ids()[editor.test_active_index()],
                    active_before
                );
            });
        });
    }

    #[gpui::test]
    fn settings_menu_enter_activates_focused_item(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.open_overlay(Overlay::Settings, window, cx);
                this.settings_menu = SettingsMenu::Theme;
            });
            let focus = shell.read(cx).row_focus("settings-menu-字体", cx);
            window.focus(&focus, cx);
        });
        cx.simulate_keystrokes(any, "enter");

        let _ = cx.update_window(any, |_, _, cx| {
            assert_eq!(shell.read(cx).settings_menu(), SettingsMenu::Font);
        });
    }

    #[gpui::test]
    fn history_selection_moves_and_clamps(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, _, cx| {
            shell.update(cx, |this, cx| {
                this.history = std::sync::Arc::new(vec![
                    HistoryRow {
                        tool_id: "base64_codec".to_string(),
                        input_summary: "a".to_string(),
                        output_summary: "b".to_string(),
                        timestamp: 0,
                        duration_ms: 0,
                    },
                    HistoryRow {
                        tool_id: "json_formatter".to_string(),
                        input_summary: "c".to_string(),
                        output_summary: "d".to_string(),
                        timestamp: 0,
                        duration_ms: 0,
                    },
                ]);
                assert_eq!(this.history_selection(), 0);
                this.move_history_selection(1, cx);
                assert_eq!(this.history_selection(), 1);
                this.move_history_selection(1, cx);
                assert_eq!(this.history_selection(), 1, "clamped at last row");
                this.move_history_selection(-1, cx);
                assert_eq!(this.history_selection(), 0);
            });
        });
    }

    #[gpui::test]
    fn update_card_prefers_verified_install_over_manual_download(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.update_status = Some(UpdateStatus::Available(UpdateAvailability {
                    version: "9.9.9".to_string(),
                    published: None,
                    size: None,
                    notes: None,
                    url: Some("https://example.com/qraft-setup.exe".to_string()),
                    signature: Some("c2lnbmF0dXJl".to_string()),
                }));
                this.open_overlay(Overlay::About, window, cx);
            });
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("about-update-install").is_some(),
                "signed update should offer 立即更新"
            );
            assert!(window.try_find("about-update-download").is_none());
        });
    }

    #[gpui::test]
    fn ctrl_k_opens_palette_and_filters(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let handle = shell.read(cx).search_handle(cx);
            window.focus(&handle, cx);
        });
        cx.simulate_keystrokes(any, "ctrl-k");

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).overlay(), Some(Overlay::CommandPalette));
            assert!(window.try_find("command-palette").is_some());

            shell.update(cx, |this, cx| {
                this.palette_input.update(cx, |state, cx| {
                    state.set_value("base64", window, cx);
                });
                cx.notify();
            });
            window.draw(cx).clear(cx);
            assert_eq!(
                shell.read(cx).palette_results()[0].id,
                "base64_codec",
                "filter should rank the only match first"
            );
        });

        cx.simulate_keystrokes(any, "escape");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).overlay(), None);
        });
    }

    #[gpui::test]
    fn palette_requires_arrow_key_before_selection(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.toggle_command_palette(window, cx);
                assert!(!this.palette_selection_active());
                this.move_palette_selection(1, cx);
                assert!(this.palette_selection_active());
                assert_eq!(this.palette_selection(), 0);
            });

            // 重开面板：仍是「无选中」，第一次向上应落到末项。
            shell.update(cx, |this, cx| {
                this.toggle_command_palette(window, cx);
                this.toggle_command_palette(window, cx);
            });
            shell.update(cx, |this, cx| {
                assert!(!this.palette_selection_active());
                this.move_palette_selection(-1, cx);
                let count = this.clipboard.len()
                    + this.palette_results().len()
                    + this.palette_action_count();
                assert!(this.palette_selection_active());
                assert_eq!(this.palette_selection(), count - 1);
            });
        });
    }

    #[gpui::test]
    fn catalog_specials_route_to_pages(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_entry("settings", window, cx));
            assert_eq!(shell.read(cx).overlay(), Some(Overlay::Settings));

            shell.update(cx, |this, cx| this.open_entry("extensions", window, cx));
            assert_eq!(shell.read(cx).view(), View::Extensions);
            assert_eq!(shell.read(cx).overlay(), None);
        });
    }

    #[gpui::test]
    fn palette_keyboard_routes_specials_to_pages(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.toggle_command_palette(window, cx);
                this.palette_input.update(cx, |state, cx| {
                    state.set_value("settings", window, cx);
                });
                let index = this
                    .palette_results()
                    .iter()
                    .position(|entry| entry.id == "settings")
                    .expect("settings entry should be searchable");
                this.palette_selection = this.clipboard.len() + index;
                this.palette_selection_active = true;
                this.confirm_palette(window, cx);
            });
            assert_eq!(shell.read(cx).overlay(), Some(Overlay::Settings));
            assert!(
                shell
                    .read(cx)
                    .current_tool()
                    .is_none_or(|entry| entry.id != "settings"),
                "keyboard confirm must not route a special page through open_tool"
            );
        });
    }

    #[gpui::test]
    fn toast_with_detail_records_description(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.push_toast_with_detail(
                    "copied",
                    Some("preview".to_string()),
                    ToastKind::Success,
                    window,
                    cx,
                );
            });
            let toast = shell.read(cx).toasts().first().expect("toast");
            assert_eq!(toast.text, "copied");
            assert_eq!(toast.detail.as_deref(), Some("preview"));
        });
    }

    #[gpui::test]
    fn tool_shortcuts_execute_clear_and_copy(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.open_tool("nanoid_generator", window, cx);
            });
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(String::new()));
            window.draw(cx).clear(cx);
        });

        // Ctrl+Enter 生成，Ctrl+Shift+C 复制当前工具输出。
        cx.simulate_keystrokes(any, "ctrl-enter");
        cx.simulate_keystrokes(any, "ctrl-shift-c");
        let copied = cx.update(|cx| {
            cx.read_from_clipboard()
                .and_then(|item| item.text())
                .is_some_and(|text| !text.is_empty())
        });
        assert!(copied, "Ctrl+Enter 后 Ctrl+Shift+C 应复制生成结果");

        // Ctrl+L 清空输出。
        cx.simulate_keystrokes(any, "ctrl-l");
        let output = cx.update(|cx| {
            let view = shell.read(cx).tool_view().expect("tool view").clone();
            view.read(cx).test_shortcut_output(cx).unwrap_or_default()
        });
        assert!(output.is_empty(), "Ctrl+L 后输出应为空");
    }

    #[gpui::test]
    fn json_editor_context_menu_runs_actions(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_tool("json_formatter", window, cx));
            let view = shell.read(cx).tool_view().expect("json view").clone();
            view.update(cx, |view, cx| {
                view.json_formatter_mut()
                    .expect("json formatter")
                    .set_handoff_text("{\"b\":1,\"a\":2}".to_string(), window, cx);
            });
            window.draw(cx).clear(cx);
        });

        let mut visual = gpui::VisualTestContext::from_window(any, cx);
        let center = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            let bounds = window
                .try_find("json-input-editor")
                .expect("json input editor")
                .bounds();
            gpui::point(
                bounds.left() + gpui::px(16.),
                bounds.bottom() - gpui::px(12.),
            )
        });
        visual.simulate_mouse_down(center, gpui::MouseButton::Right, gpui::Modifiers::default());
        visual.simulate_mouse_up(center, gpui::MouseButton::Right, gpui::Modifiers::default());
        visual.run_until_parked();

        let format_item = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("editor-menu-copy").is_some(),
                "默认编辑器菜单应存在"
            );
            assert!(
                window.try_find("editor-menu-json-sort-az").is_some(),
                "JSON 上下文动作应存在"
            );
            window
                .try_find("editor-menu-json-format")
                .expect("format item")
                .bounds()
                .center()
        });
        visual.simulate_click(format_item, gpui::Modifiers::default());
        visual.run_until_parked();

        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("json view").clone();
            let output = view.update(cx, |view, cx| {
                let app: &gpui::App = cx;
                view.json_formatter_mut()
                    .expect("json formatter")
                    .test_output(app)
            });
            assert!(
                output.contains("\"b\": 1") && output.contains("\"a\": 2"),
                "格式化动作应写入格式化输出，实际: {output:?}"
            );
        });
    }

    #[gpui::test]
    fn json_formatter_locally_parses_yaml(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.open_tool("json_formatter", window, cx);
            });
            let view = shell.read(cx).tool_view().expect("json view").clone();
            view.update(cx, |view, cx| {
                let formatter = view.json_formatter_mut().expect("json formatter");
                formatter.set_handoff_text("a: 1\nb: [2, 3]\n".to_string(), window, cx);
            });
            window.draw(cx).clear(cx);
        });

        cx.simulate_keystrokes(any, "ctrl-enter");
        let output = cx.update(|cx| {
            let view = shell.read(cx).tool_view().expect("json view").clone();
            view.read(cx).test_shortcut_output(cx).unwrap_or_default()
        });
        assert!(
            output.contains("\"a\": 1") && output.contains("\"b\": ["),
            "YAML 输入应本地智能解析为 JSON，实际: {output}"
        );
    }

    #[gpui::test]
    fn json_formatter_overflows_secondary_actions_into_more_menu(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.open_tool("json_formatter", window, cx);
            });
            let view = shell.read(cx).tool_view().expect("json view").clone();
            view.update(cx, |view, cx| {
                let formatter = view.json_formatter_mut().expect("json formatter");
                formatter.set_handoff_text("{\"b\":1,\"a\":2}".to_string(), window, cx);
            });
            window.draw(cx).clear(cx);

            assert!(
                window.try_find("json-more").is_some(),
                "输入标题栏应显示更多菜单入口"
            );
            assert!(
                window.try_find("json-format").is_some(),
                "主格式化动作必须固定可见"
            );
            for removed in [
                "json-repair",
                "json-minify",
                "json-escape",
                "json-unescape",
                "json-expand-nested",
                "json-sort",
                "json-convert",
                "json-timestamp",
                "json-clear",
            ] {
                assert!(
                    window.try_find(removed).is_none(),
                    "次要动作 {removed} 应收敛进更多菜单，避免窄宽裁切"
                );
            }
        });
    }

    #[gpui::test]
    fn settings_imports_rune_backup_read_only(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let rune_dir = dir.path().join("rune");
        std::fs::create_dir_all(&rune_dir).unwrap();
        let rune_text = serde_json::json!({
            "version": 1,
            "language": "en-US",
            "palette": "obsidian",
            "sidebarCollapsed": true,
            "favorites": ["base64_codec", "unknown_tool", "base64_codec"],
            "recents": ["json_formatter", "unknown_tool"],
            "expandedCategories": ["text"],
            "smartDetection": false,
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
                "diff_prev_change": "f7",
                "unknown_action": "mod+x"
            }
        })
        .to_string();
        std::fs::write(rune_dir.join("prefs.json"), &rune_text).unwrap();

        let (handle, shell) = open_shell(cx, dir.path());
        let _ = cx.update_window(handle.into(), |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.prefs
                    .data_mut()
                    .windows
                    .insert("main".to_string(), serde_json::json!({"x": 1}));
                this.prefs.data_mut().smart_detection = true;
                this.open_overlay(Overlay::Settings, window, cx);
                this.set_settings_menu(SettingsMenu::General, cx);
            });
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("settings-import-rune").is_some(),
                "通用设置应显示从 Rune 导入按钮"
            );

            let result = shell.update(cx, |this, cx| {
                this.import_rune_prefs_from_dir(&rune_dir, window, cx)
            });
            let summary = result.expect("import Rune backup");
            assert_eq!(summary.favorites, 1);
            assert_eq!(summary.recents, 1);
            assert_eq!(summary.shortcuts, 2);
            assert_eq!(summary.language, "en-US");
            assert_eq!(summary.palette, "obsidian");

            let state = shell.read(cx);
            assert_eq!(state.palette(), crate::theme::PaletteId::Obsidian);
            assert_eq!(state.lang(), crate::i18n::Lang::EnUs);
            assert_eq!(state.favorites(), ["base64_codec".to_string()]);
            assert_eq!(state.recents(), ["json_formatter".to_string()]);
            assert!(state.sidebar_collapsed());
            assert!(state.is_category_expanded("text"));
            assert!(!state.is_smart_detection_enabled());
            assert_eq!(state.prefs.data().font_ui, "Inter");
            assert_eq!(state.prefs.data().font_mono, "JetBrains Mono");
            assert_eq!(state.prefs.data().font_scale, "large");
            assert_eq!(state.prefs.data().font_weight, "semibold");
            assert_eq!(
                state.prefs.data().windows.get("main"),
                Some(&serde_json::json!({"x": 1})),
                "GPUI 窗口几何必须保留"
            );

            let config = state.user_config();
            assert_eq!(config.general.language, "en-US");
            assert_eq!(config.general.max_history, 320);
            assert!(!config.general.confirm_on_clear);
            assert!(!config.editor.display.minimap);
            assert!(!config.editor.display.word_wrap);
            assert!(!config.editor.display.insert_spaces);
            assert_eq!(config.editor.display.tab_size, 4);
            assert_eq!(config.shortcuts.open_command_palette, "Ctrl+Shift+K");
            assert_eq!(config.shortcuts.diff_prev_change, "F7");
            assert_eq!(
                state.toasts().last().map(|toast| toast.kind),
                Some(ToastKind::Success)
            );

            window.draw(cx).clear(cx);
            assert!(window.try_find("settings-panel").is_some());
        });
        assert_eq!(
            std::fs::read_to_string(rune_dir.join("prefs.json")).unwrap(),
            rune_text,
            "导入不得改写 Rune 数据目录"
        );

        // 快捷键注册表是进程级全局状态，导入测试改写了它，必须恢复默认绑定，
        // 否则同进程后续用例（如 Ctrl+K 打开命令面板）会被污染。
        let defaults = qraft_runtime::store::config::UserConfig::default();
        cx.update(|cx| crate::state::actions::apply_config(cx, &defaults.shortcuts));
    }

    #[gpui::test]
    fn settings_overlay_switches_palette(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());

        let _ = cx.update_window(handle.into(), |_, window, cx| {
            window.draw(cx).clear(cx);
            shell.update(cx, |this, cx| {
                this.open_overlay(Overlay::Settings, window, cx);
            });
            window.draw(cx).clear(cx);
            assert!(window.try_find("settings-panel").is_some());
            for preset in [
                "theme-preset-obsidian",
                "theme-preset-deep-sea",
                "theme-preset-twilight",
                "theme-preset-emerald-night",
                "theme-preset-daylight",
            ] {
                assert!(window.try_find(preset).is_some(), "缺少预设主题 {preset}");
            }
            assert_eq!(shell.read(cx).palette(), crate::theme::PaletteId::Daylight);

            shell.update(cx, |this, cx| {
                this.set_palette(crate::theme::PaletteId::DeepSea, window, cx);
            });
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).palette(), crate::theme::PaletteId::DeepSea);

            shell.update(cx, |this, cx| {
                this.set_palette(crate::theme::PaletteId::Obsidian, window, cx);
            });
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).palette(), crate::theme::PaletteId::Obsidian);
            assert!(window.try_find("settings-panel").is_some());
            assert!(window.try_find("theme-mode-custom").is_some());

            shell.update(cx, |this, cx| {
                this.set_palette(crate::theme::PaletteId::Custom, window, cx);
            });
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).palette(), crate::theme::PaletteId::Custom);
            assert!(
                window.try_find("theme-custom-panel").is_some(),
                "自定义模式应显示 accent 取色器与 HEX 输入"
            );

            shell.update(cx, |this, cx| {
                this.set_palette(crate::theme::PaletteId::Daylight, window, cx);
            });
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).palette(), crate::theme::PaletteId::Daylight);
            assert!(window.try_find("theme-custom-panel").is_none());

            shell.update(cx, |this, cx| this.close_overlay(window, cx));
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).overlay(), None);
        });
    }

    #[gpui::test]
    fn theme_preset_buttons_are_keyboard_operable(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            shell.update(cx, |this, cx| {
                this.open_overlay(Overlay::Settings, window, cx);
            });
            window.draw(cx).clear(cx);
            let focus = shell
                .read(cx)
                .row_focus("settings-theme-preset-deep-sea", cx);
            window.focus(&focus, cx);
        });
        cx.simulate_keystrokes(any, "space");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).palette(), crate::theme::PaletteId::DeepSea);
            let emerald = shell
                .read(cx)
                .row_focus("settings-theme-preset-emerald-night", cx);
            window.focus(&emerald, cx);
        });
        cx.simulate_keystrokes(any, "enter");
        let _ = cx.update_window(any, |_, _, cx| {
            assert_eq!(
                shell.read(cx).palette(),
                crate::theme::PaletteId::EmeraldNight
            );
        });
    }

    #[gpui::test]
    fn popout_reuses_existing_window(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());

        // 生产路径的 popout 由异步 gpui::open_window 创建；无头测试用同步窗口
        // 替身覆盖单实例复用分支，创建本身由真实事件循环冒烟验证。
        let popout = cx.open_window(size(px(480.), px(360.)), |_, _| gpui::EmptyView);
        let _ = cx.update_window(handle.into(), |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.open_tool("base64_codec", window, cx);
                this.shared
                    .popouts
                    .borrow_mut()
                    .insert("base64_codec", popout.into());
            });
            shell.update(cx, |this, cx| this.open_popout_current(window, cx));
            shell.update(cx, |this, cx| this.open_popout_current(window, cx));
        });
        assert_eq!(
            cx.read(|cx| shell.read(cx).shared.popouts.borrow().len()),
            1
        );
    }

    #[gpui::test]
    fn reconcile_restores_tool_view_when_no_popout_remains(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());

        let _ = cx.update_window(handle.into(), |_, window, cx| {
            window.draw(cx).clear(cx);
            shell.update(cx, |this, cx| {
                this.open_tool("base64_codec", window, cx);
                this.tool_view = None;
                this.shared.popouts.borrow_mut().clear();
                this.reconcile_popouts(cx);
                assert!(this.tool_view().is_some());
            });
        });
    }

    #[gpui::test]
    fn popout_edit_survives_close_and_restores_main_view(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            shell.update(cx, |this, cx| {
                this.open_tool("json_formatter", window, cx);
                let view = this.tool_view().expect("json view").clone();
                view.update(cx, |view, cx| {
                    view.json_formatter_mut()
                        .expect("json formatter")
                        .set_handoff_text("a: 1\nb: [2, 3]\n".to_string(), window, cx);
                });
            });
            window.draw(cx).clear(cx);
        });

        cx.simulate_keystrokes(any, "ctrl-enter");

        let _ = cx.update_window(any, |_, _, cx| {
            let before = shell.read(cx).tool_view().expect("json view").clone();
            let view_id = before.entity_id();
            let output = before.read(cx).test_shortcut_output(cx).unwrap_or_default();
            assert!(output.contains("\"a\": 1"), "编辑结果应先生效：{output}");

            shell.update(cx, |this, cx| {
                // 走真实 open_popout 的状态路径：popout 登记后主窗让出 tool_view。
                // 不在此处真正开窗（无头测试会让第二个窗口的事件循环挂住）。
                this.shared
                    .popouts
                    .borrow_mut()
                    .insert("json_formatter", any);
                this.tool_view = None;
                this.reconcile_popouts(cx);
                assert!(this.tool_view.is_none(), "popout 期间主窗不渲染该工具");

                // 模拟弹窗关闭：popout 清表后主窗对账，必须拿回同一个 ToolView 实体与内容。
                this.shared.popouts.borrow_mut().clear();
                this.reconcile_popouts(cx);

                let after = this.tool_view().expect("restored json view").clone();
                assert_eq!(after.entity_id(), view_id, "关闭 popout 后应恢复同一实体");
                assert_eq!(
                    after.read(cx).test_shortcut_output(cx).unwrap_or_default(),
                    output,
                    "关闭 popout 不得丢失编辑结果"
                );
            });
        });
    }

    #[gpui::test]
    fn sidebar_toggle_action_works(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let handle = shell.read(cx).search_handle(cx);
            window.focus(&handle, cx);
        });
        cx.simulate_keystrokes(any, "ctrl-b");

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert!(shell.read(cx).sidebar_collapsed());
        });
    }

    #[gpui::test]
    fn root_focus_keeps_global_shortcuts(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        // 启动后焦点落在根视图（搜索框不再自动聚焦），全局动作仍应生效。
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.simulate_keystrokes(any, "ctrl-b");

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert!(shell.read(cx).sidebar_collapsed());
        });
    }

    #[gpui::test]
    fn sidebar_toggle_records_width_transition(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (_handle, shell) = open_shell(cx, dir.path());

        shell.update(cx, |this, cx| {
            assert_eq!(this.sidebar_transition(), None);
            this.toggle_sidebar(cx);
            assert_eq!(
                this.sidebar_transition(),
                Some((1, crate::ui::sidebar::SIDEBAR_WIDTH))
            );
            this.toggle_sidebar(cx);
            assert_eq!(
                this.sidebar_transition(),
                Some((2, crate::ui::sidebar::SIDEBAR_COLLAPSED))
            );
        });
    }

    #[gpui::test]
    fn about_disclosures_are_reachable_with_tab(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let reachable =
            |cx: &mut TestAppContext, shell: &Entity<QraftShell>, key: &str, label: &str| {
                let focus = cx.update(|cx| shell.read(cx).row_focus(key, cx));
                let base = cx.update(|cx| shell.read(cx).overlay_focus().clone());
                let _ = cx.update_window(any, |_, window, cx| {
                    // 从浮层根焦点出发，Tab 必须能走到目标元素。
                    base.focus(window, cx);
                    assert!(base.is_focused(window), "overlay focus must take");
                    let mut reached = focus.is_focused(window);
                    for _ in 0..300 {
                        if reached {
                            break;
                        }
                        window.focus_next(cx);
                        reached = focus.is_focused(window);
                    }
                    assert!(reached, "{label} should be reachable with Tab");
                });
            };

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.open_overlay(Overlay::About, window, cx);
                this.set_about_section(AboutSection::Changelog, cx);
            });
            window.draw(cx).clear(cx);
        });
        reachable(cx, &shell, "about-changelog-0", "changelog version header");

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.set_about_section(AboutSection::Components, cx);
            });
            window.draw(cx).clear(cx);
        });
        reachable(cx, &shell, "about-components-tab-rust", "components tab");
        reachable(cx, &shell, "about-component-0", "components row");

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.set_about_section(AboutSection::Capabilities, cx);
            });
            window.draw(cx).clear(cx);
            let row = window
                .try_find("about-capability-0")
                .expect("capability row")
                .bounds();
            assert!(
                row.size.height.as_f32() > 20.,
                "capability row must render visible content, got {row:?}"
            );
        });
    }

    #[gpui::test]
    fn tool_card_is_reachable_with_tab(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
        });
        let focus = cx.update(|cx| shell.read(cx).row_focus("tool-card-base64_codec", cx));
        let _ = cx.update_window(any, |_, window, cx| {
            let mut reached = focus.is_focused(window);
            for _ in 0..200 {
                if reached {
                    break;
                }
                window.focus_next(cx);
                reached = focus.is_focused(window);
            }
            assert!(reached, "tool card should be reachable with Tab");
        });
    }

    #[gpui::test]
    fn mouse_over_tool_card_starts_and_ends_hover(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let card = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("tool-card-base64_codec")
                .expect("base64 card")
                .bounds()
        });
        let card = card.expect("window update");

        let _ = cx.update_window(any, |_, window, cx| {
            window.simulate_mouse_move(card.center(), cx);
            window.draw(cx).clear(cx);
        });
        cx.update(|cx| {
            assert_eq!(shell.read(cx).card_hover_value("base64_codec"), 1.);
            assert_eq!(
                shell
                    .read(cx)
                    .card_icon_play("base64_codec")
                    .expect("hover starts icon motion")
                    .plays,
                1
            );
        });

        let _ = cx.update_window(any, |_, window, cx| {
            window.simulate_mouse_move(point(px(2.), px(2.)), cx);
            window.draw(cx).clear(cx);
        });
        cx.update(|cx| {
            assert_eq!(shell.read(cx).card_hover_value("base64_codec"), 0.);
            // 图标播放独立于整卡过渡，离开后仍会按自己的时钟走完。
            assert!(shell.read(cx).card_icon_play("base64_codec").is_some());
        });
    }

    #[gpui::test]
    fn toast_dwells_then_leaves_and_is_removed(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.push_toast("saved", super::ToastKind::Info, window, cx);
            });
            assert_eq!(shell.read(cx).toasts().len(), 1);
            assert!(!shell.read(cx).toasts()[0].leaving);
        });

        cx.background_executor
            .advance_clock(crate::ui::motion::TOAST_DWELL);
        let _ = cx.update_window(any, |_, _, cx| {
            assert_eq!(shell.read(cx).toasts().len(), 1);
            assert!(
                shell.read(cx).toasts()[0].leaving,
                "停留结束后应进入退场动画"
            );
        });

        cx.background_executor
            .advance_clock(crate::ui::motion::TOAST_EXIT);
        let _ = cx.update_window(any, |_, _, cx| {
            assert!(
                shell.read(cx).toasts().is_empty(),
                "退场动画结束后应移除 Toast"
            );
        });
    }

    #[gpui::test]
    fn closing_overlay_fades_before_the_slot_is_cleared(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.open_overlay(Overlay::CommandPalette, window, cx);
            });
            shell.update(cx, |this, cx| this.close_overlay(window, cx));
            assert_eq!(shell.read(cx).overlay(), None);
            assert_eq!(
                shell.read(cx).overlay_leaving(),
                Some(Overlay::CommandPalette),
                "关闭后先保留退场画面"
            );
        });

        cx.background_executor
            .advance_clock(crate::ui::motion::PANEL_EXIT_SCALE);
        let _ = cx.update_window(any, |_, _, cx| {
            assert_eq!(
                shell.read(cx).overlay_leaving(),
                None,
                "退场动画结束后清掉槽位"
            );
        });
    }

    /// 搜索命中设置项:直接打开对应分区并高亮;1.2s 后高亮自动消退。
    #[gpui::test]
    fn search_hit_on_settings_highlights_section_then_fades(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.activate_search_result(
                    SearchAction::Settings {
                        menu: SettingsMenu::Font,
                        anchor: Some("size"),
                    },
                    "",
                    window,
                    cx,
                );
                assert_eq!(this.overlay(), Some(Overlay::Settings));
                assert_eq!(this.settings_menu(), SettingsMenu::Font);
                assert_eq!(this.settings_anchor(), Some("size"));
                assert!(
                    this.settings_scroll_offset() > 0.0,
                    "字段锚点应把设置内容滚到目标行附近"
                );
                assert!(this.settings_highlight());
            });
        });

        cx.background_executor
            .advance_clock(std::time::Duration::from_millis(1250));
        let _ = cx.update_window(any, |_, _, cx| {
            assert!(
                !shell.read(cx).settings_highlight(),
                "高亮应在 1.2s 后自动消退"
            );
            assert_eq!(
                shell.read(cx).settings_anchor(),
                None,
                "锚点标记随高亮一起清除"
            );
        });
    }

    /// 快捷键编辑先落草稿,「保存快捷键」才写入配置并重建键位。
    #[gpui::test]
    fn shortcut_edits_require_explicit_save(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| {
                let original = this.shortcut_value("toggle_sidebar").to_string();
                this.set_shortcut("toggle_sidebar", "Ctrl+Alt+B".to_string(), window, cx);
                assert_eq!(
                    this.shortcut_value("toggle_sidebar"),
                    original,
                    "未保存的草稿不得影响已生效键位"
                );
                assert_eq!(this.shortcut_edit_value("toggle_sidebar"), "Ctrl+Alt+B");

                // 保存路径的持久化经 `set_config_value`;测试进程里 ToolService
                // 可能已指向真实配置目录,这里只验证「草稿 → 生效配置」的纯逻辑,
                // 写入落盘由设置页其它已有用例覆盖。
                let draft = this.shortcut_draft.take().expect("draft");
                this.config.shortcuts = draft;
                crate::state::actions::apply_config(cx, &this.config.shortcuts);
                assert_eq!(this.shortcut_value("toggle_sidebar"), "Ctrl+Alt+B");
            });
        });
    }

    /// 更新弹窗：检查到可用版本时打开；下载/安装期间拒绝关闭，失败后才允许。
    #[gpui::test]
    fn update_dialog_blocks_dismiss_while_installing(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (_, shell) = open_shell(cx, dir.path());

        cx.update(|cx| {
            shell.update(cx, |this, cx| {
                this.update_status = Some(UpdateStatus::Available(UpdateAvailability {
                    version: "9.9.9".to_string(),
                    published: None,
                    size: None,
                    notes: None,
                    url: None,
                    signature: Some("sig".to_string()),
                }));
                assert!(this.update_dialog_open());
                assert_eq!(this.update_progress(), None);

                this.update_installing = true;
                this.update_progress = Some(42);
                this.dismiss_update(cx);
                assert!(this.update_dialog_open(), "下载中关闭弹窗必须被拒绝");
                assert_eq!(this.update_progress(), Some(42));

                this.update_installing = false;
                this.dismiss_update(cx);
                assert!(!this.update_dialog_open());
                assert_eq!(this.update_progress(), None);
            });
        });
    }

    #[test]
    fn accent_hex_accepts_short_form_and_rejects_invalid() {
        assert_eq!(super::parse_accent_hex("#F0A"), Some(0xFF_00AA));
        assert_eq!(super::parse_accent_hex("3b82f6"), Some(0x3B_82F6));
        assert_eq!(super::parse_accent_hex("#12345"), None);
        assert_eq!(super::parse_accent_hex("#GGGGGG"), None);
    }

    #[test]
    fn accent_foreground_uses_wcag_contrast() {
        // 亮黄 accent：白字不足 4.5:1，切近黑。
        assert_eq!(
            super::accent_foreground(0xFF_FF00),
            gpui::Hsla::from(gpui::rgb(0x0E_0E_10))
        );
        // 深蓝 accent：维持近白。
        assert_eq!(
            super::accent_foreground(0x00_0080),
            gpui::Hsla::from(gpui::rgb(0xFA_FA_FB))
        );
        for value in [0xFF_FF00, 0x00_0080, 0x3B_82_F6, 0xFA_FA_FB] {
            let accent = gpui::Hsla::from(gpui::rgb(value));
            let foreground = super::accent_foreground(value);
            assert!(
                crate::theme::relative_contrast(accent, foreground) >= 4.5,
                "accent {value:#08X} should keep AA foreground contrast"
            );
        }
    }

    #[test]
    fn mono_font_items_prioritize_keywords_and_keep_saved() {
        let fonts = vec![
            "Arial".to_string(),
            "Cascadia Code".to_string(),
            "Consolas".to_string(),
            "Sarasa Mono SC".to_string(),
        ];
        let items = super::font_select_items(&fonts, "DefaultMono", true, "CustomMono");
        assert_eq!(items[0], "DefaultMono");
        assert_eq!(items[1], "CustomMono", "已保存但未安装的字体仍需可见");
        assert!(items.contains(&"Cascadia Code".to_string()));
        assert!(!items.contains(&"Arial".to_string()), "非等宽字体应被过滤");

        let ui = super::font_select_items(&fonts, "DefaultUI", false, "");
        assert_eq!(ui.len(), fonts.len() + 1);
    }

    #[test]
    fn selection_maps_to_scroll_child_indices() {
        // 检测 1 行 + 工具 2 行 + 动作 2 行：子元素 = 标题/行/标题/行/标题/行。
        assert_eq!(super::palette_child_index_for(1, 2, 2, 0), Some(1));
        assert_eq!(super::palette_child_index_for(1, 2, 2, 1), Some(3));
        assert_eq!(super::palette_child_index_for(1, 2, 2, 2), Some(4));
        assert_eq!(super::palette_child_index_for(1, 2, 2, 3), Some(6));
        assert_eq!(super::palette_child_index_for(1, 2, 2, 4), Some(7));
        assert_eq!(super::palette_child_index_for(1, 2, 2, 5), None);
        // 无检测、无工具结果：空态 + 动作标题 + 动作行。
        assert_eq!(super::palette_child_index_for(0, 0, 2, 0), Some(2));
        assert_eq!(super::palette_child_index_for(0, 0, 2, 1), Some(3));

        // 文本搜索：空分组不占子元素；分组标题计入索引。
        assert_eq!(super::text_search_child_index(&[2, 0, 3], 0), Some(1));
        assert_eq!(super::text_search_child_index(&[2, 0, 3], 1), Some(2));
        assert_eq!(super::text_search_child_index(&[2, 0, 3], 2), Some(4));
        assert_eq!(super::text_search_child_index(&[2, 0, 3], 4), Some(6));
        assert_eq!(super::text_search_child_index(&[2, 0, 3], 5), None);
    }

    #[gpui::test]
    fn tool_view_cache_is_bounded_and_keeps_current(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let ids = [
            "base64_codec",
            "json_formatter",
            "hash_calculator",
            "uuid_generator",
            "ulid_generator",
            "nanoid_generator",
            "password_generator",
            "lorem_ipsum",
            "qrcode_tool",
        ];
        for id in ids {
            let _ = cx.update_window(any, |_, window, cx| {
                shell.update(cx, |this, cx| this.open_tool(id, window, cx));
            });
        }
        let cached = cx.update(|cx| shell.read(cx).cached_tool_ids());
        assert!(cached.len() <= 8, "缓存必须有上限: {cached:?}");
        assert!(
            cached.contains(&"qrcode_tool"),
            "当前工具不能被淘汰: {cached:?}"
        );
        assert!(
            !cached.contains(&"base64_codec"),
            "最久未用的工具应被淘汰: {cached:?}"
        );
    }

    #[gpui::test]
    fn routes_document_extensions_to_restored_tools(_cx: &mut TestAppContext) {
        for (path, expected) in [
            ("a.PDF", Some("pdf_editor")),
            ("a.docx", Some("office_editor")),
            ("a.xlsx", Some("office_editor")),
            ("a.ppt", Some("office_editor")),
            ("a.md", Some("markdown_editor")),
            ("notes.txt", None),
            ("noext", None),
        ] {
            assert_eq!(
                QraftShell::tool_id_for_path(std::path::Path::new(path)),
                expected,
                "{path}"
            );
        }
    }

    #[gpui::test]
    fn restored_catalog_tools_open_and_render(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        for (id, root_id) in [
            ("markdown_editor", "markdown-editor"),
            ("pdf_editor", "pdf-editor"),
            ("office_editor", "office-editor"),
        ] {
            let _ = cx.update_window(any, |_, window, cx| {
                shell.update(cx, |this, cx| this.open_tool(id, window, cx));
                window.draw(cx).clear(cx);
                assert!(window.try_find(root_id).is_some(), "{id} root missing");
            });
        }
    }

    #[gpui::test]
    fn page_transition_bumps_epoch_unless_reduced_motion(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let before = cx.update(|cx| shell.read(cx).page_epoch_value());
        let reduced = cx.update(|cx| cx.reduce_motion());
        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.show_welcome(window, cx));
        });
        let after = cx.update(|cx| shell.read(cx).page_epoch_value());
        assert_eq!(after, before + u64::from(!reduced));
    }

    #[gpui::test]
    fn tool_card_hover_transitions_do_not_cross_talk(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let _ = cx.update_window(handle.into(), |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.set_hovered_card("base64_codec", "binary", true, cx);
                assert_eq!(this.card_hover_value("base64_codec"), 1.);
                assert_eq!(this.card_icon_play("base64_codec").unwrap().plays, 1);

                // A→B：A 的离开不能清掉 B 的悬停态。
                this.set_hovered_card("json_formatter", "braces", true, cx);
                this.set_hovered_card("base64_codec", "binary", false, cx);
                assert_eq!(this.card_hover_value("base64_codec"), 0.);
                assert_eq!(this.card_hover_value("json_formatter"), 1.);

                // 重复进入是幂等的；离开后回到静止，再次进入重新播放图标动效。
                this.set_hovered_card("json_formatter", "braces", true, cx);
                assert_eq!(this.card_hover_value("json_formatter"), 1.);
                this.set_hovered_card("json_formatter", "braces", false, cx);
                assert_eq!(this.card_hover_value("json_formatter"), 0.);
                this.set_hovered_card("json_formatter", "braces", true, cx);
                assert_eq!(this.card_icon_play("json_formatter").unwrap().plays, 2);
                this.set_hovered_card("json_formatter", "braces", false, cx);

                // 页面切换卸载卡片，不补发 hover-out；返回欢迎页必须从静止开始。
                this.set_hovered_card("base64_codec", "binary", true, cx);
                this.show_welcome(window, cx);
                assert_eq!(this.card_hover_value("base64_codec"), 0.);
                assert!(this.card_hover.is_empty());
                assert!(this.card_icon_plays.is_empty());
            });
        });
    }

    /// 一页最小 PDF（Helvetica，正文 `text`），供标注/保存用例复用。
    fn pdf_sample_bytes(text: &str) -> Vec<u8> {
        use lopdf::{Document, Object, Stream, dictionary};

        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        });
        let content = format!("BT /F1 12 Tf 72 720 Td ({text}) Tj ET");
        let content_id = doc.add_object(Stream::new(dictionary! {}, content.into_bytes()));
        let leaf_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Contents" => content_id,
            "Resources" => resources_id,
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![leaf_id.into()],
                "Count" => 1,
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("save sample pdf");
        bytes
    }

    fn pdf_multi_page_bytes(count: usize) -> Vec<u8> {
        use lopdf::{Document, Object, Stream, dictionary};

        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        });
        let mut kids = Vec::new();
        for page in 1..=count {
            let content = format!("BT /F1 12 Tf 72 720 Td (Page {page}) Tj ET");
            let content_id = doc.add_object(Stream::new(dictionary! {}, content.into_bytes()));
            let leaf_id = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
                "Contents" => content_id,
                "Resources" => resources_id,
            });
            kids.push(leaf_id.into());
        }
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => kids,
                "Count" => i64::try_from(count).unwrap_or(0),
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("save multipage pdf");
        bytes
    }

    #[gpui::test]
    #[allow(clippy::too_many_lines)]
    fn pdf_continuous_viewer_virtualizes_pages_and_tracks_current_page(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let pdf_path = dir.path().join("multi.pdf");
        std::fs::write(&pdf_path, pdf_multi_page_bytes(8)).unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("pdf_editor", window, cx));
            let view = shell.read(cx).tool_view().expect("tool view").clone();
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                pdf.test_load_path(&pdf_path, window, cx);
            });
            window.draw(cx).clear(cx);
            view
        });

        // 68/32 布局：左侧查看器 + 右侧栏三分区；首屏只渲染可见页。
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.try_find("pdf-sidebar").is_some(), "右侧栏");
            assert!(window.try_find("pdf-page-indicator").is_some(), "页码指示");
            assert!(window.try_find("pdf-save").is_some(), "保存按钮");
            assert!(
                window.try_find("pdf-page-slot-0").is_some(),
                "首页槽位必须渲染"
            );
            assert!(
                window.try_find("pdf-page-slot-7").is_none(),
                "屏幕外页不建立绘制节点"
            );
            let (start, end) = view.update(cx, |this, _| {
                this.pdf_mut().expect("pdf view").test_visible_pages()
            });
            assert_eq!(start, 0);
            assert!(end < 8, "首屏无需渲染全部页: {start}..{end}");
        });

        // 滚动到末尾页：视口窗口切换到尾部，当前页与页文本跟随。
        visual.update(|window, cx| {
            view.update(cx, |this, cx| {
                this.pdf_mut()
                    .expect("pdf view")
                    .test_scroll_to_page(7, window, cx);
            });
            window.draw(cx).clear(cx);
            window.draw(cx).clear(cx);
            assert!(window.try_find("pdf-page-slot-7").is_some(), "末尾页槽位");
            assert!(
                window.try_find("pdf-page-slot-0").is_none(),
                "首屏页已从虚拟化窗口移除"
            );
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                assert_eq!(pdf.test_page_index(), 7);
                let text = pdf.test_page_text(cx);
                assert!(text.contains("Page 8"), "text={text}");
            });
        });

        // 后台栅格化完成后，位图缓存不保留屏幕外页。
        for _ in 0..100 {
            visual.run_until_parked();
            let cached = view.update(cx, |this, _| {
                this.pdf_mut().expect("pdf view").test_cached_page_images()
            });
            if cached > 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            let (start, end, cached) = view.update(cx, |this, _| {
                let pdf = this.pdf_mut().expect("pdf view");
                let (start, end) = pdf.test_visible_pages();
                (start, end, pdf.test_cached_page_images())
            });
            assert!(
                cached <= end - start,
                "缓存不应保留屏幕外页: {cached} vs {start}..{end}"
            );
        });

        // 真实滚轮事件：虚拟化窗口随原生滚动更新。
        visual.update(|window, cx| {
            view.update(cx, |this, cx| {
                this.pdf_mut()
                    .expect("pdf view")
                    .test_scroll_to_page(0, window, cx);
            });
            window.draw(cx).clear(cx);
        });
        let scroll_center = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("pdf-preview-scroll")
                .expect("viewer scroll")
                .bounds()
                .center()
        });
        let wheel = gpui::ScrollEvent {
            position: scroll_center,
            delta: gpui::ScrollDelta::Lines(gpui::Point::new(0.0, -12.0)),
            modifiers: gpui::Modifiers::default(),
            touch_phase: gpui::TouchPhase::Moved,
            source: gpui::ScrollSource::Pointer,
        };
        visual.simulate_event(wheel);
        for _ in 0..4 {
            visual.run_until_parked();
            visual.update(|window, cx| {
                window.draw(cx).clear(cx);
            });
        }
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            let (index, start) = view.update(cx, |this, _| {
                let pdf = this.pdf_mut().expect("pdf view");
                (pdf.test_page_index(), pdf.test_visible_pages().0)
            });
            assert!(
                index > 0 || start > 0,
                "滚轮应推进当前页/虚拟化窗口: index={index} start={start}"
            );
        });
    }

    #[gpui::test]
    fn pdf_annotation_click_places_chip_and_list_row(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let pdf_path = dir.path().join("sample.pdf");
        std::fs::write(&pdf_path, pdf_sample_bytes("Hello")).unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("pdf_editor", window, cx));
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("tool view").clone();
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                pdf.test_load_path(&pdf_path, window, cx);
                pdf.test_arm_text("Review", window, cx);
            });
            window.draw(cx).clear(cx);
            assert!(window.try_find("pdf-preview").is_some(), "预览区必须渲染");
            assert!(
                window.try_find("pdf-export-images").is_some(),
                "页面转图片按钮"
            );
            view
        });

        let center = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("pdf-preview")
                .expect("preview")
                .bounds()
                .center()
        });
        visual.update(|_, cx| {
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                let bounds = pdf.test_preview_bounds();
                let (text_mode, pending, status) = pdf.test_ready(cx);
                assert!(
                    bounds.is_some_and(|(_, _, w, h)| w > 1. && h > 1.),
                    "canvas 必须捕获非零预览 bounds: {bounds:?}"
                );
                assert!(text_mode, "模式应为文本");
                assert_eq!(pending, "Review", "待放置文本");
                assert!(status.is_none(), "status={status:?}");
            });
        });
        visual.simulate_click(center, gpui::Modifiers::default());
        visual.run_until_parked();

        let (count, first, clicks) = visual.update(|_, cx| {
            view.update(cx, |this, _| {
                let pdf = this.pdf_mut().expect("pdf view");
                (
                    pdf.test_overlay_count(),
                    pdf.test_first_overlay(),
                    pdf.test_clicks(),
                )
            })
        });
        assert_eq!(clicks, 1, "预览应收到一次鼠标按下");
        assert_eq!(count, 1, "点击预览应创建一条标注");
        let (page, x, y, text) = first.expect("overlay");
        assert_eq!(page, 1);
        assert_eq!(text, "Review");
        assert!((x - 0.5).abs() < 0.05, "x={x}");
        assert!((y - 0.5).abs() < 0.05, "y={y}");

        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.try_find("pdf-overlay-ov1").is_some(), "列表行");
            assert!(window.try_find("pdf-chip-ov1").is_some(), "预览 chip");
        });
    }

    #[gpui::test]
    fn pdf_annotation_save_writes_stream_and_resets(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let pdf_path = dir.path().join("sample.pdf");
        std::fs::write(&pdf_path, pdf_sample_bytes("Hello")).unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("pdf_editor", window, cx));
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("tool view").clone();
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                pdf.test_load_path(&pdf_path, window, cx);
                pdf.test_arm_text("Saved note", window, cx);
            });
            view
        });
        let center = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("pdf-preview")
                .expect("preview")
                .bounds()
                .center()
        });
        visual.simulate_click(center, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|_, cx| {
            view.update(cx, |this, _| {
                assert_eq!(
                    this.pdf_mut().expect("pdf view").test_overlay_count(),
                    1,
                    "保存前应有一条标注"
                );
            });
        });
        visual.update(|window, cx| {
            view.update(cx, |this, cx| {
                this.pdf_mut().expect("pdf view").test_save_sync(window, cx);
            });
        });

        let bytes = std::fs::read(&pdf_path).expect("saved pdf");
        assert!(
            bytes.windows(10).any(|window| window == b"/QraftHelv"),
            "保存后的 PDF 应包含标注资源"
        );
        let raw = lopdf::Document::load_mem(&bytes).expect("raw reload");
        let page_id = *raw.get_pages().values().next().expect("page id");
        let content = String::from_utf8_lossy(&raw.get_page_content(page_id)).into_owned();
        assert!(content.contains("Saved note"), "content={content}");
        let doc = crate::logic::pdf::load_pdf(&bytes).expect("reload saved pdf");
        let text = doc.pages[0].as_ref().expect("page text");
        assert!(text.contains("Hello"), "{text}");
        assert!(
            text.contains("Saved note"),
            "pages={} text={text}",
            doc.pages.len()
        );
        let count = visual.update(|_, cx| {
            view.update(cx, |this, _| {
                this.pdf_mut().expect("pdf view").test_overlay_count()
            })
        });
        assert_eq!(count, 0, "保存成功后应清空待写标注");
    }

    #[gpui::test]
    fn pdf_zoom_buttons_step_and_scale_preview(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let pdf_path = dir.path().join("sample.pdf");
        std::fs::write(&pdf_path, pdf_sample_bytes("Hello")).unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("pdf_editor", window, cx));
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("tool view").clone();
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                pdf.test_load_path(&pdf_path, window, cx);
            });
            window.draw(cx).clear(cx);
            assert!(window.try_find("pdf-zoom-in").is_some(), "放大按钮");
            assert!(window.try_find("pdf-zoom-out").is_some(), "缩小按钮");
            assert!(window.try_find("pdf-zoom-value").is_some(), "百分比");
            assert!(
                window.try_find("pdf-preview-scroll").is_some(),
                "预览滚动容器"
            );
            view
        });

        let (center, base) = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            let center = window
                .try_find("pdf-zoom-in")
                .expect("zoom in")
                .bounds()
                .center();
            let (zoom, bounds) = view.update(cx, |this, _| {
                let pdf = this.pdf_mut().expect("pdf view");
                (pdf.test_zoom(), pdf.test_preview_bounds())
            });
            assert!((zoom - 1.0).abs() < f32::EPSILON, "zoom={zoom}");
            (center, bounds.expect("preview bounds"))
        });

        visual.simulate_click(center, gpui::Modifiers::default());
        visual.run_until_parked();

        let (zoom, wide) = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            view.update(cx, |this, _| {
                let pdf = this.pdf_mut().expect("pdf view");
                (pdf.test_zoom(), pdf.test_preview_bounds())
            })
        });
        assert!((zoom - 1.25).abs() < f32::EPSILON, "zoom={zoom}");
        let wide = wide.expect("preview bounds after zoom");
        assert!(wide.2 > base.2, "放大后预览应更宽: {base:?} -> {wide:?}");

        // Ctrl + 滚轮向上再放大一档；普通滚轮不改变缩放。
        let (scroll_at, page_center) = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            (
                window
                    .try_find("pdf-preview-scroll")
                    .expect("preview scroll")
                    .bounds()
                    .center(),
                window
                    .try_find("pdf-preview")
                    .expect("preview")
                    .bounds()
                    .center(),
            )
        });
        let event = |position, delta, control| gpui::ScrollEvent {
            position,
            delta: gpui::ScrollDelta::Lines(gpui::Point::new(0.0, delta)),
            modifiers: gpui::Modifiers {
                control,
                ..gpui::Modifiers::default()
            },
            touch_phase: gpui::TouchPhase::Moved,
            source: gpui::ScrollSource::Pointer,
        };
        visual.simulate_event(event(scroll_at, -1.0, false));
        visual.run_until_parked();
        let plain = visual.update(|_, cx| {
            view.update(cx, |this, _| this.pdf_mut().expect("pdf view").test_zoom())
        });
        assert!((plain - 1.25).abs() < f32::EPSILON, "普通滚轮不改缩放");
        visual.simulate_event(event(page_center, -1.0, true));
        visual.run_until_parked();
        let wheeled = visual.update(|_, cx| {
            view.update(cx, |this, _| this.pdf_mut().expect("pdf view").test_zoom())
        });
        assert!((wheeled - 1.5).abs() < f32::EPSILON, "zoom={wheeled}");

        // 连续步进夹在上界；缩小夹在下界。
        visual.update(|window, cx| {
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                for _ in 0..12 {
                    pdf.test_adjust_zoom(1, window, cx);
                }
                assert!((pdf.test_zoom() - 3.0).abs() < f32::EPSILON);
                for _ in 0..20 {
                    pdf.test_adjust_zoom(-1, window, cx);
                }
                assert!((pdf.test_zoom() - 0.5).abs() < f32::EPSILON);
            });
        });
    }

    /// 含文本 / 复选 / 下拉三个域的 `AcroForm` PDF。
    fn pdf_form_sample_bytes() -> Vec<u8> {
        use lopdf::{Document, Object, dictionary};

        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let text_id = doc.add_object(dictionary! {
            "FT" => "Tx",
            "T" => lopdf::text_string("name"),
            "V" => lopdf::text_string("Alice"),
        });
        let on_id = doc.add_object(dictionary! { "Type" => "XObject" });
        let off_id = doc.add_object(dictionary! { "Type" => "XObject" });
        let check_id = doc.add_object(dictionary! {
            "FT" => "Btn",
            "T" => lopdf::text_string("agree"),
            "V" => "Yes",
            "AP" => dictionary! {
                "N" => dictionary! { "Yes" => on_id, "Off" => off_id },
            },
        });
        let drop_id = doc.add_object(dictionary! {
            "FT" => "Ch",
            "Ff" => 131_072,
            "T" => lopdf::text_string("city"),
            "V" => lopdf::text_string("Paris"),
            "Opt" => vec![lopdf::text_string("Paris"), lopdf::text_string("Berlin")],
        });
        let acro_id = doc.add_object(dictionary! {
            "Fields" => vec![text_id.into(), check_id.into(), drop_id.into()],
        });
        let leaf_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![leaf_id.into()],
                "Count" => 1,
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
            "AcroForm" => acro_id,
        });
        doc.trailer.set("Root", catalog_id);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("save form pdf");
        bytes
    }

    #[gpui::test]
    fn pdf_form_panel_edits_and_saves(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let pdf_path = dir.path().join("form.pdf");
        std::fs::write(&pdf_path, pdf_form_sample_bytes()).unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let view = cx
            .update_window(any, |_, window, cx| {
                shell.update(cx, |this, cx| this.open_tool("pdf_editor", window, cx));
                window.draw(cx).clear(cx);
                let view = shell.read(cx).tool_view().expect("tool view").clone();
                view.update(cx, |this, cx| {
                    let pdf = this.pdf_mut().expect("pdf view");
                    pdf.test_load_path(&pdf_path, window, cx);
                    assert_eq!(pdf.test_form_count(), 3, "应解析出三个表单域");
                });
                window.draw(cx).clear(cx);
                assert!(window.try_find("pdf-form-row-name").is_some(), "文本域行");
                assert!(window.try_find("pdf-form-row-agree").is_some(), "复选行");
                assert!(window.try_find("pdf-form-row-city").is_some(), "下拉行");
                view
            })
            .expect("window update");

        let _ = cx.update_window(any, |_, window, cx| {
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                pdf.test_set_form_text("name", "Bob", window, cx);
                pdf.test_set_form_check("agree", false);
                pdf.test_save_sync(window, cx);
            });
        });

        let bytes = std::fs::read(&pdf_path).expect("saved form pdf");
        let fields = crate::logic::pdf_form::extract_fields(&bytes).expect("re-extract fields");
        let by_name = |name: &str| fields.iter().find(|field| field.name == name).expect(name);
        assert_eq!(by_name("name").value, "Bob");
        assert_eq!(by_name("agree").checked, Some(false));
        assert_eq!(by_name("city").value, "Paris");

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("pdf-form-row-name").is_some(),
                "保存后应重建表单面板"
            );
        });
    }

    /// 两表 xlsx 样本：Sheet1 可编辑，Sheet2 用于验证导出保留其它表。
    /// `truncated` 生成超过解析上限的大表，用于验证只读分支。
    fn office_xlsx_sample_bytes(truncated: bool) -> Vec<u8> {
        use crate::logic::office::{SheetData, Workbook};
        use crate::logic::office_export;

        let row_count = if truncated { 2100 } else { 2 };
        let mut rows = vec![vec!["Name".to_string(), "Value".to_string()]];
        for index in 1..row_count {
            rows.push(vec![format!("A{index}"), index.to_string()]);
        }
        let workbook = Workbook {
            sheets: vec![
                SheetData {
                    name: "Data".to_string(),
                    total_rows: rows.len(),
                    total_cols: 2,
                    rows,
                    truncated: false,
                },
                SheetData {
                    name: "Other".to_string(),
                    rows: vec![vec!["keep".to_string()]],
                    total_rows: 1,
                    total_cols: 1,
                    truncated: false,
                },
            ],
            truncated: false,
        };
        office_export::workbook_to_xlsx(&workbook).expect("build xlsx sample")
    }

    #[gpui::test]
    #[allow(clippy::too_many_lines)] // 一个用例覆盖点击、输入、回车与导出全链路
    fn office_xlsx_cell_edit_and_export(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample.xlsx");
        std::fs::write(&path, office_xlsx_sample_bytes(false)).unwrap();
        let original = std::fs::read(&path).unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("office_editor", window, cx));
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("tool view").clone();
            view.update(cx, |this, cx| {
                this.office_mut()
                    .expect("office view")
                    .test_load_path(&path, cx);
            });
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("office-cell-1-1").is_some(),
                "单元格 testid"
            );
            view
        });

        let cell = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("office-cell-1-1")
                .expect("cell")
                .bounds()
                .center()
        });
        visual.simulate_click(cell, gpui::Modifiers::default());
        visual.run_until_parked();

        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("office-cell-editor").is_some(),
                "点击单元格应出现内联输入框"
            );
            let editor = window
                .try_find("office-cell-editor")
                .expect("cell editor")
                .bounds();
            assert!(
                editor.size.height.as_f32() <= 30.0,
                "内联输入框不得撑高 24px 数据行: {editor:?}"
            );
            assert!(
                editor.size.width.as_f32() >= 80.0,
                "内联输入框应铺满单元格: {editor:?}"
            );
            view.update(cx, |this, _| {
                let office = this.office_mut().expect("office view");
                assert_eq!(office.test_editing_cell(), Some((1, 1)));
            });
        });

        visual.simulate_keystrokes("ctrl-a");
        visual.simulate_input("9");
        visual.run_until_parked();
        let value = visual.update(|_, cx| {
            view.update(cx, |this, _| {
                this.office_mut()
                    .expect("office view")
                    .test_cell_value(1, 1)
            })
        });
        assert_eq!(value.as_deref(), Some("9"), "单元格应即时写入编辑矩阵");

        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        let editing = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("office-cell-editor").is_none(),
                "回车结束编辑"
            );
            view.update(cx, |this, _| {
                this.office_mut().expect("office view").test_editing_cell()
            })
        });
        assert!(editing.is_none(), "editing={editing:?}");

        let exported = dir.path().join("exported.xlsx");
        visual.update(|_, cx| {
            view.update(cx, |this, _| {
                this.office_mut()
                    .expect("office view")
                    .test_export_xlsx_to(&exported);
            });
        });
        assert_eq!(
            std::fs::read(&path).unwrap(),
            original,
            "导出不得改写原文件"
        );
        let bytes = std::fs::read(&exported).unwrap();
        let crate::logic::office::OfficeDoc::Sheet(roundtrip) =
            crate::logic::office::load_office(&bytes, "xlsx").expect("reload exported xlsx")
        else {
            panic!("xlsx should parse as a workbook");
        };
        assert_eq!(roundtrip.sheets[0].rows[1][1], "9", "编辑值应写入导出文件");
        assert_eq!(roundtrip.sheets[1].rows[0][0], "keep", "其它工作表保留");
    }

    /// 单页 docx 样本：标题样式、粗体有色 run、跨列底纹表格、嵌入式 PNG。
    fn office_docx_layout_sample_bytes() -> Vec<u8> {
        use std::io::{Cursor, Write as _};

        let mut png = Cursor::new(Vec::new());
        let image = image::RgbaImage::from_pixel(4, 4, image::Rgba([200, 40, 40, 255]));
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut png, image::ImageFormat::Png)
            .expect("encode png");
        let png = png.into_inner();
        let styles = r#"<?xml version="1.0"?>
<w:styles xmlns:w="w">
  <w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults>
  <w:style w:type="paragraph" w:styleId="Heading1">
    <w:name w:val="heading 1"/>
    <w:rPr><w:b/><w:color w:val="1F4E79"/><w:sz w:val="32"/></w:rPr>
  </w:style>
</w:styles>"#;
        let rels = r#"<?xml version="1.0"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId5" Type="image" Target="media/pic.png"/>
</Relationships>"#;
        let document = r#"<?xml version="1.0"?>
<w:document xmlns:w="w" xmlns:r="r" xmlns:wp="wp" xmlns:a="a">
  <w:body>
    <w:p><w:pPr><w:pStyle w:val="Heading1"/><w:jc w:val="center"/></w:pPr><w:r><w:t>标题</w:t></w:r></w:p>
    <w:p><w:pPr><w:ind w:left="360"/><w:spacing w:before="120" w:after="60"/></w:pPr>
      <w:r><w:rPr><w:b/><w:sz w:val="28"/><w:color w:val="C00000"/></w:rPr><w:t>粗体</w:t></w:r>
      <w:r><w:t xml:space="preserve"> 普通</w:t></w:r>
    </w:p>
    <w:p><w:pPr><w:jc w:val="right"/></w:pPr><w:r><w:drawing><wp:extent cx="1270000" cy="635000"/><wp:docPr descr="示意图"/><a:blip r:embed="rId5"/></w:drawing></w:r></w:p>
    <w:tbl><w:tr>
      <w:tc><w:tcPr><w:gridSpan w:val="2"/><w:shd w:fill="DDEBF7"/></w:tcPr><w:p><w:r><w:t>A</w:t></w:r></w:p></w:tc>
      <w:tc><w:p><w:r><w:t>B</w:t></w:r></w:p></w:tc>
    </w:tr></w:tbl>
  </w:body>
</w:document>"#;
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, content) in [
            ("word/document.xml", document.as_bytes()),
            ("word/styles.xml", styles.as_bytes()),
            ("word/_rels/document.xml.rels", rels.as_bytes()),
            ("word/media/pic.png", png.as_slice()),
        ] {
            writer.start_file(name, options).expect("start zip entry");
            writer.write_all(content).expect("write zip entry");
        }
        writer.finish().expect("finish zip").into_inner()
    }

    #[gpui::test]
    fn office_word_layout_renders_headings_tables_and_images(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("layout.docx");
        std::fs::write(&path, office_docx_layout_sample_bytes()).unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_tool("office_editor", window, cx));
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("tool view").clone();
            view.update(cx, |this, cx| {
                this.office_mut()
                    .expect("office view")
                    .test_load_path(&path, cx);
            });
            window.draw(cx).clear(cx);
            let page = window
                .try_find("office-word-layout-page")
                .expect("Word 版式页");
            assert_eq!(page.role(), Some(gpui::Role::Document));
            let heading = window.try_find("office-word-heading-0").expect("标题块");
            assert_eq!(heading.role(), Some(gpui::Role::Heading));
            assert!(
                window.try_find("office-word-image-img-0").is_some(),
                "嵌入图片应渲染"
            );
            let spanned = window
                .try_find("office-word-cell-0-0")
                .expect("跨列单元格")
                .bounds();
            let plain = window
                .try_find("office-word-cell-0-1")
                .expect("普通单元格")
                .bounds();
            assert!(
                spanned.size.width.as_f32() > plain.size.width.as_f32() * 1.4,
                "gridSpan=2 的单元格应展宽: {spanned:?} vs {plain:?}"
            );
        });
    }

    /// 3 行 xlsx 样本：A1:A3 纵向合并，B 列保持独立行。
    fn office_xlsx_merged_sample_bytes() -> Vec<u8> {
        use std::io::{Cursor, Write as _};
        let content_types = r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#;
        let root_rels = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;
        let workbook = r#"<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
        let rels = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#;
        let sheet = r#"<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Span</t></is></c><c r="B1"><v>1</v></c></row><row r="2"><c r="B2"><v>2</v></c></row><row r="3"><c r="B3"><v>3</v></c></row></sheetData><mergeCells count="1"><mergeCell ref="A1:A3"/></mergeCells></worksheet>"#;
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        writer
            .start_file("[Content_Types].xml", options)
            .expect("start");
        writer.write_all(content_types.as_bytes()).expect("write");
        for (name, content) in [
            ("_rels/.rels", root_rels),
            ("xl/workbook.xml", workbook),
            ("xl/_rels/workbook.xml.rels", rels),
            ("xl/worksheets/sheet1.xml", sheet),
        ] {
            writer.start_file(name, options).expect("start zip entry");
            writer
                .write_all(content.as_bytes())
                .expect("write zip entry");
        }
        writer.finish().expect("finish zip").into_inner()
    }

    #[gpui::test]
    fn office_xlsx_vertical_merge_draws_as_one_tall_cell(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("merged.xlsx");
        std::fs::write(&path, office_xlsx_merged_sample_bytes()).unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_tool("office_editor", window, cx));
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("tool view").clone();
            view.update(cx, |this, cx| {
                this.office_mut()
                    .expect("office view")
                    .test_load_path(&path, cx);
            });
            window.draw(cx).clear(cx);
            let merged = window
                .try_find("office-cell-0-0")
                .expect("merge anchor cell")
                .bounds();
            let normal = window
                .try_find("office-cell-1-1")
                .expect("regular cell")
                .bounds();
            assert!(
                merged.size.height.as_f32() >= normal.size.height.as_f32() * 2.5,
                "跨行合并应绘制为整块高度: merged={merged:?} normal={normal:?}"
            );
            assert!(
                window.try_find("office-cell-1-0").is_none(),
                "被跨行合并覆盖的单元格不应重复绘制"
            );
        });
    }

    /// 单页 pptx 样本：文本 + 一张 4×4 PNG 图片。
    fn office_pptx_image_sample_bytes() -> Vec<u8> {
        use std::io::{Cursor, Write as _};

        let mut png = Cursor::new(Vec::new());
        let image = image::RgbaImage::from_pixel(4, 4, image::Rgba([40, 120, 200, 255]));
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut png, image::ImageFormat::Png)
            .expect("encode png");
        let png = png.into_inner();
        let slide = r#"<?xml version="1.0"?>
<p:sld xmlns:a="a" xmlns:p="p" xmlns:r="r">
  <a:t>图片页</a:t><a:t>说明文字</a:t>
  <p:pic><p:nvPicPr><p:cNvPr descr="示意图"/></p:nvPicPr><a:blip r:embed="rId2"/></p:pic>
</p:sld>"#;
        let rels = r#"<?xml version="1.0"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId2" Type="image" Target="../media/pic.png"/>
</Relationships>"#;
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, content) in [
            ("ppt/slides/slide1.xml", slide.as_bytes()),
            ("ppt/slides/_rels/slide1.xml.rels", rels.as_bytes()),
            ("ppt/media/pic.png", png.as_slice()),
        ] {
            writer.start_file(name, options).expect("start zip entry");
            writer.write_all(content).expect("write zip entry");
        }
        writer.finish().expect("finish zip").into_inner()
    }

    #[gpui::test]
    fn office_pptx_renders_slide_images(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("slides.pptx");
        std::fs::write(&path, office_pptx_image_sample_bytes()).unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_tool("office_editor", window, cx));
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("tool view").clone();
            view.update(cx, |this, cx| {
                this.office_mut()
                    .expect("office view")
                    .test_load_path(&path, cx);
            });
            window.draw(cx).clear(cx);
            let image = window
                .try_find("office-slide-image-0")
                .expect("幻灯片图片应渲染");
            assert_eq!(image.role(), Some(gpui::Role::Image));
        });
    }

    #[gpui::test]
    fn office_xlsx_truncated_sheet_stays_readonly(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("large.xlsx");
        std::fs::write(&path, office_xlsx_sample_bytes(true)).unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("office_editor", window, cx));
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("tool view").clone();
            view.update(cx, |this, cx| {
                this.office_mut()
                    .expect("office view")
                    .test_load_path(&path, cx);
            });
            window.draw(cx).clear(cx);
            view
        });
        let cell = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("office-cell-1-1")
                .expect("cell")
                .bounds()
                .center()
        });
        visual.simulate_click(cell, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("office-cell-editor").is_none(),
                "截断表格不得进入编辑"
            );
            view.update(cx, |this, _| {
                assert!(
                    this.office_mut()
                        .expect("office view")
                        .test_editing_cell()
                        .is_none()
                );
            });
        });
    }

    #[gpui::test]
    #[allow(clippy::too_many_lines)] // 一个用例覆盖多标签主路径
    fn pdf_tabs_reuse_switch_preserve_edits_and_close_confirm(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let alpha = dir.path().join("alpha.pdf");
        let beta = dir.path().join("beta.pdf");
        std::fs::write(&alpha, pdf_sample_bytes("Alpha")).unwrap();
        std::fs::write(&beta, pdf_sample_bytes("Beta")).unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("pdf_editor", window, cx));
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("tool view").clone();
            view.update(cx, |this, cx| {
                this.pdf_mut()
                    .expect("pdf view")
                    .test_open_path(&alpha, window, cx);
            });
            window.draw(cx).clear(cx);
            assert!(window.try_find("pdf-doc-tabs").is_some(), "标签栏");
            assert!(window.try_find("pdf-doc-tab-0").is_some(), "首个标签");
            view
        });

        // 在第一个文档放一条标注，制造未保存修改。
        visual.update(|window, cx| {
            view.update(cx, |this, cx| {
                this.pdf_mut()
                    .expect("pdf view")
                    .test_arm_text("NoteA", window, cx);
            });
            window.draw(cx).clear(cx);
        });
        let center = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("pdf-preview")
                .expect("preview")
                .bounds()
                .center()
        });
        visual.simulate_click(center, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|_, cx| {
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                assert_eq!(pdf.test_tabs().len(), 1);
                assert_eq!(pdf.test_active_tab(), Some(0));
                assert!(pdf.test_page_text(cx).contains("Alpha"));
                assert_eq!(pdf.test_overlay_count(), 1);
                assert!(pdf.test_active_dirty(cx));
            });
        });

        // 打开第二份 PDF：新增标签并激活，各自保留文档内容。
        visual.update(|window, cx| {
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                pdf.test_open_path(&beta, window, cx);
                assert_eq!(pdf.test_tabs().len(), 2);
                assert_eq!(pdf.test_active_tab(), Some(1));
                assert!(pdf.test_page_text(cx).contains("Beta"));
                assert!(!pdf.test_active_dirty(cx));
            });
            window.draw(cx).clear(cx);
        });

        // 点击标签切回第一个：标注与文档内容都保留。
        let tab0 = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("pdf-doc-tab-0")
                .expect("tab 0")
                .bounds()
                .center()
        });
        visual.simulate_click(tab0, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                assert_eq!(pdf.test_active_tab(), Some(0));
                assert!(pdf.test_page_text(cx).contains("Alpha"));
                assert_eq!(pdf.test_overlay_count(), 1, "切回后标注仍在");
                assert!(pdf.test_active_dirty(cx));
            });
        });

        // 同路径重开：复用标签并刷新字节，不重复开、编辑态重置。
        visual.update(|window, cx| {
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                pdf.test_open_path(&alpha, window, cx);
                assert_eq!(pdf.test_tabs().len(), 2, "同路径复用");
                assert_eq!(pdf.test_active_tab(), Some(0));
                assert_eq!(pdf.test_overlay_count(), 0, "刷新后清空未保存标注");
                assert!(!pdf.test_active_dirty(cx));
            });
            window.draw(cx).clear(cx);
        });

        // 再放一条标注，点关闭：脏标签弹出确认条。
        visual.update(|window, cx| {
            view.update(cx, |this, cx| {
                this.pdf_mut()
                    .expect("pdf view")
                    .test_arm_text("CloseMe", window, cx);
            });
            window.draw(cx).clear(cx);
        });
        let center = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("pdf-preview")
                .expect("preview")
                .bounds()
                .center()
        });
        visual.simulate_click(center, gpui::Modifiers::default());
        visual.run_until_parked();
        let close0 = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("pdf-doc-tab-close-0")
                .expect("close 0")
                .bounds()
                .center()
        });
        visual.simulate_click(close0, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("pdf-doc-close-dialog").is_some(),
                "脏标签关闭必须弹出确认"
            );
        });

        // 取消：确认条关闭，标签仍在。
        let cancel = visual.update(|window, _cx| {
            window
                .try_find("pdf-doc-close-dialog-cancel")
                .expect("cancel")
                .bounds()
                .center()
        });
        visual.simulate_click(cancel, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.try_find("pdf-doc-close-dialog").is_none());
            view.update(cx, |this, _| {
                assert_eq!(this.pdf_mut().expect("pdf view").test_tabs().len(), 2);
            });
        });

        // 再次关闭并「不保存关闭」：移除当前标签，激活相邻标签。
        let close0 = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("pdf-doc-tab-close-0")
                .expect("close 0")
                .bounds()
                .center()
        });
        visual.simulate_click(close0, gpui::Modifiers::default());
        visual.run_until_parked();
        let discard = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("pdf-doc-close-dialog-discard")
                .expect("discard")
                .bounds()
                .center()
        });
        visual.simulate_click(discard, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                assert_eq!(pdf.test_tabs().len(), 1);
                assert_eq!(pdf.test_active_tab(), Some(0));
                assert!(pdf.test_page_text(cx).contains("Beta"), "激活相邻标签");
            });
        });

        // 干净标签直接关闭，不留确认条；标签栏仍保留打开入口。
        let close0 = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("pdf-doc-tab-close-0")
                .expect("close 0")
                .bounds()
                .center()
        });
        visual.simulate_click(close0, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.try_find("pdf-doc-close-dialog").is_none());
            assert!(window.try_find("pdf-doc-tabs").is_some());
            view.update(cx, |this, _| {
                let pdf = this.pdf_mut().expect("pdf view");
                assert_eq!(pdf.test_tabs().len(), 0);
                assert_eq!(pdf.test_active_tab(), None);
            });
        });
    }

    #[gpui::test]
    #[allow(clippy::too_many_lines)] // 保存并关闭 + 提取 + 合并全链路
    fn pdf_dirty_close_save_and_extract_merge_open_tabs(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let alpha = dir.path().join("alpha.pdf");
        let beta = dir.path().join("beta.pdf");
        std::fs::write(&alpha, pdf_sample_bytes("Alpha")).unwrap();
        std::fs::write(&beta, pdf_sample_bytes("Beta")).unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("pdf_editor", window, cx));
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("tool view").clone();
            view.update(cx, |this, cx| {
                this.pdf_mut()
                    .expect("pdf view")
                    .test_open_path(&alpha, window, cx);
                this.pdf_mut()
                    .expect("pdf view")
                    .test_arm_text("SaveClose", window, cx);
            });
            window.draw(cx).clear(cx);
            view
        });
        let center = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("pdf-preview")
                .expect("preview")
                .bounds()
                .center()
        });
        visual.simulate_click(center, gpui::Modifiers::default());
        visual.run_until_parked();
        let close0 = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("pdf-doc-tab-close-0")
                .expect("close 0")
                .bounds()
                .center()
        });
        visual.simulate_click(close0, gpui::Modifiers::default());
        visual.run_until_parked();
        let save = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("pdf-doc-close-dialog-save")
                .expect("save and close")
                .bounds()
                .center()
        });
        visual.simulate_click(save, gpui::Modifiers::default());
        // 保存在后台线程执行：按 Tab 关闭状态轮询，避免慢机器上断言抢在写盘完成前。
        for _ in 0..200 {
            visual.run_until_parked();
            let save_finished = visual.update(|_, cx| {
                view.update(cx, |this, _| {
                    this.pdf_mut().is_some_and(|pdf| pdf.test_tabs().is_empty())
                })
            });
            if save_finished {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            view.update(cx, |this, _| {
                let pdf = this.pdf_mut().expect("pdf view");
                assert_eq!(pdf.test_tabs().len(), 0, "保存成功后关闭标签");
                assert_eq!(pdf.test_active_tab(), None);
            });
        });
        let saved = std::fs::read(&alpha).expect("saved pdf");
        assert!(
            saved.windows(10).any(|window| window == b"/QraftHelv"),
            "保存并关闭应把标注写入 PDF 数据流"
        );
        assert!(
            crate::logic::pdf::load_pdf(&saved).expect("reload").pages[0]
                .as_ref()
                .expect("page text")
                .contains("SaveClose")
        );

        // 重新打开两份文档；提取产物是新标签，合并在标签栏触发。
        visual.update(|window, cx| {
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                pdf.test_open_path(&alpha, window, cx);
                pdf.test_open_path(&beta, window, cx);
            });
            window.draw(cx).clear(cx);
        });
        visual.update(|window, cx| {
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                pdf.test_extract(window, cx);
            });
        });
        for _ in 0..200 {
            visual.run_until_parked();
            let ready = visual.update(|_, cx| {
                view.update(cx, |this, _| {
                    this.pdf_mut().is_some_and(|pdf| pdf.test_tabs().len() == 3)
                })
            });
            if ready {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                assert_eq!(pdf.test_tabs().len(), 3, "提取产物进入新标签");
                assert_eq!(pdf.test_active_tab(), Some(2));
                let tabs = pdf.test_tabs();
                assert_eq!(tabs[2].0, "beta-1.pdf");
                assert!(!tabs[2].1, "提取产物是无路径内存文档");
                assert_eq!(pdf.test_active_page_count(), 1);
                assert!(pdf.test_page_text(cx).contains("Beta"));
            });
        });
        let merge_button = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("pdf-merge-all")
                .expect("merge all")
                .bounds()
                .center()
        });
        visual.simulate_click(merge_button, gpui::Modifiers::default());
        for _ in 0..200 {
            visual.run_until_parked();
            let ready = visual.update(|_, cx| {
                view.update(cx, |this, _| {
                    this.pdf_mut().is_some_and(|pdf| pdf.test_tabs().len() == 4)
                })
            });
            if ready {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                assert_eq!(pdf.test_tabs().len(), 4, "合并产物进入新标签");
                assert_eq!(pdf.test_active_tab(), Some(3));
                let tabs = pdf.test_tabs();
                assert_eq!(tabs[3].0, "merged.pdf");
                assert!(!tabs[3].1);
                assert_eq!(pdf.test_active_page_count(), 3);
                assert!(pdf.test_page_text(cx).contains("Alpha"), "按 Tab 顺序合并");
            });
        });
    }

    #[gpui::test]
    #[allow(clippy::too_many_lines)] // 一个用例覆盖 Office 多标签主路径
    fn office_tabs_reuse_switch_preserve_edits_and_close_neighbor(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("sample.xlsx");
        let second = dir.path().join("other.xlsx");
        std::fs::write(&first, office_xlsx_sample_bytes(false)).unwrap();
        std::fs::write(&second, office_xlsx_sample_bytes(false)).unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("office_editor", window, cx));
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("tool view").clone();
            view.update(cx, |this, cx| {
                this.office_mut()
                    .expect("office view")
                    .test_load_path(&first, cx);
            });
            window.draw(cx).clear(cx);
            assert!(window.try_find("office-doc-tabs").is_some());
            assert!(window.try_find("office-doc-tab-0").is_some());
            view
        });

        // 第一个文档改单元格 B2 -> 9。
        let cell = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("office-cell-1-1")
                .expect("cell")
                .bounds()
                .center()
        });
        visual.simulate_click(cell, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.simulate_keystrokes("ctrl-a");
        visual.simulate_input("9");
        visual.run_until_parked();
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        visual.update(|_, cx| {
            view.update(cx, |this, _| {
                let office = this.office_mut().expect("office view");
                assert_eq!(office.test_cell_value(1, 1).as_deref(), Some("9"));
                assert_eq!(office.test_tabs().len(), 1);
            });
        });

        // 打开第二份：新增并激活；第一个标签的编辑矩阵仍保留。
        visual.update(|window, cx| {
            view.update(cx, |this, cx| {
                let office = this.office_mut().expect("office view");
                office.test_load_path(&second, cx);
                assert_eq!(office.test_tabs().len(), 2);
                assert_eq!(office.test_active_tab(), Some(1));
                assert_eq!(office.test_cell_value(1, 1).as_deref(), Some("1"));
            });
            window.draw(cx).clear(cx);
        });

        // 点击第一个标签切回：编辑值 9 仍在。
        let tab0 = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("office-doc-tab-0")
                .expect("tab 0")
                .bounds()
                .center()
        });
        visual.simulate_click(tab0, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            view.update(cx, |this, _| {
                let office = this.office_mut().expect("office view");
                assert_eq!(office.test_active_tab(), Some(0));
                assert_eq!(office.test_cell_value(1, 1).as_deref(), Some("9"));
            });
        });

        // 同路径重开：复用并刷新字节（编辑态重置），不新增标签。
        visual.update(|window, cx| {
            view.update(cx, |this, cx| {
                let office = this.office_mut().expect("office view");
                office.test_load_path(&first, cx);
                assert_eq!(office.test_tabs().len(), 2);
                assert_eq!(office.test_active_tab(), Some(0));
                assert_eq!(office.test_cell_value(1, 1).as_deref(), Some("1"));
            });
            window.draw(cx).clear(cx);
        });

        // 关闭第一个标签：激活相邻标签。
        let close0 = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("office-doc-tab-close-0")
                .expect("close 0")
                .bounds()
                .center()
        });
        visual.simulate_click(close0, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            view.update(cx, |this, _| {
                let office = this.office_mut().expect("office view");
                assert_eq!(office.test_tabs(), vec!["other.xlsx".to_string()]);
                assert_eq!(office.test_active_tab(), Some(0));
                assert_eq!(office.test_cell_value(1, 1).as_deref(), Some("1"));
            });
        });

        // 关闭最后一个标签：空态，标签栏保留。
        let close0 = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("office-doc-tab-close-0")
                .expect("close 0")
                .bounds()
                .center()
        });
        visual.simulate_click(close0, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.try_find("office-doc-tabs").is_some());
            view.update(cx, |this, _| {
                let office = this.office_mut().expect("office view");
                assert_eq!(office.test_tabs(), Vec::<String>::new());
                assert_eq!(office.test_active_tab(), None);
            });
        });
    }

    #[gpui::test]
    #[allow(clippy::too_many_lines)] // 键盘切换 + 中键关闭 + 脏关闭确认全链路
    fn pdf_tab_keyboard_activation_and_middle_click_close(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let alpha = dir.path().join("alpha.pdf");
        let beta = dir.path().join("beta.pdf");
        std::fs::write(&alpha, pdf_sample_bytes("Alpha")).unwrap();
        std::fs::write(&beta, pdf_sample_bytes("Beta")).unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("pdf_editor", window, cx));
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("tool view").clone();
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                pdf.test_open_path(&alpha, window, cx);
                pdf.test_open_path(&beta, window, cx);
                pdf.test_focus_tab(0, window, cx);
            });
            window.draw(cx).clear(cx);
            view
        });

        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        visual.update(|_, cx| {
            view.update(cx, |this, _| {
                assert_eq!(
                    this.pdf_mut().expect("pdf view").test_active_tab(),
                    Some(0),
                    "Enter 激活聚焦标签"
                );
            });
        });
        visual.update(|window, cx| {
            view.update(cx, |this, cx| {
                this.pdf_mut()
                    .expect("pdf view")
                    .test_focus_tab(1, window, cx);
            });
        });
        visual.simulate_keystrokes("space");
        visual.run_until_parked();
        visual.update(|_, cx| {
            view.update(cx, |this, _| {
                assert_eq!(
                    this.pdf_mut().expect("pdf view").test_active_tab(),
                    Some(1),
                    "Space 激活聚焦标签"
                );
            });
        });

        // 中键关闭干净的标签（tab 0 = alpha），激活相邻的 beta。
        let tab0 = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("pdf-doc-tab-0")
                .expect("tab 0")
                .bounds()
                .center()
        });
        visual.simulate_mouse_down(tab0, gpui::MouseButton::Middle, gpui::Modifiers::default());
        visual.simulate_mouse_up(tab0, gpui::MouseButton::Middle, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                assert_eq!(pdf.test_tabs().len(), 1);
                assert_eq!(pdf.test_active_tab(), Some(0));
                assert!(pdf.test_page_text(cx).contains("Beta"));
            });
        });

        // 脏标签中键关闭 -> 弹确认条（不直接丢弃）。
        visual.update(|window, cx| {
            view.update(cx, |this, cx| {
                this.pdf_mut()
                    .expect("pdf view")
                    .test_arm_text("MidNote", window, cx);
            });
            window.draw(cx).clear(cx);
        });
        let center = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("pdf-preview")
                .expect("preview")
                .bounds()
                .center()
        });
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                let (text_mode, pending, status) = pdf.test_ready(cx);
                assert!(text_mode, "应处于文本标注模式");
                assert_eq!(pending, "MidNote");
                assert!(status.is_none(), "status={status:?}");
                assert!(
                    pdf.test_preview_bounds()
                        .is_some_and(|(_, _, w, h)| w > 1.0 && h > 1.0),
                    "预览必须有非零 bounds"
                );
                let element = window.try_find("pdf-preview").expect("preview").bounds();
                let (x, y, w, h) = pdf.test_preview_bounds().expect("bounds");
                assert!(
                    (element.origin.x.as_f32() - x).abs() <= 1.5
                        && (element.origin.y.as_f32() - y).abs() <= 1.5
                        && (element.size.width.as_f32() - w).abs() <= 2.5
                        && (element.size.height.as_f32() - h).abs() <= 2.5,
                    "canvas bounds=({x},{y},{w},{h}) element={element:?}"
                );
            });
        });
        visual.simulate_click(center, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|_, cx| {
            view.update(cx, |this, _| {
                let pdf = this.pdf_mut().expect("pdf view");
                assert_eq!(
                    pdf.test_overlay_count(),
                    1,
                    "中键关闭前应有未保存标注（clicks={}）",
                    pdf.test_clicks()
                );
            });
        });
        let tab0 = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("pdf-doc-tab-0")
                .expect("tab 0")
                .bounds()
                .center()
        });
        visual.simulate_mouse_down(tab0, gpui::MouseButton::Middle, gpui::Modifiers::default());
        visual.simulate_mouse_up(tab0, gpui::MouseButton::Middle, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("pdf-doc-close-dialog").is_some(),
                "脏标签中键关闭也要确认"
            );
            view.update(cx, |this, _| {
                assert_eq!(this.pdf_mut().expect("pdf view").test_tabs().len(), 1);
            });
        });
    }

    #[gpui::test]
    fn pdf_close_button_keyboard_activation(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let alpha = dir.path().join("alpha.pdf");
        let beta = dir.path().join("beta.pdf");
        std::fs::write(&alpha, pdf_sample_bytes("Alpha")).unwrap();
        std::fs::write(&beta, pdf_sample_bytes("Beta")).unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("pdf_editor", window, cx));
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("tool view").clone();
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                pdf.test_open_path(&alpha, window, cx);
                pdf.test_open_path(&beta, window, cx);
                pdf.test_focus_tab_close(0, window, cx);
            });
            window.draw(cx).clear(cx);
            view
        });

        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                assert_eq!(pdf.test_tabs().len(), 1, "Enter 应触发关闭按钮");
                assert_eq!(pdf.test_active_tab(), Some(0));
                assert!(pdf.test_page_text(cx).contains("Beta"));
            });
        });
    }

    #[gpui::test]
    fn office_tab_keyboard_activation(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("sample.xlsx");
        let second = dir.path().join("other.xlsx");
        std::fs::write(&first, office_xlsx_sample_bytes(false)).unwrap();
        std::fs::write(&second, office_xlsx_sample_bytes(false)).unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("office_editor", window, cx));
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("tool view").clone();
            view.update(cx, |this, cx| {
                let office = this.office_mut().expect("office view");
                office.test_load_path(&first, cx);
                office.test_load_path(&second, cx);
                office.test_focus_tab(0, window, cx);
            });
            window.draw(cx).clear(cx);
            view
        });
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        visual.update(|_, cx| {
            view.update(cx, |this, _| {
                assert_eq!(
                    this.office_mut().expect("office view").test_active_tab(),
                    Some(0),
                    "Enter 激活聚焦标签"
                );
            });
        });
        visual.update(|window, cx| {
            view.update(cx, |this, cx| {
                this.office_mut()
                    .expect("office view")
                    .test_focus_tab(1, window, cx);
            });
        });
        visual.simulate_keystrokes("space");
        visual.run_until_parked();
        visual.update(|_, cx| {
            view.update(cx, |this, _| {
                assert_eq!(
                    this.office_mut().expect("office view").test_active_tab(),
                    Some(1),
                    "Space 激活聚焦标签"
                );
            });
        });
    }

    #[gpui::test]
    fn pdf_tab_bar_auto_scrolls_active_tab(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let mut paths = Vec::new();
        for index in 0..12 {
            let path = dir.path().join(format!("doc-{index:02}.pdf"));
            std::fs::write(&path, pdf_sample_bytes(&format!("Doc {index}"))).unwrap();
            paths.push(path);
        }
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("pdf_editor", window, cx));
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("tool view").clone();
            view.update(cx, |this, cx| {
                let pdf = this.pdf_mut().expect("pdf view");
                for path in &paths {
                    pdf.test_open_path(path, window, cx);
                }
            });
            window.draw(cx).clear(cx);
            view
        });
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            view.update(cx, |this, _| {
                let pdf = this.pdf_mut().expect("pdf view");
                assert_eq!(pdf.test_tabs().len(), 12);
                assert_eq!(pdf.test_active_tab(), Some(11));
                let x = pdf.test_tabs_scroll_x();
                assert!(x < -50.0, "新激活的末尾标签应滚入视野，offset x={x}");
            });
        });

        visual.update(|window, cx| {
            view.update(cx, |this, cx| {
                this.pdf_mut()
                    .expect("pdf view")
                    .test_focus_tab(0, window, cx);
            });
        });
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            view.update(cx, |this, _| {
                let pdf = this.pdf_mut().expect("pdf view");
                assert_eq!(pdf.test_active_tab(), Some(0));
                let x = pdf.test_tabs_scroll_x();
                assert!(x > -5.0, "切回首个标签后应滚回左端，offset x={x}");
            });
        });
    }

    #[gpui::test]
    fn office_tab_bar_auto_scrolls_active_tab(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let bytes = office_xlsx_sample_bytes(false);
        let mut paths = Vec::new();
        for index in 0..12 {
            let path = dir.path().join(format!("book-{index:02}.xlsx"));
            std::fs::write(&path, &bytes).unwrap();
            paths.push(path);
        }
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        let view = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("office_editor", window, cx));
            window.draw(cx).clear(cx);
            let view = shell.read(cx).tool_view().expect("tool view").clone();
            view.update(cx, |this, cx| {
                let office = this.office_mut().expect("office view");
                for path in &paths {
                    office.test_load_path(path, cx);
                }
            });
            window.draw(cx).clear(cx);
            view
        });
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            view.update(cx, |this, _| {
                let office = this.office_mut().expect("office view");
                assert_eq!(office.test_tabs().len(), 12);
                assert_eq!(office.test_active_tab(), Some(11));
                let x = office.test_tabs_scroll_x();
                assert!(x < -50.0, "新激活的末尾标签应滚入视野，offset x={x}");
            });
        });

        visual.update(|window, cx| {
            view.update(cx, |this, cx| {
                this.office_mut()
                    .expect("office view")
                    .test_focus_tab(0, window, cx);
            });
        });
        visual.simulate_keystrokes("space");
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            view.update(cx, |this, _| {
                let office = this.office_mut().expect("office view");
                assert_eq!(office.test_active_tab(), Some(0));
                let x = office.test_tabs_scroll_x();
                assert!(x > -5.0, "切回首个标签后应滚回左端，offset x={x}");
            });
        });
    }

    #[gpui::test]
    fn sidebar_favorite_and_category_rows_have_unique_a11y_nodes(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("prefs.json"),
            r#"{"version":1,"favorites":["base64_codec"],"expandedCategories":["encoder"]}"#,
        )
        .unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);
        visual.simulate_accessibility_activation();
        visual.update(|window, cx| {
            // 同一工具同时出现在收藏区与展开的分类时，debug 版不得触发重复 a11y 节点断言。
            window.draw(cx).clear(cx);
            assert!(window.try_find("tool-favorite-base64_codec").is_some());
            assert!(window.try_find("tool-base64_codec").is_some());
        });
        drop(shell);
    }

    #[gpui::test]
    fn every_visible_tool_renders_with_unique_a11y_nodes(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);
        visual.simulate_accessibility_activation();
        for entry in crate::catalog::visible_tools() {
            visual.update(|window, cx| {
                shell.update(cx, |this, cx| this.open_tool(entry.id, window, cx));
                window.draw(cx).clear(cx);
            });
            visual.run_until_parked();
        }
        drop(shell);
    }

    #[gpui::test]
    fn welcome_recent_and_catalog_cards_have_unique_a11y_nodes(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("prefs.json"),
            r#"{"version":1,"favorites":["base64_codec"],"recents":["base64_codec","json_formatter"]}"#,
        )
        .unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);
        visual.simulate_accessibility_activation();
        visual.update(|window, cx| {
            // 修复前 debug 版会在此触发 Duplicate a11y node id 断言。
            window.draw(cx).clear(cx);
            assert!(window.try_find("tool-card-recent-base64_codec").is_some());
            assert!(window.try_find("tool-card-favorite-base64_codec").is_some());
            assert!(window.try_find("tool-card-base64_codec").is_some());
            assert!(window.try_find("tool-card-recent-json_formatter").is_some());
            assert!(window.try_find("tool-card-json_formatter").is_some());
        });
        drop(shell);
    }

    #[test]
    fn normalize_keeps_disabled_shortcuts_and_unlimited_history() {
        let mut config = qraft_runtime::store::config::UserConfig::default();
        config.general.max_history = 0;
        config.shortcuts.toggle_sidebar = String::new();
        let normalized = super::normalize_user_config(config);
        assert_eq!(normalized.general.max_history, 0);
        assert_eq!(normalized.shortcuts.toggle_sidebar, "");

        // 缺失的快捷键字段由 serde 默认补齐，显式空串保持禁用语义。
        let parsed: qraft_runtime::store::config::UserConfig =
            serde_json::from_str(r#"{"shortcuts":{"toggle_settings":""}}"#).unwrap();
        assert_eq!(parsed.shortcuts.toggle_settings, "");
        assert_eq!(parsed.shortcuts.toggle_sidebar, "Ctrl+B");
    }

    #[test]
    fn startup_language_prefers_shared_config() {
        use crate::i18n::Lang;
        assert_eq!(
            super::resolved_startup_language("zh-CN", "en-US"),
            Lang::EnUs
        );
        assert_eq!(super::resolved_startup_language("en-US", ""), Lang::EnUs);
        assert_eq!(
            super::resolved_startup_language("en-US", "zh-CN"),
            Lang::ZhCn
        );
    }

    #[test]
    fn mdx_files_route_to_markdown_editor() {
        assert_eq!(
            QraftShell::tool_id_for_path(std::path::Path::new("doc.mdx")),
            Some("markdown_editor")
        );
        assert_eq!(
            QraftShell::tool_id_for_path(std::path::Path::new("doc.pdf")),
            Some("pdf_editor")
        );
    }

    #[gpui::test]
    fn shortcut_recorder_cancels_with_escape_and_records_tab(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.open_overlay(Overlay::Settings, window, cx);
                this.settings_menu = SettingsMenu::Shortcuts;
                this.begin_shortcut_capture("toggle_sidebar", cx);
            });
            let focus = shell.read(cx).overlay_focus().clone();
            window.draw(cx).clear(cx);
            focus.focus(window, cx);
            window.draw(cx).clear(cx);
            assert!(focus.is_focused(window), "overlay focus must take");
            assert!(window.try_find("settings-panel").is_some());
        });

        cx.simulate_keystrokes(any, "escape");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).overlay(), Some(Overlay::Settings));
            assert_eq!(shell.read(cx).capturing_shortcut(), None);
            shell.update(cx, |this, cx| {
                this.begin_shortcut_capture("toggle_sidebar", cx);
            });
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).capturing_shortcut(), Some("toggle_sidebar"));
        });

        cx.simulate_keystrokes(any, "tab");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).overlay(), Some(Overlay::Settings));
            assert_eq!(shell.read(cx).shortcut_edit_value("toggle_sidebar"), "Tab");
            assert_eq!(shell.read(cx).capturing_shortcut(), None);
        });
    }

    #[gpui::test]
    fn disabling_smart_detection_removes_suggestion_bar(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.prefs.data_mut().smart_detection = true;
                this.clipboard = vec![crate::logic::clipboard_detect::Detection {
                    tool_id: "base64_codec",
                    reason: "chrome.detect.reason_hash",
                }];
                this.clipboard_text = "deadbeef".to_string();
                this.refresh_region(super::RegionKind::Content, cx);
            });
            window.draw(cx).clear(cx);
            assert!(window.try_find("clipboard-detect-bar").is_some());
            shell.update(cx, |this, cx| {
                this.set_smart_detection(false, window, cx);
            });
            window.draw(cx).clear(cx);
            assert!(window.try_find("clipboard-detect-bar").is_none());
        });
    }

    #[gpui::test]
    fn search_replace_trims_query_whitespace(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("editor-workspace.json");
        let _workspace_env = EditorWorkspaceEnv::new(&workspace);
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_tool("text_editor", window, cx));
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone();
            tool.update(cx, |view, cx| {
                view.editor_new_tab(window, cx);
                view.editor_test_set_text_cursor("foo bar foo", 0, window, cx);
            });
            shell.update(cx, |this, cx| {
                this.global_input
                    .update(cx, |state, cx| state.set_value(" foo ", window, cx));
                this.global_replace_input
                    .update(cx, |state, cx| state.set_value("baz", window, cx));
                this.global_query = " foo ".to_string();
                this.replace_global(window, cx);
            });
            assert_eq!(tool.read(cx).editor_test_text(cx), "baz bar baz");
        });
    }

    #[gpui::test]
    fn editor_display_defaults_reach_cached_tabs_and_new_tabs(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("editor-workspace.json");
        let _workspace_env = EditorWorkspaceEnv::new(&workspace);
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_tool("text_editor", window, cx));
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone();
            tool.update(cx, |view, cx| {
                view.editor_new_tab(window, cx);
                view.editor_set_display_defaults(false, 4, false, window, cx);
                assert_eq!(view.editor_test_global_display(), (false, false, 4));
                view.editor_new_tab(window, cx);
                assert_eq!(view.editor_test_word_wrap(), Some(false));
                view.editor_toggle_word_wrap(window, cx);
                assert_eq!(view.editor_test_word_wrap(), Some(true));
            });
        });
    }

    #[gpui::test]
    #[allow(clippy::too_many_lines)]
    fn text_editor_markdown_view_modes_switch_and_remember_per_tab(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("editor-workspace.json");
        let _workspace_env = EditorWorkspaceEnv::new(&workspace);
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        let tool = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("text_editor", window, cx));
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone();
            tool.update(cx, |view, cx| {
                view.editor_new_tab(window, cx);
                view.editor_test_set_text_cursor(
                    "# 标题\n\n段落 **加粗** 与 `code`\n\n- 条目一\n- 条目二",
                    0,
                    window,
                    cx,
                );
            });
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("editor-md-mode-edit").is_none(),
                "普通标签不显示 Markdown 三态控件"
            );
            tool
        });

        visual.update(|window, cx| {
            tool.update(cx, |view, cx| {
                view.editor_test_set_language("markdown");
                cx.notify();
            });
            window.draw(cx).clear(cx);
            assert!(window.try_find("editor-md-mode-edit").is_some());
            assert!(window.try_find("editor-md-mode-split").is_some());
            assert!(window.try_find("editor-md-mode-preview").is_some());
            assert!(window.try_find("editor-md-preview").is_none());
        });

        visual.update(|window, cx| {
            tool.update(cx, |view, cx| {
                view.editor_test_set_markdown_mode("split", window, cx);
            });
            window.draw(cx).clear(cx);
            assert!(window.try_find("editor-md-preview").is_some());
            assert_eq!(
                tool.update(cx, |view, _| view.editor_test_markdown_mode()),
                "split"
            );
        });

        let preview_button = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("editor-md-mode-preview")
                .expect("preview button")
                .bounds()
                .center()
        });
        visual.simulate_click(preview_button, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.try_find("editor-md-preview").is_some());
            let (mode, blocks) = tool.update(cx, |view, cx| {
                (
                    view.editor_test_markdown_mode(),
                    view.editor_test_markdown_block_count(cx),
                )
            });
            assert_eq!(mode, "preview");
            assert!(
                blocks >= 3,
                "Markdown 预览应解析出标题/段落/列表块，实际 {blocks}"
            );
        });

        visual.update(|window, cx| {
            tool.update(cx, |view, cx| {
                view.editor_new_tab(window, cx);
                view.editor_test_set_language("markdown");
                view.editor_test_set_text_cursor("# 第二页", 0, window, cx);
                assert_eq!(view.editor_test_markdown_mode(), "edit");
                view.editor_test_select_tab(0);
                assert_eq!(view.editor_test_markdown_mode(), "preview");
                view.editor_test_select_tab(1);
                cx.notify();
            });
        });

        let edit_button = visual.update(|window, cx| {
            tool.update(cx, |view, cx| {
                view.editor_test_select_tab(0);
                cx.notify();
            });
            window.draw(cx).clear(cx);
            window
                .try_find("editor-md-mode-edit")
                .expect("edit button")
                .bounds()
                .center()
        });
        visual.simulate_click(edit_button, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.try_find("editor-md-preview").is_none());
            assert_eq!(
                tool.update(cx, |view, _| view.editor_test_markdown_mode()),
                "edit"
            );
        });
    }

    #[gpui::test]
    fn global_ctrl_f_opens_search_and_editor_ctrl_f_still_finds(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("editor-workspace.json");
        let _workspace_env = EditorWorkspaceEnv::new(&workspace);
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.simulate_keystrokes(any, "ctrl-f");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).overlay(), Some(Overlay::Search));
            assert!(window.try_find("search-panel").is_some());
        });

        cx.simulate_keystrokes(any, "escape");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).overlay(), None);
        });

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| this.open_tool("text_editor", window, cx));
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone();
            tool.update(cx, |view, cx| {
                view.editor_new_tab(window, cx);
                view.editor_test_focus(window, cx);
            });
            window.draw(cx).clear(cx);
        });
        cx.simulate_keystrokes(any, "ctrl-f");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).overlay(), None);
            let (find_visible, _) = editor_test_state(&shell, cx);
            assert!(
                find_visible,
                "编辑器内 Ctrl+F 仍应打开查找栏，而不是抢占全局搜索"
            );
        });
    }

    #[gpui::test]
    fn text_editor_context_menu_cycles_naming_and_toggles_case(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("editor-workspace.json");
        let _workspace_env = EditorWorkspaceEnv::new(&workspace);
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        let tool = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("text_editor", window, cx));
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone();
            tool.update(cx, |view, cx| {
                view.editor_new_tab(window, cx);
                view.editor_test_set_text_cursor("helloWorld", 0, window, cx);
                view.editor_test_focus(window, cx);
            });
            window.draw(cx).clear(cx);
            tool
        });

        let open_menu = |visual: &mut gpui::VisualTestContext| {
            let center = visual.update(|window, cx| {
                window.draw(cx).clear(cx);
                window
                    .try_find("editor-canvas-host")
                    .expect("editor canvas")
                    .bounds()
                    .center()
            });
            visual.simulate_mouse_down(
                center,
                gpui::MouseButton::Right,
                gpui::Modifiers::default(),
            );
            visual.simulate_mouse_up(center, gpui::MouseButton::Right, gpui::Modifiers::default());
            visual.run_until_parked();
            visual.update(|window, cx| {
                window.draw(cx).clear(cx);
                let naming = window
                    .try_find("editor-menu-naming-case")
                    .expect("naming case menu item")
                    .bounds()
                    .center();
                let toggle = window
                    .try_find("editor-menu-toggle-case")
                    .expect("toggle case menu item")
                    .bounds()
                    .center();
                (naming, toggle)
            })
        };

        // 右键菜单「切换字符命名风格」：helloWorld → SNAKE_CASE。
        let (naming_point, _) = open_menu(&mut visual);
        visual.simulate_click(naming_point, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            assert_eq!(tool.read(cx).editor_test_text(cx), "HELLO_WORLD");
            window.draw(cx).clear(cx);
        });

        // 右键菜单「切换大小写」：HELLO_WORLD → hello_world。
        let (_, toggle_point) = open_menu(&mut visual);
        visual.simulate_click(toggle_point, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|_window, cx| {
            assert_eq!(tool.read(cx).editor_test_text(cx), "hello_world");
        });

        // 右键菜单「重命名符号」：打开预填当前标识符的重命名浮层。
        let _ = open_menu(&mut visual);
        let rename_point = visual.update(|window, _cx| {
            window
                .try_find("editor-menu-rename-symbol")
                .expect("rename symbol menu item")
                .bounds()
                .center()
        });
        visual.simulate_click(rename_point, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.try_find("editor-name-picker").is_some());
            assert!(tool.read(cx).editor_test_rename_symbol_picker());
            assert_eq!(
                tool.read(cx).editor_test_picker_input_value(cx),
                Some("hello_world".to_string())
            );
        });
    }

    #[gpui::test]
    #[allow(clippy::too_many_lines)]
    fn history_page_renders_metadata_skeleton_empty_and_menu(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);

        visual.update(|window, cx| {
            shell.update(cx, |this, cx| {
                this.view = View::History;
                this.history = std::sync::Arc::new(vec![HistoryRow {
                    tool_id: "base64_codec".to_string(),
                    input_summary: "hello".to_string(),
                    output_summary: "aGVsbG8=".to_string(),
                    timestamp: 0,
                    duration_ms: 12,
                }]);
                this.history_loading = false;
                this.history_selection = 0;
                cx.notify();
            });
            window.draw(cx).clear(cx);
            assert!(window.try_find("history-row-0-output").is_some());
            assert!(window.try_find("history-row-0-duration").is_some());

            shell.update(cx, |this, cx| {
                this.history = std::sync::Arc::new(Vec::new());
                this.history_loading = true;
                cx.notify();
            });
            window.draw(cx).clear(cx);
            assert!(window.try_find("history-skeleton").is_some());

            shell.update(cx, |this, cx| {
                this.history_loading = false;
                cx.notify();
            });
            window.draw(cx).clear(cx);
            assert!(window.try_find("history-empty").is_some());
            assert!(window.try_find("history-empty-palette").is_some());

            shell.update(cx, |this, cx| {
                this.history = std::sync::Arc::new(vec![HistoryRow {
                    tool_id: "base64_codec".to_string(),
                    input_summary: "hello".to_string(),
                    output_summary: "aGVsbG8=".to_string(),
                    timestamp: 0,
                    duration_ms: 12,
                }]);
                cx.notify();
            });
            window.draw(cx).clear(cx);
        });

        // 右键菜单：复制输入 / 复制输出 / 打开工具。
        let center = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("history-row-0")
                .expect("history row")
                .bounds()
                .center()
        });
        visual.simulate_mouse_down(center, gpui::MouseButton::Right, gpui::Modifiers::default());
        visual.simulate_mouse_up(center, gpui::MouseButton::Right, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.try_find("history-menu-copy-input").is_some());
            assert!(window.try_find("history-menu-copy-output").is_some());
            assert!(window.try_find("history-menu-open-tool").is_some());
        });
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();

        // 空态动作：打开命令面板。
        visual.update(|window, cx| {
            shell.update(cx, |this, cx| {
                this.history = std::sync::Arc::new(Vec::new());
                cx.notify();
            });
            window.draw(cx).clear(cx);
        });
        let palette_point = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("history-empty-palette")
                .expect("empty palette action")
                .bounds()
                .center()
        });
        visual.simulate_click(palette_point, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).overlay(), Some(Overlay::CommandPalette));
        });
    }

    #[gpui::test]
    fn search_dialog_toggle_buttons_activate_with_enter_and_space(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();

        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.open_overlay(Overlay::Search, window, cx);
                this.set_search_mode(super::SearchMode::Text, window, cx);
            });
            window.draw(cx).clear(cx);
            let focus = shell.read(cx).row_focus("search-case", cx);
            window.focus(&focus, cx);
            window.draw(cx).clear(cx);
        });
        assert!(!cx.update(|cx| shell.read(cx).global_case_sensitive()));
        cx.simulate_keystrokes(any, "enter");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
        });
        assert!(
            cx.update(|cx| shell.read(cx).global_case_sensitive()),
            "Enter 应切换聚焦的区分大小写开关"
        );
        cx.simulate_keystrokes(any, "space");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
        });
        assert!(
            !cx.update(|cx| shell.read(cx).global_case_sensitive()),
            "Space 应再次切换区分大小写开关"
        );
    }

    #[gpui::test]
    fn command_palette_empty_state_has_icon_and_warning_toast_kind(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let _ = cx.update_window(any, |_, window, cx| {
            shell.update(cx, |this, cx| {
                this.open_overlay(Overlay::CommandPalette, window, cx);
                this.palette_query = "definitely-no-such-tool".to_string();
                this.palette_input.update(cx, |state, cx| {
                    state.set_value("definitely-no-such-tool", window, cx);
                });
                this.push_toast("warning text", ToastKind::Warning, window, cx);
                cx.notify();
            });
            window.draw(cx).clear(cx);
            assert!(window.try_find("palette-empty-icon").is_some());
            assert!(window.try_find("command-palette-empty").is_some());
        });
        assert_eq!(
            cx.update(|cx| shell.read(cx).toasts().last().map(|toast| toast.kind)),
            Some(ToastKind::Warning)
        );
    }

    /// F2 重命名符号：浮层预填原名 → 非法名保留浮层 → 全量替换 → 单次撤销恢复。
    #[gpui::test]
    fn editor_rename_symbol_renames_occurrences_and_single_undo_restores(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("editor-workspace.json");
        let _workspace_env = EditorWorkspaceEnv::new(&workspace);
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let source = "fn total(a: i32) -> i32 {\n    let note = \"total\";\n    // total\n    total(a) + total(a)\n}\nfn main() {}\n";
        let call_offset = source.find("total(a)").expect("call") + 1;
        let tool = cx
            .update_window(any, |_, window, cx| {
                shell.update(cx, |this, cx| this.open_tool("text_editor", window, cx));
                let tool = shell
                    .read(cx)
                    .tool_view()
                    .expect("text editor view")
                    .clone();
                tool.update(cx, |view, cx| {
                    view.editor_new_tab(window, cx);
                    view.editor_test_set_language("rust");
                    view.editor_test_set_text_cursor(source, call_offset, window, cx);
                });
                window.draw(cx).clear(cx);
                tool.update(cx, |view, cx| view.editor_test_focus(window, cx));
                tool
            })
            .expect("open editor window");

        cx.simulate_keystrokes(any, "f2");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("editor-name-picker").is_some(),
                "F2 应打开重命名浮层"
            );
            assert!(
                window.try_find("editor-rename-count").is_some(),
                "重命名浮层应显示将替换的标识符数量"
            );
            assert!(tool.read(cx).editor_test_rename_symbol_picker());
            assert_eq!(
                tool.read(cx).editor_test_picker_input_value(cx),
                Some("total".to_string())
            );
            tool.update(cx, |view, cx| {
                view.editor_test_set_picker_input("2bad", window, cx);
                view.editor_test_confirm_picker(window, cx);
            });
            assert!(
                tool.read(cx).editor_test_rename_symbol_picker(),
                "非法标识符不应关闭浮层"
            );
            tool.update(cx, |view, cx| {
                view.editor_test_set_picker_input("sum", window, cx);
                view.editor_test_confirm_picker(window, cx);
            });
            assert!(!tool.read(cx).editor_test_rename_symbol_picker());
        });
        let expected = "fn sum(a: i32) -> i32 {\n    let note = \"total\";\n    // total\n    sum(a) + sum(a)\n}\nfn main() {}\n";
        assert_eq!(
            cx.update(|cx| tool.read(cx).editor_test_text(cx)),
            expected,
            "仅重命名代码区域出现，跳过字符串与注释"
        );

        cx.simulate_keystrokes(any, "ctrl-z");
        assert_eq!(
            cx.update(|cx| tool.read(cx).editor_test_text(cx)),
            source,
            "一次撤销应恢复全部重命名"
        );
    }

    /// 输入调用参数时显示参数提示，逗号切换活动参数，Esc 收起。
    #[gpui::test]
    fn editor_signature_help_tracks_active_parameter_and_dismisses(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("editor-workspace.json");
        let _workspace_env = EditorWorkspaceEnv::new(&workspace);
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let source = "fn greet(name: &str, times: usize) -> String {\n    String::new()\n}\n";
        let tool = cx
            .update_window(any, |_, window, cx| {
                shell.update(cx, |this, cx| this.open_tool("text_editor", window, cx));
                let tool = shell
                    .read(cx)
                    .tool_view()
                    .expect("text editor view")
                    .clone();
                tool.update(cx, |view, cx| {
                    view.editor_new_tab(window, cx);
                    view.editor_test_set_language("rust");
                    view.editor_test_set_text_cursor(source, source.len(), window, cx);
                });
                window.draw(cx).clear(cx);
                tool.update(cx, |view, cx| view.editor_test_focus(window, cx));
                tool
            })
            .expect("open editor window");

        cx.simulate_input(any, "greet(");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("editor-signature-help").is_some(),
                "输入 ( 后应显示参数提示"
            );
        });
        assert_eq!(
            cx.update(|cx| tool.read(cx).editor_test_signature_help(cx)),
            Some((
                "fn greet".to_string(),
                vec!["name: &str".to_string(), "times: usize".to_string()],
                0
            ))
        );

        cx.simulate_input(any, "\"a\", ");
        assert_eq!(
            cx.update(|cx| tool.read(cx).editor_test_signature_help(cx))
                .map(|(_, _, active)| active),
            Some(1),
            "逗号后活动参数应切到第二个"
        );

        cx.simulate_keystrokes(any, "escape");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("editor-signature-help").is_none(),
                "Esc 应收起参数提示"
            );
        });
        assert!(
            cx.update(|cx| tool.read(cx).editor_test_signature_help(cx))
                .is_none()
        );
    }

    /// 编辑器 chrome：标签/侧栏行/状态栏按钮可聚焦，Enter/Space 激活，a11y 节点唯一。
    #[gpui::test]
    #[allow(clippy::too_many_lines)] // 单用例覆盖标签、侧栏行、状态栏三条键盘路径
    fn text_editor_chrome_is_keyboard_accessible_and_a11y_unique(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("editor-workspace.json");
        let _workspace_env = EditorWorkspaceEnv::new(&workspace);
        let (handle, shell) = open_shell(cx, dir.path());
        let any: gpui::AnyWindowHandle = handle.into();
        let mut visual = gpui::VisualTestContext::from_window(any, cx);
        visual.simulate_accessibility_activation();

        let tool = visual.update(|window, cx| {
            shell.update(cx, |this, cx| this.open_tool("text_editor", window, cx));
            let tool = shell
                .read(cx)
                .tool_view()
                .expect("text editor view")
                .clone();
            tool.update(cx, |view, cx| {
                view.editor_new_tab(window, cx);
                view.editor_test_set_text_cursor("alpha", 0, window, cx);
                view.editor_new_tab(window, cx);
                view.editor_test_set_text_cursor("beta", 0, window, cx);
            });
            window.draw(cx).clear(cx);
            tool
        });
        assert_eq!(
            visual.update(|_, cx| tool.update(cx, |view, _| view.editor_test_active_index())),
            1,
            "两个新标签就绪，第二个为活动标签"
        );

        // 标签项：聚焦首个标签后 Enter 激活。
        let tab_focus = visual.update(|_, cx| {
            tool.update(cx, |view, cx| {
                view.editor_test_chrome_focus("tab-1", cx)
                    .expect("tab focus handle")
            })
        });
        visual.update(|window, cx| window.focus(&tab_focus, cx));
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(
                tool.update(cx, |view, _| view.editor_test_active_index()),
                0,
                "Enter 应激活聚焦标签"
            );
        });

        // 左栏打开的编辑器行：聚焦第二行后 Space 切回。
        let side_focus = visual.update(|_, cx| {
            tool.update(cx, |view, cx| {
                view.editor_test_chrome_focus("side-tab-2", cx)
                    .expect("sidebar focus handle")
            })
        });
        visual.update(|window, cx| window.focus(&side_focus, cx));
        visual.simulate_keystrokes("space");
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(
                tool.update(cx, |view, _| view.editor_test_active_index()),
                1,
                "Space 应激活聚焦侧栏行"
            );
            assert!(window.try_find("editor-side-tab-1").is_some());
            assert!(window.try_find("editor-tab-1").is_some());
        });

        // 状态栏按钮：聚焦行列位置后 Enter 打开转到行浮层，Esc 收起。
        let pos_focus = visual.update(|_, cx| {
            tool.update(cx, |view, cx| {
                view.editor_test_chrome_focus("status-pos", cx)
                    .expect("status pos focus handle")
            })
        });
        visual.update(|window, cx| window.focus(&pos_focus, cx));
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(
                window.try_find("editor-goto-picker").is_some(),
                "Enter 应打开转到行浮层"
            );
        });
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.try_find("editor-goto-picker").is_none());
        });
    }
}
