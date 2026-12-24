//! 大文件只读视图：>20MB 文件走行索引 + 锚点式行窗口，不整读进内存。
//!
//! - 打开时后台线程 `scan_large_file` 建立行校准点（进度写入原子变量，
//!   由编辑器 700ms 轮询转成 UI 百分比）。
//! - 渲染用 `uniform_list` 虚拟滚动；按需从磁盘读取窗口（`read_file_lines`），
//!   窗口缓存用 `Rc<RefCell>` 共享给列表渲染闭包。
//! - 搜索走 `search_large_file` 后台扫描，命中列表可跳转；关闭 Tab 取消任务。

use std::cell::RefCell;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Input, InputState};
use gpui::component::{ActiveTheme, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, UniformListScrollHandle, Window, div, px, uniform_list,
};
use tokio_util::sync::CancellationToken;

use qraft_runtime::media::large_file::{
    LargeFileInfo, LargeFileSearchResult, SearchHit, read_file_lines, scan_large_file,
    search_large_file,
};

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;

use super::{EditorTab, TextEditorView, model};

/// 单次行窗口行数（顺序滚动时窗口重叠，避免每屏都重新定位）。
const WINDOW_LINES: u64 = 2000;
/// 搜索命中上限（与 Tauri 一致）。
const MAX_HITS: usize = 1000;
const ROW_HEIGHT: f32 = 20.;
/// 单行高度（像素整数，用于滚动单元分组计算）。
const ROW_HEIGHT_PX: u64 = 20;
/// GPUI 列表单轴像素上限（超过后按滚动单元分组）。
const MAX_LIST_PX: u64 = 16_000_000;

/// 行窗口缓存（共享给 `uniform_list` 渲染闭包，渲染时按需补载）。
pub(super) struct LineCache {
    path: PathBuf,
    encoding: Option<String>,
    start_line: u64,
    lines: Vec<String>,
    truncated_last: bool,
    calibration: Vec<(u64, u64)>,
}

impl LineCache {
    fn new(path: PathBuf, info: &LargeFileInfo) -> Self {
        Self {
            path,
            encoding: Some(info.encoding.clone()),
            start_line: 1,
            lines: Vec::new(),
            truncated_last: false,
            calibration: info
                .calibration
                .iter()
                .map(|point| (point.line, point.offset))
                .collect(),
        }
    }

    /// 确保 `range`（0-based 行下标）已加载；不足时同步读一窗。
    fn ensure(&mut self, range: Range<usize>) {
        if self.lines.is_empty() {
            self.load_from(1);
            if self.lines.is_empty() {
                return;
            }
        }
        let first = self.start_line;
        let last = self.start_line + self.lines.len() as u64 - 1;
        let target_start = u64::try_from(range.start).unwrap_or(u64::MAX) + 1;
        let target_end = u64::try_from(range.end).unwrap_or(u64::MAX);
        if target_start >= first && target_end <= last {
            return;
        }
        self.load_from(target_start);
    }

    fn load_from(&mut self, target_line: u64) {
        let anchor = self
            .calibration
            .iter()
            .rev()
            .find(|(line, _)| *line <= target_line)
            .copied()
            .unwrap_or((1, 0));
        match read_file_lines(
            &self.path.to_string_lossy(),
            self.encoding.as_deref(),
            anchor.1,
            anchor.0,
            target_line,
            WINDOW_LINES,
        ) {
            Ok(window) => {
                self.start_line = if window.count == 0 {
                    target_line
                } else {
                    window.start_line
                };
                self.lines = window.lines;
                self.truncated_last = window.truncated;
            }
            Err(_) => {
                self.lines.clear();
            }
        }
    }

    fn line(&self, index0: usize) -> Option<&str> {
        let target = u64::try_from(index0).ok()?.checked_add(1)?;
        if target < self.start_line {
            return None;
        }
        let offset = usize::try_from(target - self.start_line).ok()?;
        self.lines.get(offset).map(String::as_str)
    }
}

/// 大文件 Tab 的会话状态（不持久化）。
#[allow(clippy::struct_excessive_bools)] // 扫描/搜索/列表可见性彼此独立
pub(super) struct LargeFileState {
    pub info: Option<LargeFileInfo>,
    pub scanning: bool,
    pub progress: u8,
    pub error: Option<String>,
    pub scan_cancel: CancellationToken,
    pub scan_progress: Arc<AtomicU8>,
    pub search_case: bool,
    pub search_hits: Vec<SearchHit>,
    pub search_running: bool,
    pub search_progress: u8,
    pub search_truncated: bool,
    pub search_cancel: Option<CancellationToken>,
    pub search_progress_atom: Arc<AtomicU8>,
    pub search_generation: u64,
    pub show_hits: bool,
    pub selected_line: Option<u64>,
    pub cache: Rc<RefCell<Option<LineCache>>>,
    pub scroll: UniformListScrollHandle,
    pub search_input: Option<gpui::Entity<InputState>>,
}

impl LargeFileState {
    pub fn new() -> Self {
        let scroll = UniformListScrollHandle::new();
        Self {
            info: None,
            scanning: true,
            progress: 0,
            error: None,
            scan_cancel: CancellationToken::new(),
            scan_progress: Arc::new(AtomicU8::new(0)),
            search_case: false,
            search_hits: Vec::new(),
            search_running: false,
            search_progress: 0,
            search_truncated: false,
            search_cancel: None,
            search_progress_atom: Arc::new(AtomicU8::new(0)),
            search_generation: 0,
            show_hits: false,
            selected_line: None,
            cache: Rc::new(RefCell::new(None)),
            scroll,
            search_input: None,
        }
    }

    pub fn cancel_all(&self) {
        self.scan_cancel.cancel();
        if let Some(cancel) = self.search_cancel.as_ref() {
            cancel.cancel();
        }
    }
}

/// 打开文件时创建大文件 Tab：立刻后台扫描，扫描完成后填 info。
pub(super) fn spawn_scan(
    path: PathBuf,
    scan_cancel: CancellationToken,
    progress: Arc<AtomicU8>,
    entity: gpui::WeakEntity<ToolView>,
    window: &Window,
    cx: &Context<ToolView>,
) {
    let path_string = path.to_string_lossy().into_owned();
    let task = cx.background_executor().spawn(async move {
        scan_large_file(
            &path_string,
            &move |scanned: u64, total: u64| {
                let pct = scanned
                    .saturating_mul(100)
                    .checked_div(total)
                    .map_or(100, |pct| u8::try_from(pct.min(99)).unwrap_or(99));
                progress.store(pct, Ordering::Relaxed);
            },
            &scan_cancel,
        )
    });
    cx.spawn_in(window, async move |_, async_cx| {
        let result = task.await;
        let _ = entity.update_in(async_cx, |tool, _window, cx| {
            if let Some(view) = tool.text_editor_mut() {
                view.finish_large_scan(&path, result, cx);
            }
        });
    })
    .detach();
}

impl TextEditorView {
    /// 扫描完成回调：写入 info / 错误，初始化行缓存。
    pub(super) fn finish_large_scan(
        &mut self,
        path: &Path,
        result: Result<LargeFileInfo, qraft_core::AppError>,
        cx: &mut Context<ToolView>,
    ) {
        let Some(tab) = self
            .tabs
            .iter_mut()
            .find(|tab| tab.large_file.is_some() && tab.path.as_deref() == Some(path))
        else {
            return;
        };
        let Some(state) = tab.large_file.as_mut() else {
            return;
        };
        state.scanning = false;
        match result {
            Ok(info) => {
                state.progress = 100;
                state.cache = Rc::new(RefCell::new(Some(LineCache::new(
                    path.to_path_buf(),
                    &info,
                ))));
                tab.encoding.clone_from(&info.encoding);
                state.info = Some(info);
                state.error = None;
            }
            Err(error) => {
                state.error = Some(error.to_string());
            }
        }
        cx.notify();
    }

    /// 轮询扫描/搜索进度原子值（700ms tick 调用）。
    pub(super) fn poll_large_progress(&mut self, cx: &mut Context<ToolView>) {
        let mut changed = false;
        for tab in &mut self.tabs {
            let Some(state) = tab.large_file.as_mut() else {
                continue;
            };
            if state.scanning || state.search_running {
                let progress = state.scan_progress.load(Ordering::Relaxed);
                if progress != state.progress {
                    state.progress = progress;
                    changed = true;
                }
                let search = state.search_progress_atom.load(Ordering::Relaxed);
                if search != state.search_progress {
                    state.search_progress = search;
                    changed = true;
                }
            }
        }
        if changed {
            cx.notify();
        }
    }

    /// 启动大文件搜索（后台线程；新搜索取消旧搜索）。
    pub(super) fn start_large_search(&mut self, cx: &mut Context<ToolView>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let Some(path) = tab.path.clone() else {
            return;
        };
        let Some(state) = tab.large_file.as_ref() else {
            return;
        };
        let query = state
            .search_input
            .as_ref()
            .map(|input| input.read(cx).value().to_string())
            .unwrap_or_default();
        if query.is_empty() {
            return;
        }
        let case = state.search_case;
        if let Some(cancel) = state.search_cancel.as_ref() {
            cancel.cancel();
        }
        let cancel = CancellationToken::new();
        let progress = state.search_progress_atom.clone();
        progress.store(0, Ordering::Relaxed);
        let tab_id = tab.id;
        let path_string = path.to_string_lossy().into_owned();
        let cancel_task = cancel.clone();
        let task = cx.background_executor().spawn(async move {
            search_large_file(
                &path_string,
                &query,
                case,
                MAX_HITS,
                &move |scanned: u64, total: u64| {
                    let pct = scanned
                        .saturating_mul(100)
                        .checked_div(total)
                        .map_or(100, |pct| u8::try_from(pct.min(99)).unwrap_or(99));
                    progress.store(pct, Ordering::Relaxed);
                },
                &cancel_task,
            )
        });
        let generation = if let Some(state) =
            self.tab_mut(tab_id).and_then(|tab| tab.large_file.as_mut())
        {
            state.search_running = true;
            state.search_progress = 0;
            state.show_hits = true;
            state.search_cancel = Some(cancel);
            state.search_generation = state.search_generation.wrapping_add(1);
            state.search_generation
        } else {
            0
        };
        let entity = cx.entity();
        cx.spawn(async move |_, async_cx| {
            let result = task.await;
            entity.update(async_cx, |tool, cx| {
                if let Some(view) = tool.text_editor_mut() {
                    view.finish_large_search(tab_id, generation, result, cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn finish_large_search(
        &mut self,
        tab_id: u64,
        generation: u64,
        result: Result<LargeFileSearchResult, qraft_core::AppError>,
        cx: &mut Context<ToolView>,
    ) {
        let Some(state) = self.tab_mut(tab_id).and_then(|tab| tab.large_file.as_mut()) else {
            return;
        };
        if state.search_generation != generation {
            return;
        }
        state.search_running = false;
        state.search_progress = 100;
        match result {
            Ok(result) => {
                state.search_hits = result.hits;
                state.search_truncated = result.truncated;
                state.show_hits = true;
            }
            Err(_) => {
                state.search_hits.clear();
            }
        }
        cx.notify();
    }

    /// 关闭大文件 Tab 前取消任务。
    pub(super) fn cancel_large_jobs(&self, id: u64) {
        if let Some(tab) = self.tab(id)
            && let Some(state) = tab.large_file.as_ref()
        {
            state.cancel_all();
        }
    }

    /// 跳到指定行（大文件）：滚动列表并选中该行。
    pub(super) fn jump_large_to_line(&mut self, line: u64, cx: &mut Context<ToolView>) {
        let Some(tab) = self.active_tab_mut() else {
            return;
        };
        let Some(state) = tab.large_file.as_mut() else {
            return;
        };
        let Some(info) = state.info.as_ref() else {
            return;
        };
        let line = line.clamp(1, info.line_count.max(1));
        state.selected_line = Some(line);
        let pixel_height = info.line_count.saturating_mul(ROW_HEIGHT_PX);
        let group = if pixel_height > MAX_LIST_PX {
            pixel_height.div_ceil(MAX_LIST_PX).clamp(1, 32)
        } else {
            1
        };
        state.scroll.scroll_to_item(
            usize::try_from(line.saturating_sub(1) / group).unwrap_or(0),
            gpui::ScrollStrategy::Center,
        );
        cx.notify();
    }

    /// 复制当前选中行（大文件）。
    fn copy_large_line(&mut self, cx: &mut Context<ToolView>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let Some(state) = tab.large_file.as_ref() else {
            return;
        };
        let Some(line) = state.selected_line else {
            self.status = Some(
                i18n::t(i18n::current(), "tools.text_editor.large_copy_empty").to_string(),
            );
            cx.notify();
            return;
        };
        let text = state
            .cache
            .borrow()
            .as_ref()
            .and_then(|cache| {
                let index = usize::try_from(line.saturating_sub(1)).ok()?;
                cache.line(index).map(ToString::to_string)
            })
            .unwrap_or_default();
        self.status = if text.is_empty() {
            Some(i18n::t(i18n::current(), "tools.text_editor.large_copy_empty").to_string())
        } else {
            match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_text(text)) {
                Ok(()) => {
                    Some(i18n::t(i18n::current(), "tools.text_editor.large_copy_done").to_string())
                }
                Err(error) => Some(error.to_string()),
            }
        };
        cx.notify();
    }

    /// 打开「转到行」输入框（大文件）。
    pub(super) fn open_large_goto(
        &mut self,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.open_input_picker(super::Picker::LargeGoto, "", window, cx);
    }
}

/// 渲染大文件只读视图。
pub(super) fn render(
    tab: &EditorTab,
    state: &LargeFileState,
    lang: Lang,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let mut header = div()
        .flex()
        .h(px(26.))
        .flex_shrink_0()
        .items_center()
        .gap(px(6.))
        .border_b_1()
        .border_color(theme.border)
        .px(px(8.))
        .child(
            div()
                .min_w_0()
                .flex_1()
                .truncate()
                .pl(px(2.))
                .text_size(gpui::rems(12.0 / 15.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .child(tab.title.clone()),
        )
        .child(
            div()
                .flex_shrink_0()
                .rounded(px(6.))
                .bg(theme.accent)
                .px(px(5.))
                .py(px(1.))
                .text_size(gpui::rems(12.0 / 15.0))
                .child(i18n::t(lang, "tools.text_editor.large_badge")),
        );
    if let Some(input) = state.search_input.as_ref() {
        header = header.child(Input::new(input).small().w(px(160.)));
    }
    let case_button = if state.search_case {
        Button::new("large-search-case").small().primary()
    } else {
        Button::new("large-search-case").small().ghost()
    };
    header = header
        .child(case_button.label("Aa").on_click(cx.listener(
            |this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.text_editor_mut()
                    && let Some(tab) = view.active_tab_mut()
                    && let Some(state) = tab.large_file.as_mut()
                {
                    state.search_case = !state.search_case;
                    cx.notify();
                }
            },
        )))
        .child(
            Button::new("large-search-run")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.text_editor.large_search_title"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.start_large_search(cx);
                    }
                })),
        );
    if state.search_running {
        header = header.child(
            div()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(format!("{}%", state.search_progress)),
        );
    } else if !state.search_hits.is_empty() {
        header = header.child(
            div()
                .rounded(px(6.))
                .bg(theme.accent)
                .px(px(5.))
                .py(px(1.))
                .text_size(gpui::rems(12.0 / 15.0))
                .child(i18n::t_with(
                    lang,
                    "tools.text_editor.large_search_hits",
                    &[("count", &state.search_hits.len().to_string())],
                )),
        );
    }
    header = header.child(
        Button::new("large-copy-line")
            .small()
            .ghost()
            .label(i18n::t(lang, "tools.text_editor.large_copy_selection"))
            .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.copy_large_line(cx);
                }
            })),
    );

    let mut root = div()
        .flex()
        .h_full()
        .w_full()
        .min_h_0()
        .flex_col()
        .child(header);
    let content = if let Some(error) = state.error.as_ref() {
        div()
            .flex()
            .h_full()
            .w_full()
            .items_center()
            .justify_center()
            .text_size(gpui::rems(12.0 / 15.0))
            .text_color(theme.danger)
            .child(i18n::t_with(
                lang,
                "tools.text_editor.large_scan_failed",
                &[("reason", error)],
            ))
            .into_any_element()
    } else if state.scanning {
        div()
            .flex()
            .h_full()
            .w_full()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .text_size(gpui::rems(12.0 / 15.0))
            .text_color(theme.muted_foreground)
            .child(i18n::t_with(
                lang,
                "tools.text_editor.large_scanning",
                &[("percent", &state.progress.to_string())],
            ))
            .child(
                div()
                    .w(px(240.))
                    .h(px(6.))
                    .rounded(px(6.))
                    .bg(theme.accent)
                    .child(
                        div()
                            .h_full()
                            .rounded(px(6.))
                            .bg(theme.primary)
                            .w(px(240. * f32::from(state.progress.min(100)) / 100.)),
                    ),
            )
            .into_any_element()
    } else if let Some(info) = state.info.as_ref() {
        render_lines(state, info, lang, cx)
    } else {
        div().into_any_element()
    };

    root = root.child(content);
    root.into_any_element()
}

fn render_lines(
    state: &LargeFileState,
    info: &LargeFileInfo,
    lang: Lang,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let accent = theme.accent;
    let accent_half = theme.accent.opacity(0.5);
    let foreground = theme.foreground;
    let muted = theme.muted_foreground;
    let mono = theme.mono_font_family.clone();
    let mut list_area = div()
        .flex()
        .h_full()
        .w_full()
        .min_h_0()
        .flex_col();

    if state.show_hits && !state.search_hits.is_empty() {
        let mut hits = div()
            .id("large-search-hits")
            .flex()
            .flex_col()
            .max_h(px(160.))
            .overflow_y_scroll()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .text_size(gpui::rems(12.0 / 15.0));
        if state.search_truncated {
            hits = hits.child(
                div()
                    .px(px(8.))
                    .py(px(2.))
                    .text_color(muted)
                    .child(i18n::t_with(
                        lang,
                        "tools.text_editor.large_search_truncated",
                        &[("count", &state.search_hits.len().to_string())],
                    )),
            );
        }
        for hit in &state.search_hits {
            let line = hit.line;
            hits = hits.child(
                div()
                    .id(SharedString::from(format!("large-hit-{}", hit.line)))
                    .flex()
                    .items_start()
                    .gap(px(8.))
                    .px(px(8.))
                    .py(px(1.))
                    .hover(move |style| style.bg(accent))
                    .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.text_editor_mut() {
                            view.jump_large_to_line(line, cx);
                        }
                    }))
                    .child(
                        div()
                            .w(px(48.))
                            .flex_shrink_0()
                            .text_right()
                            .text_color(muted)
                            .child(hit.line.to_string()),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .child(hit.preview.clone()),
                    ),
            );
        }
        list_area = list_area.child(hits);
    }

    // 行数过大时按「滚动单元」分组：单行 20px × 行数不得超过 16M px，
    // 超出后每组最多 32 行（与 Tauri 大文件视图的滚动单元一致）。
    let pixel_height = info.line_count.saturating_mul(ROW_HEIGHT_PX);
    let group = if pixel_height > MAX_LIST_PX {
        pixel_height.div_ceil(MAX_LIST_PX).clamp(1, 32)
    } else {
        1
    };
    let count = usize::try_from(info.line_count.div_ceil(group)).unwrap_or(usize::MAX);
    let cache = state.cache.clone();
    let selected = state.selected_line;
    let entity = cx.entity();
    let list = uniform_list("large-file-lines", count, move |range, _window, _cx| {
        let source_start = u64::try_from(range.start).unwrap_or(0) * group;
        let source_end = u64::try_from(range.end).unwrap_or(0).saturating_mul(group) + group;
        let mut cache_ref = cache.borrow_mut();
        if let Some(cache) = cache_ref.as_mut() {
            cache.ensure(
                usize::try_from(source_start).unwrap_or(0)..usize::try_from(source_end).unwrap_or(0),
            );
        }
        let mut rows = Vec::with_capacity(range.len());
        for index in range {
            let line = index as u64 * group + 1;
            let source_index = index * usize::try_from(group).unwrap_or(1);
            let text = cache_ref
                .as_ref()
                .and_then(|cache| cache.line(source_index))
                .map_or_else(String::new, ToString::to_string);
            let truncated = cache_ref
                .as_ref()
                .is_some_and(|cache| cache.truncated_last && source_index + 1 == cache.lines.len());
            let is_selected = selected.is_some_and(|selected| {
                selected >= line && selected < line + group
            });
            let entity = entity.clone();
            rows.push(
                div()
                    .id(("large-line", index))
                    .flex()
                    .h(px(ROW_HEIGHT))
                    .items_center()
                    .when(is_selected, |this| this.bg(accent))
                    .hover(move |style| style.bg(accent_half))
                    .on_click(move |_, _window, cx| {
                        entity.update(cx, |tool, cx| {
                            if let Some(view) = tool.text_editor_mut()
                                && let Some(tab) = view.active_tab_mut()
                                && let Some(state) = tab.large_file.as_mut()
                            {
                                state.selected_line = Some(line);
                                cx.notify();
                            }
                        });
                    })
                    .child(
                        div()
                            .w(px(56.))
                            .flex_shrink_0()
                            .pr(px(8.))
                            .text_right()
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(muted)
                            .font_family(mono.clone())
                            .child(if group > 1 {
                                format!("{line}+{}", group - 1)
                            } else {
                                line.to_string()
                            }),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .whitespace_nowrap()
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(foreground)
                            .font_family(mono.clone())
                            .child(text),
                    )
                    .when(truncated, |this| {
                        this.child(
                            div()
                                .flex_shrink_0()
                                .px(px(4.))
                                .text_size(gpui::rems(12.0 / 15.0))
                                .text_color(muted)
                                .child(i18n::t(lang, "tools.text_editor.large_truncated")),
                        )
                    })
                    .into_any_element(),
            );
        }
        rows
    })
    .track_scroll(&state.scroll)
    .h_full()
    .w_full();

    list_area
        .child(div().flex_1().min_h_0().w_full().child(list))
        .child(
            div()
                .flex()
                .h(px(24.))
                .flex_none()
                .items_center()
                .justify_end()
                .gap(px(10.))
                .border_t_1()
                .border_color(theme.input)
                .px(px(8.))
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(
                    Button::new("large-goto")
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "tools.text_editor.large_goto_label"))
                        .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.open_large_goto(window, cx);
                            }
                        })),
                )
                .child(info.eol.clone())
                .child(model::encoding_label(&info.encoding).to_string())
                .child(i18n::t_with(
                    lang,
                    "tools.text_editor.large_lines",
                    &[("lines", &info.line_count.to_string())],
                ))
                .child(model::format_bytes(info.size)),
        )
        .into_any_element()
}
