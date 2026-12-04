//! 32px 自绘标题栏。
//!
//! 左段品牌，右段窗控；中段留给当前工具名（M1 接入）。
//! 窗控使用 `WindowControlArea` 交给平台命中测试：Windows 自己处理点击、
//! 贴靠布局与双击最大化，因此这里**不注册** `on_click`。
//!
//! 拖拽区必须是窗控按钮的**兄弟**节点，不能把按钮包在拖拽区里，否则按钮
//! 点击会被窗口移动循环吞掉。

use gpui::component::{ActiveTheme, GlobalState, Icon, IconName, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Context, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, WindowControlArea, div, px,
};

use crate::ui::shell::QraftShell;

/// 与 Tauri 版 `.titlebar` 和 Argus 窗控保持一致的 32px。
pub const TITLEBAR_HEIGHT: f32 = 32.;
/// Windows 原生窗控宽度。
pub const CONTROL_WIDTH: f32 = 46.;
pub const CONTROL_HEIGHT: f32 = 32.;

/// 渲染标题栏。
#[allow(clippy::too_many_lines)] // 单一条形布局，拆分会割裂阅读顺序
pub fn render(shell: &QraftShell, window: &Window, cx: &Context<QraftShell>) -> impl IntoElement {
    let theme = cx.theme();
    let background = theme.title_bar;
    let border = theme.title_bar_border;
    let foreground = theme.foreground;
    let muted = theme.muted_foreground;

    let maximized = window.is_maximized();
    let tool_name = shell.titlebar_tool_name();
    let can_popout = !shell.is_popout() && tool_name.is_some();

    div()
        .id("qraft-titlebar")
        .test_support()
        .h(px(TITLEBAR_HEIGHT))
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_center()
        .bg(background)
        .border_b_1()
        .border_color(border)
        // 标题栏按下永远不开始文本选择：Windows 的窗口移动循环会吞掉
        // release，否则选区会跟着指针走。
        .on_mouse_down(MouseButton::Left, |_, _, cx| {
            GlobalState::suppress_text_selection(cx);
        })
        // 左段：品牌。固定宽度，给中段留出居中参考。
        .child(
            div()
                .h_full()
                .w(px(160.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .pl(px(12.))
                .gap(px(4.))
                .window_control_area(WindowControlArea::Drag)
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(foreground)
                        .child("Qraft"),
                ),
        )
        // 中段：当前工具名。整段可拖动。
        .child(
            div()
                .h_full()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .justify_center()
                .window_control_area(WindowControlArea::Drag)
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(muted)
                        .child(tool_name.unwrap_or("")),
                ),
        )
        // 右段：popout（主窗口工具页）+ 窗控。
        .child(
            div()
                .h_full()
                .flex_shrink_0()
                .flex()
                .flex_row()
                .when(can_popout, |this| {
                    this.child(
                        div()
                            .id("titlebar-popout")
                            .test_support()
                            .flex_shrink_0()
                            .w(px(32.))
                            .h(px(CONTROL_HEIGHT))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(muted)
                            .hover(move |style| style.bg(theme.secondary_hover))
                            .on_click(
                                cx.listener(|this, _, _, cx| this.open_popout_current(cx)),
                            )
                            .child(Icon::new(IconName::ExternalLink).size(px(14.))),
                    )
                })
                .child(control_button(
                    "window-minimize",
                    WindowControlArea::Min,
                    IconName::WindowMinimize,
                    theme.secondary_hover,
                    theme.secondary_active,
                    theme.secondary_foreground,
                ))
                .child(control_button(
                    if maximized {
                        "window-restore"
                    } else {
                        "window-maximize"
                    },
                    WindowControlArea::Max,
                    if maximized {
                        IconName::WindowRestore
                    } else {
                        IconName::WindowMaximize
                    },
                    theme.secondary_hover,
                    theme.secondary_active,
                    theme.secondary_foreground,
                ))
                .child(control_button(
                    "window-close",
                    WindowControlArea::Close,
                    IconName::WindowClose,
                    theme.danger,
                    theme.danger_active,
                    theme.danger_foreground,
                )),
        )
}

/// 单个窗控按钮。命中区与图标都由平台负责，只有悬停/按下反馈是自绘的。
fn control_button(
    id: &'static str,
    area: WindowControlArea,
    icon: IconName,
    hover_background: Hsla,
    active_background: Hsla,
    hover_foreground: Hsla,
) -> impl IntoElement {
    div()
        .id(id)
        .test_support()
        .flex_shrink_0()
        .w(px(CONTROL_WIDTH))
        .h(px(CONTROL_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .window_control_area(area)
        .hover(move |style| style.bg(hover_background).text_color(hover_foreground))
        .active(move |style| style.bg(active_background).text_color(hover_foreground))
        .child(Icon::new(icon).small())
}

#[cfg(test)]
mod tests {
    //! 无头几何断言：Windows 没有可用的 headless renderer，截图不能作为 CI
    //! 门禁；这里用 `try_find` 读真实布局 bounds，等价于 omnipass 的 D12 守卫。

    use gpui::test::TestWindowExt as _;
    use gpui::{
        AppContext as _, Bounds, Point, TestAppContext, WindowBackgroundAppearance, WindowBounds,
        WindowHandle, WindowOptions, px, size,
    };

    use super::{CONTROL_HEIGHT, CONTROL_WIDTH, TITLEBAR_HEIGHT};
    use crate::state::prefs::PrefsStore;
    use crate::ui::shell::{QraftShell, WindowMode};

    /// 打开离屏主窗口，返回 `Root` 句柄。
    fn open_shell(cx: &TestAppContext) -> WindowHandle<gpui::base::Root> {
        let dir = tempfile::tempdir().expect("tempdir");
        let prefs_path = dir.path().join("prefs.json");
        let shared = crate::ui::shell::test_shared(dir.path());
        let (window, _) = cx.update(|cx| {
            gpui::init(cx);
            let bounds = Bounds {
                origin: Point::default(),
                size: size(px(1200.), px(800.)),
            };
            gpui::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_background: WindowBackgroundAppearance::Opaque,
                    ..Default::default()
                },
                cx,
                move |window, cx| {
                    cx.new(|cx| {
                        QraftShell::with_prefs(
                            PrefsStore::load(&prefs_path),
                            shared,
                            WindowMode::Main,
                            window,
                            cx,
                        )
                    })
                },
            )
            .expect("open headless window")
        });
        window
            .downcast::<gpui::base::Root>()
            .expect("open_window wraps content in base::Root")
    }

    #[gpui::test]
    fn titlebar_geometry_matches_contract(cx: &mut TestAppContext) {
        let handle = open_shell(cx);

        let _ = cx.update_window(handle.into(), |_, window, cx| {
            window.draw(cx).clear(cx);

            let window_width = window.bounds().size.width.as_f32();
            let bar = window
                .try_find("qraft-titlebar")
                .expect("titlebar must render")
                .bounds();
            assert!(
                (bar.size.height.as_f32() - TITLEBAR_HEIGHT).abs() < 0.5,
                "titlebar must be {TITLEBAR_HEIGHT}px high, got {}",
                bar.size.height.as_f32()
            );
            assert!(
                (bar.size.width.as_f32() - window_width).abs() < 0.5,
                "titlebar must span the window, got {} of {window_width}",
                bar.size.width.as_f32()
            );

            let minimize = window
                .try_find("window-minimize")
                .expect("minimize must render")
                .bounds();
            let maximize = window
                .try_find("window-maximize")
                .expect("maximize must render")
                .bounds();
            let close = window
                .try_find("window-close")
                .expect("close must render")
                .bounds();

            for (name, bounds) in [
                ("minimize", minimize),
                ("maximize", maximize),
                ("close", close),
            ] {
                assert!(
                    (bounds.size.width.as_f32() - CONTROL_WIDTH).abs() < 0.5,
                    "{name} must be {CONTROL_WIDTH}px wide, got {}",
                    bounds.size.width.as_f32()
                );
                assert!(
                    (bounds.size.height.as_f32() - CONTROL_HEIGHT).abs() < 0.5,
                    "{name} must be {CONTROL_HEIGHT}px high, got {}",
                    bounds.size.height.as_f32()
                );
            }

            assert!(
                minimize.origin.x < maximize.origin.x && maximize.origin.x < close.origin.x,
                "caption buttons must be ordered minimize → maximize → close"
            );
            assert!(
                (window_width - (close.origin.x.as_f32() + close.size.width.as_f32())).abs() < 0.5,
                "close must sit flush with the window's right edge"
            );
        });
    }
}
