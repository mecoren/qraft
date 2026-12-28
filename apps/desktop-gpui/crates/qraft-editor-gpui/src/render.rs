//! 独立编辑器渲染层：只渲染可视行、自绘选区/光标/装饰与语法高亮。
//!
//! 支持折叠与软换行后的可视行虚拟化；行内文本用 `StyledText` 绘制，选区、光标、
//! 范围装饰与匹配高亮使用绝对定位块。

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use gpui::component::ActiveTheme as _;
use gpui::component::StyledExt as _;
use gpui::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementInputHandler, Entity, HighlightStyle, Hsla, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Pixels, Point, SharedString, Styled, StyledText,
    TestSupportExt as _, TextRun, Window, div, px,
};
use qraft_editor::{Position as ModelPosition, Selection, TokenKind};

use crate::RowShiftLayout;

use super::model::{expand_tabs, visible_column};
use super::types::RangeDecorationStyle;
use super::{
    CodeEditor, CodeEditorState, CursorStyle, Diagnostic, DiagnosticSeverity, EditorCommand,
    EditorFrame, EditorMenuExtender, EditorMenuLabels, WhitespaceMode, WrapRow, input,
};

/// 诊断严重级别排序：数值越小越严重（error < warning < info < hint）。
fn severity_rank(severity: DiagnosticSeverity) -> u8 {
    match severity {
        DiagnosticSeverity::Error => 0,
        DiagnosticSeverity::Warning => 1,
        DiagnosticSeverity::Information => 2,
        DiagnosticSeverity::Hint => 3,
    }
}

/// 把 CSS 颜色值解析为主题可用的 `Hsla`；`Theme` 引用留待宿主主题解析。
fn resolve_css_color(value: &qraft_editor::CssValue) -> Option<Hsla> {
    match value {
        qraft_editor::CssValue::Css(css) => qraft_editor::css_color(css).map(|color| {
            Hsla::from(gpui::Rgba {
                r: color.r,
                g: color.g,
                b: color.b,
                a: color.a,
            })
        }),
        qraft_editor::CssValue::Theme(_) => None,
    }
}

/// 问题标记严重级别 → 诊断同序 rank（error < warning < info < hint）。
fn marker_rank(severity: u8) -> u8 {
    if severity & qraft_editor::markers::ERROR != 0 {
        0
    } else if severity & qraft_editor::markers::WARNING != 0 {
        1
    } else if severity & qraft_editor::markers::INFO != 0 {
        2
    } else {
        3
    }
}

/// 每条模型行 → 问题标记最严重 rank；跨行展开并限制异常范围。
pub(crate) fn marker_line_severities(
    decorations: &[qraft_editor::MarkerDecoration],
) -> HashMap<usize, u8> {
    let mut result = HashMap::new();
    for decoration in decorations {
        let rank = marker_rank(decoration.marker.severity);
        let start = decoration.start.line;
        let end = decoration
            .end
            .line
            .min(start.saturating_add(500))
            .max(start);
        for line in start..=end {
            result
                .entry(line)
                .and_modify(|existing: &mut u8| *existing = (*existing).min(rank))
                .or_insert(rank);
        }
    }
    result
}

/// 每条被诊断覆盖的模型行 → 最严重级别；跨行诊断逐行展开并设上限防止异常范围。
pub(crate) fn diagnostic_line_severities(
    diagnostics: &[Diagnostic],
    document: &qraft_editor::TextDocument,
) -> HashMap<usize, u8> {
    let mut lines = HashMap::new();
    for diagnostic in diagnostics {
        let start = document.byte_offset_to_position_with_eol(diagnostic.range.start, document.eol);
        let end = document
            .byte_offset_to_position_with_eol(diagnostic.range.end, document.eol)
            .max(start);
        let rank = severity_rank(diagnostic.severity);
        let last_line = end
            .line
            .min(document.line_count().saturating_sub(1))
            .min(start.line.saturating_add(500));
        for line in start.line..=last_line {
            lines
                .entry(line)
                .and_modify(|existing: &mut u8| *existing = (*existing).min(rank))
                .or_insert(rank);
        }
    }
    lines
}

/// 当前匹配括号对的跨行垂直引导（0 基可视列）。
#[derive(Clone, Copy)]
struct BracketGuide {
    open_line: usize,
    close_line: usize,
    column: usize,
    close_column: usize,
}

/// 渲染入口。
pub(crate) fn render_editor(
    editor: CodeEditor,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let (
        state_entity,
        style,
        readonly_override,
        font_size_override,
        theme_override,
        find_labels_override,
        completion_labels_override,
        menu_labels_override,
        menu_extender,
    ) = editor.into_parts();
    if state_entity.read(cx).builder_readonly != readonly_override {
        state_entity.update(cx, |state, _| state.builder_readonly = readonly_override);
    }
    let mut theme = cx.theme().clone();
    if let Some(custom) = theme_override {
        if let Some(family) = custom.font_family {
            theme.mono_font_family = family;
        }
        if let Some(size) = custom.font_size {
            theme.mono_font_size = size;
        }
        if let Some(value) = custom.background {
            theme.background = value;
        }
        if let Some(value) = custom.foreground {
            theme.foreground = value;
        }
        if let Some(value) = custom.muted_foreground {
            theme.muted_foreground = value;
        }
        if let Some(value) = custom.border {
            theme.border = value;
        }
        if let Some(value) = custom.popover {
            theme.popover = value;
        }
        if let Some(value) = custom.primary {
            theme.primary = value;
        }
        if let Some(value) = custom.warning {
            theme.warning = value;
        }
        if let Some(value) = custom.danger {
            theme.danger = value;
        }
    }
    let base_font_size = font_size_override.unwrap_or(theme.mono_font_size);
    let zoom = state_entity.read(cx).zoom_multiplier();
    let font_size = px(f32::from(base_font_size) * zoom);
    let line_height_ratio = state_entity.read(cx).line_height_ratio.max(0.5);
    let line_height = px(f32::from(font_size) * line_height_ratio);
    let char_width = measure_char_width(window, &theme, font_size);
    let focus_handle = state_entity.read(cx).focus_handle.clone();
    let (
        line_numbers,
        indent_guides,
        placeholder,
        disabled,
        frame_snapshot,
        show_minimap,
        sticky_scroll,
        show_scrollbars,
    ) = {
        let state = state_entity.read(cx);
        (
            state.line_numbers,
            state.indent_guides,
            state.placeholder.clone(),
            state.disabled,
            state.frame,
            state.show_minimap,
            state.sticky_scroll,
            state.show_scrollbars,
        )
    };
    let minimap_width = if show_minimap { px(64.) } else { px(0.) };
    let (line_count, is_empty_doc) = {
        let model = state_entity.read(cx).model.borrow();
        (
            model.text.document().line_count(),
            model.text.document().line_count() == 1 && model.text.document().line(0).is_empty(),
        )
    };
    let gutter_width = if line_numbers {
        let digits = line_count.max(1).to_string().len().max(2);
        char_width * digits as f32 + px(18.)
    } else {
        px(0.)
    };
    let viewport = gpui::Size {
        width: (frame_snapshot.viewport.width - minimap_width).max(px(0.)),
        height: frame_snapshot.viewport.height,
    };
    let scroll_top = state_entity.read(cx).scroll_top;
    let scroll_left = state_entity.read(cx).scroll_left;
    let width_cols = (f32::from(viewport.width) / f32::from(char_width).max(1.0))
        .floor()
        .max(1.0) as usize;

    let visible_rows_count =
        (f32::from(viewport.height) / f32::from(line_height)).ceil() as usize + 1;
    let first_row = (f32::from(scroll_top) / f32::from(line_height))
        .floor()
        .max(0.0) as usize;
    let row_specs = {
        let state = state_entity.read(cx);
        if state.soft_wrap {
            let rows = state.wrap_rows(width_cols);
            let end = (first_row + visible_rows_count).min(rows.len());
            if first_row < end {
                rows[first_row..end].to_vec()
            } else {
                Vec::new()
            }
        } else {
            let total = state.folding.view_line_count().max(1);
            let end = (first_row + visible_rows_count).min(total);
            (first_row..end)
                .map(|view_line| WrapRow {
                    model_line: state.folding.model_line(view_line),
                    start_col: 0,
                    end_col: usize::MAX,
                    first: true,
                    indent_cols: 0,
                })
                .collect()
        }
    };
    let (bracket_pair, bracket_guide, active_indent, indent_size, tab_size) = {
        let state = state_entity.read(cx);
        let bracket_pair = state.bracket_match();
        let bracket_guide = bracket_pair.and_then(|pair| {
            let inner = state.model.borrow();
            let document = inner.text.document();
            let tab_size = document.indentation.tab_size.max(1);
            let column = qraft_editor::bracket_guide_column(document, pair, tab_size)?;
            let close_column = qraft_editor::line_visible_column(
                document.line(pair.close.line),
                pair.close.column,
                tab_size,
            );
            Some(BracketGuide {
                open_line: pair.open.line,
                close_line: pair.close.line,
                column,
                close_column,
            })
        });
        let (active_indent, indent_size) = state.active_indent_guide();
        (
            bracket_pair,
            bracket_guide,
            active_indent,
            indent_size,
            state.model.tab_size(),
        )
    };
    let overlays = prepare_overlays(&state_entity, cx, &row_specs, &theme);
    let no_prepared: &[PreparedRange] = &[];

    let focused = focus_handle.is_focused(window);
    let glide = {
        let state = state_entity.read(cx);
        let enabled = state.cursor_smooth_caret_animation && !cfg!(test) && !cx.reduce_motion();
        let head = state.primary_selection().head;
        let column = state.cursor_glide.borrow_mut().observe(
            state.model.version(),
            head,
            std::time::Instant::now(),
            enabled,
        );
        if column.is_some() {
            window.request_animation_frame();
        }
        column.map(|column| (head.line, column))
    };
    let mut rows = Vec::with_capacity(row_specs.len());
    for (offset, row) in row_specs.iter().enumerate() {
        let view_line = first_row + offset;
        let zone_offset = state_entity
            .read(cx)
            .view_zones
            .offset_before_line(row.model_line);
        let y = px(view_line as f32 * f32::from(line_height) + zone_offset - f32::from(scroll_top));
        rows.push(render_row(
            &state_entity,
            cx,
            row,
            y,
            scroll_left,
            line_height,
            char_width,
            font_size,
            &theme,
            indent_guides,
            bracket_pair,
            bracket_guide,
            active_indent.clone(),
            indent_size,
            tab_size,
            glide,
            RowOverlaysRef {
                decorations: overlays
                    .decorations
                    .get(&row.model_line)
                    .map_or(no_prepared, Vec::as_slice),
                highlights: overlays
                    .highlights
                    .get(&row.model_line)
                    .map_or(no_prepared, Vec::as_slice),
                selection: overlays
                    .selection_highlights
                    .get(&row.model_line)
                    .map_or(no_prepared, Vec::as_slice),
                find: overlays
                    .find_matches
                    .get(&row.model_line)
                    .map_or(no_prepared, Vec::as_slice),
                text_decorations: overlays
                    .text_decorations
                    .get(&row.model_line)
                    .map_or(&[], Vec::as_slice),
                diagnostics: overlays
                    .diagnostics
                    .get(&row.model_line)
                    .map_or(&[], Vec::as_slice),
            },
            focused,
        ));
    }

    let placeholder_block = if is_empty_doc && !placeholder.is_empty() {
        Some(
            div()
                .absolute()
                .left(gutter_width + px(10.))
                .top(px(4.))
                .text_color(theme.muted_foreground)
                .child(placeholder.clone())
                .into_any_element(),
        )
    } else {
        None
    };

    let state_canvas = state_entity.clone();
    let state_mouse = state_entity.clone();
    let state_move = state_entity.clone();
    let state_up = state_entity.clone();
    let state_key = state_entity.clone();
    let state_scroll = state_entity.clone();
    let state_middle_down = state_entity.clone();
    let state_middle_up = state_entity.clone();
    let focus_for_canvas = focus_handle.clone();
    let prepaint_state = state_entity.clone();
    let font_family = theme.mono_font_family.clone();

    let mut root = div()
        .id(("code-editor", state_entity.entity_id()))
        .relative()
        .size_full()
        .min_h_0()
        .min_w_0()
        .overflow_hidden()
        .font_family(font_family)
        .text_size(font_size)
        .line_height(line_height)
        .text_color(theme.foreground)
        .track_focus(&focus_handle)
        .on_key_down(move |event, window, cx| {
            if disabled {
                return;
            }
            state_key.update(cx, |state, cx| {
                input::handle_key_down(state, event, window, cx);
            });
        })
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            state_mouse.update(cx, |state, cx| {
                input::handle_mouse_down(state, event, window, cx);
            });
        })
        .on_mouse_move(move |event, window, cx| {
            state_move.update(cx, |state, cx| {
                input::handle_mouse_move(state, event, window, cx);
            });
        })
        .on_mouse_up(MouseButton::Left, move |event, _window, cx| {
            state_up.update(cx, |state, cx| {
                input::handle_mouse_up(state, event, cx);
            });
        })
        .on_mouse_down(MouseButton::Middle, move |event, _window, cx| {
            state_middle_down.update(cx, |state, cx| {
                state.start_middle_scroll(event.position, cx);
            });
        })
        .on_mouse_up(MouseButton::Middle, move |_, _window, cx| {
            state_middle_up.update(cx, |state, cx| state.end_middle_scroll(cx));
        })
        .on_scroll(move |event, _window, cx| {
            state_scroll.update(cx, |state, cx| {
                input::handle_scroll(state, event, cx);
            });
        })
        .child(
            gpui::canvas(
                move |bounds, _window, cx| {
                    let text_origin = Point::new(bounds.left() + gutter_width, bounds.top());
                    let viewport = gpui::size(
                        (bounds.size.width - gutter_width - minimap_width).max(px(0.)),
                        bounds.size.height,
                    );
                    let frame = EditorFrame {
                        text_origin,
                        viewport,
                        char_width,
                        line_height,
                        gutter_width,
                        bounds,
                    };
                    let changed = prepaint_state.update(cx, |state, _cx| state.set_frame(frame));
                    if changed {
                        prepaint_state.update(cx, |_, cx| cx.notify());
                    }
                },
                move |bounds, (), window, cx| {
                    window.handle_input(
                        &focus_for_canvas,
                        ElementInputHandler::new(bounds, state_canvas.clone()),
                        cx,
                    );
                },
            )
            .absolute()
            .inset_0(),
        )
        .child(
            div()
                .absolute()
                .left(gutter_width)
                .right(minimap_width)
                .top_0()
                .bottom_0()
                .overflow_hidden()
                .children(rows),
        )
        .children(placeholder_block);

    if line_numbers {
        root = root.child(render_gutter(
            &state_entity,
            cx,
            &row_specs,
            first_row,
            gutter_width,
            theme.sidebar_accent.opacity(0.35),
            theme.muted_foreground,
            line_height,
            scroll_top,
            theme.foreground,
        ));
    }

    let progress_visible = state_entity.read(cx).progress_visible();
    let middle_dot = {
        let state = state_entity.read(cx);
        state.middle_scroll.as_ref().map(|session| {
            let center = session.origin() - state.frame.bounds.origin;
            div()
                .absolute()
                .left(center.x - px(3.5))
                .top(center.y - px(3.5))
                .size(px(7.))
                .rounded_full()
                .border_1()
                .border_color(theme.background)
                .bg(theme.foreground)
                .opacity(0.5)
                .into_any_element()
        })
    };
    if progress_visible {
        root = root.child(
            div()
                .id(("editor-progress", state_entity.entity_id()))
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(2.))
                .bg(theme.primary)
                .occlude(),
        );
    }
    root = root.children(middle_dot);

    if sticky_scroll
        && !row_specs.is_empty()
        && first_row > 0
        && let Some(sticky) = super::overlays::render_sticky_scroll(
            &state_entity,
            cx,
            &theme,
            gutter_width,
            minimap_width,
            line_height,
            row_specs[0].model_line,
        )
    {
        root = root.child(sticky);
    }

    if show_scrollbars {
        root = root.child(super::overlays::render_overview_ruler(
            &state_entity,
            cx,
            &theme,
            minimap_width,
        ));
        root = root.child(super::overlays::render_scrollbar(
            &state_entity,
            cx,
            &theme,
            minimap_width,
            viewport.height,
            line_height,
        ));
    }
    if show_scrollbars
        && let Some(horizontal) = super::overlays::render_horizontal_scrollbar(
            &state_entity,
            cx,
            &theme,
            minimap_width,
            char_width,
        )
    {
        root = root.child(horizontal);
    }

    if show_minimap {
        root = root.child(super::overlays::render_minimap(
            &state_entity,
            cx,
            &theme,
            minimap_width,
        ));
    }

    // 补全弹层。
    let completion_popup = render_completion(
        &state_entity,
        cx,
        &theme,
        gutter_width,
        scroll_left,
        line_height,
        completion_labels_override.as_ref(),
    );
    root = root.children(completion_popup);
    if let Some(hover_popup) = render_hover_popup(
        &state_entity,
        cx,
        &theme,
        gutter_width,
        scroll_left,
        line_height,
        char_width,
    ) {
        root = root.child(hover_popup);
    }
    if let Some(signature_help) = render_signature_help(
        &state_entity,
        cx,
        &theme,
        gutter_width,
        scroll_left,
        line_height,
        char_width,
    ) {
        root = root.child(signature_help);
    }

    if let Some(find_bar) = super::find_view::render_find_bar(
        &state_entity,
        cx,
        &theme,
        minimap_width,
        find_labels_override.as_ref(),
    ) {
        root = root.child(find_bar);
    }

    let menu_labels = menu_labels_override.unwrap_or_default();
    let menu_state = state_entity.clone();
    let editable = !(readonly_override || state_entity.read(cx).read_only);
    root.context_menu(move |menu, window, cx| {
        editor_context_menu(
            menu,
            &menu_state,
            &menu_labels,
            editable,
            menu_extender.as_ref(),
            window,
            cx,
        )
    })
    .refine_style(&style)
}

/// 右键菜单里的命令项：带稳定 test id，点击后执行对应的编辑器命令。
fn editor_menu_item(
    id: &'static str,
    label: &gpui::SharedString,
    state: &Entity<CodeEditorState>,
    command: EditorCommand,
    enabled: bool,
) -> PopupMenuItem {
    let label = label.clone();
    let state = state.clone();
    let item = PopupMenuItem::element(move |_, _cx| {
        div()
            .id(id)
            .test_support()
            .w_full()
            .child(label.clone())
            .into_any_element()
    })
    .on_click(move |_, window, cx| {
        state.update(cx, |state, cx| {
            state.execute(command, window, cx);
        });
    });
    if enabled { item } else { item.disabled(true) }
}

/// 构建编辑器默认右键菜单（撤销/重做、剪贴板、选区、查找替换、折叠、自动换行），
/// 并在末尾追加宿主扩展项（如 JSON 格式化器的格式化/排序）。
fn editor_context_menu(
    mut menu: PopupMenu,
    state: &Entity<CodeEditorState>,
    labels: &EditorMenuLabels,
    editable: bool,
    extender: Option<&EditorMenuExtender>,
    window: &mut Window,
    cx: &mut gpui::Context<PopupMenu>,
) -> PopupMenu {
    menu = menu
        .item(editor_menu_item(
            "editor-menu-undo",
            &labels.undo,
            state,
            EditorCommand::Undo,
            editable,
        ))
        .item(editor_menu_item(
            "editor-menu-redo",
            &labels.redo,
            state,
            EditorCommand::Redo,
            editable,
        ))
        .separator()
        .item(editor_menu_item(
            "editor-menu-cut",
            &labels.cut,
            state,
            EditorCommand::Cut,
            editable,
        ))
        .item(editor_menu_item(
            "editor-menu-copy",
            &labels.copy,
            state,
            EditorCommand::Copy,
            true,
        ))
        .item(editor_menu_item(
            "editor-menu-paste",
            &labels.paste,
            state,
            EditorCommand::Paste,
            editable,
        ))
        .separator()
        .item(editor_menu_item(
            "editor-menu-select-all",
            &labels.select_all,
            state,
            EditorCommand::SelectAll,
            true,
        ))
        .item(editor_menu_item(
            "editor-menu-find",
            &labels.find,
            state,
            EditorCommand::Find,
            true,
        ))
        .item(editor_menu_item(
            "editor-menu-replace",
            &labels.replace,
            state,
            EditorCommand::Replace,
            true,
        ))
        .separator()
        .item(editor_menu_item(
            "editor-menu-toggle-fold",
            &labels.toggle_fold,
            state,
            EditorCommand::ToggleFold,
            true,
        ))
        .item(editor_menu_item(
            "editor-menu-fold-all",
            &labels.fold_all,
            state,
            EditorCommand::FoldAll,
            true,
        ))
        .item(editor_menu_item(
            "editor-menu-unfold-all",
            &labels.unfold_all,
            state,
            EditorCommand::UnfoldAll,
            true,
        ))
        .separator()
        .item(editor_menu_item(
            "editor-menu-word-wrap",
            &labels.word_wrap,
            state,
            EditorCommand::ToggleWordWrap,
            true,
        ));
    if let Some(extend) = extender {
        menu = extend(menu, window, cx);
    }
    menu
}

/// 每帧按可视模型行分桶的覆盖层数据。
#[derive(Default)]
struct RowOverlays {
    decorations: HashMap<usize, Vec<PreparedRange>>,
    highlights: HashMap<usize, Vec<PreparedRange>>,
    selection_highlights: HashMap<usize, Vec<PreparedRange>>,
    find_matches: HashMap<usize, Vec<PreparedRange>>,
    text_decorations: HashMap<usize, Vec<PreparedTextDecoration>>,
    diagnostics: HashMap<usize, Vec<PreparedDiagnostic>>,
}

#[derive(Clone, Copy)]
struct PreparedDiagnostic {
    start: ModelPosition,
    end: ModelPosition,
    color: Hsla,
}

/// 单行渲染所需的覆盖层切片。
#[derive(Clone, Copy)]
struct RowOverlaysRef<'a> {
    decorations: &'a [PreparedRange],
    highlights: &'a [PreparedRange],
    selection: &'a [PreparedRange],
    find: &'a [PreparedRange],
    text_decorations: &'a [PreparedTextDecoration],
    diagnostics: &'a [PreparedDiagnostic],
}

/// 预处理后的文本装饰区间（已是文档位置）。
#[derive(Clone, Copy)]
struct PreparedTextDecoration {
    start: ModelPosition,
    end: ModelPosition,
    style: HighlightStyle,
}

/// 对与可视模型行相交的每一行调用 `visit`（多行区间按可视行展开）。
fn for_each_visible_line(
    visible_lines: &[usize],
    start: ModelPosition,
    end: ModelPosition,
    mut visit: impl FnMut(usize),
) {
    if start.line > end.line || (start.line == end.line && start.column > end.column) {
        return;
    }
    if start.line == end.line {
        if visible_lines.binary_search(&start.line).is_ok() {
            visit(start.line);
        }
        return;
    }
    let first = visible_lines.partition_point(|&line| line < start.line);
    for &line in &visible_lines[first..] {
        if line > end.line {
            break;
        }
        visit(line);
    }
}

/// 把范围装饰、工具注入的匹配高亮、选区同词高亮与内置查找命中预先换算成
/// 文档位置并按可视模型行分桶。
///
/// 渲染每帧只扫描一次覆盖层（此前每行都会遍历全部装饰并重复换算字节偏移）；
/// 选区同词高亮与查找命中不再在行内借用模型、重复做字节↔位置换算。
fn prepare_overlays(
    state_entity: &Entity<CodeEditorState>,
    cx: &App,
    row_specs: &[WrapRow],
    theme: &gpui::component::Theme,
) -> RowOverlays {
    let primary = theme.primary;
    let mut overlays = RowOverlays::default();
    let mut visible_lines: Vec<usize> = row_specs.iter().map(|row| row.model_line).collect();
    visible_lines.sort_unstable();
    visible_lines.dedup();
    if visible_lines.is_empty() {
        return overlays;
    }

    let state = state_entity.read(cx);
    let inner = state.model.borrow();
    let document = inner.text.document();
    let eol = inner.text.eol();

    // 可视行字节窗口：装饰数量大时先过滤掉不在视口内的范围，避免逐条做字节↔行列换算。
    let first_line = visible_lines[0];
    let last_line = *visible_lines.last().unwrap_or(&first_line);
    let min_byte = document.position_to_byte_with_eol(ModelPosition::new(first_line, 0), eol);
    let max_byte = document
        .position_to_byte_with_eol(
            ModelPosition::new(last_line, document.line_len(last_line)),
            eol,
        )
        .saturating_add(eol.as_str().len());
    let in_visible_window = |range: &Range<usize>| range.start <= max_byte && range.end >= min_byte;

    let push_range = |map: &mut HashMap<usize, Vec<PreparedRange>>,
                      start: ModelPosition,
                      end: ModelPosition,
                      color: Hsla,
                      frame: bool,
                      border: Option<Hsla>| {
        for_each_visible_line(&visible_lines, start, end, |line| {
            map.entry(line).or_default().push(PreparedRange {
                start,
                end,
                color,
                frame,
                border,
            });
        });
    };

    for decoration in state.range_decorations.values().flatten() {
        let Some(color) = decoration.color() else {
            continue;
        };
        let range = decoration.range();
        if range.start > range.end || !in_visible_window(range) {
            continue;
        }
        let start = document.byte_offset_to_position_with_eol(range.start, eol);
        let end = document.byte_offset_to_position_with_eol(range.end, eol);
        push_range(
            &mut overlays.decorations,
            start,
            end,
            color,
            matches!(decoration.style(), RangeDecorationStyle::Frame),
            None,
        );
    }
    for (range, color) in &state.match_highlights {
        if range.start > range.end || !in_visible_window(range) {
            continue;
        }
        let start = document.byte_offset_to_position_with_eol(range.start, eol);
        let end = document.byte_offset_to_position_with_eol(range.end, eol);
        push_range(&mut overlays.highlights, start, end, *color, false, None);
    }
    if state.semantic_highlighting {
        for token in &state.semantic_tokens {
            if token.range.start > token.range.end || !in_visible_window(&token.range) {
                continue;
            }
            let start = document.byte_offset_to_position_with_eol(token.range.start, eol);
            let end = document.byte_offset_to_position_with_eol(token.range.end, eol);
            let style = token_highlight(token.kind, theme);
            if style.color.is_none() {
                continue;
            }
            for_each_visible_line(&visible_lines, start, end, |line| {
                overlays
                    .text_decorations
                    .entry(line)
                    .or_default()
                    .push(PreparedTextDecoration { start, end, style });
            });
        }
    }
    if state.unicode_highlight {
        for range in &state.unicode_highlights {
            if range.start > range.end || !in_visible_window(range) {
                continue;
            }
            let start = document.byte_offset_to_position_with_eol(range.start, eol);
            let end = document.byte_offset_to_position_with_eol(range.end, eol);
            push_range(
                &mut overlays.decorations,
                start,
                end,
                theme.warning,
                true,
                None,
            );
        }
    }
    for decoration in state.text_decorations.values().flatten() {
        let range = decoration.range();
        if range.start > range.end || !in_visible_window(range) {
            continue;
        }
        let start = document.byte_offset_to_position_with_eol(range.start, eol);
        let end = document.byte_offset_to_position_with_eol(range.end, eol);
        for_each_visible_line(&visible_lines, start, end, |line| {
            overlays
                .text_decorations
                .entry(line)
                .or_default()
                .push(PreparedTextDecoration {
                    start,
                    end,
                    style: *decoration.style(),
                });
        });
    }

    // 选区同词高亮的字节偏移按 LF 行尾计算。
    let selection_highlights = state.selection_highlights();
    let lf = qraft_editor::Eol::Lf;
    for range in selection_highlights.iter() {
        if range.start > range.end || !in_visible_window(range) {
            continue;
        }
        let start = document.byte_offset_to_position_with_eol(range.start, lf);
        let end = document.byte_offset_to_position_with_eol(range.end, lf);
        push_range(
            &mut overlays.selection_highlights,
            start,
            end,
            primary.opacity(0.16),
            false,
            None,
        );
    }

    let diagnostics_by_line = state.diagnostic_spans_by_line();
    for &line in &visible_lines {
        let Some(spans) = diagnostics_by_line.get(&line) else {
            continue;
        };
        for &(start, end, severity) in spans {
            let color = match severity {
                DiagnosticSeverity::Error => theme.danger,
                DiagnosticSeverity::Warning => theme.warning,
                DiagnosticSeverity::Information => theme.primary,
                DiagnosticSeverity::Hint => theme.muted_foreground,
            };
            overlays
                .diagnostics
                .entry(line)
                .or_default()
                .push(PreparedDiagnostic { start, end, color });
        }
    }

    if state.find.open && !state.find.matches.is_empty() {
        for &line in &visible_lines {
            let first = state
                .find
                .matches
                .partition_point(|matched| matched.end.line < line);
            for (offset, matched) in state.find.matches[first..].iter().enumerate() {
                if matched.start.line > line {
                    break;
                }
                let current = state.find.current == Some(first + offset);
                let color = primary.opacity(if current { 0.32 } else { 0.16 });
                let border = primary.opacity(if current { 0.85 } else { 0.35 });
                overlays
                    .find_matches
                    .entry(line)
                    .or_default()
                    .push(PreparedRange {
                        start: matched.start,
                        end: matched.end,
                        color,
                        frame: false,
                        border: Some(border),
                    });
            }
        }
    }
    overlays
}

/// 每帧预处理的装饰/高亮：已是文档位置，绘制行内矩形时无需再次借模型换算。
#[derive(Clone, Copy)]
struct PreparedRange {
    start: ModelPosition,
    end: ModelPosition,
    color: Hsla,
    frame: bool,
    border: Option<Hsla>,
}

fn measure_char_width(
    window: &mut Window,
    theme: &gpui::component::Theme,
    font_size: Pixels,
) -> Pixels {
    thread_local! {
        static CHAR_WIDTH_CACHE: std::cell::RefCell<HashMap<(String, u32, u32), Pixels>> =
            std::cell::RefCell::new(HashMap::new());
    }
    let font_key = theme.mono_font_family.to_string();
    let key = (
        font_key,
        font_size.as_f32().to_bits(),
        window.scale_factor().to_bits(),
    );
    if let Some(width) = CHAR_WIDTH_CACHE.with(|cache| cache.borrow().get(&key).copied()) {
        return width;
    }
    let font = gpui::font(theme.mono_font_family.clone());
    let run = TextRun {
        len: 1,
        font,
        color: theme.foreground,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let measured = window
        .text_system()
        .shape_line(SharedString::new_static("M"), font_size, &[run], None)
        .width;
    let width = if measured > px(0.) {
        measured
    } else {
        font_size * 0.6
    };
    CHAR_WIDTH_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() >= 16 {
            cache.clear();
        }
        cache.insert(key, width);
    });
    width
}

#[allow(clippy::too_many_arguments)]
fn render_gutter(
    state_entity: &Entity<CodeEditorState>,
    cx: &mut App,
    specs: &[WrapRow],
    first_row: usize,
    gutter_width: Pixels,
    background: Hsla,
    color: Hsla,
    line_height: Pixels,
    scroll_top: Pixels,
    active_color: Hsla,
) -> AnyElement {
    let state = state_entity.read(cx);
    let primary_line = state.primary_selection().head.line;
    let border = cx.theme().border;
    let danger = cx.theme().danger;
    let warning = cx.theme().warning;
    let information = cx.theme().primary;
    let hint = cx.theme().muted_foreground;
    let (diagnostic_severities, marker_severities) = state.line_severity_maps();
    let mut rows = Vec::with_capacity(specs.len());
    for (offset, row) in specs.iter().enumerate() {
        let view_line = first_row + offset;
        let top = px(view_line as f32 * f32::from(line_height)
            + state.view_zones.offset_before_line(row.model_line)
            - f32::from(scroll_top));
        let is_active = row.model_line == primary_line && row.first;
        let fold_index = row
            .first
            .then(|| state.folding.fold_starting_at(row.model_line))
            .flatten();
        let collapsed = fold_index.is_some_and(|index| state.folding.is_collapsed(index));
        let fold_marker = if fold_index.is_some() {
            if collapsed { "▸" } else { "▾" }
        } else {
            ""
        };
        let number = if row.first {
            (row.model_line + 1).to_string()
        } else {
            String::new()
        };
        let severity = diagnostic_severities
            .get(&row.model_line)
            .copied()
            .into_iter()
            .chain(marker_severities.get(&row.model_line).copied())
            .min();
        let severity_dot: AnyElement = match severity {
            Some(rank) => {
                let color = match rank {
                    0 => danger,
                    1 => warning,
                    2 => information,
                    _ => hint,
                };
                div()
                    .w(px(4.))
                    .h(px(4.))
                    .rounded_full()
                    .bg(color)
                    .into_any_element()
            }
            None => div().w(px(4.)).h(px(4.)).into_any_element(),
        };
        let marker: AnyElement = if fold_index.is_some() {
            let entity = state_entity.clone();
            let model_line = row.model_line;
            div()
                .id(SharedString::from(format!(
                    "editor-fold-{:?}-{view_line}",
                    state_entity.entity_id()
                )))
                .w(px(12.))
                .text_center()
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
                    cx.stop_propagation();
                    entity.update(cx, |state, cx| {
                        let handled = state.folding.click_fold_control(
                            model_line,
                            true,
                            event.modifiers.alt,
                            event.modifiers.shift,
                        );
                        if handled {
                            state.clamp_selections();
                            state.clamp_scroll();
                            cx.notify();
                        } else {
                            state.set_folded(model_line, !collapsed, cx);
                        }
                    });
                })
                .child(fold_marker)
                .into_any_element()
        } else {
            div().w(px(12.)).text_center().into_any_element()
        };
        let gutter_entity = state_entity.clone();
        let gutter_line = row.model_line;
        rows.push(
            div()
                .id(SharedString::from(format!(
                    "editor-gutter-{:?}-{view_line}",
                    state_entity.entity_id()
                )))
                .absolute()
                .left_0()
                .top(top)
                .w(gutter_width)
                .h(line_height)
                .flex()
                .items_center()
                .justify_end()
                .gap(px(4.))
                .pr(px(6.))
                .text_color(if is_active { active_color } else { color })
                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    cx.stop_propagation();
                    gutter_entity.update(cx, |state, cx| {
                        input::handle_gutter_mouse_down(state, gutter_line, event, window, cx);
                    });
                })
                .child(marker)
                .child(severity_dot)
                .child(number)
                .into_any_element(),
        );
    }
    div()
        .absolute()
        .left_0()
        .top_0()
        .bottom_0()
        .w(gutter_width)
        .overflow_hidden()
        .bg(background)
        .border_r_1()
        .border_color(border)
        .children(rows)
        .into_any_element()
}

struct RowGeometry {
    raw_line: SharedString,
    seg_start: usize,
    seg_end: usize,
    base_col: usize,
    /// 续行缩进列数。
    indent_cols: usize,
    seg_start_byte: usize,
    seg_end_byte: usize,
    expanded: SharedString,
    tab_size: usize,
}

impl RowGeometry {
    fn x(&self, column: usize, char_width: Pixels, scroll_left: Pixels) -> Pixels {
        let visible = visible_column(self.raw_line.as_ref(), column, self.tab_size);
        char_width * (visible.saturating_sub(self.base_col) + self.indent_cols) as f32 - scroll_left
    }

    fn width(&self, start: usize, end: usize, char_width: Pixels) -> Pixels {
        let start_vis = visible_column(self.raw_line.as_ref(), start, self.tab_size);
        let end_vis = visible_column(self.raw_line.as_ref(), end, self.tab_size);
        char_width * (end_vis.saturating_sub(start_vis)).max(1) as f32
    }
}

fn row_geometry(row: &WrapRow, raw_line: impl Into<SharedString>, tab_size: usize) -> RowGeometry {
    let raw_line: SharedString = raw_line.into();
    let line_len = raw_line.chars().count();
    let seg_start = row.start_col.min(line_len);
    let seg_end = row.end_col.min(line_len).max(seg_start);
    let base_col = visible_column(raw_line.as_ref(), seg_start, tab_size);
    if !raw_line.contains('\t') {
        let seg_start_byte = byte_of_char(raw_line.as_ref(), seg_start);
        let seg_end_byte = byte_of_char(raw_line.as_ref(), seg_end);
        let expanded = if seg_start == 0 && seg_end == line_len {
            raw_line.clone()
        } else {
            SharedString::from(raw_line[seg_start_byte..seg_end_byte].to_string())
        };
        return RowGeometry {
            raw_line,
            seg_start,
            seg_end,
            base_col,
            indent_cols: row.indent_cols,
            seg_start_byte,
            seg_end_byte,
            expanded,
            tab_size,
        };
    }
    let full_expanded = expand_tabs(raw_line.as_ref(), tab_size);
    let seg_start_byte = char_to_expanded_byte(raw_line.as_ref(), seg_start, tab_size);
    let seg_end_byte = char_to_expanded_byte(raw_line.as_ref(), seg_end, tab_size);
    let expanded = SharedString::from(full_expanded[seg_start_byte..seg_end_byte].to_string());
    RowGeometry {
        raw_line,
        seg_start,
        seg_end,
        base_col,
        indent_cols: row.indent_cols,
        seg_start_byte,
        seg_end_byte,
        expanded,
        tab_size,
    }
}

/// 富装饰 `before` / `after` 内容盒：统一文字、颜色、背景与内边距渲染。
fn rich_content_box(
    content_style: qraft_editor::ContentStyle,
    theme: &gpui::component::Theme,
    font_size: Pixels,
    char_width: Pixels,
    line_height: Pixels,
    left: Pixels,
) -> Option<AnyElement> {
    content_style.content_text.as_ref()?;
    let text = content_style.text().into_owned();
    if text.trim().is_empty() {
        return None;
    }
    let layout = content_style.layout(f32::from(font_size), f32::from(char_width));
    let content_height = layout
        .height
        .unwrap_or_else(|| f32::from(line_height) * 0.8);
    let mut content = div()
        .absolute()
        .left(left)
        .top(line_height * 0.5 - px(content_height) * 0.5)
        .h(px(content_height))
        .flex()
        .items_center()
        .whitespace_nowrap()
        .text_size(px(layout.font_size))
        .text_color(
            content_style
                .color
                .as_ref()
                .and_then(resolve_css_color)
                .unwrap_or(theme.foreground)
                .opacity(content_style.opacity.unwrap_or(1.0)),
        )
        .child(text);
    if let Some(background) = content_style
        .background_color
        .as_ref()
        .and_then(resolve_css_color)
    {
        content = content.bg(background);
    }
    content = content.pl(px(layout.padding[3])).pr(px(layout.padding[1]));
    Some(content.into_any_element())
}

#[allow(clippy::too_many_arguments)]
fn render_row(
    state_entity: &Entity<CodeEditorState>,
    cx: &mut App,
    row: &WrapRow,
    y: Pixels,
    scroll_left: Pixels,
    line_height: Pixels,
    char_width: Pixels,
    font_size: Pixels,
    theme: &gpui::component::Theme,
    indent_guides: bool,
    bracket_pair: Option<qraft_editor::BracketMatch>,
    bracket_guide: Option<BracketGuide>,
    active_indent: (std::ops::RangeInclusive<usize>, usize),
    indent_size: usize,
    tab_size: usize,
    glide: Option<(usize, f32)>,
    overlays: RowOverlaysRef<'_>,
    focused: bool,
) -> AnyElement {
    let state = state_entity.read(cx);
    let model = state.model.clone();
    let model_line = row.model_line;
    let raw_model_line = state.model.line_shared(model_line);
    let raw_len = raw_model_line.chars().count();
    let injected_set = state
        .injected_by_line
        .get(&model_line)
        .filter(|set| !set.is_empty())
        .cloned();
    let (geometry, injected) = if let Some(set) = injected_set {
        let display = set.display_text(raw_model_line.as_ref());
        let expanded = expand_tabs(&display, tab_size);
        let display_len = display.chars().count();
        let geometry = RowGeometry {
            base_col: 0,
            indent_cols: 0,
            raw_line: SharedString::from(display),
            seg_start: 0,
            seg_end: display_len,
            seg_start_byte: 0,
            seg_end_byte: expanded.len(),
            expanded: SharedString::from(expanded),
            tab_size,
        };
        (geometry, Some(set))
    } else {
        (row_geometry(row, raw_model_line, tab_size), None)
    };
    let raw_line = geometry.raw_line.as_ref();
    let raw_seg_start = row.start_col.min(raw_len);
    let raw_seg_end = row.end_col.min(raw_len).max(raw_seg_start);
    let map_col = |column: usize| -> usize {
        if let Some(set) = &injected {
            if column >= raw_len {
                geometry.seg_end
            } else {
                set.view_column(column, false)
            }
        } else {
            column
        }
    };
    let selection_color = theme.primary.opacity(0.24);
    let current_line_color = if focused {
        theme.accent.opacity(0.14)
    } else {
        theme.accent.opacity(0.06)
    };
    let caret_color = if focused {
        theme.foreground
    } else {
        theme.muted_foreground
    };
    let rich_dark = theme.background.l < 0.5;
    let before_width =
        |decoration: &qraft_editor::TextDecoration| -> Option<(f32, qraft_editor::ContentStyle)> {
            let kind = state.rich_decoration_types.get(&decoration.key)?;
            let style = kind.style(rich_dark);
            let own = decoration
                .render_options
                .as_ref()
                .and_then(|options| options.attachment(rich_dark, 1));
            let content = qraft_editor::ContentStyle::cascade(style.before.as_ref(), own);
            content.content_text.as_ref()?;
            if content.text().trim().is_empty() {
                return None;
            }
            let layout = content.layout(f32::from(font_size), f32::from(char_width));
            let width = layout.width + layout.margin_left + layout.margin_right;
            (width > 0.0).then_some((width, content))
        };
    let whole_line_shift = if row.first {
        state
            .rich_decorations
            .iter()
            .filter(|decoration| decoration.is_whole_line && decoration.start.line == model_line)
            .filter_map(|decoration| before_width(decoration).map(|(width, _)| width))
            .sum()
    } else {
        0.0
    };
    struct InlineBeforeAtom {
        column: usize,
        width: f32,
        style: qraft_editor::ContentStyle,
    }
    let mut before_atoms: Vec<InlineBeforeAtom> = state
        .rich_decorations
        .iter()
        .filter(|decoration| {
            injected.is_none() && !decoration.is_whole_line && decoration.start.line == model_line
        })
        .filter_map(|decoration| {
            let column = decoration.start.column.min(raw_len);
            if column < raw_seg_start || column >= raw_seg_end {
                return None;
            }
            let (width, style) = before_width(decoration)?;
            Some(InlineBeforeAtom {
                column,
                width,
                style,
            })
        })
        .collect();
    before_atoms.sort_by_key(|atom| atom.column);
    let shift_layout = RowShiftLayout {
        whole_line: whole_line_shift,
        atoms: before_atoms
            .iter()
            .map(|atom| (atom.column, atom.width))
            .collect(),
    };
    state
        .before_shifts
        .borrow_mut()
        .insert((model_line, row.first), shift_layout.clone());
    let row_x = |column: usize| {
        geometry.x(column, char_width, scroll_left) + px(shift_layout.shift_before(column))
    };
    let row_width =
        |start: usize, end: usize| -> Pixels { (row_x(end) - row_x(start)).max(px(1.)) };
    let mut children: Vec<AnyElement> = Vec::new();

    let all_empty = state.selections.iter().all(Selection::is_empty);
    let primary_line = state.primary_selection().head.line;
    if all_empty && primary_line == model_line {
        children.push(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top_0()
                .h(line_height)
                .bg(current_line_color)
                .into_any_element(),
        );
    }
    // 问题诊断整行弱背景：有诊断覆盖该行的行块。
    if let Some(diagnostic) = overlays.diagnostics.first()
        && model_line >= diagnostic.start.line
        && model_line <= diagnostic.end.line
    {
        children.push(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top_0()
                .h(line_height)
                .bg(diagnostic.color.opacity(0.08))
                .into_any_element(),
        );
    }

    // 问题标记整行弱背景：severity 决定颜色（行级别映射按版本缓存）。
    if let Some(rank) = state.line_severity_maps().1.get(&model_line).copied() {
        let color = match rank {
            0 => theme.danger,
            1 => theme.warning,
            2 => theme.primary,
            _ => theme.muted_foreground,
        };
        children.push(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top_0()
                .h(line_height)
                .bg(color.opacity(0.08))
                .into_any_element(),
        );
    }

    // 富装饰背景：整行或范围着色（`define_decoration_type` / `set_rich_decorations`）。
    for decoration in &state.rich_decorations {
        if decoration.start.line > model_line || decoration.end.line < model_line {
            continue;
        }
        let Some(kind) = state.rich_decoration_types.get(&decoration.key) else {
            continue;
        };
        let style = kind.style(rich_dark);
        let Some(background) = style.background_color.as_ref().and_then(resolve_css_color) else {
            continue;
        };
        let (start_col, end_col) = if style.is_whole_line {
            (0, raw_len)
        } else {
            (
                if decoration.start.line == model_line {
                    decoration.start.column.min(raw_len)
                } else {
                    0
                },
                if decoration.end.line == model_line {
                    decoration.end.column.min(raw_len)
                } else {
                    raw_len
                },
            )
        };
        let clipped_start = start_col.max(raw_seg_start);
        let clipped_end = end_col.min(raw_seg_end);
        if clipped_start < clipped_end {
            children.push(
                div()
                    .absolute()
                    .left(row_x(map_col(clipped_start)))
                    .top_0()
                    .w(row_width(map_col(clipped_start), map_col(clipped_end)))
                    .h(line_height)
                    .bg(background.opacity(style.opacity.unwrap_or(1.0)))
                    .into_any_element(),
            );
        }
    }

    // 选区背景。
    for (index, selection) in state.selections.iter().enumerate() {
        let _ = index;
        if selection.is_empty() {
            continue;
        }
        let (start, end) = (selection.start(), selection.end());
        if model_line < start.line || model_line > end.line {
            continue;
        }
        let start_col = if model_line == start.line {
            start.column
        } else {
            0
        };
        let end_col = if model_line == end.line {
            end.column
        } else {
            raw_len
        };
        let clipped_start = start_col.max(raw_seg_start);
        let clipped_end = end_col.min(raw_seg_end);
        if clipped_start >= clipped_end {
            continue;
        }
        let (display_start, display_end) = (map_col(clipped_start), map_col(clipped_end));
        let left = row_x(display_start);
        let width = row_width(display_start, display_end);
        let mut block = div()
            .absolute()
            .left(left)
            .top_0()
            .w(width)
            .h(line_height)
            .bg(selection_color);
        if state.rounded_selection && start.line == end.line {
            block = block.rounded(px(2.));
        }
        children.push(block.into_any_element());
    }

    // 选区锚点竖条（`anchorSelect.css` 的 2px #007ACC）。
    if let Some(anchor) = state.model.borrow().text.selection_anchor()
        && anchor.line == model_line
        && anchor.column >= raw_seg_start
        && (anchor.column < raw_seg_end || (anchor.column == raw_seg_end && row.end_col >= raw_len))
    {
        children.push(
            div()
                .absolute()
                .left(row_x(anchor.column))
                .top_0()
                .w(px(2.))
                .h(line_height)
                .bg(gpui::Hsla::from(gpui::rgb(0x0000_7ACC)))
                .into_any_element(),
        );
    }

    // 范围装饰与匹配高亮。
    for decoration in overlays.decorations {
        let (start, end) = (decoration.start, decoration.end);
        if model_line < start.line || model_line > end.line {
            continue;
        }
        let start_col = if model_line == start.line {
            start.column
        } else {
            0
        };
        let end_col = if model_line == end.line {
            end.column
        } else {
            raw_len
        };
        let clipped_start = start_col.max(raw_seg_start);
        let clipped_end = end_col.min(raw_seg_end);
        if clipped_start >= clipped_end {
            continue;
        }
        let (display_start, display_end) = (map_col(clipped_start), map_col(clipped_end));
        let left = row_x(display_start);
        let width = row_width(display_start, display_end);
        let block = div().absolute().left(left).top_0().w(width).h(line_height);
        children.push(if decoration.frame {
            block
                .border_1()
                .border_color(decoration.color)
                .into_any_element()
        } else {
            block.bg(decoration.color).into_any_element()
        });
    }
    for diagnostic in overlays.diagnostics {
        let (start, end) = (diagnostic.start, diagnostic.end);
        if model_line < start.line || model_line > end.line {
            continue;
        }
        let start_col = if model_line == start.line {
            start.column
        } else {
            0
        };
        let end_col = if model_line == end.line {
            end.column
        } else {
            raw_len
        };
        let clipped_start = start_col.max(raw_seg_start);
        let clipped_end = end_col.min(raw_seg_end);
        if clipped_start >= clipped_end {
            continue;
        }
        let (display_start, display_end) = (map_col(clipped_start), map_col(clipped_end));
        children.push(
            div()
                .absolute()
                .left(row_x(display_start))
                .top(line_height - px(2.))
                .w(row_width(display_start, display_end))
                .h(px(1.5))
                .bg(diagnostic.color)
                .into_any_element(),
        );
    }
    for highlight in overlays.highlights {
        let (start, end) = (highlight.start, highlight.end);
        if model_line < start.line || model_line > end.line {
            continue;
        }
        let start_col = if model_line == start.line {
            start.column
        } else {
            0
        };
        let end_col = if model_line == end.line {
            end.column
        } else {
            raw_len
        };
        let clipped_start = start_col.max(raw_seg_start);
        let clipped_end = end_col.min(raw_seg_end);
        if clipped_start >= clipped_end {
            continue;
        }
        let (display_start, display_end) = (map_col(clipped_start), map_col(clipped_end));
        children.push(
            div()
                .absolute()
                .left(row_x(display_start))
                .top_0()
                .w(row_width(display_start, display_end))
                .h(line_height)
                .bg(highlight.color)
                .into_any_element(),
        );
    }

    // 当前选区相同文本的其余命中（Monaco selectionHighlight 语义）。
    for highlight in overlays.selection {
        let (start, end) = (highlight.start, highlight.end);
        if model_line < start.line || model_line > end.line {
            continue;
        }
        let start_col = if model_line == start.line {
            start.column
        } else {
            0
        };
        let end_col = if model_line == end.line {
            end.column
        } else {
            raw_len
        };
        let clipped_start = start_col.max(raw_seg_start);
        let clipped_end = end_col.min(raw_seg_end);
        if clipped_start >= clipped_end {
            continue;
        }
        let (display_start, display_end) = (map_col(clipped_start), map_col(clipped_end));
        children.push(
            div()
                .absolute()
                .left(row_x(display_start))
                .top_0()
                .w(row_width(display_start, display_end))
                .h(line_height)
                .bg(highlight.color)
                .into_any_element(),
        );
    }

    // 内置查找/替换的高亮（当前项用主色，其余用弱高亮）。
    for matched in overlays.find {
        let (start, end) = (matched.start, matched.end);
        if model_line < start.line || model_line > end.line {
            continue;
        }
        let start_col = if model_line == start.line {
            start.column
        } else {
            0
        };
        let end_col = if model_line == end.line {
            end.column
        } else {
            raw_len
        };
        let clipped_start = start_col.max(raw_seg_start);
        let clipped_end = end_col.min(raw_seg_end).max(clipped_start);
        if clipped_start > clipped_end
            || (clipped_start == clipped_end && clipped_start < raw_seg_start)
        {
            continue;
        }
        let display_start = map_col(clipped_start);
        let display_end = map_col(clipped_end);
        let left = row_x(display_start);
        let width = if clipped_end == clipped_start {
            char_width
        } else {
            row_width(display_start, display_end)
        };
        let border = matched.border.unwrap_or(matched.color);
        children.push(
            div()
                .absolute()
                .left(left)
                .top_0()
                .w(width)
                .h(line_height)
                .bg(matched.color)
                .border_1()
                .border_color(border)
                .into_any_element(),
        );
    }

    // 空白字符可视化（none / boundary / selection / trailing / all），语义对齐 rscode `whitespace.rs`。
    let whitespace_mode = if state.whitespace_mode != WhitespaceMode::None {
        state.whitespace_mode
    } else if state.render_whitespace {
        WhitespaceMode::All
    } else {
        WhitespaceMode::None
    };
    if whitespace_mode != WhitespaceMode::None {
        let marker = theme.muted_foreground.opacity(0.45);
        let mode = match whitespace_mode {
            WhitespaceMode::None => "none",
            WhitespaceMode::Boundary => "boundary",
            WhitespaceMode::Selection => "selection",
            WhitespaceMode::Trailing => "trailing",
            WhitespaceMode::All => "all",
        };
        let line_selections: Vec<std::ops::Range<usize>> = state
            .selections
            .iter()
            .filter(|selection| !selection.is_empty())
            .filter_map(|selection| {
                let (start, end) = (selection.start(), selection.end());
                if model_line < start.line || model_line > end.line {
                    return None;
                }
                let left = if model_line == start.line {
                    start.column
                } else {
                    0
                };
                let right = if model_line == end.line {
                    end.column
                } else {
                    raw_len
                };
                (left < right).then_some(left..right)
            })
            .collect();
        let marks = qraft_editor::whitespace_marks(raw_line, mode, &line_selections, raw_seg_end);
        let base = marks.first().copied().unwrap_or(raw_seg_end);
        let chars: Vec<char> = raw_line
            .chars()
            .skip(base)
            .take(raw_seg_end - base)
            .collect();
        let mut drawn = 0usize;
        for col in marks {
            if col < raw_seg_start {
                continue;
            }
            if drawn >= 400 {
                break;
            }
            let Some(ch) = chars.get(col - base).copied() else {
                continue;
            };
            match ch {
                ' ' => {
                    drawn += 1;
                    children.push(
                        div()
                            .absolute()
                            .left(row_x(col) + char_width * 0.5 - px(1.))
                            .top(line_height * 0.5 - px(1.))
                            .w(px(2.))
                            .h(px(2.))
                            .rounded(px(1.))
                            .bg(marker)
                            .into_any_element(),
                    );
                }
                '\t' => {
                    drawn += 1;
                    children.push(
                        div()
                            .absolute()
                            .left(row_x(col))
                            .top_0()
                            .h(line_height)
                            .text_size(font_size * 0.8)
                            .text_color(marker)
                            .child("→")
                            .into_any_element(),
                    );
                }
                _ => {}
            }
        }
    }

    // 控制字符可视化（`editor.renderControlCharacters`）。
    if state.render_control_characters && injected.is_none() {
        let marker = theme.muted_foreground.opacity(0.55);
        let mut drawn = 0usize;
        for (col, ch) in raw_line.chars().enumerate() {
            if col < raw_seg_start {
                continue;
            }
            if col >= raw_seg_end || drawn >= 200 {
                break;
            }
            let code = ch as u32;
            if ch == '\t' || !(code <= 0x1F || code == 0x7F) {
                continue;
            }
            let symbol = if code == 0x7F {
                "\u{2421}".to_string()
            } else {
                char::from_u32(0x2400 + code).map_or_else(String::new, |c| c.to_string())
            };
            if symbol.is_empty() {
                continue;
            }
            drawn += 1;
            children.push(
                div()
                    .absolute()
                    .left(row_x(col))
                    .top_0()
                    .h(line_height)
                    .text_size(font_size * 0.85)
                    .line_height(line_height)
                    .text_color(marker)
                    .child(symbol)
                    .into_any_element(),
            );
        }
    }

    // 颜色字面量色条（`editor.colorDecorators`）：画在行底，避免覆盖字面量字形。
    if state.color_decorators && injected.is_none() {
        for decorator in qraft_editor::color_decorators(raw_line) {
            let start = decorator.range.start.max(raw_seg_start);
            let end = decorator.range.end.min(raw_seg_end);
            if start >= end {
                continue;
            }
            let display_start = map_col(start);
            let display_end = map_col(end);
            let left = row_x(display_start);
            let width = row_width(display_start, display_end);
            children.push(
                div()
                    .absolute()
                    .left(left + px(1.))
                    .top(line_height - px(3.))
                    .w((width - px(2.)).max(px(2.)))
                    .h(px(2.))
                    .rounded(px(1.))
                    .bg(gpui::Hsla::from(gpui::Rgba {
                        r: decorator.color.r,
                        g: decorator.color.g,
                        b: decorator.color.b,
                        a: decorator.color.a,
                    }))
                    .into_any_element(),
            );
        }
    }

    // 缩进参考线。
    if indent_guides {
        let indent_size = indent_size.max(1);
        let leading = raw_line
            .chars()
            .take_while(|ch| *ch == ' ' || *ch == '\t')
            .count();
        let guide_cols = visible_column(raw_line, leading, geometry.tab_size);
        let seg_visual_end = geometry.base_col
            + (f32::from(geometry.width(geometry.seg_start, geometry.seg_end, char_width))
                / f32::from(char_width).max(1.0))
            .round() as usize;
        let mut level = indent_size;
        while level <= guide_cols {
            if level >= geometry.base_col && level < seg_visual_end {
                let left = char_width * (level - geometry.base_col + geometry.indent_cols) as f32
                    - scroll_left;
                let active = state.highlight_active_indent_guide
                    && active_indent.1 > 0
                    && active_indent.0.contains(&model_line)
                    && level == active_indent.1.saturating_mul(indent_size);
                children.push(
                    div()
                        .absolute()
                        .left(left)
                        .top_0()
                        .w(if active { px(2.) } else { px(1.) })
                        .h(line_height)
                        .bg(if active {
                            theme.primary.opacity(0.55)
                        } else {
                            theme.border.opacity(0.6)
                        })
                        .into_any_element(),
                );
            }
            level += indent_size;
        }
    }

    // 括号对引导线：活动匹配对跨行时沿较小可视列画纵向引导，闭括号行补横向连接。
    if let Some(guide) = bracket_guide
        && row.first
        && guide.open_line <= model_line
        && model_line <= guide.close_line
    {
        let left = char_width * guide.column as f32 - scroll_left;
        let color = theme.primary.opacity(0.5);
        children.push(
            div()
                .absolute()
                .left(left)
                .top_0()
                .w(px(1.))
                .h(line_height)
                .bg(color)
                .into_any_element(),
        );
        if model_line == guide.close_line && guide.close_column > guide.column {
            let end = char_width * guide.close_column as f32 - scroll_left;
            children.push(
                div()
                    .absolute()
                    .left(left)
                    .top(line_height * 0.5)
                    .w((end - left).max(px(1.)))
                    .h(px(1.))
                    .bg(color)
                    .into_any_element(),
            );
        }
    }

    // 括号匹配高亮。
    if let Some(pair) = bracket_pair {
        let mut columns = Vec::with_capacity(2);
        if pair.open.line == model_line {
            columns.push(pair.open.column);
        }
        if pair.close.line == model_line {
            columns.push(pair.close.column);
        }
        for column in columns {
            if column < raw_seg_start || column >= raw_seg_end {
                continue;
            }
            children.push(
                div()
                    .absolute()
                    .left(row_x(map_col(column)))
                    .top_0()
                    .w(char_width)
                    .h(line_height)
                    .bg(theme.primary.opacity(0.16))
                    .border_1()
                    .border_color(theme.primary.opacity(0.65))
                    .into_any_element(),
            );
        }
    }

    // 语法高亮 run（裁剪到当前折行段）；非注入行复用共享 token 缓存，避免每帧复制。
    let tokens: Rc<qraft_editor::LineTokens> = if injected.is_some() {
        model.display_line_tokens_shared(model_line, geometry.expanded.as_ref())
    } else {
        model.line_tokens_shared(model_line)
    };
    let mut runs: Vec<(Range<usize>, HighlightStyle)> = tokens
        .tokens
        .iter()
        .filter_map(|token| {
            let start = token.start.max(geometry.seg_start_byte);
            let end = token.end.min(geometry.seg_end_byte);
            (start < end).then(|| {
                (
                    start - geometry.seg_start_byte..end - geometry.seg_start_byte,
                    token_highlight(token.kind, theme),
                )
            })
        })
        .collect();
    if injected.is_some() {
        runs.sort_by_key(|(range, _)| range.start);
    } else {
        for decoration in overlays.text_decorations {
            let (start_pos, end_pos) = (decoration.start, decoration.end);
            if model_line < start_pos.line || model_line > end_pos.line {
                continue;
            }
            let start_col = if model_line == start_pos.line {
                start_pos.column
            } else {
                0
            };
            let end_col = if model_line == end_pos.line {
                end_pos.column
            } else {
                raw_len
            };
            let clipped_start = start_col.max(geometry.seg_start);
            let clipped_end = end_col.min(geometry.seg_end);
            if clipped_start >= clipped_end {
                continue;
            }
            let start_byte = char_to_expanded_byte(raw_line, clipped_start, geometry.tab_size);
            let end_byte = char_to_expanded_byte(raw_line, clipped_end, geometry.tab_size);
            let start = start_byte.saturating_sub(geometry.seg_start_byte);
            let end = end_byte.saturating_sub(geometry.seg_start_byte);
            if start < end {
                runs.push((start..end, decoration.style));
            }
        }
        runs.sort_by_key(|(range, _)| range.start);
    }

    let push_text_segment = |children: &mut Vec<AnyElement>, start_col: usize, end_col: usize| {
        let start_byte = char_to_expanded_byte(raw_line, start_col, geometry.tab_size)
            .saturating_sub(geometry.seg_start_byte);
        let end_byte = char_to_expanded_byte(raw_line, end_col, geometry.tab_size)
            .saturating_sub(geometry.seg_start_byte);
        if start_byte >= end_byte {
            return;
        }
        let slice = geometry.expanded[start_byte..end_byte].to_string();
        let seg_runs: Vec<(Range<usize>, HighlightStyle)> = runs
            .iter()
            .filter_map(|(range, style)| {
                let start = range.start.max(start_byte);
                let end = range.end.min(end_byte);
                (start < end).then(|| (start - start_byte..end - start_byte, *style))
            })
            .collect();
        let x = row_x(start_col) + px(shift_layout.width_at(start_col));
        children.push(
            div()
                .absolute()
                .left(x)
                .top_0()
                .h(line_height)
                .whitespace_nowrap()
                .text_color(theme.foreground)
                .text_size(font_size)
                .line_height(line_height)
                .child(StyledText::new(SharedString::from(slice)).with_highlights(seg_runs))
                .into_any_element(),
        );
    };
    if geometry.expanded.is_empty() {
        children.push(
            div()
                .absolute()
                .left(row_x(raw_seg_start) + px(shift_layout.width_at(raw_seg_start)))
                .top_0()
                .h(line_height)
                .into_any_element(),
        );
    } else {
        let mut cursor = raw_seg_start;
        let mut atom_index = 0;
        while atom_index < before_atoms.len() {
            let column = before_atoms[atom_index]
                .column
                .clamp(raw_seg_start, raw_seg_end);
            if column > cursor {
                push_text_segment(&mut children, cursor, column);
                cursor = column;
            }
            while atom_index < before_atoms.len() && before_atoms[atom_index].column == column {
                atom_index += 1;
            }
        }
        if cursor < raw_seg_end {
            push_text_segment(&mut children, cursor, raw_seg_end);
        }
    }

    // 富装饰 `hidden_text`：用编辑区背景覆盖被隐藏的模型文本（不改变列宽与命中映射）。
    for decoration in &state.rich_decorations {
        if !decoration.hides_text {
            continue;
        }
        let (start_col, end_col) = if decoration.is_whole_line {
            (0, raw_len)
        } else if model_line >= decoration.start.line && model_line <= decoration.end.line {
            let start = if model_line == decoration.start.line {
                decoration.start.column
            } else {
                0
            };
            let end = if model_line == decoration.end.line {
                decoration.end.column
            } else {
                raw_len
            };
            (start.min(raw_len), end.min(raw_len))
        } else {
            continue;
        };
        let clipped_start = start_col.max(raw_seg_start);
        let clipped_end = end_col.min(raw_seg_end);
        if clipped_start < clipped_end {
            let left_col = map_col(clipped_start);
            let right_col = map_col(clipped_end);
            children.push(
                div()
                    .absolute()
                    .left(row_x(left_col))
                    .top_0()
                    .w(row_width(left_col, right_col))
                    .h(line_height)
                    .bg(theme.background)
                    .into_any_element(),
            );
        }
    }

    // 富装饰 `before`：整行前缀贴行首；非整行内容盒插在字符列前并已计入行布局偏移。
    for decoration in &state.rich_decorations {
        if !decoration.is_whole_line
            || decoration.start.line != model_line
            || !row.first
            || state.before_shift(model_line, true) <= 0.0
        {
            continue;
        }
        let Some((_, content_style)) = before_width(decoration) else {
            continue;
        };
        let left = geometry.x(map_col(0), char_width, scroll_left);
        if let Some(element) = rich_content_box(
            content_style,
            theme,
            font_size,
            char_width,
            line_height,
            left,
        ) {
            children.push(element);
        }
    }
    let mut atom_column = usize::MAX;
    let mut same_column_offset = 0.0_f32;
    for atom in &before_atoms {
        if atom.column != atom_column {
            atom_column = atom.column;
            same_column_offset = 0.0;
        }
        let left = row_x(atom.column) + px(same_column_offset);
        if let Some(element) = rich_content_box(
            atom.style.clone(),
            theme,
            font_size,
            char_width,
            line_height,
            left,
        ) {
            children.push(element);
        }
        same_column_offset += atom.width;
    }

    // 链接下划线：Ctrl/Cmd 按下时提示可点击的 http/https 链接。
    if state.link_modifier_down && injected.is_none() {
        for link in state.links_for_line(model_line).iter() {
            if !link.is_openable() {
                continue;
            }
            let range = link.char_range();
            let clipped_start = range.start.max(raw_seg_start);
            let clipped_end = range.end.min(raw_seg_end);
            if clipped_start >= clipped_end {
                continue;
            }
            children.push(
                div()
                    .absolute()
                    .left(row_x(clipped_start))
                    .top(line_height - px(2.))
                    .w(row_width(clipped_start, clipped_end))
                    .h(px(1.))
                    .bg(theme.primary)
                    .into_any_element(),
            );
        }
    }

    // 幽灵文本（inline completion）：仅主光标为空选区且位于建议位置时绘制。
    if let Some(ghost) = &state.ghost_text
        && injected.is_none()
        && state.primary_selection().is_empty()
        && state.primary_selection().head == ModelPosition::new(ghost.line, ghost.column)
        && ghost.line == model_line
        && ghost.column >= raw_seg_start
        && (ghost.column < raw_seg_end || (ghost.column == raw_seg_end && row.end_col >= raw_len))
    {
        children.push(
            div()
                .absolute()
                .left(row_x(ghost.column))
                .top_0()
                .h(line_height)
                .whitespace_nowrap()
                .text_size(font_size)
                .line_height(line_height)
                .text_color(theme.muted_foreground.opacity(0.55))
                .child(ghost.text.clone())
                .into_any_element(),
        );
    }

    // IME 组合区间下划线。
    if injected.is_none()
        && let Some(marked) = &state.ime_marked
        && let Some((start_col, end_col)) =
            marked_columns_on_line(state, marked, model_line, raw_line)
    {
        let clipped_start = start_col.max(geometry.seg_start);
        let clipped_end = end_col.min(geometry.seg_end);
        if clipped_start < clipped_end {
            children.push(
                div()
                    .absolute()
                    .left(row_x(map_col(clipped_start)))
                    .bottom_0()
                    .w(row_width(map_col(clipped_start), map_col(clipped_end)))
                    .h(px(2.))
                    .bg(theme.primary)
                    .into_any_element(),
            );
        }
    }

    // 富装饰 `after` 内容盒：在装饰结束行的最后一个折行段之后绘制。
    if row.end_col >= raw_len {
        for decoration in &state.rich_decorations {
            if decoration.end.line != model_line {
                continue;
            }
            let Some(kind) = state.rich_decoration_types.get(&decoration.key) else {
                continue;
            };
            let style = kind.style(rich_dark);
            let own = decoration
                .render_options
                .as_ref()
                .and_then(|options| options.attachment(rich_dark, 1));
            let content_style = qraft_editor::ContentStyle::cascade(style.after.as_ref(), own);
            let after_col = if decoration.is_whole_line {
                raw_len
            } else {
                decoration.end.column.min(raw_len)
            };
            let left = row_x(map_col(after_col));
            if let Some(element) = rich_content_box(
                content_style,
                theme,
                font_size,
                char_width,
                line_height,
                left,
            ) {
                children.push(element);
            }
        }
    }

    // 光标（闪烁与平滑/相位/展开动画统一由光标外观给出透明度与纵向缩放）。
    let cursor_look = state.cursor_look(focused);
    if cursor_look.opacity > 0.01 {
        let scale_y = cursor_look.scale_y.clamp(0.05, 1.0);
        let cursor_height = line_height * scale_y;
        let cursor_top = (line_height - cursor_height) * 0.5;
        for (index, selection) in state.selections.iter().enumerate() {
            let head = selection.head;
            if head.line != model_line {
                continue;
            }
            let owns = head.column >= raw_seg_start
                && (head.column < raw_seg_end
                    || (head.column == raw_seg_end && raw_seg_end >= raw_len));
            if !owns {
                continue;
            }
            let color = if index == 0 {
                caret_color
            } else {
                theme.primary
            };
            let left = if index == 0
                && let Some((line, column)) = glide
                && line == model_line
            {
                let whole = column.max(0.0) as usize;
                let fraction = (column - whole as f32).clamp(0.0, 1.0);
                let x0 = row_x(map_col(whole.min(raw_len)));
                let x1 = row_x(map_col((whole + 1).min(raw_len)));
                x0 + (x1 - x0) * fraction
            } else {
                row_x(map_col(head.column))
            };
            let cursor = match state.cursor_style {
                CursorStyle::Block => div()
                    .absolute()
                    .left(left)
                    .top(cursor_top)
                    .w(char_width)
                    .h(cursor_height)
                    .bg(color.opacity(0.55)),
                CursorStyle::BlockOutline => div()
                    .absolute()
                    .left(left)
                    .top(cursor_top)
                    .w(char_width)
                    .h(cursor_height)
                    .border_1()
                    .border_color(color),
                CursorStyle::Underline => div()
                    .absolute()
                    .left(left)
                    .bottom_0()
                    .w(char_width)
                    .h(px(2.))
                    .bg(color),
                CursorStyle::UnderlineThin => div()
                    .absolute()
                    .left(left)
                    .bottom_0()
                    .w(char_width)
                    .h(px(1.))
                    .bg(color),
                CursorStyle::LineThin => div()
                    .absolute()
                    .left(left)
                    .top(cursor_top)
                    .w(px(1.))
                    .h(cursor_height)
                    .bg(color),
                CursorStyle::Line => div()
                    .absolute()
                    .left(left)
                    .top(cursor_top)
                    .w(px(2.))
                    .h(cursor_height)
                    .bg(color),
            };
            children.push(cursor.opacity(cursor_look.opacity).into_any_element());
        }
    }

    let _ = &mut children;
    div()
        .absolute()
        .left(px(0.))
        .top(y)
        .right_0()
        .h(line_height)
        .overflow_hidden()
        .children(children)
        .into_any_element()
}

fn render_hover_popup(
    state_entity: &Entity<CodeEditorState>,
    cx: &mut App,
    theme: &gpui::component::Theme,
    gutter_width: Pixels,
    scroll_left: Pixels,
    line_height: Pixels,
    char_width: Pixels,
) -> Option<AnyElement> {
    let state = state_entity.read(cx);
    let hover = state.hover.as_ref()?;
    if hover.text.trim().is_empty() {
        return None;
    }
    let position = ModelPosition::new(hover.line, hover.column);
    let text = state.model.line(hover.line);
    let tab_size = state.model.tab_size();
    let visible = visible_column(&text, hover.column, tab_size);
    let view_line = state.view_line_for_position(position);
    let left = gutter_width + char_width * visible as f32 - scroll_left;
    let top = line_height * view_line as f32 + px(state.view_zones.offset_before_line(hover.line))
        - state.scroll_top
        + line_height;
    let cleaned = hover.text.replace("**", "").replace('`', "");
    let lines: Vec<String> = cleaned.lines().take(10).map(str::to_string).collect();
    let line_count = lines.len().max(1);
    let mut content = div().flex().flex_col().gap(px(2.));
    for line in lines {
        content = content.child(
            div()
                .min_w_0()
                .whitespace_normal()
                .child(if line.is_empty() {
                    " ".to_string()
                } else {
                    line
                }),
        );
    }
    let viewport = state.frame.viewport;
    let panel_height = (16.0 + 17.0 * line_count as f32 + 2.0 * (line_count - 1) as f32).min(220.0);
    let max_left = (f32::from(viewport.width) - 360.0 - 4.0).max(4.0);
    let max_top = (f32::from(viewport.height) - panel_height - 4.0).max(4.0);
    Some(
        div()
            .id("editor-hover-popup")
            .test_support()
            .occlude()
            .absolute()
            .left(px(f32::from(left.max(px(4.))).min(max_left)))
            .top(px(f32::from(top.max(px(4.))).min(max_top)))
            .w(px(360.))
            .max_h(px(220.))
            .overflow_hidden()
            .rounded(px(8.))
            .border_1()
            .border_color(theme.border.opacity(0.9))
            .bg(theme.popover)
            .shadow(vec![
                gpui::BoxShadow::new(px(0.), px(4.), gpui::black().opacity(0.28))
                    .blur_radius(px(8.)),
            ])
            .p(px(8.))
            .text_size(px(12.))
            .line_height(px(17.))
            .text_color(theme.foreground)
            .child(content)
            .into_any_element(),
    )
}

fn render_signature_help(
    state_entity: &Entity<CodeEditorState>,
    cx: &mut App,
    theme: &gpui::component::Theme,
    gutter_width: Pixels,
    scroll_left: Pixels,
    line_height: Pixels,
    char_width: Pixels,
) -> Option<AnyElement> {
    let state = state_entity.read(cx);
    let popup = state.signature_help.as_ref()?;
    let head = state.primary_selection().head;
    let text = state.model.line(head.line);
    let visible = visible_column(&text, head.column, state.model.tab_size());
    let view_line = state.view_line_for_position(head);
    let left = gutter_width + char_width * visible as f32 - scroll_left;
    let top = line_height * view_line as f32 + px(state.view_zones.offset_before_line(head.line))
        - state.scroll_top
        + line_height;
    let viewport = state.frame.viewport;
    let active = popup
        .active_parameter
        .min(popup.parameters.len().saturating_sub(1));
    let mut content = div()
        .flex()
        .flex_wrap()
        .items_baseline()
        .font_family(theme.mono_font_family.clone())
        .text_size(px(12.))
        .line_height(px(18.))
        .child(format!("{}(", popup.prefix));
    for (index, parameter) in popup.parameters.iter().enumerate() {
        if index > 0 {
            content = content.child(", ");
        }
        if !popup.parameters.is_empty() && index == active {
            content = content.child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.primary)
                    .child(parameter.clone()),
            );
        } else {
            content = content.child(parameter.clone());
        }
    }
    content = content.child(")");
    let max_left = (f32::from(viewport.width) - 520.0 - 4.0).max(4.0);
    let max_top = (f32::from(viewport.height) - 46.0 - 4.0).max(4.0);
    let panel_left = f32::from(left.max(px(4.))).min(max_left);
    let panel_top = f32::from(top.max(px(4.))).min(max_top);
    Some(
        div()
            .id("editor-signature-help")
            .test_support()
            .occlude()
            .absolute()
            .left(px(panel_left))
            .top(px(panel_top))
            .max_w(px(520.))
            .overflow_hidden()
            .rounded(px(8.))
            .border_1()
            .border_color(theme.border.opacity(0.9))
            .bg(theme.popover)
            .shadow(vec![
                gpui::BoxShadow::new(px(0.), px(4.), gpui::black().opacity(0.28))
                    .blur_radius(px(8.)),
            ])
            .px(px(10.))
            .py(px(6.))
            .text_color(theme.foreground)
            .child(content)
            .into_any_element(),
    )
}

fn marked_columns_on_line(
    state: &CodeEditorState,
    marked: &Range<usize>,
    model_line: usize,
    raw_line: &str,
) -> Option<(usize, usize)> {
    let line_chars = raw_line.chars().count();
    let (line_start_utf16, line_end_utf16) = {
        let inner = state.model.borrow();
        let document = inner.text.document();
        let eol = inner.text.eol();
        let value = inner.text.text();
        let start = document.position_to_byte_with_eol(ModelPosition::new(model_line, 0), eol);
        let end =
            document.position_to_byte_with_eol(ModelPosition::new(model_line, line_chars), eol);
        (
            utf16_len(&value[..start.min(value.len())]),
            utf16_len(&value[..end.min(value.len())]),
        )
    };
    if marked.start >= line_end_utf16 || marked.end <= line_start_utf16 {
        return None;
    }
    let start = marked.start.max(line_start_utf16) - line_start_utf16;
    let end = marked.end.min(line_end_utf16) - line_start_utf16;
    Some((
        utf16_col_to_char(raw_line, start),
        utf16_col_to_char(raw_line, end),
    ))
}

fn completion_kind_label(kind: Option<lsp_types::CompletionItemKind>) -> &'static str {
    use lsp_types::CompletionItemKind as Kind;
    match kind {
        Some(Kind::METHOD | Kind::FUNCTION) => "fn",
        Some(Kind::VARIABLE) => "var",
        Some(Kind::FIELD) => "field",
        Some(Kind::STRUCT) => "struct",
        Some(Kind::CLASS) => "class",
        Some(Kind::MODULE) => "mod",
        Some(Kind::KEYWORD) => "kw",
        Some(Kind::SNIPPET) => "snip",
        Some(Kind::CONSTANT) => "const",
        Some(Kind::ENUM) => "enum",
        Some(Kind::INTERFACE) => "iface",
        Some(Kind::PROPERTY) => "prop",
        Some(Kind::UNIT) => "unit",
        Some(Kind::VALUE) => "val",
        Some(Kind::ENUM_MEMBER) => "variant",
        Some(Kind::TYPE_PARAMETER) => "type",
        Some(Kind::OPERATOR) => "op",
        Some(Kind::TEXT) => "text",
        Some(Kind::COLOR) => "color",
        Some(Kind::FILE) => "file",
        Some(Kind::REFERENCE) => "ref",
        Some(Kind::FOLDER) => "dir",
        Some(Kind::CONSTRUCTOR) => "ctor",
        Some(Kind::EVENT) => "event",
        _ => "",
    }
}

fn completion_documentation(item: &lsp_types::CompletionItem) -> Option<String> {
    let raw = match item.documentation.as_ref()? {
        lsp_types::Documentation::String(text) => text.clone(),
        lsp_types::Documentation::MarkupContent(markup) => markup.value.clone(),
    };
    let cleaned = raw.replace("**", "").replace('`', "");
    let lines: Vec<&str> = cleaned.lines().take(6).collect();
    (!lines.is_empty()).then(|| {
        lines.join(
            "
",
        )
    })
}

fn render_completion(
    state_entity: &Entity<CodeEditorState>,
    cx: &mut App,
    theme: &gpui::component::Theme,
    gutter_width: Pixels,
    scroll_left: Pixels,
    line_height: Pixels,
    labels_override: Option<&super::CompletionLabels>,
) -> Option<AnyElement> {
    let labels = labels_override.cloned().unwrap_or_default();
    let state = state_entity.read(cx);
    let popup = state.completion.as_ref()?;
    let loading = popup.loading;
    let head = state.primary_selection().head;
    let view_line = state.view_line_for_position(head);
    let text = state.model.line(head.line);
    let vis = visible_column(&text, head.column, state.model.tab_size());
    let left = gutter_width + state.frame.char_width * vis as f32 - scroll_left;
    let top = line_height * view_line as f32 + px(state.view_zones.offset_before_line(head.line))
        - state.scroll_top
        + line_height;
    let selected_item = (!loading)
        .then(|| popup.items.get(popup.selected))
        .flatten();
    let documentation = selected_item.and_then(completion_documentation);
    let status_only = loading || popup.items.is_empty();
    let width = if status_only {
        220.0
    } else if documentation.is_some() {
        360.0
    } else {
        300.0
    };
    let first = popup.selected.saturating_sub(3);
    let last = (first + 8).min(popup.items.len());
    let visible_rows = if status_only { 1 } else { last - first };
    let docs_height = documentation.as_ref().map_or(0.0, |docs| {
        (14.0 + docs.lines().count() as f32 * 18.0).min(120.0)
    });
    let panel_height = 8.0 + visible_rows as f32 * 22.0 + docs_height;
    let viewport = state.frame.viewport;
    let max_left = (f32::from(viewport.width) - width - 4.0).max(4.0);
    let max_top = (f32::from(viewport.height) - panel_height - 4.0).max(4.0);
    let panel_left = f32::from(left).clamp(4.0, max_left);
    let panel_top = f32::from(top).clamp(4.0, max_top);
    let status_accent = theme.primary.opacity(if loading { 0.85 } else { 0.45 });
    let mut list = div().flex().flex_col();
    if loading {
        list = list.child(
            div()
                .id("editor-completion-loading")
                .test_support()
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(24.))
                .px(px(8.))
                .text_color(theme.foreground.opacity(0.85))
                .child(div().w(px(2.)).h(px(12.)).rounded(px(1.)).bg(status_accent))
                .child(labels.loading.clone()),
        );
    } else if popup.items.is_empty() {
        list = list.child(
            div()
                .id("editor-completion-empty")
                .test_support()
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(24.))
                .px(px(8.))
                .text_color(theme.muted_foreground)
                .child(div().w(px(2.)).h(px(12.)).rounded(px(1.)).bg(status_accent))
                .child(labels.empty.clone()),
        );
    }
    for index in first..last {
        let item = &popup.items[index];
        let selected = index == popup.selected;
        let detail = item.detail.clone().unwrap_or_default();
        let kind = completion_kind_label(item.kind);
        let state_for_click = state_entity.clone();
        list = list.child(
            div()
                .id(SharedString::from(format!(
                    "editor-completion-item-{:?}-{index}",
                    state_entity.entity_id()
                )))
                .relative()
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(22.))
                .px(px(8.))
                .rounded(px(5.))
                .when(selected, |this| {
                    this.bg(theme.primary.opacity(0.16)).child(
                        div()
                            .absolute()
                            .left(px(1.))
                            .top(px(4.))
                            .bottom(px(4.))
                            .w(px(2.))
                            .rounded(px(1.))
                            .bg(theme.primary),
                    )
                })
                .text_color(theme.foreground)
                .when(!selected, |this| {
                    this.hover(|style| style.bg(theme.foreground.opacity(0.06)))
                })
                .on_mouse_down(MouseButton::Left, move |_, _window, cx| {
                    state_for_click.update(cx, |state, cx| {
                        if let Some(popup) = state.completion.as_mut() {
                            popup.selected = index;
                        }
                        state.accept_completion(cx);
                    });
                    cx.stop_propagation();
                })
                .when(!kind.is_empty(), |this| {
                    this.child(
                        div()
                            .w(px(42.))
                            .flex_shrink_0()
                            .text_size(px(11.))
                            .text_color(theme.muted_foreground.opacity(0.9))
                            .child(kind),
                    )
                })
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .child(item.label.clone()),
                )
                .when(!detail.is_empty(), |this| {
                    this.child(
                        div()
                            .flex_shrink_0()
                            .text_color(theme.muted_foreground.opacity(0.75))
                            .child(detail),
                    )
                }),
        );
    }
    let mut panel = div().flex().flex_col().gap(px(0.)).child(list);
    if let Some(docs) = documentation {
        panel = panel.child(
            div()
                .border_t_1()
                .border_color(theme.border.opacity(0.7))
                .px(px(10.))
                .pt(px(6.))
                .pb(px(2.))
                .max_h(px(120.))
                .overflow_hidden()
                .text_color(theme.muted_foreground)
                .whitespace_normal()
                .child(docs),
        );
    }
    Some(
        div()
            .id("editor-completion-popup")
            .test_support()
            .occlude()
            .absolute()
            .left(px(panel_left))
            .top(px(panel_top))
            .w(px(width))
            .max_h(px(360.))
            .overflow_hidden()
            .rounded(px(8.))
            .border_1()
            .border_color(theme.border.opacity(0.9))
            .bg(theme.popover)
            .shadow(vec![
                gpui::BoxShadow::new(px(0.), px(4.), gpui::black().opacity(0.28))
                    .blur_radius(px(8.)),
            ])
            .py(px(4.))
            .text_size(px(12.))
            .line_height(px(18.))
            .child(panel)
            .into_any_element(),
    )
}

fn char_to_expanded_byte(line: &str, column: usize, tab_size: usize) -> usize {
    let mut byte = 0usize;
    let mut visible = 0usize;
    for (index, ch) in line.chars().enumerate() {
        if index == column {
            return byte;
        }
        if ch == '\t' {
            let spaces = tab_size.max(1) - visible % tab_size.max(1);
            byte += spaces;
            visible += spaces;
        } else {
            byte += ch.len_utf8();
            visible += qraft_editor::display_char_width(ch, visible, tab_size.max(1));
        }
    }
    byte
}

fn byte_of_char(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map_or(text.len(), |(byte, _)| byte)
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

fn utf16_col_to_char(line: &str, utf16_col: usize) -> usize {
    let mut units = 0usize;
    for (index, ch) in line.chars().enumerate() {
        if units >= utf16_col {
            return index;
        }
        units += ch.len_utf16();
    }
    line.chars().count()
}

pub(crate) fn token_highlight(kind: TokenKind, theme: &gpui::component::Theme) -> HighlightStyle {
    let color = match kind {
        TokenKind::Keyword => Some(theme.primary),
        TokenKind::String => Some(theme.success),
        TokenKind::Comment => Some(theme.muted_foreground),
        TokenKind::Number | TokenKind::Constant => Some(theme.warning),
        TokenKind::Type => Some(theme.primary.opacity(0.85)),
        TokenKind::Function => Some(theme.primary),
        TokenKind::Attribute => Some(theme.warning),
        TokenKind::Operator | TokenKind::Punctuation => Some(theme.muted_foreground),
        TokenKind::Variable | TokenKind::Plain | TokenKind::Invalid => None,
    };
    let mut style = HighlightStyle::default();
    if let Some(color) = color {
        style.color = Some(color);
    }
    if kind == TokenKind::Comment {
        style.font_style = Some(gpui::FontStyle::Italic);
    }
    style
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full_row() -> WrapRow {
        WrapRow {
            model_line: 0,
            start_col: 0,
            end_col: usize::MAX,
            first: true,
            indent_cols: 0,
        }
    }

    #[test]
    fn row_geometry_without_tabs_reuses_raw_line() {
        let row = full_row();
        let geometry = row_geometry(&row, "let x = 1;".to_string(), 4);
        assert_eq!(geometry.seg_start, 0);
        assert_eq!(geometry.seg_end, 10);
        assert_eq!(geometry.base_col, 0);
        assert_eq!(geometry.seg_start_byte, 0);
        assert_eq!(geometry.seg_end_byte, 10);
        assert_eq!(geometry.raw_line, geometry.expanded);
        assert_eq!(geometry.x(3, px(8.), px(0.)), px(24.));
        assert_eq!(geometry.width(0, 3, px(8.)), px(24.));
    }

    #[test]
    fn row_geometry_with_fullwidth_and_wrapped_segment() {
        let row = WrapRow {
            model_line: 0,
            start_col: 1,
            end_col: 2,
            first: false,
            indent_cols: 0,
        };
        let geometry = row_geometry(&row, "汉a汉".to_string(), 4);
        assert_eq!(geometry.base_col, 2);
        assert_eq!(geometry.seg_start_byte, 3);
        assert_eq!(geometry.seg_end_byte, 4);
        assert_eq!(geometry.expanded.as_ref(), "a");
        assert_eq!(geometry.x(1, px(8.), px(0.)), px(0.));
        assert_eq!(geometry.x(2, px(8.), px(0.)), px(8.));
    }

    #[test]
    fn row_geometry_with_continuation_indent() {
        let row = WrapRow {
            model_line: 0,
            start_col: 4,
            end_col: 8,
            first: false,
            indent_cols: 4,
        };
        let geometry = row_geometry(&row, "    abcd".to_string(), 4);
        assert_eq!(geometry.base_col, 4);
        assert_eq!(geometry.x(4, px(8.), px(0.)), px(32.));
        assert_eq!(geometry.x(5, px(8.), px(0.)), px(40.));
        assert_eq!(geometry.width(4, 6, px(8.)), px(16.));
    }

    #[test]
    fn row_geometry_with_tabs_expands_for_layout() {
        let row = full_row();
        let geometry = row_geometry(&row, "a\tb".to_string(), 4);
        assert_eq!(geometry.expanded.as_ref(), "a   b");
        assert_eq!(geometry.seg_start_byte, 0);
        assert_eq!(geometry.seg_end_byte, 5);
        assert_eq!(geometry.x(2, px(8.), px(0.)), px(32.));
    }

    #[test]
    fn markers_map_to_line_severity_and_expand_ranges() {
        let marker = std::sync::Arc::new(
            qraft_editor::Marker::new(
                "owner",
                "file:///a",
                &serde_json::json!({
                    "severity": qraft_editor::markers::ERROR,
                    "message": "err",
                    "startLineNumber": 3,
                    "startColumn": 1,
                    "endLineNumber": 5,
                    "endColumn": 1,
                }),
            )
            .expect("marker"),
        );
        let decoration = qraft_editor::MarkerDecoration {
            marker,
            start: ModelPosition::new(2, 0),
            end: ModelPosition::new(4, 0),
        };
        let map = marker_line_severities(&[decoration]);
        assert_eq!(map.get(&2), Some(&0));
        assert_eq!(map.get(&3), Some(&0));
        assert_eq!(map.get(&4), Some(&0));
        assert_eq!(map.get(&1), None);
    }

    #[test]
    fn diagnostics_map_to_lines_with_strongest_severity() {
        let document = qraft_editor::TextDocument::from_text("abc\ndef\nghi");
        let diagnostic = |range: Range<usize>, severity| Diagnostic {
            range,
            severity,
            message: String::new(),
        };
        let map = diagnostic_line_severities(
            &[
                diagnostic(4..6, DiagnosticSeverity::Warning),
                diagnostic(0..9, DiagnosticSeverity::Error),
            ],
            &document,
        );
        assert_eq!(map.get(&0), Some(&0));
        assert_eq!(map.get(&1), Some(&0));
        assert_eq!(map.get(&2), Some(&0));
        let only_line_one =
            diagnostic_line_severities(&[diagnostic(4..6, DiagnosticSeverity::Warning)], &document);
        assert_eq!(only_line_one.get(&1), Some(&1));
        assert_eq!(only_line_one.get(&0), None);
        assert_eq!(only_line_one.get(&2), None);
    }

    #[test]
    fn css_colors_resolve_to_theme_colors_and_theme_ids_are_deferred() {
        let red = resolve_css_color(&qraft_editor::CssValue::Css("#ff0000".to_string()))
            .expect("parsed css color");
        assert!((red.l - 0.5).abs() < 0.05, "{red:?}");
        assert!(
            resolve_css_color(&qraft_editor::CssValue::Theme(
                "editor.background".to_string()
            ))
            .is_none()
        );
    }
}
