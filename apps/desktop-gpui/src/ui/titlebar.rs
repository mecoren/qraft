//! 32px 自绘标题栏。
//!
//! 与 Tauri `Titlebar.tsx` 对齐：
//! - 左段：应用图标 + 品牌；当前工具是文本编辑器时，右侧追加以「文件 / 视图」
//!   菜单栏（工具自注册菜单的 GPUI 等价实现）。
//! - 中段：绝对居中显示当前工具图标 + 名称 + popout 按钮；两侧保留拖拽填充区。
//! - 右段：46×32 窗控，交给平台命中测试（不注册 `on_click`）。
//! - popout 窗口不显示 Qraft 品牌，只显示工具名与窗控。
//!
//! 拖拽区必须是窗控按钮的**兄弟**节点，不能把按钮包在拖拽区里，否则按钮
//! 点击会被窗口移动循环吞掉。

use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::menu::{DropdownMenu, PopupMenu, PopupMenuItem};
use gpui::component::{ActiveTheme, GlobalState, Icon, IconName, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ClickEvent, Context, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, WindowControlArea, div, px,
};

use crate::i18n;
use crate::ui::interaction;
use crate::ui::shell::QraftShell;
use crate::ui::tools::ToolView;

/// 与 Tauri 版 `.titlebar` 和 Argus 窗控保持一致的 32px。
pub const TITLEBAR_HEIGHT: f32 = 32.;
/// Windows 原生窗控宽度。
pub const CONTROL_WIDTH: f32 = 46.;
pub const CONTROL_HEIGHT: f32 = 32.;

/// 渲染标题栏。
#[allow(clippy::too_many_lines)]
pub fn render(shell: &QraftShell, window: &Window, cx: &Context<QraftShell>) -> impl IntoElement {
    let theme = cx.theme();
    // 标题栏与侧栏同源同透明度（`--bg-titlebar: var(--bg-sidebar-layer)`）。
    let base_alpha = if shell.surface_translucent() {
        crate::theme::layer_alpha(shell.palette(), "layer-base").unwrap_or(1.)
    } else {
        1.
    };
    let background = theme.title_bar.opacity(base_alpha);
    let border = theme.title_bar_border;
    let foreground = theme.foreground;
    let muted = theme.muted_foreground;
    let lang = shell.lang();

    let maximized = window.is_maximized();
    let is_popout = shell.is_popout();
    let view = shell.view();
    let show_tool = is_popout || view == crate::ui::shell::View::Tool;
    let tool = shell.current_tool();
    let is_markdown = tool.is_some_and(|entry| entry.id == "markdown_editor");
    let show_menus = !is_popout
        && view == crate::ui::shell::View::Tool
        && tool.is_some_and(|entry| entry.id == "text_editor" || entry.id == "markdown_editor");
    let popout_focus = shell.row_focus("titlebar-popout", cx);

    // 中段：主窗绝对居中（两侧拖拽填充），popout 左对齐（与 Tauri
    // `PopoutApp` 的 `.titlebar-left` 一致）。
    let mut center = div()
        .absolute()
        .left(px(0.))
        .right(px(0.))
        .top(px(0.))
        .h(px(TITLEBAR_HEIGHT))
        .flex()
        .items_center()
        .when(is_popout, |this| this.pl(px(12.)));
    if show_tool && let Some(entry) = tool {
        let tool_chip = div()
            .id("titlebar-tool")
            .flex_shrink_0()
            .h_full()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(4.))
            .child(
                Icon::empty()
                    .path(crate::ui::icon_path(entry.icon))
                    .size(px(16.))
                    .text_color(muted),
            )
            .child(
                div()
                    .max_w(px(320.))
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .truncate()
                    .text_size(px(13.))
                    .text_color(muted)
                    .hover(move |style| style.text_color(foreground))
                    .child(crate::catalog::name(entry, lang)),
            )
            .tooltip({
                let description = crate::catalog::description(entry, lang).to_string();
                move |window, cx| crate::ui::tooltip(description.clone()).build(window, cx)
            });
        if is_popout {
            center = center.child(tool_chip).child(
                div()
                    .h_full()
                    .flex_1()
                    .window_control_area(WindowControlArea::Drag),
            );
        } else {
            center = center
                .child(
                    div()
                        .h_full()
                        .flex_1()
                        .window_control_area(WindowControlArea::Drag),
                )
                .child(tool_chip)
                .child(
                    div()
                        .id("titlebar-popout")
                        .test_support()
                        .relative()
                        .role(gpui::Role::Button)
                        .aria_label(i18n::t(lang, "chrome.titlebar.popout"))
                        .track_focus(&popout_focus)
                        .when(popout_focus.is_focused(window), |this| {
                            this.child(interaction::focus_ring(theme.primary.opacity(0.6), 4.))
                        })
                        .flex_shrink_0()
                        .h_full()
                        .w(px(24.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(muted)
                        .hover_fills_in_place()
                        .hover(move |style| style.text_color(foreground))
                        .tooltip(move |window, cx| {
                            crate::ui::tooltip(i18n::t(lang, "chrome.titlebar.popout"))
                                .build(window, cx)
                        })
                        .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                            if interaction::handle_tab(event, window, cx) {
                                return;
                            }
                            if interaction::is_activate_key(event) {
                                this.open_popout_current(window, cx);
                            }
                        }))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_popout_current(window, cx);
                        }))
                        .child(
                            Icon::empty()
                                .path(crate::ui::icon_path("square-arrow-out-up-right"))
                                .size(px(16.)),
                        ),
                )
                .child(
                    div()
                        .h_full()
                        .flex_1()
                        .window_control_area(WindowControlArea::Drag),
                );
        }
    } else {
        center = center.child(
            div()
                .h_full()
                .flex_1()
                .window_control_area(WindowControlArea::Drag),
        );
    }

    let mut bar = div()
        .id("qraft-titlebar")
        .test_support()
        .relative()
        .w_full()
        .h(px(TITLEBAR_HEIGHT))
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_center()
        .bg(background)
        .border_b_1()
        .border_color(border)
        // 标题栏按下永远不开始文本选择：窗口移动循环会吞掉 release，
        // 否则选区会跟着指针走。
        .on_mouse_down(MouseButton::Left, |_, _, cx| {
            GlobalState::suppress_text_selection(cx);
        })
        .child(center);

    // 左段：品牌 + 工具菜单栏（popout 不显示品牌）。
    if !is_popout {
        let mut left = div()
            .h_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(6.))
            .pl(px(12.))
            .pr(px(8.))
            .child(
                Icon::empty()
                    .path("brand/logo.svg")
                    .size(px(16.))
                    .text_color(foreground),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(foreground)
                    .child("Qraft"),
            );

        if show_menus {
            if is_markdown {
                left = left.child(menu_button_markdown_file(shell, cx));
            } else {
                left = left
                    .child(menu_button_file(shell, cx))
                    .child(menu_button_view(shell, cx));
            }
        }

        bar = bar.child(left);
    }

    bar.child(div().flex_1()).child(
        div()
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_row()
            .child(control_button(
                "window-minimize",
                i18n::t(lang, "chrome.window.minimize"),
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
                if maximized {
                    i18n::t(lang, "chrome.window.restore")
                } else {
                    i18n::t(lang, "chrome.window.maximize")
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
                i18n::t(lang, "chrome.window.close"),
                WindowControlArea::Close,
                IconName::WindowClose,
                theme.danger,
                theme.danger_active,
                theme.danger_foreground,
            )),
    )
}

/// 文本编辑器「文件」菜单（与 Tauri `useEditorWorkbenchMenus` 的可用项一致）。
#[allow(clippy::too_many_lines)]
fn menu_button_file(shell: &QraftShell, cx: &Context<QraftShell>) -> impl IntoElement {
    let lang = shell.lang();
    let muted = cx.theme().muted_foreground;
    let editor = shell.tool_view().cloned();
    let enabled = editor
        .as_ref()
        .is_some_and(|handle| handle.read(cx).editor_has_tabs());
    let dirty = editor
        .as_ref()
        .is_some_and(|handle| handle.read(cx).editor_any_dirty());
    let shortcut = |key: &str| shell.shortcut_value(key).to_string();
    let make = move |label: String,
                     combo: Option<String>,
                     icon: Option<&'static str>,
                     action: fn(&mut ToolView, &mut Window, &mut Context<ToolView>),
                     disabled: bool| {
        let handle = editor.clone();
        let on_click = move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
            if let Some(handle) = &handle {
                handle.update(cx, |view, cx| action(view, window, cx));
            }
        };
        // Tauri `MenubarShortcut`:快捷键右对齐、muted 小字;没有快捷键时退回普通项。
        let item = if let Some(combo) = combo {
            PopupMenuItem::element(move |_, cx| {
                let muted = cx.theme().muted_foreground;
                div()
                    .flex()
                    .w_full()
                    .items_center()
                    .gap(px(12.))
                    .child(div().child(label.clone()))
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(muted)
                            .child(combo.clone()),
                    )
            })
            .disabled(disabled)
            .on_click(on_click)
        } else {
            PopupMenuItem::new(label)
                .disabled(disabled)
                .on_click(on_click)
        };
        if let Some(icon) = icon {
            item.icon(
                Icon::empty()
                    .path(crate::ui::icon_path(icon))
                    .size(px(14.))
                    .text_color(muted),
            )
        } else {
            item
        }
    };

    let new_combo = shortcut("new_file");
    let open_combo = shortcut("open_file");
    let save_combo = shortcut("save_file");
    let save_all_combo = shortcut("save_all");
    let close_combo = shortcut("close_editor");
    let close_all_combo = shortcut("close_all_editors");
    let combo_or_none = |value: String| (!value.is_empty()).then_some(value);

    Button::new("titlebar-menu-file")
        .ghost()
        .compact()
        .h(px(24.))
        .text_size(px(12.))
        .label(i18n::t(lang, "tools.text_editor.menu_file"))
        .dropdown_menu(move |menu: PopupMenu, _window, _cx| {
            menu.item(make(
                i18n::t(lang, "tools.text_editor.menu_new").to_string(),
                combo_or_none(new_combo.clone()),
                Some("file-plus"),
                ToolView::editor_new_tab,
                false,
            ))
            .item(make(
                i18n::t(lang, "tools.text_editor.menu_open").to_string(),
                combo_or_none(open_combo.clone()),
                Some("folder-open"),
                ToolView::editor_open_file,
                false,
            ))
            .item(make(
                i18n::t(lang, "tools.text_editor.menu_open_folder").to_string(),
                None,
                Some("folder"),
                ToolView::editor_open_folder,
                false,
            ))
            .separator()
            .item(make(
                i18n::t(lang, "tools.text_editor.save").to_string(),
                combo_or_none(save_combo.clone()),
                None,
                ToolView::editor_save,
                !enabled,
            ))
            .item(make(
                i18n::t(lang, "tools.text_editor.save_all").to_string(),
                combo_or_none(save_all_combo.clone()),
                None,
                ToolView::editor_save_all,
                !dirty,
            ))
            .separator()
            .item(make(
                i18n::t(lang, "tools.text_editor.close").to_string(),
                combo_or_none(close_combo.clone()),
                None,
                ToolView::editor_close_active,
                !enabled,
            ))
            .item(make(
                i18n::t(lang, "tools.text_editor.close_all").to_string(),
                combo_or_none(close_all_combo.clone()),
                None,
                ToolView::editor_close_all,
                !enabled,
            ))
        })
        .on_open_change(|open, _window, cx| crate::ui::dropdown_menu_open_changed(*open, cx))
}

/// Markdown 编辑器「文件」菜单（对齐 Tauri `MarkdownEditor` 的 useToolMenus）。
#[allow(clippy::too_many_lines)] // 单条菜单链：每个动作一个 item
fn menu_button_markdown_file(shell: &QraftShell, cx: &Context<QraftShell>) -> impl IntoElement {
    let lang = shell.lang();
    let muted = cx.theme().muted_foreground;
    let view = shell.tool_view().cloned();
    let shortcut = |key: &str| shell.shortcut_value(key).to_string();
    let combo_or_none = |value: String| (!value.is_empty()).then_some(value);
    let make =
        move |label: String,
              combo: Option<String>,
              icon: Option<&'static str>,
              action: fn(&mut ToolView, &mut Window, &mut Context<ToolView>)| {
            let handle = view.clone();
            let on_click = move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                if let Some(handle) = &handle {
                    handle.update(cx, |view, cx| action(view, window, cx));
                }
            };
            let item = if let Some(combo) = combo {
                PopupMenuItem::element(move |_, cx| {
                    let muted = cx.theme().muted_foreground;
                    div()
                        .flex()
                        .w_full()
                        .items_center()
                        .gap(px(12.))
                        .child(div().child(label.clone()))
                        .child(div().flex_1())
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(muted)
                                .child(combo.clone()),
                        )
                })
                .on_click(on_click)
            } else {
                PopupMenuItem::new(label).on_click(on_click)
            };
            if let Some(icon) = icon {
                item.icon(
                    Icon::empty()
                        .path(crate::ui::icon_path(icon))
                        .size(px(14.))
                        .text_color(muted),
                )
            } else {
                item
            }
        };

    let new_combo = shortcut("new_file");
    let open_combo = shortcut("open_file");
    let save_combo = shortcut("save_file");
    let save_as_combo = shortcut("save_all");
    let close_combo = shortcut("close_editor");

    Button::new("titlebar-menu-markdown-file")
        .ghost()
        .compact()
        .h(px(24.))
        .text_size(px(12.))
        .label(i18n::t(lang, "tools.markdown_editor.menu_file"))
        .dropdown_menu(move |menu: PopupMenu, _window, _cx| {
            menu.item(make(
                i18n::t(lang, "tools.markdown_editor.menu_new").to_string(),
                combo_or_none(new_combo.clone()),
                Some("file-plus"),
                ToolView::markdown_new_document,
            ))
            .item(make(
                i18n::t(lang, "tools.markdown_editor.menu_open").to_string(),
                combo_or_none(open_combo.clone()),
                Some("folder-open"),
                ToolView::markdown_open_file,
            ))
            .separator()
            .item(make(
                i18n::t(lang, "tools.markdown_editor.menu_save").to_string(),
                combo_or_none(save_combo.clone()),
                Some("save"),
                ToolView::markdown_save,
            ))
            .item(make(
                i18n::t(lang, "tools.markdown_editor.menu_save_as").to_string(),
                combo_or_none(save_as_combo.clone()),
                Some("save-all"),
                ToolView::markdown_save_as,
            ))
            .separator()
            .item(make(
                i18n::t(lang, "tools.markdown_editor.export_html").to_string(),
                None,
                Some("file-code"),
                ToolView::markdown_export_html,
            ))
            .separator()
            .item(make(
                i18n::t(lang, "tools.markdown_editor.menu_close").to_string(),
                combo_or_none(close_combo.clone()),
                None,
                ToolView::markdown_close,
            ))
        })
        .on_open_change(|open, _window, cx| crate::ui::dropdown_menu_open_changed(*open, cx))
}

/// 文本编辑器「视图」菜单（Tauri 仅包含侧栏开关）。
fn menu_button_view(shell: &QraftShell, cx: &Context<QraftShell>) -> impl IntoElement {
    let lang = shell.lang();
    let editor = shell.tool_view().cloned();
    let sidebar_visible = editor
        .as_ref()
        .is_some_and(|handle| handle.read(cx).editor_sidebar_visible());
    let sidebar_label = if sidebar_visible {
        i18n::t(lang, "tools.text_editor.menu_hide_sidebar")
    } else {
        i18n::t(lang, "tools.text_editor.menu_show_sidebar")
    };
    let combo = shell.shortcut_value("toggle_editor_sidebar").to_string();
    let make = move |label: &'static str,
                     combo: String,
                     run: fn(&mut ToolView, &mut Window, &mut Context<ToolView>)| {
        let handle = editor.clone();
        let on_click = move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
            if let Some(handle) = &handle {
                handle.update(cx, |view, cx| run(view, window, cx));
            }
        };
        if combo.is_empty() {
            PopupMenuItem::new(label).on_click(on_click)
        } else {
            PopupMenuItem::element(move |_, cx| {
                let muted = cx.theme().muted_foreground;
                div()
                    .flex()
                    .w_full()
                    .items_center()
                    .gap(px(12.))
                    .child(div().child(label))
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(muted)
                            .child(combo.clone()),
                    )
            })
            .on_click(on_click)
        }
    };

    Button::new("titlebar-menu-view")
        .ghost()
        .compact()
        .h(px(24.))
        .text_size(px(12.))
        .label(i18n::t(lang, "tools.text_editor.menu_view"))
        .dropdown_menu(move |menu: PopupMenu, _window, _cx| {
            menu.item(make(
                sidebar_label,
                combo.clone(),
                |view: &mut ToolView, _window, cx| {
                    view.editor_toggle_sidebar(cx);
                },
            ))
            .separator()
            .item(make(
                i18n::t(lang, "chrome.editor_menu.fold"),
                "Ctrl+Shift+[".to_string(),
                |view: &mut ToolView, _window, cx| {
                    view.editor_fold_at_cursor(cx);
                },
            ))
            .item(make(
                i18n::t(lang, "chrome.editor_menu.unfold"),
                "Ctrl+Shift+]".to_string(),
                |view: &mut ToolView, _window, cx| {
                    view.editor_unfold_at_cursor(cx);
                },
            ))
            .item(make(
                i18n::t(lang, "chrome.editor_menu.fold_all"),
                "Ctrl+Alt+[".to_string(),
                |view: &mut ToolView, _window, cx| {
                    view.editor_fold_all(cx);
                },
            ))
            .item(make(
                i18n::t(lang, "chrome.editor_menu.unfold_all"),
                "Ctrl+Alt+]".to_string(),
                |view: &mut ToolView, _window, cx| {
                    view.editor_unfold_all(cx);
                },
            ))
        })
        .on_open_change(|open, _window, cx| crate::ui::dropdown_menu_open_changed(*open, cx))
}

/// 单个窗控按钮。命中区与图标都由平台负责，只有悬停/按下反馈是自绘的。
fn control_button(
    id: &'static str,
    label: &'static str,
    area: WindowControlArea,
    icon: IconName,
    hover_background: Hsla,
    active_background: Hsla,
    hover_foreground: Hsla,
) -> impl IntoElement {
    div()
        .id(id)
        .test_support()
        .role(gpui::Role::Button)
        .aria_label(label)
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
    use crate::ui::shell::QraftShell;
    use crate::ui::shell::WindowMode;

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
                            None,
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
