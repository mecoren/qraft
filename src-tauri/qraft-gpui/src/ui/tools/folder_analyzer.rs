//! 文件夹分析（GPUI 视图）。
//!
//! scan / search 走 `ToolService::execute_stream`：后台流持续推送进度，
//! 视图显示已处理文件 / 目录与当前目标路径，并支持取消；取消后后端仍会
//! 返回 `cancelled` 部分报告，按正常结果渲染而不是当错误。file 模式只做
//! 单文件解析（后端不支持流式），选中即执行。
//!
//! 结果面板直接解析 `ToolOutput.extra`：扫描报告四类明细、搜索结果按文件
//! 分组写入只读编辑器、单文件详情 + 预览；解析失败时退回后端文本摘要。

// 视图分支用 `if let/else` 表达「错误 → 正常」两态更直观，
// `map_or_else` 会把两侧都强制闭包化。
#![allow(clippy::option_if_let_else)]

use std::collections::HashMap;
use std::path::PathBuf;

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Input, InputState, TextareaState};
use gpui::component::notification::Notification;
use gpui::component::progress::Progress;
use gpui::component::switch::Switch;
use gpui::component::tab::{Tab, TabBar};
use gpui::component::tooltip::Tooltip;
use gpui::component::{ActiveTheme, Disableable, Sizable, WindowExt as _};
use gpui::{
    AnyElement, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Task, Window, div, px, uniform_list,
};
use qraft_core::{StreamEvent, ToolError, ToolInput, ToolOutput};
use serde_json::Value;

use crate::i18n::{self, Lang};
use crate::service::tools::{StreamSession, ToolService};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 配置区目标路径的显示上限（对齐 Tauri 的 `max-w-[40ch]`）。
const TARGET_PATH_CHARS: usize = 40;
/// 结果表 / 详情里文件路径的显示上限（对齐 Tauri 的 `max-w-[60ch]`）。
const RESULT_PATH_CHARS: usize = 60;
const SIZE_UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

/// 分析模式；index 与顶部分段控件一一对应。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AnalyzerMode {
    Scan,
    Search,
    File,
}

impl AnalyzerMode {
    const fn index(self) -> usize {
        match self {
            Self::Scan => 0,
            Self::Search => 1,
            Self::File => 2,
        }
    }

    const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Search,
            2 => Self::File,
            _ => Self::Scan,
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::Scan => "scan",
            Self::Search => "search",
            Self::File => "file",
        }
    }

    const fn title_key(self) -> &'static str {
        match self {
            Self::Scan => "tools.folder_analyzer.tab_scan",
            Self::Search => "tools.folder_analyzer.tab_search",
            Self::File => "tools.folder_analyzer.tab_file",
        }
    }
}

/// 扫描结果的四类明细页签。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScanTab {
    Ext,
    Category,
    Text,
    Largest,
}

impl ScanTab {
    const fn index(self) -> usize {
        match self {
            Self::Ext => 0,
            Self::Category => 1,
            Self::Text => 2,
            Self::Largest => 3,
        }
    }

    const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Category,
            2 => Self::Text,
            3 => Self::Largest,
            _ => Self::Ext,
        }
    }
}

/// 进度条旁的文案（后端 Progress 消息已含文件 / 目录计数）。
#[derive(Debug, Clone, Default)]
struct ProgressState {
    message: String,
}

/// 展示用错误：错误码 + 消息，并标注是输入校验还是任务执行失败。
#[derive(Debug, Clone)]
struct AnalyzerError {
    code: &'static str,
    message: String,
    validation: bool,
}

impl AnalyzerError {
    fn from_tool(error: &ToolError) -> Self {
        Self {
            code: error.code(),
            message: error.to_string(),
            validation: matches!(
                error,
                ToolError::InvalidInput(_) | ToolError::ParseFailed(_)
            ),
        }
    }

    /// 本地启动失败（服务未初始化 / 流意外结束）：只有错误码可展示。
    const fn internal() -> Self {
        Self {
            code: "ERR_INTERNAL",
            message: String::new(),
            validation: false,
        }
    }

    fn text(&self, lang: Lang) -> String {
        if self.validation {
            format!("{}: {}", self.code, self.message)
        } else if self.message.is_empty() {
            format!(
                "{}: {}",
                i18n::t(lang, "tools.folder_analyzer.error_task_failed"),
                self.code
            )
        } else {
            format!(
                "{} · {}: {}",
                i18n::t(lang, "tools.folder_analyzer.error_task_failed"),
                self.code,
                self.message
            )
        }
    }
}

/// 文件夹分析工具视图。
#[allow(clippy::struct_excessive_bools)] // 六个独立开关：隐藏 / 文本统计 / 正则 / 大小写 / 运行 / 取消中
pub struct FolderAnalyzerView {
    lang: Lang,
    mode: AnalyzerMode,
    include_hidden: bool,
    analyze_text_metrics: bool,
    is_regex: bool,
    case_insensitive: bool,
    pattern: gpui::Entity<InputState>,
    target: Option<PathBuf>,
    /// 搜索结果的只读文档 / 单文件预览 / 后端文本兜底共用同一编辑框。
    output: gpui::Entity<TextareaState>,
    report: Option<AnalyzerReport>,
    result_mode: Option<AnalyzerMode>,
    scan_tab: ScanTab,
    running: bool,
    running_mode: Option<AnalyzerMode>,
    cancelling: bool,
    progress: Option<ProgressState>,
    error: Option<AnalyzerError>,
    task: Option<Task<()>>,
    session: Option<StreamSession>,
    /// 每次运行递增；异步回调只处理当前代次，避免旧流覆盖新结果。
    run_id: u64,
}

impl Drop for FolderAnalyzerView {
    fn drop(&mut self) {
        if let Some(session) = self.session.as_ref() {
            session.cancel();
        }
    }
}

impl FolderAnalyzerView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let pattern = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.folder_analyzer.placeholder_pattern"))
        });
        let output = cx.new(|cx| TextareaState::new(window, cx));
        Self {
            lang,
            mode: AnalyzerMode::Scan,
            include_hidden: false,
            analyze_text_metrics: true,
            is_regex: false,
            case_insensitive: false,
            pattern,
            target: None,
            output,
            report: None,
            result_mode: None,
            scan_tab: ScanTab::Ext,
            running: false,
            running_mode: None,
            cancelling: false,
            progress: None,
            error: None,
            task: None,
            session: None,
            run_id: 0,
        }
    }

    fn pick_folder(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(path) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        self.target = Some(path);
        if self.mode == AnalyzerMode::File {
            self.mode = AnalyzerMode::Scan;
        }
        self.auto_run_after_target(window, cx);
    }

    fn pick_file(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(path) = rfd::FileDialog::new().pick_file() else {
            return;
        };
        self.target = Some(path);
        self.mode = AnalyzerMode::File;
        self.start_file(window, cx);
    }

    /// 处理 OS 拖放：目录 → 扫描，文件 → 单文件解析，并立即执行。
    pub fn accept_dropped_path(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let is_dir = std::fs::metadata(&path).is_ok_and(|meta| meta.is_dir());
        self.target = Some(path);
        self.mode = if is_dir {
            AnalyzerMode::Scan
        } else {
            AnalyzerMode::File
        };
        self.auto_run_after_target(window, cx);
    }

    fn auto_run_after_target(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        match self.mode {
            AnalyzerMode::Scan => self.start_stream(AnalyzerMode::Scan, window, cx),
            AnalyzerMode::Search => {
                // 空 pattern 的后端正则匹配一切，先等用户输入；Run 按钮同样禁用。
                if self.pattern.read(cx).value().trim().is_empty() {
                    self.clear_result(window, cx);
                    cx.notify();
                } else {
                    self.start_stream(AnalyzerMode::Search, window, cx);
                }
            }
            AnalyzerMode::File => self.start_file(window, cx),
        }
    }

    /// 以当前配置执行一次分析（Run 按钮 / 拖放 / 选择器共用）。
    pub fn run(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        match self.mode {
            AnalyzerMode::Scan | AnalyzerMode::Search => {
                self.start_stream(self.mode, window, cx);
            }
            AnalyzerMode::File => self.start_file(window, cx),
        }
    }

    /// 请求取消当前流式任务；后端返回 `cancelled` 部分报告后正常收尾。
    pub fn cancel(&mut self, cx: &mut Context<ToolView>) {
        if let Some(session) = self.session.as_ref() {
            session.cancel();
            self.cancelling = true;
        }
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 参数拼装 + 流事件循环
    fn start_stream(
        &mut self,
        mode: AnalyzerMode,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(target) = self.target.clone() else {
            return;
        };
        let pattern = self.pattern.read(cx).value().to_string();
        if mode == AnalyzerMode::Search && pattern.trim().is_empty() {
            return;
        }
        let Some(service) = ToolService::global() else {
            self.error = Some(AnalyzerError::internal());
            cx.notify();
            return;
        };

        let mut params = HashMap::new();
        params.insert("mode".to_string(), serde_json::json!(mode.as_str()));
        params.insert(
            "include_hidden".to_string(),
            serde_json::json!(self.include_hidden),
        );
        match mode {
            AnalyzerMode::Scan => {
                params.insert(
                    "analyze_text_metrics".to_string(),
                    serde_json::json!(self.analyze_text_metrics),
                );
            }
            AnalyzerMode::Search => {
                params.insert("pattern".to_string(), serde_json::json!(pattern));
                params.insert("is_regex".to_string(), serde_json::json!(self.is_regex));
                params.insert(
                    "case_insensitive".to_string(),
                    serde_json::json!(self.case_insensitive),
                );
            }
            AnalyzerMode::File => return,
        }
        let input = ToolInput {
            text: None,
            file_path: Some(target.to_string_lossy().into_owned()),
            params,
        };

        self.begin_run(mode, window, cx);
        let run_id = self.run_id;
        let mut session = match service.execute_stream("folder_analyzer", input) {
            Ok(session) => session,
            Err(error) => {
                self.finish_error(&error, window, cx);
                return;
            }
        };
        let Some(mut events) = session.take_events() else {
            self.finish_error(
                &ToolError::Internal("stream session has no events receiver".into()),
                window,
                cx,
            );
            return;
        };
        self.session = Some(session);

        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            while let Some(event) = events.recv().await {
                let terminal = matches!(
                    &event,
                    Ok(StreamEvent::Done { .. } | StreamEvent::Error { .. }) | Err(_)
                );
                let _ = this.update_in(async_cx, |this, window, cx| {
                    if let Some(view) = this.folder_analyzer_mut() {
                        view.apply_stream_event(event, run_id, window, cx);
                    }
                    cx.notify();
                });
                if terminal {
                    break;
                }
            }
            let _ = this.update_in(async_cx, |this, _window, cx| {
                if let Some(view) = this.folder_analyzer_mut()
                    && view.run_id == run_id
                {
                    // 正常/错误终态已在事件处理中收尾；这里只兜底通道
                    // 在未发终态时关闭的情况，避免 UI 永远停在“分析中”。
                    if view.running {
                        let cancelled = view.cancelling;
                        view.finish_run();
                        if !cancelled {
                            view.error = Some(AnalyzerError::internal());
                        }
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn start_file(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(target) = self.target.clone() else {
            return;
        };
        if !target.is_file() {
            self.error = Some(AnalyzerError {
                code: "ERR_INVALID_INPUT",
                message: i18n::t(self.lang, "tools.folder_analyzer.pick_file").to_string(),
                validation: true,
            });
            cx.notify();
            return;
        }
        let Some(service) = ToolService::global() else {
            self.error = Some(AnalyzerError::internal());
            cx.notify();
            return;
        };

        let input = ToolInput {
            text: None,
            file_path: Some(target.to_string_lossy().into_owned()),
            params: HashMap::from([("mode".to_string(), serde_json::json!("file"))]),
        };
        self.begin_run(AnalyzerMode::File, window, cx);
        let run_id = self.run_id;

        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = service.execute("folder_analyzer", input).await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                if let Some(view) = this.folder_analyzer_mut()
                    && view.run_id == run_id
                {
                    match result {
                        Ok(output) => view.apply_file_output(&output, window, cx),
                        Err(error) => view.finish_error(&error, window, cx),
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// 开始一次新任务：取消旧流、清空旧结果与错误，并递增代次。
    fn begin_run(&mut self, mode: AnalyzerMode, window: &mut Window, cx: &mut Context<ToolView>) {
        if let Some(session) = self.session.take() {
            session.cancel();
        }
        self.task = None;
        self.run_id = self.run_id.wrapping_add(1);
        self.running = true;
        self.running_mode = Some(mode);
        self.cancelling = false;
        self.error = None;
        self.report = None;
        self.result_mode = None;
        self.progress = None;
        self.scan_tab = ScanTab::Ext;
        self.output
            .update(cx, |state, cx| state.set_value("", window, cx));
    }

    fn clear_result(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.report = None;
        self.result_mode = None;
        self.error = None;
        self.progress = None;
        self.scan_tab = ScanTab::Ext;
        self.output
            .update(cx, |state, cx| state.set_value("", window, cx));
    }

    fn apply_stream_event(
        &mut self,
        event: Result<StreamEvent, ToolError>,
        run_id: u64,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if self.run_id != run_id {
            return;
        }
        match event {
            Ok(StreamEvent::Progress { message, .. }) => {
                self.progress = Some(ProgressState { message });
            }
            Ok(StreamEvent::Chunk { .. }) => {}
            Ok(StreamEvent::Done { output }) => {
                let mode = self.running_mode.unwrap_or(self.mode);
                self.finish_run();
                self.apply_stream_output(mode, &output, window, cx);
            }
            Ok(StreamEvent::Error { error }) | Err(error) => {
                self.finish_error(&error, window, cx);
            }
        }
    }

    /// 流式 Done：scan / search 解析 `extra`；解析失败退回后端文本。
    fn apply_stream_output(
        &mut self,
        mode: AnalyzerMode,
        output: &ToolOutput,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.error = None;
        self.result_mode = Some(mode);
        match mode {
            AnalyzerMode::Scan => {
                if let Some(report) = output.extra.as_ref().and_then(parse_scan_report) {
                    self.report = Some(AnalyzerReport::Scan(report));
                    self.output
                        .update(cx, |state, cx| state.set_value("", window, cx));
                } else {
                    self.report = None;
                    self.output.update(cx, |state, cx| {
                        state.set_value(&output.text, window, cx);
                    });
                }
            }
            AnalyzerMode::Search => {
                if let Some(report) = output.extra.as_ref().and_then(parse_search_report) {
                    let text = compose_search_text(&report, self.lang);
                    self.report = Some(AnalyzerReport::Search(report));
                    self.output.update(cx, |state, cx| {
                        state.set_value(&text, window, cx);
                    });
                } else {
                    self.report = None;
                    self.output.update(cx, |state, cx| {
                        state.set_value(&output.text, window, cx);
                    });
                }
            }
            AnalyzerMode::File => {}
        }
    }

    fn apply_file_output(
        &mut self,
        output: &ToolOutput,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.finish_run();
        self.error = None;
        if let Some(report) = output.extra.as_ref().and_then(parse_file_report) {
            let preview = report.preview.join("\n");
            self.report = Some(AnalyzerReport::File(report));
            self.result_mode = Some(AnalyzerMode::File);
            self.output.update(cx, |state, cx| {
                state.set_value(&preview, window, cx);
            });
        } else {
            self.report = None;
            self.result_mode = None;
            self.output.update(cx, |state, cx| {
                state.set_value(&output.text, window, cx);
            });
        }
    }

    fn finish_run(&mut self) {
        self.running = false;
        self.running_mode = None;
        self.cancelling = false;
        self.session = None;
        self.progress = None;
        self.task = None;
    }

    fn finish_error(&mut self, error: &ToolError, window: &mut Window, cx: &mut Context<ToolView>) {
        let was_cancelling = self.cancelling;
        self.finish_run();
        if was_cancelling && matches!(error, ToolError::Cancelled) {
            // 取消是预期路径：不弹错误（后端正常时会以 cancelled 部分报告结束）。
            return;
        }
        self.report = None;
        self.result_mode = None;
        self.error = Some(AnalyzerError::from_tool(error));
        self.output
            .update(cx, |state, cx| state.set_value("", window, cx));
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;

        let mode_tabs = TabBar::new("folder-mode")
            .small()
            .selected_index(self.mode.index())
            .on_click(cx.listener(|this: &mut ToolView, index, _, cx| {
                if let Some(view) = this.folder_analyzer_mut() {
                    view.mode = AnalyzerMode::from_index(*index);
                    view.error = None;
                }
                cx.notify();
            }))
            .child(Tab::new().label(i18n::t(lang, "tools.folder_analyzer.tab_scan")))
            .child(Tab::new().label(i18n::t(lang, "tools.folder_analyzer.tab_search")))
            .child(Tab::new().label(i18n::t(lang, "tools.folder_analyzer.tab_file")));

        let mut rows = vec![config::config_row(
            i18n::t(lang, "tools.folder_analyzer.label_mode"),
            None,
            mode_tabs.into_any_element(),
            cx,
        )];

        let pattern_empty = self.pattern.read(cx).value().trim().is_empty();
        let target_path = self
            .target
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned());
        let target_text = target_path.as_ref().map_or_else(
            || i18n::t(lang, "tools.folder_analyzer.target_none").to_string(),
            |path| {
                let compact = compact_path(path, TARGET_PATH_CHARS);
                i18n::t_with(
                    lang,
                    "tools.folder_analyzer.target_set",
                    &[("path", compact.as_str())],
                )
            },
        );
        let pick_label = match self.mode {
            AnalyzerMode::File => i18n::t(lang, "tools.folder_analyzer.pick_file"),
            _ => i18n::t(lang, "tools.folder_analyzer.pick_folder"),
        };
        let mut target_control = div()
            .flex()
            .flex_1()
            .min_w_0()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(
                Button::new("folder-pick")
                    .small()
                    .disabled(self.running)
                    .label(pick_label)
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.folder_analyzer_mut() {
                            if view.mode == AnalyzerMode::File {
                                view.pick_file(window, cx);
                            } else {
                                view.pick_folder(window, cx);
                            }
                        }
                        cx.notify();
                    })),
            );
        if self.mode != AnalyzerMode::File {
            let can_run = !self.running
                && self.target.is_some()
                && (self.mode != AnalyzerMode::Search || !pattern_empty);
            let run_label = if self.running {
                i18n::t(lang, "tools.folder_analyzer.run_running")
            } else {
                i18n::t(lang, "tools.folder_analyzer.run_start")
            };
            target_control = target_control.child(
                Button::new("folder-run")
                    .small()
                    .primary()
                    .disabled(!can_run)
                    .label(run_label)
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.folder_analyzer_mut() {
                            view.run(window, cx);
                        }
                        cx.notify();
                    })),
            );
        }
        let target_label = div()
            .id("folder-target")
            .min_w_0()
            .flex_1()
            .truncate()
            .text_size(px(11.))
            .text_color(muted)
            .child(target_text);
        let target_label = match target_path.as_ref() {
            Some(full) => {
                let full = full.clone();
                target_label.tooltip(move |window, cx| {
                    Tooltip::new(full.clone()).max_w(px(640.)).build(window, cx)
                })
            }
            None => target_label,
        };
        target_control = target_control.child(target_label);
        rows.push(config::config_row(
            i18n::t(lang, "tools.folder_analyzer.field_path"),
            None,
            target_control.into_any_element(),
            cx,
        ));

        if self.mode == AnalyzerMode::Search {
            rows.push(config::config_row(
                i18n::t(lang, "tools.folder_analyzer.label_pattern"),
                None,
                Input::new(&self.pattern)
                    .small()
                    .w(px(280.))
                    .into_any_element(),
                cx,
            ));
            rows.push(config::config_row(
                i18n::t(lang, "tools.folder_analyzer.label_regex"),
                None,
                Switch::new("folder-regex")
                    .small()
                    .checked(self.is_regex)
                    .accessibility_label(i18n::t(lang, "tools.folder_analyzer.label_regex"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.folder_analyzer_mut() {
                            view.is_regex = *checked;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ));
            rows.push(config::config_row(
                i18n::t(lang, "tools.folder_analyzer.label_case_insensitive"),
                None,
                Switch::new("folder-case-insensitive")
                    .small()
                    .checked(self.case_insensitive)
                    .accessibility_label(i18n::t(
                        lang,
                        "tools.folder_analyzer.label_case_insensitive",
                    ))
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.folder_analyzer_mut() {
                            view.case_insensitive = *checked;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ));
        }

        if self.mode != AnalyzerMode::File {
            rows.push(config::config_row(
                i18n::t(lang, "tools.folder_analyzer.label_hidden"),
                None,
                Switch::new("folder-include-hidden")
                    .small()
                    .checked(self.include_hidden)
                    .accessibility_label(i18n::t(lang, "tools.folder_analyzer.label_hidden"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.folder_analyzer_mut() {
                            view.include_hidden = *checked;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ));
        }

        if self.mode == AnalyzerMode::Scan {
            rows.push(config::config_row(
                i18n::t(lang, "tools.folder_analyzer.tab_text_metrics"),
                None,
                Switch::new("folder-text-metrics")
                    .small()
                    .checked(self.analyze_text_metrics)
                    .accessibility_label(i18n::t(lang, "tools.folder_analyzer.tab_text_metrics"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.folder_analyzer_mut() {
                            view.analyze_text_metrics = *checked;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
                cx,
            ));
        }

        let progress_row = if self.running {
            self.render_progress(lang, cx)
        } else {
            div().into_any_element()
        };

        let content: AnyElement = if let Some(error) = self.error.as_ref() {
            div()
                .flex_1()
                .min_h_0()
                .child(config::error_banner(&error.text(lang), cx))
                .into_any_element()
        } else if self.result_mode == Some(self.mode) {
            match (&self.report, self.mode) {
                (Some(AnalyzerReport::Scan(report)), AnalyzerMode::Scan) => {
                    Self::render_scan_result(lang, self.scan_tab, report, cx)
                }
                (Some(AnalyzerReport::Search(report)), AnalyzerMode::Search) => {
                    Self::render_search_result(lang, report, &self.output, cx)
                }
                (Some(AnalyzerReport::File(report)), AnalyzerMode::File) => {
                    Self::render_file_result(lang, report, &self.output, cx)
                }
                _ => Self::render_text_fallback(lang, self.mode, &self.output, cx),
            }
        } else if self.running {
            div().flex_1().min_h_0().into_any_element()
        } else {
            config::empty_hint(i18n::t(lang, "tools.folder_analyzer.target_none"), cx)
        };

        div()
            .id("folder-analyzer")
            .on_drop(config::drop_paths(cx, move |this, path, window, cx| {
                if let Some(view) = this.folder_analyzer_mut() {
                    view.accept_dropped_path(path, window, cx);
                }
            }))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.folder_analyzer.readonly_notice"),
                rows,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(progress_row)
                    .child(content),
            )
            .into_any_element()
    }

    /// 运行中：不定进度条 + 后端进度文案 + 当前目标路径 + 取消。
    fn render_progress(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let message = self.progress.as_ref().map_or_else(
            || i18n::t(lang, "tools.folder_analyzer.run_running").to_string(),
            |progress| progress.message.clone(),
        );
        let target = self
            .target
            .as_ref()
            .map_or_else(String::new, |path| path.to_string_lossy().into_owned());
        let mut row = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(12.))
            .py(px(6.))
            .child(
                div()
                    .w(px(160.))
                    .flex_shrink_0()
                    .child(Progress::new("folder-progress").loading(true).small()),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(message),
            );
        if !target.is_empty() {
            row = row.child(
                div()
                    .id("folder-progress-target")
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(compact_path(&target, TARGET_PATH_CHARS))
                    .tooltip(move |window, cx| {
                        Tooltip::new(target.clone())
                            .max_w(px(640.))
                            .build(window, cx)
                    }),
            );
        }
        if self.running_mode != Some(AnalyzerMode::File) {
            row = row.child(
                Button::new("folder-cancel")
                    .small()
                    .danger()
                    .disabled(self.cancelling)
                    .label(i18n::t(lang, "tools.folder_analyzer.cancel"))
                    .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.folder_analyzer_mut() {
                            view.cancel(cx);
                        }
                        cx.notify();
                    })),
            );
        }
        row.into_any_element()
    }

    fn render_text_fallback(
        lang: Lang,
        mode: AnalyzerMode,
        output: &gpui::Entity<TextareaState>,
        cx: &Context<ToolView>,
    ) -> AnyElement {
        div()
            .flex_1()
            .min_h_0()
            .child(config::text_pane(
                i18n::t(lang, mode.title_key()).to_string(),
                Vec::new(),
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(config::text_editor(output, true, 2, cx))
                    .into_any_element(),
                cx,
            ))
            .into_any_element()
    }

    #[allow(clippy::too_many_lines)] // 单一结果面板
    fn render_scan_result(
        lang: Lang,
        scan_tab: ScanTab,
        report: &ScanReport,
        cx: &Context<ToolView>,
    ) -> AnyElement {
        let theme = cx.theme();
        let border = theme.border;
        let muted = theme.muted_foreground;
        let card = |caption: &'static str, value: String| {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .rounded(px(6.))
                .border_1()
                .border_color(border)
                .px(px(10.))
                .py(px(6.))
                .child(div().text_size(px(11.)).text_color(muted).child(caption))
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(value),
                )
        };
        let cards = div()
            .flex_shrink_0()
            .flex()
            .gap(px(8.))
            .px(px(12.))
            .py(px(8.))
            .child(card(
                i18n::t(lang, "tools.folder_analyzer.stat_total_files"),
                report.summary.total_files.to_string(),
            ))
            .child(card(
                i18n::t(lang, "tools.folder_analyzer.stat_total_dirs"),
                report.summary.total_dirs.to_string(),
            ))
            .child(card(
                i18n::t(lang, "tools.folder_analyzer.stat_total_size"),
                human_bytes(report.summary.total_bytes),
            ))
            .child(card(
                i18n::t(lang, "tools.folder_analyzer.stat_elapsed"),
                format!("{} ms", report.summary.elapsed_ms),
            ));

        let mut wrapper = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(cards);

        if report.truncated || report.cancelled {
            let mut warning = String::new();
            if report.truncated {
                warning.push_str(i18n::t(lang, "tools.folder_analyzer.partial_truncated"));
            }
            if report.cancelled {
                warning.push_str(i18n::t(lang, "tools.folder_analyzer.partial_cancelled"));
            }
            warning.push_str(i18n::t(lang, "tools.folder_analyzer.partial_suffix"));
            wrapper = wrapper.child(
                div()
                    .flex_shrink_0()
                    .px(px(12.))
                    .pb(px(6.))
                    .text_size(px(11.))
                    .text_color(muted)
                    .child(warning),
            );
        }

        let tabs = TabBar::new("folder-scan-tabs")
            .small()
            .selected_index(scan_tab.index())
            .on_click(cx.listener(|this: &mut ToolView, index, _, cx| {
                if let Some(view) = this.folder_analyzer_mut() {
                    view.scan_tab = ScanTab::from_index(*index);
                }
                cx.notify();
            }))
            .child(Tab::new().label(i18n::t(lang, "tools.folder_analyzer.tab_by_ext")))
            .child(Tab::new().label(i18n::t(lang, "tools.folder_analyzer.tab_by_category")))
            .child(Tab::new().label(i18n::t(lang, "tools.folder_analyzer.tab_text_metrics")))
            .child(Tab::new().label(i18n::t(lang, "tools.folder_analyzer.tab_largest")));

        let body = match scan_tab {
            ScanTab::Ext => Self::scan_ext_table(lang, report, cx),
            ScanTab::Category => Self::scan_category_table(lang, report, cx),
            ScanTab::Text => Self::scan_text_table(lang, report, cx),
            ScanTab::Largest => Self::scan_largest_table(lang, report, cx),
        };

        wrapper
            .child(div().flex_shrink_0().px(px(12.)).pb(px(6.)).child(tabs))
            .child(body)
            .into_any_element()
    }

    fn table_header(cells: Vec<AnyElement>, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .h(px(24.))
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.muted)
            .text_size(px(11.))
            .text_color(theme.muted_foreground)
            .children(cells)
            .into_any_element()
    }

    fn header_grow(label: &'static str) -> AnyElement {
        div()
            .flex_1()
            .min_w_0()
            .px(px(8.))
            .child(label)
            .into_any_element()
    }

    fn header_right(label: &'static str) -> AnyElement {
        div()
            .w(px(72.))
            .flex_shrink_0()
            .px(px(8.))
            .text_right()
            .child(label)
            .into_any_element()
    }

    fn header_right_wide(label: &'static str) -> AnyElement {
        div()
            .w(px(88.))
            .flex_shrink_0()
            .px(px(8.))
            .text_right()
            .child(label)
            .into_any_element()
    }

    fn number_cell(value: String, width: f32) -> AnyElement {
        div()
            .w(px(width))
            .flex_shrink_0()
            .px(px(8.))
            .text_right()
            .child(value)
            .into_any_element()
    }

    fn scan_ext_table(lang: Lang, report: &ScanReport, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let border = theme.border;
        let header = Self::table_header(
            vec![
                Self::header_grow(i18n::t(lang, "tools.folder_analyzer.col_ext")),
                Self::header_right(i18n::t(lang, "tools.folder_analyzer.col_count")),
                Self::header_right_wide(i18n::t(lang, "tools.folder_analyzer.col_size")),
                div()
                    .w(px(56.))
                    .flex_shrink_0()
                    .px(px(8.))
                    .text_right()
                    .child("%")
                    .into_any_element(),
            ],
            cx,
        );
        let rows = report.by_extension.clone();
        let total_files = report.summary.total_files;
        let list = uniform_list("folder-scan-ext-rows", rows.len(), move |range, _, _| {
            range
                .filter_map(|index| {
                    rows.get(index).cloned().map(|row| {
                        let ext = ext_label(lang, &row.ext);
                        div()
                            .flex()
                            .items_center()
                            .h(px(24.))
                            .w_full()
                            .border_b_1()
                            .border_color(border)
                            .text_size(px(11.))
                            .child(div().flex_1().min_w_0().px(px(8.)).truncate().child(ext))
                            .child(Self::number_cell(row.files.to_string(), 72.))
                            .child(Self::number_cell(human_bytes(row.bytes), 88.))
                            .child(Self::number_cell(
                                share_percent(row.files, total_files),
                                56.,
                            ))
                            .into_any_element()
                    })
                })
                .collect::<Vec<_>>()
        })
        .h_full()
        .w_full();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(header)
            .child(div().flex_1().min_h_0().w_full().child(list))
            .into_any_element()
    }

    fn scan_category_table(lang: Lang, report: &ScanReport, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let border = theme.border;
        let header = Self::table_header(
            vec![
                Self::header_grow(i18n::t(lang, "tools.folder_analyzer.col_category")),
                Self::header_right(i18n::t(lang, "tools.folder_analyzer.col_count")),
                Self::header_right_wide(i18n::t(lang, "tools.folder_analyzer.col_size")),
            ],
            cx,
        );
        let rows = report.by_category.clone();
        let list = uniform_list(
            "folder-scan-category-rows",
            rows.len(),
            move |range, _, _| {
                range
                    .filter_map(|index| {
                        rows.get(index).cloned().map(|row| {
                            div()
                                .flex()
                                .items_center()
                                .h(px(24.))
                                .w_full()
                                .border_b_1()
                                .border_color(border)
                                .text_size(px(11.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .px(px(8.))
                                        .truncate()
                                        .child(category_label(lang, &row.category)),
                                )
                                .child(Self::number_cell(row.files.to_string(), 72.))
                                .child(Self::number_cell(human_bytes(row.bytes), 88.))
                                .into_any_element()
                        })
                    })
                    .collect::<Vec<_>>()
            },
        )
        .h_full()
        .w_full();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(header)
            .child(div().flex_1().min_h_0().w_full().child(list))
            .into_any_element()
    }

    #[allow(clippy::too_many_lines)] // 表格 + 汇总脚注
    fn scan_text_table(lang: Lang, report: &ScanReport, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let border = theme.border;
        let muted = theme.muted_foreground;
        let Some(metrics) = report.text_metrics.as_ref() else {
            return div()
                .flex_1()
                .min_h_0()
                .child(config::empty_hint(
                    i18n::t(lang, "tools.folder_analyzer.tab_text_metrics"),
                    cx,
                ))
                .into_any_element();
        };
        let header = Self::table_header(
            vec![
                Self::header_grow(i18n::t(lang, "tools.folder_analyzer.col_ext")),
                Self::header_right(i18n::t(lang, "tools.folder_analyzer.col_files")),
                Self::header_right(i18n::t(lang, "tools.folder_analyzer.col_lines")),
                Self::header_right(i18n::t(lang, "tools.folder_analyzer.col_words")),
            ],
            cx,
        );
        let rows = metrics.by_extension.clone();
        let list = uniform_list("folder-scan-text-rows", rows.len(), move |range, _, _| {
            range
                .filter_map(|index| {
                    rows.get(index).cloned().map(|row| {
                        let ext = ext_label(lang, &row.ext);
                        div()
                            .flex()
                            .items_center()
                            .h(px(24.))
                            .w_full()
                            .border_b_1()
                            .border_color(border)
                            .text_size(px(11.))
                            .child(div().flex_1().min_w_0().px(px(8.)).truncate().child(ext))
                            .child(Self::number_cell(row.files.to_string(), 72.))
                            .child(Self::number_cell(row.lines.to_string(), 72.))
                            .child(Self::number_cell(row.words.to_string(), 72.))
                            .into_any_element()
                    })
                })
                .collect::<Vec<_>>()
        })
        .h_full()
        .w_full();

        let analyzed = metrics.files_analyzed.to_string();
        let lines = metrics.lines.to_string();
        let words = metrics.words.to_string();
        let chars = metrics.chars.to_string();
        let mut summary = i18n::t_with(
            lang,
            "tools.folder_analyzer.text_summary",
            &[
                ("analyzed", analyzed.as_str()),
                ("lines", lines.as_str()),
                ("words", words.as_str()),
                ("chars", chars.as_str()),
            ],
        );
        if metrics.files_skipped_large > 0 {
            summary.push_str(" · ");
            let count = metrics.files_skipped_large.to_string();
            summary.push_str(&i18n::t_with(
                lang,
                "tools.folder_analyzer.text_skipped_large",
                &[("count", count.as_str())],
            ));
        }
        if metrics.files_skipped_binary > 0 {
            summary.push_str(" · ");
            let count = metrics.files_skipped_binary.to_string();
            summary.push_str(&i18n::t_with(
                lang,
                "tools.folder_analyzer.text_skipped_binary",
                &[("count", count.as_str())],
            ));
        }
        let footer = div()
            .flex_shrink_0()
            .border_t_1()
            .border_color(border)
            .px(px(8.))
            .py(px(4.))
            .text_size(px(11.))
            .text_color(muted)
            .child(summary);

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(header)
            .child(div().flex_1().min_h_0().w_full().child(list))
            .child(footer)
            .into_any_element()
    }

    fn scan_largest_table(lang: Lang, report: &ScanReport, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let border = theme.border;
        let header = Self::table_header(
            vec![
                Self::header_grow(i18n::t(lang, "tools.folder_analyzer.col_file_path")),
                Self::header_right_wide(i18n::t(lang, "tools.folder_analyzer.col_size")),
            ],
            cx,
        );
        let rows = report.largest_files.clone();
        let list = uniform_list(
            "folder-scan-largest-rows",
            rows.len(),
            move |range, _, _| {
                range
                    .filter_map(|index| {
                        rows.get(index).cloned().map(|row| {
                            let full = row.path.clone();
                            let compact = compact_path(&full, RESULT_PATH_CHARS);
                            div()
                                .flex()
                                .items_center()
                                .h(px(24.))
                                .w_full()
                                .border_b_1()
                                .border_color(border)
                                .text_size(px(11.))
                                .child(
                                    div()
                                        .id(("folder-largest-path", index))
                                        .flex_1()
                                        .min_w_0()
                                        .px(px(8.))
                                        .truncate()
                                        .child(compact)
                                        .tooltip(move |window, cx| {
                                            Tooltip::new(full.clone())
                                                .max_w(px(720.))
                                                .build(window, cx)
                                        }),
                                )
                                .child(Self::number_cell(human_bytes(row.bytes), 88.))
                                .into_any_element()
                        })
                    })
                    .collect::<Vec<_>>()
            },
        )
        .h_full()
        .w_full();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(header)
            .child(div().flex_1().min_h_0().w_full().child(list))
            .into_any_element()
    }

    fn render_search_result(
        lang: Lang,
        report: &SearchReport,
        output: &gpui::Entity<TextareaState>,
        cx: &Context<ToolView>,
    ) -> AnyElement {
        let theme = cx.theme();
        let matches = report.total_matches.to_string();
        let files = report.files_with_matches.to_string();
        let mut summary = i18n::t_with(
            lang,
            "tools.folder_analyzer.search_summary",
            &[
                ("pattern", report.pattern.as_str()),
                ("matches", matches.as_str()),
                ("files", files.as_str()),
            ],
        );
        if report.truncated {
            summary.push_str(i18n::t(lang, "tools.folder_analyzer.search_truncated"));
        }
        if report.cancelled {
            summary.push_str(i18n::t(lang, "tools.folder_analyzer.search_cancelled"));
        }
        let summary_bar = div()
            .flex_shrink_0()
            .px(px(12.))
            .py(px(8.))
            .text_size(px(11.))
            .text_color(theme.muted_foreground)
            .child(summary);
        let pane = config::text_pane(
            i18n::t(lang, "tools.folder_analyzer.tab_search").to_string(),
            Vec::new(),
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(config::text_editor(output, true, 2, cx))
                .into_any_element(),
            cx,
        );
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .px(px(12.))
            .pb(px(8.))
            .child(summary_bar)
            .child(div().flex_1().min_h_0().w_full().child(pane))
            .into_any_element()
    }

    #[allow(clippy::too_many_lines)] // 单一详情面板
    fn render_file_result(
        lang: Lang,
        report: &FileInspectReport,
        output: &gpui::Entity<TextareaState>,
        cx: &Context<ToolView>,
    ) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let mono = theme.mono_font_family.clone();
        let row = |label: &'static str, value: AnyElement| {
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .px(px(12.))
                .py(px(4.))
                .child(
                    div()
                        .flex_shrink_0()
                        .w(px(96.))
                        .text_size(px(11.))
                        .text_color(muted)
                        .child(label),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(value),
                )
                .into_any_element()
        };
        let mono_text = |value: String| -> AnyElement {
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family(mono.clone())
                .text_size(px(11.))
                .child(value)
                .into_any_element()
        };

        let full_path = report.path.clone();
        let path_value = div()
            .id("folder-inspect-path")
            .flex_1()
            .min_w_0()
            .truncate()
            .font_family(mono.clone())
            .text_size(px(11.))
            .child(compact_path(&report.path, RESULT_PATH_CHARS))
            .tooltip(move |window, cx| {
                Tooltip::new(full_path.clone())
                    .max_w(px(720.))
                    .build(window, cx)
            })
            .into_any_element();

        let category = category_label(lang, &report.category);
        let type_text = report.magic.as_ref().map_or_else(
            || category.clone(),
            |magic| {
                i18n::t_with(
                    lang,
                    "tools.folder_analyzer.type_with_magic",
                    &[("category", category.as_str()), ("magic", magic.as_str())],
                )
            },
        );
        let human = human_bytes(report.size_bytes);
        let bytes = report.size_bytes.to_string();
        let size_text = i18n::t_with(
            lang,
            "tools.folder_analyzer.size_detail",
            &[("human", human.as_str()), ("bytes", bytes.as_str())],
        );

        let mut rows = vec![
            row(
                i18n::t(lang, "tools.folder_analyzer.field_path"),
                path_value,
            ),
            row(
                i18n::t(lang, "tools.folder_analyzer.field_type"),
                mono_text(type_text),
            ),
            row(
                i18n::t(lang, "tools.folder_analyzer.field_size"),
                mono_text(size_text),
            ),
        ];
        if report.is_text {
            rows.push(row(
                i18n::t(lang, "tools.folder_analyzer.field_encoding"),
                mono_text(report.encoding.clone().unwrap_or_else(|| "-".to_string())),
            ));
            rows.push(row(
                i18n::t(lang, "tools.folder_analyzer.field_counts"),
                mono_text(format!(
                    "{} / {} / {}",
                    report.lines.unwrap_or(0),
                    report.words.unwrap_or(0),
                    report.chars.unwrap_or(0)
                )),
            ));
        }
        let copy_sha = config::header_action(
            "folder-copy-sha",
            i18n::t(lang, "tools.folder_analyzer.copy_sha_title"),
            Some("copy"),
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.folder_analyzer_mut()
                    && let Some(AnalyzerReport::File(report)) = view.report.as_ref()
                {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(report.sha256.clone()));
                    window.push_notification(
                        Notification::success(i18n::t(
                            view.lang,
                            "tools.folder_analyzer.toast_sha_copied",
                        )),
                        cx,
                    );
                }
            }),
        );
        rows.push(row(
            "SHA-256",
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(mono_text(report.sha256.clone()))
                .child(copy_sha)
                .into_any_element(),
        ));

        let mut container = div().flex().flex_col().flex_1().min_h_0().w_full();
        for detail in rows {
            container = container.child(detail);
        }
        if !report.preview.is_empty() {
            let preview = config::text_pane(
                i18n::t(lang, "tools.folder_analyzer.tab_file").to_string(),
                Vec::new(),
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(config::text_editor(output, true, 2, cx))
                    .into_any_element(),
                cx,
            );
            container = container.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .px(px(12.))
                    .pb(px(8.))
                    .child(preview),
            );
        }
        container.into_any_element()
    }
}

/// 分析报告（三种模式互不兼容）。
#[derive(Debug, Clone)]
enum AnalyzerReport {
    Scan(ScanReport),
    Search(SearchReport),
    File(FileInspectReport),
}

/// 扫描概览（只取 UI 需要的字段）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ScanSummary {
    total_files: u64,
    total_dirs: u64,
    total_bytes: u64,
    elapsed_ms: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ExtStat {
    ext: String,
    files: u64,
    bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct CategoryStat {
    category: String,
    files: u64,
    bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ExtTextStat {
    ext: String,
    files: u64,
    lines: u64,
    words: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct TextMetrics {
    files_analyzed: u64,
    files_skipped_large: u64,
    files_skipped_binary: u64,
    lines: u64,
    words: u64,
    chars: u64,
    by_extension: Vec<ExtTextStat>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct LargestFileRow {
    path: String,
    bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ScanReport {
    summary: ScanSummary,
    /// 后端返回但当前暂无对应 i18n 文案可展示。
    #[allow(dead_code)]
    symlinks_skipped: u64,
    truncated: bool,
    cancelled: bool,
    by_extension: Vec<ExtStat>,
    by_category: Vec<CategoryStat>,
    text_metrics: Option<TextMetrics>,
    largest_files: Vec<LargestFileRow>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct SearchMatch {
    line_number: u64,
    column: u32,
    preview: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct FileSearchResult {
    path: String,
    match_count: u64,
    matches: Vec<SearchMatch>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct SearchReport {
    pattern: String,
    total_matches: u64,
    files_with_matches: u64,
    truncated: bool,
    cancelled: bool,
    results: Vec<FileSearchResult>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct FileInspectReport {
    path: String,
    category: String,
    magic: Option<String>,
    size_bytes: u64,
    is_text: bool,
    encoding: Option<String>,
    lines: Option<u64>,
    words: Option<u64>,
    chars: Option<u64>,
    sha256: String,
    preview: Vec<String>,
}

/// 从 `extra` 解析扫描报告；缺少 `total_files`（如 search 报告）返回 `None`。
fn parse_scan_report(extra: &Value) -> Option<ScanReport> {
    let summary = ScanSummary {
        total_files: extra.get("total_files")?.as_u64()?,
        total_dirs: extra.get("total_dirs").and_then(Value::as_u64).unwrap_or(0),
        total_bytes: extra
            .get("total_bytes")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        elapsed_ms: extra.get("elapsed_ms").and_then(Value::as_u64).unwrap_or(0),
    };
    Some(ScanReport {
        summary,
        symlinks_skipped: extra
            .get("symlinks_skipped")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        truncated: extra
            .get("truncated")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        cancelled: extra
            .get("cancelled")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        by_extension: parse_ext_stats(extra.get("by_extension")),
        by_category: parse_category_stats(extra.get("by_category")),
        text_metrics: extra.get("text_metrics").and_then(parse_text_metrics),
        largest_files: parse_largest_files(extra),
    })
}

fn parse_ext_stats(value: Option<&Value>) -> Vec<ExtStat> {
    let Some(items) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            Some(ExtStat {
                ext: item.get("ext")?.as_str()?.to_string(),
                files: item.get("files").and_then(Value::as_u64).unwrap_or(0),
                bytes: item.get("bytes").and_then(Value::as_u64).unwrap_or(0),
            })
        })
        .collect()
}

fn parse_category_stats(value: Option<&Value>) -> Vec<CategoryStat> {
    let Some(items) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            Some(CategoryStat {
                category: item.get("category")?.as_str()?.to_string(),
                files: item.get("files").and_then(Value::as_u64).unwrap_or(0),
                bytes: item.get("bytes").and_then(Value::as_u64).unwrap_or(0),
            })
        })
        .collect()
}

fn parse_text_metrics(value: &Value) -> Option<TextMetrics> {
    if !value.is_object() {
        return None;
    }
    Some(TextMetrics {
        files_analyzed: value
            .get("files_analyzed")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        files_skipped_large: value
            .get("files_skipped_large")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        files_skipped_binary: value
            .get("files_skipped_binary")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        lines: value.get("lines").and_then(Value::as_u64).unwrap_or(0),
        words: value.get("words").and_then(Value::as_u64).unwrap_or(0),
        chars: value.get("chars").and_then(Value::as_u64).unwrap_or(0),
        by_extension: parse_ext_text_stats(value.get("by_extension")),
    })
}

fn parse_ext_text_stats(value: Option<&Value>) -> Vec<ExtTextStat> {
    let Some(items) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            Some(ExtTextStat {
                ext: item.get("ext")?.as_str()?.to_string(),
                files: item.get("files").and_then(Value::as_u64).unwrap_or(0),
                lines: item.get("lines").and_then(Value::as_u64).unwrap_or(0),
                words: item.get("words").and_then(Value::as_u64).unwrap_or(0),
            })
        })
        .collect()
}

/// 解析 `largest_files: [{ path, bytes }]`；单条缺少字段时跳过，保持后端排序。
fn parse_largest_files(extra: &Value) -> Vec<LargestFileRow> {
    let Some(items) = extra.get("largest_files").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            Some(LargestFileRow {
                path: item.get("path")?.as_str()?.to_string(),
                bytes: item.get("bytes")?.as_u64()?,
            })
        })
        .collect()
}

/// 从 `extra` 解析搜索报告；缺少 `total_matches` 返回 `None`。
fn parse_search_report(extra: &Value) -> Option<SearchReport> {
    Some(SearchReport {
        pattern: extra
            .get("pattern")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        total_matches: extra.get("total_matches")?.as_u64()?,
        files_with_matches: extra
            .get("files_with_matches")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        truncated: extra
            .get("truncated")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        cancelled: extra
            .get("cancelled")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        results: parse_search_results(extra.get("results")),
    })
}

fn parse_search_results(value: Option<&Value>) -> Vec<FileSearchResult> {
    let Some(items) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            Some(FileSearchResult {
                path: item.get("path")?.as_str()?.to_string(),
                match_count: item.get("match_count").and_then(Value::as_u64).unwrap_or(0),
                matches: parse_search_matches(item.get("matches")),
            })
        })
        .collect()
}

fn parse_search_matches(value: Option<&Value>) -> Vec<SearchMatch> {
    let Some(items) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            Some(SearchMatch {
                line_number: item.get("line_number")?.as_u64()?,
                column: item
                    .get("column")
                    .and_then(Value::as_u64)
                    .map_or(0, |column| u32::try_from(column).unwrap_or(u32::MAX)),
                preview: item
                    .get("preview")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
            })
        })
        .collect()
}

/// 从 `extra` 解析单文件报告；缺少 `path` / `sha256` / `size_bytes` 返回 `None`。
fn parse_file_report(extra: &Value) -> Option<FileInspectReport> {
    Some(FileInspectReport {
        path: extra.get("path")?.as_str()?.to_string(),
        category: extra
            .get("category")
            .and_then(Value::as_str)
            .unwrap_or("other")
            .to_string(),
        magic: extra
            .get("magic")
            .and_then(Value::as_str)
            .map(str::to_string),
        size_bytes: extra.get("size_bytes")?.as_u64()?,
        is_text: extra
            .get("is_text")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        encoding: extra
            .get("encoding")
            .and_then(Value::as_str)
            .map(str::to_string),
        lines: extra.get("lines").and_then(Value::as_u64),
        words: extra.get("words").and_then(Value::as_u64),
        chars: extra.get("chars").and_then(Value::as_u64),
        sha256: extra.get("sha256")?.as_str()?.to_string(),
        preview: parse_preview(extra.get("preview")),
    })
}

fn parse_preview(value: Option<&Value>) -> Vec<String> {
    let Some(lines) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    lines
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

/// 把搜索分组合成为纯文本文档：每文件一段，命中行带 `L行:C列` 前缀。
fn compose_search_text(report: &SearchReport, lang: Lang) -> String {
    let mut parts: Vec<String> = Vec::new();
    for file in &report.results {
        let count = file.match_count.to_string();
        parts.push(i18n::t_with(
            lang,
            "tools.folder_analyzer.match_group_header",
            &[("path", file.path.as_str()), ("count", count.as_str())],
        ));
        for m in &file.matches {
            parts.push(format!("L{}:C{}  {}", m.line_number, m.column, m.preview));
        }
        parts.push(String::new());
    }
    parts.join("\n").trim_end().to_string()
}

/// 字节数格式化为 B/KB/MB/GB/TB：< 100 保留一位小数，>= 100 或字节档取整。
#[allow(clippy::cast_precision_loss)] // 展示用精度足够，u64 转 f64 不丢有效显示位
fn human_bytes(bytes: u64) -> String {
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < SIZE_UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    let one_decimal = unit != 0 && value < 100.0;
    let precision = usize::from(one_decimal);
    format!("{value:.precision$} {}", SIZE_UNITS[unit])
}

/// 文件数占总数百分比（一位小数）。
#[allow(clippy::cast_precision_loss)] // 展示用精度足够
fn share_percent(files: u64, total: u64) -> String {
    if total == 0 {
        return "0.0%".to_string();
    }
    let percent = files as f64 * 100.0 / total as f64;
    format!("{percent:.1}%")
}

/// 扩展名 / 类别枚举 → 本地化标签；未知值回退原始枚举字符串。
fn category_label(lang: Lang, category: &str) -> String {
    let key = match category {
        "code" => "tools.folder_analyzer.cat_code",
        "document" => "tools.folder_analyzer.cat_document",
        "image" => "tools.folder_analyzer.cat_image",
        "video" => "tools.folder_analyzer.cat_video",
        "audio" => "tools.folder_analyzer.cat_audio",
        "archive" => "tools.folder_analyzer.cat_archive",
        "binary" => "tools.folder_analyzer.cat_binary",
        "other" => "tools.folder_analyzer.cat_other",
        _ => return category.to_string(),
    };
    i18n::t(lang, key).to_string()
}

/// 扩展名展示名：空扩展名回退「无扩展名」。
fn ext_label(lang: Lang, ext: &str) -> String {
    if ext.is_empty() {
        i18n::t(lang, "tools.folder_analyzer.no_ext").to_string()
    } else {
        ext.to_string()
    }
}

/// 长路径只保留能放进 `max_chars` 的尾部若干段。
fn compact_path(path: &str, max_chars: usize) -> String {
    if path.chars().count() <= max_chars {
        return path.to_string();
    }
    let separator = if path.contains('\\') { '\\' } else { '/' };
    let budget = max_chars.saturating_sub(2);
    let mut tail = String::new();
    for segment in path
        .rsplit(['/', '\\'])
        .filter(|segment| !segment.is_empty())
    {
        let candidate = if tail.is_empty() {
            segment.to_string()
        } else {
            format!("{segment}{separator}{tail}")
        };
        if candidate.chars().count() > budget {
            break;
        }
        tail = candidate;
    }
    if tail.is_empty() {
        let chars: Vec<char> = path.chars().collect();
        let start = chars.len().saturating_sub(max_chars.saturating_sub(1));
        format!("…{}", chars[start..].iter().collect::<String>())
    } else {
        format!("…{separator}{tail}")
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::assert_is_empty)] // 断言集合为空比 len()==0 更直观
    use serde_json::json;

    use super::*;

    #[test]
    fn folder_human_bytes_matches_tauri_units() {
        assert_eq!(human_bytes(0), "0 B");
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(1023), "1023 B");
        assert_eq!(human_bytes(1024), "1.0 KB");
        assert_eq!(human_bytes(1536), "1.5 KB");
        assert_eq!(human_bytes(1_572_864), "1.5 MB");
        assert_eq!(human_bytes(1_610_612_736), "1.5 GB");
        assert_eq!(human_bytes(1_099_511_627_776), "1.0 TB");
        // >= 100 不保留小数；单位封顶到 TB 后继续按 TB 展示。
        assert_eq!(human_bytes(100 * 1024), "100 KB");
        assert_eq!(human_bytes(99 * 1024), "99.0 KB");
        assert_eq!(human_bytes(1024_u64.pow(5)), "1024 TB");
    }

    #[test]
    fn folder_share_percent_uses_one_decimal() {
        assert_eq!(share_percent(0, 0), "0.0%");
        assert_eq!(share_percent(1, 4), "25.0%");
        assert_eq!(share_percent(1, 3), "33.3%");
        assert_eq!(share_percent(4, 4), "100.0%");
    }

    #[test]
    fn folder_category_labels_fall_back_to_raw_value() {
        assert_eq!(category_label(Lang::ZhCn, "code"), "代码");
        assert_eq!(category_label(Lang::EnUs, "image"), "Image");
        assert_eq!(category_label(Lang::ZhCn, "weird"), "weird");
    }

    #[test]
    fn folder_ext_label_handles_empty_extension() {
        assert_eq!(ext_label(Lang::ZhCn, ""), "(无扩展名)");
        assert_eq!(ext_label(Lang::EnUs, ""), "(no extension)");
        assert_eq!(ext_label(Lang::ZhCn, "rs"), "rs");
    }

    #[test]
    fn folder_parse_scan_report_reads_all_sections_and_preserves_order() {
        let extra = json!({
            "root": "C:/root",
            "total_files": 4,
            "total_dirs": 2,
            "total_bytes": 4096,
            "symlinks_skipped": 1,
            "truncated": true,
            "cancelled": false,
            "elapsed_ms": 12,
            "by_category": [
                {"category": "code", "files": 3, "bytes": 300},
                {"category": "document", "files": 1, "bytes": 100}
            ],
            "by_extension": [
                {"ext": "rs", "files": 2, "bytes": 200},
                {"ext": "", "files": 2, "bytes": 200}
            ],
            "text_metrics": {
                "files_analyzed": 2,
                "files_skipped_large": 1,
                "files_skipped_binary": 2,
                "lines": 10,
                "words": 20,
                "chars": 30,
                "by_extension": [
                    {"ext": "rs", "files": 2, "lines": 10, "words": 20, "chars": 30}
                ]
            },
            "largest_files": [
                {"path": "C:/root/big.bin", "bytes": 2048},
                {"path": "C:/root/small.txt", "bytes": 12}
            ]
        });
        let report = parse_scan_report(&extra).unwrap();
        assert_eq!(report.summary.total_files, 4);
        assert_eq!(report.summary.total_dirs, 2);
        assert_eq!(report.summary.total_bytes, 4096);
        assert_eq!(report.summary.elapsed_ms, 12);
        assert_eq!(report.symlinks_skipped, 1);
        assert!(report.truncated);
        assert!(!report.cancelled);
        assert_eq!(report.by_extension[0].ext, "rs");
        assert_eq!(report.by_extension[1].ext, "");
        assert_eq!(report.by_category[0].category, "code");
        assert_eq!(report.by_category[1].category, "document");
        let metrics = report.text_metrics.as_ref().unwrap();
        assert_eq!(metrics.files_analyzed, 2);
        assert_eq!(metrics.files_skipped_large, 1);
        assert_eq!(metrics.files_skipped_binary, 2);
        assert_eq!(metrics.lines, 10);
        assert_eq!(metrics.by_extension[0].lines, 10);
        assert_eq!(report.largest_files[0].path, "C:/root/big.bin");
        assert_eq!(report.largest_files[0].bytes, 2048);
    }

    #[test]
    fn folder_parse_scan_report_skips_malformed_rows_and_other_reports() {
        let extra = json!({
            "total_files": 1,
            "largest_files": [
                {"path": "ok.txt", "bytes": 1},
                {"path": "missing-bytes"},
                {"bytes": 3}
            ],
            "by_extension": [
                {"files": 1, "bytes": 1},
                {"ext": "ok", "files": 1, "bytes": 1}
            ]
        });
        let report = parse_scan_report(&extra).unwrap();
        assert_eq!(report.largest_files.len(), 1);
        assert_eq!(report.largest_files[0].path, "ok.txt");
        assert_eq!(report.by_extension.len(), 1);
        assert_eq!(report.by_extension[0].ext, "ok");

        let search = json!({"total_matches": 2, "results": []});
        assert!(parse_scan_report(&search).is_none());
        assert!(parse_scan_report(&Value::Null).is_none());
    }

    #[test]
    fn folder_parse_scan_report_reads_truncation_and_cancel_flags() {
        let extra = json!({
            "total_files": 0,
            "truncated": true,
            "cancelled": true,
            "text_metrics": null
        });
        let report = parse_scan_report(&extra).unwrap();
        assert!(report.truncated);
        assert!(report.cancelled);
        assert!(report.text_metrics.is_none());
        assert!(report.by_extension.is_empty());
        assert!(report.largest_files.is_empty());
    }

    #[test]
    fn folder_parse_search_report_reads_groups_and_flags() {
        let extra = json!({
            "pattern": "needle",
            "is_regex": false,
            "case_insensitive": true,
            "total_matches": 3,
            "files_with_matches": 2,
            "files_scanned": 10,
            "files_skipped_large": 1,
            "truncated": true,
            "cancelled": true,
            "results": [
                {
                    "path": "C:/root/a.rs",
                    "ext": "rs",
                    "match_count": 2,
                    "matches": [
                        {"line_number": 1, "column": 0, "preview": "needle"},
                        {"line_number": 3, "column": 4, "preview": "x needle"}
                    ]
                },
                {
                    "path": "C:/root/b.md",
                    "ext": "md",
                    "match_count": 1,
                    "matches": [
                        {"line_number": 2, "column": 3, "preview": "needle b"}
                    ]
                }
            ]
        });
        let report = parse_search_report(&extra).unwrap();
        assert_eq!(report.pattern, "needle");
        assert_eq!(report.total_matches, 3);
        assert_eq!(report.files_with_matches, 2);
        assert!(report.truncated);
        assert!(report.cancelled);
        assert_eq!(report.results.len(), 2);
        assert_eq!(report.results[0].path, "C:/root/a.rs");
        assert_eq!(report.results[0].match_count, 2);
        assert_eq!(report.results[0].matches[1].line_number, 3);
        assert_eq!(report.results[0].matches[1].column, 4);
        assert_eq!(report.results[0].matches[1].preview, "x needle");
        assert!(parse_search_report(&json!({"results": []})).is_none());
    }

    #[test]
    fn folder_compose_search_text_groups_per_file_with_locations() {
        let report = SearchReport {
            pattern: "needle".to_string(),
            total_matches: 3,
            files_with_matches: 2,
            truncated: false,
            cancelled: false,
            results: vec![
                FileSearchResult {
                    path: "C:/root/a.rs".to_string(),
                    match_count: 2,
                    matches: vec![
                        SearchMatch {
                            line_number: 1,
                            column: 0,
                            preview: "needle".to_string(),
                        },
                        SearchMatch {
                            line_number: 3,
                            column: 4,
                            preview: "x needle".to_string(),
                        },
                    ],
                },
                FileSearchResult {
                    path: "C:/root/b.md".to_string(),
                    match_count: 1,
                    matches: vec![SearchMatch {
                        line_number: 2,
                        column: 3,
                        preview: "needle b".to_string(),
                    }],
                },
            ],
        };
        let text = compose_search_text(&report, Lang::ZhCn);
        assert_eq!(
            text,
            "// C:/root/a.rs · 2 处匹配\nL1:C0  needle\nL3:C4  x needle\n\n// C:/root/b.md · 1 处匹配\nL2:C3  needle b"
        );
    }

    #[test]
    fn folder_parse_file_report_reads_text_details() {
        let extra = json!({
            "path": "C:/root/note.md",
            "file_name": "note.md",
            "ext": "md",
            "category": "document",
            "magic": null,
            "size_bytes": 1234,
            "is_text": true,
            "encoding": "UTF-8",
            "lines": 2,
            "words": 3,
            "chars": 4,
            "sha256": "abc123",
            "preview": ["hello", "world"],
            "duration_ms": 5
        });
        let report = parse_file_report(&extra).unwrap();
        assert_eq!(report.path, "C:/root/note.md");
        assert_eq!(report.category, "document");
        assert_eq!(report.magic, None);
        assert_eq!(report.size_bytes, 1234);
        assert!(report.is_text);
        assert_eq!(report.encoding.as_deref(), Some("UTF-8"));
        assert_eq!(report.lines, Some(2));
        assert_eq!(report.words, Some(3));
        assert_eq!(report.chars, Some(4));
        assert_eq!(report.sha256, "abc123");
        assert_eq!(report.preview, vec!["hello", "world"]);
        assert!(parse_file_report(&json!({"path": "x"})).is_none());
    }

    #[test]
    fn folder_parse_file_report_binary_has_no_text_details() {
        let extra = json!({
            "path": "C:/root/pic.png",
            "category": "image",
            "magic": "png",
            "size_bytes": 10,
            "is_text": false,
            "sha256": "def456",
            "preview": []
        });
        let report = parse_file_report(&extra).unwrap();
        assert!(!report.is_text);
        assert_eq!(report.magic.as_deref(), Some("png"));
        assert_eq!(report.encoding, None);
        assert_eq!(report.lines, None);
        assert!(report.preview.is_empty());
    }

    #[test]
    fn folder_compact_path_keeps_short_paths() {
        assert_eq!(
            compact_path("C:\\dev\\qraft", TARGET_PATH_CHARS),
            "C:\\dev\\qraft"
        );
    }

    #[test]
    fn folder_compact_path_keeps_trailing_segments() {
        let path = "C:\\Users\\alice\\projects\\qraft\\src-tauri\\qraft-gpui\\src\\ui\\tools\\folder_analyzer.rs";
        let compact = compact_path(path, TARGET_PATH_CHARS);
        assert_eq!(compact, "…\\src\\ui\\tools\\folder_analyzer.rs");
        assert!(compact.chars().count() <= TARGET_PATH_CHARS);

        let unix =
            "/home/alice/projects/qraft/src-tauri/qraft-gpui/src/ui/tools/folder_analyzer.rs";
        let compact = compact_path(unix, TARGET_PATH_CHARS);
        assert!(compact.starts_with("…/"));
        assert!(compact.ends_with("folder_analyzer.rs"));
        assert!(compact.chars().count() <= TARGET_PATH_CHARS);
    }

    #[test]
    fn folder_compact_path_truncates_single_long_segment() {
        let path = "x".repeat(100);
        let compact = compact_path(&path, TARGET_PATH_CHARS);
        assert!(compact.starts_with('…'));
        assert_eq!(compact.chars().count(), TARGET_PATH_CHARS);
    }
}
