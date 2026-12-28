//! 工具状态、字段规格与执行调度。
//!
//! 每个工具共享同一套「配置栏 + 输入/输出卡片」框架；差异由 `fields::fields`
//! 的声明与 `run::execute` 的纯函数承担。耗时工具在线程池执行，结果经
//! `AppHandle::update` 回写，UI 线程不阻塞。

#[cfg(test)]
mod tests;

pub mod backend;
pub mod batch;
pub mod compare;
pub mod documents;
pub mod editor;
pub mod editor_tree;
pub mod fields;
pub mod large_file;
pub mod media;
pub mod run;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::Instant;

use rune::{AppHandle, TextEdit, Tx};
use rune_kit::NumberFieldState;
use serde_json::Value;

use crate::app::QraftApp;
use crate::prefs;

/// 工具输出预览（非文本结果）。
#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
pub enum Preview {
    /// 无额外预览。
    #[default]
    None,
    /// 颜色色卡。
    Color(rune::Color),
    /// 可保存的二进制结果（图片、GIF、PDF 等）。
    File {
        bytes: Vec<u8>,
        name: String,
        filter: &'static str,
        extensions: &'static [&'static str],
    },
}

/// 一次执行的输出。
#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub text: String,
    pub status: Option<String>,
    pub preview: Preview,
}

/// 双栏比较的一行；左侧/右侧为空表示该侧没有对应行。
#[derive(Clone, Debug)]
pub struct CompareRow {
    pub left_no: Option<usize>,
    pub left: String,
    pub right_no: Option<usize>,
    pub right: String,
    pub kind: CompareKind,
}

/// 行变化类型（决定底色）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareKind {
    Equal,
    Insert,
    Delete,
    Replace,
}

/// 一处差异块（F7 导航单位）：`first..=last` 行下标 + 两侧 1-based 闭区间行范围。
#[derive(Clone, Debug)]
pub struct CompareBlock {
    pub first: usize,
    pub last: usize,
    pub orig_start: Option<usize>,
    pub orig_end: Option<usize>,
    pub mod_start: Option<usize>,
    pub mod_end: Option<usize>,
}

/// 重复检测结果表的一行（展示值 + 出现次数）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicateRow {
    pub value: String,
    pub count: usize,
}

/// 重复检测的结构化结果：值/数量表、三档统计与按策略去重后的正文。
#[derive(Clone, Debug, Default)]
pub struct DuplicateTable {
    pub rows: Vec<DuplicateRow>,
    /// 参与统计的总行数（含子串模式下无有效 key 的行）。
    pub total: usize,
    /// 仅出现一次的行数。
    pub unique: usize,
    /// 属于重复组的行数（整组成员都计入）。
    pub duplicated: usize,
    /// 是否把不重复行也列进结果表（UI 开关同步记录，用于摘要显示）。
    pub include_unique: bool,
    /// 按当前去重策略生成的结果正文（点击「去重」写回输入）。
    pub deduped: String,
}

impl DuplicateTable {
    /// 复制/导出用的纯文本表（`值\t数量` 每行一条）。
    #[must_use]
    pub fn table_text(&self) -> String {
        self.rows
            .iter()
            .map(|row| format!("{}\t{}", row.value, row.count))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// 文件夹分析按扩展名/分类的统计行。
#[derive(Clone, Debug, Default)]
pub struct FolderExtensionStat {
    pub ext: String,
    pub files: u64,
    pub bytes: u64,
}

#[derive(Clone, Debug, Default)]
pub struct FolderCategoryStat {
    pub category: String,
    pub files: u64,
    pub bytes: u64,
}

#[derive(Clone, Debug, Default)]
pub struct FolderTextExtension {
    pub ext: String,
    pub files: u64,
    pub lines: u64,
    pub words: u64,
}

/// 文件夹扫描的文本指标汇总。
#[derive(Clone, Debug, Default)]
pub struct FolderTextMetrics {
    pub files_analyzed: u64,
    pub files_skipped_large: u64,
    pub files_skipped_binary: u64,
    pub lines: u64,
    pub words: u64,
    pub chars: u64,
    pub by_extension: Vec<FolderTextExtension>,
}

#[derive(Clone, Debug, Default)]
pub struct FolderLargestFile {
    pub path: String,
    pub bytes: u64,
}

/// 单条内容搜索命中。
#[derive(Clone, Debug, Default)]
pub struct FolderSearchMatch {
    pub line: usize,
    pub column: usize,
    pub preview: String,
}

/// 单个文件的内容搜索命中分组。
#[derive(Clone, Debug, Default)]
pub struct FolderSearchFile {
    pub path: String,
    pub match_count: usize,
    pub matches: Vec<FolderSearchMatch>,
}

/// 内容搜索报告（按文件分组）。
#[derive(Clone, Debug, Default)]
pub struct FolderSearchReport {
    pub pattern: String,
    pub is_regex: bool,
    pub case_insensitive: bool,
    pub total_matches: usize,
    pub files_with_matches: usize,
    pub files_scanned: usize,
    pub files_skipped_large: usize,
    pub results: Vec<FolderSearchFile>,
}

/// 单文件解析报告（`folder_analyzer` mode=file 的结构化字段）。
#[derive(Clone, Debug, Default)]
pub struct FolderFileReport {
    pub path: String,
    pub category: String,
    pub magic: Option<String>,
    pub size_bytes: u64,
    pub is_text: bool,
    pub encoding: Option<String>,
    pub lines: Option<u64>,
    pub words: Option<u64>,
    pub chars: Option<u64>,
    pub sha256: String,
    pub preview: Vec<String>,
}

/// 文件夹分析结构化报告（scan / search / file）。
#[derive(Clone, Debug, Default)]
pub struct FolderReport {
    pub mode: String,
    pub root: String,
    pub total_files: u64,
    pub total_dirs: u64,
    pub total_bytes: u64,
    pub elapsed_ms: u64,
    pub by_category: Vec<FolderCategoryStat>,
    pub by_extension: Vec<FolderExtensionStat>,
    pub text_metrics: FolderTextMetrics,
    pub largest_files: Vec<FolderLargestFile>,
    pub search: Option<FolderSearchReport>,
    pub file: Option<FolderFileReport>,
}

/// 文本比较的双栏视图数据。
#[derive(Clone, Debug, Default)]
pub struct CompareOutput {
    pub rows: Vec<CompareRow>,
    pub blocks: Vec<CompareBlock>,
    /// 当前差异块下标。
    pub current: usize,
    /// 归一化后的文本相似度（0.0–1.0，`similar::TextDiff::ratio`）。
    pub similarity: f32,
    /// 行数超过阈值时为 true，UI 退回统一 diff 文本。
    pub degraded: bool,
    /// 生成补丁用的原始正文（A/B 归一化前的原文）。
    pub original: String,
    pub modified: String,
}

/// JSON 类工具的多文档标签快照。
#[derive(Clone, Debug, Default)]
pub struct DocumentTab {
    pub title: String,
    pub pinned: bool,
    pub text: String,
    pub output: String,
}

/// 文本比较的多文档标签快照（原文 + 修改后）。
#[derive(Clone, Debug, Default)]
pub struct CompareTab {
    pub id: u64,
    pub title: String,
    /// 自动命名的原始标题（`compare-N`）；为空表示已手动命名。
    pub auto_title: String,
    pub pinned: bool,
    pub original: String,
    pub modified: String,
}

/// 单个工具的会话状态。
#[allow(clippy::struct_excessive_bools)]
pub struct ToolState {
    pub id: &'static str,
    /// 文件类工具的输入路径（图片 / PDF / 视频 / 文件夹）。
    pub file: Option<std::path::PathBuf>,
    pub input: TextEdit,
    /// 第二个输入区（XML+XSD、A/B 比对）；UI 只在规格要求时渲染。
    pub second: TextEdit,
    pub output: TextEdit,
    pub output_text: String,
    pub error: Option<String>,
    pub status: Option<String>,
    pub running: bool,
    pub values: BTreeMap<&'static str, Value>,
    /// 数值控件的实时状态（`NumberFieldState` 自己保存输入文本）。
    pub numbers: BTreeMap<&'static str, NumberFieldState>,
    /// 文本/密钥控件的编辑器模型。
    pub texts: BTreeMap<&'static str, TextEdit>,
    pub open_select: Option<&'static str>,
    pub preview: Preview,
    /// PDF / Office 已解析文档；Markdown 不使用。
    pub document: Option<documents::LoadedDocument>,
    /// 文档原始字节数与扩展名（工具条展示）。
    pub document_bytes: usize,
    pub document_ext: String,
    /// PDF 当前页 / Office 当前工作表与幻灯片。
    pub page_index: usize,
    /// PDF 当前页的位图（PNG 字节）。
    pub pdf_page_png: Option<Vec<u8>>,
    /// 工具输出为 PDF 时的首页预览位图（PNG 字节）。
    pub preview_pdf_png: Option<Vec<u8>>,
    /// PDF 渲染缩放（0.75 / 1.0 / 1.5 / 2.0）。
    pub pdf_zoom: f32,
    /// 连续页模式：所有页纵向排列并可滚动。
    pub pdf_continuous: bool,
    /// 连续页已渲染的页位图（只保留可视窗口附近，滚动时按需重渲染）。
    pub pdf_page_images: std::collections::BTreeMap<usize, Vec<u8>>,
    /// 连续页正在渲染的页（去重用）。
    pub pdf_pending: std::collections::BTreeSet<usize>,
    /// 连续页位图版本（增删/重渲染后让虚拟列表重挂可视行）。
    pub pdf_images_version: u64,
    /// 连续页渲染代次（缩放/重载后旧任务作废）。
    pub pdf_generation: u64,
    /// PDF 每页尺寸（pt，表单/标注坐标换算）。
    pub pdf_page_sizes: Vec<(f32, f32)>,
    /// PDF 表单域与编辑值（表单页签）。
    pub pdf_form_fields: Vec<crate::logic::pdf_form::FormField>,
    pub pdf_form_values: BTreeMap<String, String>,
    pub pdf_form_edits: BTreeMap<String, TextEdit>,
    /// 左栏页签：0 页面 / 1 表单 / 2 标注。
    pub pdf_side_tab: usize,
    /// 标注工具与已放置标注。
    pub pdf_overlay_kind: crate::logic::pdf_overlay::OverlayKind,
    pub pdf_overlay_text: TextEdit,
    pub pdf_overlays: Vec<crate::logic::pdf_overlay::OverlayItem>,
    /// 拖拽中的标注草稿（归一化 x / y / w / h）。
    pub pdf_overlay_draft: Option<(f32, f32, f32, f32)>,
    /// 标注 id 序号（`OverlayItem.id` 稳定唯一）。
    pub pdf_overlay_seq: u64,
    /// 页面提取的页码范围输入（`1-3,5,8-`，空表示全部页）。
    pub pdf_range: TextEdit,
    /// PDF 全文搜索输入。
    pub pdf_find: TextEdit,
    /// 表单/标注写入状态（失败原因）。
    pub pdf_edit_status: Option<String>,
    /// 当前激活 PDF 的原始字节（渲染、保存与合并读内存，支持无路径新标签）。
    pub pdf_bytes: Vec<u8>,
    /// PDF 多文档标签快照（含当前标签；切换/关闭前先写回活动字段）。
    pub pdf_tabs: Vec<documents::PdfTab>,
    pub active_pdf_tab: usize,
    /// 等待确认关闭的脏 PDF 标签下标。
    pub pdf_close_confirm: Option<usize>,
    /// 当前激活 Office 文档的原始字节（编辑写回与标签快照读内存）。
    pub office_bytes: Vec<u8>,
    /// 当前激活 Office 文档的版式解析（Word 样式/对齐/表格/图片与工作表列宽/合并单元格）。
    pub office_layout: Option<crate::logic::office_layout::OfficeLayout>,
    /// Office 多文档标签快照（含当前标签；切换/关闭前先写回活动字段）。
    pub office_tabs: Vec<documents::OfficeTab>,
    pub active_office_tab: usize,
    pub sheet_index: usize,
    /// 工作表单元格编辑覆盖层：sheet 下标 → 行矩阵（未编辑的表不出现）。
    pub edit_sheets: BTreeMap<usize, Vec<Vec<String>>>,
    /// 正在编辑的单元格（行、列）；编辑文本在 `texts["cell_edit"]`。
    pub cell_edit: Option<(usize, usize)>,
    pub slide_index: usize,
    /// Word 文本编辑模式（`input` 中每行一个段落）。
    pub office_edit_mode: bool,
    /// Markdown 最近一次保存的正文（脏标记）。
    pub saved_text: String,
    /// Markdown 最近一次读/写磁盘的 mtime（Unix 毫秒；保存前冲突校验）。
    pub saved_mtime: Option<u64>,
    /// Markdown 多文档标签工作区（含当前标签；切换/关闭前先写回活动字段）。
    pub markdown_tabs: Vec<documents::MarkdownTab>,
    pub markdown_active_tab: usize,
    pub markdown_next_id: u64,
    /// 等待确认关闭的 Markdown 标签下标（固定或脏标签）。
    pub markdown_close_confirm: Option<usize>,
    /// 内联重命名标签：下标 + 输入模型。
    pub markdown_rename: Option<(usize, TextEdit)>,
    /// Markdown 主区视图模式（源码 / 分屏 / 预览 / 富文本）。
    pub markdown_view_mode: documents::MarkdownViewMode,
    /// Rich 模式按顺序保留的代码围栏语言。
    pub markdown_rich_langs: Vec<String>,
    /// Rich 模型归属的标签 id（临时切换标签做保存/关闭检查时防止错写）。
    pub markdown_rich_tab: Option<u64>,
    /// Markdown 预览排版主题。
    pub markdown_theme: documents::MarkdownTheme,
    /// 预览内容宽度：true = 窄栏居中，false = 自适应铺满（对齐 Tauri `contentWidth`）。
    pub markdown_narrow: bool,
    pub markdown_outline_open: bool,
    pub markdown_outline_list_open: bool,
    /// 大纲当前激活项（按标题顺序）。
    pub markdown_active_outline: Option<usize>,
    /// 工作区已从 `prefs.json` 水合/初始化（首次打开 Markdown 工具时触发）。
    pub markdown_loaded: bool,
    /// Markdown 源码查找/替换状态（复用编辑器 `FindOptions` 模型）。
    pub markdown_find: crate::tools::editor::FindOptions,
    /// Markdown 派生指标缓存（大纲 + 统计，按标签 id / 文本修订号失效）。
    pub markdown_derived: std::cell::RefCell<documents::MarkdownDerived>,
    /// 磁盘内容已变化（与已保存正文不同）的 Markdown 标签 id 集合。
    pub markdown_external: std::collections::BTreeSet<u64>,
    /// 保存冲突待处理的 Markdown 标签 id（覆盖保存 / 重新载入 / 取消）。
    pub markdown_conflict: Option<u64>,
    /// 上次 Markdown 外部修改轮询时间（2s 节流）。
    pub markdown_mtime_checked: Option<std::time::Instant>,
    /// 保存并关闭标签：等待保存完成的标签 id。
    pub markdown_close_after_save: Option<u64>,
    /// 自动持久化节流：上次指纹与写入时间。
    pub markdown_persist_fingerprint: u64,
    pub markdown_last_persist: Option<std::time::Instant>,
    /// 左右分栏比例（拖动后保留，双击分隔条复位 0.5）。
    pub split_ratio: f32,
    /// 文件拖入时输入区高亮。
    pub drop_hover: bool,
    /// 当前执行进度（0–100；100 表示完成/不确定）。
    pub progress: Arc<AtomicU8>,
    /// 当前执行的取消标志。
    pub cancel: Option<Arc<AtomicBool>>,
    /// 执行代次：取消或重跑后旧结果不回写。
    pub run_token: u64,
    /// 输出区「发送到」下拉是否展开。
    pub send_open: bool,
    /// JSON 类工具的多文档标签。
    pub docs: Vec<DocumentTab>,
    pub active_doc: usize,
    /// 文本比较的多文档标签与激活下标。
    pub compare_tabs: Vec<CompareTab>,
    pub active_compare_tab: usize,
    pub compare_next_id: u64,
    /// 比较工作区是否已从 `prefs.json` 水合。
    pub compare_loaded: bool,
    /// 自动持久化节流指纹与时间。
    pub compare_persist_fingerprint: u64,
    pub compare_last_persist: Option<std::time::Instant>,
    /// 文本比较的双栏视图数据。
    pub compare: Option<CompareOutput>,
    /// 文本比较是否隐藏未变更行（对齐 Tauri 的隐藏未变更）。
    pub compare_hide_unchanged: bool,
    /// 文本比较是否使用行内（统一 diff）视图；false 为并排双栏。
    pub compare_inline: bool,
    /// 文本比较行内视图是否折叠长段未变更行。
    pub compare_inline_fold: bool,
    /// 重复检测的结构化结果（结果表 / 统计 / 去重正文）。
    pub duplicates: Option<DuplicateTable>,
    /// 文件夹分析结构化报告（扫描/搜索）；文件模式或缺省为 None。
    pub folder_report: Option<FolderReport>,
    /// 文件夹分析报告当前页签：0 扩展名 / 1 分类 / 2 文本指标 / 3 最大文件。
    pub folder_tab: usize,
    /// JSON 树形视图已展开的节点路径（`$.a.b` / `$[0]`）。
    pub json_tree_expanded: std::collections::BTreeSet<String>,
    /// JSON 历史下拉是否展开。
    pub json_history_open: bool,
    /// JSON 历史清空的二次确认态。
    pub json_history_confirm: bool,
    /// JSON 文档标签重命名（下标 + 输入框）。
    pub json_rename: Option<(usize, TextEdit)>,
    /// JSON 文档标签关闭确认（下标）。
    pub json_close_confirm: Option<usize>,
    /// JSON 时间戳互转下拉是否展开。
    pub json_timestamp_open: bool,
    /// JSON 修复报告（仅显式修复后出现；用户再次输入即清空）。
    pub repair_report: Option<String>,
    /// Cron 常用表达式下拉是否展开。
    pub cron_presets_open: bool,
    /// 正则模板库下拉是否展开。
    pub regex_templates_open: bool,
    /// 图片工具批量队列（转换器 / PNG 压缩器）。
    pub batch: Vec<batch::BatchItem>,
    /// 批量任务是否运行中。
    pub batch_running: bool,
    /// 批量任务取消标志。
    pub batch_cancel: Option<Arc<AtomicBool>>,
    /// 队列代次：清空/重建后旧任务结果作废。
    pub batch_token: u64,
}

impl ToolState {
    pub fn new(id: &'static str) -> Self {
        let specs = fields::flat_fields(&fields::fields(id));
        let mut values = BTreeMap::new();
        for field in &specs {
            let default = match field.default {
                fields::FieldDefault::Bool(value) => Value::Bool(value),
                fields::FieldDefault::Text(value) => Value::String(value.to_string()),
                fields::FieldDefault::Number(value) => {
                    serde_json::Number::from_f64(value).map_or(Value::Null, Value::Number)
                }
            };
            values.insert(field.key, default);
        }
        let mut numbers = BTreeMap::new();
        let mut texts = BTreeMap::new();
        for field in &specs {
            match field.kind {
                fields::FieldKind::Number { .. } => {
                    let value = match field.default {
                        fields::FieldDefault::Number(value) => Some(value),
                        _ => None,
                    };
                    numbers.insert(field.key, NumberFieldState::new(value));
                }
                fields::FieldKind::Text { .. } | fields::FieldKind::Secret { .. } => {
                    let value = match field.default {
                        fields::FieldDefault::Text(value) => value,
                        _ => "",
                    };
                    texts.insert(field.key, TextEdit::new(value));
                }
                _ => {}
            }
        }
        Self {
            id,
            file: None,
            input: TextEdit::new(""),
            second: TextEdit::new(""),
            output: TextEdit::new(""),
            numbers,
            texts,
            output_text: String::new(),
            error: None,
            status: None,
            running: false,
            values,
            open_select: None,
            preview: Preview::None,
            document: None,
            document_bytes: 0,
            document_ext: String::new(),
            page_index: 0,
            pdf_page_png: None,
            preview_pdf_png: None,
            pdf_zoom: 1.5,
            pdf_continuous: false,
            pdf_page_images: std::collections::BTreeMap::new(),
            pdf_pending: std::collections::BTreeSet::new(),
            pdf_images_version: 0,
            pdf_generation: 0,
            pdf_page_sizes: Vec::new(),
            pdf_form_fields: Vec::new(),
            pdf_form_values: BTreeMap::new(),
            pdf_form_edits: BTreeMap::new(),
            pdf_side_tab: 0,
            pdf_overlay_kind: crate::logic::pdf_overlay::OverlayKind::Highlight,
            pdf_overlay_text: TextEdit::new(""),
            pdf_overlays: Vec::new(),
            pdf_overlay_draft: None,
            pdf_overlay_seq: 0,
            pdf_range: TextEdit::new(""),
            pdf_find: TextEdit::new(""),
            pdf_edit_status: None,
            pdf_bytes: Vec::new(),
            pdf_tabs: Vec::new(),
            active_pdf_tab: 0,
            pdf_close_confirm: None,
            office_bytes: Vec::new(),
            office_layout: None,
            office_tabs: Vec::new(),
            active_office_tab: 0,
            sheet_index: 0,
            edit_sheets: BTreeMap::new(),
            cell_edit: None,
            slide_index: 0,
            office_edit_mode: false,
            saved_text: String::new(),
            saved_mtime: None,
            markdown_tabs: Vec::new(),
            markdown_active_tab: 0,
            markdown_next_id: 1,
            markdown_close_confirm: None,
            markdown_rename: None,
            markdown_view_mode: documents::MarkdownViewMode::Split,
            markdown_rich_langs: Vec::new(),
            markdown_rich_tab: None,
            markdown_theme: documents::MarkdownTheme::Qraft,
            markdown_narrow: true,
            markdown_outline_open: true,
            markdown_outline_list_open: true,
            markdown_active_outline: None,
            markdown_loaded: false,
            markdown_find: crate::tools::editor::FindOptions::default(),
            markdown_derived: std::cell::RefCell::new(documents::MarkdownDerived::default()),
            markdown_external: std::collections::BTreeSet::new(),
            markdown_conflict: None,
            markdown_mtime_checked: None,
            markdown_close_after_save: None,
            markdown_persist_fingerprint: 0,
            markdown_last_persist: None,
            split_ratio: 0.5,
            drop_hover: false,
            progress: Arc::new(AtomicU8::new(0)),
            cancel: None,
            run_token: 0,
            send_open: false,
            docs: if fields::document_tabs(id) {
                vec![DocumentTab {
                    title: "JSON 1".to_string(),
                    ..DocumentTab::default()
                }]
            } else {
                Vec::new()
            },
            active_doc: 0,
            compare_tabs: if id == "text_compare" {
                vec![CompareTab {
                    id: 1,
                    title: "compare-1".to_string(),
                    auto_title: "compare-1".to_string(),
                    ..CompareTab::default()
                }]
            } else {
                Vec::new()
            },
            active_compare_tab: 0,
            compare_next_id: 2,
            compare_loaded: false,
            compare_persist_fingerprint: 0,
            compare_last_persist: None,
            compare: None,
            compare_hide_unchanged: false,
            compare_inline: false,
            compare_inline_fold: false,
            duplicates: None,
            folder_report: None,
            folder_tab: 0,
            json_tree_expanded: std::collections::BTreeSet::new(),
            json_history_open: false,
            json_history_confirm: false,
            json_rename: None,
            json_close_confirm: None,
            json_timestamp_open: false,
            repair_report: None,
            cron_presets_open: false,
            regex_templates_open: false,
            batch: Vec::new(),
            batch_running: false,
            batch_cancel: None,
            batch_token: 0,
        }
    }

    pub fn bool_value(&self, key: &str) -> bool {
        self.values
            .get(key)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    pub fn str_value(&self, key: &str) -> &str {
        self.values
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
    }

    pub fn set_value(&mut self, key: &'static str, value: Value) {
        self.values.insert(key, value);
        // 动态选项跟着依赖字段变化；旧取值不在新列表时退回第一项，
        // 避免方向切换后下拉显示空白（Base64 编码/解码模式表）。
        let specs = fields::flat_fields(&fields::fields(self.id));
        for field in specs {
            let fields::FieldKind::SelectDynamic(choices) = field.kind else {
                continue;
            };
            let choices = choices(self);
            let current = self.str_value(field.key);
            if choices.iter().any(|choice| choice.value == current) {
                continue;
            }
            if let Some(first) = choices.first() {
                self.values
                    .insert(field.key, Value::String(first.value.to_string()));
            }
        }
    }

    /// 清空输入与输出。
    pub fn clear(&mut self) {
        if let Some(cancel) = self.cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.run_token = self.run_token.wrapping_add(1);
        self.running = false;
        self.progress.store(0, Ordering::Relaxed);
        self.drop_hover = false;
        self.send_open = false;
        self.file = None;
        self.input = TextEdit::new("");
        self.output = TextEdit::new("");
        self.output_text.clear();
        self.error = None;
        self.status = None;
        self.preview = Preview::None;
        self.preview_pdf_png = None;
        self.compare = None;
        if self.id == "text_compare" {
            self.compare_tabs = vec![CompareTab {
                id: 1,
                title: "compare-1".to_string(),
                auto_title: "compare-1".to_string(),
                ..CompareTab::default()
            }];
            self.active_compare_tab = 0;
            self.compare_next_id = 2;
            self.compare_persist_fingerprint = 0;
            self.compare_last_persist = None;
        }
        self.duplicates = None;
        self.folder_report = None;
        self.folder_tab = 0;
        self.document = None;
        self.document_bytes = 0;
        self.document_ext.clear();
        self.page_index = 0;
        self.pdf_page_png = None;
        self.sheet_index = 0;
        self.edit_sheets.clear();
        self.cell_edit = None;
        self.slide_index = 0;
        self.office_edit_mode = false;
        self.office_bytes.clear();
        self.office_layout = None;
        self.office_tabs.clear();
        self.active_office_tab = 0;
        self.saved_text.clear();
        self.saved_mtime = None;
        for doc in &mut self.docs {
            doc.text.clear();
            doc.output.clear();
        }
        if let Some(cancel) = self.batch_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.batch.clear();
        self.batch_running = false;
        self.batch_token = self.batch_token.wrapping_add(1);
        self.pdf_page_sizes.clear();
        self.pdf_form_fields.clear();
        self.pdf_form_values.clear();
        self.pdf_form_edits.clear();
        self.pdf_overlays.clear();
        self.pdf_overlay_draft = None;
        self.pdf_overlay_seq = 0;
        self.pdf_range = TextEdit::new("");
        self.pdf_edit_status = None;
    }

    /// 取消正在执行的任务；旧代次的结果会被丢弃。
    pub fn cancel_run(&mut self) {
        if let Some(cancel) = self.cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.run_token = self.run_token.wrapping_add(1);
        self.running = false;
        self.progress.store(0, Ordering::Relaxed);
    }

    /// 把当前输入/输出写回活动 JSON 文档标签。
    pub fn stash_doc(&mut self) {
        let Some(doc) = self.docs.get_mut(self.active_doc) else {
            return;
        };
        doc.text.clone_from(&self.input.text);
        doc.output.clone_from(&self.output_text);
    }

    /// 切到指定 JSON 文档标签，先保存当前标签的快照。
    pub fn switch_doc(&mut self, index: usize) {
        if index >= self.docs.len() || index == self.active_doc {
            return;
        }
        self.stash_doc();
        self.active_doc = index;
        let (text, output) = {
            let doc = &self.docs[index];
            (doc.text.clone(), doc.output.clone())
        };
        self.input = TextEdit::new(text);
        self.output = TextEdit::new(output.clone());
        self.output_text = output;
        self.status = None;
        self.error = None;
    }

    /// 新建 JSON 文档标签。
    pub fn new_doc(&mut self) {
        self.stash_doc();
        let title = format!("JSON {}", self.docs.len() + 1);
        self.docs.push(DocumentTab {
            title,
            ..DocumentTab::default()
        });
        self.active_doc = self.docs.len() - 1;
        self.input = TextEdit::new("");
        self.output = TextEdit::new("");
        self.output_text.clear();
        self.status = None;
        self.error = None;
        self.json_rename = None;
        self.json_close_confirm = None;
    }

    /// 关闭 JSON 文档标签；至少保留一个。
    pub fn close_doc(&mut self, index: usize) {
        if self.docs.len() <= 1 || index >= self.docs.len() {
            return;
        }
        self.stash_doc();
        self.docs.remove(index);
        self.json_rename = None;
        self.json_close_confirm = None;
        if self.active_doc >= index {
            self.active_doc = self.active_doc.saturating_sub(1);
        }
        self.active_doc = self.active_doc.min(self.docs.len() - 1);
        let (text, output) = {
            let doc = &self.docs[self.active_doc];
            (doc.text.clone(), doc.output.clone())
        };
        self.input = TextEdit::new(text);
        self.output = TextEdit::new(output.clone());
        self.output_text = output;
        self.status = None;
        self.error = None;
    }

    /// 请求关闭 JSON 文档标签：空标签直接关闭；有内容时进入确认态。
    pub fn request_close_doc(&mut self, index: usize) -> bool {
        if self.docs.len() <= 1 || index >= self.docs.len() {
            return false;
        }
        let has_content = self
            .docs
            .get(index)
            .is_some_and(|doc| !doc.text.trim().is_empty() || !doc.output.trim().is_empty());
        if has_content {
            self.json_close_confirm = Some(index);
            false
        } else {
            self.close_doc(index);
            true
        }
    }

    /// 确认关闭待关闭的 JSON 文档标签。
    pub fn confirm_close_doc(&mut self) {
        if let Some(index) = self.json_close_confirm.take() {
            self.close_doc(index);
        }
    }

    /// 取消关闭 JSON 文档标签。
    pub fn cancel_close_doc(&mut self) {
        self.json_close_confirm = None;
    }

    /// 固定 / 取消固定 JSON 文档标签，返回操作后的固定态。
    pub fn toggle_doc_pin(&mut self, index: usize) -> bool {
        let Some(doc) = self.docs.get_mut(index) else {
            return false;
        };
        doc.pinned = !doc.pinned;
        doc.pinned
    }

    /// 进入 JSON 文档标签重命名态。
    pub fn start_doc_rename(&mut self, index: usize) -> bool {
        let Some(doc) = self.docs.get(index) else {
            return false;
        };
        self.json_rename = Some((index, TextEdit::new(doc.title.clone())));
        self.json_close_confirm = None;
        true
    }

    /// 确认 JSON 文档标签重命名（空标题不生效）。
    pub fn confirm_doc_rename(&mut self) {
        let Some((index, edit)) = self.json_rename.take() else {
            return;
        };
        let title = edit.text.trim();
        if !title.is_empty()
            && let Some(doc) = self.docs.get_mut(index)
        {
            doc.title = title.to_string();
        }
    }

    /// 取消 JSON 文档标签重命名。
    pub fn cancel_doc_rename(&mut self) {
        self.json_rename = None;
    }

    /// 执行前快照：把数值/文本控件的最新值并回参数表。
    pub fn snapshot_values(&self) -> BTreeMap<&'static str, Value> {
        let mut values = self.values.clone();
        for (key, number) in &self.numbers {
            if let Some(value) = number.value() {
                values.insert(key, Value::from(value));
            }
        }
        for (key, text) in &self.texts {
            values.insert(key, Value::String(text.text.clone()));
        }
        values
    }
}

/// 工具状态表，按需创建（启动不构造 46 个编辑器）。
#[derive(Default)]
pub struct ToolStore {
    states: BTreeMap<&'static str, ToolState>,
}

impl ToolStore {
    pub fn ensure(&mut self, id: &'static str) -> &mut ToolState {
        self.states.entry(id).or_insert_with(|| ToolState::new(id))
    }

    pub fn get(&self, id: &str) -> Option<&ToolState> {
        self.states.get(id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut ToolState> {
        self.states.get_mut(id)
    }
}

/// 编辑器状态栏统计。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorStats {
    pub chars: usize,
    pub line: usize,
    pub column: usize,
    pub spaces: usize,
    pub crlf: bool,
}

pub fn stats(edit: &TextEdit) -> EditorStats {
    let text = &edit.text;
    let focus = edit.focus.min(text.len());
    let before = &text[..focus];
    let line = before.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let column = before.rfind('\n').map_or_else(
        || before.chars().count(),
        |index| before[index + 1..].chars().count(),
    ) + 1;
    EditorStats {
        chars: text.chars().count(),
        line,
        column,
        spaces: 2,
        crlf: text.contains("\r\n"),
    }
}

/// 后台执行当前工具。输入/参数在调用时快照，回写时按 id 查找状态。
pub fn execute_current(app: &mut QraftApp) {
    let Some(tool_id) = app.current_tool else {
        return;
    };
    let Some(state) = app.tools.get_mut(tool_id) else {
        return;
    };
    if state.running {
        return;
    }
    if tool_id == "text_compare" {
        compare::stash_active(state);
    }
    let input = if state.second.text.is_empty() {
        state.input.text.clone()
    } else {
        format!("{}\n---\n{}", state.input.text, state.second.text)
    };
    let values = state.snapshot_values();
    let file = state.file.clone();
    let tool_id = state.id;
    let lang = app.lang;
    if let Some(doc) = state.docs.get_mut(state.active_doc) {
        doc.text.clone_from(&state.input.text);
    }
    let token = state.run_token.wrapping_add(1);
    let cancel = Arc::new(AtomicBool::new(false));
    let progress = Arc::new(AtomicU8::new(0));
    state.run_token = token;
    state.cancel = Some(Arc::clone(&cancel));
    state.progress = Arc::clone(&progress);
    state.running = true;
    state.error = None;
    state.status = None;
    let handle = app.handle.clone();

    let spawned = rune::task::spawn("qraft tool execution", move || {
        let started = Instant::now();
        let control = run::RunControl::new(Arc::clone(&cancel), Arc::clone(&progress));
        let (result, folder_report) =
            run::execute_with_report(tool_id, &input, &values, file.as_deref(), lang, &control);
        let compare = if tool_id == "text_compare" && result.is_ok() {
            run::build_compare(&input, &values)
        } else {
            None
        };
        let duplicates = if tool_id == "duplicate_detector" && result.is_ok() {
            Some(run::build_duplicates(&input, &values))
        } else {
            None
        };
        let duration_ms = started.elapsed().as_millis() as u64;
        if let Ok(outcome) = &result {
            prefs::append_history(tool_id, &input, &outcome.text, duration_ms);
        }
        if let Some(handle) = handle {
            apply_result(
                &handle,
                tool_id,
                token,
                result,
                compare,
                duplicates,
                folder_report,
            );
        }
    });
    if spawned.is_err()
        && let Some(state) = app.tools.get_mut(tool_id)
    {
        state.running = false;
        state.error = Some(
            crate::i18n::bi(app.lang, "后台线程启动失败", "failed to start worker").to_string(),
        );
    }
}

fn apply_result(
    handle: &AppHandle<QraftApp>,
    tool_id: &'static str,
    token: u64,
    result: Result<Outcome, String>,
    compare: Option<CompareOutput>,
    duplicates: Option<DuplicateTable>,
    folder_report: Option<FolderReport>,
) {
    handle.update(move |app, tx| {
        let Some(state) = app.tools.get_mut(tool_id) else {
            return;
        };
        if state.run_token != token {
            return;
        }
        state.running = false;
        state.cancel = None;
        state.progress.store(0, Ordering::Relaxed);
        let folder_preview = folder_report.as_ref().and_then(|report| {
            let file = (report.mode == "file")
                .then_some(report.file.as_ref())
                .flatten()?;
            (!file.preview.is_empty()).then(|| file.preview.join("\n"))
        });
        match result {
            Ok(outcome) => {
                state.output_text.clone_from(&outcome.text);
                state.output = TextEdit::new(outcome.text);
                state.status = outcome.status;
                state.preview = outcome.preview;
                state.preview_pdf_png = match &state.preview {
                    Preview::File { bytes, name, .. }
                        if name.to_ascii_lowercase().ends_with(".pdf") =>
                    {
                        crate::tools::documents::render_pdf_preview(bytes)
                    }
                    _ => None,
                };
                state.compare = compare;
                state.duplicates = duplicates;
                state.folder_report = folder_report;
                if let Some(preview) = folder_preview {
                    state.texts.insert("folder_preview", TextEdit::new(preview));
                } else if tool_id == "folder_analyzer" {
                    state.texts.remove("folder_preview");
                }
                state.error = None;
                if tool_id == "json_formatter" && !state.input.text.trim().is_empty() {
                    app.prefs.push_json_history(&state.input.text);
                    app.prefs.save();
                }
            }
            Err(error) if error == run::CANCELLED => {
                state.status = None;
                state.error = None;
            }
            Err(error) => {
                state.error = Some(error);
                state.status = None;
                state.compare = None;
                state.duplicates = None;
                state.folder_report = None;
            }
        }
        if let Some(doc) = state.docs.get_mut(state.active_doc) {
            doc.output.clone_from(&state.output_text);
            doc.text.clone_from(&state.input.text);
        }
        tx.instant();
    });
}

/// 取消当前工具的后台执行。
pub fn cancel_current(app: &mut QraftApp) {
    let Some(tool_id) = app.current_tool else {
        return;
    };
    if let Some(state) = app.tools.get_mut(tool_id) {
        state.cancel_run();
    }
}

/// 复制当前工具输出。
pub fn copy_output(app: &mut QraftApp, tx: &mut Tx) {
    let Some(tool_id) = app.current_tool else {
        return;
    };
    let Some(state) = app.tools.get(tool_id) else {
        return;
    };
    if state.output_text.is_empty() {
        return;
    }
    let label = crate::i18n::bi(app.lang, "输出", "output").to_string();
    let text = state.output_text.clone();
    app.copy_with_toast(tx, &text, label);
}

/// 按当前去重策略把结果写回输入并重新计算结果表。
pub fn apply_duplicate_dedupe(app: &mut QraftApp) {
    let Some(state) = app.tools.get("duplicate_detector") else {
        return;
    };
    let Some(table) = state.duplicates.as_ref() else {
        return;
    };
    let deduped = table.deduped.clone();
    if deduped == state.input.text {
        app.notify_info(
            crate::i18n::bi(app.lang, "没有重复项", "Already unique").to_string(),
            crate::i18n::bi(app.lang, "内容未发生变化", "Nothing changed").to_string(),
        );
        return;
    }
    if let Some(state) = app.tools.get_mut("duplicate_detector") {
        state.input = TextEdit::new(deduped);
    }
    app.notify(
        crate::i18n::bi(app.lang, "已去重", "Duplicates removed").to_string(),
        crate::i18n::bi(app.lang, "结果已写回输入", "Result written to input").to_string(),
    );
    execute_current(app);
}

/// 清空当前工具。
pub fn clear_current(app: &mut QraftApp) {
    let Some(tool_id) = app.current_tool else {
        return;
    };
    if tool_id == "markdown_editor" {
        crate::tools::documents::clear_markdown_active(app);
        return;
    }
    if let Some(state) = app.tools.get_mut(tool_id) {
        state.clear();
    }
}

/// JSON 转义：输入不变，结果写入输出（与 Tauri「转义」同语义）。
pub fn json_escape_current(app: &mut QraftApp) {
    let lang = app.lang;
    let state = app.tool_state("json_formatter");
    let input = state.input.text.clone();
    if input.trim().is_empty() {
        return;
    }
    state.output_text = run::json_escape(&input);
    state.output = TextEdit::new(state.output_text.clone());
    state.status = Some(crate::i18n::bi(lang, "已转义", "Escaped").to_string());
    state.error = None;
    sync_json_doc(state);
}

/// 显式「修复 JSON」：只做语法确定的变换，修不动时如实报告。
///
/// 与 Tauri `handleRepair` / GPUI `repair` 同语义：非 JSON 输入不修；修复
/// 成功后写回输入并重新格式化（既有防抖/执行流程接管）；写到报告的只有
/// 「已修复 N 处」，合法 JSON 不产生报告。
pub fn json_repair_current(app: &mut QraftApp) {
    let lang = app.lang;
    let text = app.tool_state("json_formatter").input.text.clone();
    if text.trim().is_empty() {
        return;
    }
    let (write_back, report) = repair_json_text(lang, &text);
    let changed = write_back.is_some();
    {
        let state = app.tool_state("json_formatter");
        state.repair_report = report;
        if let Some(text) = write_back {
            state.input = TextEdit::new(text);
        }
    }
    // 只有写回才重新格式化；修不动 / 非 JSON 时输入没变，不追加历史。
    if changed {
        execute_current(app);
    }
}

/// 「修复 JSON」的纯逻辑：返回（写回文本，报告文案）。
///
/// 写回文本仅当修复成功且内容有变化时存在；报告在非 JSON 输入、修不动或
/// 有动作时存在。与 Tauri 的 `isJsonLike` 判定、`repair_applied` /
/// `repair_failed` / `repair_not_json` 文案一一对应。
fn repair_json_text(lang: crate::i18n::Lang, text: &str) -> (Option<String>, Option<String>) {
    if !crate::logic::json_ops::is_json_like(text) {
        return (
            None,
            Some(
                crate::i18n::bi(
                    lang,
                    "当前输入已识别为其他格式，无需修复 JSON",
                    "Input detected as another format, no JSON repair needed",
                )
                .to_string(),
            ),
        );
    }
    let result = crate::logic::json_repair::repair_json(text);
    if !result.fixed {
        return (
            None,
            Some(
                crate::i18n::bi(
                    lang,
                    "未能修复：错误原因不明确，请参照错误位置手动处理",
                    "Not repaired: the error is ambiguous, please fix it manually",
                )
                .to_string(),
            ),
        );
    }
    let write_back = (result.text != text).then(|| result.text.clone());
    let count: usize = result.actions.iter().map(|action| action.count).sum();
    let report = (count > 0).then(|| {
        format!(
            "{} {count} {}",
            crate::i18n::bi(lang, "已修复", "Repaired"),
            crate::i18n::bi(lang, "处并写回输入", "issue(s), written back to input")
        )
    });
    (write_back, report)
}

/// JSON 去转义：输入不变，结果写入输出；失败时输出错误（与 Tauri 同语义）。
pub fn json_unescape_current(app: &mut QraftApp) {
    let lang = app.lang;
    let state = app.tool_state("json_formatter");
    let input = state.input.text.clone();
    if input.trim().is_empty() {
        return;
    }
    match run::json_unescape(&input) {
        Ok(text) => {
            state.output_text = text;
            state.output = TextEdit::new(state.output_text.clone());
            state.status = Some(crate::i18n::bi(lang, "已去除转义", "Unescaped").to_string());
            state.error = None;
        }
        Err(error) => {
            state.output_text.clear();
            state.output = TextEdit::new(String::new());
            state.status = None;
            state.error = Some(format!(
                "{}: {error}",
                crate::i18n::bi(lang, "去除转义失败", "Unescape failed")
            ));
        }
    }
    sync_json_doc(state);
}

/// 展开字符串叶子里的 JSON：写回输入并重新格式化（与 Tauri 同语义）。
pub fn json_expand_current(app: &mut QraftApp) {
    let lang = app.lang;
    let input = app.tool_state("json_formatter").input.text.clone();
    if input.trim().is_empty() {
        return;
    }
    match run::json_expand_nested(&input) {
        Ok((text, count)) if count > 0 => {
            app.tool_state("json_formatter").input = TextEdit::new(text);
            execute_current(app);
            app.notify_info(
                crate::i18n::bi(lang, "已展开嵌套", "Nested JSON expanded").to_string(),
                format!("{count} {}", crate::i18n::bi(lang, "处", "fields")),
            );
        }
        Ok(_) => app.notify_info(
            crate::i18n::bi(lang, "没有可展开的嵌套 JSON", "No nested JSON found").to_string(),
            String::new(),
        ),
        Err(error) => app.notify_error(
            crate::i18n::bi(lang, "展开失败", "Expand failed").to_string(),
            error,
        ),
    }
}

/// 时间戳 ↔ 日期批量互转：写回输入并重新格式化（与 Tauri 同语义）。
pub fn json_timestamps_current(app: &mut QraftApp, to_date: bool) {
    let lang = app.lang;
    let input = {
        let state = app.tool_state("json_formatter");
        state.json_timestamp_open = false;
        state.input.text.clone()
    };
    if input.trim().is_empty() {
        return;
    }
    match run::json_convert_timestamps(&input, to_date) {
        Ok((text, count)) if count > 0 => {
            app.tool_state("json_formatter").input = TextEdit::new(text);
            execute_current(app);
            app.notify_info(
                crate::i18n::bi(lang, "已转换时间戳", "Timestamps converted").to_string(),
                format!("{count} {}", crate::i18n::bi(lang, "处", "fields")),
            );
        }
        Ok(_) => app.notify_info(
            crate::i18n::bi(lang, "没有可转换的时间戳", "No timestamps found").to_string(),
            String::new(),
        ),
        Err(error) => app.notify_error(
            crate::i18n::bi(lang, "转换失败", "Conversion failed").to_string(),
            error,
        ),
    }
}

/// 把当前输出同步到活跃的 JSON 文档标签，切换标签后仍保留快捷动作结果。
fn sync_json_doc(state: &mut ToolState) {
    if let Some(doc) = state.docs.get_mut(state.active_doc) {
        doc.output.clone_from(&state.output_text);
    }
}

/// 进程内共享的 tokio 运行时（qraft-core 的 async 工具执行）。
#[allow(clippy::expect_used)] // 运行时构建失败属于进程级不可恢复错误
pub fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("qraft-rune: tokio runtime")
    })
}

impl QraftApp {
    /// 输入编辑器（视图的 `on_edit` 闭包用）。
    pub fn tool_input_mut(&mut self, id: &'static str) -> &mut TextEdit {
        &mut self.tools.ensure(id).input
    }

    /// 第二个输入编辑器。
    pub fn tool_second_mut(&mut self, id: &'static str) -> &mut TextEdit {
        &mut self.tools.ensure(id).second
    }

    /// 输出编辑器（只读，仍需模型处理光标）。
    pub fn tool_output_mut(&mut self, id: &'static str) -> &mut TextEdit {
        &mut self.tools.ensure(id).output
    }

    /// 配置栏文本/密钥字段。
    pub fn tool_text_mut(&mut self, id: &'static str, key: &'static str) -> &mut TextEdit {
        let state = self.tools.ensure(id);
        state.texts.entry(key).or_insert_with(|| TextEdit::new(""))
    }
}
