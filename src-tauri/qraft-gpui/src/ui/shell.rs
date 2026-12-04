//! 应用根视图：标题栏 + 侧栏 + 主内容。
//!
//! M1 只做壳层与导航；工具视图在 M3 起接入。工具目录与主题都已用生成物，
//! 这里不硬编码任何 toolId 名称。

use gpui::component::{ActiveTheme, Theme, ThemeMode};
use gpui::{App, Context, IntoElement, ParentElement, Render, Styled, Window, div};

use crate::catalog::{self, Entry};
use crate::i18n::{self, Lang};
use crate::state::prefs::PrefsStore;
use crate::theme::{self, PaletteId};

/// 页面路由。与 Tauri `uiStore.view` 对齐（设置/关于在 M2 以模态接入）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Welcome,
    Tool,
    Extensions,
}

pub struct QraftShell {
    prefs: PrefsStore,
    view: View,
    current_tool: Option<&'static Entry>,
    lang: Lang,
    sidebar_collapsed: bool,
}

impl QraftShell {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let path = qraft_runtime::paths::config_dir().join("prefs.json");
        Self::with_prefs(PrefsStore::load(path), cx)
    }

    /// 测试/多窗口注入入口；`prefs.json` 路径由调用方决定。
    pub fn with_prefs(prefs: PrefsStore, cx: &mut Context<Self>) -> Self {
        // 证据/开发覆盖：QRAFT_GPUI_THEME=light|dark 优先于 prefs.json；
        // 正式设置页（M2）仍写回 prefs.palette。
        let palette = match std::env::var("QRAFT_GPUI_THEME").as_deref() {
            Ok("dark") => PaletteId::Obsidian,
            Ok("light") => PaletteId::Daylight,
            _ => PaletteId::from_str(&prefs.data().palette),
        };
        let lang = Lang::from_code(&prefs.data().language);
        apply_theme(cx, palette);

        Self {
            view: View::Welcome,
            current_tool: catalog::find(catalog::DEFAULT_TOOL_ID),
            lang,
            sidebar_collapsed: prefs.data().sidebar_collapsed,
            prefs,
        }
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

    pub fn is_favorite(&self, id: &str) -> bool {
        self.prefs.data().is_favorite(id)
    }

    pub fn favorites(&self) -> &[String] {
        &self.prefs.data().favorites
    }

    pub fn recents(&self) -> &[String] {
        &self.prefs.data().recents
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        self.prefs.data_mut().sidebar_collapsed = self.sidebar_collapsed;
        self.prefs.save();
        cx.notify();
    }

    pub fn open_tool(&mut self, id: &'static str, cx: &mut Context<Self>) {
        if catalog::is_cut(id) {
            return;
        }
        self.current_tool = catalog::find(id);
        self.view = View::Tool;
        self.prefs.data_mut().push_recent(id);
        self.prefs.save();
        cx.notify();
    }

    pub fn show_welcome(&mut self, cx: &mut Context<Self>) {
        self.view = View::Welcome;
        cx.notify();
    }

    pub fn show_extensions(&mut self, cx: &mut Context<Self>) {
        self.view = View::Extensions;
        cx.notify();
    }

    pub fn toggle_favorite(&mut self, id: &'static str, cx: &mut Context<Self>) {
        self.prefs.data_mut().toggle_favorite(id);
        self.prefs.save();
        cx.notify();
    }

    #[allow(dead_code)] // M2 设置页接线
    pub fn set_palette(&mut self, palette: PaletteId, cx: &mut Context<Self>) {
        self.prefs.data_mut().palette = palette.as_str().to_string();
        self.prefs.data_mut().theme_mode = if palette.is_dark() { "dark" } else { "light" }.into();
        self.prefs.save();
        apply_theme(cx, palette);
        cx.notify();
    }

    #[allow(dead_code)] // M2 设置页接线
    pub fn set_language(&mut self, lang: Lang, cx: &mut Context<Self>) {
        self.lang = lang;
        self.prefs.data_mut().language = lang.code().to_string();
        self.prefs.save();
        gpui::component::set_locale(lang.code());
        cx.notify();
    }
}

impl Render for QraftShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let background = cx.theme().background;
        let tool_name = self
            .current_tool
            .map(|entry| catalog::name(entry, self.lang));

        let content = match self.view {
            View::Welcome => crate::ui::welcome::render(self, cx).into_any_element(),
            View::Tool => crate::ui::tool_panel::render(self, cx).into_any_element(),
            View::Extensions => crate::ui::extensions::render(self, cx).into_any_element(),
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(background)
            .child(crate::ui::titlebar::render(window, cx, tool_name))
            .child(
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
                    ),
            )
    }
}

/// 把 Qraft token 应用到 gpui-component 的全局 Theme。
fn apply_theme(cx: &mut App, palette: PaletteId) {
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

#[cfg(test)]
mod tests {
    //! 壳层路由/侧栏宽度的无头断言；不依赖真实 `%APPDATA%`（prefs 注入临时目录）。

    use gpui::test::TestWindowExt as _;
    use gpui::{
        AppContext as _, Bounds, Entity, Point, TestAppContext, WindowBackgroundAppearance,
        WindowBounds, WindowHandle, WindowOptions, px, size,
    };

    use super::QraftShell;
    use crate::state::prefs::PrefsStore;

    fn open_shell(
        cx: &TestAppContext,
        prefs_path: &std::path::Path,
    ) -> (WindowHandle<gpui::base::Root>, Entity<QraftShell>) {
        cx.update(|cx| {
            gpui::init(cx);
            let bounds = Bounds {
                origin: Point::default(),
                size: size(px(1200.), px(800.)),
            };
            let path = prefs_path.to_path_buf();
            let (window, content) = gpui::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_background: WindowBackgroundAppearance::Opaque,
                    ..Default::default()
                },
                cx,
                move |_, cx| cx.new(move |cx| QraftShell::with_prefs(PrefsStore::load(path), cx)),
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
        let (handle, shell) = open_shell(cx, &dir.path().join("prefs.json"));

        let _ = cx.update_window(handle.into(), |_, window, cx| {
            window.draw(cx).clear(cx);

            let sidebar = window
                .try_find("qraft-sidebar")
                .expect("sidebar must render")
                .bounds();
            assert!((sidebar.size.width.as_f32() - 224.).abs() < 0.5);
            assert!(window.try_find("welcome-page").is_some());

            shell.update(cx, |this, cx| this.open_tool("base64_codec", cx));
            window.draw(cx).clear(cx);

            assert_eq!(
                shell.read(cx).current_tool().map(|entry| entry.id),
                Some("base64_codec")
            );
            assert!(window.try_find("tool-panel").is_some());
            assert!(window.try_find("welcome-page").is_none());

            shell.update(cx, QraftShell::toggle_sidebar);
            window.draw(cx).clear(cx);
            let collapsed = window
                .try_find("qraft-sidebar")
                .expect("sidebar must render collapsed")
                .bounds();
            assert!((collapsed.size.width.as_f32() - 56.).abs() < 0.5);
        });
    }
}
