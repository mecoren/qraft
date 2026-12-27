//! 文本比较工作区（GPUI 视图）：多文档 Tab + 双编辑栏 + 对齐差异列表 + 导航 / 块拷贝 / 补丁导出。
//!
//! 行为对齐 Tauri 版（`TextCompare.tsx` / `textCompareStore.ts` /
//! `components/text-diff/{TextDiffView,diff-utils}.ts`）：
//! - 双栏输入使用 `EditorState`（行号 + 软换行），差异以行级 Fill 装饰画在
//!   编辑区内，配对修改行再叠加词级深色区间；两侧垂直滚动按主动滚动侧同步；
//! - 文档工作区持久化到 `config.json` 的 `tool_prefs.text_compare_docs_v1`，
//!   比较选项独立存 `tool_prefs.text_compare_options_v1`；hydrate 完成前不写盘，
//!   每侧落盘前截断到 20 万字符；
//! - 标题取原始侧首个非空行（超过 3 字符才采用，长于 32 字符截断加省略号），
//!   自动命名 Tab 在文件装入时改用文件名；
//! - 差异语义：忽略空白仅裁行尾空白、忽略大小写整行小写化、忽略换行符把
//!   CRLF 归一为 LF；输入变化后 300ms 防抖自动比较；
//! - 只看差异按差异行前后各保留上下文行（并保留文件头尾），导航按差异块
//!   环形跳转并滚动 / 高亮当前块；
//! - 块拷贝语义移植 `applyDiffBlockCopy`：整段替换对侧区间，纯增 / 纯删在
//!   对侧锚点插入；
//! - 导出补丁经系统「另存为」对话框落盘 `.patch`，取消则不做任何事。
//!
//! 差异只在文档 / 选项变化后计算，不在每帧渲染里跑；任一侧输入超过 2MB 时
//! 跳过计算并显示降级横幅，避免大文本把 UI 卡死。

// gpui 事件处理器统一使用 `&mut Context` 签名（与仓库现有工具一致），
// 即便个别分支只读；视图分支用 `if let/else` 表达错误/正常两态更直观。
#![allow(
    clippy::needless_pass_by_ref_mut,
    clippy::option_if_let_else,
    clippy::needless_pass_by_value, // GPUI 事件处理器按值接收路径 / 实体参数
    clippy::used_underscore_binding, // `_persist_task` 等字段在重置时读取以释放任务
    clippy::too_many_lines,
    clippy::similar_names
)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{InputEvent, TabSize};
use gpui::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui::component::{ActiveTheme, Icon, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext as _, ClickEvent, Context, Entity, Hsla,
    InteractiveElement, IntoElement, MouseButton, ParentElement, ScrollHandle, ScrollStrategy,
    SharedString, StatefulInteractiveElement, Styled, Subscription, Task, UniformListScrollHandle,
    WeakEntity, Window, div, px, transparent_black, uniform_list,
};
use qraft_runtime::media::text_encoding::{decode_text, detect_encoding};
use qraft_runtime::store::config::{ConfigStore as _, JsonConfigStore};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use qraft_editor_gpui::{
    CodeEditor, CodeEditorState, CodeEditorState as EditorState, RangeDecoration, RangeDecorationCollection,
    RangeDecorationStyle,
};
use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;
use crate::ui::tools::diff::{
    BlockSide, DiffBlock, DiffOptions, DiffRow, DiffStats, RowKind, RowPalette,
    apply_diff_block_copy, compute_diff_with_names, first_row_of_block, render_row_highlighted,
    row_in_block, step_block_index, visible_row_indices,
};

/// 单侧输入超过该字节数时跳过差异计算（只保留降级提示，避免 UI 冻结）。
const MAX_INPUT_BYTES: usize = 2 * 1024 * 1024;
/// 装入文件的大小上限（超过后拒绝读取，避免超长文本撑爆编辑器）。
const MAX_FILE_BYTES: usize = 10 * 1024 * 1024;
/// 单侧落盘字符上限（编辑中内容不受影响，仅持久化时裁剪）。
const MAX_PERSIST_SIDE_CHARS: usize = 200_000;
/// 文档工作区在 `config.json` 中的槽位（与 Tauri 共槽）。
const DOCS_CONFIG_KEY: &str = "tool_prefs.text_compare_docs_v1";
/// 比较选项在 `config.json` 中的槽位（与 Tauri 共槽）。
const OPTIONS_CONFIG_KEY: &str = "tool_prefs.text_compare_options_v1";
/// 输入变化后自动比较的防抖窗口。
const DIFF_DEBOUNCE_MS: u64 = 300;
/// 文档 / 选项写盘防抖窗口。
const PERSIST_DEBOUNCE_MS: u64 = 300;
/// 未命名 Tab 标题的最大显示长度（超出截断加省略号）。
const TITLE_MAX: usize = 32;
/// 内容派生标题的门槛：首个非空行需超过 3 个字符才采用。
const TITLE_MIN_CHARS: usize = 3;
/// 「只看差异」在差异行前后保留的上下文行数。
const HIDE_UNCHANGED_CONTEXT: usize = 3;
/// 展开差异列表时占用的固定高度（编辑器保持剩余满高）。
const DIFF_LIST_HEIGHT: f32 = 240.;

/// 文本比较两侧装饰集合的字节区间（左 / 右）；仅无头测试使用。
#[cfg(test)]
pub(super) type DecorationRanges = (
    Vec<std::ops::Range<usize>>,
    Vec<std::ops::Range<usize>>,
);

/// 文档编辑器在持久化 / 恢复之间传递的种子（不含运行时 Entity）。
struct DocSeed {
    id: String,
    title: String,
    auto_title: Option<String>,
    pinned: bool,
    original: String,
    modified: String,
    original_file_name: Option<String>,
    modified_file_name: Option<String>,
}

impl From<PersistedDoc> for DocSeed {
    fn from(doc: PersistedDoc) -> Self {
        Self {
            id: doc.id,
            title: doc.title,
            auto_title: doc.auto_title,
            pinned: doc.pinned,
            original: doc.original,
            modified: doc.modified,
            original_file_name: doc.original_file_name,
            modified_file_name: doc.modified_file_name,
        }
    }
}

/// 单个对比文档（Tab）：两侧各自持有独立的 `EditorState`，切换 Tab 不丢编辑状态。
struct CompareDoc {
    id: String,
    title: String,
    /// 自动命名的原始标题（`compare-N`）；手动重命名后清除，内容变化不再派生标题。
    auto_title: Option<String>,
    pinned: bool,
    original: Entity<EditorState>,
    modified: Entity<EditorState>,
    /// 行级 / 词级差异装饰；随 diff 重算更新，随文档生命周期释放。
    original_decorations: Option<RangeDecorationCollection>,
    modified_decorations: Option<RangeDecorationCollection>,
    original_file_name: Option<String>,
    modified_file_name: Option<String>,
    /// 两侧文本变化订阅（随文档生命周期释放）。
    _subs: Vec<Subscription>,
}

impl CompareDoc {
    fn is_auto_named(&self) -> bool {
        self.auto_title.is_some() || compare_number(&self.title).is_some()
    }

    fn original_text(&self, cx: &App) -> String {
        self.original.read(cx).value().to_string()
    }

    fn modified_text(&self, cx: &App) -> String {
        self.modified.read(cx).value().to_string()
    }
}

/// 文档持久化载荷（与 Tauri `CompareDoc` 的 JSON 键名严格一致）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedDoc {
    #[serde(default)]
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    auto_title: Option<String>,
    #[serde(default)]
    pinned: bool,
    #[serde(default)]
    original: String,
    #[serde(default)]
    modified: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    original_file_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    modified_file_name: Option<String>,
}

/// 文档工作区整体载荷。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedDocs {
    #[serde(default)]
    docs: Vec<PersistedDoc>,
    #[serde(default)]
    active_doc_id: Option<String>,
}

/// 比较选项载荷（缺字段逐项回退默认，天然前向兼容）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedOptions {
    #[serde(default = "default_true")]
    ignore_whitespace: bool,
    #[serde(default)]
    ignore_case: bool,
    #[serde(default)]
    ignore_eol: bool,
}

impl Default for PersistedOptions {
    fn default() -> Self {
        Self {
            ignore_whitespace: true,
            ignore_case: false,
            ignore_eol: false,
        }
    }
}

impl From<DiffOptions> for PersistedOptions {
    fn from(options: DiffOptions) -> Self {
        Self {
            ignore_whitespace: options.ignore_whitespace,
            ignore_case: options.ignore_case,
            ignore_eol: options.ignore_eol,
        }
    }
}

impl From<PersistedOptions> for DiffOptions {
    fn from(options: PersistedOptions) -> Self {
        Self {
            ignore_whitespace: options.ignore_whitespace,
            ignore_case: options.ignore_case,
            ignore_eol: options.ignore_eol,
        }
    }
}

/// serde 缺省布尔值：缺键时保持「忽略空白」开启（与 Tauri 默认一致）。
const fn default_true() -> bool {
    true
}

/// 文本比较视图。
#[allow(clippy::struct_excessive_bools)] // 就绪 / 用户操作 / 选项操作 / 已比较 / 降级 / 只看差异彼此独立
/// 主区视图模式：并排双编辑器 / 单栏行内差异。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CompareViewMode {
    SideBySide,
    Inline,
}

/// 行内模式的一行：两侧行号 + 前缀 + 文本。
#[derive(Clone, Debug)]
struct InlineLine {
    left_no: Option<usize>,
    right_no: Option<usize>,
    prefix: char,
    text: String,
    kind: RowKind,
    /// > 0 时本行是折叠占位行，值为被折叠的未变更行数。
    folded: usize,
}

#[allow(clippy::struct_excessive_bools)] // 文档 / 选项 / 视图状态各自独立
pub struct TextCompareView {
    lang: Lang,
    docs: Vec<CompareDoc>,
    active: Option<String>,
    next_id: u64,
    options: DiffOptions,
    /// hydrate 是否完成；false 时禁止任何写盘，避免默认空态覆盖已存数据。
    ready: bool,
    /// hydrate 完成前用户是否操作过文档。
    user_touched: bool,
    /// hydrate 完成前用户是否改过比较选项。
    options_touched: bool,
    rows: Arc<Vec<DiffRow>>,
    blocks: Arc<Vec<DiffBlock>>,
    stats: DiffStats,
    similarity: f32,
    patch: String,
    compared: bool,
    truncated: bool,
    hide_unchanged: bool,
    /// 底部对齐差异列表是否展开；默认收起，主区保持 Tauri 同款满高双编辑器。
    diff_list_open: bool,
    /// 主区视图模式（并排 / 行内）。
    view_mode: CompareViewMode,
    /// 并排模式滚动同步开关（行内模式无意义）。
    sync_scroll: bool,
    visible_rows: Arc<Vec<usize>>,
    /// 行内模式折叠长段未变更区域（只保留上下文）。
    inline_fold: bool,
    inline_lines: Arc<Vec<InlineLine>>,
    inline_scroll: UniformListScrollHandle,
    /// 当前导航差异块（0 基）；None 表示尚未定位。
    current_block: Option<usize>,
    list_scroll: UniformListScrollHandle,
    tab_scroll: ScrollHandle,
    /// 待确认关闭的文档 id。
    close_target: Option<String>,
    /// 待重命名的文档 id。
    rename_target: Option<String>,
    rename_input: Option<Entity<CodeEditorState>>,
    _rename_sub: Option<Subscription>,
    notice: Option<String>,
    /// 两侧输入变化后的防抖任务；新输入到来时替换旧任务。
    debounce_task: Option<Task<()>>,
    _hydrate_task: Option<Task<()>>,
    _persist_task: Option<Task<()>>,
    _options_task: Option<Task<()>>,
    /// 双编辑器垂直滚动同步：记录上一拍两侧偏移，只跟随主动滚动的一侧。
    last_scroll: (f64, f64),
    _scroll_sync_task: Option<Task<()>>,
    /// 防抖到期后回写视图需要窗口句柄。
    window_handle: AnyWindowHandle,
}

impl TextCompareView {
    /// 切换语言后更新视角缓存语言与两侧占位文案，保留文档内容与差异结果。
    pub fn relocalize(
        &mut self,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.lang = lang;
        let original = i18n::t(lang, "tools.text_compare.placeholder_original");
        let modified = i18n::t(lang, "tools.text_compare.placeholder_modified");
        for doc in &self.docs {
            doc.original.update(cx, |state, cx| {
                state.set_placeholder(original, window, cx);
            });
            doc.modified.update(cx, |state, cx| {
                state.set_placeholder(modified, window, cx);
            });
        }
        cx.notify();
    }

    /// 构造比较工作区：先建一个空文档保证首帧可用，再异步还原持久化数据。
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let window_handle = window.window_handle();
        let mut view = Self {
            lang,
            docs: Vec::new(),
            active: None,
            next_id: 1,
            options: PersistedOptions::default().into(),
            ready: false,
            user_touched: false,
            options_touched: false,
            rows: Arc::new(Vec::new()),
            blocks: Arc::new(Vec::new()),
            stats: DiffStats::default(),
            similarity: 1.0,
            patch: String::new(),
            compared: false,
            truncated: false,
            hide_unchanged: false,
            diff_list_open: false,
            view_mode: CompareViewMode::SideBySide,
            sync_scroll: true,
            visible_rows: Arc::new(Vec::new()),
            inline_fold: false,
            inline_lines: Arc::new(Vec::new()),
            inline_scroll: UniformListScrollHandle::new(),
            current_block: None,
            list_scroll: UniformListScrollHandle::new(),
            tab_scroll: ScrollHandle::new(),
            close_target: None,
            rename_target: None,
            rename_input: None,
            _rename_sub: None,
            notice: None,
            debounce_task: None,
            _hydrate_task: None,
            _persist_task: None,
            _options_task: None,
            last_scroll: (0., 0.),
            _scroll_sync_task: None,
            window_handle,
        };
        view.add_doc(false, window, cx);
        view.spawn_hydrate(window, cx);
        view.start_scroll_sync(window, cx);
        view
    }

    /// 启动并排视图的滚动同步轮询。
    ///
    /// 只在工具可见、并排视图且开启同步时运行；切走或切回行内视图时由
    /// `set_active` / `toggle_view_mode` 取消任务，避免缓存视图在后台每
    /// 120ms 唤醒前台一次。
    fn start_scroll_sync(&mut self, window: &Window, cx: &Context<ToolView>) {
        if self._scroll_sync_task.is_some() {
            return;
        }
        self._scroll_sync_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            loop {
                async_cx
                    .background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                let alive = this
                    .update_in(async_cx, |this, _window, cx| {
                        if let Some(view) = this.text_compare_mut() {
                            view.sync_scroll_once(cx);
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        }));
    }

    /// 当前工具切走 / 切回：切走时停止滚动同步轮询，切回时按需恢复。
    pub fn set_active(&mut self, active: bool, window: &Window, cx: &Context<ToolView>) {
        if active && self.sync_scroll && self.view_mode == CompareViewMode::SideBySide {
            self.start_scroll_sync(window, cx);
        } else if !active {
            self._scroll_sync_task = None;
        }
    }

    /// 新建空白文档并激活；`touched` 区分初始占位文档与用户主动新建。
    fn add_doc(&mut self, touched: bool, window: &mut Window, cx: &mut Context<ToolView>) {
        let number = next_auto_number(self.docs.iter().flat_map(|doc| {
            [Some(doc.title.as_str()), doc.auto_title.as_deref()]
                .into_iter()
                .flatten()
        }));
        let id = format!("cmp-{}", self.next_id);
        self.next_id += 1;
        let auto_title = format!("compare-{number}");
        let seed = DocSeed {
            id: id.clone(),
            title: auto_title.clone(),
            auto_title: Some(auto_title),
            pinned: false,
            original: String::new(),
            modified: String::new(),
            original_file_name: None,
            modified_file_name: None,
        };
        self.docs.push(build_doc(seed, self.lang, window, cx));
        self.active = Some(id);
        self.current_block = None;
        if touched {
            self.user_touched = true;
            self.run_active(cx);
            self.schedule_persist(cx);
        }
    }

    fn active_doc(&self) -> Option<&CompareDoc> {
        let id = self.active.as_deref()?;
        self.docs.iter().find(|doc| doc.id.as_str() == id)
    }

    fn doc_index(&self, id: &str) -> Option<usize> {
        self.docs.iter().position(|doc| doc.id.as_str() == id)
    }

    /// 按实体 id 反查所属文档（输入订阅回调只拿得到实体本身）。
    fn doc_id_for_editor(&self, entity: &Entity<EditorState>) -> Option<String> {
        self.docs
            .iter()
            .find(|doc| doc.original == *entity || doc.modified == *entity)
            .map(|doc| doc.id.clone())
    }

    /// Tab 栏展示顺序：固定文档稳定排在前，其余保持文档数组顺序。
    fn sorted_indices(&self) -> Vec<usize> {
        let mut indices: Vec<usize> = (0..self.docs.len()).collect();
        indices.sort_by_key(|&index| !self.docs[index].pinned);
        indices
    }

    fn display_index(&self, id: &str) -> Option<usize> {
        self.sorted_indices()
            .iter()
            .position(|&index| self.docs[index].id.as_str() == id)
    }

    /// 激活 Tab 滚入横向视野（对齐编辑器 Tab 栏行为）。
    fn scroll_active_tab(&self) {
        let Some(id) = self.active.as_deref() else {
            return;
        };
        if let Some(index) = self.display_index(id) {
            self.tab_scroll.scroll_to_item(index);
        }
    }

    /// 输入订阅回调：原始侧变化参与自动标题派生，随后防抖比较与持久化。
    fn on_editor_edit(&mut self, id: &str, side: BlockSide, cx: &mut Context<ToolView>) {
        let Some(index) = self.doc_index(id) else {
            return;
        };
        if side == BlockSide::Original && self.docs[index].is_auto_named() {
            let text = self.docs[index].original_text(cx);
            let fallback = self.docs[index]
                .auto_title
                .clone()
                .unwrap_or_else(|| self.docs[index].title.clone());
            self.docs[index].title = derive_title_from_content(&text).unwrap_or(fallback);
        }
        self.user_touched = true;
        self.notice = None;
        if self.active.as_deref() == Some(id) {
            self.schedule_diff(cx);
        }
        self.schedule_persist(cx);
        cx.notify();
    }

    /// 输入变化后 300ms 自动重算差异（对齐 Tauri 的防抖自动比较）。
    fn schedule_diff(&mut self, cx: &Context<ToolView>) {
        self.debounce_task.take();
        let window_handle = self.window_handle;
        self.debounce_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(DIFF_DEBOUNCE_MS))
                .await;
            let _ = window_handle.update(cx, |_, _window, cx| {
                let _ = this.update(cx, |this: &mut ToolView, cx| {
                    if let Some(view) = this.text_compare_mut() {
                        view.run_active(cx);
                    }
                });
            });
        }));
    }

    /// 跨工具 handoff：把发来的文本写入当前文档的指定侧（0 修改后 / 1 修改前）。
    pub fn set_handoff_document(
        &mut self,
        text: String,
        side: u8,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(active) = self.active.clone() else {
            return;
        };
        let Some(doc) = self.docs.iter_mut().find(|doc| doc.id == active) else {
            return;
        };
        let editor = if side == 1 {
            &doc.original
        } else {
            &doc.modified
        };
        editor.update(cx, |state, cx| state.set_value(text, window, cx));
        self.user_touched = true;
        self.schedule_diff(cx);
        self.schedule_persist(cx);
        cx.notify();
    }

    /// 对当前文档执行一次完整比较（对齐行、统计、相似度、补丁、块列表）。
    pub fn run_active(&mut self, cx: &mut Context<ToolView>) {
        let Some(id) = self.active.clone() else {
            self.reset_diff();
            cx.notify();
            return;
        };
        let Some(index) = self.doc_index(&id) else {
            self.reset_diff();
            cx.notify();
            return;
        };

        let (old, new, original_name, modified_name) = {
            let doc = &self.docs[index];
            (
                doc.original_text(cx),
                doc.modified_text(cx),
                doc.original_file_name
                    .clone()
                    .unwrap_or_else(|| "original".to_string()),
                doc.modified_file_name
                    .clone()
                    .unwrap_or_else(|| "modified".to_string()),
            )
        };

        if old.is_empty() && new.is_empty() {
            self.reset_diff();
            self.apply_decorations(index, cx);
            cx.notify();
            return;
        }
        self.compared = true;

        if old.len() > MAX_INPUT_BYTES || new.len() > MAX_INPUT_BYTES {
            self.truncated = true;
            self.rows = Arc::new(Vec::new());
            self.blocks = Arc::new(Vec::new());
            self.visible_rows = Arc::new(Vec::new());
            self.inline_lines = Arc::new(Vec::new());
            self.stats = DiffStats::default();
            self.similarity = 0.0;
            self.patch.clear();
            self.current_block = None;
            self.apply_decorations(index, cx);
            cx.notify();
            return;
        }

        let result = compute_diff_with_names(
            &old,
            &new,
            self.options,
            &original_name,
            &modified_name,
        );
        self.truncated = false;
        self.rows = Arc::new(result.rows);
        self.blocks = Arc::new(result.blocks);
        self.stats = result.stats;
        self.similarity = result.similarity;
        self.patch = result.patch;
        self.current_block = self
            .current_block
            .filter(|index| *index < self.blocks.len())
            .or(if self.blocks.is_empty() {
                None
            } else {
                Some(0)
            });
        self.rebuild_visible_rows();
        self.apply_decorations(index, cx);
        cx.notify();
    }

    /// 同步一次双编辑器垂直滚动：只跟随本拍发生滚动的一侧。
    fn sync_scroll_once(&mut self, cx: &mut Context<ToolView>) {
        if !self.sync_scroll || self.view_mode != CompareViewMode::SideBySide {
            self.last_scroll = (0., 0.);
            return;
        }
        if !self.compared || self.truncated {
            self.last_scroll = (0., 0.);
            return;
        }
        let Some((left_editor, right_editor)) = self
            .active_doc()
            .map(|doc| (doc.original.clone(), doc.modified.clone()))
        else {
            self.last_scroll = (0., 0.);
            return;
        };
        let left = left_editor.read(cx).scroll_y_f64();
        let right = right_editor.read(cx).scroll_y_f64();
        match scroll_sync_plan(left, right, self.last_scroll.0, self.last_scroll.1) {
            ScrollSync::None => self.last_scroll = (left, right),
            ScrollSync::SyncRight(y) => {
                right_editor.update(cx, |state, cx| state.set_scroll_y_f64(y, cx));
                self.last_scroll = (y, y);
            }
            ScrollSync::SyncLeft(y) => {
                left_editor.update(cx, |state, cx| state.set_scroll_y_f64(y, cx));
                self.last_scroll = (y, y);
            }
        }
    }

    /// 把当前 diff 的行级 / 词级区间写入两侧编辑器装饰集合。
    fn apply_decorations(&mut self, index: usize, cx: &mut Context<ToolView>) {
        let rows = self.rows.clone();
        let Some((
            original_text,
            modified_text,
            original_editor,
            modified_editor,
            original_collection,
            modified_collection,
        )) = self.docs.get(index).map(|doc| {
            (
                doc.original_text(cx),
                doc.modified_text(cx),
                doc.original.clone(),
                doc.modified.clone(),
                doc.original_decorations.clone(),
                doc.modified_decorations.clone(),
            )
        })
        else {
            return;
        };
        let (danger, success) = {
            let theme = cx.theme();
            (theme.danger, theme.success)
        };
        let original_decorations =
            diff_decorations(&original_text, &rows, BlockSide::Original, danger, success);
        let modified_decorations =
            diff_decorations(&modified_text, &rows, BlockSide::Modified, danger, success);

        let original_collection = original_collection.unwrap_or_else(|| {
            let collection = original_editor.update(cx, |state, cx| {
                state.create_range_decorations_collection(Vec::new(), cx)
            });
            if let Some(doc) = self.docs.get_mut(index) {
                doc.original_decorations = Some(collection.clone());
            }
            collection
        });
        original_collection.set(original_decorations, cx);

        let modified_collection = modified_collection.unwrap_or_else(|| {
            let collection = modified_editor.update(cx, |state, cx| {
                state.create_range_decorations_collection(Vec::new(), cx)
            });
            if let Some(doc) = self.docs.get_mut(index) {
                doc.modified_decorations = Some(collection.clone());
            }
            collection
        });
        modified_collection.set(modified_decorations, cx);
    }

    fn reset_diff(&mut self) {
        self.compared = false;
        self.truncated = false;
        self.rows = Arc::new(Vec::new());
        self.blocks = Arc::new(Vec::new());
        self.visible_rows = Arc::new(Vec::new());
        self.stats = DiffStats::default();
        self.similarity = 1.0;
        self.patch.clear();
        self.current_block = None;
        self.inline_lines = Arc::new(Vec::new());
    }

    fn rebuild_visible_rows(&mut self) {
        self.visible_rows = Arc::new(if self.hide_unchanged {
            visible_row_indices(self.rows.as_slice(), HIDE_UNCHANGED_CONTEXT)
        } else {
            (0..self.rows.len()).collect()
        });
        self.rebuild_inline_lines();
    }

    /// 由对齐差异行生成单栏行内视图（隐藏未变更行时跟随可见行窗口）；
    /// 开启「折叠未变更区域」时把长 Equal 段收敛为上下文 + 占位行。
    fn rebuild_inline_lines(&mut self) {
        let lines = build_inline_lines(self.rows.as_slice(), self.visible_rows.as_slice());
        self.inline_lines = Arc::new(if self.inline_fold {
            fold_inline_lines(&lines, INLINE_FOLD_CONTEXT)
        } else {
            lines
        });
    }

    fn toggle_inline_fold(&mut self, cx: &mut Context<ToolView>) {
        self.inline_fold = !self.inline_fold;
        self.rebuild_inline_lines();
        cx.notify();
    }


    /// 切换并排 / 行内视图。
    fn toggle_view_mode(&mut self, window: &Window, cx: &mut Context<ToolView>) {
        self.view_mode = match self.view_mode {
            CompareViewMode::SideBySide => CompareViewMode::Inline,
            CompareViewMode::Inline => CompareViewMode::SideBySide,
        };
        if self.view_mode == CompareViewMode::SideBySide && self.sync_scroll {
            self.start_scroll_sync(window, cx);
        } else {
            self._scroll_sync_task = None;
        }
        cx.notify();
    }

    /// 切换滚动同步开关。
    fn toggle_sync_scroll(&mut self, window: &Window, cx: &mut Context<ToolView>) {
        self.sync_scroll = !self.sync_scroll;
        if self.sync_scroll {
            self.start_scroll_sync(window, cx);
        } else {
            self._scroll_sync_task = None;
        }
        cx.notify();
    }

    /// 只看差异开关：重建可见行并保持当前块定位。
    fn toggle_hide_unchanged(&mut self, cx: &mut Context<ToolView>) {
        self.hide_unchanged = !self.hide_unchanged;
        self.rebuild_visible_rows();
        if let Some(index) = self.current_block {
            self.scroll_to_block(index);
        }
        cx.notify();
    }

    /// 展开 / 收起底部对齐差异列表（收起后编辑器回到满高）。
    fn toggle_diff_list(&mut self, cx: &mut Context<ToolView>) {
        self.diff_list_open = !self.diff_list_open;
        cx.notify();
    }

    /// 把剪贴板文本填入指定侧（对齐 Tauri 编辑器的粘贴动作）。
    fn paste_side(&mut self, side: BlockSide, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(text) = read_clipboard_text() else {
            return;
        };
        self.set_side_text(side, text, window, cx);
    }

    /// 清空指定侧输入（对齐 Tauri 编辑器的清除动作）。
    fn clear_side(&mut self, side: BlockSide, window: &mut Window, cx: &mut Context<ToolView>) {
        self.set_side_text(side, String::new(), window, cx);
    }

    fn set_side_text(
        &mut self,
        side: BlockSide,
        text: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(id) = self.active.clone() else {
            return;
        };
        let Some(index) = self.doc_index(&id) else {
            return;
        };
        let editor = match side {
            BlockSide::Original => self.docs[index].original.clone(),
            BlockSide::Modified => self.docs[index].modified.clone(),
        };
        editor.update(cx, |state, cx| state.set_value(text, window, cx));
        self.user_touched = true;
        self.notice = None;
        self.run_active(cx);
        self.schedule_persist(cx);
    }

    /// 差异导航（壳层快捷键 F7 / Shift+F7 入口）。
    pub fn navigate_compare(&mut self, forward: bool, cx: &mut Context<ToolView>) {
        self.navigate_block(forward, cx);
    }

    /// 差异导航：F7 / Shift+F7 与工具栏上一处 / 下一处共用。
    fn navigate_block(&mut self, forward: bool, cx: &mut Context<ToolView>) {
        let count = self.blocks.len();
        if count == 0 {
            return;
        }
        self.current_block = step_block_index(self.current_block, count, forward);
        if let Some(index) = self.current_block {
            self.scroll_to_block(index);
        }
        cx.notify();
    }

    /// 把当前块的首行滚到可滚动列表中部。
    fn scroll_to_block(&self, block_index: usize) {
        let Some(block) = self.blocks.get(block_index) else {
            return;
        };
        let Some(row_index) = first_row_of_block(self.rows.as_slice(), block) else {
            return;
        };
        let Some(position) = self
            .visible_rows
            .iter()
            .position(|index| *index == row_index)
        else {
            return;
        };
        self.list_scroll
            .scroll_to_item(position, ScrollStrategy::Center);
    }

    /// 切换比较选项：立即持久化并重算（载荷极小，无需防抖）。
    fn toggle_compare_option(&mut self, option: CompareOption, cx: &mut Context<ToolView>) {
        match option {
            CompareOption::Whitespace => {
                self.options.ignore_whitespace = !self.options.ignore_whitespace;
            }
            CompareOption::Case => self.options.ignore_case = !self.options.ignore_case,
            CompareOption::Eol => self.options.ignore_eol = !self.options.ignore_eol,
        }
        self.options_touched = true;
        self.persist_options(cx);
        self.run_active(cx);
    }

    /// 交换两侧内容与来源文件名（反向验证对照）。
    fn swap_sides(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(id) = self.active.clone() else {
            return;
        };
        let Some(index) = self.doc_index(&id) else {
            return;
        };
        let (left, right, left_name, right_name) = {
            let doc = &self.docs[index];
            (
                doc.original_text(cx),
                doc.modified_text(cx),
                doc.original_file_name.clone(),
                doc.modified_file_name.clone(),
            )
        };
        self.docs[index]
            .original
            .update(cx, |state, cx| state.set_value(right, window, cx));
        self.docs[index]
            .modified
            .update(cx, |state, cx| state.set_value(left, window, cx));
        self.docs[index].original_file_name = right_name;
        self.docs[index].modified_file_name = left_name;
        self.user_touched = true;
        self.notice = None;
        self.run_active(cx);
        self.schedule_persist(cx);
    }

    /// 打开文件对话框并装入指定侧。
    fn pick_file(&mut self, side: BlockSide, window: &mut Window, cx: &mut Context<ToolView>) {
        let title = i18n::t(self.lang, "chrome.code_editor.open_file");
        let Some(path) = rfd::FileDialog::new().set_title(title).pick_file() else {
            return;
        };
        self.load_side_file(side, path, window, cx);
    }

    /// 文件装入（打开 / 拖放统一入口）：解码文本、写编辑器、记录文件名。
    fn load_side_file(
        &mut self,
        side: BlockSide,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.notice = Some(error.to_string());
                cx.notify();
                return;
            }
        };
        if bytes.len() > MAX_FILE_BYTES {
            self.notice = Some(i18n::t_with(
                self.lang,
                "chrome.code_editor.file_too_large",
                &[("size", "10MB")],
            ));
            cx.notify();
            return;
        }

        let encoding = detect_encoding(&bytes);
        let text = decode_text(&bytes, encoding);
        let file_name = path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );

        let Some(id) = self.active.clone() else {
            return;
        };
        let Some(index) = self.doc_index(&id) else {
            return;
        };

        let doc = &mut self.docs[index];
        let editor = match side {
            BlockSide::Original => doc.original.clone(),
            BlockSide::Modified => doc.modified.clone(),
        };
        let highlight = config::highlight_for_path(&path);
        editor.update(cx, |state, cx| {
            state.set_value(text, window, cx);
            state.set_highlighter(highlight, cx);
        });
        match side {
            BlockSide::Original => {
                doc.original_file_name = Some(file_name.clone());
                if doc.is_auto_named() {
                    doc.title = file_name;
                }
            }
            BlockSide::Modified => {
                doc.modified_file_name = Some(file_name);
            }
        }

        self.user_touched = true;
        self.notice = None;
        self.run_active(cx);
        self.schedule_persist(cx);
    }

    /// 复制当前差异块到对侧（`WinMerge` 式逐块拷贝）。
    fn copy_current_block(
        &mut self,
        side: BlockSide,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(block_index) = self.current_block else {
            return;
        };
        let Some(block) = self.blocks.get(block_index).copied() else {
            return;
        };
        let Some(id) = self.active.clone() else {
            return;
        };
        let Some(index) = self.doc_index(&id) else {
            return;
        };

        let (from_text, to_text, target) = match side {
            BlockSide::Original => (
                self.docs[index].original_text(cx),
                self.docs[index].modified_text(cx),
                self.docs[index].modified.clone(),
            ),
            BlockSide::Modified => (
                self.docs[index].modified_text(cx),
                self.docs[index].original_text(cx),
                self.docs[index].original.clone(),
            ),
        };
        let next = apply_diff_block_copy(&from_text, &to_text, &block, side);
        if next == to_text {
            return;
        }

        target.update(cx, |state, cx| state.set_value(next, window, cx));
        self.user_touched = true;
        self.run_active(cx);
        self.schedule_persist(cx);
    }

    /// 导出统一格式补丁到用户选择的 `.patch` 文件；取消对话框时不做事。
    fn export_patch(&mut self) {
        if self.patch.is_empty() {
            self.notice =
                Some(i18n::t(self.lang, "tools.text_compare.patch_empty_toast").to_string());
            return;
        }
        let (original_name, modified_name) = self.active_doc().map_or_else(
            || ("original".to_string(), "modified".to_string()),
            |doc| {
                (
                    doc.original_file_name
                        .clone()
                        .unwrap_or_else(|| "original".to_string()),
                    doc.modified_file_name
                        .clone()
                        .unwrap_or_else(|| "modified".to_string()),
                )
            },
        );
        let file_name = format!(
            "{}-vs-{}.patch",
            sanitize_file_name(&original_name),
            sanitize_file_name(&modified_name)
        );
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(&file_name)
            .add_filter("Patch", &["patch"])
            .save_file()
        else {
            return;
        };
        if let Err(error) = std::fs::write(&path, &self.patch) {
            self.notice = Some(error.to_string());
        }
    }

    /// 切换激活文档并重算差异。
    fn switch_doc(&mut self, id: &str, cx: &mut Context<ToolView>) {
        if self.doc_index(id).is_none() {
            return;
        }
        self.active = Some(id.to_string());
        self.current_block = None;
        self.run_active(cx);
        self.list_scroll
            .scroll_to_item(0, ScrollStrategy::Top);
        self.scroll_active_tab();
    }

    /// 文档有内容时先弹确认条，空文档直接关闭。
    fn request_close(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(index) = self.doc_index(id) else {
            return;
        };
        let doc = &self.docs[index];
        let has_content = !doc.original_text(cx).trim().is_empty()
            || !doc.modified_text(cx).trim().is_empty();
        if has_content {
            self.close_target = Some(id.to_string());
            cx.notify();
            return;
        }
        self.close_doc(id, window, cx);
    }

    fn confirm_close(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(id) = self.close_target.take() else {
            return;
        };
        self.close_doc(&id, window, cx);
    }

    /// 关闭文档：激活态自动跳到相邻文档；删空时补一个空白文档。
    fn close_doc(&mut self, id: &str, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(index) = self.doc_index(id) else {
            return;
        };
        let was_active = self.active.as_deref() == Some(id);
        self.docs.remove(index);
        self.close_target = None;
        self.user_touched = true;
        self.current_block = None;

        if self.docs.is_empty() {
            self.add_doc(true, window, cx);
        } else if was_active {
            let next = index.min(self.docs.len() - 1);
            self.active = Some(self.docs[next].id.clone());
        }

        self.run_active(cx);
        self.schedule_persist(cx);
        self.scroll_active_tab();
    }

    fn toggle_pin(&mut self, id: &str, cx: &mut Context<ToolView>) {
        let Some(index) = self.doc_index(id) else {
            return;
        };
        self.docs[index].pinned = !self.docs[index].pinned;
        self.user_touched = true;
        self.schedule_persist(cx);
        self.scroll_active_tab();
        cx.notify();
    }

    /// 打开重命名条：输入框实体预先建好，render 只负责挂载。
    fn start_rename(&mut self, id: &str, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(index) = self.doc_index(id) else {
            return;
        };
        let title = self.docs[index].title.clone();
        let input = cx.new(|cx| CodeEditorState::new(window, cx).line_number(false).language("text").single_line(true).default_value(title));
        let sub = cx.subscribe(
            &input,
            |_this: &mut ToolView, _: Entity<CodeEditorState>, event: &InputEvent, cx| {
                if !matches!(event, InputEvent::PressEnter { .. }) {
                    return;
                }
                // 延迟到事件分发结束后再关条，避免在 Textarea 自身事件里释放该实体。
                let weak = cx.entity().downgrade();
                cx.spawn(async move |_, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        if let Some(view) = this.text_compare_mut() {
                            view.confirm_rename(cx);
                        }
                    });
                })
                .detach();
            },
        );
        self.rename_target = Some(id.to_string());
        self.rename_input = Some(input);
        self._rename_sub = Some(sub);
        cx.notify();
    }

    /// 确认重命名：清除 `auto_title`，后续内容变化不再派生标题。
    fn confirm_rename(&mut self, cx: &mut Context<ToolView>) {
        let Some(input) = self.rename_input.clone() else {
            return;
        };
        let title = input.read(cx).value().trim().to_string();
        if !title.is_empty()
            && let Some(id) = self.rename_target.clone()
            && let Some(index) = self.doc_index(&id)
        {
            self.docs[index].title = title;
            self.docs[index].auto_title = None;
            self.user_touched = true;
            self.schedule_persist(cx);
            self.scroll_active_tab();
        }
        self.rename_target = None;
        self.rename_input = None;
        self._rename_sub = None;
        cx.notify();
    }

    /// 关闭确认条 / 重命名条是否仍在显示。
    fn dismiss_overlays(&mut self, cx: &mut Context<ToolView>) -> bool {
        if self.close_target.is_none() && self.rename_target.is_none() {
            return false;
        }
        self.close_target = None;
        self.rename_target = None;
        self.rename_input = None;
        self._rename_sub = None;
        cx.notify();
        true
    }

    /// 文档载荷：落盘前每侧截断到 20 万字符，避免 config.json 被超大文档撑爆。
    fn docs_payload(&self, cx: &App) -> PersistedDocs {
        let docs = self
            .docs
            .iter()
            .map(|doc| PersistedDoc {
                id: doc.id.clone(),
                title: doc.title.clone(),
                auto_title: doc.auto_title.clone(),
                pinned: doc.pinned,
                original: truncate_chars(&doc.original_text(cx)),
                modified: truncate_chars(&doc.modified_text(cx)),
                original_file_name: doc.original_file_name.clone(),
                modified_file_name: doc.modified_file_name.clone(),
            })
            .collect();
        PersistedDocs {
            docs,
            active_doc_id: self.active.clone(),
        }
    }

    /// 防抖写文档槽：hydrate 完成前不写，只经 `ConfigStore::set` 覆盖本槽。
    ///
    /// 载荷在防抖到期后才读取：连续输入时不必每次按键都克隆全部文档内容。
    fn schedule_persist(&mut self, cx: &Context<ToolView>) {
        if !self.ready {
            return;
        }
        self._persist_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(PERSIST_DEBOUNCE_MS))
                .await;
            let payload = this
                .update(cx, |this, cx| {
                    this.text_compare_mut().map(|view| view.docs_payload(cx))
                })
                .ok()
                .flatten();
            let Some(payload) = payload else {
                return;
            };
            let Ok(value) = serde_json::to_value(payload) else {
                return;
            };
            let _ = JsonConfigStore::load().set(DOCS_CONFIG_KEY, value).await;
        }));
    }

    /// 选项槽即时写盘（载荷极小）；hydrate 前 / 用户未操作时不写。
    fn persist_options(&mut self, cx: &Context<ToolView>) {
        if !self.ready {
            return;
        }
        let value =
            serde_json::to_value(PersistedOptions::from(self.options)).unwrap_or(Value::Null);
        self._options_task = Some(cx.spawn(async move |_this, _cx| {
            let _ = JsonConfigStore::load().set(OPTIONS_CONFIG_KEY, value).await;
        }));
    }

    /// 启动时从 `config.json` 还原文档与选项；用户已操作的部分不覆盖。
    fn spawn_hydrate(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let window_handle = window.window_handle();
        self._hydrate_task = Some(cx.spawn(async move |this, cx| {
            let store = JsonConfigStore::load();
            let docs_value = store.get(DOCS_CONFIG_KEY).await.ok().flatten();
            let options_value = store.get(OPTIONS_CONFIG_KEY).await.ok().flatten();
            let _ = window_handle.update(cx, |_, window, cx| {
                let _ = this.update(cx, |this: &mut ToolView, cx| {
                    if let Some(view) = this.text_compare_mut() {
                        view.apply_hydration(docs_value, options_value, window, cx);
                    }
                });
            });
        }));
    }

    fn apply_hydration(
        &mut self,
        docs_value: Option<Value>,
        options_value: Option<Value>,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if !self.user_touched
            && let Some(value) = docs_value.as_ref()
        {
            let restored = normalize_docs(value);
            if !restored.docs.is_empty() {
                let mut docs = Vec::with_capacity(restored.docs.len());
                for doc in restored.docs {
                    docs.push(build_doc(doc.into(), self.lang, window, cx));
                }
                self.next_id = next_doc_id(&docs);
                self.docs = docs;
                let active = restored
                    .active_doc_id
                    .filter(|id| self.docs.iter().any(|doc| &doc.id == id))
                    .or_else(|| self.docs.first().map(|doc| doc.id.clone()));
                self.active = active;
            }
        }
        if !self.options_touched
            && let Some(value) = options_value.as_ref()
        {
            self.options = parse_options(value);
        }

        self.ready = true;
        self.current_block = None;
        self.run_active(cx);
        self.scroll_active_tab();
        if self.user_touched {
            self.schedule_persist(cx);
        }
        if self.options_touched {
            self.persist_options(cx);
        }
        cx.notify();
    }

    /// 渲染整个工作区：Tab 栏 + 工具栏 + 双编辑器分栏 + 差异结果面板。
    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        // 主区始终是满高双编辑器（对齐 Tauri TextDiffView）：差异行经装饰画在
        // 编辑器内，底部对齐列表默认收起、按需展开。
        let editors = match self.view_mode {
            CompareViewMode::Inline => render_inline(self, lang, cx),
            CompareViewMode::SideBySide => render_editors(
                self,
                lang,
                crate::ui::tools::config::viewport_size(window).0,
                cx,
            ),
        };
        let result_pane = (self.view_mode == CompareViewMode::SideBySide && self.diff_list_open)
            .then(|| render_result_pane(self, lang, cx));

        let mut root = div()
            .id("text-compare")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(render_tab_bar(self, lang, cx))
            .child(render_toolbar(self, lang, cx));

        if let Some(notice) = self.notice.as_ref() {
            root = root.child(notice_bar(notice, cx));
        }
        if let Some(doc) = self
            .close_target
            .as_deref()
            .and_then(|id| self.docs.iter().find(|doc| doc.id.as_str() == id))
        {
            root = root.child(render_close_bar(doc, lang, cx));
        }
        if self.rename_input.is_some() {
            root = root.child(render_rename_bar(self, lang, cx));
        }

        root.on_key_down(cx.listener(
            |this: &mut ToolView, event: &gpui::KeyDownEvent, _: &mut Window, cx: &mut Context<ToolView>| {
                if event.keystroke.key.eq_ignore_ascii_case("f7") {
                    let Some(view) = this.text_compare_mut() else {
                        return;
                    };
                    if view.blocks.is_empty() {
                        return;
                    }
                    view.navigate_block(!event.keystroke.modifiers.shift, cx);
                    cx.stop_propagation();
                    return;
                }
                if event.keystroke.key.eq_ignore_ascii_case("escape")
                    && let Some(view) = this.text_compare_mut()
                    && view.dismiss_overlays(cx)
                {
                    cx.stop_propagation();
                }
            },
        ))
        .child(div().flex_1().min_h_0().w_full().child(editors))
        .children(result_pane.map(|pane| {
            div()
                .flex_shrink_0()
                .h(px(DIFF_LIST_HEIGHT))
                .min_h_0()
                .w_full()
                .child(pane)
        }))
        .bg(theme.background)
        .into_any_element()
    }
}

/// 一侧文本的行首字节偏移（`\r\n` / `\n` / 孤立 `\r` 与 diff 切行口径一致）。
fn line_starts(text: &str) -> Vec<usize> {
    let bytes = text.as_bytes();
    let mut starts = vec![0usize];
    let mut index = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            b'\r' => {
                index += 1;
                if index < bytes.len() && bytes[index] == b'\n' {
                    index += 1;
                }
                starts.push(index);
            }
            b'\n' => {
                index += 1;
                starts.push(index);
            }
            _ => index += 1,
        }
    }
    // 末尾换行不会在 diff 中产生额外空行，去掉对应起点。
    if starts.len() > 1 && starts.last() == Some(&bytes.len()) {
        starts.pop();
    }
    starts
}

/// 把对齐差异行摊平成单栏行内视图：替换块先输出删除行再输出新增行，
/// 未变更行保持单行；`visible` 为空时表示无可见行。
fn build_inline_lines(rows: &[DiffRow], visible: &[usize]) -> Vec<InlineLine> {
    let mut lines = Vec::new();
    for row_index in visible {
        let Some(row) = rows.get(*row_index) else {
            continue;
        };
        match row.kind {
            RowKind::Equal => {
                if let Some(cell) = row.right.as_ref() {
                    lines.push(InlineLine {
                        left_no: row.left.as_ref().map(|left| left.line_no),
                        right_no: Some(cell.line_no),
                        prefix: ' ',
                        text: cell.text.clone(),
                        kind: RowKind::Equal,
                        folded: 0,
                    });
                }
            }
            RowKind::Delete => {
                if let Some(cell) = row.left.as_ref() {
                    lines.push(InlineLine {
                        left_no: Some(cell.line_no),
                        right_no: None,
                        prefix: '-',
                        text: cell.text.clone(),
                        kind: RowKind::Delete,
                        folded: 0,
                    });
                }
            }
            RowKind::Insert => {
                if let Some(cell) = row.right.as_ref() {
                    lines.push(InlineLine {
                        left_no: None,
                        right_no: Some(cell.line_no),
                        prefix: '+',
                        text: cell.text.clone(),
                        kind: RowKind::Insert,
                        folded: 0,
                    });
                }
            }
            RowKind::Replace => {
                if let Some(cell) = row.left.as_ref() {
                    lines.push(InlineLine {
                        left_no: Some(cell.line_no),
                        right_no: None,
                        prefix: '-',
                        text: cell.text.clone(),
                        kind: RowKind::Delete,
                        folded: 0,
                    });
                }
                if let Some(cell) = row.right.as_ref() {
                    lines.push(InlineLine {
                        left_no: None,
                        right_no: Some(cell.line_no),
                        prefix: '+',
                        text: cell.text.clone(),
                        kind: RowKind::Insert,
                        folded: 0,
                    });
                }
            }
        }
    }
    lines
}

/// 行内折叠时每个未变更段保留的上下上下文行数。
const INLINE_FOLD_CONTEXT: usize = 2;

/// 把行内视图中的长未变更段折叠成「上下文 + 占位行」；占位行 `folded` 为隐藏行数。
fn fold_inline_lines(lines: &[InlineLine], context: usize) -> Vec<InlineLine> {
    let mut out = Vec::with_capacity(lines.len());
    let mut index = 0;
    while index < lines.len() {
        if lines[index].kind != RowKind::Equal {
            out.push(lines[index].clone());
            index += 1;
            continue;
        }
        let start = index;
        while index < lines.len() && lines[index].kind == RowKind::Equal {
            index += 1;
        }
        let run = &lines[start..index];
        let min_fold = context.saturating_mul(2).saturating_add(2);
        if run.len() >= min_fold {
            out.extend_from_slice(&run[..context]);
            out.push(InlineLine {
                left_no: None,
                right_no: None,
                prefix: ' ',
                text: String::new(),
                kind: RowKind::Equal,
                folded: run.len() - context * 2,
            });
            out.extend_from_slice(&run[run.len() - context..]);
        } else {
            out.extend_from_slice(run);
        }
    }
    out
}

/// 双栏滚动同步的决策：只跟随本拍发生滚动的一侧。
#[derive(Debug, Clone, Copy, PartialEq)]
enum ScrollSync {
    None,
    SyncRight(f64),
    SyncLeft(f64),
}

fn scroll_sync_plan(
    left: f64,
    right: f64,
    last_left: f64,
    last_right: f64,
) -> ScrollSync {
    let left_moved = (left - last_left).abs() > 0.5;
    let right_moved = (right - last_right).abs() > 0.5;
    match (left_moved, right_moved) {
        (true, false) => ScrollSync::SyncRight(left),
        (false, true) => ScrollSync::SyncLeft(right),
        _ => ScrollSync::None,
    }
}

/// 生成一侧的行级 / 词级 Fill 装饰：整行先画，词级后画覆盖更深的底色。
fn diff_decorations(
    text: &str,
    rows: &[DiffRow],
    side: BlockSide,
    danger: Hsla,
    success: Hsla,
) -> Vec<RangeDecoration> {
    let starts = line_starts(text);
    let (line_color, word_color) = match side {
        BlockSide::Original => (danger.opacity(0.14), danger.opacity(0.34)),
        BlockSide::Modified => (success.opacity(0.14), success.opacity(0.34)),
    };
    let mut decorations = Vec::new();

    for row in rows {
        let changed = match side {
            BlockSide::Original => matches!(row.kind, RowKind::Delete | RowKind::Replace),
            BlockSide::Modified => matches!(row.kind, RowKind::Insert | RowKind::Replace),
        };
        if !changed {
            continue;
        }
        let cell = match side {
            BlockSide::Original => row.left.as_ref(),
            BlockSide::Modified => row.right.as_ref(),
        };
        let Some(cell) = cell else {
            continue;
        };
        let Some(&start) = starts.get(cell.line_no.saturating_sub(1)) else {
            continue;
        };
        let end = starts.get(cell.line_no).copied().unwrap_or(text.len());
        if start < end {
            decorations.push(
                RangeDecoration::new(start..end)
                    .with_style(RangeDecorationStyle::Fill)
                    .with_color(line_color),
            );
        }
        let content_end = (start + cell.text.len()).min(text.len());
        for span in &cell.word_spans {
            let word_start = start + span.start;
            let word_end = (start + span.end).min(content_end);
            if word_start < word_end {
                decorations.push(
                    RangeDecoration::new(word_start..word_end)
                        .with_style(RangeDecorationStyle::Fill)
                        .with_color(word_color),
                );
            }
        }
    }

    decorations
}

/// 构建文档实体与两侧输入订阅（文档构造 / hydrate 共用）。
fn build_doc(
    seed: DocSeed,
    lang: Lang,
    window: &mut Window,
    cx: &mut Context<ToolView>,
) -> CompareDoc {
    let original_placeholder = i18n::t(lang, "tools.text_compare.placeholder_original");
    let modified_placeholder = i18n::t(lang, "tools.text_compare.placeholder_modified");
    // 装入文件后按扩展名选语法高亮（Tauri 版同口径）；未命名文档用纯文本。
    let highlight_for = |name: Option<&String>| {
        name.map_or("text", |name| {
            config::highlight_for_path(std::path::Path::new(name))
        })
    };
    let original_highlight = highlight_for(seed.original_file_name.as_ref());
    let modified_highlight = highlight_for(seed.modified_file_name.as_ref());
    let original = cx.new(|cx| {
        let mut state = EditorState::new(window, cx)
            .line_number(true)
            .placeholder(original_placeholder)
            .default_value(seed.original);
        state.set_highlighter(original_highlight, cx);
        state.set_tab_size(
            TabSize {
                tab_size: 2,
                hard_tabs: false,
            },
            cx,
        );
        state.set_soft_wrap(true, window, cx);
        state
    });
    let modified = cx.new(|cx| {
        let mut state = EditorState::new(window, cx)
            .line_number(true)
            .placeholder(modified_placeholder)
            .default_value(seed.modified);
        state.set_highlighter(modified_highlight, cx);
        state.set_tab_size(
            TabSize {
                tab_size: 2,
                hard_tabs: false,
            },
            cx,
        );
        state.set_soft_wrap(true, window, cx);
        state
    });

    let subs = vec![
        cx.subscribe(
            &original,
            |this: &mut ToolView, entity: Entity<EditorState>, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.text_compare_mut()
                    && let Some(id) = view.doc_id_for_editor(&entity)
                {
                    view.on_editor_edit(&id, BlockSide::Original, cx);
                }
            },
        ),
        cx.subscribe(
            &modified,
            |this: &mut ToolView, entity: Entity<EditorState>, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.text_compare_mut()
                    && let Some(id) = view.doc_id_for_editor(&entity)
                {
                    view.on_editor_edit(&id, BlockSide::Modified, cx);
                }
            },
        ),
    ];

    CompareDoc {
        id: seed.id,
        title: seed.title,
        auto_title: seed.auto_title,
        pinned: seed.pinned,
        original,
        modified,
        original_decorations: None,
        modified_decorations: None,
        original_file_name: seed.original_file_name,
        modified_file_name: seed.modified_file_name,
        _subs: subs,
    }
}

/// 由原始侧内容推导标题：首个非空行去首尾空白；不超过 3 字符时返回 None。
fn derive_title_from_content(content: &str) -> Option<String> {
    for line in content.split('\n') {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let chars: Vec<char> = trimmed.chars().collect();
        if chars.len() <= TITLE_MIN_CHARS {
            return None;
        }
        if chars.len() > TITLE_MAX {
            let mut title: String = chars[..TITLE_MAX].iter().collect();
            title.push('…');
            return Some(title);
        }
        return Some(trimmed.to_string());
    }
    None
}

/// 解析 `compare-N` 中的序号。
fn compare_number(name: &str) -> Option<u64> {
    name.strip_prefix("compare-")?.parse().ok()
}

/// 扫描现有文档名（`title` + `autoTitle`），返回下一个可用 `compare-N` 序号。
fn next_auto_number<'a>(names: impl IntoIterator<Item = &'a str>) -> u64 {
    names
        .into_iter()
        .filter_map(compare_number)
        .max()
        .map_or(1, |max| max + 1)
}

/// 由文档 id（`cmp-N`）推导下一个可用 id 序号。
fn next_doc_id(docs: &[CompareDoc]) -> u64 {
    docs.iter()
        .filter_map(|doc| doc.id.strip_prefix("cmp-")?.parse::<u64>().ok())
        .max()
        .map_or(1, |max| max + 1)
}

/// 把任意持久化值规整为合法文档工作区：缺 id / title 的文档丢弃。
fn normalize_docs(value: &Value) -> PersistedDocs {
    let Ok(raw) = serde_json::from_value::<PersistedDocs>(value.clone()) else {
        return PersistedDocs::default();
    };
    let mut docs: Vec<PersistedDoc> = raw
        .docs
        .into_iter()
        .filter(|doc| !doc.id.is_empty() && !doc.title.is_empty())
        .collect();
    for doc in &mut docs {
        if doc.auto_title.as_deref() == Some("") {
            doc.auto_title = None;
        }
        if doc.original_file_name.as_deref() == Some("") {
            doc.original_file_name = None;
        }
        if doc.modified_file_name.as_deref() == Some("") {
            doc.modified_file_name = None;
        }
    }
    let active_doc_id = raw
        .active_doc_id
        .filter(|id| docs.iter().any(|doc| &doc.id == id));
    PersistedDocs {
        docs,
        active_doc_id,
    }
}

/// 把任意持久化值规整为比较选项：缺字段 / 类型错误逐项回退默认。
fn parse_options(value: &Value) -> DiffOptions {
    serde_json::from_value::<PersistedOptions>(value.clone())
        .unwrap_or_default()
        .into()
}

/// 落盘前按字符数截断单侧内容。
fn truncate_chars(text: &str) -> String {
    text.chars().take(MAX_PERSIST_SIDE_CHARS).collect()
}

/// 补丁文件名清洗：仅保留字母数字与 `.` / `-` / `_`。
fn sanitize_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() || matches!(ch, '.' | '-' | '_') {
                ch
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "compare".to_string()
    } else {
        cleaned
    }
}

/// 读取系统剪贴板文本；不可用时返回 `None`。
fn read_clipboard_text() -> Option<String> {
    let mut clipboard = arboard::Clipboard::new().ok()?;
    clipboard.get_text().ok()
}

/// Tab 栏：`h-7` 全高 Tab、激活 3px 主色底条、横向滚动 + 固定「+」。
fn render_tab_bar(view: &TextCompareView, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let entity = cx.entity().downgrade();
    // Tab 是滚动容器的直接子元素：`ScrollHandle` 只记录直接子元素边界，
    // 包一层行容器会让 scroll_to_item 永远只落到 0 号（整行）上。
    let mut scroller = div()
        .id("tc-tabs-scroll")
        .flex()
        .flex_1()
        .min_w(px(0.))
        .h_full()
        .overflow_x_scroll()
        .restrict_scroll_to_axis()
        .track_scroll(&view.tab_scroll);
    for index in view.sorted_indices() {
        scroller = scroller.child(render_tab(view, &view.docs[index], lang, &entity, cx));
    }

    let muted = theme.muted_foreground;
    let accent = theme.accent;
    div()
        .flex_shrink_0()
        .flex()
        .items_stretch()
        .h(px(28.))
        .border_b_1()
        .border_color(theme.border)
        .bg(theme.title_bar)
        .child(scroller)
        .child(
            div()
                .id("tc-add-doc")
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .w(px(28.))
                .h_full()
                .cursor_pointer()
                .hover(move |style| style.bg(accent))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_compare_mut() {
                        view.add_doc(true, window, cx);
                        view.scroll_active_tab();
                        cx.notify();
                    }
                }))
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path("plus"))
                        .size(px(14.))
                        .text_color(muted),
                ),
        )
        .into_any_element()
}

/// 单个文档 Tab：图标 + 标题 + 关闭按钮 + 右键菜单（重命名 / 固定 / 关闭）。
fn render_tab(
    view: &TextCompareView,
    doc: &CompareDoc,
    lang: Lang,
    entity: &WeakEntity<ToolView>,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let active = view.active.as_deref() == Some(doc.id.as_str());
    let switch_id = doc.id.clone();
    let middle_id = doc.id.clone();
    let button_id = doc.id.clone();
    let menu_id = doc.id.clone();
    let menu_entity = entity.clone();
    let close_entity = entity.clone();
    let pinned = doc.pinned;
    let title = doc.title.clone();
    let icon = if pinned { "pin" } else { "diff" };
    let icon_color = if active {
        theme.primary
    } else {
        theme.muted_foreground
    };
    let text_color = if active {
        theme.foreground
    } else {
        theme.muted_foreground
    };
    let hover_bg = theme.accent;
    let close_hover_bg = theme.secondary;
    let bar_bg = if active {
        theme.primary
    } else {
        transparent_black()
    };

    div()
        .id(SharedString::from(format!("tc-tab-{switch_id}")))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .h_full()
        .min_w(px(120.))
        .max_w(px(208.))
        .border_r_1()
        .border_color(theme.border)
        .cursor_pointer()
        .bg(if active {
            theme.background
        } else {
            theme.title_bar
        })
        .when(!active, |this| this.hover(move |style| style.bg(hover_bg)))
        .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
            if let Some(view) = this.text_compare_mut() {
                view.switch_doc(&switch_id, cx);
            }
        }))
        .on_mouse_down(
            MouseButton::Middle,
            cx.listener(move |this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.text_compare_mut() {
                    view.request_close(&middle_id, window, cx);
                }
            }),
        )
        .context_menu(crate::ui::gated_context_menu(move |menu, _window, _cx| {
            let rename_entity = menu_entity.clone();
            let rename_id = menu_id.clone();
            let pin_entity = menu_entity.clone();
            let pin_id = menu_id.clone();
            let dismiss_entity = close_entity.clone();
            let dismiss_id = menu_id.clone();
            menu.item(
                PopupMenuItem::new(i18n::t(lang, "tools.text_compare.rename")).on_click(
                    move |_, window, cx| {
                        let _ = rename_entity.update(cx, |this, cx| {
                            if let Some(view) = this.text_compare_mut() {
                                view.start_rename(&rename_id, window, cx);
                            }
                        });
                    },
                ),
            )
            .item(
                PopupMenuItem::new(i18n::t(lang, "tools.text_compare.pin"))
                    .checked(pinned)
                    .on_click(move |_, _, cx| {
                        let _ = pin_entity.update(cx, |this, cx| {
                            if let Some(view) = this.text_compare_mut() {
                                view.toggle_pin(&pin_id, cx);
                            }
                        });
                    }),
            )
            .separator()
            .item(
                PopupMenuItem::new(i18n::t(lang, "tools.text_compare.close")).on_click(
                    move |_, window, cx| {
                        let _ = dismiss_entity.update(cx, |this, cx| {
                            if let Some(view) = this.text_compare_mut() {
                                view.request_close(&dismiss_id, window, cx);
                            }
                        });
                    },
                ),
            )
        }))
        .child(
            div()
                .flex()
                .flex_1()
                .items_center()
                .gap(px(6.))
                .px(px(12.))
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path(icon))
                        .size(px(14.))
                        .text_color(icon_color),
                )
                .child(
                    div()
                        .min_w(px(0.))
                        .flex_1()
                        .truncate()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(text_color)
                        .child(title),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("tc-tab-close-{button_id}")))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(16.))
                        .rounded(px(6.))
                        .hover(move |style| style.bg(close_hover_bg))
                        .on_click(cx.listener(
                            move |this: &mut ToolView, _, window, cx| {
                                cx.stop_propagation();
                                if let Some(view) = this.text_compare_mut() {
                                    view.request_close(&button_id, window, cx);
                                }
                            },
                        ))
                        .child("×"),
                ),
        )
        .child(div().h(px(3.)).w_full().flex_shrink_0().bg(bar_bg))
        .into_any_element()
}

/// 工具栏：三个忽略开关 + 交换两侧 + 导出补丁（26px，与结果面板标题栏同高）。
fn render_toolbar(view: &TextCompareView, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let mut bar = div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(6.))
        .h(px(26.))
        .px(px(8.))
        .border_b_1()
        .border_color(theme.border)
        .bg(theme.popover);

    bar = bar
        .child(option_toggle(
            "tc-view-mode",
            "⇆",
            view.view_mode == CompareViewMode::Inline,
            ToggleColors::new(theme),
            cx.listener(|this: &mut ToolView, _: &ClickEvent, window, cx| {
                if let Some(view) = this.text_compare_mut() {
                    view.toggle_view_mode(window, cx);
                }
            }),
        ))
        .when(view.view_mode == CompareViewMode::SideBySide, |this| {
            this.child(option_toggle(
                "tc-sync-scroll",
                "⇅",
                view.sync_scroll,
                ToggleColors::new(theme),
                cx.listener(|this: &mut ToolView, _: &ClickEvent, window, cx| {
                    if let Some(view) = this.text_compare_mut() {
                        view.toggle_sync_scroll(window, cx);
                    }
                }),
            ))
        })
        .when(view.view_mode == CompareViewMode::Inline, |this| {
            this.child(option_toggle(
                "tc-inline-fold",
                "⋯",
                view.inline_fold,
                ToggleColors::new(theme),
                cx.listener(|this: &mut ToolView, _: &ClickEvent, _window, cx| {
                    if let Some(view) = this.text_compare_mut() {
                        view.toggle_inline_fold(cx);
                    }
                }),
            ))
        });

    for (id, glyph, option, active) in [
        (
            "tc-ignore-whitespace",
            "␣≠",
            CompareOption::Whitespace,
            view.options.ignore_whitespace,
        ),
        (
            "tc-ignore-case",
            "Aa",
            CompareOption::Case,
            view.options.ignore_case,
        ),
        (
            "tc-ignore-eol",
            "⇥≠",
            CompareOption::Eol,
            view.options.ignore_eol,
        ),
    ] {
        bar = bar.child(option_toggle(
            id,
            glyph,
            active,
            ToggleColors::new(theme),
            cx.listener(
                move |this: &mut ToolView,
                      _: &ClickEvent,
                      _: &mut Window,
                      cx: &mut Context<ToolView>| {
                    if let Some(view) = this.text_compare_mut() {
                        view.toggle_compare_option(option, cx);
                    }
                },
            ),
        ));
    }

    bar.child(div().flex_1())
        .child(config::header_action(
            "tc-swap",
            i18n::t(lang, "tools.text_compare.swap_sides"),
            Some("arrow-left-right"),
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.text_compare_mut() {
                    view.swap_sides(window, cx);
                }
            }),
        ))
        .child(config::header_action(
            "tc-export-patch",
            i18n::t(lang, "tools.text_compare.export_patch"),
            Some("save"),
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.text_compare_mut() {
                    view.export_patch();
                }
                cx.notify();
            }),
        ))
        .into_any_element()
}

/// 行内差异：单栏只读统一 diff（删除行 `-` 红底、新增行 `+` 绿底）。
fn render_inline(view: &TextCompareView, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let lines = view.inline_lines.clone();
    let body = uniform_list(
        "text-compare-inline",
        lines.len(),
        move |range, _window, cx| {
            let theme = cx.theme();
            range
                .filter_map(|position| {
                    let line = lines.get(position)?;
                    if line.folded > 0 {
                        let label = format!(
                            "··· {} ({})",
                            i18n::t(lang, "tools.text_compare.inline_fold"),
                            line.folded
                        );
                        return Some(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .h(px(18.))
                                .w_full()
                                .bg(theme.accent.opacity(0.4))
                                .text_size(gpui::rems(12.0 / 15.0))
                                .text_color(theme.muted_foreground)
                                .child(label)
                                .into_any_element(),
                        );
                    }
                    let (background, prefix_color) = match line.kind {
                        RowKind::Delete => (theme.danger.opacity(0.12), theme.danger),
                        RowKind::Insert => (theme.success.opacity(0.12), theme.success),
                        _ => (theme.background, theme.muted_foreground),
                    };
                    Some(
                        div()
                            .flex()
                            .items_center()
                            .h(px(18.))
                            .w_full()
                            .gap(px(6.))
                            .bg(background)
                            .pr(px(8.))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .w(px(48.))
                                    .text_right()
                                    .pr(px(4.))
                                    .font_family(theme.mono_font_family.clone())
                                    .text_size(gpui::rems(12.0 / 15.0))
                                    .text_color(theme.muted_foreground)
                                    .child(line.left_no.map_or_else(String::new, |n| n.to_string())),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .w(px(48.))
                                    .text_right()
                                    .pr(px(4.))
                                    .font_family(theme.mono_font_family.clone())
                                    .text_size(gpui::rems(12.0 / 15.0))
                                    .text_color(theme.muted_foreground)
                                    .child(line.right_no.map_or_else(String::new, |n| n.to_string())),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .w(px(12.))
                                    .text_center()
                                    .font_family(theme.mono_font_family.clone())
                                    .text_size(gpui::rems(12.0 / 15.0))
                                    .text_color(prefix_color)
                                    .child(line.prefix.to_string()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(theme.mono_font_family.clone())
                                    .text_size(gpui::rems(12.0 / 15.0))
                                    .text_color(theme.foreground)
                                    .child(line.text.clone()),
                            )
                            .into_any_element(),
                    )
                })
                .collect::<Vec<_>>()
        },
    )
    .flex_1()
    .min_h_0()
    .track_scroll(&view.inline_scroll);

    let status = div()
        .flex_shrink_0()
        .border_t_1()
        .border_color(theme.border)
        .px(px(8.))
        .py(px(2.))
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(theme.muted_foreground)
        .child(format!(
            "+{} −{} ={}",
            view.stats.added, view.stats.removed, view.stats.unchanged
        ));

    config::editor_pane(
        i18n::t(lang, "tools.text_compare.inline_diff_title").to_string(),
        Vec::new(),
        body.into_any_element(),
        status.into_any_element(),
        cx,
    )
}

/// 双编辑器分栏（沿用仓库 `config::split_half` 主区契约）。
fn render_editors(
    view: &TextCompareView,
    lang: Lang,
    viewport_width: f32,
    cx: &Context<ToolView>,
) -> AnyElement {
    let Some(doc) = view.active_doc() else {
        return div().into_any_element();
    };
    let original_title = doc.original_file_name.clone().unwrap_or_else(|| {
        i18n::t(lang, "tools.text_compare.original_title").to_string()
    });
    let modified_title = doc.modified_file_name.clone().unwrap_or_else(|| {
        i18n::t(lang, "tools.text_compare.modified_title").to_string()
    });

    let left_actions = vec![
        config::header_action(
            "tc-open-original",
            i18n::t(lang, "chrome.code_editor.open_file"),
            Some("folder-open"),
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.text_compare_mut() {
                    view.pick_file(BlockSide::Original, window, cx);
                }
            }),
        ),
        config::header_action(
            "tc-paste-left",
            i18n::t(lang, "chrome.code_editor.paste"),
            Some("clipboard"),
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.text_compare_mut() {
                    view.paste_side(BlockSide::Original, window, cx);
                }
            }),
        ),
        config::header_action(
            "tc-clear-left",
            i18n::t(lang, "chrome.code_editor.clear"),
            Some("x"),
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.text_compare_mut() {
                    view.clear_side(BlockSide::Original, window, cx);
                }
            }),
        ),
        config::header_action(
            "tc-copy-left",
            i18n::t(lang, "chrome.copy"),
            Some("copy"),
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.text_compare_mut()
                    && let Some(doc) = view.active_doc()
                {
                    let text = doc.original_text(cx);
                    if !text.is_empty() {
                        crate::ui::toast_bus::copy(text, cx);
                    }
                }
            }),
        ),
    ];

    // 修改侧标题栏承载差异统计与列表折叠开关（对齐 Tauri 把统计放在修改侧标题）。
    let stats_text = if !view.compared {
        String::new()
    } else if view.truncated {
        i18n::t(lang, "tools.text_compare.degraded_badge").to_string()
    } else if view.rows.is_empty() {
        i18n::t(lang, "tools.text_compare.diff_none").to_string()
    } else {
        // 相似度已 clamp 到 0..=1，百分比取整不会越界；展示用允许截断与符号丢失。
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let percent = (view.similarity.clamp(0.0, 1.0) * 100.).round() as u32;
        let similarity = i18n::t_with(
            lang,
            "tools.text_compare.similarity_value",
            &[("percent", &percent.to_string())],
        );
        format!(
            "+{} −{} ={} · {similarity}",
            view.stats.added, view.stats.removed, view.stats.unchanged
        )
    };
    let theme = cx.theme();
    let mut right_actions = Vec::new();
    if !stats_text.is_empty() {
        right_actions.push(
            div()
                .flex_shrink_0()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(stats_text)
                .into_any_element(),
        );
    }
    right_actions.push(config::header_action(
        "tc-toggle-list",
        i18n::t(lang, "tools.text_compare.result_title"),
        Some(if view.diff_list_open {
            "chevron-down"
        } else {
            "chevron-up"
        }),
        cx,
        cx.listener(|this: &mut ToolView, _, _, cx| {
            if let Some(view) = this.text_compare_mut() {
                view.toggle_diff_list(cx);
            }
        }),
    ));
    right_actions.extend([
        config::header_action(
            "tc-open-modified",
            i18n::t(lang, "chrome.code_editor.open_file"),
            Some("folder-open"),
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.text_compare_mut() {
                    view.pick_file(BlockSide::Modified, window, cx);
                }
            }),
        ),
        config::header_action(
            "tc-paste-right",
            i18n::t(lang, "chrome.code_editor.paste"),
            Some("clipboard"),
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.text_compare_mut() {
                    view.paste_side(BlockSide::Modified, window, cx);
                }
            }),
        ),
        config::header_action(
            "tc-clear-right",
            i18n::t(lang, "chrome.code_editor.clear"),
            Some("x"),
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.text_compare_mut() {
                    view.clear_side(BlockSide::Modified, window, cx);
                }
            }),
        ),
        config::header_action(
            "tc-copy-right",
            i18n::t(lang, "chrome.copy"),
            Some("copy"),
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.text_compare_mut()
                    && let Some(doc) = view.active_doc()
                {
                    let text = doc.modified_text(cx);
                    if !text.is_empty() {
                        crate::ui::toast_bus::copy(text, cx);
                    }
                }
            }),
        ),
    ]);

    let left_body = div()
        .flex_1()
        .min_h_0()
        .w_full()
        .drag_over::<gpui::ExternalPaths>(|style, _, _, cx| {
            style.bg(cx.theme().primary.opacity(0.05))
        })
        .on_drop(config::drop_paths(cx, |this, path, window, cx| {
            if let Some(view) = this.text_compare_mut() {
                view.load_side_file(BlockSide::Original, path, window, cx);
            }
        }))
        .child(config::code_editor(&doc.original, false, 2, cx))
        .into_any_element();
    let right_body = div()
        .flex_1()
        .min_h_0()
        .w_full()
        .drag_over::<gpui::ExternalPaths>(|style, _, _, cx| {
            style.bg(cx.theme().primary.opacity(0.05))
        })
        .on_drop(config::drop_paths(cx, |this, path, window, cx| {
            if let Some(view) = this.text_compare_mut() {
                view.load_side_file(BlockSide::Modified, path, window, cx);
            }
        }))
        .child(config::code_editor(&doc.modified, false, 2, cx))
        .into_any_element();

    let left_pane = config::text_pane(original_title, left_actions, left_body, cx);
    let right_pane = config::text_pane(modified_title, right_actions, right_body, cx);
    config::split_half(
        "text-compare-inputs",
        viewport_width,
        left_pane,
        right_pane,
        cx,
    )
}

/// 差异结果面板（可折叠）：26px 标题栏（块拷贝 / 导航 / 只看差异 / 收起）+ 行列表。
fn render_result_pane(view: &TextCompareView, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let current_block = view.current_block.and_then(|index| view.blocks.get(index));
    let can_copy_from_original = current_block.is_some_and(|block| block.orig_start.is_some());
    let can_copy_from_modified = current_block.is_some_and(|block| block.mod_start.is_some());

    let title = i18n::t(lang, "tools.text_compare.result_title").to_string();

    let actions = vec![
        config::header_action_disabled(
            "tc-copy-block-to-modified",
            "",
            Some("arrow-right"),
            !can_copy_from_original,
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.text_compare_mut() {
                    view.copy_current_block(BlockSide::Original, window, cx);
                }
            }),
        ),
        config::header_action_disabled(
            "tc-copy-block-to-original",
            "",
            Some("arrow-left"),
            !can_copy_from_modified,
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.text_compare_mut() {
                    view.copy_current_block(BlockSide::Modified, window, cx);
                }
            }),
        ),
        config::header_action_disabled(
            "tc-prev-diff",
            "",
            Some("chevron-up"),
            view.blocks.is_empty(),
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.text_compare_mut() {
                    view.navigate_block(false, cx);
                }
            }),
        ),
        config::header_action_disabled(
            "tc-next-diff",
            "",
            Some("chevron-down"),
            view.blocks.is_empty(),
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.text_compare_mut() {
                    view.navigate_block(true, cx);
                }
            }),
        ),
        icon_toggle(
            "tc-hide-unchanged",
            "eye-off",
            view.hide_unchanged,
            ToggleColors::new(theme),
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.text_compare_mut() {
                    view.toggle_hide_unchanged(cx);
                }
            }),
        ),
        config::header_action(
            "tc-collapse-list",
            "",
            Some("chevron-down"),
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.text_compare_mut() {
                    view.toggle_diff_list(cx);
                }
            }),
        ),
    ];

    let body: AnyElement = if view.truncated {
        div()
            .flex_shrink_0()
            .mx(px(12.))
            .my(px(8.))
            .p(px(8.))
            .rounded(px(6.))
            .border_1()
            .border_color(theme.warning)
            .text_size(gpui::rems(12.0 / 15.0))
            .text_color(theme.warning)
            .child(i18n::t(lang, "tools.text_compare.degraded_title"))
            .into_any_element()
    } else if !view.compared {
        config::empty_hint(i18n::t(lang, "tools.text_compare.result_pending"), cx)
    } else if view.rows.is_empty() {
        config::empty_hint(i18n::t(lang, "tools.text_compare.diff_none"), cx)
    } else {
        let rows = view.rows.clone();
        let visible = view.visible_rows.clone();
        let blocks = view.blocks.clone();
        let highlighted = view.current_block;
        uniform_list(
            "text-compare-rows",
            visible.len(),
            move |range, _window, cx| {
                let palette = RowPalette::new(cx);
                range
                    .filter_map(|position| {
                        let row_index = *visible.get(position)?;
                        let row = rows.get(row_index)?;
                        let highlight = highlighted
                            .and_then(|index| blocks.get(index))
                            .is_some_and(|block| row_in_block(row, block));
                        Some(render_row_highlighted(row, &palette, highlight))
                    })
                    .collect::<Vec<_>>()
            },
        )
        .flex_1()
        .min_h_0()
        .track_scroll(&view.list_scroll)
        .into_any_element()
    };

    let stats = format!(
        "+{} −{} ={}",
        view.stats.added, view.stats.removed, view.stats.unchanged
    );
    let visible_count = i18n::t_with(
        lang,
        "chrome.search_dialog.lines_count",
        &[("count", &view.visible_rows.len().to_string())],
    );
    let block_index = view
        .current_block
        .map_or_else(String::new, |index| format!("{}/{}", index + 1, view.blocks.len()));
    let status = div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .px(px(8.))
        .py(px(2.))
        .border_t_1()
        .border_color(theme.input)
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(theme.muted_foreground)
        .child(format!("{visible_count} · {stats}"))
        .child(block_index);

    div()
        .flex()
        .flex_col()
        .h_full()
        .w_full()
        .min_h_0()
        .overflow_hidden()
        .child(config::pane_header(
            title,
            actions,
            theme.border,
            theme.popover,
        ))
        .child(body)
        .child(status)
        .into_any_element()
}

/// 关闭确认条：锚定在工作区顶部的小条，三条关闭路径统一落到这里。
fn render_close_bar(doc: &CompareDoc, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let title = i18n::t_with(
        lang,
        "tools.text_compare.close_confirm_title",
        &[("title", &doc.title)],
    );
    let has_content = !doc.original_text(cx).trim().is_empty()
        || !doc.modified_text(cx).trim().is_empty();
    let desc_key = if has_content {
        "tools.text_compare.close_confirm_desc"
    } else {
        "tools.text_compare.close_confirm_empty_desc"
    };

    div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(12.))
        .py(px(6.))
        .border_b_1()
        .border_color(theme.border)
        .bg(theme.muted)
        .child(
            div()
                .min_w(px(0.))
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .truncate()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.foreground)
                        .child(title),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, desc_key)),
                ),
        )
        .child(
            Button::new("tc-close-cancel")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.text_compare.cancel"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.text_compare_mut() {
                        view.close_target = None;
                    }
                    cx.notify();
                })),
        )
        .child(
            Button::new("tc-close-confirm")
                .small()
                .primary()
                .label(i18n::t(lang, "tools.text_compare.close"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_compare_mut() {
                        view.confirm_close(window, cx);
                    }
                })),
        )
        .into_any_element()
}

/// 重命名条：单行 `CodeEditorState` + 确定 / 取消。
fn render_rename_bar(view: &TextCompareView, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let Some(input) = view.rename_input.as_ref() else {
        return div().into_any_element();
    };

    div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(12.))
        .py(px(6.))
        .border_b_1()
        .border_color(theme.border)
        .bg(theme.muted)
        .child(
            div()
                .flex_shrink_0()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "tools.text_compare.rename_dialog_title")),
        )
        .child(
            div()
                .w(px(280.))
                .h(px(28.))
                .child(
                    CodeEditor::new(input)
                        .find_labels(config::current_editor_find_labels())
                        .menu_labels(config::current_editor_menu_labels())
                        .h_full()
                        .w_full(),
                ),
        )
        .child(
            Button::new("tc-rename-confirm")
                .small()
                .primary()
                .label(i18n::t(lang, "chrome.common.confirm"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.text_compare_mut() {
                        view.confirm_rename(cx);
                    }
                })),
        )
        .child(
            Button::new("tc-rename-cancel")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.text_compare.cancel"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.text_compare_mut() {
                        view.rename_target = None;
                        view.rename_input = None;
                        view._rename_sub = None;
                    }
                    cx.notify();
                })),
        )
        .into_any_element()
}

/// 错误 / 提示条（补丁为空、文件读取失败等）。
fn notice_bar(message: &str, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex_shrink_0()
        .mx(px(12.))
        .my(px(4.))
        .px(px(8.))
        .py(px(4.))
        .rounded(px(6.))
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(theme.muted_foreground)
        .child(message.to_string())
        .into_any_element()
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
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let mut toggle = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(22.))
        .min_w(px(28.))
        .px(px(4.))
        .rounded(px(6.))
        .cursor_pointer()
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(if active {
            colors.active_text
        } else {
            colors.muted_text
        })
        .on_click(on_click)
        .hover(move |style| style.bg(colors.hover_bg));
    if active {
        toggle = toggle.bg(colors.active_bg);
    }
    toggle.child(glyph).into_any_element()
}

/// 22px 图标开关（差异导航 / 只看差异）。
fn icon_toggle(
    id: &'static str,
    icon: &'static str,
    active: bool,
    colors: ToggleColors,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let mut toggle = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(22.))
        .w(px(24.))
        .rounded(px(6.))
        .cursor_pointer()
        .on_click(on_click)
        .hover(move |style| style.bg(colors.hover_bg));
    if active {
        toggle = toggle.bg(colors.active_bg);
    }
    toggle
        .child(
            Icon::empty()
                .path(crate::ui::icon_path(icon))
                .size(px(14.))
                .text_color(if active {
                    colors.active_text
                } else {
                    colors.muted_text
                }),
        )
        .into_any_element()
}

/// 图标开关的配色组（避免 helper 参数过多）。
#[derive(Clone, Copy)]
struct ToggleColors {
    active_bg: Hsla,
    active_text: Hsla,
    muted_text: Hsla,
    hover_bg: Hsla,
}

impl ToggleColors {
    fn new(theme: &gpui::component::theme::Theme) -> Self {
        Self {
            active_bg: theme.accent,
            active_text: theme.accent_foreground,
            muted_text: theme.muted_foreground,
            hover_bg: theme.accent,
        }
    }
}

#[cfg(test)]
impl TextCompareView {
    /// 无头测试：写入两侧内容并立即比较。
    pub fn test_set_documents(
        &mut self,
        original: &str,
        modified: &str,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(index) = self.active.as_deref().and_then(|id| self.doc_index(id)) else {
            return;
        };
        let (original_editor, modified_editor) = {
            let doc = &self.docs[index];
            (doc.original.clone(), doc.modified.clone())
        };
        original_editor.update(cx, |state, cx| state.set_value(original, window, cx));
        modified_editor.update(cx, |state, cx| state.set_value(modified, window, cx));
        self.run_active(cx);
        // 无头测试不写用户 config.json：取消防抖落盘并阻止后续调度。
        self._persist_task.take();
        self.user_touched = false;
        self.ready = false;
    }

    /// 无头测试：设置原始侧滚动偏移。
    pub fn test_set_original_scroll(&mut self, y: f64, cx: &mut Context<ToolView>) {
        if let Some(original) = self.active_doc().map(|doc| doc.original.clone()) {
            original.update(cx, |state, cx| state.set_scroll_y_f64(y, cx));
        }
    }

    /// 无头测试：执行一次滚动同步。
    pub fn test_sync_scroll(&mut self, cx: &mut Context<ToolView>) {
        self.sync_scroll_once(cx);
    }

    /// 无头测试：两侧滚动偏移。
    pub fn test_scroll_offsets(&self, cx: &App) -> Option<(f64, f64)> {
        let doc = self.active_doc()?;
        Some((
            doc.original.read(cx).scroll_y_f64(),
            doc.modified.read(cx).scroll_y_f64(),
        ))
    }

    /// 无头测试：读取两侧装饰集合的字节区间。
    pub fn test_decoration_ranges(&self, cx: &App) -> Option<DecorationRanges> {
        let doc = self.active_doc()?;
        let original = doc.original_decorations.as_ref()?.get_ranges(cx);
        let modified = doc.modified_decorations.as_ref()?.get_ranges(cx);
        Some((original, modified))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tools::diff::DiffCell;
    use serde_json::json;

    #[test]
    fn line_starts_match_diff_line_terminators() {
        assert_eq!(line_starts("a\nb\nc\n"), vec![0, 2, 4]);
        assert_eq!(line_starts("a\r\nb\rc"), vec![0, 3, 5]);
        assert_eq!(line_starts(""), vec![0]);
    }

    #[test]
    fn diff_decorations_cover_changed_lines_and_words() {
        let result =
            compute_diff_with_names("a\nb\nc\n", "a\nB\nc\n", DiffOptions::default(), "o", "m");
        let red = gpui::hsla(0., 0.8, 0.5, 1.);
        let green = gpui::hsla(120., 0.8, 0.5, 1.);
        let left = diff_decorations("a\nb\nc\n", &result.rows, BlockSide::Original, red, green);
        let right = diff_decorations("a\nB\nc\n", &result.rows, BlockSide::Modified, red, green);
        let left_ranges: Vec<_> = left.iter().map(|item| item.range().clone()).collect();
        let right_ranges: Vec<_> = right.iter().map(|item| item.range().clone()).collect();
        assert_eq!(left_ranges, vec![2..4, 2..3]);
        assert_eq!(right_ranges, vec![2..4, 2..3]);
    }

    #[test]
    fn scroll_sync_follows_only_the_side_that_moved() {
        assert_eq!(
            scroll_sync_plan(-120., -20., -100., -20.),
            ScrollSync::SyncRight(-120.)
        );
        assert_eq!(
            scroll_sync_plan(-20., -180., -20., -100.),
            ScrollSync::SyncLeft(-180.)
        );
        assert_eq!(
            scroll_sync_plan(-100., -100., -100., -100.),
            ScrollSync::None
        );
        assert_eq!(
            scroll_sync_plan(-90., -80., -100., -100.),
            ScrollSync::None,
            "两侧同时滚动时互不覆盖"
        );
    }

    #[test]
    fn title_derivation_uses_first_non_empty_line() {
        assert_eq!(
            derive_title_from_content("  hello world  \nsecond"),
            Some("hello world".to_string())
        );
        assert_eq!(derive_title_from_content("\n\n   \n"), None);
        assert_eq!(derive_title_from_content("abc"), None);
        assert_eq!(derive_title_from_content("abcd"), Some("abcd".to_string()));
    }

    #[test]
    fn title_derivation_truncates_long_lines() {
        let long = "x".repeat(40);
        let derived = derive_title_from_content(&long);
        assert_eq!(derived, Some(format!("{}…", "x".repeat(32))));
    }

    #[test]
    fn auto_number_scans_title_and_auto_title() {
        assert_eq!(next_auto_number(["compare-1", "compare-9"]), 10);
        assert_eq!(next_auto_number(["compare-3", "manual-name"]), 4);
        assert_eq!(next_auto_number(Vec::<&str>::new()), 1);
    }

    #[test]
    fn docs_payload_roundtrips_camel_case_json() {
        let payload = PersistedDocs {
            docs: vec![PersistedDoc {
                id: "cmp-1".to_string(),
                title: "compare-1".to_string(),
                auto_title: Some("compare-1".to_string()),
                pinned: true,
                original: "a\nb".to_string(),
                modified: "a\nc".to_string(),
                original_file_name: Some("a.txt".to_string()),
                modified_file_name: None,
            }],
            active_doc_id: Some("cmp-1".to_string()),
        };
        let value = serde_json::to_value(&payload).unwrap();
        assert_eq!(value["activeDocId"], json!("cmp-1"));
        assert_eq!(value["docs"][0]["autoTitle"], json!("compare-1"));
        assert_eq!(value["docs"][0]["originalFileName"], json!("a.txt"));
        assert!(value["docs"][0].get("modifiedFileName").is_none());

        let restored: PersistedDocs = serde_json::from_value(value).unwrap();
        assert_eq!(restored, payload);
    }

    #[test]
    fn normalize_docs_filters_invalid_documents() {
        let value = json!({
            "docs": [
                { "id": "a", "title": "compare-1", "original": "x" },
                { "id": "", "title": "broken" },
                { "title": "missing-id" }
            ],
            "activeDocId": "missing"
        });
        let restored = normalize_docs(&value);
        assert_eq!(restored.docs.len(), 1);
        assert_eq!(restored.docs[0].id, "a");
        assert!(restored.active_doc_id.is_none());
    }

    #[test]
    fn options_default_to_ignore_whitespace_only() {
        let options = parse_options(&json!({}));
        assert_eq!(
            options,
            DiffOptions {
                ignore_whitespace: true,
                ignore_case: false,
                ignore_eol: false,
            }
        );

        let parsed = parse_options(&json!({
            "ignoreWhitespace": false,
            "ignoreCase": true,
            "ignoreEol": true
        }));
        assert_eq!(
            parsed,
            DiffOptions {
                ignore_whitespace: false,
                ignore_case: true,
                ignore_eol: true,
            }
        );

        // 类型错误也逐项回退默认，不整体失败。
        let broken = parse_options(&json!({ "ignoreWhitespace": "yes" }));
        assert_eq!(broken, DiffOptions::from(PersistedOptions::default()));
    }

    #[test]
    fn persistence_truncates_each_side() {
        let text = "a".repeat(MAX_PERSIST_SIDE_CHARS + 10);
        let truncated = truncate_chars(&text);
        assert_eq!(truncated.chars().count(), MAX_PERSIST_SIDE_CHARS);
        assert_eq!(truncate_chars("short"), "short");
    }

    #[test]
    fn patch_file_name_is_sanitized() {
        assert_eq!(sanitize_file_name("a b/c.txt"), "a_b_c.txt");
        assert_eq!(sanitize_file_name(""), "compare");
    }

    #[test]
    fn inline_fold_collapses_long_equal_runs_and_keeps_context() {
        let equal = |line_no: usize| InlineLine {
            left_no: Some(line_no),
            right_no: Some(line_no),
            prefix: ' ',
            text: format!("line {line_no}"),
            kind: RowKind::Equal,
            folded: 0,
        };
        let diff = InlineLine {
            left_no: Some(99),
            right_no: None,
            prefix: '-',
            text: "gone".to_string(),
            kind: RowKind::Delete,
            folded: 0,
        };
        let mut lines: Vec<InlineLine> = (1..=10).map(equal).collect();
        lines.push(diff);
        let folded = fold_inline_lines(&lines, 2);
        assert_eq!(folded.len(), 2 + 1 + 2 + 1);
        assert_eq!(folded[0].left_no, Some(1));
        assert_eq!(folded[1].left_no, Some(2));
        assert_eq!(folded[2].folded, 6);
        assert_eq!(folded[3].left_no, Some(9));
        assert_eq!(folded[4].left_no, Some(10));
        assert_eq!(folded[5].prefix, '-');
        // 短段（<= 2*context+1）原样保留
        let short: Vec<InlineLine> = (1..=4).map(equal).collect();
        assert_eq!(fold_inline_lines(&short, 2).len(), 4);
    }

    #[test]
    fn inline_lines_render_replace_as_delete_then_insert() {
        let cell = |line_no: usize, text: &str, tag| DiffCell {
            line_no,
            text: text.to_string(),
            tag,
            word_spans: Vec::new(),
        };
        let rows = vec![DiffRow {
            left: Some(cell(1, "old", similar::ChangeTag::Delete)),
            right: Some(cell(1, "new", similar::ChangeTag::Insert)),
            kind: RowKind::Replace,
        }];

        let lines = build_inline_lines(&rows, &[0]);

        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].prefix, '-');
        assert_eq!(lines[0].left_no, Some(1));
        assert_eq!(lines[0].right_no, None);
        assert_eq!(lines[0].text, "old");
        assert_eq!(lines[1].prefix, '+');
        assert_eq!(lines[1].left_no, None);
        assert_eq!(lines[1].right_no, Some(1));
        assert_eq!(lines[1].text, "new");
    }

    #[test]
    fn inline_lines_honour_the_visible_row_window() {
        let cell = |line_no: usize, text: &str, tag| DiffCell {
            line_no,
            text: text.to_string(),
            tag,
            word_spans: Vec::new(),
        };
        let rows = vec![
            DiffRow {
                left: Some(cell(1, "same", similar::ChangeTag::Equal)),
                right: Some(cell(1, "same", similar::ChangeTag::Equal)),
                kind: RowKind::Equal,
            },
            DiffRow {
                left: Some(cell(2, "gone", similar::ChangeTag::Delete)),
                right: None,
                kind: RowKind::Delete,
            },
        ];

        let lines = build_inline_lines(&rows, &[1]);

        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].prefix, '-');
        assert_eq!(lines[0].text, "gone");
    }
}
