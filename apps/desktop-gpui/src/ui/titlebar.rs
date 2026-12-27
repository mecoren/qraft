//! 48px 自绘标题栏（Arke 式标题行）。
//!
//! - 左段：主窗品牌已移入全高侧栏的品牌行；这里只保留文本 / Markdown 编辑器
//!   的「文件 / 视图」菜单栏（工具自注册菜单的 GPUI 等价实现）。
//! - 中段：绝对居中显示当前工具图标 + 名称 + popout 按钮；两侧保留拖拽填充区。
//! - 右段：32×32、8px 圆角、2px 间距、右侧 8px 内缩的窗控组，交给平台命中
//!   测试（不注册 `on_click`）；最大化时额外补屏幕边缘命中区（`ui::caption`）。
//! - popout 窗口不显示 Qraft 品牌，只显示工具名与窗控，并保留底部发丝线。
//!
//! 拖拽区必须是窗控按钮的**兄弟**节点，不能把按钮包在拖拽区里，否则按钮
//! 点击会被窗口移动循环吞掉。

use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::menu::{DropdownMenu, PopupMenu, PopupMenuItem};
use gpui::component::{ActiveTheme, GlobalState, Icon, IconName, IconNamed as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ClickEvent, Context, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, WindowControlArea, div, px,
};

use crate::i18n;
use crate::ui::interaction;
use crate::ui::shell::QraftShell;
use crate::ui::tools::ToolView;

/// 标题行高度，与 Arke 的 `h_bar` 一致（侧栏品牌行同高，上下留白对齐）。
pub const TITLEBAR_HEIGHT: f32 = 48.;
/// 窗控按钮边长（正方形 32×32）。
pub const CONTROL_WIDTH: f32 = 32.;
pub const CONTROL_HEIGHT: f32 = 32.;
/// 窗控按钮圆角 / 间距 / 距窗口右缘的内缩。
pub const CONTROL_RADIUS: f32 = 8.;
pub const CONTROL_GAP: f32 = 2.;
pub const CONTROL_INSET: f32 = 8.;
/// 窗控组整体宽度（三个按钮 + 两个间距 + 右侧内缩），测试断言用。
#[cfg(test)]
const CAPTION_GROUP_WIDTH: f32 = CONTROL_WIDTH * 3. + CONTROL_GAP * 2. + CONTROL_INSET;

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

    // 中段：主窗绝对居中（两侧拖拽填充），popout 左对齐（与 Arke 标题行
    // 保持一致的左右拖拽填充结构）。
    let mut center = div()
        .absolute()
        .left(px(0.))
        .right(px(0.))
        .top(px(0.))
        .h(px(TITLEBAR_HEIGHT))
        .flex()
        .items_center()
        .when(is_popout, |this| this.pl(px(16.)));
    if show_tool && let Some(entry) = tool {
        let tool_chip = div()
            .id("titlebar-tool")
            .flex_shrink_0()
            .h_full()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(8.))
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
                    .text_size(gpui::rems(13.0 / 15.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(muted)
                    .hover(move |style| style.text_color(foreground))
                    .child(crate::catalog::name(entry, lang)),
            )
            .tooltip({
                let description = crate::catalog::description(entry, lang).to_string();
                move |window, cx| crate::ui::tooltip(description.clone()).build(window, cx)
            });
        if is_popout {
            center = center.child(tool_chip).child(drag_fill());
        } else {
            center = center
                .child(drag_fill())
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
                            this.child(interaction::focus_ring(theme.primary.opacity(0.6), 7.))
                        })
                        .flex_shrink_0()
                        .size(px(28.))
                        .rounded(px(6.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(muted)
                        .hover(move |style| style.bg(theme.secondary_hover).text_color(foreground))
                        .active(move |style| style.bg(theme.secondary_active))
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
                .child(drag_fill());
        }
    } else {
        center = center.child(drag_fill());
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
        // 主窗标题行下方紧接圆角纸面，由纸面留白分隔，不再画通栏底线；
        // popout 没有纸面，保留发丝线分隔标题行与内容。
        .when(is_popout, |this| this.border_b_1().border_color(border))
        // 标题栏按下永远不开始文本选择：窗口移动循环会吞掉 release，
        // 否则选区会跟着指针走。
        .on_mouse_down(MouseButton::Left, |_, _, cx| {
            GlobalState::suppress_text_selection(cx);
        })
        .child(center);

    // 左段：编辑器菜单栏（主窗品牌已移入全高侧栏的品牌行；popout 不显示品牌）。
    if !is_popout && show_menus {
        let mut left = div()
            .h_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(2.))
            .pl(px(8.));
        if is_markdown {
            left = left.child(menu_button_markdown_file(shell, cx));
        } else {
            left = left
                .child(menu_button_file(shell, cx))
                .child(menu_button_view(shell, cx));
        }
        bar = bar.child(left);
    }

    bar.child(div().flex_1()).child(
        div()
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(CONTROL_GAP))
            .pr(px(CONTROL_INSET))
            .child(control_button(
                "window-minimize",
                i18n::t(lang, "chrome.window.minimize"),
                WindowControlArea::Min,
                IconName::WindowMinimize,
                false,
                theme.secondary_hover,
                theme.secondary_active,
                muted,
                foreground,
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
                false,
                theme.secondary_hover,
                theme.secondary_active,
                muted,
                foreground,
            ))
            .child(control_button(
                "window-close",
                i18n::t(lang, "chrome.window.close"),
                WindowControlArea::Close,
                IconName::WindowClose,
                true,
                theme.danger,
                theme.danger_active,
                muted,
                theme.danger_foreground,
            )),
    )
}

/// 标题行拖拽填充区：窗口拖动 / 双击最大化由系统 `WM_NCHITTEST` 处理。
fn drag_fill() -> gpui::Div {
    div()
        .h_full()
        .flex_1()
        .window_control_area(WindowControlArea::Drag)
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
                            .text_size(gpui::rems(11.0 / 15.0))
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
        .h(px(28.))
        .text_size(gpui::rems(12.0 / 15.0))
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
                                .text_size(gpui::rems(11.0 / 15.0))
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
        .h(px(28.))
        .text_size(gpui::rems(12.0 / 15.0))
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
            .item(make(
                i18n::t(lang, "tools.markdown_editor.export_md").to_string(),
                None,
                Some("file-text"),
                ToolView::markdown_export_markdown,
            ))
            .item(make(
                i18n::t(lang, "tools.markdown_editor.copy_html_source").to_string(),
                None,
                Some("copy"),
                ToolView::markdown_copy_html,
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
                            .text_size(gpui::rems(11.0 / 15.0))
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
        .h(px(28.))
        .text_size(gpui::rems(12.0 / 15.0))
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
            .separator()
            .item(make(
                i18n::t(lang, "chrome.editor_menu.word_wrap"),
                String::new(),
                ToolView::editor_toggle_word_wrap,
            ))
        })
        .on_open_change(|open, _window, cx| crate::ui::dropdown_menu_open_changed(*open, cx))
}

/// 单个窗控按钮：与图标按钮同形的圆角方钮（不是 Windows 原生矩形）。
///
/// 点击命中区由平台 `WindowControlArea` 接管，这里只自绘悬停/按下底色、图标
/// 配色与最大化时贴屏幕边缘的额外命中区（`caption::edge_hit`）。
#[allow(clippy::too_many_arguments)]
fn control_button(
    id: &'static str,
    label: &'static str,
    area: WindowControlArea,
    icon: IconName,
    close: bool,
    hover_background: Hsla,
    active_background: Hsla,
    icon_color: Hsla,
    hover_icon_color: Hsla,
) -> impl IntoElement {
    // 指针落在贴屏幕边缘的额外命中区（按钮本体之外）时，关闭按钮图标同样按
    // 悬停态着色；状态由上一帧 `edge_hit` 写入。
    let base_icon_color = if close && crate::ui::caption::close_edge_hovered() {
        hover_icon_color
    } else {
        icon_color
    };
    div()
        .id(id)
        .group(id)
        .test_support()
        .role(gpui::Role::Button)
        .aria_label(label)
        .relative()
        .flex_shrink_0()
        .w(px(CONTROL_WIDTH))
        .h(px(CONTROL_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(CONTROL_RADIUS))
        .window_control_area(area)
        .hover(move |style| style.bg(hover_background))
        .active(move |style| style.bg(active_background))
        .child(crate::ui::caption::edge_hit(
            area,
            close,
            px(CONTROL_GAP),
            px(CONTROL_RADIUS),
        ))
        .child(
            gpui::svg()
                .path(icon.path())
                .flex_none()
                .size(px(16.))
                .text_color(base_icon_color)
                .group_hover(id, move |style| style.text_color(hover_icon_color)),
        )
}

#[cfg(test)]
mod tests {
    //! 无头几何断言：Windows 没有可用的 headless renderer，截图不能作为 CI
    //! 门禁；这里用 `try_find` 读真实布局 bounds，等价于 omnipass 的 D12 守卫。

    use gpui::test::TestWindowExt as _;
    use gpui::{AppContext as _, TestAppContext, WindowHandle, px, size};

    use super::{CAPTION_GROUP_WIDTH, CONTROL_HEIGHT, CONTROL_WIDTH, TITLEBAR_HEIGHT};
    use crate::state::prefs::PrefsStore;
    use crate::ui::shell::QraftShell;
    use crate::ui::shell::WindowMode;

    /// 打开离屏主窗口，返回 `Root` 句柄。
    fn open_shell(cx: &mut TestAppContext) -> WindowHandle<gpui::base::Root> {
        let dir = tempfile::tempdir().expect("tempdir");
        let prefs_path = dir.path().join("prefs.json");
        let shared = crate::ui::shell::test_shared(dir.path());
        cx.update(gpui::init);
        cx.open_window(size(px(1200.), px(800.)), move |window, cx| {
            let content = cx.new(|cx| {
                QraftShell::with_prefs(
                    PrefsStore::load(&prefs_path),
                    shared,
                    WindowMode::Main,
                    window,
                    cx,
                    None,
                )
            });
            gpui::base::Root::new(content, window, cx)
        })
    }

    #[gpui::test]
    fn titlebar_geometry_matches_contract(cx: &mut TestAppContext) {
        let handle = open_shell(cx);

        let _ = cx.update_window(handle.into(), |_, window, cx| {
            window.draw(cx).clear(cx);

            let window_width = window.bounds().size.width.as_f32();
            let sidebar_width = crate::ui::sidebar::SIDEBAR_WIDTH;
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
                (bar.origin.x.as_f32() - sidebar_width).abs() < 0.5,
                "titlebar must start at the sidebar's right edge, got {}",
                bar.origin.x.as_f32()
            );
            assert!(
                (bar.size.width.as_f32() - (window_width - sidebar_width)).abs() < 0.5,
                "titlebar must span the content column, got {} of {}",
                bar.size.width.as_f32(),
                window_width - sidebar_width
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
                let expected_top = (TITLEBAR_HEIGHT - CONTROL_HEIGHT) / 2.;
                assert!(
                    (bounds.origin.y.as_f32() - expected_top).abs() < 0.5,
                    "{name} must be vertically centered in the titlebar"
                );
            }

            assert!(
                minimize.origin.x < maximize.origin.x && maximize.origin.x < close.origin.x,
                "caption buttons must be ordered minimize → maximize → close"
            );
            assert!(
                (window_width - (close.origin.x.as_f32() + close.size.width.as_f32()) - 8.).abs()
                    < 0.5,
                "close must sit 8px inset from the window's right edge"
            );
            assert!(
                (window_width - minimize.origin.x.as_f32() - CAPTION_GROUP_WIDTH).abs() < 0.5,
                "caption group must span its buttons, gaps and trailing inset"
            );
        });
    }
}
