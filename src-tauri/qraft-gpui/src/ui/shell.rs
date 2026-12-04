//! 应用根视图：标题栏 + 侧栏 + 主内容 + 全局浮层。
//!
//! M1 交付：壳层导航、侧栏搜索、命令面板、设置/关于、palette 切换、
//! 窗口状态、单实例与 popout。工具视图从 M3 起按台账接入；工具目录与
//! 主题都已用生成物，这里不硬编码任何 toolId 名称。

// gpui 事件处理器统一使用 `&mut Context` 签名（与仓库现有工具一致），
// 即便个别分支只读；视图分支用 `if let/else` 表达错误/正常两态更直观。
#![allow(clippy::needless_pass_by_ref_mut, clippy::option_if_let_else)]

use std::path::PathBuf;
use std::sync::Arc;

use gpui::component::input::{InputEvent, InputState};
use gpui::component::{ActiveTheme, Theme, ThemeMode};
use gpui::{
    AppContext as _, Bounds, Context, Entity, Focusable, InteractiveElement, IntoElement,
    ParentElement, Render, StatefulInteractiveElement, Styled, Subscription, Window,
    WindowBackgroundAppearance, WindowBounds, WindowOptions, div, px, size,
};

use crate::catalog::{self, Entry};
use crate::i18n::{self, Lang};
use crate::service::tools::ToolService;
use crate::state::actions;
use crate::state::prefs::PrefsStore;
use crate::state::shared::ShellShared;
use crate::state::window_state::POPOUT_LABEL_PREFIX;
use crate::theme::{self, PaletteId};
use crate::ui::tools::ToolView;

/// 主窗口默认尺寸（与 `tauri.conf.json` 的 main window 对齐）。
pub const DEFAULT_WINDOW_SIZE: (f32, f32) = (1200., 800.);

/// 历史页的一行（与 `history.jsonl` `字段一致，tool_id` 已收窄为 String）。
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
}

/// 窗口形态：主窗口有侧栏；popout 只显示工具页。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowMode {
    Main,
    Popout(&'static str),
}

pub struct QraftShell {
    prefs: PrefsStore,
    shared: ShellShared,
    view: View,
    current_tool: Option<&'static Entry>,
    lang: Lang,
    palette: PaletteId,
    sidebar_collapsed: bool,
    /// 侧栏搜索框；输入即过滤，Esc 清空（浮层关闭由 overlay 捕获）。
    search: Entity<InputState>,
    /// 命令面板搜索框；每次打开重置。
    palette_input: Entity<InputState>,
    search_query: String,
    palette_query: String,
    palette_selection: usize,
    overlay: Option<Overlay>,
    overlay_focus: gpui::FocusHandle,
    /// 当前工具视图实体；未接入 M3 的工具为 None（显示占位）。
    tool_view: Option<Entity<ToolView>>,
    /// 历史页数据；打开页面时异步载入，清空后重新载入。
    history: Arc<Vec<HistoryRow>>,
    history_loading: bool,
    history_task: Option<gpui::Task<()>>,
    /// 剪贴板检测条的命中建议；空表示不显示。
    clipboard: Vec<crate::logic::clipboard_detect::Detection>,
    clipboard_task: Option<gpui::Task<()>>,
    mode: WindowMode,
    tracked: bool,
    _search_sub: Subscription,
    _palette_sub: Subscription,
    #[allow(dead_code)] // 持有订阅，Drop 时取消窗口 bounds 监听
    bounds_sub: Option<Subscription>,
}

impl QraftShell {
    /// 测试/多窗口注入入口；`prefs.json` 路径由调用方决定。
    pub fn with_prefs(
        prefs: PrefsStore,
        shared: ShellShared,
        mode: WindowMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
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
        let lang = Lang::from_code(&prefs.data().language);
        apply_theme(cx, palette);
        gpui::component::set_locale(lang.code());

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
                cx.notify();
            }
        });
        let palette_sub = cx.subscribe(&palette_input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.palette_query = this.palette_input.read(cx).value().to_string();
                this.palette_selection = 0;
                cx.notify();
            }
        });

        let (view, current_tool) = match mode {
            WindowMode::Main => (View::Welcome, None),
            WindowMode::Popout(id) => (View::Tool, catalog::find(id)),
        };
        let overlay_focus = cx.focus_handle();
        let tool_view = match mode {
            WindowMode::Popout(id) => Some(cx.new(|cx| ToolView::create(id, lang, window, cx))),
            WindowMode::Main => None,
        };

        let mut shell = Self {
            view,
            current_tool,
            lang,
            palette,
            sidebar_collapsed: prefs.data().sidebar_collapsed,
            search,
            palette_input,
            search_query: String::new(),
            palette_query: String::new(),
            palette_selection: 0,
            overlay: None,
            overlay_focus,
            tool_view,
            history: Arc::new(Vec::new()),
            history_loading: false,
            history_task: None,
            clipboard: Vec::new(),
            clipboard_task: None,
            mode,
            tracked: false,
            _search_sub: search_sub,
            _palette_sub: palette_sub,
            bounds_sub: None,
            prefs,
            shared,
        };
        shell.track_window(window, cx);

        if !shell.is_popout() {
            shell.start_clipboard_watch(window, cx);
        }

        // 证据/开发覆盖：启动即进入指定工具或浮层，截图脚本不必抢焦点。
        if let Ok(id) = std::env::var("QRAFT_GPUI_TOOL")
            && let Some(entry) = catalog::find(&id)
            && !catalog::is_cut(entry.id)
        {
            shell.current_tool = Some(entry);
            shell.view = View::Tool;
            shell.tool_view = Some(cx.new(|cx| ToolView::create(entry.id, lang, window, cx)));
        }
        if let Ok(overlay) = std::env::var("QRAFT_GPUI_OVERLAY") {
            shell.overlay = match overlay.as_str() {
                "palette" => Some(Overlay::CommandPalette),
                "settings" => Some(Overlay::Settings),
                "about" => Some(Overlay::About),
                _ => None,
            };
        }

        if !shell.is_popout() {
            if shell.overlay.is_some() {
                let handle = shell.overlay_focus.clone();
                window.focus(&handle, cx);
            } else {
                shell.focus_main_search(window, cx);
            }
        }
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

    pub fn search_query(&self) -> &str {
        &self.search_query
    }

    pub const fn palette_selection(&self) -> usize {
        self.palette_selection
    }

    #[cfg(test)]
    pub const fn overlay(&self) -> Option<Overlay> {
        self.overlay
    }

    pub const fn overlay_focus(&self) -> &gpui::FocusHandle {
        &self.overlay_focus
    }

    pub const fn tool_view(&self) -> Option<&Entity<ToolView>> {
        self.tool_view.as_ref()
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

    pub const fn is_popout(&self) -> bool {
        matches!(self.mode, WindowMode::Popout(_))
    }

    /// 标题栏中段只在工具页显示工具名；popout 恒显示自己的工具。
    pub fn titlebar_tool_name(&self) -> Option<&'static str> {
        match self.mode {
            WindowMode::Main => (self.view == View::Tool)
                .then(|| {
                    self.current_tool
                        .map(|entry| catalog::name(entry, self.lang))
                })
                .flatten(),
            WindowMode::Popout(_) => self
                .current_tool
                .map(|entry| catalog::name(entry, self.lang)),
        }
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

    pub fn search_results(&self) -> Vec<&'static Entry> {
        catalog::search_visible(&self.search_query).collect()
    }

    pub fn palette_results(&self) -> Vec<&'static Entry> {
        catalog::search_visible(&self.palette_query).collect()
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        self.prefs.data_mut().sidebar_collapsed = self.sidebar_collapsed;
        self.prefs.save();
        cx.notify();
    }

    pub fn open_tool(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        if catalog::is_cut(id) {
            return;
        }
        self.current_tool = catalog::find(id);
        self.view = View::Tool;
        self.overlay = None;
        self.tool_view = Some(cx.new(|cx| ToolView::create(id, self.lang, window, cx)));
        self.prefs.data_mut().push_recent(id);
        self.prefs.save();
        self.focus_main_search(window, cx);
        cx.notify();
    }

    pub fn show_welcome(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.view = View::Welcome;
        self.overlay = None;
        self.focus_main_search(window, cx);
        cx.notify();
    }

    pub fn show_extensions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.view = View::Extensions;
        self.overlay = None;
        self.focus_main_search(window, cx);
        cx.notify();
    }

    /// 打开历史页；数据从 `history.jsonl` 异步读取（不阻塞首帧）。
    pub fn show_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.view = View::History;
        self.overlay = None;
        self.focus_main_search(window, cx);
        self.reload_history(window, cx);
        cx.notify();
    }

    pub fn reload_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(service) = ToolService::global() else {
            self.history_loading = false;
            cx.notify();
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
                cx.notify();
            });
        }));
        cx.notify();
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
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub const fn history_rows(&self) -> &Arc<Vec<HistoryRow>> {
        &self.history
    }

    pub const fn history_loading(&self) -> bool {
        self.history_loading
    }

    /// 启动剪贴板轮询（1.5s 一次；内容变化才重新探测）。
    fn start_clipboard_watch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clipboard_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let mut last = String::new();
            loop {
                async_cx
                    .background_executor()
                    .timer(std::time::Duration::from_millis(1500))
                    .await;
                let executor = async_cx.background_executor().clone();
                let text = executor
                    .spawn(async { read_clipboard_text().unwrap_or_default() })
                    .await;
                if text.is_empty() || text == last {
                    continue;
                }
                last.clone_from(&text);
                let detections = crate::logic::clipboard_detect::detect(&text);
                let alive = this
                    .update_in(async_cx, |this, _, cx| {
                        this.clipboard = detections;
                        cx.notify();
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        }));
    }

    pub fn dismiss_clipboard(&mut self, cx: &mut Context<Self>) {
        self.clipboard.clear();
        cx.notify();
    }

    pub fn toggle_favorite(&mut self, id: &'static str, cx: &mut Context<Self>) {
        self.prefs.data_mut().toggle_favorite(id);
        self.prefs.save();
        cx.notify();
    }

    pub fn set_palette(&mut self, palette: PaletteId, cx: &mut Context<Self>) {
        self.palette = palette;
        self.prefs.data_mut().palette = palette.as_str().to_string();
        self.prefs.data_mut().theme_mode = if palette.is_dark() { "dark" } else { "light" }.into();
        self.prefs.save();
        apply_theme(cx, palette);
        cx.notify();
    }

    pub fn set_language(&mut self, lang: Lang, window: &mut Window, cx: &mut Context<Self>) {
        self.lang = lang;
        self.prefs.data_mut().language = lang.code().to_string();
        self.prefs.save();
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
        cx.notify();
    }

    pub fn open_overlay(&mut self, overlay: Overlay, window: &mut Window, cx: &mut Context<Self>) {
        self.overlay = Some(overlay);
        let handle = self.overlay_focus.clone();
        window.focus(&handle, cx);
        cx.notify();
    }

    pub fn close_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.overlay.take().is_some() {
            self.focus_main_search(window, cx);
            cx.notify();
        }
    }

    /// Ctrl+K。打开时清空查询并聚焦输入框；再按一次关闭。
    pub fn toggle_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.overlay == Some(Overlay::CommandPalette) {
            self.close_overlay(window, cx);
            return;
        }
        self.overlay = Some(Overlay::CommandPalette);
        self.palette_query.clear();
        self.palette_selection = 0;
        self.palette_input.update(cx, |state, cx| {
            state.set_value("", window, cx);
        });
        let handle = self.palette_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar_collapsed {
            self.sidebar_collapsed = false;
            self.prefs.data_mut().sidebar_collapsed = false;
            self.prefs.save();
        }
        let handle = self.search.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    pub fn move_palette_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count = self.palette_results().len();
        if count == 0 {
            return;
        }
        let next = self
            .palette_selection
            .saturating_add_signed(delta)
            .min(count - 1);
        if next != self.palette_selection {
            self.palette_selection = next;
            cx.notify();
        }
    }

    pub fn confirm_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let results = self.palette_results();
        if let Some(entry) = results.get(self.palette_selection) {
            self.open_tool(entry.id, window, cx);
        }
    }

    /// 打开当前工具的 popout；已打开则提到前台（单实例）。
    pub fn open_popout_current(&self, cx: &mut Context<Self>) {
        if self.is_popout() {
            return;
        }
        if let Some(entry) = self.current_tool {
            self.open_popout(entry, cx);
        }
    }

    pub fn open_popout(&self, entry: &'static Entry, cx: &mut Context<Self>) {
        if let Some(handle) = self.shared.popouts.borrow().get(entry.id).copied() {
            if handle
                .update(cx, |_, window, _| window.activate_window())
                .is_ok()
            {
                return;
            }
            // 句柄对应的窗口已关闭（异常路径），清掉后重新创建。
            self.shared.popouts.borrow_mut().remove(entry.id);
        }

        let label = format!("{POPOUT_LABEL_PREFIX}{}", entry.id);
        let (width, height) = catalog::popout_size(entry);
        let fallback = Bounds::centered(None, size(px(width), px(height)), cx);
        let window_bounds = self
            .shared
            .window_state
            .borrow()
            .get(&label)
            .map_or(WindowBounds::Windowed(fallback), |state| {
                state.window_bounds(fallback)
            });

        let options = WindowOptions {
            window_bounds: Some(window_bounds),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some(catalog::name(entry, self.lang).into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            app_owns_titlebar_drag: true,
            window_background: WindowBackgroundAppearance::MicaBackdrop,
            window_min_size: Some(size(px(480.), px(360.))),
            ..Default::default()
        };

        let shared = self.shared.clone();
        let prefs_path = prefs_path();
        let mode = WindowMode::Popout(entry.id);
        let result = gpui::open_window(options, cx, move |window, cx| {
            cx.new(|cx| Self::with_prefs(PrefsStore::load(&prefs_path), shared, mode, window, cx))
        });

        match result {
            Ok((handle, _view)) => {
                self.shared.popouts.borrow_mut().insert(entry.id, handle);
            }
            Err(error) => tracing::error!(?error, tool_id = entry.id, "failed to open popout"),
        }
    }

    /// 注册窗口几何持久化与关闭清理；每个 shell 只执行一次。
    fn track_window(&mut self, window: &mut Window, cx: &Context<Self>) {
        if self.tracked {
            return;
        }
        self.tracked = true;

        let label = self.window_label();
        let shared = self.shared.clone();
        self.bounds_sub = Some(cx.observe_window_bounds(window, move |_this, window, _cx| {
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
        window.on_window_should_close(cx, move |window, _cx| {
            let mut state = shared.window_state.borrow_mut();
            state.record_window(&label, window);
            if let Some(id) = popout_id {
                state.remove(&label);
                shared.popouts.borrow_mut().remove(id);
            }
            state.save();
            true
        });
    }

    /// 快捷键依赖焦点落在窗口内；主窗口把焦点固定在侧栏搜索框。
    fn focus_main_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_popout() {
            return;
        }
        let handle = self.search.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
    }

    fn window_label(&self) -> String {
        match self.mode {
            WindowMode::Main => "main".to_string(),
            WindowMode::Popout(id) => format!("{POPOUT_LABEL_PREFIX}{id}"),
        }
    }
}

impl Render for QraftShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let background = cx.theme().background;

        let content = match self.view {
            View::Welcome => crate::ui::welcome::render(self, cx).into_any_element(),
            View::Tool => crate::ui::tool_panel::render(self, cx).into_any_element(),
            View::Extensions => crate::ui::extensions::render(self, cx).into_any_element(),
            View::History => crate::ui::history::render(self, cx).into_any_element(),
        };

        let body = if self.is_popout() {
            div().flex().flex_1().min_h_0().min_w_0().child(content)
        } else {
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .child(crate::ui::sidebar::render(self, cx))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .child(content),
                )
        };

        let mut root = div()
            .id("qraft-root")
            .key_context(actions::KEY_CONTEXT)
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(background)
            .child(crate::ui::titlebar::render(self, window, cx));

        if let Some(bar) = clipboard_bar(self, cx) {
            root = root.child(bar);
        }

        root = root
            .child(body)
            .on_action(
                cx.listener(|this, _: &actions::ToggleSidebar, _, cx| this.toggle_sidebar(cx)),
            )
            .on_action(
                cx.listener(|this, _: &actions::ToggleCommandPalette, window, cx| {
                    this.toggle_command_palette(window, cx);
                }),
            )
            .on_action(cx.listener(|this, _: &actions::OpenSettings, window, cx| {
                this.open_overlay(Overlay::Settings, window, cx);
            }))
            .on_action(cx.listener(|this, _: &actions::OpenAbout, window, cx| {
                this.open_overlay(Overlay::About, window, cx);
            }))
            .on_action(cx.listener(|this, _: &actions::FocusSearch, window, cx| {
                this.focus_search(window, cx);
            }));

        if let Some(overlay) = self.overlay {
            root = root.child(crate::ui::overlays::render(self, overlay, window, cx));
        }

        root
    }
}

/// 剪贴板检测条：命中建议最多 3 个 chip + 关闭。
fn clipboard_bar(shell: &QraftShell, cx: &Context<QraftShell>) -> Option<gpui::AnyElement> {
    if shell.clipboard.is_empty() {
        return None;
    }
    let theme = cx.theme();
    let lang = shell.lang();
    let hover = theme.accent;
    let foreground = theme.foreground;

    let mut chips = div().flex().items_center().gap(px(6.));
    for detection in &shell.clipboard {
        let tool_id = detection.tool_id;
        let reason = i18n::t(lang, detection.reason);
        let name = catalog::find(tool_id).map_or(tool_id, |entry| catalog::name(entry, lang));
        chips = chips.child(
            div()
                .id(format!("clipboard-chip-{tool_id}"))
                .flex_shrink_0()
                .h(px(20.))
                .flex()
                .items_center()
                .gap(px(4.))
                .px(px(8.))
                .rounded(px(4.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .text_size(px(11.))
                .hover(move |style| style.bg(hover))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_tool(tool_id, window, cx);
                }))
                .child(reason.to_string())
                .child(div().text_color(theme.muted_foreground).child("·"))
                .child(name.to_string()),
        );
    }

    Some(
        div()
            .id("clipboard-detect-bar")
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .py(px(4.))
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.background)
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t(lang, "chrome.detect.bar_label")),
            )
            .child(chips)
            .child(div().flex_1())
            .child(
                div()
                    .id("clipboard-detect-dismiss")
                    .flex_shrink_0()
                    .w(px(20.))
                    .h(px(20.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .text_size(px(12.))
                    .text_color(theme.muted_foreground)
                    .hover(move |style| style.text_color(foreground))
                    .on_click(cx.listener(|this, _, _, cx| this.dismiss_clipboard(cx)))
                    .child("×"),
            )
            .into_any_element(),
    )
}

/// 读取系统剪贴板文本；不可用时返回 `None`。
fn read_clipboard_text() -> Option<String> {
    let mut clipboard = arboard::Clipboard::new().ok()?;
    clipboard.get_text().ok()
}

/// 正式启动与 popout 共用的 prefs 路径。
pub fn prefs_path() -> PathBuf {
    qraft_runtime::paths::config_dir().join("prefs.json")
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
    set!(primary, "primary");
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
    Theme::sync_base(cx);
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
    }
}

#[cfg(test)]
mod tests {
    //! 壳层路由/侧栏宽度/快捷键/设置浮层的无头断言；prefs 与窗口态都注入临时目录。

    use gpui::test::TestWindowExt as _;
    use gpui::{
        AppContext as _, Bounds, Entity, Point, TestAppContext, WindowBackgroundAppearance,
        WindowBounds, WindowHandle, WindowOptions, px, size,
    };

    use super::{Overlay, QraftShell};
    use crate::state::actions;
    use crate::state::prefs::PrefsStore;

    fn open_shell(
        cx: &TestAppContext,
        dir: &std::path::Path,
    ) -> (WindowHandle<gpui::base::Root>, Entity<QraftShell>) {
        cx.update(|cx| {
            gpui::init(cx);
            actions::init(cx);
            let bounds = Bounds {
                origin: Point::default(),
                size: size(px(1200.), px(800.)),
            };
            let prefs_path = dir.join("prefs.json");
            let shared = super::test_shared(dir);
            let (window, content) = gpui::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_background: WindowBackgroundAppearance::Opaque,
                    ..Default::default()
                },
                cx,
                move |window, cx| {
                    cx.new(|cx| {
                        QraftShell::with_prefs(
                            PrefsStore::load(prefs_path),
                            shared,
                            super::WindowMode::Main,
                            window,
                            cx,
                        )
                    })
                },
            )
            .expect("open headless window");
            (
                window.downcast::<gpui::base::Root>().expect("base root"),
                content,
            )
        })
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
            assert!((sidebar.size.width.as_f32() - 224.).abs() < 0.5);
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
            let collapsed = window
                .try_find("qraft-sidebar")
                .expect("sidebar must render collapsed")
                .bounds();
            assert!((collapsed.size.width.as_f32() - 56.).abs() < 0.5);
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
        cx.simulate_input(any, "wrench");

        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).search_query(), "wrench");
            // 没有工具叫 wrench；空态提示出现，且不是所有工具行都在。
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
    fn settings_overlay_switches_palette(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());

        let _ = cx.update_window(handle.into(), |_, window, cx| {
            window.draw(cx).clear(cx);
            shell.update(cx, |this, cx| {
                this.open_overlay(Overlay::Settings, window, cx);
            });
            window.draw(cx).clear(cx);
            assert!(window.try_find("settings-overlay").is_some());
            assert_eq!(shell.read(cx).palette(), crate::theme::PaletteId::Daylight);

            shell.update(cx, |this, cx| {
                this.set_palette(crate::theme::PaletteId::Obsidian, cx);
            });
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).palette(), crate::theme::PaletteId::Obsidian);
            assert!(window.try_find("palette-obsidian").is_some());

            shell.update(cx, |this, cx| this.close_overlay(window, cx));
            window.draw(cx).clear(cx);
            assert_eq!(shell.read(cx).overlay(), None);
        });
    }

    #[gpui::test]
    fn popout_opens_once_and_reuses_existing_window(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (handle, shell) = open_shell(cx, dir.path());

        let _ = cx.update_window(handle.into(), |_, window, cx| {
            window.draw(cx).clear(cx);
            shell.update(cx, |this, cx| {
                this.open_tool("base64_codec", window, cx);
                this.open_popout_current(cx);
            });
            assert_eq!(shell.read(cx).shared.popouts.borrow().len(), 1);

            // 再点一次 popout：命中已打开窗口，不创建第二个。
            shell.update(cx, |this, cx| this.open_popout_current(cx));
            assert_eq!(shell.read(cx).shared.popouts.borrow().len(), 1);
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
}
