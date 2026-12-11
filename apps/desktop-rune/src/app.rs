//! 应用状态与根视图：页面路由、全局浮层、Toast、快捷键与持久化。
//!
//! 视图是纯函数 `fn(&QraftApp, &mut Cx<QraftApp>) -> El`；所有交互通过
//! `on_press*` 处理器改状态，下一帧重建。主题按当前系统亮暗 + 调色板每帧派生，
//! 不做缓存失效管理，避免托盘/系统主题切换时的陈旧状态。

use std::time::Duration;

use rune::{
    AppHandle, ColorScheme, Cx, El, ImageCache, Key, KeyEvent, TextEdit, Titlebar, Tx, Waker,
    WindowBackdrop, col,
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
    std::env::var_os("QRAFT_RUNE_TIMING").is_some()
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
    pub clipboard_tool: Option<&'static str>,
    pub clipboard_reason: Option<String>,
    /// 触发建议的剪贴板原文，打开建议工具时填入输入框。
    pub clipboard_text: String,
    /// 命令面板当前选中项。
    pub palette_selected: Option<usize>,
    /// 搜索模式：false = 工具，true = 功能（工具 + 设置 + 页面）。
    pub search_feature_mode: bool,
    /// 历史页清空确认。
    pub history_confirm: bool,
    /// 上次应用的 UI 缩放（字体档位），避免每帧重复调用 `cx.zoom`。
    pub applied_scale: std::cell::Cell<f32>,
    /// 图片解码缓存（二维码/图片预览），由  注入 waker。
    pub image_cache: Option<ImageCache>,
    /// 最近一次窗口位置/尺寸事件，关闭时写入 prefs。
    pub window_state: Option<WindowState>,
    /// 文本搜索选项（大小写 / 整词 / 正则 / 替换）。
    pub search_options: SearchOptions,
    /// 文本编辑器多标签工作区。
    pub editor: EditorWorkspace,
    /// 手动更新检查状态。
    pub update: crate::update::UpdateStatus,
    /// 侧栏当前宽度（折叠动画在 224↔56 之间插值）。
    pub sidebar_width: f32,
    /// 侧栏动画代次，连续切换时旧线程自动作废。
    pub sidebar_generation: u64,
    /// 当前悬停的工具卡 id（驱动上移/光晕/图标缩放）。
    pub hovered_card: Option<&'static str>,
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
            clipboard_text: String::new(),
            palette_selected: None,
            search_feature_mode: true,
            history_confirm: false,
            applied_scale: std::cell::Cell::new(1.0),
            image_cache: None,
            window_state: None,
            search_options: SearchOptions::default(),
            editor: EditorWorkspace::default(),
            update: crate::update::UpdateStatus::default(),
            sidebar_width,
            sidebar_generation: 0,
            hovered_card: None,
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
        if let Some(handle) = &self.handle {
            handle.set_color_scheme(color_scheme(palette));
        }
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
                let eased = t * t * 2.0f32.mul_add(-t, 3.0);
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
        self.current_tool = Some(tool_id);
        self.page = Page::Tool;
        self.overlay = None;
        self.prefs.push_recent(tool_id);
        self.prefs.save();
        self.tools.ensure(tool_id);
        if tool_id == "text_editor" {
            crate::tools::editor::ensure_restored(self);
        }
    }

    pub fn open_page(&mut self, page: Page) {
        self.page = page;
        self.overlay = None;
    }

    pub fn open_overlay(&mut self, overlay: Overlay) {
        self.overlay = Some(overlay);
        self.palette_selected = None;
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

    /// 把文件送入当前工具；文档工具与文本编辑器同时载入内容。
    pub fn set_file(&mut self, tool_id: &'static str, path: std::path::PathBuf) {
        if crate::tools::documents::is_document_tool(tool_id) {
            crate::tools::documents::open_path(self, tool_id, path);
            return;
        }
        if tool_id == "text_editor"
            && let Ok(text) = std::fs::read_to_string(&path)
        {
            crate::tools::editor::open_path(self, path.clone(), text);
        }
        self.tool_state(tool_id).file = Some(path);
    }

    /// 打开剪贴板建议的工具并填入剪贴板文本。
    pub fn open_clipboard_suggestion(&mut self) {
        let Some(tool_id) = self.clipboard_tool.take() else {
            return;
        };
        let text = std::mem::take(&mut self.clipboard_text);
        self.clipboard_reason = None;
        self.open_tool(tool_id);
        if !text.is_empty() {
            let state = self.tool_state(tool_id);
            state.input = TextEdit::new(text);
        }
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
            Key::Escape
                if self.overlay.is_none()
                    && self.current_tool == Some("text_editor")
                    && self.editor.find.open =>
            {
                self.editor.find.open = false;
                true
            }
            Key::Command('f')
                if primary
                    && !shift
                    && self.overlay.is_none()
                    && self.current_tool == Some("text_editor") =>
            {
                self.editor.find.open = true;
                true
            }
            Key::Command('s')
                if primary
                    && self.overlay.is_none()
                    && self.current_tool == Some("text_editor") =>
            {
                crate::tools::editor::save_active(self, tx);
                true
            }
            Key::Command('s')
                if primary
                    && !shift
                    && self.overlay.is_none()
                    && self.current_tool == Some("markdown_editor") =>
            {
                crate::tools::documents::save_markdown(self, tx, false);
                true
            }
            Key::Command('b')
                if primary
                    && !shift
                    && self.overlay.is_none()
                    && self.current_tool == Some("markdown_editor") =>
            {
                let placeholder = bi(self.lang, "粗体", "bold");
                crate::tools::documents::markdown_wrap(self, "**", "**", placeholder);
                true
            }
            Key::Command('1')
                if primary
                    && event.mods.alt
                    && self.overlay.is_none()
                    && self.current_tool == Some("markdown_editor") =>
            {
                crate::tools::documents::markdown_prefix(self, "# ");
                true
            }
            Key::Command('2')
                if primary
                    && event.mods.alt
                    && self.overlay.is_none()
                    && self.current_tool == Some("markdown_editor") =>
            {
                crate::tools::documents::markdown_prefix(self, "## ");
                true
            }
            Key::Command('w')
                if primary
                    && self.overlay.is_none()
                    && self.current_tool == Some("text_editor") =>
            {
                let index = self.editor.active;
                crate::tools::editor::close_tab(self, index);
                true
            }
            Key::Command('n')
                if primary
                    && self.overlay.is_none()
                    && self.current_tool == Some("text_editor") =>
            {
                crate::tools::editor::new_tab(self);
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
            Key::Enter if event.mods.ctrl || primary => {
                if !self
                    .current_tool
                    .is_some_and(crate::tools::documents::is_document_tool)
                {
                    crate::tools::execute_current(self);
                }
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

/// 剪贴板建议条。
fn clipboard_bar(app: &QraftApp, theme: &Theme, tool_id: &'static str) -> El {
    let lang = app.lang;
    let entry = crate::catalog::by_id(tool_id);
    let reason = app.clipboard_reason.as_deref().map_or_else(
        || bi(lang, "检测到可处理的内容", "Clipboard content detected").to_string(),
        |key| {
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
                "chrome.detect.reason_jwt" => {
                    bi(lang, "剪贴板是一个 JWT", "The clipboard holds a JWT")
                }
                "chrome.detect.reason_timestamp" => bi(
                    lang,
                    "剪贴板像时间戳",
                    "The clipboard looks like a timestamp",
                ),
                "chrome.detect.reason_hash" => {
                    bi(lang, "剪贴板像哈希值", "The clipboard looks like a hash")
                }
                "chrome.detect.reason_url" => {
                    bi(lang, "剪贴板是一个 URL", "The clipboard holds a URL")
                }
                "chrome.detect.reason_json" => {
                    bi(lang, "剪贴板是 JSON", "The clipboard holds JSON")
                }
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
        },
    );
    let name = entry.map_or(tool_id, |entry| crate::catalog::name(entry, lang));
    rune::row()
        .key("clipboard-bar")
        .w_full()
        .h(36.0)
        .items_center()
        .gap(10.0)
        .px(12.0)
        .fill(theme.primary.alpha(if theme.light { 0.08 } else { 0.14 }))
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.primary.alpha(0.25))
        .child(glyph(&crate::catalog::icons::Sparkles, 15.0, theme.primary))
        .child(
            rune::text(format!("{reason} · {name}"))
                .font(ui::SMALL)
                .color(theme.foreground)
                .grow(1.0)
                .truncate(),
        )
        .child(
            rune::row()
                .h(22.0)
                .items_center()
                .gap(4.0)
                .px(8.0)
                .radius(4.0)
                .fill(theme.primary)
                .cursor(rune::Cursor::Pointer)
                .on_press(|app: &mut QraftApp| app.open_clipboard_suggestion())
                .child(
                    rune::text(bi(lang, "打开", "Open"))
                        .font(ui::SMALL)
                        .color(theme.primary_foreground),
                ),
        )
        .child(
            rune::el()
                .key("clipboard-dismiss")
                .role("button")
                .label(bi(lang, "忽略", "Dismiss").to_string())
                .focusable(true)
                .size(22.0, 22.0)
                .center()
                .radius(4.0)
                .hover(theme.foreground.alpha(0.08))
                .on_press(|app: &mut QraftApp| {
                    app.clipboard_tool = None;
                    app.clipboard_reason = None;
                    app.clipboard_text.clear();
                })
                .child(glyph(
                    &crate::catalog::icons::X,
                    12.0,
                    theme.muted_foreground,
                )),
        )
}

/// 根视图。
pub fn view(app: &QraftApp, cx: &mut Cx<QraftApp>) -> El {
    if timing() {
        static FIRST_VIEW: std::sync::atomic::AtomicBool =
            std::sync::atomic::AtomicBool::new(false);
        if !FIRST_VIEW.swap(true, std::sync::atomic::Ordering::Relaxed) {
            eprintln!("rune-start: first view at {:.1} ms", elapsed_ms());
        }
    }
    let system_dark = cx.system_dark();
    let scale = app.font_scale();
    if (app.applied_scale.get() - scale).abs() > f32::EPSILON {
        cx.zoom(scale);
        app.applied_scale.set(scale);
    }
    let mut theme = app.theme(system_dark);
    theme.translucent = cx.window_backdrop().is_active();
    let kit = theme.kit();
    let (width, height) = cx.window_size();

    let titlebar = ui::titlebar::render(app, &theme, &kit, cx);
    let sidebar_width = app.sidebar_width;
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

    let mut base = col()
        .key("app-root")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(theme.surface(theme.background))
        .child(titlebar);
    if let Some(tool_id) = app.clipboard_tool {
        base = base.child(clipboard_bar(app, &theme, tool_id));
    }
    let base = base
        .child(body)
        .on_window_focus(|app: &mut QraftApp, focused, tx| {
            if focused && app.prefs.smart_detection {
                tx.read_clipboard(|app: &mut QraftApp, content, _tx| {
                    let text = content.text().to_string();
                    let detection = crate::logic::clipboard_detect::detect(&text);
                    if let Some(first) = detection.first() {
                        app.clipboard_tool = Some(first.tool_id);
                        app.clipboard_reason = Some(first.reason.to_string());
                        app.clipboard_text = text;
                    } else {
                        app.clipboard_tool = None;
                        app.clipboard_reason = None;
                        app.clipboard_text.clear();
                    }
                });
            }
        })
        .on_drop_files(|app: &mut QraftApp, files, _tx| {
            let Some(path) = files.first().cloned() else {
                return;
            };
            if let Some(tool_id) = app.current_tool
                && crate::tools::fields::file_picker(tool_id).is_some()
            {
                app.set_file(tool_id, path);
            } else if let Some(tool_id) = crate::tools::documents::tool_for_path(&path) {
                app.open_tool(tool_id);
                app.set_file(tool_id, path);
            } else {
                app.open_tool("text_editor");
                app.set_file("text_editor", path);
            }
        });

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
        state.input = TextEdit::new("https://qraft.dev");
    }),
    ("markdown", |app| {
        app.open_tool("markdown_editor");
        let source = "# Qraft Markdown\n\n**粗体**、*斜体*、`行内代码` 与 [链接](https://qraft.dev)。\n\n- 任务一\n- 任务二\n\n| 名称 | 值 |\n| --- | --- |\n| 主题 | 7 套 |\n\n```rust\nfn main() {\n    println!(\"hello\");\n}\n```\n";
        let state = app.tool_state("markdown_editor");
        state.input = TextEdit::new(source);
        state.saved_text = source.to_string();
    }),
    ("pdf", |app| {
        app.open_tool("pdf_editor");
        if let Ok(path) = std::env::var("QRAFT_RUNE_PDF_SAMPLE") {
            app.set_file("pdf_editor", std::path::PathBuf::from(path));
        }
    }),
    ("office", |app| {
        app.open_tool("office_editor");
        if let Ok(path) = std::env::var("QRAFT_RUNE_OFFICE_SAMPLE") {
            app.set_file("office_editor", std::path::PathBuf::from(path));
        }
    }),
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
    ("search-text", |app| {
        app.open_tool("text_editor");
        let state = app.tool_state("text_editor");
        state.input = TextEdit::new("alpha beta\nsecond alpha line\ngamma delta\n");
        app.search_query = TextEdit::new("alpha");
        app.search_feature_mode = false;
        app.overlay = Some(Overlay::Search);
    }),
    ("history", |app| {
        app.page = Page::History;
    }),
    ("extensions", |app| {
        app.page = Page::Extensions;
    }),
    ("en", |app| {
        app.set_lang(Lang::EnUs);
    }),
    ("settings-tools", |app| {
        app.page = Page::Welcome;
        app.overlay = Some(Overlay::Settings);
        app.settings_section = SettingsSection::Tools;
    }),
];

/// 主窗口 spec（`main.rs` 与测试共用）。
pub fn spec() -> rune::AppSpec<QraftApp> {
    rune::AppSpec {
        scenes: SCENES,
        min_size: Some((800.0, 600.0)),
        families: ("Segoe UI", "Cascadia Code"),
        on_key: Some(QraftApp::on_key),
        setup: Some(setup_images),
        ..rune::AppSpec::new("Qraft", (1200.0, 800.0), QraftApp::default, view)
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
    app.image_cache = Some(ImageCache::new(waker));
}

/// 运行入口参数（`main.rs` 只做装配）。
pub fn run(mut initial: QraftApp) {
    if let Some(path) = launch_file() {
        let tool_id = crate::tools::documents::tool_for_path(&path).unwrap_or("text_editor");
        initial.open_tool(tool_id);
        initial.set_file(tool_id, path);
    }
    if timing() {
        eprintln!("rune-start: enter run at {:.1} ms", elapsed_ms());
    }
    let saved_window = initial.prefs.window;
    // 无合成/Low-end 环境可用 QRAFT_RUNE_OPAQUE=1 回退不透明窗口（CPU-first 启动）。
    let opaque = std::env::var_os("QRAFT_RUNE_OPAQUE").is_some();
    let window_options = rune::WindowOptions {
        // Mica 需要透明表面；不支持系统材质时根视图仍按不透明结构层绘制。
        transparent: !opaque,
        position: saved_window.map(|state| (state.x, state.y)),
        physical_size: saved_window
            .filter(|state| state.width >= 400 && state.height >= 300)
            .map(|state| (state.width, state.height)),
        ..rune::WindowOptions::default()
    };
    let app = rune::App::new(spec())
        .titlebar(Titlebar::new(32.0))
        .window_options(window_options)
        .maximized(saved_window.is_some_and(|state| state.maximized))
        .color_scheme(color_scheme(initial.palette));
    let app = if opaque {
        app
    } else {
        app.window_backdrop(WindowBackdrop::Mica)
    };
    if timing() {
        eprintln!("rune-start: app created at {:.1} ms", elapsed_ms());
    }
    let handle = app.handle();
    app.init(move || {
        let mut state = initial;
        state.handle = Some(handle);
        state
    })
    .on_placement(|app, placement, _tx| {
        app.window_state = Some(window_state_from(&placement));
        false
    })
    .on_close(|app, _tx| {
        if let Some(state) = app.window_state {
            app.prefs.window = Some(state);
        }
        app.prefs.save();
    })
    .run();
}

/// 调色板对应的原生外观；显式暗色调色板同步 DWM 暗色，Mica 才不会透出亮底。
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
