//! 应用状态与根视图：页面路由、全局浮层、Toast、快捷键与持久化。
//!
//! 视图是纯函数 `fn(&QraftApp, &mut Cx<QraftApp>) -> El`；所有交互通过
//! `on_press*` 处理器改状态，下一帧重建。主题按当前系统亮暗 + 调色板每帧派生，
//! 不做缓存失效管理，避免托盘/系统主题切换时的陈旧状态。

use std::time::Duration;

use rune::{AppHandle, ColorScheme, Cx, El, Key, KeyEvent, TextEdit, Titlebar, Tx, col};

use crate::catalog;
use crate::i18n::{Lang, bi};
use crate::prefs::Prefs;
use crate::theme::{PaletteId, Theme, parse_accent};
use crate::tools::{ToolState, ToolStore};
use crate::ui;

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

/// 一条 Toast。
#[derive(Clone, Debug)]
pub struct Toast {
    pub id: u64,
    pub title: String,
    pub body: String,
}

/// 根状态。
#[allow(clippy::use_self)]
pub struct QraftApp {
    pub prefs: Prefs,
    pub lang: Lang,
    pub palette: PaletteId,
    pub custom_accent: Option<rune::Color>,
    pub page: Page,
    pub current_tool: Option<&'static str>,
    pub overlay: Option<Overlay>,
    pub settings_section: SettingsSection,
    pub about_tab: AboutTab,
    pub tools: ToolStore,
    pub search_query: TextEdit,
    pub palette_query: TextEdit,
    pub toasts: Vec<Toast>,
    pub next_toast: u64,
    pub handle: Option<AppHandle<QraftApp>>,
    /// 剪贴板建议（工具 id + 原因），由窗口激活时刷新。
    #[allow(dead_code)]
    pub clipboard_tool: Option<&'static str>,
    #[allow(dead_code)]
    pub clipboard_reason: Option<String>,
    /// 命令面板当前选中项。
    pub palette_selected: usize,
    /// 搜索模式：false = 工具，true = 功能（工具 + 设置 + 页面）。
    pub search_feature_mode: bool,
    /// 历史页清空确认。
    pub history_confirm: bool,
    /// 上次应用的 UI 缩放（字体档位），避免每帧重复调用 `cx.zoom`。
    pub applied_scale: std::cell::Cell<f32>,
}

impl Default for QraftApp {
    fn default() -> Self {
        let prefs = Prefs::load();
        let lang = Lang::from_code(&prefs.language);
        let palette = PaletteId::from_str(&prefs.palette);
        let custom_accent = parse_accent(&prefs.custom_accent);
        Self {
            prefs,
            lang,
            palette,
            custom_accent,
            page: Page::Welcome,
            current_tool: None,
            overlay: None,
            settings_section: SettingsSection::default(),
            about_tab: AboutTab::default(),
            tools: ToolStore::default(),
            search_query: TextEdit::new(""),
            palette_query: TextEdit::new(""),
            toasts: Vec::new(),
            next_toast: 1,
            handle: None,
            clipboard_tool: None,
            clipboard_reason: None,
            palette_selected: 0,
            search_feature_mode: true,
            history_confirm: false,
            applied_scale: std::cell::Cell::new(1.0),
        }
    }
}

impl QraftApp {
    /// 当前主题（system 按系统亮暗解析）。
    pub fn theme(&self, system_dark: bool) -> Theme {
        Theme::build(self.palette, system_dark, self.custom_accent)
    }

    /// 字体档位 → UI 缩放。
    pub fn font_scale(&self) -> f32 {
        match self.prefs.font_scale.as_str() {
            "small" => 0.9,
            "large" => 1.1,
            "xlarge" => 1.2,
            "xxlarge" => 1.3,
            _ => 1.0,
        }
    }

    /// 切主题并持久化。
    pub fn set_palette(&mut self, palette: PaletteId) {
        self.palette = palette;
        self.prefs.palette = palette.as_str().to_string();
        self.prefs.save();
    }

    pub fn set_custom_accent(&mut self, color: rune::Color) {
        let hex = color.hex();
        self.custom_accent = Some(color);
        self.prefs.custom_accent = hex;
        self.prefs.save();
    }

    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
        self.prefs.language = lang.code().to_string();
        self.prefs.save();
    }

    pub fn toggle_sidebar(&mut self) {
        self.prefs.sidebar_collapsed = !self.prefs.sidebar_collapsed;
        self.prefs.save();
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
        self.current_tool = Some(tool_id);
        self.page = Page::Tool;
        self.overlay = None;
        self.prefs.push_recent(tool_id);
        self.prefs.save();
        self.tools.ensure(tool_id);
    }

    pub fn open_page(&mut self, page: Page) {
        self.page = page;
        self.overlay = None;
    }

    pub fn open_overlay(&mut self, overlay: Overlay) {
        self.overlay = Some(overlay);
        if overlay == Overlay::Search {
            self.search_query = TextEdit::new("");
        } else if overlay == Overlay::Palette {
            self.palette_query = TextEdit::new("");
        }
    }

    pub fn close_overlay(&mut self) {
        self.overlay = None;
    }

    /// 复制文本并提示（统一走 Toast，与 GPUI 版 70 处复制点一致）。
    pub fn copy_with_toast(&mut self, tx: &mut Tx, text: &str, label: impl Into<String>) {
        tx.copy(text.to_string());
        self.notify(bi(self.lang, "已复制", "Copied").to_string(), label.into());
    }

    /// 弹一条 Toast；4 秒后由后台任务移除，最多保留 4 条。
    pub fn notify(&mut self, title: String, body: String) {
        let id = self.next_toast;
        self.next_toast += 1;
        self.toasts.push(Toast { id, title, body });
        while self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
        if let Some(handle) = self.handle.clone() {
            rune::task::spawn_after("qraft toast expiry", Duration::from_secs(4), move || {
                handle.update(move |s, _| {
                    s.toasts.retain(|toast| toast.id != id);
                });
            })
            .ok();
        }
    }

    /// 刷新当前工具状态（切工具时懒创建）。
    pub fn tool_state(&mut self, tool_id: &'static str) -> &mut ToolState {
        self.tools.ensure(tool_id)
    }

    /// 全局快捷键；返回 true 表示消费。
    pub fn on_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        let primary = event.mods.cmd;
        let shift = event.mods.shift;
        match event.key {
            Key::Escape if self.overlay.is_some() => {
                self.close_overlay();
                true
            }
            Key::Command('p') if primary && !shift => {
                self.open_overlay(Overlay::Palette);
                tx.focus_when_shown("input", true);
                true
            }
            Key::Command('f') if primary && shift => {
                self.open_overlay(Overlay::Search);
                tx.focus_when_shown("input", true);
                true
            }
            Key::Command('b') if primary && shift => {
                self.toggle_sidebar();
                true
            }
            Key::Command(',') if primary => {
                self.open_overlay(Overlay::Settings);
                true
            }
            _ => false,
        }
    }
}

/// 根视图。
pub fn view(app: &QraftApp, cx: &mut Cx<QraftApp>) -> El {
    let system_dark = cx.system_dark();
    let scale = app.font_scale();
    if (app.applied_scale.get() - scale).abs() > f32::EPSILON {
        cx.zoom(scale);
        app.applied_scale.set(scale);
    }
    let theme = app.theme(system_dark);
    let kit = theme.kit();
    let (width, height) = cx.window_size();

    let titlebar = ui::titlebar::render(app, &theme, &kit, cx);
    let sidebar_width = if app.prefs.sidebar_collapsed {
        ui::SIDEBAR_COLLAPSED
    } else {
        ui::SIDEBAR_WIDTH
    };
    let sidebar = ui::sidebar::render(app, &theme, &kit, sidebar_width);

    let mut layers: Vec<El> = Vec::new();
    let main = match app.page {
        Page::Welcome => ui::welcome::render(app, &theme, &kit, width - sidebar_width),
        Page::Tool => ui::tool_panel::render(
            app,
            &theme,
            &kit,
            width - sidebar_width,
            height,
            &mut layers,
        ),
        Page::History => ui::history::render_page(app, &theme, &kit),
        Page::Extensions => ui::extensions::render_page(app, &theme, &kit),
    };

    let body = rune::row()
        .key("app-body")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .child(sidebar)
        .child(main);

    let base = col()
        .key("app-root")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(theme.background)
        .child(titlebar)
        .child(body);

    let mut overlays = layers;
    if let Some(overlay) = app.overlay {
        let element = match overlay {
            Overlay::Settings => ui::settings::render(app, &theme, &kit, cx, &mut overlays),
            Overlay::About => ui::about::render(app, &theme, &kit, cx),
            Overlay::Palette => ui::palette::render(app, &theme, &kit, cx),
            Overlay::Search => ui::search::render(app, &theme, &kit, cx),
        };
        overlays.push(element);
    }
    overlays.push(ui::toast::render(app, &theme, &kit));

    rune_kit::root(base, overlays)
}

/// 主窗口入口所需的最小 spec 场景（无头截图用）。
type Scene = (&'static str, fn(&mut QraftApp));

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
    ("settings", |app| {
        app.page = Page::Welcome;
        app.overlay = Some(Overlay::Settings);
    }),
    ("about", |app| {
        app.page = Page::Welcome;
        app.overlay = Some(Overlay::About);
    }),
    ("palette", |app| {
        app.page = Page::Welcome;
        app.overlay = Some(Overlay::Palette);
    }),
    ("search", |app| {
        app.page = Page::Welcome;
        app.overlay = Some(Overlay::Search);
        app.search_query = TextEdit::new("json");
    }),
    ("history", |app| {
        app.page = Page::History;
    }),
    ("extensions", |app| {
        app.page = Page::Extensions;
    }),
];

/// 主窗口 spec（`main.rs` 与测试共用）。
pub fn spec() -> rune::AppSpec<QraftApp> {
    rune::AppSpec {
        scenes: SCENES,
        min_size: Some((800.0, 600.0)),
        families: ("Segoe UI", "Cascadia Code"),
        on_key: Some(QraftApp::on_key),
        ..rune::AppSpec::new("Qraft", (1200.0, 800.0), QraftApp::default, view)
    }
}

/// 运行入口参数（`main.rs` 只做装配）。
pub fn run(initial: QraftApp) {
    let app = rune::App::new(spec())
        .titlebar(Titlebar::new(32.0))
        .color_scheme(ColorScheme::System);
    let handle = app.handle();
    app.init(move || {
        let mut state = initial;
        state.handle = Some(handle);
        state
    })
    .on_close(|app, _tx| app.prefs.save())
    .run();
}
