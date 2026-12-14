//! 大文件只读视图的会话状态与后台任务（>20MB 文件不整读进内存）。
//!
//! 行索引、锚点式窗口读取与全文搜索复用 `qraft_runtime::media::large_file`
//! （Tauri / GPUI / Rune 三壳同一实现、同一窗口语义）。本模块只持有 Rune 侧的
//! 会话状态：扫描进度、当前行窗口缓存、搜索命中与选中行；视图在
//! `ui::editor_large`。
//!
//! 打开路由在 `tools::editor::open_file`；阈值与 Tauri
//! `EDITOR_FILE_MAX_BYTES`、GPUI `MAX_EDIT_BYTES` 一致（严格大于 20MiB 才走
//! 只读视图）。

use std::path::PathBuf;

use qraft_runtime::media::large_file::{
    LargeFileInfo, LargeFileSearchResult, LineCalibrationPoint, SearchHit, read_file_lines,
    scan_large_file, search_large_file,
};
use rune::{TextEdit, Tx};
use tokio_util::sync::CancellationToken;

use crate::app::QraftApp;

/// 编辑器整读上限；超过后进入只读大文件视图（与 Tauri / GPUI 同阈值）。
pub const MAX_EDIT_BYTES: u64 = 20 * 1024 * 1024;
/// 单次行窗口行数；顺序滚动时窗口重叠，避免每屏都重新定位。
pub const WINDOW_LINES: u64 = 2000;
/// 搜索命中上限（与 Tauri 默认钳制上界一致）。
pub const MAX_HITS: usize = 1000;
/// 单行高度（像素）；与虚拟列表估计行高一致。
pub const ROW_HEIGHT: f32 = 20.0;
/// 虚拟列表单轴像素上限；超出后按滚动单元分组（GPUI / Tauri 同口径）。
pub const SCROLL_UNIT_PX: u64 = 16_000_000;

/// 文件是否超过整读上限；元数据读取失败时返回 false（按普通打开给出可读错误）。
#[must_use]
pub fn is_large_file(path: &std::path::Path) -> bool {
    std::fs::metadata(path).is_ok_and(|meta| meta.len() > MAX_EDIT_BYTES)
}

/// 行窗口缓存：只保留一个窗口，滚动越界时按校准点重新加载。
pub struct LineCache {
    path: PathBuf,
    encoding: String,
    start_line: u64,
    lines: Vec<String>,
    truncated_last: bool,
    calibration: Vec<LineCalibrationPoint>,
}

impl LineCache {
    fn new(path: PathBuf, info: &LargeFileInfo) -> Self {
        Self {
            path,
            encoding: info.encoding.clone(),
            start_line: 1,
            lines: Vec::new(),
            truncated_last: false,
            calibration: info.calibration.clone(),
        }
    }

    /// 确保 0-based 行下标区间已加载；返回是否改变了缓存内容。
    fn ensure(&mut self, start0: usize, end0: usize) -> bool {
        let changed = if self.lines.is_empty() {
            self.load_from(1);
            if self.lines.is_empty() {
                return false;
            }
            true
        } else {
            false
        };
        let first = self.start_line;
        let last = self.start_line + self.lines.len() as u64 - 1;
        let target_start = u64::try_from(start0).unwrap_or(u64::MAX) + 1;
        let target_end = u64::try_from(end0).unwrap_or(u64::MAX);
        if target_start >= first && target_end <= last {
            return changed;
        }
        self.load_from(target_start);
        true
    }

    fn load_from(&mut self, target_line: u64) {
        let anchor = self
            .calibration
            .iter()
            .rev()
            .find(|point| point.line <= target_line)
            .map_or((1, 0), |point| (point.line, point.offset));
        match read_file_lines(
            &self.path.to_string_lossy(),
            Some(&self.encoding),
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
            Err(_) => self.lines.clear(),
        }
    }

    /// 按 0-based 行下标取行内容。
    #[must_use]
    pub fn line(&self, index0: usize) -> Option<&str> {
        let target = u64::try_from(index0).ok()?.checked_add(1)?;
        if target < self.start_line {
            return None;
        }
        let offset = usize::try_from(target - self.start_line).ok()?;
        self.lines.get(offset).map(String::as_str)
    }

    /// 该行是否是「因超过窗口字节上限被截断」的末行。
    #[must_use]
    pub fn truncated_at(&self, index0: usize) -> bool {
        self.truncated_last
            && u64::try_from(index0).is_ok_and(|index| index + 1 == self.lines.len() as u64)
    }
}

/// 大文件 Tab 的会话状态（不持久化、不参与脏标记 / 保存）。
#[allow(clippy::struct_excessive_bools)] // 扫描 / 搜索 / 命中面板可见性彼此独立
pub struct LargeFileState {
    pub info: Option<LargeFileInfo>,
    pub scanning: bool,
    /// 是否已启动后台扫描；无窗口句柄时由 `poll` 在首帧后补启动。
    pub scan_started: bool,
    pub progress: u8,
    pub error: Option<String>,
    pub scan_cancel: CancellationToken,
    pub search: TextEdit,
    pub search_open: bool,
    pub search_case: bool,
    pub search_hits: Vec<SearchHit>,
    pub search_running: bool,
    pub search_progress: u8,
    pub search_truncated: bool,
    pub search_cancel: Option<CancellationToken>,
    pub search_generation: u64,
    pub show_hits: bool,
    pub selected_line: Option<u64>,
    pub goto: TextEdit,
    cache: Option<LineCache>,
}

impl Default for LargeFileState {
    fn default() -> Self {
        Self {
            info: None,
            scanning: true,
            scan_started: false,
            progress: 0,
            error: None,
            scan_cancel: CancellationToken::new(),
            search: TextEdit::new(""),
            search_open: false,
            search_case: false,
            search_hits: Vec::new(),
            search_running: false,
            search_progress: 0,
            search_truncated: false,
            search_cancel: None,
            search_generation: 0,
            show_hits: false,
            selected_line: None,
            goto: TextEdit::new(""),
            cache: None,
        }
    }
}

impl LargeFileState {
    /// 关闭标签或重新打开前取消全部后台任务。
    pub fn cancel_jobs(&self) {
        self.scan_cancel.cancel();
        if let Some(cancel) = self.search_cancel.as_ref() {
            cancel.cancel();
        }
    }

    /// 已缓存行（后端行下标 0-based）。
    #[must_use]
    pub fn line(&self, index0: usize) -> Option<&str> {
        self.cache.as_ref().and_then(|cache| cache.line(index0))
    }

    /// 该行是否是截断末行。
    #[must_use]
    pub fn truncated_at(&self, index0: usize) -> bool {
        self.cache
            .as_ref()
            .is_some_and(|cache| cache.truncated_at(index0))
    }

    /// 确保 0-based 行区间已加载；视图的 `on_visible_rows` 调用。
    pub fn ensure_window(&mut self, start0: usize, end0: usize) -> bool {
        self.cache
            .as_mut()
            .is_some_and(|cache| cache.ensure(start0, end0))
    }
}

/// 虚拟列表分组：单行 20px × 行数超过 16M px 时，每个滚动单元最多 32 行。
#[must_use]
pub fn row_group(line_count: u64) -> u64 {
    let pixels = line_count.saturating_mul(ROW_HEIGHT as u64);
    if pixels > SCROLL_UNIT_PX {
        pixels.div_ceil(SCROLL_UNIT_PX).clamp(1, 32)
    } else {
        1
    }
}

/// 分组后的虚拟行数。
#[must_use]
pub fn row_count(line_count: u64, group: u64) -> usize {
    usize::try_from(line_count.div_ceil(group.max(1))).unwrap_or(usize::MAX)
}

/// 跳到指定行时滚动视口的目标偏移（f64 保留 16M px 以上精度）。
#[must_use]
pub fn jump_offset(line: u64, group: u64) -> f64 {
    let row = line.saturating_sub(1) / group.max(1);
    row as f64 * f64::from(ROW_HEIGHT)
}

/// 活动标签若是大文件，返回其状态。
#[must_use]
pub fn active_state(app: &QraftApp) -> Option<&LargeFileState> {
    app.editor.active_tab().and_then(|tab| tab.large.as_ref())
}

/// 启动大文件行索引扫描（打开标签时调用一次）。
///
/// 无窗口句柄时（headless 场景 / 单元测试）同步扫描，保证视图拿到真实行数；
/// 有句柄时后台扫描，进度经 `handle.update` 唤醒。
pub fn spawn_scan(app: &mut QraftApp, tab_id: u64, path: &std::path::Path) {
    let cancel = tab_mut(app, tab_id)
        .and_then(|tab| tab.large.as_ref())
        .map(|state| state.scan_cancel.clone());
    let Some(cancel) = cancel else {
        return;
    };
    let path_string = path.to_string_lossy().into_owned();
    let Some(handle) = app.handle.clone() else {
        // headless 测试同步扫描；启动期（窗口未建）留给 poll 补启动，
        // 避免在进程启动线程上同步索引 GB 级文件。
        #[cfg(test)]
        {
            let result = scan_large_file(&path_string, &|_, _| {}, &cancel);
            finish_scan(app, tab_id, path, result);
        }
        #[cfg(not(test))]
        {
            let _ = path_string;
        }
        return;
    };
    if let Some(state) = tab_mut(app, tab_id).and_then(|tab| tab.large.as_mut()) {
        state.scan_started = true;
    }
    let worker_path = path.to_path_buf();
    let progress_handle = handle.clone();
    let spawned = rune::task::spawn("qraft large file scan", move || {
        let result = scan_large_file(
            &path_string,
            &move |scanned: u64, total: u64| {
                let percent = scanned
                    .saturating_mul(100)
                    .checked_div(total)
                    .map_or(99, |value| u8::try_from(value.min(99)).unwrap_or(99));
                progress_handle.update(move |app: &mut QraftApp, tx: &mut Tx| {
                    let Some(state) = tab_mut(app, tab_id).and_then(|tab| tab.large.as_mut())
                    else {
                        return;
                    };
                    if state.progress != percent {
                        state.progress = percent;
                        tx.animated();
                    }
                });
            },
            &cancel,
        );
        handle.update(move |app: &mut QraftApp, tx: &mut Tx| {
            finish_scan(app, tab_id, &worker_path, result);
            tx.instant();
        });
    });
    if spawned.is_err()
        && let Some(state) = tab_mut(app, tab_id).and_then(|tab| tab.large.as_mut())
    {
        state.scanning = false;
        state.error = Some("failed to start worker".to_string());
    }
}

fn finish_scan(
    app: &mut QraftApp,
    tab_id: u64,
    path: &std::path::Path,
    result: Result<LargeFileInfo, qraft_core::AppError>,
) {
    let Some(tab) = tab_mut(app, tab_id) else {
        return;
    };
    let Some(state) = tab.large.as_mut() else {
        return;
    };
    state.scanning = false;
    match result {
        Ok(info) => {
            state.progress = 100;
            state.cache = Some(LineCache::new(path.to_path_buf(), &info));
            tab.encoding.clone_from(&info.encoding);
            tab.saved_encoding.clone_from(&info.encoding);
            tab.eol = crate::tools::editor::Eol::from_id(&info.eol);
            tab.saved_eol = tab.eol;
            state.info = Some(info);
            state.error = None;
        }
        Err(error) => {
            state.progress = 0;
            state.error = Some(error.to_string());
        }
    }
}

/// 窗口就绪后补启动打开期未启动的扫描；返回是否启动了新扫描。
pub fn resume_pending(app: &mut QraftApp) -> bool {
    if app.handle.is_none() {
        return false;
    }
    let pending: Vec<(u64, PathBuf)> = app
        .editor
        .tabs
        .iter()
        .filter(|tab| {
            tab.large
                .as_ref()
                .is_some_and(|state| state.scanning && !state.scan_started)
        })
        .filter_map(|tab| tab.path.clone().map(|path| (tab.id, path)))
        .collect();
    if pending.is_empty() {
        return false;
    }
    for (tab_id, path) in pending {
        spawn_scan(app, tab_id, &path);
    }
    true
}

/// 视图可见行变化时加载对应行窗口；返回是否改变了可见内容。
pub fn ensure_window(app: &mut QraftApp, range: std::ops::Range<usize>) -> bool {
    let index = app.editor.active;
    let Some(tab) = app.editor.tabs.get_mut(index) else {
        return false;
    };
    let Some(state) = tab.large.as_mut() else {
        return false;
    };
    let Some(info) = state.info.as_ref() else {
        return false;
    };
    let group = row_group(info.line_count);
    let group_usize = usize::try_from(group).unwrap_or(1);
    let start0 = range.start.saturating_mul(group_usize);
    let end0 = range
        .end
        .saturating_mul(group_usize)
        .max(start0 + group_usize);
    state.ensure_window(start0, end0)
}

/// 启动大文件全文搜索；新搜索取消旧搜索。
pub fn start_search(app: &mut QraftApp) {
    let index = app.editor.active;
    let Some(tab) = app.editor.tabs.get(index) else {
        return;
    };
    let Some(path) = tab.path.clone() else {
        return;
    };
    let Some(state) = tab.large.as_ref() else {
        return;
    };
    let query = state.search.text.trim().to_string();
    let case = state.search_case;
    if query.is_empty() {
        return;
    }
    if let Some(cancel) = state.search_cancel.as_ref() {
        cancel.cancel();
    }
    let generation = state.search_generation.wrapping_add(1);
    let cancel = CancellationToken::new();
    let cancel_worker = cancel.clone();
    if let Some(state) = app.editor.tabs[index].large.as_mut() {
        state.search_running = true;
        state.search_progress = 0;
        state.show_hits = true;
        state.search_hits.clear();
        state.search_cancel = Some(cancel);
        state.search_generation = generation;
    }
    let path_string = path.to_string_lossy().into_owned();
    let Some(handle) = app.handle.clone() else {
        let result = search_large_file(
            &path_string,
            &query,
            case,
            MAX_HITS,
            &|_, _| {},
            &cancel_worker,
        );
        finish_search(app, generation, result);
        return;
    };
    let progress_handle = handle.clone();
    let spawned = rune::task::spawn("qraft large file search", move || {
        let result = search_large_file(
            &path_string,
            &query,
            case,
            MAX_HITS,
            &move |scanned: u64, total: u64| {
                let percent = scanned
                    .saturating_mul(100)
                    .checked_div(total)
                    .map_or(99, |value| u8::try_from(value.min(99)).unwrap_or(99));
                progress_handle.update(move |app: &mut QraftApp, tx: &mut Tx| {
                    let Some(state) = app
                        .editor
                        .tabs
                        .iter_mut()
                        .find(|tab| {
                            tab.large
                                .as_ref()
                                .is_some_and(|state| state.search_generation == generation)
                        })
                        .and_then(|tab| tab.large.as_mut())
                    else {
                        return;
                    };
                    if state.search_progress != percent {
                        state.search_progress = percent;
                        tx.animated();
                    }
                });
            },
            &cancel_worker,
        );
        handle.update(move |app: &mut QraftApp, tx: &mut Tx| {
            finish_search(app, generation, result);
            tx.instant();
        });
    });
    if spawned.is_err()
        && let Some(state) = app.editor.tabs[index].large.as_mut()
    {
        state.search_running = false;
    }
}

fn finish_search(
    app: &mut QraftApp,
    generation: u64,
    result: Result<LargeFileSearchResult, qraft_core::AppError>,
) {
    let Some(state) = app
        .editor
        .tabs
        .iter_mut()
        .find(|tab| {
            tab.large
                .as_ref()
                .is_some_and(|state| state.search_generation == generation)
        })
        .and_then(|tab| tab.large.as_mut())
    else {
        return;
    };
    state.search_running = false;
    state.search_progress = 100;
    if let Ok(result) = result {
        state.search_hits = result.hits;
        state.search_truncated = result.truncated;
        state.show_hits = true;
    } else {
        state.search_hits.clear();
        state.search_truncated = false;
    }
}

/// 复制选中行；未选中或读取失败时给出提示。
pub fn copy_selected(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = active_state(app) else {
        return;
    };
    let Some(line) = state.selected_line else {
        app.notify(
            crate::i18n::bi(app.lang, "未选中行", "No line selected").to_string(),
            crate::i18n::bi(
                app.lang,
                "点击左侧行号选择要复制的行",
                "Click a line to select it",
            )
            .to_string(),
        );
        return;
    };
    let index = usize::try_from(line.saturating_sub(1)).unwrap_or(0);
    let text = active_state(app)
        .and_then(|state| state.line(index))
        .map(ToString::to_string)
        .unwrap_or_default();
    if text.is_empty() {
        app.notify(
            crate::i18n::bi(app.lang, "该行为空", "The line is empty").to_string(),
            format!("{} {line}", crate::i18n::bi(app.lang, "第", "line")),
        );
        return;
    }
    let label = format!("{} {line}", crate::i18n::bi(app.lang, "第", "line"));
    app.copy_with_toast(tx, &text, &label);
}

fn tab_mut(app: &mut QraftApp, tab_id: u64) -> Option<&mut crate::tools::editor::EditorTab> {
    app.editor.tabs.iter_mut().find(|tab| tab.id == tab_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(tag: &str, text: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "qraft-rune-large-{tag}-{}-{}.txt",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |time| time.as_nanos())
        ));
        std::fs::write(&path, text).expect("write fixture");
        path
    }

    #[test]
    fn row_grouping_caps_scroll_units_at_32() {
        assert_eq!(row_group(0), 1);
        assert_eq!(row_group(600_000), 1);
        let huge = row_group(500_000_000);
        assert!(huge > 1);
        assert!(huge <= 32);
        assert_eq!(row_count(10, 1), 10);
        assert_eq!(row_count(10, 3), 4);
        assert!(jump_offset(600_000, 1) > 0.0);
    }

    #[test]
    fn line_cache_loads_a_window_and_maps_lines() {
        use std::fmt::Write as _;
        let mut text = String::new();
        for line in 1..=5000 {
            let _ = writeln!(text, "line {line}");
        }
        let path = temp_file("window", &text);
        let info = scan_large_file(
            &path.to_string_lossy(),
            &|_, _| {},
            &CancellationToken::new(),
        )
        .expect("scan");
        let mut cache = LineCache::new(path.clone(), &info);
        assert!(cache.ensure(0, 10));
        assert_eq!(cache.line(0), Some("line 1"));
        assert_eq!(cache.line(9), Some("line 10"));
        assert!(!cache.ensure(20, 30));
        assert!(cache.ensure(2500, 2510));
        assert_eq!(cache.line(2500), Some("line 2501"));
        assert_eq!(info.line_count, 5000);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn state_ensure_window_marks_large_file() {
        let text = "alpha\nbeta\ngamma\n";
        let path = temp_file("state", text);
        let info = scan_large_file(
            &path.to_string_lossy(),
            &|_, _| {},
            &CancellationToken::new(),
        )
        .expect("scan");
        let mut state = LargeFileState {
            scanning: false,
            cache: Some(LineCache::new(path.clone(), &info)),
            ..LargeFileState::default()
        };
        assert!(state.ensure_window(0, 1));
        assert_eq!(state.line(1), Some("beta"));
        assert!(!state.ensure_window(0, 1));
        let _ = std::fs::remove_file(path);
    }
}
