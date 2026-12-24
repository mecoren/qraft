//! 编辑器工作区渲染：左栏卡片、Tab 栏、面包屑、查找栏、状态栏、空态。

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
use crate::ui::tools::ToolView;

use super::{BatchClose, TextEditorView, model, pickers};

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
                    cx,
                ))),
        )
        .child(resizable_panel().child(main_card(view, lang, cx)));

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
             _window,
             cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.select_next_occurrence(cx);
                }
            },
        ))
        .on_action(cx.listener(
            |this: &mut ToolView,
             _: &crate::state::actions::EditorSelectAllOccurrences,
             _window,
             cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.select_all_occurrences(cx);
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
fn sidebar_card(view: &TextEditorView, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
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
            cx,
            |view, window, cx| view.new_tab(window, cx),
        ))
        .child(sidebar_action(
            "editor-sidebar-action-save-all",
            "save",
            i18n::t(lang, "tools.text_editor.save_all"),
            view.tabs.is_empty(),
            cx,
            |view, window, cx| view.save_all(window, cx),
        ))
        .child(sidebar_action(
            "editor-sidebar-action-close-all",
            "x",
            i18n::t(lang, "tools.text_editor.close_all"),
            view.tabs.is_empty(),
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
        list = list.child(
            div()
                .id(SharedString::from(format!("editor-side-tab-{}", tab.id)))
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

fn sidebar_action(
    id: &'static str,
    icon: &'static str,
    _label: &'static str,
    disabled: bool,
    cx: &Context<ToolView>,
    action: fn(&mut TextEditorView, &mut Window, &mut Context<ToolView>),
) -> AnyElement {
    let theme = cx.theme();
    div()
        .id(id)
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
        .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
            if !disabled && let Some(view) = this.text_editor_mut() {
                action(view, window, cx);
            }
        }))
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

/// 右侧主卡片：Tab 栏 + 面包屑 + 查找 + 编辑器 + 状态栏。
fn main_card(view: &TextEditorView, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let body = if view.active_compare.is_some() {
        super::compare::render(view, lang, cx)
    } else if view.tabs.is_empty() {
        empty_state(lang, cx)
    } else if let Some(tab) = view.active_tab() {
        if let Some(large) = tab.large_file.as_ref() {
            super::large_file::render(tab, large, lang, cx)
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
        .child(tabs_bar(view, lang, cx))
        .when(
            view.active_compare.is_none() && !view.active_tab().is_some_and(|tab| tab.is_large()),
            |this| {
                this.child(breadcrumb(view, cx))
                    .when(view.find_visible, |this| {
                        this.child(find_bar(view, lang, cx))
                    })
            },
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
        card = card.child(status_bar(view, lang, cx));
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

/// 编辑器主区：编辑画布 + 可选吸顶作用域条 + 可选右侧 Minimap。
fn editor_body(
    view: &TextEditorView,
    tab: &super::EditorTab,
    cx: &Context<ToolView>,
) -> AnyElement {
    let mut surface = div()
        .relative()
        .flex_1()
        .h_full()
        .min_w_0()
        .min_h_0()
        .child(super::editor_element(tab, view.editor_font_size));
    if view.global_sticky_scroll
        && let Some(overlay) = sticky_scroll_overlay(view, tab, cx)
    {
        surface = surface.child(overlay);
    }
    let mut row = div()
        .flex()
        .h_full()
        .w_full()
        .min_h_0()
        .min_w_0()
        .child(surface);
    let show_minimap = view.global_minimap
        && tab.editor.as_ref().is_some_and(|editor| {
            tab.analysis(editor, cx).text_len <= model::MINIMAP_DISABLE_CHARS
        });
    if show_minimap {
        row = row.child(minimap_view(view, tab, cx));
    }
    row.into_any_element()
}

/// 吸顶滚动：把当前视口顶部仍然有效的作用域开启行固定在编辑器顶部。
fn sticky_scroll_overlay(
    view: &TextEditorView,
    tab: &super::EditorTab,
    cx: &Context<ToolView>,
) -> Option<AnyElement> {
    let editor = tab.editor.as_ref()?;
    let state = editor.read(cx);
    let line_height = state.line_height().map_or(view.editor_font_size * 1.5, f32::from);
    if line_height <= 0.0 {
        return None;
    }
    let scroll_y = (-state.scroll_y_f64()).max(0.0);
    let top_line = nonneg_f64_to_usize((scroll_y / f64::from(line_height)).floor());
    if top_line == 0 {
        return None;
    }
    let analysis = tab.analysis(editor, cx);
    let headers: Vec<String> = analysis
        .sticky_headers(top_line)
        .into_iter()
        .map(|block| block.label.clone())
        .collect();
    if headers.is_empty() {
        return None;
    }
    let theme = cx.theme();
    let overlay = headers.into_iter().fold(
        div()
            .id("editor-sticky-scroll")
            .test_support()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.background)
            .font_family(theme.mono_font_family.clone())
            .text_size(px(view.editor_font_size * 0.94))
            .text_color(theme.foreground),
        |overlay, label| {
            overlay.child(
                div()
                    .h(px(line_height))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .pl(px(44.))
                    .pr(px(8.))
                    .child(label),
            )
        },
    );
    Some(overlay.into_any_element())
}

/// Minimap 右侧画布：按行缩略绘制代码，并显示/可拖动当前视口框。
fn minimap_view(
    view: &TextEditorView,
    tab: &super::EditorTab,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let Some(editor) = tab.editor.as_ref() else {
        return div().into_any_element();
    };
    let analysis = tab.analysis(editor, cx);
    let state = editor.read(cx);
    let line_height = state.line_height().map_or(view.editor_font_size * 1.5, f32::from);
    let scroll_y = (-state.scroll_y_f64()).max(0.0);
    let bars = analysis.minimap.clone();
    let line_count = analysis.line_count.max(1);
    let bounds_cell = view.minimap_bounds.clone();
    let bar_color = theme.muted_foreground.opacity(0.45);
    let comment_color = theme.muted_foreground.opacity(0.24);
    let viewport_fill = theme.primary.opacity(0.16);

    div()
        .id("editor-minimap")
        .test_support()
        .relative()
        .h_full()
        .w(px(64.))
        .flex_shrink_0()
        .overflow_hidden()
        .border_l_1()
        .border_color(theme.border)
        .bg(theme.background)
        .cursor_pointer()
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(|this: &mut ToolView, event: &gpui::MouseDownEvent, _window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.minimap_scroll_to(event.position, cx);
                }
                cx.stop_propagation();
            }),
        )
        .on_mouse_move(
            cx.listener(|this: &mut ToolView, event: &gpui::MouseMoveEvent, _window, cx| {
                if event.dragging()
                    && let Some(view) = this.text_editor_mut()
                {
                    view.minimap_scroll_to(event.position, cx);
                }
            }),
        )
        .child(
            gpui::canvas(
                move |bounds, _, _| bounds_cell.set(Some(bounds)),
                move |bounds, (), window, _| {
                    paint_minimap(
                        &bounds,
                        &bars,
                        line_count,
                        line_height,
                        scroll_y,
                        bar_color,
                        comment_color,
                        viewport_fill,
                        window,
                    );
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn paint_minimap(
    bounds: &gpui::Bounds<gpui::Pixels>,
    bars: &[model::MinimapLine],
    line_count: usize,
    line_height: f32,
    scroll_y: f64,
    bar_color: gpui::Hsla,
    comment_color: gpui::Hsla,
    viewport_fill: gpui::Hsla,
    window: &mut Window,
) {
    let height = f64::from(f32::from(bounds.size.height));
    let width = f64::from(f32::from(bounds.size.width));
    if height <= 0.0 || width <= 0.0 {
        return;
    }
    let total_lines = u32::try_from(line_count).map_or_else(|_| f64::from(u32::MAX), f64::from);
    let bar_x = 6.0;
    let max_bar_width = (width - 10.0).max(2.0);
    for line in bars {
        if line.chars == 0 {
            continue;
        }
        let line_index = u32::try_from(line.line).map_or_else(|_| f64::from(u32::MAX), f64::from);
        let y = line_index / total_lines * height;
        let indent = f64::from(u32::from(line.indent));
        let x = indent.mul_add(1.2, bar_x).min(width - 2.0);
        let width_fraction = f64::from(u32::from(line.chars)) / 80.0;
        let bar_width = (width_fraction * max_bar_width).clamp(1.5, max_bar_width);
        let bar_width = bar_width.min(width - x);
        let color = if line.comment { comment_color } else { bar_color };
        let rect = gpui::Bounds::new(
            gpui::point(bounds.origin.x + px_f64(x), bounds.origin.y + px_f64(y)),
            gpui::size(px_f64(bar_width), px(1.5)),
        );
        window.paint_quad(gpui::fill(rect, color));
    }

    let total_height = total_lines * f64::from(line_height);
    if total_height <= 0.0 {
        return;
    }
    let indicator_height = ((height / total_height) * height).clamp(12.0_f64.min(height), height);
    let max_scroll = (total_height - height).max(0.0);
    let fraction = if max_scroll > 0.0 {
        (scroll_y / max_scroll).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let y = fraction * (height - indicator_height);
    let rect = gpui::Bounds::new(
        gpui::point(bounds.origin.x, bounds.origin.y + px_f64(y)),
        gpui::size(bounds.size.width, px_f64(indicator_height)),
    );
    window.paint_quad(gpui::fill(rect, viewport_fill));
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
const fn nonneg_f64_to_usize(value: f64) -> usize {
    value as usize
}

#[allow(clippy::cast_possible_truncation)]
const fn px_f64(value: f64) -> gpui::Pixels {
    px(value as f32)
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

fn tabs_bar(view: &TextEditorView, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let mut scroll = div()
        .id("editor-tabs")
        .flex()
        .h_full()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(px(1.))
        .overflow_x_scroll()
        .px(px(1.));
    let order = view.display_order();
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
        let title = tab.title.clone();
        let mut item = div()
            .id(SharedString::from(format!("editor-tab-{}", tab.id)))
            .test_support()
            .relative()
            .flex_shrink_0()
            .h_full()
            .min_w(px(96.))
            .max_w(px(208.))
            .flex()
            .items_center()
            .gap(px(5.))
            .px(px(8.))
            .text_size(gpui::rems(12.0 / 15.0))
            .text_color(if active {
                theme.foreground
            } else {
                theme.muted_foreground
            })
            .when(active, |this| this.bg(theme.popover))
            .when(!active, |this| {
                this.hover(move |style| style.bg(theme.accent))
            })
            .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.select_tab(index, window, cx);
                }
            }))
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
            }))
            .child(
                Icon::empty()
                    .path(crate::ui::icon_path(if tab.pinned {
                        "pin"
                    } else {
                        "file"
                    }))
                    .size(px(12.))
                    .text_color(if tab.pinned {
                        theme.primary
                    } else {
                        theme.muted_foreground
                    }),
            )
            .child(div().min_w_0().flex_1().truncate().child(title))
            .when(tab.is_large(), |this| {
                this.child(
                    div()
                        .flex_shrink_0()
                        .rounded(px(6.))
                        .bg(theme.accent)
                        .px(px(4.))
                        .text_size(gpui::rems(11.0 / 15.0))
                        .child(i18n::t(lang, "tools.text_editor.large_badge")),
                )
            });
        if tab.dirty {
            item = item.child(
                div()
                    .flex_shrink_0()
                    .size(px(6.))
                    .rounded_full()
                    .bg(theme.primary),
            );
        }
        item = item.child(
            div()
                .id(SharedString::from(format!("editor-tab-close-{}", tab.id)))
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .size(px(15.))
                .rounded(px(6.))
                .text_color(theme.muted_foreground)
                .hover(move |style| style.bg(theme.danger).text_color(theme.danger_foreground))
                .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                    cx.stop_propagation();
                    if let Some(view) = this.text_editor_mut() {
                        view.request_close(tab_id, window, cx);
                    }
                }))
                .child("×"),
        );
        if active {
            item = item.child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .h(px(2.))
                    .bg(theme.primary),
            );
        }
        scroll = scroll.child(item);
    }

    for pair in &view.compares {
        let id = pair.id;
        let active = view.active_compare == Some(id);
        let (left, right) = view.compare_titles(id);
        scroll = scroll.child(
            div()
                .id(SharedString::from(format!("editor-compare-tab-{id}")))
                .relative()
                .flex_shrink_0()
                .h_full()
                .min_w(px(96.))
                .max_w(px(208.))
                .flex()
                .items_center()
                .gap(px(5.))
                .px(px(8.))
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(if active {
                    theme.foreground
                } else {
                    theme.muted_foreground
                })
                .when(active, |this| this.bg(theme.popover))
                .when(!active, |this| {
                    this.hover(move |style| style.bg(theme.accent))
                })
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
                        .id(SharedString::from(format!("editor-compare-tab-close-{id}")))
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .justify_center()
                        .size(px(15.))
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
                )
                .when(active, |this| {
                    this.child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .h(px(2.))
                            .bg(theme.primary),
                    )
                }),
        );
    }

    let mut bar = div()
        .flex()
        .h(px(28.))
        .flex_shrink_0()
        .items_center()
        .border_b_1()
        .border_color(theme.border)
        .bg(theme.background)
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

fn breadcrumb(view: &TextEditorView, cx: &Context<ToolView>) -> AnyElement {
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
    crumb.into_any_element()
}

fn find_bar(view: &TextEditorView, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let toggle = |id: &'static str,
                  label: &'static str,
                  active: bool,
                  cx: &Context<ToolView>,
                  action: fn(&mut TextEditorView, &mut Context<ToolView>)| {
        let mut button = Button::new(id).small();
        button = if active {
            button.primary()
        } else {
            button.ghost()
        };
        button
            .label(label)
            .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.text_editor_mut() {
                    action(view, cx);
                }
            }))
    };
    let mut bar = div()
        .flex()
        .flex_wrap()
        .flex_shrink_0()
        .items_center()
        .gap(px(6.))
        .border_b_1()
        .border_color(theme.border)
        .px(px(10.))
        .py(px(4.))
        .child(
            gpui::component::input::Input::new(&view.find)
                .small()
                .w(px(200.)),
        )
        .child(toggle(
            "editor-find-case",
            "Aa",
            view.find_case,
            cx,
            |view, cx| {
                view.toggle_find_case(cx);
            },
        ))
        .child(toggle(
            "editor-find-word",
            "W",
            view.find_word,
            cx,
            |view, cx| {
                view.toggle_find_word(cx);
            },
        ))
        .child(toggle(
            "editor-find-regex",
            ".*",
            view.find_regex,
            cx,
            |view, cx| {
                view.toggle_find_regex(cx);
            },
        ));
    if let Some(label) = view.find_label() {
        bar = bar.child(
            div()
                .rounded(px(6.))
                .bg(theme.accent)
                .px(px(5.))
                .py(px(1.))
                .text_size(gpui::rems(12.0 / 15.0))
                .child(label),
        );
    }
    bar = bar
        .child(
            Button::new("editor-find-prev")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.text_editor.find_prev"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.find_move(false, cx);
                    }
                })),
        )
        .child(
            Button::new("editor-find-next")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.text_editor.find_next"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.find_move(true, cx);
                    }
                })),
        )
        .child(
            gpui::component::input::Input::new(&view.replace)
                .small()
                .w(px(180.)),
        )
        .child(
            Button::new("editor-replace")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.text_editor.replace"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.replace_current(window, cx);
                    }
                })),
        )
        .child(
            Button::new("editor-replace-all")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.text_editor.replace_all"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.replace_all_active(window, cx);
                    }
                })),
        )
        .child(
            Button::new("editor-find-close")
                .small()
                .ghost()
                .label("×")
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.close_find(cx);
                    }
                })),
        );
    bar.into_any_element()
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

fn status_bar(view: &TextEditorView, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let Some(tab) = view.active_tab() else {
        return div()
            .h(px(22.))
            .flex_shrink_0()
            .border_t_1()
            .border_color(theme.input)
            .into_any_element();
    };
    let content = tab.content(cx);
    let chars = content.chars().count();
    let selected = tab.editor.as_ref().map_or(0, |editor| {
        let range = editor.read(cx).selected_range();
        content.get(range).map_or(0, |slice| slice.chars().count())
    });
    let (line, column) = tab.editor.as_ref().map_or((1, 1), |editor| {
        let position = editor.read(cx).cursor_position();
        (position.line + 1, position.character + 1)
    });
    let eol = model::Eol::of(&content);
    let indent = tab.indent_override.unwrap_or(view.global_indent);
    let size = content.len();
    let diagnostics = tab.editor.as_ref().map_or_else(Vec::new, |editor| {
        tab.cached_diagnostics(editor, cx)
    });
    let diagnostics_label = diagnostics.first().map_or_else(String::new, |first| {
        format!(
            "{} diagnostics · line {}:{} {}",
            diagnostics.len(),
            first.line,
            first.column,
            first.message
        )
    });

    let item =
        |id: &'static str,
         text: String,
         cx: &Context<ToolView>,
         action: fn(&mut TextEditorView, &mut Window, &mut Context<ToolView>)| {
            div()
                .id(id)
                .flex_shrink_0()
                .whitespace_nowrap()
                .rounded(px(6.))
                .px(px(4.))
                .py(px(1.))
                .hover(move |style| style.bg(theme.accent))
                .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        action(view, window, cx);
                    }
                }))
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
            cx,
            |view, window, cx| view.open_indent_picker(window, cx),
        ))
        .child(item(
            "editor-status-encoding",
            model::encoding_label(&tab.encoding).to_string(),
            cx,
            |view, window, cx| view.open_encoding_picker(super::EncodingMode::Change, window, cx),
        ))
        .child(item(
            "editor-status-eol",
            eol.label().to_string(),
            cx,
            |view, window, cx| view.open_eol_picker(window, cx),
        ))
        .child(
            div()
                .flex_shrink_0()
                .whitespace_nowrap()
                .child(model::format_bytes(u64::try_from(size).unwrap_or(0))),
        )
        .child(
            div()
                .id("editor-language-badge")
                .flex_shrink_0()
                .whitespace_nowrap()
                .flex()
                .items_center()
                .gap(px(4.))
                .rounded(px(6.))
                .px(px(4.))
                .py(px(1.))
                .hover(move |style| style.bg(theme.accent))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.open_language_picker(window, cx);
                    }
                }))
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path(language_badge_icon(&tab.language)))
                        .size(px(12.))
                        .text_color(theme.muted_foreground),
                )
                .child(model::language_label(&tab.language).to_string()),
        )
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
