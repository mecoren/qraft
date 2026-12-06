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
    IntoElement, ParentElement, StatefulInteractiveElement, Styled, Subscription,
    Window, div, px,
    uniform_list,
};

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;
use crate::ui::tools::diff::{
    DiffOptions, DiffRow, DiffStats, RowPalette, compute_diff, render_row,
};

/// 单侧输入超过该字节数时跳过差异计算（只保留提示，避免 UI 冻结）。
const MAX_INPUT_BYTES: usize = 2 * 1024 * 1024;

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
