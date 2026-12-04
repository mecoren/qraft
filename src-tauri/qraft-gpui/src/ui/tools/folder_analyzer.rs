//! 文件夹分析（GPUI 视图）。
//!
//! 目录选择与执行都在本视图完成：`rfd` 选目录，`qraft-core` 的
//! `folder_analyzer` 负责只读扫描（模式 / 隐藏文件 / 文本统计参数全部
//! 原样透传）。扫描结果优先解析 `extra` 渲染概览卡片与最大文件虚拟列表，
//! 解析失败时退回后端的文本摘要。

// 视图分支用 `if let/else` 表达「错误 → 正常」两态更直观，
// `map_or_else` 会把两侧都强制闭包化。
#![allow(clippy::option_if_let_else)]


use std::collections::HashMap;
use std::path::PathBuf;

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Input, InputState, Textarea, TextareaState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectState};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, Disableable, IndexPath, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Task, Window,
    div, px, uniform_list,
};
use qraft_core::ToolInput;
use serde_json::Value;

use crate::i18n::{self, Lang};
use crate::service::tools::ToolService;
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

const MODE_SCAN: &str = "scan";
const MODE_SEARCH: &str = "search";

/// 路径超过该字符数时压缩为尾部若干段。
const MAX_PATH_CHARS: usize = 72;

const SIZE_UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];

/// 文件夹分析工具视图。
pub struct FolderAnalyzerView {
    lang: Lang,
    mode: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    include_hidden: bool,
    analyze_text_metrics: bool,
    pattern: gpui::Entity<InputState>,
    target: Option<PathBuf>,
    output: gpui::Entity<TextareaState>,
    result: Option<ScanResult>,
    result_mode: Option<&'static str>,
    scanning: bool,
    error: Option<String>,
    task: Option<Task<()>>,
}

impl FolderAnalyzerView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let mode = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec![
                    i18n::t(lang, "tools.folder_analyzer.tab_scan"),
                    i18n::t(lang, "tools.folder_analyzer.tab_search"),
                ]),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let pattern = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.folder_analyzer.placeholder_pattern"))
        });
        let output = cx.new(|cx| TextareaState::new(window, cx));
        Self {
            lang,
            mode,
            include_hidden: false,
            analyze_text_metrics: true,
            pattern,
            target: None,
            output,
            result: None,
            result_mode: None,
            scanning: false,
            error: None,
            task: None,
        }
    }

    /// 当前模式：`0` 为文件夹统计，`1` 为内容搜索。
    fn mode(&self, cx: &gpui::App) -> &'static str {
        if self
            .mode
            .read(cx)
            .selected_index(cx)
            .is_some_and(|index| index.row == 1)
        {
            MODE_SEARCH
        } else {
            MODE_SCAN
        }
    }

    fn pick_folder(&mut self, cx: &mut Context<ToolView>) {
        let Some(path) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        self.set_target(path, cx);
    }

    /// 直接指定目录（拖放目录或从对话框选择后共用）。
    pub fn set_target(&mut self, path: std::path::PathBuf, cx: &mut Context<ToolView>) {
        self.target = Some(path);
        self.result = None;
        self.result_mode = None;
        self.error = None;
        cx.notify();
    }

    /// 以当前配置执行一次只读分析；执行期间按钮禁用，不提供伪取消。
    pub fn scan(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        if self.scanning {
            return;
        }
        let Some(target) = self.target.clone() else {
            return;
        };
        let mode = self.mode(cx);
        let pattern = self.pattern.read(cx).value().to_string();
        if mode == MODE_SEARCH && pattern.trim().is_empty() {
            return;
        }
        let Some(service) = ToolService::global() else {
            self.error =
                Some(i18n::t(self.lang, "tools.folder_analyzer.error_task_failed").to_string());
            cx.notify();
            return;
        };

        let mut params = HashMap::new();
        params.insert("mode".to_string(), serde_json::json!(mode));
        params.insert(
            "include_hidden".to_string(),
            serde_json::json!(self.include_hidden),
        );
        if mode == MODE_SEARCH {
            params.insert("pattern".to_string(), serde_json::json!(pattern));
        } else {
            params.insert(
                "analyze_text_metrics".to_string(),
                serde_json::json!(self.analyze_text_metrics),
            );
        }
        let input = ToolInput {
            text: None,
            file_path: Some(target.to_string_lossy().into_owned()),
            params,
        };

        self.scanning = true;
        self.error = None;
        self.result = None;
        self.result_mode = None;
        self.output
            .update(cx, |state, cx| state.set_value("", window, cx));
        let output = self.output.clone();
        let error_label = i18n::t(self.lang, "tools.folder_analyzer.error_task_failed");
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = service.execute("folder_analyzer", input).await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.folder_analyzer_mut() else {
                    return;
                };
                view.scanning = false;
                view.task = None;
                match result {
                    Ok(output_value) => {
                        view.result_mode = Some(mode);
                        if mode == MODE_SCAN {
                            view.result = output_value.extra.as_ref().and_then(parse_scan_result);
                        } else {
                            view.result = None;
                        }
                        if view.result.is_none() {
                            output.update(cx, |state, cx| {
                                state.set_value(&output_value.text, window, cx);
                            });
                        }
                    }
                    Err(error) => {
                        view.result = None;
                        view.result_mode = None;
                        output.update(cx, |state, cx| {
                            state.set_value("", window, cx);
                        });
                        view.error = Some(format!("{error_label}: {error}"));
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let mode = self.mode(cx);
        let pattern_empty = self.pattern.read(cx).value().trim().is_empty();

        let mut rows = vec![config::config_row(
            i18n::t(lang, "tools.folder_analyzer.field_type"),
            None,
            Select::new(&self.mode)
                .small()
                .w(px(160.))
                .into_any_element(),
            cx,
        )];

        let target_text = self.target.as_ref().map_or_else(
            || i18n::t(lang, "tools.folder_analyzer.target_none").to_string(),
            |path| {
                let path = path.to_string_lossy().into_owned();
                let compact = compact_path(&path);
                i18n::t_with(
                    lang,
                    "tools.folder_analyzer.target_set",
                    &[("path", compact.as_str())],
                )
            },
        );
        let scan_label = if self.scanning {
            i18n::t(lang, "tools.folder_analyzer.run_running")
        } else {
            i18n::t(lang, "tools.folder_analyzer.run_start")
        };
        let can_scan =
            !self.scanning && self.target.is_some() && (mode != MODE_SEARCH || !pattern_empty);
        rows.push(config::config_row(
            i18n::t(lang, "tools.folder_analyzer.pick_folder"),
            None,
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    Button::new("folder-pick")
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "tools.folder_analyzer.pick_folder"))
                        .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.folder_analyzer_mut() {
                                view.pick_folder(cx);
                            }
                        }))
                        .into_any_element(),
                )
                .child(
                    Button::new("folder-scan")
                        .small()
                        .primary()
                        .disabled(!can_scan)
                        .label(scan_label)
                        .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.folder_analyzer_mut() {
                                view.scan(window, cx);
                            }
                        }))
                        .into_any_element(),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(11.))
                        .text_color(theme.muted_foreground)
                        .child(target_text),
                )
                .into_any_element(),
            cx,
        ));

        if mode == MODE_SEARCH {
            rows.push(config::config_row(
                i18n::t(lang, "tools.folder_analyzer.label_pattern"),
                None,
                Input::new(&self.pattern)
                    .small()
                    .w(px(280.))
                    .into_any_element(),
                cx,
            ));
        }

        rows.push(config::config_row(
            i18n::t(lang, "tools.folder_analyzer.label_hidden"),
            None,
            Switch::new("folder-include-hidden")
                .checked(self.include_hidden)
                .label(i18n::t(lang, "tools.folder_analyzer.label_hidden"))
                .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                    if let Some(view) = this.folder_analyzer_mut() {
                        view.include_hidden = *checked;
                    }
                    cx.notify();
                }))
                .into_any_element(),
            cx,
        ));

        if mode == MODE_SCAN {
            rows.push(config::config_row(
                i18n::t(lang, "tools.folder_analyzer.tab_text_metrics"),
                None,
                Switch::new("folder-text-metrics")
                    .checked(self.analyze_text_metrics)
                    .label(i18n::t(lang, "tools.folder_analyzer.tab_text_metrics"))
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

        let content = if let Some(error) = self.error.as_ref() {
            div()
                .flex_shrink_0()
                .child(config::error_banner(error, cx))
                .into_any_element()
        } else if self.result_mode == Some(mode) {
            if let Some(result) = self.result.as_ref() {
                Self::render_scan_result(lang, result, cx)
            } else {
                let title_key = if mode == MODE_SEARCH {
                    "tools.folder_analyzer.tab_search"
                } else {
                    "tools.folder_analyzer.tab_scan"
                };
                div()
                    .flex_1()
                    .min_h_0()
                    .child(config::text_pane(
                        i18n::t(lang, title_key).to_string(),
                        Vec::new(),
                        div()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .child(Textarea::new(&self.output).readonly(true).h_full().w_full())
                            .into_any_element(),
                        cx,
                    ))
                    .into_any_element()
            }
        } else {
            config::empty_hint(i18n::t(lang, "tools.folder_analyzer.readonly_notice"), cx)
        };

        div()
            .id("folder-analyzer")
            .on_drop(config::drop_paths(cx, move |this, path, _window, cx| {
                if let Some(view) = this.folder_analyzer_mut() {
                    view.set_target(path, cx);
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
            .child(div().flex().flex_col().flex_1().min_h_0().child(content))
            .into_any_element()
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    fn render_scan_result(
        lang: Lang,
        result: &ScanResult,
        cx: &Context<ToolView>,
    ) -> gpui::AnyElement {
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
                result.summary.total_files.to_string(),
            ))
            .child(card(
                i18n::t(lang, "tools.folder_analyzer.stat_total_dirs"),
                result.summary.total_dirs.to_string(),
            ))
            .child(card(
                i18n::t(lang, "tools.folder_analyzer.stat_total_size"),
                format_size(result.summary.total_bytes),
            ))
            .child(card(
                i18n::t(lang, "tools.folder_analyzer.stat_elapsed"),
                format!("{} ms", result.summary.elapsed_ms),
            ));

        let header = config::pane_header(
            i18n::t(lang, "tools.folder_analyzer.tab_largest").to_string(),
            Vec::new(),
            border,
            theme.popover,
        );
        let rows = result.largest_files.clone();
        let list = uniform_list("folder-largest-list", rows.len(), move |range, _, _| {
            range
                .map(|index| {
                    let row = rows.get(index).cloned().unwrap_or_default();
                    div()
                        .h(px(24.))
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .px(px(8.))
                        .text_size(px(11.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(compact_path(&row.path)),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_color(muted)
                                .child(format_size(row.bytes)),
                        )
                })
                .collect::<Vec<_>>()
        })
        .h_full()
        .w_full();

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(cards)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(header)
                    .child(div().flex_1().min_h_0().w_full().child(list)),
            )
            .into_any_element()
    }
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
struct LargestFileRow {
    path: String,
    bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ScanResult {
    summary: ScanSummary,
    largest_files: Vec<LargestFileRow>,
}

/// 从 `extra` 解析扫描报告；缺少 `total_files`（如 search 报告）返回 `None`。
fn parse_scan_result(extra: &Value) -> Option<ScanResult> {
    let summary = ScanSummary {
        total_files: extra.get("total_files")?.as_u64()?,
        total_dirs: extra.get("total_dirs").and_then(Value::as_u64).unwrap_or(0),
        total_bytes: extra
            .get("total_bytes")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        elapsed_ms: extra.get("elapsed_ms").and_then(Value::as_u64).unwrap_or(0),
    };
    Some(ScanResult {
        summary,
        largest_files: parse_largest_files(extra),
    })
}

/// 解析 `largest_files: [{ path, bytes }]`；单条缺少字段时跳过。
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

/// 字节数格式化为 B/KB/MB/GB，非字节单位保留一位小数。
#[allow(clippy::cast_precision_loss)] // 展示用精度足够，u64 转 f64 不丢有效显示位
fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < SIZE_UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", SIZE_UNITS[unit])
}

/// 长路径只保留能放进 `MAX_PATH_CHARS` 的尾部若干段。
fn compact_path(path: &str) -> String {
    if path.chars().count() <= MAX_PATH_CHARS {
        return path.to_string();
    }
    let separator = if path.contains('\\') { '\\' } else { '/' };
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
        if candidate.chars().count() > MAX_PATH_CHARS - 2 {
            break;
        }
        tail = candidate;
    }
    if tail.is_empty() {
        let chars: Vec<char> = path.chars().collect();
        let start = chars.len().saturating_sub(MAX_PATH_CHARS - 1);
        format!("…{}", chars[start..].iter().collect::<String>())
    } else {
        format!("…{separator}{tail}")
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn folder_size_format_uses_units_with_one_decimal() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(1023), "1023 B");
        assert_eq!(format_size(1024), "1.0 KB");
        assert_eq!(format_size(1536), "1.5 KB");
        assert_eq!(format_size(1_572_864), "1.5 MB");
        assert_eq!(format_size(1_610_612_736), "1.5 GB");
    }

    #[test]
    fn folder_parse_scan_result_reads_summary_and_largest_files() {
        let extra = json!({
            "total_files": 3,
            "total_dirs": 1,
            "total_bytes": 4096,
            "elapsed_ms": 12,
            "largest_files": [
                {"path": "C:\\a\\big.bin", "bytes": 2048},
                {"path": "C:\\a\\small.txt", "bytes": 12}
            ]
        });
        let result = parse_scan_result(&extra).unwrap();
        assert_eq!(result.summary.total_files, 3);
        assert_eq!(result.summary.total_dirs, 1);
        assert_eq!(result.summary.total_bytes, 4096);
        assert_eq!(result.summary.elapsed_ms, 12);
        assert_eq!(result.largest_files.len(), 2);
        assert_eq!(result.largest_files[0].path, "C:\\a\\big.bin");
        assert_eq!(result.largest_files[0].bytes, 2048);
    }

    #[test]
    fn folder_parse_scan_result_ignores_malformed_rows_and_other_reports() {
        let extra = json!({
            "total_files": 1,
            "largest_files": [
                {"path": "ok.txt", "bytes": 1},
                {"path": "missing-bytes"},
                {"bytes": 3}
            ]
        });
        let result = parse_scan_result(&extra).unwrap();
        assert_eq!(result.largest_files.len(), 1);
        assert_eq!(result.largest_files[0].path, "ok.txt");

        let search = json!({"total_matches": 2, "results": []});
        assert!(parse_scan_result(&search).is_none());
        assert!(parse_scan_result(&Value::Null).is_none());
    }

    #[test]
    fn folder_compact_path_keeps_short_paths() {
        assert_eq!(compact_path("C:\\dev\\qraft"), "C:\\dev\\qraft");
    }

    #[test]
    fn folder_compact_path_keeps_trailing_segments() {
        let path = "C:\\Users\\alice\\projects\\qraft\\src-tauri\\qraft-gpui\\src\\ui\\tools\\folder_analyzer.rs";
        let compact = compact_path(path);
        assert_eq!(
            compact,
            "…\\projects\\qraft\\src-tauri\\qraft-gpui\\src\\ui\\tools\\folder_analyzer.rs"
        );
        assert!(compact.chars().count() <= MAX_PATH_CHARS);

        let unix =
            "/home/alice/projects/qraft/src-tauri/qraft-gpui/src/ui/tools/folder_analyzer.rs";
        let compact = compact_path(unix);
        assert!(compact.starts_with("…/"));
        assert!(compact.ends_with("folder_analyzer.rs"));
        assert!(compact.chars().count() <= MAX_PATH_CHARS);
    }

    #[test]
    fn folder_compact_path_truncates_single_long_segment() {
        let path = "x".repeat(100);
        let compact = compact_path(&path);
        assert!(compact.starts_with('…'));
        assert_eq!(compact.chars().count(), MAX_PATH_CHARS);
    }
}
