//! 编辑器工作区渲染：左栏卡片、Tab 栏、面包屑、状态栏、空态；查找替换浮层由
//! 编辑器组件内置绘制。

#![allow(
    clippy::too_many_lines,
    clippy::option_if_let_else,
    clippy::redundant_closure_for_method_calls
)] // 视图树按区域拆函数，回调保持闭包形态便于注入上下文

use std::path::Path;

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem};
use gpui::component::resizable::{h_resizable, resizable_panel};
use gpui::component::{ActiveTheme, Icon, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, TestSupportExt as _, Window, div, px,
};

use crate::i18n::{self, Lang};
use crate::ui::tools::{ToolView, config};
use qraft_editor_gpui::EditorTab as EditorTabView;

use super::{BatchClose, MarkdownViewMode, TextEditorView, markdown_preview, model, pickers};

/// 渲染整个编辑器工作区。
pub(super) fn render(
    view: &TextEditorView,
    lang: Lang,
    window: &Window,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let split = h_resizable("editor-split")
        .with_state(&view.resizable)
        .child(
            resizable_panel()
                .size(px(view.sidebar_width))
                .size_range(px(180.)..px(1200.))
                .visible(view.sidebar_visible)
                // 侧栏卡片右侧留 2px 缝隙，对齐 Tauri `gap-0.5`；分栏本身没有 gap。
                .child(div().h_full().w_full().pr(px(2.)).child(sidebar_card(
                    view,
                    lang,
                    window,
                    cx,
                ))),
        )
        .child(resizable_panel().child(main_card(view, lang, window, cx)));

    div()
        .id("text-editor")
        .key_context(crate::state::actions::EDITOR_KEY_CONTEXT)
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorNewTab, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.new_tab(window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorOpenFile, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.open_file(window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorSaveFile, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.save(window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorSaveAll, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.save_all(window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorCloseTab, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.close_active(window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorCloseAll, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.close_all(window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorToggleSidebar, _window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.toggle_sidebar(cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorFind, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.toggle_find(window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorReplace, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.open_replace(window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorGoto, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.open_goto_picker(window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView,
             _: &crate::state::actions::EditorGotoDefinition,
             _window,
             cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.goto_definition(cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView,
             _: &crate::state::actions::EditorRenameSymbol,
             window,
             cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.begin_rename_symbol(window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorNextTab, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.cycle_tab(true, window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorPrevTab, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.cycle_tab(false, window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorReopenClosed, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.reopen_closed(window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorNavBack, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.navigate_location(false, window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorNavForward, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.navigate_location(true, window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView,
             _: &crate::state::actions::EditorSelectNextOccurrence,
             window,
             cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.select_next_occurrence(window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView,
             _: &crate::state::actions::EditorSelectAllOccurrences,
             window,
             cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.select_all_occurrences(window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorDeleteLine, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.delete_line(window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView,
             _: &crate::state::actions::EditorDuplicateLine,
             window,
             cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.duplicate_line(window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorMoveLineUp, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.move_line(true, window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorMoveLineDown, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.move_line(false, window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorToggleComment, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.toggle_comment(window, cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorFold, _window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.fold_at_cursor(cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorUnfold, _window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.unfold_at_cursor(cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorFoldAll, _window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.fold_all(cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView, _: &crate::state::actions::EditorUnfoldAll, _window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.unfold_all(cx);
                }
            },
        ))
        .capture_key_down(cx.listener(
            |this: &mut ToolView, event: &gpui::KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                if key == "escape"
                    && let Some(view) = this.text_editor_mut()
                    && view.dismiss_overlay(window, cx)
                {
                    cx.stop_propagation();
                    return;
                }
                if let Some(view) = this.text_editor_mut() {
                    if view.picker.is_some() {
                        if matches!(key, "up" | "down")
                            && view.move_picker_selection(if key == "up" { -1 } else { 1 }, cx)
                        {
                            cx.stop_propagation();
                            return;
                        }
                        if key == "enter" {
                            view.confirm_picker_key(window, cx);
                            cx.stop_propagation();
                            return;
                        }
                    }
                    let modifiers = &event.keystroke.modifiers;
                    if modifiers.alt
                        && !modifiers.control
                        && !modifiers.shift
                        && !modifiers.platform
                        && let Ok(number) = key.parse::<usize>()
                        && (1..=9).contains(&number)
                    {
                        view.jump_to_tab_number(number, window, cx);
                        cx.stop_propagation();
                    }
                }
            },
        ))
        .on_key_down(cx.listener(
            |_this: &mut ToolView, _: &gpui::KeyDownEvent, window, cx| {
                cx.defer_in(window, |this, _window, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.refresh_bracket_highlight(cx);
                    }
                });
            },
        ))
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(|_this: &mut ToolView, _: &gpui::MouseDownEvent, window, cx| {
                cx.defer_in(window, |this, _window, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.refresh_bracket_highlight(cx);
                    }
                });
            }),
        )
        .relative()
        .flex()
        .h_full()
        .w_full()
        .bg(theme.background)
        .child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .p(px(1.))
                .child(split),
        )
        .when_some(
            pickers::render_picker(view, lang, window, cx),
            ParentElement::child,
        )
        .when_some(
            pickers::render_unsaved(view, lang, cx),
            ParentElement::child,
        )
        .into_any_element()
}

/// 左侧卡片：打开的编辑器 + 文件夹树。
fn sidebar_card(
    view: &TextEditorView,
    lang: Lang,
    window: &Window,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let dirty_count = view.tabs.iter().filter(|tab| tab.dirty).count();
    let mut header = div()
        .flex()
        .h(px(28.))
        .flex_shrink_0()
        .items_center()
        .gap(px(6.))
        .border_b_1()
        .border_color(theme.sidebar_border)
        .px(px(10.));
    header = header.child(
        div()
            .min_w_0()
            .flex_1()
            .truncate()
            .text_size(gpui::rems(12.0 / 15.0))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(theme.muted_foreground)
            .child(i18n::t(lang, "tools.text_editor.open_editors")),
    );
    if dirty_count > 0 {
        header = header.child(
            div()
                .flex_shrink_0()
                .rounded(px(6.))
                .bg(theme.sidebar_primary.opacity(0.15))
                .px(px(5.))
                .py(px(1.))
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.sidebar_primary)
                .child(i18n::t_with(
                    lang,
                    "tools.text_editor.dirty_badge",
                    &[("num", &dirty_count.to_string())],
                )),
        );
    }
    header = header
        .child(sidebar_action(
            "editor-sidebar-action-new",
            "file-plus",
            i18n::t(lang, "tools.text_editor.menu_new"),
            false,
            view.chrome_focus_handle("sidebar-new", cx),
            window,
            cx,
            |view, window, cx| view.new_tab(window, cx),
        ))
        .child(sidebar_action(
            "editor-sidebar-action-save-all",
            "save",
            i18n::t(lang, "tools.text_editor.save_all"),
            view.tabs.is_empty(),
            view.chrome_focus_handle("sidebar-save-all", cx),
            window,
            cx,
            |view, window, cx| view.save_all(window, cx),
        ))
        .child(sidebar_action(
            "editor-sidebar-action-close-all",
            "x",
            i18n::t(lang, "tools.text_editor.close_all"),
            view.tabs.is_empty(),
            view.chrome_focus_handle("sidebar-close-all", cx),
            window,
            cx,
            |view, window, cx| view.close_all(window, cx),
        ));

    let mut list = div().flex().flex_col().gap(px(1.)).p(px(6.));
    if view.tabs.is_empty() {
        list = list.child(
            div()
                .px(px(6.))
                .py(px(10.))
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "tools.text_editor.list_empty")),
        );
    }
    for (index, tab) in view.tabs.iter().enumerate() {
        let active = index == view.active;
        let tab_id = tab.id;
        let entity = cx.entity();
        let description = tab.path.as_ref().map_or_else(
            || tab.auto_title.clone().unwrap_or_default(),
            |path| {
                path.parent()
                    .map_or_else(String::new, |parent| parent.display().to_string())
            },
        );
        let selected = view.compare_selected.contains(&tab.id);
        let selected_count = view.compare_selected.len();
        let row_focus = view.chrome_focus_handle(format!("side-tab-{tab_id}"), cx);
        let row_focused = row_focus.is_focused(window);
        let row_focus_key = row_focus.clone();
        let row_title = tab.title.clone();
        list = list.child(
            div()
                .id(SharedString::from(format!("editor-side-tab-{}", tab.id)))
                .test_support()
                .role(gpui::Role::Button)
                .aria_label(row_title)
                .relative()
                .flex()
                .items_center()
                .gap(px(5.))
                .h(px(24.))
                .px(px(6.))
                .rounded(px(6.))
                .text_size(gpui::rems(12.0 / 15.0))
                .when(active, |this| this.bg(theme.sidebar_accent))
                .when(selected, |this| {
                    this.bg(theme.sidebar_primary.opacity(0.12))
                })
                .text_color(theme.sidebar_foreground)
                .hover(move |style| style.bg(theme.accent))
                .track_focus(&row_focus)
                .on_key_down(cx.listener(
                    move |this: &mut ToolView, event: &gpui::KeyDownEvent, window, cx| {
                        if crate::ui::interaction::handle_tab(event, window, cx) {
                            return;
                        }
                        if crate::ui::interaction::is_activate_key(event) {
                            cx.stop_propagation();
                            if let Some(view) = this.text_editor_mut() {
                                view.select_tab(index, window, cx);
                            }
                        }
                    },
                ))
                .when(row_focused, |this| {
                    this.child(crate::ui::interaction::focus_ring_inside(
                        theme.primary.opacity(0.6),
                        6.0,
                    ))
                })
                .on_click(cx.listener(
                    move |this: &mut ToolView, event: &gpui::ClickEvent, window, cx| {
                        if let Some(view) = this.text_editor_mut() {
                            let ctrl = matches!(
                                event,
                                gpui::ClickEvent::Mouse(mouse)
                                    if mouse.down.modifiers.control || mouse.down.modifiers.platform
                            );
                            if ctrl {
                                view.toggle_compare_selection(tab_id, window, cx);
                            } else {
                                window.focus(&row_focus_key, cx);
                                view.select_tab(index, window, cx);
                            }
                        }
                    },
                ))
                .on_drag(
                    TabDrag {
                        index,
                        title: tab.title.clone().into(),
                    },
                    |drag: &TabDrag, _, _, cx| {
                        cx.new(|_| TabDragGhost {
                            title: drag.title.clone(),
                        })
                    },
                )
                .on_drop(
                    cx.listener(move |this: &mut ToolView, drag: &TabDrag, _window, cx| {
                        if let Some(view) = this.text_editor_mut() {
                            view.move_tab(drag.index, index, cx);
                        }
                    }),
                )
                .context_menu(crate::ui::gated_context_menu(move |menu, _window, _cx| {
                    sidebar_tab_menu(menu, entity.clone(), tab_id, selected_count)
                }))
                .child(div().flex_shrink_0().w(px(7.)).child(if tab.dirty {
                    div()
                        .size(px(6.))
                        .rounded_full()
                        .bg(theme.sidebar_primary)
                        .into_any_element()
                } else {
                    div().into_any_element()
                }))
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path("file"))
                        .size(px(13.))
                        .text_color(theme.muted_foreground),
                )
                .child(div().flex_1().min_w_0().truncate().child(tab.title.clone()))
                .when(!description.is_empty(), |this| {
                    this.child(
                        div()
                            .max_w(px(90.))
                            .truncate()
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(theme.muted_foreground)
                            .child(description),
                    )
                })
                .when(tab.pinned, |this| {
                    this.child(
                        Icon::empty()
                            .path(crate::ui::icon_path("pin"))
                            .size(px(11.))
                            .text_color(theme.sidebar_primary),
                    )
                })
                .child(
                    div()
                        .id(SharedString::from(format!("editor-side-close-{}", tab.id)))
                        .test_support()
                        .role(gpui::Role::Button)
                        .aria_label(i18n::t(lang, "tools.text_editor.close"))
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .justify_center()
                        .size(px(16.))
                        .rounded(px(6.))
                        .text_color(theme.muted_foreground)
                        .hover(move |style| {
                            style.bg(theme.danger).text_color(theme.danger_foreground)
                        })
                        .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                            cx.stop_propagation();
                            if let Some(view) = this.text_editor_mut() {
                                view.request_close(tab_id, window, cx);
                            }
                        }))
                        .child("×"),
                ),
        );
    }

    div()
        .id("editor-sidebar")
        .h_full()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(6.))
        .border_1()
        .border_color(theme.sidebar_border)
        .bg(theme.sidebar)
        .child(header)
        .child(
            div()
                .id("editor-open-editors-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(list),
        )
        .when_some(folder_section(view, lang, cx), ParentElement::child)
        .when_some(compare_section(view, lang, cx), ParentElement::child)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)] // 图标按钮的 id/图标/标签/禁用/焦点/窗口/上下文/动作各自独立
fn sidebar_action(
    id: &'static str,
    icon: &'static str,
    label: &'static str,
    disabled: bool,
    focus: gpui::FocusHandle,
    window: &Window,
    cx: &Context<ToolView>,
    action: fn(&mut TextEditorView, &mut Window, &mut Context<ToolView>),
) -> AnyElement {
    let theme = cx.theme();
    let focused = focus.is_focused(window);
    let click_focus = focus.clone();
    let key_focus = focus;
    let aria_label = label.to_string();
    div()
        .id(id)
        .test_support()
        .role(gpui::Role::Button)
        .aria_label(aria_label)
        .relative()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .size(px(18.))
        .rounded(px(6.))
        .when(disabled, |this| this.opacity(0.3))
        .when(!disabled, |this| {
            this.hover(move |style| style.bg(theme.accent))
        })
        .track_focus(&key_focus)
        .on_key_down(cx.listener(
            move |this: &mut ToolView, event: &gpui::KeyDownEvent, window, cx| {
                if crate::ui::interaction::handle_tab(event, window, cx) {
                    return;
                }
                if crate::ui::interaction::is_activate_key(event) {
                    cx.stop_propagation();
                    if !disabled && let Some(view) = this.text_editor_mut() {
                        window.focus(&key_focus, cx);
                        action(view, window, cx);
                    }
                }
            },
        ))
        .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
            if !disabled && let Some(view) = this.text_editor_mut() {
                window.focus(&click_focus, cx);
                action(view, window, cx);
            }
        }))
        .when(focused, |this| {
            this.child(crate::ui::interaction::focus_ring_inside(
                theme.primary.opacity(0.6),
                6.0,
            ))
        })
        .child(
            Icon::empty()
                .path(crate::ui::icon_path(icon))
                .size(px(13.))
                .text_color(theme.muted_foreground),
        )
        .into_any_element()
}

/// 文件夹树分组（多根、懒加载）。
fn folder_section(view: &TextEditorView, lang: Lang, cx: &Context<ToolView>) -> Option<AnyElement> {
    if view.folder_tree.roots().is_empty() {
        return None;
    }
    let theme = cx.theme();
    let rows = view.folder_tree.visible_rows();
    let mut list = div().flex().flex_col().gap(px(1.)).p(px(6.));
    for row in &rows {
        let click_path = row.path.clone();
        let menu_path = row.path.clone();
        let close_path = row.path.clone();
        let is_dir = row.is_dir;
        let name = row.name.clone();
        let menu_name = row.name.clone();
        let is_root = row.is_root;
        let entity = cx.entity();
        let active = view
            .active_tab()
            .and_then(|tab| tab.path.as_ref())
            .is_some_and(|active_path| active_path == &row.path);
        list = list.child(
            div()
                .id(SharedString::from(format!(
                    "editor-tree-{}",
                    click_path.display()
                )))
                .flex()
                .items_center()
                .gap(px(4.))
                .h(px(22.))
                .pl(px(10.0_f32.mul_add(
                    f32::from(u16::try_from(row.depth).unwrap_or(0)),
                    6.0,
                )))
                .pr(px(6.))
                .rounded(px(6.))
                .text_size(gpui::rems(12.0 / 15.0))
                .when(active, |this| this.bg(theme.sidebar_accent))
                .text_color(theme.sidebar_foreground)
                .hover(move |style| style.bg(theme.accent))
                .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.toggle_folder_row(click_path.clone(), is_dir, window, cx);
                    }
                }))
                .context_menu(crate::ui::gated_context_menu(move |menu, _window, _cx| {
                    tree_menu(
                        menu,
                        entity.clone(),
                        menu_path.clone(),
                        &menu_name,
                        is_dir,
                        is_root,
                    )
                }))
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path(if is_dir {
                            if row.expanded {
                                "chevron-down"
                            } else {
                                "chevron-right"
                            }
                        } else {
                            "file"
                        }))
                        .size(px(12.))
                        .text_color(theme.muted_foreground),
                )
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path(if is_dir {
                            if row.expanded {
                                "folder-open"
                            } else {
                                "folder"
                            }
                        } else {
                            "file"
                        }))
                        .size(px(13.))
                        .text_color(theme.muted_foreground),
                )
                .child(div().flex_1().min_w_0().truncate().child(name))
                .when(is_root, |this| {
                    this.child(
                        div()
                            .id(SharedString::from(format!(
                                "editor-tree-close-{}",
                                row.path.display()
                            )))
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(16.))
                            .rounded(px(6.))
                            .text_color(theme.muted_foreground)
                            .hover(move |style| {
                                style.bg(theme.danger).text_color(theme.danger_foreground)
                            })
                            .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                                cx.stop_propagation();
                                if let Some(view) = this.text_editor_mut() {
                                    view.close_folder_root(&close_path, cx);
                                }
                            }))
                            .child("×"),
                    )
                }),
        );
    }

    Some(
        div()
            .flex_shrink_0()
            .border_t_1()
            .border_color(theme.sidebar_border)
            .child(
                div()
                    .flex()
                    .h(px(26.))
                    .items_center()
                    .justify_between()
                    .px(px(10.))
                    .text_size(gpui::rems(12.0 / 15.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.muted_foreground)
                    .child(i18n::t(lang, "tools.text_editor.folder_section"))
                    .child(
                        div()
                            .rounded(px(6.))
                            .bg(theme.sidebar_primary.opacity(0.15))
                            .px(px(5.))
                            .text_color(theme.sidebar_primary)
                            .child(view.folder_tree.roots().len().to_string()),
                    ),
            )
            .child(
                div()
                    .id("editor-folder-tree-scroll")
                    .max_h(px(320.))
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(list),
            )
            .into_any_element(),
    )
}

/// 右侧主卡片：Tab 栏 + 面包屑 + 编辑器 + 状态栏。
fn main_card(
    view: &TextEditorView,
    lang: Lang,
    window: &Window,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let body = if view.active_compare.is_some() {
        super::compare::render(view, lang, cx)
    } else if view.tabs.is_empty() {
        empty_state(lang, cx)
    } else if let Some(tab) = view.active_tab() {
        if let Some(large) = tab.large_file.as_ref() {
            super::large_file::render(tab, large, lang, cx)
        } else if tab.language == "markdown" {
            match tab.md_view_mode {
                MarkdownViewMode::Edit => editor_body(view, tab, cx),
                MarkdownViewMode::Preview => {
                    markdown_preview::render(tab, &view.md_preview_scroll, cx)
                }
                MarkdownViewMode::Split => config::split_ratio(
                    "editor-md-split",
                    config::viewport_size(window).0,
                    50.0,
                    editor_body(view, tab, cx),
                    markdown_preview::render(tab, &view.md_preview_scroll, cx),
                    cx,
                ),
            }
        } else {
            editor_body(view, tab, cx)
        }
    } else {
        div().into_any_element()
    };

    let mut card = div()
        .h_full()
        .w_full()
        .min_w_0()
        .min_h_0()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .child(tabs_bar(view, lang, window, cx))
        .when(
            view.active_compare.is_none() && !view.active_tab().is_some_and(|tab| tab.is_large()),
            |this| this.child(breadcrumb(view, lang, cx)),
        )
        .when_some(external_banner(view, lang, cx), ParentElement::child)
        .when_some(view.error.as_ref(), |this, error| {
            this.child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .border_b_1()
                    .border_color(theme.danger)
                    .bg(theme.danger.opacity(0.1))
                    .px(px(10.))
                    .py(px(4.))
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.danger)
                    .child(error.clone()),
            )
        })
        .child(div().flex().flex_1().min_h_0().min_w_0().child(body));
    if view.active_compare.is_none() && !view.active_tab().is_some_and(|tab| tab.is_large()) {
        card = card.child(status_bar(view, lang, window, cx));
    }
    if let Some(status) = view.status.as_ref() {
        card = card.child(
            div()
                .flex_shrink_0()
                .border_t_1()
                .border_color(theme.border)
                .bg(theme.sidebar_accent)
                .px(px(10.))
                .py(px(3.))
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(status.clone()),
        );
    }
    card.into_any_element()
}

/// 编辑器主区：由编辑器组件统一渲染画布、吸顶标题与 Minimap。
fn editor_body(
    view: &TextEditorView,
    tab: &super::EditorTab,
    cx: &Context<ToolView>,
) -> AnyElement {
    let entity = cx.entity();
    div()
        .id("editor-canvas-host")
        .test_support()
        .relative()
        .flex_1()
        .h_full()
        .min_w_0()
        .min_h_0()
        .child(super::editor_element(tab, view.editor_font_size, &entity))
        .into_any_element()
}

/// 拖拽中的 Tab 载荷（拖影与落点都用它定位）。
#[derive(Clone)]
struct TabDrag {
    index: usize,
    title: SharedString,
}

/// Tab 拖影：跟随指针的小标签。
struct TabDragGhost {
    title: SharedString,
}

impl gpui::Render for TabDragGhost {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(8.))
            .py(px(3.))
            .rounded(px(6.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().popover)
            .text_size(gpui::rems(12.0 / 15.0))
            .text_color(cx.theme().foreground)
            .child(self.title.clone())
    }
}

fn tabs_bar(
    view: &TextEditorView,
    lang: Lang,
    window: &Window,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let mut scroll = div()
        .id("editor-tabs")
        .role(gpui::Role::TabList)
        .aria_label(i18n::t(lang, "tools.text_editor.tabs_aria"))
        .flex()
        .h_full()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(px(1.))
        .overflow_x_scroll()
        .track_scroll(&view.tabs_scroll)
        .px(px(1.));
    let order = view.display_order();
    if let Some(active_tab) = view.active_tab() {
        if view.tab_scroll_target.get() != Some(active_tab.id)
            && let Some(position) = order.iter().position(|&index| index == view.active)
        {
            view.tabs_scroll.scroll_to_item(position);
            view.tab_scroll_target.set(Some(active_tab.id));
        }
    } else if view.active_compare.is_none() {
        view.tab_scroll_target.set(None);
    }
    if order.is_empty() {
        scroll = scroll.child(
            div()
                .px(px(8.))
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "tools.text_editor.no_open_editors")),
        );
    }
    for index in order {
        let tab = &view.tabs[index];
        let active = index == view.active;
        let tab_id = tab.id;
        let entity = cx.entity();
        let tab_focus = view.chrome_focus_handle(format!("tab-{tab_id}"), cx);
        let tab_focused = tab_focus.is_focused(window);
        let close_focus = view.chrome_focus_handle(format!("tab-close-{tab_id}"), cx);
        let close_focused = close_focus.is_focused(window);
        let close_entity = cx.entity();
        let select_focus = tab_focus.clone();
        let key_focus = tab_focus;
        let aria_title = tab.title.clone();
        let mut item = EditorTabView::new(
            format!("editor-tab-{}", tab.id),
            tab.title.clone(),
        )
        .close_id(format!("editor-tab-close-{}", tab.id))
        .icon(crate::ui::icon_path("file"))
        .active(active)
        .dirty(tab.dirty)
        .pinned(tab.pinned)
        .on_select(cx.listener(move |this: &mut ToolView, _, window, cx| {
            window.focus(&select_focus, cx);
            if let Some(view) = this.text_editor_mut() {
                view.select_tab(index, window, cx);
            }
        }))
        .on_close(cx.listener(move |this: &mut ToolView, _, window, cx| {
            if let Some(view) = this.text_editor_mut() {
                view.request_close(tab_id, window, cx);
            }
        }))
        .on_middle_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
            if let Some(view) = this.text_editor_mut() {
                view.request_close(tab_id, window, cx);
            }
        }))
        .close_focus(close_focus, close_focused, move |window, cx| {
            close_entity.update(cx, |this, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.request_close(tab_id, window, cx);
                }
            });
        });
        if tab.is_large() {
            item = item.badge(i18n::t(lang, "tools.text_editor.large_badge").to_string());
        }
        let item = item
            .render(cx)
            .test_support()
            .role(gpui::Role::Tab)
            .aria_selected(active)
            .aria_label(aria_title)
            .track_focus(&key_focus)
            .on_key_down(cx.listener(
                move |this: &mut ToolView, event: &gpui::KeyDownEvent, window, cx| {
                    if crate::ui::interaction::handle_tab(event, window, cx) {
                        return;
                    }
                    if crate::ui::interaction::is_activate_key(event) {
                        cx.stop_propagation();
                        if let Some(view) = this.text_editor_mut() {
                            view.select_tab(index, window, cx);
                        }
                    }
                },
            ))
            .when(tab_focused, |this| {
                this.child(crate::ui::interaction::focus_ring_inside(
                    theme.primary.opacity(0.6),
                    6.0,
                ))
            })
            .on_drag(
                TabDrag {
                    index,
                    title: tab.title.clone().into(),
                },
                |drag: &TabDrag, _, _, cx| {
                    cx.new(|_| TabDragGhost {
                        title: drag.title.clone(),
                    })
                },
            )
            .on_drop(
                cx.listener(move |this: &mut ToolView, drag: &TabDrag, _window, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.move_tab(drag.index, index, cx);
                    }
                }),
            )
            .context_menu(crate::ui::gated_context_menu(move |menu, _window, _cx| {
                tab_context_menu(menu, entity.clone(), tab_id, index)
            }));
        scroll = scroll.child(item);
    }

    for pair in &view.compares {
        let id = pair.id;
        let active = view.active_compare == Some(id);
        let (left, right) = view.compare_titles(id);
        let item = EditorTabView::new(
            format!("editor-compare-tab-{id}"),
            format!("{left} ⟷ {right}"),
        )
        .close_id(format!("editor-compare-tab-close-{id}"))
        .icon(crate::ui::icon_path("git-compare-arrows"))
        .active(active)
        .on_select(cx.listener(move |this: &mut ToolView, _, _, cx| {
            if let Some(view) = this.text_editor_mut() {
                view.activate_compare(id, cx);
            }
        }))
        .on_close(cx.listener(move |this: &mut ToolView, _, _, cx| {
            if let Some(view) = this.text_editor_mut() {
                view.close_compare(id, cx);
            }
        }))
        .on_middle_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
            if let Some(view) = this.text_editor_mut() {
                view.close_compare(id, cx);
            }
        }))
        .render(cx);
        scroll = scroll.child(item);
    }

    let mut bar = div()
        .flex()
        .h(px(32.))
        .flex_shrink_0()
        .items_center()
        .border_b_1()
        .border_color(theme.border)
        .bg(theme.secondary)
        .child(scroll);
    if !view.tabs.is_empty() || !view.compares.is_empty() {
        let entity = cx.entity();
        let tabs: Vec<(u64, String, bool)> = view
            .display_order()
            .into_iter()
            .map(|index| {
                let tab = &view.tabs[index];
                let title = if tab.dirty {
                    format!("• {}", tab.title)
                } else {
                    tab.title.clone()
                };
                (tab.id, title, tab.pinned)
            })
            .collect();
        bar = bar.child(
            Button::new("editor-tabs-overflow")
                .ghost()
                .compact()
                .h(px(26.))
                .w(px(24.))
                .accessibility_label(i18n::t(lang, "tools.text_editor.tabs_overflow_aria"))
                .icon(
                    Icon::empty()
                        .path(crate::ui::icon_path("chevron-down"))
                        .size(px(12.)),
                )
                .dropdown_menu(move |menu: PopupMenu, _window, _cx| {
                    let mut menu = menu;
                    for (id, title, _pinned) in &tabs {
                        let entity = entity.clone();
                        let id = *id;
                        menu = menu.item(PopupMenuItem::new(title.clone()).on_click(
                            move |_, window, cx| {
                                entity.update(cx, |tool, cx| {
                                    if let Some(view) = tool.text_editor_mut() {
                                        view.select_tab_id(id, window, cx);
                                    }
                                });
                            },
                        ));
                    }
                    menu
                }).on_open_change(|open, _window, cx| crate::ui::dropdown_menu_open_changed(*open, cx)),
        );
    }
    bar.into_any_element()
}

fn breadcrumb(view: &TextEditorView, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let Some(tab) = view.active_tab() else {
        return div().h(px(0.)).into_any_element();
    };
    let mut crumb = div()
        .flex()
        .h(px(26.))
        .flex_shrink_0()
        .items_center()
        .gap(px(3.))
        .border_b_1()
        .border_color(theme.border)
        .px(px(10.))
        .text_size(gpui::rems(12.0 / 15.0))
        .overflow_hidden();
    if let Some(path) = tab.path.as_ref() {
        let segments = split_path(path);
        let last_index = segments.len().saturating_sub(1);
        for (index, segment) in segments.into_iter().enumerate() {
            if index > 0 {
                crumb = crumb.child(
                    Icon::empty()
                        .path(crate::ui::icon_path("chevron-right"))
                        .size(px(10.))
                        .text_color(theme.muted_foreground),
                );
            }
            let last = index == last_index;
            crumb = crumb.child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(if last {
                        gpui::FontWeight::MEDIUM
                    } else {
                        gpui::FontWeight::NORMAL
                    })
                    .text_color(if last {
                        theme.foreground
                    } else {
                        theme.muted_foreground
                    })
                    .child(segment),
            );
        }
    } else {
        crumb = crumb.child(
            div()
                .min_w_0()
                .truncate()
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme.foreground)
                .child(tab.title.clone()),
        );
    }
    if tab.language == "markdown" {
        crumb = crumb
            .child(div().flex_1())
            .child(markdown_mode_switch(tab, lang, cx));
    }
    crumb.into_any_element()
}

/// Markdown 标签的「编辑 / 分屏 / 预览」分段控件。
fn markdown_mode_switch(
    tab: &super::EditorTab,
    lang: Lang,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let tab_id = tab.id;
    let options = [
        (
            MarkdownViewMode::Edit,
            "edit",
            "pencil",
            "tools.text_editor.md_view_edit",
        ),
        (
            MarkdownViewMode::Split,
            "split",
            "columns-2",
            "tools.text_editor.md_view_split",
        ),
        (
            MarkdownViewMode::Preview,
            "preview",
            "eye",
            "tools.text_editor.md_view_preview",
        ),
    ];
    let mut group = div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(5.))
        .bg(theme.muted);
    for (mode, id, icon, key) in options {
        let label = i18n::t(lang, key);
        let selected = tab.md_view_mode == mode;
        let title = i18n::t_with(
            lang,
            "tools.text_editor.md_view_title",
            &[("label", label)],
        );
        group = group.child(
            div()
                .id(gpui::SharedString::from(format!("editor-md-mode-{id}")))
                .test_support()
                .role(gpui::Role::Tab)
                .aria_label(title)
                .aria_selected(selected)
                .flex()
                .items_center()
                .gap(px(4.))
                .h(px(20.))
                .px(px(6.))
                .rounded(px(4.))
                .cursor_pointer()
                .text_size(gpui::rems(11.0 / 15.0))
                .text_color(if selected {
                    theme.foreground
                } else {
                    theme.muted_foreground
                })
                .when(selected, |this| this.bg(theme.background))
                .when(!selected, |this| {
                    this.hover(move |style| style.text_color(theme.foreground))
                })
                .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.set_markdown_view_mode(tab_id, mode, window, cx);
                    }
                }))
                .child(Icon::empty().path(crate::ui::icon_path(icon)).size(px(11.)))
                .child(label),
        );
    }
    group.into_any_element()
}

fn external_banner(
    view: &TextEditorView,
    lang: Lang,
    cx: &Context<ToolView>,
) -> Option<AnyElement> {
    let tab = view.active_tab()?;
    let (hint_key, modified) = if tab.disk_deleted {
        ("tools.text_editor.external_deleted_hint", false)
    } else if tab.disk_changed {
        ("tools.text_editor.external_modified_hint", true)
    } else {
        return None;
    };
    let theme = cx.theme();
    let name = tab.title.clone();
    let mut bar = div()
        .flex()
        .flex_wrap()
        .flex_shrink_0()
        .items_center()
        .gap(px(8.))
        .border_b_1()
        .border_color(theme.warning)
        .bg(theme.warning.opacity(0.12))
        .px(px(10.))
        .py(px(4.))
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(theme.foreground)
        .child(i18n::t_with(lang, hint_key, &[("title", &name)]))
        .child(
            Button::new("editor-overwrite")
                .small()
                .primary()
                .label(i18n::t(lang, "tools.text_editor.modified_overwrite"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.overwrite_active(window, cx);
                    }
                })),
        );
    if modified {
        bar = bar.child(
            Button::new("editor-reload")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.text_editor.modified_reload"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.reload_active(window, cx);
                    }
                })),
        );
    }
    Some(bar.into_any_element())
}

fn status_bar(
    view: &TextEditorView,
    lang: Lang,
    window: &Window,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let Some(tab) = view.active_tab() else {
        return div()
            .h(px(22.))
            .flex_shrink_0()
            .border_t_1()
            .border_color(theme.input)
            .into_any_element();
    };
    // 状态栏热路径：只读缓存的 SharedString / 文档指标，不整篇复制或逐字扫描。
    let (chars, selected, line, column, eol, size) = match tab.editor.as_ref() {
        Some(editor) => {
            let state = editor.read(cx);
            let range = state.selected_range();
            let selected = if range.is_empty() {
                0
            } else {
                state
                    .value()
                    .get(range)
                    .map_or(0, |slice| slice.chars().count())
            };
            let position = state.cursor_position();
            (
                state.document_char_count(),
                selected,
                position.line + 1,
                position.character + 1,
                model::Eol::from_editor(state.document_eol()),
                state.document_byte_len(),
            )
        }
        None => (0, 0, 1, 1, model::Eol::Lf, 0),
    };
    let indent = tab.indent_override.unwrap_or(view.global_indent);
    let diagnostics = tab.editor.as_ref().map_or_else(Vec::new, |editor| {
        tab.cached_diagnostics(editor, cx)
    });
    let diagnostics_label = diagnostics.first().map_or_else(String::new, |first| {
        format!(
            "{} diagnostics · line {}:{} {}",
            diagnostics.len(),
            first.line + 1,
            first.column + 1,
            first.message
        )
    });

    let item = |id: &'static str,
                text: String,
                aria: &'static str,
                focus: gpui::FocusHandle,
                cx: &Context<ToolView>,
                action: fn(&mut TextEditorView, &mut Window, &mut Context<ToolView>)| {
        let focused = focus.is_focused(window);
        let click_focus = focus.clone();
        let key_focus = focus;
        div()
            .id(id)
            .test_support()
            .role(gpui::Role::Button)
            .aria_label(aria)
            .relative()
            .flex_shrink_0()
            .whitespace_nowrap()
            .rounded(px(6.))
            .px(px(4.))
            .py(px(1.))
            .hover(move |style| style.bg(theme.accent))
            .track_focus(&key_focus)
            .on_key_down(cx.listener(
                move |this: &mut ToolView, event: &gpui::KeyDownEvent, window, cx| {
                    if crate::ui::interaction::handle_tab(event, window, cx) {
                        return;
                    }
                    if crate::ui::interaction::is_activate_key(event) {
                        cx.stop_propagation();
                        if let Some(view) = this.text_editor_mut() {
                            window.focus(&key_focus, cx);
                            action(view, window, cx);
                        }
                    }
                },
            ))
            .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    window.focus(&click_focus, cx);
                    action(view, window, cx);
                }
            }))
            .when(focused, |this| {
                this.child(crate::ui::interaction::focus_ring_inside(
                    theme.primary.opacity(0.6),
                    6.0,
                ))
            })
            .child(text)
    };

    div()
        .flex()
        .h(px(22.))
        .flex_shrink_0()
        .items_center()
        .justify_end()
        .gap(px(8.))
        .border_t_1()
        .border_color(theme.input)
        .px(px(8.))
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(theme.muted_foreground)
        .child(div().flex_1())
        .when(!diagnostics.is_empty(), |this| {
            this.child(
                div()
                    .id("editor-diagnostics-badge")
                    .test_support()
                    .role(gpui::Role::Alert)
                    .aria_label(diagnostics_label)
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .rounded(px(6.))
                    .px(px(4.))
                    .py(px(1.))
                    .text_color(theme.danger)
                    .child(format!("⚠ {}", diagnostics.len())),
            )
        })
        .child(i18n::t_with(
            lang,
            "chrome.code_editor.char_count",
            &[("count", &chars.to_string())],
        ))
        .when(selected > 0, |this| {
            this.child(i18n::t_with(
                lang,
                "chrome.code_editor.selected",
                &[("count", &selected.to_string())],
            ))
        })
        .child(item(
            "editor-status-pos",
            i18n::t_with(
                lang,
                "chrome.code_editor.status_pos",
                &[("line", &line.to_string()), ("column", &column.to_string())],
            ),
            i18n::t(lang, "tools.text_editor.status_pos_aria"),
            view.chrome_focus_handle("status-pos", cx),
            cx,
            |view, window, cx| view.open_goto_picker(window, cx),
        ))
        .child(item(
            "editor-status-indent",
            if indent.insert_spaces {
                i18n::t_with(
                    lang,
                    "chrome.code_editor.indent_label",
                    &[("size", &indent.tab_size.to_string())],
                )
            } else {
                i18n::t(lang, "chrome.code_editor.indent_label_tabs").to_string()
            },
            i18n::t(lang, "tools.text_editor.status_indent_aria"),
            view.chrome_focus_handle("status-indent", cx),
            cx,
            |view, window, cx| view.open_indent_picker(window, cx),
        ))
        .child(item(
            "editor-status-encoding",
            model::encoding_label(&tab.encoding).to_string(),
            i18n::t(lang, "tools.text_editor.status_encoding_aria"),
            view.chrome_focus_handle("status-encoding", cx),
            cx,
            |view, window, cx| view.open_encoding_picker(super::EncodingMode::Change, window, cx),
        ))
        .child(item(
            "editor-status-eol",
            eol.label().to_string(),
            i18n::t(lang, "tools.text_editor.status_eol_aria"),
            view.chrome_focus_handle("status-eol", cx),
            cx,
            |view, window, cx| view.open_eol_picker(window, cx),
        ))
        .child(
            div()
                .flex_shrink_0()
                .whitespace_nowrap()
                .child(model::format_bytes(u64::try_from(size).unwrap_or(0))),
        )
        .child({
            let lang_focus = view.chrome_focus_handle("status-language", cx);
            let lang_focused = lang_focus.is_focused(window);
            let click_focus = lang_focus.clone();
            let key_focus = lang_focus;
            div()
                .id("editor-language-badge")
                .test_support()
                .role(gpui::Role::Button)
                .aria_label(i18n::t(lang, "tools.text_editor.select_language_mode"))
                .relative()
                .flex_shrink_0()
                .whitespace_nowrap()
                .flex()
                .items_center()
                .gap(px(4.))
                .rounded(px(6.))
                .px(px(4.))
                .py(px(1.))
                .hover(move |style| style.bg(theme.accent))
                .track_focus(&key_focus)
                .on_key_down(cx.listener(
                    move |this: &mut ToolView, event: &gpui::KeyDownEvent, window, cx| {
                        if crate::ui::interaction::handle_tab(event, window, cx) {
                            return;
                        }
                        if crate::ui::interaction::is_activate_key(event) {
                            cx.stop_propagation();
                            if let Some(view) = this.text_editor_mut() {
                                window.focus(&key_focus, cx);
                                view.open_language_picker(window, cx);
                            }
                        }
                    },
                ))
                .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        window.focus(&click_focus, cx);
                        view.open_language_picker(window, cx);
                    }
                }))
                .when(lang_focused, |this| {
                    this.child(crate::ui::interaction::focus_ring_inside(
                        theme.primary.opacity(0.6),
                        6.0,
                    ))
                })
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path(language_badge_icon(&tab.language)))
                        .size(px(12.))
                        .text_color(theme.muted_foreground),
                )
                .child(model::language_label(&tab.language).to_string())
        })
        .into_any_element()
}

/// 状态栏语言徽标图标（Lucide 无各语言品牌图标，按语系取通用文件图标）。
fn language_badge_icon(language: &str) -> &'static str {
    match language {
        "plaintext" | "markdown" => "file-text",
        "json" | "yaml" | "toml" | "ini" => "file-braces",
        "shell" | "bat" => "file-terminal",
        _ => "file-code",
    }
}

fn empty_state(lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex()
        .h_full()
        .w_full()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(12.))
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(theme.muted_foreground)
        .child(
            Icon::empty()
                .path(crate::ui::icon_path("file-plus"))
                .size(px(40.))
                .text_color(theme.muted_foreground.opacity(0.4)),
        )
        .child(i18n::t(lang, "tools.text_editor.no_open_editors"))
        .child(
            div()
                .flex()
                .gap(px(8.))
                .child(
                    Button::new("empty-open")
                        .small()
                        .secondary()
                        .label(i18n::t(lang, "tools.text_editor.action_open_file"))
                        .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.open_file(window, cx);
                            }
                        })),
                )
                .child(
                    Button::new("empty-open-folder")
                        .small()
                        .secondary()
                        .label(i18n::t(lang, "tools.text_editor.action_open_folder"))
                        .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.open_folder(window, cx);
                            }
                        })),
                )
                .child(
                    Button::new("empty-new")
                        .small()
                        .secondary()
                        .label(i18n::t(lang, "tools.text_editor.menu_new"))
                        .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.new_tab(window, cx);
                            }
                        })),
                ),
        )
        .into_any_element()
}

/// 左栏「对比差异」分组：点击激活对比，X 关闭。
fn compare_section(
    view: &TextEditorView,
    lang: Lang,
    cx: &Context<ToolView>,
) -> Option<AnyElement> {
    if view.compares.is_empty() {
        return None;
    }
    let theme = cx.theme();
    let mut list = div().flex().flex_col().gap(px(1.)).p(px(6.));
    for pair in &view.compares {
        let id = pair.id;
        let active = view.active_compare == Some(id);
        let (left, right) = view.compare_titles(id);
        list = list.child(
            div()
                .id(SharedString::from(format!("editor-compare-item-{id}")))
                .flex()
                .items_center()
                .gap(px(5.))
                .h(px(24.))
                .px(px(6.))
                .rounded(px(6.))
                .text_size(gpui::rems(12.0 / 15.0))
                .when(active, |this| this.bg(theme.sidebar_accent))
                .text_color(theme.sidebar_foreground)
                .hover(move |style| style.bg(theme.accent))
                .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.activate_compare(id, cx);
                    }
                }))
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path("git-compare-arrows"))
                        .size(px(12.))
                        .text_color(theme.muted_foreground),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .child(format!("{left} ⟷ {right}")),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("editor-compare-close-{id}")))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(16.))
                        .rounded(px(6.))
                        .text_color(theme.muted_foreground)
                        .hover(move |style| {
                            style.bg(theme.danger).text_color(theme.danger_foreground)
                        })
                        .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(view) = this.text_editor_mut() {
                                view.close_compare(id, cx);
                            }
                        }))
                        .child("×"),
                ),
        );
    }
    Some(
        div()
            .flex_shrink_0()
            .border_t_1()
            .border_color(theme.sidebar_border)
            .child(
                div()
                    .flex()
                    .h(px(26.))
                    .items_center()
                    .justify_between()
                    .px(px(10.))
                    .text_size(gpui::rems(12.0 / 15.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.muted_foreground)
                    .child(i18n::t(lang, "tools.text_editor.compare_section"))
                    .child(view.compares.len().to_string()),
            )
            .child(
                div()
                    .id("editor-compare-list-scroll")
                    .max_h(px(160.))
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(list),
            )
            .into_any_element(),
    )
}

fn split_path(path: &Path) -> Vec<String> {
    path.display()
        .to_string()
        .split(['/', '\\'])
        .filter(|segment| !segment.is_empty())
        .map(ToString::to_string)
        .collect()
}

// —— 右键菜单 ——

fn menu_item(
    label: impl Into<SharedString>,
    entity: gpui::Entity<ToolView>,
    action: impl Fn(&mut TextEditorView, &mut Window, &mut Context<ToolView>) + 'static,
) -> PopupMenuItem {
    PopupMenuItem::new(label).on_click(move |_, window, cx| {
        entity.update(cx, |tool, cx| {
            if let Some(view) = tool.text_editor_mut() {
                action(view, window, cx);
            }
        });
    })
}

/// 带右对齐快捷键提示的菜单项（Tauri `ContextMenuShortcut` 同形）。
fn menu_item_with_hint(
    label: impl Into<SharedString>,
    hint: &'static str,
    entity: gpui::Entity<ToolView>,
    action: impl Fn(&mut TextEditorView, &mut Window, &mut Context<ToolView>) + 'static,
) -> PopupMenuItem {
    let label = label.into();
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
                    .id("editor-menu-shortcut-hint")
                    .test_support()
                    .aria_label(hint)
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(muted)
                    .child(hint),
            )
    })
    .on_click(move |_, window, cx| {
        entity.update(cx, |tool, cx| {
            if let Some(view) = tool.text_editor_mut() {
                action(view, window, cx);
            }
        });
    })
}

fn tab_context_menu(
    mut menu: PopupMenu,
    entity: gpui::Entity<ToolView>,
    tab_id: u64,
    index: usize,
) -> PopupMenu {
    let lang = i18n::current();
    menu = menu
        .item(menu_item(
            i18n::t(lang, "tools.text_editor.rename"),
            entity.clone(),
            move |view, window, cx| view.open_rename_tab_picker(tab_id, window, cx),
        ))
        .separator()
        .item(menu_item(
            i18n::t(lang, "tools.text_editor.close"),
            entity.clone(),
            move |view, window, cx| view.request_close(tab_id, window, cx),
        ))
        .item(menu_item(
            i18n::t(lang, "tools.text_editor.close_others"),
            entity.clone(),
            move |view, _window, cx| view.close_batch(BatchClose::Others, tab_id, cx),
        ))
        .item(menu_item(
            i18n::t(lang, "tools.text_editor.close_right"),
            entity.clone(),
            move |view, _window, cx| view.close_batch(BatchClose::Right, tab_id, cx),
        ))
        .item(menu_item(
            i18n::t(lang, "tools.text_editor.close_saved"),
            entity.clone(),
            move |view, window, cx| view.close_saved(window, cx),
        ))
        .item(menu_item(
            i18n::t(lang, "tools.text_editor.close_all"),
            entity.clone(),
            move |view, window, cx| view.close_all(window, cx),
        ))
        .separator()
        .item(menu_item(
            i18n::t(lang, "tools.text_editor.pin"),
            entity.clone(),
            move |view, _window, cx| view.toggle_pin(tab_id, cx),
        ))
        .separator()
        .item(menu_item(
            i18n::t(lang, "tools.text_editor.reveal_in_explorer"),
            entity.clone(),
            move |view, _window, cx| {
                if let Some(path) = view.tab(tab_id).and_then(|tab| tab.path.clone()) {
                    view.reveal_in_explorer(&path, cx);
                }
            },
        ))
        .item(menu_item(
            i18n::t(lang, "tools.text_editor.copy_path"),
            entity.clone(),
            move |view, _window, cx| {
                if let Some(path) = view.tab(tab_id).and_then(|tab| tab.path.clone()) {
                    view.copy_path(&path, cx);
                }
            },
        ))
        .item(
            PopupMenuItem::new(i18n::t(lang, "tools.text_editor.copy_relative_path"))
                .disabled(true),
        )
        .separator()
        .item(menu_item_with_hint(
            i18n::t(lang, "tools.text_editor.save"),
            "Ctrl+S",
            entity.clone(),
            move |view, window, cx| view.save_tab_by_id(tab_id, window, cx),
        ))
        .item(menu_item(
            i18n::t(lang, "tools.text_editor.history_menu"),
            entity,
            move |view, _window, cx| {
                if view.tab(tab_id).and_then(|tab| tab.path.as_ref()).is_some() {
                    view.select_tab_index(index);
                    view.open_history(cx);
                }
            },
        ));
    menu
}

fn sidebar_tab_menu(
    mut menu: PopupMenu,
    entity: gpui::Entity<ToolView>,
    tab_id: u64,
    selected_count: usize,
) -> PopupMenu {
    let lang = i18n::current();
    if selected_count >= 2 {
        menu = menu
            .item(menu_item(
                i18n::t_with(
                    lang,
                    "tools.text_editor.compare_selected_num",
                    &[("num", &selected_count.to_string())],
                ),
                entity.clone(),
                move |view, _window, cx| view.create_compare_from_selection(cx),
            ))
            .separator();
    }
    menu = menu
        .item(menu_item(
            i18n::t(lang, "tools.text_editor.close"),
            entity.clone(),
            move |view, window, cx| view.request_close(tab_id, window, cx),
        ))
        .item(menu_item_with_hint(
            i18n::t(lang, "tools.text_editor.save"),
            "Ctrl+S",
            entity,
            move |view, window, cx| view.save_tab_by_id(tab_id, window, cx),
        ));
    menu
}

fn tree_menu(
    mut menu: PopupMenu,
    entity: gpui::Entity<ToolView>,
    path: std::path::PathBuf,
    name: &str,
    is_dir: bool,
    is_root: bool,
) -> PopupMenu {
    let lang = i18n::current();
    if is_dir {
        menu = menu
            .item(menu_item(
                i18n::t(lang, "tools.text_editor.tree_new_file"),
                entity.clone(),
                {
                    let path = path.clone();
                    move |view, window, cx| {
                        view.open_create_entry(path.clone(), false, window, cx);
                    }
                },
            ))
            .item(menu_item(
                i18n::t(lang, "tools.text_editor.tree_new_folder"),
                entity.clone(),
                {
                    let path = path.clone();
                    move |view, window, cx| {
                        view.open_create_entry(path.clone(), true, window, cx);
                    }
                },
            ))
            .separator();
    }
    if !is_root {
        menu = menu
            .item(menu_item(
                i18n::t(lang, "tools.text_editor.rename"),
                entity.clone(),
                {
                    let path = path.clone();
                    let name = name.to_string();
                    move |view, window, cx| {
                        view.open_rename_entry(path.clone(), &name, is_dir, window, cx);
                    }
                },
            ))
            .item(menu_item(
                i18n::t(lang, "tools.text_editor.tree_delete"),
                entity.clone(),
                {
                    let path = path.clone();
                    let name = name.to_string();
                    move |view, _window, cx| {
                        view.open_delete_entry(path.clone(), name.clone(), is_dir, cx);
                    }
                },
            ))
            .separator();
    }
    menu = menu
        .item(menu_item(
            i18n::t(lang, "tools.text_editor.reveal_in_explorer"),
            entity.clone(),
            {
                let path = path.clone();
                move |view, _window, cx| view.reveal_in_explorer(&path, cx)
            },
        ))
        .item(menu_item(
            i18n::t(lang, "tools.text_editor.copy_path"),
            entity.clone(),
            {
                let path = path.clone();
                move |view, _window, cx| view.copy_path(&path, cx)
            },
        ));
    if is_root {
        menu = menu.separator().item(menu_item(
            i18n::t_with(
                lang,
                "tools.text_editor.folder_close_aria",
                &[("name", name)],
            ),
            entity,
            move |view, _window, cx| view.close_folder_root(&path, cx),
        ));
    }
    menu
}
