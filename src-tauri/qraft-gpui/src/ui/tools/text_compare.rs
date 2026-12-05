//! 文本比较（GPUI 视图）：双输入 + 对齐差异列表 + 统计 / 统一补丁。
//!
//! 差异语义对齐 Tauri 版（`TextCompare.tsx` / `components/text-diff/diff-utils.ts`）：
//! - 忽略空白：仅裁剪行尾空白（与 `stripTrailingWhitespacePerLine` 同口径）；
//! - 忽略大小写：比较前整行小写化；
//! - 忽略换行符：CRLF 归一为 LF。
//!
//! 差异只在点击「比较」时计算，不在每帧渲染里跑；任一侧输入超过 2MB 时
//! 跳过计算并提示，避免大文本把 UI 卡死。

// gpui 事件处理器统一使用 `&mut Context` 签名（与仓库现有工具一致），
// 即便个别分支只读；视图分支用 `if let/else` 表达错误/正常两态更直观。
#![allow(clippy::needless_pass_by_ref_mut, clippy::option_if_let_else)]


use std::sync::Arc;
use std::time::Duration;

use gpui::component::ActiveTheme;
use gpui::component::button::{Button, ButtonVariants};
use gpui::component::Sizable;
use gpui::component::input::{InputEvent, TextareaState};
use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Context, Hsla, InteractiveElement,
    IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, Subscription,
    Window, div, px,
    transparent_black, uniform_list,
};
use similar::{Algorithm, ChangeTag, DiffOp, TextDiff};

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 单侧输入超过该字节数时跳过差异计算（只保留提示，避免 UI 冻结）。
const MAX_INPUT_BYTES: usize = 2 * 1024 * 1024;
/// 差异行高度（`uniform_list` 要求逐行等高）。
const ROW_HEIGHT: f32 = 20.;
/// 行号槽宽度。
const GUTTER_WIDTH: f32 = 40.;

/// 文本比较视图。
#[allow(clippy::struct_excessive_bools)] // 三个比较选项 + 已比较 / 超大输入状态
pub struct TextCompareView {
    left: gpui::Entity<TextareaState>,
    right: gpui::Entity<TextareaState>,
    ignore_whitespace: bool,
    ignore_case: bool,
    ignore_eol: bool,
    rows: Arc<Vec<DiffRow>>,
    stats: DiffStats,
    patch: String,
    compared: bool,
    truncated: bool,
    /// 两侧输入变化后的防抖任务；新输入到来时替换旧任务。
    debounce_task: Option<gpui::Task<()>>,
    /// 防抖到期后回写视图需要窗口句柄。
    window_handle: AnyWindowHandle,
    _subs: Vec<Subscription>,
}

impl TextCompareView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let left = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.text_compare.placeholder_original"))
        });
        let right = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.text_compare.placeholder_modified"))
        });
        let window_handle = window.window_handle();
        let subs = vec![
            cx.subscribe(&left, |this: &mut ToolView, _state, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.text_compare_mut()
                {
                    view.schedule_diff(cx);
                }
            }),
            cx.subscribe(&right, |this: &mut ToolView, _state, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.text_compare_mut()
                {
                    view.schedule_diff(cx);
                }
            }),
        ];
        Self {
            left,
            right,
            // 与 Tauri 版一致：默认忽略行尾空白，大小写 / 换行符严格比较
            ignore_whitespace: true,
            ignore_case: false,
            ignore_eol: false,
            rows: Arc::new(Vec::new()),
            stats: DiffStats::default(),
            patch: String::new(),
            compared: false,
            truncated: false,
            debounce_task: None,
            window_handle,
            _subs: subs,
        }
    }

    /// 输入变化后 300ms 自动重算差异（对齐 Tauri 的防抖自动比较）。
    fn schedule_diff(&mut self, cx: &Context<ToolView>) {
        self.debounce_task.take();
        let window_handle = self.window_handle;
        self.debounce_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(300))
                .await;
            let _ = window_handle.update(cx, |_, _window, cx| {
                let _ = this.update(cx, |this: &mut ToolView, cx| {
                    if let Some(view) = this.text_compare_mut() {
                        view.run(cx);
                    }
                });
            });
        }));
    }

    const fn options(&self) -> DiffOptions {
        DiffOptions {
            ignore_whitespace: self.ignore_whitespace,
            ignore_case: self.ignore_case,
            ignore_eol: self.ignore_eol,
        }
    }

    /// 点击「比较」时执行：读取两侧输入并生成对齐行、统计与统一补丁。
    pub fn run(&mut self, cx: &mut Context<ToolView>) {
        let old = self.left.read(cx).value().to_string();
        let new = self.right.read(cx).value().to_string();
        if old.is_empty() && new.is_empty() {
            self.compared = false;
            self.truncated = false;
            self.rows = Arc::new(Vec::new());
            self.stats = DiffStats::default();
            self.patch.clear();
            cx.notify();
            return;
        }
        self.compared = true;

        if old.len() > MAX_INPUT_BYTES || new.len() > MAX_INPUT_BYTES {
            self.truncated = true;
            self.rows = Arc::new(Vec::new());
            self.stats = DiffStats::default();
            self.patch.clear();
            cx.notify();
            return;
        }

        let result = compute_diff(&old, &new, self.options());
        self.truncated = false;
        self.rows = Arc::new(result.rows);
        self.stats = result.stats;
        self.patch = result.patch;
        cx.notify();
    }

    /// 交换两侧输入（保持光标以外的一切由 `TextareaState` 自己维护）。
    fn swap(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let left = self.left.read(cx).value().to_string();
        let right = self.right.read(cx).value().to_string();
        self.left
            .update(cx, |state, cx| state.set_value(right, window, cx));
        self.right
            .update(cx, |state, cx| state.set_value(left, window, cx));
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();

        let mut toolbar = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(6.))
            .h(px(28.))
            .px(px(8.))
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.popover);
        for (id, glyph, option, active) in [
            (
                "tc-ignore-whitespace",
                "␣≠",
                CompareOption::Whitespace,
                self.ignore_whitespace,
            ),
            ("tc-ignore-case", "Aa", CompareOption::Case, self.ignore_case),
            ("tc-ignore-eol", "⇥≠", CompareOption::Eol, self.ignore_eol),
        ] {
            toolbar = toolbar.child(option_toggle(
                id,
                glyph,
                active,
                ToggleColors {
                    active_bg: theme.accent,
                    active_text: theme.accent_foreground,
                    muted_text: theme.muted_foreground,
                    hover_bg: theme.accent,
                },
                cx.listener(
                    move |this: &mut ToolView,
                          _: &gpui::ClickEvent,
                          _: &mut Window,
                          cx: &mut Context<ToolView>| {
                        if let Some(view) = this.text_compare_mut() {
                            match option {
                                CompareOption::Whitespace => {
                                    view.ignore_whitespace = !view.ignore_whitespace;
                                }
                                CompareOption::Case => view.ignore_case = !view.ignore_case,
                                CompareOption::Eol => view.ignore_eol = !view.ignore_eol,
                            }
                            view.run(cx);
                        }
                        cx.notify();
                    },
                ),
            ));
        }
        toolbar = toolbar
            .child(div().flex_1())
            .child(config::header_action(
                "tc-swap",
                i18n::t(lang, "tools.text_compare.swap_sides"),
                Some("arrow-left-right"),
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_compare_mut() {
                        view.swap(window, cx);
                    }
                }),
            ))
            .child(config::header_action(
                "tc-export",
                i18n::t(lang, "tools.text_compare.export_patch"),
                Some("file-down"),
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.text_compare_mut()
                        && !view.patch.is_empty()
                    {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(view.patch.clone()));
                    }
                }),
            ));

        let copy_left = vec![
            Button::new("tc-copy-left")
                .small()
                .ghost()
                .label(i18n::t(lang, "chrome.copy"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.text_compare_mut() {
                        let value = view.left.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                }))
                .into_any_element(),
        ];
        let copy_right = vec![
            Button::new("tc-copy-right")
                .small()
                .ghost()
                .label(i18n::t(lang, "chrome.copy"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.text_compare_mut() {
                        let value = view.right.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                }))
                .into_any_element(),
        ];

        let left_pane = config::text_pane(
            i18n::t(lang, "tools.text_compare.original_title").to_string(),
            copy_left,
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(config::text_editor(&self.left, false, 2, cx))
                .into_any_element(),
            cx,
        );
        let right_pane = config::text_pane(
            i18n::t(lang, "tools.text_compare.modified_title").to_string(),
            copy_right,
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(config::text_editor(&self.right, false, 2, cx))
                .into_any_element(),
            cx,
        );
        let split = config::split_half(
            "text-compare-inputs",
            window.viewport_size().width.as_f32(),
            left_pane,
            right_pane,
        );

        let input_height = (window.viewport_size().height.as_f32() * 0.42).clamp(180., 560.);

        let stats_text = if !self.compared {
            String::new()
        } else if self.truncated {
            i18n::t(lang, "tools.text_compare.degraded_badge").to_string()
        } else {
            let lines = i18n::t_with(
                lang,
                "chrome.search_dialog.lines_count",
                &[("count", &self.rows.len().to_string())],
            );
            format!(
                "{lines} · +{} / -{} · ={}",
                self.stats.added, self.stats.removed, self.stats.unchanged
            )
        };

        let body: AnyElement = if self.truncated {
            div()
                .flex_1()
                .min_h_0()
                .p(px(12.))
                .text_size(px(12.))
                .text_color(theme.warning)
                .child(i18n::t(lang, "tools.text_compare.degraded_title"))
                .into_any_element()
        } else if !self.compared {
            div().flex_1().min_h_0().into_any_element()
        } else if self.rows.is_empty() {
            config::empty_hint(i18n::t(lang, "tools.text_compare.diff_none"), cx)
        } else {
            let rows = self.rows.clone();
            uniform_list(
                "text-compare-rows",
                rows.len(),
                move |range, _window, cx| {
                    let palette = RowPalette::new(cx);
                    range
                        .filter_map(|index| rows.get(index).map(|row| render_row(row, &palette)))
                        .collect::<Vec<_>>()
                },
            )
            .flex_1()
            .min_h_0()
            .into_any_element()
        };

        let result_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(config::pane_header(
                stats_text,
                Vec::new(),
                theme.border,
                theme.popover,
            ))
            .child(body);

        let mut root = div()
            .id("text-compare")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(toolbar);
        if self.compared {
            root = root
                .child(
                    div()
                        .flex_shrink_0()
                        .h(px(input_height))
                        .min_h_0()
                        .w_full()
                        .child(split),
                )
                .child(div().flex_1().min_h_0().child(result_pane));
        } else {
            root = root.child(div().flex_1().min_h_0().w_full().child(split));
        }
        root.into_any_element()
    }
}

/// 三个比较选项；工具栏图标按钮共用一个点击处理器，靠该枚举区分。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CompareOption {
    Whitespace,
    Case,
    Eol,
}

/// 28px 图标开关（对齐 Tauri Tab 栏右端的 `␣≠` / `Aa` / `⇥≠` 按钮）。
fn option_toggle(
    id: &'static str,
    glyph: &'static str,
    active: bool,
    colors: ToggleColors,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let mut toggle = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(22.))
        .min_w(px(28.))
        .px(px(4.))
        .rounded(px(4.))
        .cursor_pointer()
        .text_size(px(12.))
        .text_color(if active { colors.active_text } else { colors.muted_text })
        .on_click(on_click)
        .hover(move |style| style.bg(colors.hover_bg));
    if active {
        toggle = toggle.bg(colors.active_bg);
    }
    toggle.child(glyph).into_any_element()
}

/// 图标开关的配色组（避免 helper 参数过多）。
#[derive(Clone, Copy)]
struct ToggleColors {
    active_bg: Hsla,
    active_text: Hsla,
    muted_text: Hsla,
    hover_bg: Hsla,
}

/// 比较选项（与 Tauri 版三个 ignore 开关一一对应）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct DiffOptions {
    ignore_whitespace: bool,
    ignore_case: bool,
    ignore_eol: bool,
}

/// 差异统计：新增 / 删除 / 未变更行数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct DiffStats {
    added: usize,
    removed: usize,
    unchanged: usize,
}

/// 差异行类型：决定两侧背景色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowKind {
    Equal,
    Delete,
    Insert,
    Replace,
}

/// 单侧单元格：行号（1-based）、展示文本与差异标签。
#[derive(Clone, Debug, PartialEq, Eq)]
struct DiffCell {
    line_no: usize,
    text: String,
    tag: ChangeTag,
}

/// 对齐后的差异行：Equal 两侧都有，Delete 仅左，Insert 仅右，
/// Replace 为替换块内左右配对行。
#[derive(Clone, Debug, PartialEq, Eq)]
struct DiffRow {
    left: Option<DiffCell>,
    right: Option<DiffCell>,
    kind: RowKind,
}

/// 一次比较的完整结果。
struct DiffResult {
    rows: Vec<DiffRow>,
    stats: DiffStats,
    patch: String,
}

/// 按 `similar` 的行切分口径（`\r\n`、`\n`、孤立 `\r` 均为行终止符）切出展示行；
/// 行尾终止符不进入展示文本，行数与 `TextDiff::diff_lines` 的 token 数一致。
fn split_lines(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut lines = Vec::new();
    let mut start = 0;
    let mut index = 0;

    while index < bytes.len() {
        match bytes[index] {
            b'\r' => {
                lines.push(text[start..index].to_string());
                index += 1;
                if index < bytes.len() && bytes[index] == b'\n' {
                    index += 1;
                }
                start = index;
            }
            b'\n' => {
                lines.push(text[start..index].to_string());
                index += 1;
                start = index;
            }
            _ => index += 1,
        }
    }

    if start < bytes.len() {
        lines.push(text[start..].to_string());
    }
    lines
}

/// 规范化待比较文本：逐行裁剪 / 小写化，并按选项决定 CRLF 是否保留。
/// 保留行终止符结构，使 `similar` 切出的 token 数与 `split_lines` 一致。
fn normalize_for_compare(text: &str, options: DiffOptions) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut start = 0;
    let mut index = 0;

    while index < bytes.len() {
        let (end, terminator_len, crlf) = match bytes[index] {
            b'\r' if index + 1 < bytes.len() && bytes[index + 1] == b'\n' => (index, 2, true),
            b'\r' | b'\n' => (index, 1, false),
            _ => {
                index += 1;
                continue;
            }
        };
        push_compare_line(&mut out, &text[start..end], Some(crlf), options);
        index += terminator_len;
        start = index;
    }

    if start < bytes.len() {
        push_compare_line(&mut out, &text[start..], None, options);
    }
    out
}

/// 追加一行规范化内容与终止符；忽略 EOL 时统一写 `\n`。
fn push_compare_line(out: &mut String, line: &str, crlf: Option<bool>, options: DiffOptions) {
    let line = if options.ignore_whitespace {
        line.trim_end()
    } else {
        line
    };
    if options.ignore_case {
        out.push_str(&line.to_lowercase());
    } else {
        out.push_str(line);
    }
    match crlf {
        Some(true) if !options.ignore_eol => out.push_str("\r\n"),
        Some(_) => out.push('\n'),
        None => {}
    }
}

/// 构造单侧单元格（越界兜底为空文本，正常输入不会触发）。
fn make_cell(lines: &[String], index: usize, tag: ChangeTag) -> DiffCell {
    DiffCell {
        line_no: index + 1,
        text: lines.get(index).cloned().unwrap_or_default(),
        tag,
    }
}

/// 计算对齐差异行、统计与统一格式补丁。
///
/// 对齐规则：Equal 逐行两侧配对；Delete 仅左；Insert 仅右；Replace 块内
/// 前 `min(old_len, new_len)` 行左右配对，余量为纯删 / 纯增。
fn compute_diff(old: &str, new: &str, options: DiffOptions) -> DiffResult {
    let old_cmp = normalize_for_compare(old, options);
    let new_cmp = normalize_for_compare(new, options);
    let old_lines = split_lines(old);
    let new_lines = split_lines(new);
    let diff = TextDiff::configure()
        .algorithm(Algorithm::Myers)
        .diff_lines(&old_cmp, &new_cmp);

    let mut rows = Vec::new();
    let mut stats = DiffStats::default();

    for op in diff.ops() {
        match *op {
            DiffOp::Equal {
                old_index,
                new_index,
                len,
            } => {
                stats.unchanged += len;
                for offset in 0..len {
                    rows.push(DiffRow {
                        left: Some(make_cell(&old_lines, old_index + offset, ChangeTag::Equal)),
                        right: Some(make_cell(&new_lines, new_index + offset, ChangeTag::Equal)),
                        kind: RowKind::Equal,
                    });
                }
            }
            DiffOp::Delete {
                old_index, old_len, ..
            } => {
                stats.removed += old_len;
                for offset in 0..old_len {
                    rows.push(DiffRow {
                        left: Some(make_cell(&old_lines, old_index + offset, ChangeTag::Delete)),
                        right: None,
                        kind: RowKind::Delete,
                    });
                }
            }
            DiffOp::Insert {
                new_index, new_len, ..
            } => {
                stats.added += new_len;
                for offset in 0..new_len {
                    rows.push(DiffRow {
                        left: None,
                        right: Some(make_cell(&new_lines, new_index + offset, ChangeTag::Insert)),
                        kind: RowKind::Insert,
                    });
                }
            }
            DiffOp::Replace {
                old_index,
                old_len,
                new_index,
                new_len,
            } => {
                stats.removed += old_len;
                stats.added += new_len;
                let paired = old_len.min(new_len);
                for offset in 0..paired {
                    rows.push(DiffRow {
                        left: Some(make_cell(&old_lines, old_index + offset, ChangeTag::Delete)),
                        right: Some(make_cell(&new_lines, new_index + offset, ChangeTag::Insert)),
                        kind: RowKind::Replace,
                    });
                }
                for offset in paired..old_len {
                    rows.push(DiffRow {
                        left: Some(make_cell(&old_lines, old_index + offset, ChangeTag::Delete)),
                        right: None,
                        kind: RowKind::Delete,
                    });
                }
                for offset in paired..new_len {
                    rows.push(DiffRow {
                        left: None,
                        right: Some(make_cell(&new_lines, new_index + offset, ChangeTag::Insert)),
                        kind: RowKind::Insert,
                    });
                }
            }
        }
    }

    let patch = diff
        .unified_diff()
        .header("original", "modified")
        .to_string();

    DiffResult { rows, stats, patch }
}

/// 差异行渲染调色板（主题 token 转成具体的 Hsla，便于闭包捕获）。
struct RowPalette {
    delete_bg: Hsla,
    insert_bg: Hsla,
    empty_bg: Hsla,
    foreground: Hsla,
    muted_foreground: Hsla,
    danger: Hsla,
    success: Hsla,
    border: Hsla,
    mono: SharedString,
}

impl RowPalette {
    fn new(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            delete_bg: theme.danger.opacity(0.14),
            insert_bg: theme.success.opacity(0.14),
            empty_bg: theme.muted.opacity(0.3),
            foreground: theme.foreground,
            muted_foreground: theme.muted_foreground,
            danger: theme.danger,
            success: theme.success,
            border: theme.border,
            mono: theme.mono_font_family.clone(),
        }
    }
}

/// 渲染一条对齐差异行：左右等宽两列，中间 1px 分隔线。
fn render_row(row: &DiffRow, palette: &RowPalette) -> AnyElement {
    let left_bg = if row.left.is_none() {
        palette.empty_bg
    } else if matches!(row.kind, RowKind::Delete | RowKind::Replace) {
        palette.delete_bg
    } else {
        transparent_black()
    };
    let right_bg = if row.right.is_none() {
        palette.empty_bg
    } else if matches!(row.kind, RowKind::Insert | RowKind::Replace) {
        palette.insert_bg
    } else {
        transparent_black()
    };

    div()
        .flex()
        .items_center()
        .h(px(ROW_HEIGHT))
        .w_full()
        .min_w_0()
        .child(render_cell(row.left.as_ref(), left_bg, palette))
        .child(div().w(px(1.)).h_full().bg(palette.border.opacity(0.5)))
        .child(render_cell(row.right.as_ref(), right_bg, palette))
        .into_any_element()
}

/// 渲染单侧单元格：40px 行号槽 + 等宽单行文本（超宽省略）。
fn render_cell(cell: Option<&DiffCell>, background: Hsla, palette: &RowPalette) -> AnyElement {
    let mut container = div()
        .flex()
        .items_center()
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_hidden()
        .bg(background);

    if let Some(cell) = cell {
        let gutter_color = match cell.tag {
            ChangeTag::Delete => palette.danger,
            ChangeTag::Insert => palette.success,
            ChangeTag::Equal => palette.muted_foreground,
        };
        container = container
            .child(
                div()
                    .w(px(GUTTER_WIDTH))
                    .flex_shrink_0()
                    .pr(px(6.))
                    .text_right()
                    .text_size(px(10.))
                    .font_family(palette.mono.clone())
                    .text_color(gutter_color)
                    .child(cell.line_no.to_string()),
            )
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .text_size(px(12.))
                    .font_family(palette.mono.clone())
                    .text_color(palette.foreground)
                    .child(cell.text.clone()),
            );
    }

    container.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_inputs_pair_every_line() {
        let result = compute_diff("a\nb", "a\nb", DiffOptions::default());
        assert_eq!(result.rows.len(), 2);
        assert!(result.rows.iter().all(|row| row.kind == RowKind::Equal));
        assert_eq!(result.stats.unchanged, 2);
        assert_eq!(result.stats.added, 0);
        assert_eq!(result.stats.removed, 0);
    }

    #[test]
    fn replace_rows_align_left_and_right() {
        let result = compute_diff("a\nb\nc", "a\nB\nc", DiffOptions::default());
        assert_eq!(result.rows.len(), 3);
        let row = &result.rows[1];
        assert_eq!(row.kind, RowKind::Replace);
        assert_eq!(row.left.as_ref().map(|cell| cell.text.as_str()), Some("b"));
        assert_eq!(row.right.as_ref().map(|cell| cell.text.as_str()), Some("B"));
        assert_eq!(row.left.as_ref().map(|cell| cell.line_no), Some(2));
        assert_eq!(row.right.as_ref().map(|cell| cell.line_no), Some(2));
        assert_eq!(result.stats.added, 1);
        assert_eq!(result.stats.removed, 1);
        assert_eq!(result.stats.unchanged, 2);
    }

    #[test]
    fn insert_aligned_right_only() {
        let result = compute_diff("a\nc", "a\nb\nc", DiffOptions::default());
        assert_eq!(result.rows.len(), 3);
        let row = &result.rows[1];
        assert_eq!(row.kind, RowKind::Insert);
        assert!(row.left.is_none());
        assert_eq!(row.right.as_ref().map(|cell| cell.text.as_str()), Some("b"));
        assert_eq!(result.stats.added, 1);
        assert_eq!(result.stats.removed, 0);
    }

    #[test]
    fn delete_aligned_left_only() {
        let result = compute_diff("a\nb\nc", "a\nc", DiffOptions::default());
        assert_eq!(result.rows.len(), 3);
        let row = &result.rows[1];
        assert_eq!(row.kind, RowKind::Delete);
        assert!(row.right.is_none());
        assert_eq!(row.left.as_ref().map(|cell| cell.text.as_str()), Some("b"));
        assert_eq!(result.stats.removed, 1);
        assert_eq!(result.stats.added, 0);
    }

    #[test]
    fn ignore_case_makes_case_only_change_equal() {
        let options = DiffOptions {
            ignore_case: true,
            ..DiffOptions::default()
        };
        let result = compute_diff("Hello\nWorld", "hello\nworld", options);
        assert!(result.rows.iter().all(|row| row.kind == RowKind::Equal));
        assert_eq!(result.stats.added, 0);
        assert_eq!(result.stats.removed, 0);
    }

    #[test]
    fn ignore_whitespace_makes_trailing_space_change_equal() {
        let options = DiffOptions {
            ignore_whitespace: true,
            ..DiffOptions::default()
        };
        let result = compute_diff("a  \nb", "a\nb", options);
        assert!(result.rows.iter().all(|row| row.kind == RowKind::Equal));
        assert_eq!(result.stats.added, 0);
        assert_eq!(result.stats.removed, 0);
    }

    #[test]
    fn ignore_eol_normalizes_crlf() {
        let strict = compute_diff("a\r\nb", "a\nb", DiffOptions::default());
        assert!(strict.rows.iter().any(|row| row.kind != RowKind::Equal));
        assert_eq!(strict.stats.added, 1);
        assert_eq!(strict.stats.removed, 1);

        let relaxed = DiffOptions {
            ignore_eol: true,
            ..DiffOptions::default()
        };
        let result = compute_diff("a\r\nb", "a\nb", relaxed);
        assert!(result.rows.iter().all(|row| row.kind == RowKind::Equal));
        assert_eq!(result.stats.added, 0);
        assert_eq!(result.stats.removed, 0);
    }

    #[test]
    fn unified_patch_contains_markers() {
        let result = compute_diff("a\nb", "a\nc", DiffOptions::default());
        assert!(result.patch.contains("--- original"));
        assert!(result.patch.contains("+++ modified"));
        assert!(result.patch.contains("@@"));
        assert!(result.patch.contains("-b"));
        assert!(result.patch.contains("+c"));
    }
}
